//! Részeredmény-tár a lánc futásához (#658).
//!
//! A szerkesztő minden új effektnél a teljes láncot kéri. A tár a lánc előtagjaihoz elteszi a
//! futás teljes állapotát (kép, mátrixok, szemcseszámláló, alfa, döntés, kimaradt lépések), így ha
//! az új lánc egy korábbi folytatása, csak az új lépések futnak le. Visszavonásnál és Újránál a
//! kért előtag állapota jellemzően már a tárban van.
//!
//! A kulcs a forráskép (azonosság szerint; a mérete ebből adódik), az előnézeti arány és a
//! hatályos lépések előtagja. A hatályos listában a vágás már a `crop=` kulcs értékével
//! szerepel, a nem hatályos `crop64` előzmény pedig nincs benne, ezért a vágás is a kulcs része.
//!
//! A tár memóriakorláttal működik. Ha betelt, előbb a legrégebben használt állapot megy ki;
//! az egyszerre használtak közül a rövidebb előtag, a horgonyok (minden nyolcadik lépés) pedig
//! utoljára, hogy egy hosszú lánc közepére visszalépve se kelljen az elejétől számolni.

use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Condvar, Mutex, MutexGuard, PoisonError};
use std::time::Duration;

use image::RgbImage;

use crate::lanc::Lepes;
use crate::vagas::{hatalyos_lepesek, Futas, Kimaradt};

/// Minden ennyiedik lépés állapota horgony.
const HORGONY: usize = 8;
/// Legfeljebb ennyi forráskép részeredményei maradnak a tárban.
const FORRASOK: usize = 4;
/// Ennyi időnként néz rá a megszakításra az, aki egy másik szál lépésére vár.
const VARAKOZAS: Duration = Duration::from_millis(20);

/// Egy lánc kiszámolt képe.
pub struct Kimenet {
    pub kep: Arc<RgbImage>,
    /// Ennyi lépést kellett most kiszámolni; a többi a tárból jött.
    pub szamolt_lepesek: usize,
    /// A képre nem került lépések, a lánc sorrendjében.
    pub kimaradt: Vec<Kimaradt>,
}

struct Elem {
    forras: Arc<RgbImage>,
    arany: u64,
    lepesek: Vec<Lepes>,
    allapot: Futas,
    meret: usize,
    hasznalat: u64,
}

impl Elem {
    fn elotagja(&self, forras: &Arc<RgbImage>, arany: u64, lepesek: &[Lepes]) -> bool {
        Arc::ptr_eq(&self.forras, forras)
            && self.arany == arany
            && lepesek.get(..self.lepesek.len()) == Some(self.lepesek.as_slice())
    }

    /// A kidobás sorrendje: a kisebb megy előbb.
    fn rang(&self) -> (u64, bool, usize) {
        let hossz = self.lepesek.len();
        (self.hasznalat, hossz.is_multiple_of(HORGONY), hossz)
    }
}

/// Egy épp futó számolás: a `most` sorszámú lépésén dolgozik.
struct Folyamat {
    azon: u64,
    forras: Arc<RgbImage>,
    arany: u64,
    lepesek: Arc<[Lepes]>,
    most: usize,
}

#[derive(Default)]
struct Belso {
    elemek: Vec<Elem>,
    folyamatok: Vec<Folyamat>,
    ora: u64,
    foglalt: usize,
    kovetkezo_azon: u64,
}

/// Szálbiztos részeredmény-tár; több szál is számolhat belőle egyszerre.
pub struct Reszeredmenyek {
    belso: Mutex<Belso>,
    valtozas: Condvar,
    korlat: usize,
    szamolt: AtomicUsize,
}

/// A futó számolás bejegyzését a kilépéskor mindig kiveszi, összeomláskor is.
struct FolyamatOrzo<'a> {
    tar: &'a Reszeredmenyek,
    azon: u64,
}

impl Drop for FolyamatOrzo<'_> {
    fn drop(&mut self) {
        let mut belso = self.tar.zar();
        belso.folyamatok.retain(|f| f.azon != self.azon);
        drop(belso);
        self.tar.valtozas.notify_all();
    }
}

impl Reszeredmenyek {
    /// Új, üres tár; a tárolt képek együtt legfeljebb `korlat` bájtot foglalnak.
    pub fn uj(korlat: usize) -> Self {
        Self {
            belso: Mutex::new(Belso::default()),
            valtozas: Condvar::new(),
            korlat,
            szamolt: AtomicUsize::new(0),
        }
    }

    fn zar(&self) -> MutexGuard<'_, Belso> {
        self.belso.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// A tárolt képek mérete bájtban.
    pub fn foglalt(&self) -> usize {
        self.zar().foglalt
    }

    /// Az eddig ténylegesen lefuttatott lépések száma, a tár élete alatt.
    pub fn szamolt_lepesek(&self) -> usize {
        self.szamolt.load(Ordering::Relaxed)
    }

    /// A lánc képe a `forras` képről, a [`crate::vagas::alkalmaz_vagassal`] kimenetével képpontra
    /// egyezően. A `lepesek` a [`crate::vagas::tenyleges_lepesek`] kimenete.
    ///
    /// A `megszakit` a lépések között kap szót: ha igazat ad, a számolás a megkezdett lépés után
    /// abbamarad, és az eredmény `None`. Az addig kiszámolt lépések a tárban maradnak. Az első
    /// lépés mindig lefut, így az egylépéses előnézet (mozgó csúszka) nem éhezik ki.
    pub fn alkalmaz(
        &self,
        forras: &Arc<RgbImage>,
        lepesek: &[Lepes],
        arany: f64,
        megszakit: &dyn Fn() -> bool,
    ) -> Option<Kimenet> {
        let lepesek: Arc<[Lepes]> = hatalyos_lepesek(lepesek).into();
        let arany_bitek = arany.to_bits();
        let (mut futas, mut kesz, azon) =
            self.kiindulas(forras, arany_bitek, &lepesek, megszakit)?;
        let _orzo = azon.map(|azon| FolyamatOrzo { tar: self, azon });
        let mut szamolt = 0;
        while let Some(lepes) = lepesek.get(kesz) {
            if szamolt > 0 && megszakit() {
                return None;
            }
            futas.egy_lepes(lepes, arany);
            kesz += 1;
            szamolt += 1;
            self.szamolt.fetch_add(1, Ordering::Relaxed);
            self.rogzit(forras, arany_bitek, &lepesek, kesz, &futas, azon);
        }
        Some(Kimenet {
            kep: Arc::clone(&futas.kep),
            szamolt_lepesek: szamolt,
            kimaradt: futas.kimaradt,
        })
    }

    /// A leghosszabb tárolt előtag állapota. Ha a következő lépést épp egy másik szál számolja,
    /// megvárja, hogy ugyanaz a lépés ne fusson kétszer.
    fn kiindulas(
        &self,
        forras: &Arc<RgbImage>,
        arany: u64,
        lepesek: &Arc<[Lepes]>,
        megszakit: &dyn Fn() -> bool,
    ) -> Option<(Futas, usize, Option<u64>)> {
        let mut zar = self.zar();
        loop {
            let belso = &mut *zar;
            belso.ora += 1;
            let most = belso.ora;
            let mut legjobb: Option<&Elem> = None;
            for elem in &mut belso.elemek {
                if elem.elotagja(forras, arany, lepesek) {
                    elem.hasznalat = most;
                    if legjobb.is_none_or(|eddigi| eddigi.lepesek.len() < elem.lepesek.len()) {
                        legjobb = Some(elem);
                    }
                }
            }
            let (futas, kesz) = legjobb.map_or_else(
                || (Futas::megosztott(Arc::clone(forras)), 0),
                |elem| (elem.allapot.clone(), elem.lepesek.len()),
            );
            if kesz >= lepesek.len() {
                return Some((futas, kesz, None));
            }
            let mas_szamolja = belso.folyamatok.iter().any(|f| {
                Arc::ptr_eq(&f.forras, forras)
                    && f.arany == arany
                    && f.most >= kesz
                    && f.lepesek.get(..=f.most).is_some_and(|eleje| {
                        lepesek.get(..=f.most).is_some_and(|sajat| eleje == sajat)
                    })
            });
            if !mas_szamolja {
                belso.kovetkezo_azon += 1;
                let azon = belso.kovetkezo_azon;
                belso.folyamatok.push(Folyamat {
                    azon,
                    forras: Arc::clone(forras),
                    arany,
                    lepesek: Arc::clone(lepesek),
                    most: kesz,
                });
                return Some((futas, kesz, Some(azon)));
            }
            if megszakit() {
                return None;
            }
            zar = self
                .valtozas
                .wait_timeout(zar, VARAKOZAS)
                .map_or_else(|hiba| hiba.into_inner().0, |(zar, _)| zar);
        }
    }

    /// Elteszi a `kesz` hosszú előtag állapotát, és jelez a rá váróknak.
    fn rogzit(
        &self,
        forras: &Arc<RgbImage>,
        arany: u64,
        lepesek: &Arc<[Lepes]>,
        kesz: usize,
        futas: &Futas,
        azon: Option<u64>,
    ) {
        let Some(elotag) = lepesek.get(..kesz) else {
            return;
        };
        let mut belso = self.zar();
        if let Some(folyamat) = belso.folyamatok.iter_mut().find(|f| Some(f.azon) == azon) {
            folyamat.most = kesz;
        }
        let meret = futas.memoria();
        let mar_megvan = belso
            .elemek
            .iter()
            .any(|elem| elem.lepesek.len() == kesz && elem.elotagja(forras, arany, elotag));
        if !mar_megvan && meret <= self.korlat {
            let hasznalat = belso.ora;
            belso.elemek.push(Elem {
                forras: Arc::clone(forras),
                arany,
                lepesek: elotag.to_vec(),
                allapot: futas.clone(),
                meret,
                hasznalat,
            });
            belso.foglalt += meret;
            belso.regi_forrasok_ki(forras);
            belso.korlat_ala(self.korlat);
        }
        drop(belso);
        self.valtozas.notify_all();
    }
}

impl Belso {
    /// Ha túl sok forráskép részeredménye gyűlt össze, a legrégebben használt forrásé megy ki.
    fn regi_forrasok_ki(&mut self, friss: &Arc<RgbImage>) {
        loop {
            let mut forrasok: Vec<(*const RgbImage, u64)> = Vec::new();
            for elem in &self.elemek {
                let mutato = Arc::as_ptr(&elem.forras);
                match forrasok.iter_mut().find(|(regi, _)| *regi == mutato) {
                    Some((_, hasznalat)) => *hasznalat = (*hasznalat).max(elem.hasznalat),
                    None => forrasok.push((mutato, elem.hasznalat)),
                }
            }
            if forrasok.len() <= FORRASOK {
                return;
            }
            let Some((kidobando, _)) = forrasok
                .into_iter()
                .filter(|(mutato, _)| *mutato != Arc::as_ptr(friss))
                .min_by_key(|(_, hasznalat)| *hasznalat)
            else {
                return;
            };
            self.elemek
                .retain(|elem| Arc::as_ptr(&elem.forras) != kidobando);
            self.foglalt = self.elemek.iter().map(|elem| elem.meret).sum();
        }
    }

    /// A korlát fölötti részt kidobja; az imént betett (utolsó) állapot marad.
    fn korlat_ala(&mut self, korlat: usize) {
        while self.foglalt > korlat && self.elemek.len() > 1 {
            let regiek = self.elemek.len() - 1;
            let Some(kidobando) = self
                .elemek
                .iter()
                .take(regiek)
                .enumerate()
                .min_by_key(|(_, elem)| elem.rang())
                .map(|(hely, _)| hely)
            else {
                return;
            };
            let elem = self.elemek.remove(kidobando);
            self.foglalt = self.foglalt.saturating_sub(elem.meret);
        }
    }
}

#[cfg(test)]
#[path = "reszeredmeny_tesztek.rs"]
mod tesztek;
