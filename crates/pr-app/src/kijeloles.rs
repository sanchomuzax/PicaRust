//! A képrács felülettől független kijelölési állapota és műveletei.

use std::collections::{HashMap, HashSet};
use std::path::PathBuf;

/// A rácsban összefüggő képcsoport zárt, abszolút indexű tartománya.
/// Az üres csoportot az `elso > utolso` jelöli.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct CsoportTartomany {
    /// A csoport első képe.
    pub elso: usize,
    /// A csoport utolsó képe.
    pub utolso: usize,
}

impl CsoportTartomany {
    /// Érvényes zárt tartományt hoz létre.
    pub fn uj(elso: usize, utolso: usize) -> Option<Self> {
        (elso <= utolso).then_some(Self { elso, utolso })
    }

    /// Üres csoportot jelöl, amelyhez nincs érvényes sorindex.
    pub fn ures() -> Self {
        Self { elso: 1, utolso: 0 }
    }

    fn korlatoz(&self, index: usize) -> usize {
        if self.elso > self.utolso {
            index
        } else {
            index.clamp(self.elso, self.utolso)
        }
    }

    fn darab(&self) -> Option<usize> {
        self.utolso.checked_sub(self.elso)?.checked_add(1)
    }
}

/// A PicasaPy lasszójának számításához szükséges rácsméretek.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct LasszoGeometria {
    /// A képfolyam tényleges szélessége.
    pub flow_szelesseg: f64,
    /// A rács névleges cellaszélessége.
    pub nevleges_cellaszelesseg: f64,
    /// A cellák magassága.
    pub cellamagassag: f64,
}

/// A lasszó két végpontja a csoport képfolyamának koordinátáiban.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct LasszoTeglalap {
    /// A húzás első vízszintes koordinátája.
    pub x1: f64,
    /// A húzás első függőleges koordinátája.
    pub y1: f64,
    /// A húzás második vízszintes koordinátája.
    pub x2: f64,
    /// A húzás második függőleges koordinátája.
    pub y2: f64,
}

/// A kijelölt sorok, kurzor és kattintási horgony állapota.
#[derive(Clone, Debug, Default, Eq, PartialEq)]
pub struct Kijeloles {
    kijelolt: Vec<usize>,
    kurzor: Option<usize>,
    horgony: Option<usize>,
    lasszo_aktiv: bool,
    lasszo_pillanatkep: Vec<usize>,
}

impl Kijeloles {
    /// Üres kijelölési állapotot hoz létre.
    pub fn uj() -> Self {
        Self::default()
    }

    /// A kijelölt rácsindexeket a módosítás sorrendjében adja vissza.
    pub fn kijelolt(&self) -> &[usize] {
        &self.kijelolt
    }

    /// A jelenlegi kurzorindexet adja vissza.
    pub fn kurzor(&self) -> Option<usize> {
        self.kurzor
    }

    /// A Shift-kattintás tartományának horgonyát adja vissza.
    pub fn horgony(&self) -> Option<usize> {
        self.horgony
    }

    /// Egérkattintást alkalmaz a PicasaPy módosítószabályai szerint.
    pub fn kattintas(
        &mut self,
        index: usize,
        ctrl: bool,
        shift: bool,
        csoport: Option<CsoportTartomany>,
    ) {
        let horgony = self.horgony.or(self.kurzor);
        if shift {
            if let Some(horgony) = horgony {
                let veg = csoport.map_or(index, |tartomany| tartomany.korlatoz(index));
                self.horgony = Some(horgony);
                self.kijelolt = Self::tartomany(horgony, veg);
                self.kurzor = Some(veg);
                return;
            }
        }

        if ctrl {
            if let Some(meglevo) = self.kijelolt.iter().position(|&sor| sor == index) {
                self.kijelolt.remove(meglevo);
            } else {
                self.kijelolt.push(index);
            }
        } else {
            self.kijelolt = vec![index];
        }
        self.kurzor = Some(index);
        self.horgony = Some(index);
    }

    /// Billentyűs mozgást vagy Shift-bővítést alkalmaz.
    ///
    /// A felület adja át a rács navigációja által számolt célindexet, valamint
    /// az aktuális kurzor csoportjának határait. A `None` cél a rács szélét jelzi.
    pub fn billentyu_mozgas(
        &mut self,
        cel: Option<usize>,
        shift: bool,
        csoport: Option<CsoportTartomany>,
    ) {
        if !shift || self.kurzor.is_none() {
            if let Some(cel) = cel {
                self.kijelolt = vec![cel];
                self.kurzor = Some(cel);
                self.horgony = Some(cel);
            }
            return;
        }

        let Some(kurzor) = self.kurzor else {
            return;
        };
        if self.horgony.is_none() {
            self.horgony = Some(kurzor);
        }
        let Some(cel) = cel else {
            return;
        };
        let cel = csoport.map_or(cel, |tartomany| tartomany.korlatoz(cel));
        self.kurzor = Some(cel);
        if !self.kijelolt.contains(&cel) {
            self.kijelolt.push(cel);
            self.kijelolt.sort_unstable();
        }
    }

    /// Home vagy End műveletet alkalmaz a csoport szélére.
    ///
    /// A felület adja át a fókuszcsoportot. Shift nélkül a kijelölés a
    /// csoport szélére ugrik és a horgony is oda kerül. Shift mellett a
    /// horgonytól bővít, horgony híján a teljes csoportot jelöli ki.
    ///
    /// Szándékos eltérés: üres (0 képes) csoporton nem csinál semmit. A PicasaPy
    /// `_activeGroupRange` ilyenkor `[start, start - 1]`-et ad, és arra ugrik, ami
    /// a lista elejére vagy érvénytelen indexre vinne; a képfolyam üres csoportot
    /// nem hoz létre, ezért ez valós használatban nem fordul elő.
    pub fn billentyu_csoport_szelre(
        &mut self,
        csoport: Option<CsoportTartomany>,
        veg: bool,
        shift: bool,
    ) {
        let Some(csoport) = csoport.filter(|tartomany| tartomany.darab().is_some()) else {
            return;
        };
        let cel = if veg { csoport.utolso } else { csoport.elso };
        if !shift {
            self.kijelolt = vec![cel];
            self.kurzor = Some(cel);
            self.horgony = Some(cel);
            return;
        }

        let horgony = self
            .horgony
            .or(self.kurzor)
            .filter(|&index| index >= csoport.elso && index <= csoport.utolso);
        self.kijelolt = horgony.map_or_else(
            || Self::tartomany(csoport.elso, csoport.utolso),
            |horgony| Self::tartomany(horgony, cel),
        );
        self.kurzor = Some(cel);
    }

    /// A csoport képeit, vagy csoport nélkül a teljes rácsot jelöli ki.
    pub fn minden_kijeloles(&mut self, foto_db: usize, csoport: Option<CsoportTartomany>) {
        self.kijelolt = csoport.map_or_else(
            || (0..foto_db).collect(),
            |tartomany| {
                if tartomany.elso <= tartomany.utolso {
                    Self::tartomany(tartomany.elso, tartomany.utolso)
                } else {
                    Vec::new()
                }
            },
        );
        if let Some(&elso) = self.kijelolt.first() {
            self.kurzor = Some(elso);
        }
    }

    /// A megadott csoportban a kijelölt képek kiegészítőjét választja ki.
    pub(crate) fn megfordit_kijelolest(
        &mut self,
        foto_db: usize,
        csoport: Option<CsoportTartomany>,
    ) {
        let jelenlegi: HashSet<usize> = self.kijelolt.iter().copied().collect();
        let (elso, utana) = csoport.map_or((0, foto_db), |csoport| {
            (
                csoport.elso.min(foto_db),
                csoport.utolso.saturating_add(1).min(foto_db),
            )
        });
        self.kijelolt = (elso..utana)
            .filter(|sor| !jelenlegi.contains(sor))
            .collect();
        self.kurzor = self.kijelolt.first().copied();
    }

    /// Shift-tartomány a hívó által adott sorrendben: keresés közben a rács látott sorrendje
    /// eltér az azonosítókétól (#935). A horgony marad, a kurzor a tartomány vége.
    pub(crate) fn tartomanyt_jelol(&mut self, sorok: Vec<usize>, veg: usize) {
        self.horgony = self.horgony.or(self.kurzor);
        self.kijelolt = sorok;
        self.kurzor = Some(veg);
    }

    /// Tömeges kijelölés után a lista és a kurzor a látott sorrendet követi (#935).
    pub(crate) fn latott_sorrendbe(&mut self, hely: impl Fn(usize) -> Option<usize>) {
        self.kijelolt.sort_by_key(|&sor| hely(sor));
        self.kurzor = self.kijelolt.first().copied();
    }

    /// Explicit indexlistát jelöl ki (pl. a mappa csillagozott képei), az elsőn a kurzorral.
    pub fn kijelol_listat(&mut self, sorok: Vec<usize>) {
        self.kijelolt = sorok;
        self.kurzor = self.kijelolt.first().copied();
        self.horgony = self.kurzor;
    }

    /// Keresés előtti kijelölés visszaállítása: a sorok növekvő rendben,
    /// a kurzor külön áll, hiányzó kurzor képénél az első kijelölt sor.
    pub(crate) fn visszaallit(&mut self, mut sorok: Vec<usize>, kurzor: Option<usize>) {
        sorok.sort_unstable();
        sorok.dedup();
        self.kurzor = kurzor.or_else(|| sorok.first().copied());
        self.horgony = self.kurzor;
        self.kijelolt = sorok;
    }

    /// Átnevezés után a megtartott kijelölés, kurzor és horgony indexeinek beállítása.
    pub(crate) fn kijelol_allapotot(
        &mut self,
        sorok: Vec<usize>,
        kurzor: Option<usize>,
        horgony: Option<usize>,
    ) {
        self.kijelolt = sorok;
        self.kurzor = kurzor;
        self.horgony = horgony;
    }

    /// Törli a kijelölt indexeket és a kurzort mappaváltáskor.
    ///
    /// A `mappa_valtas_szukseges` adja vissza a #1183-as kivételt is. A külön
    /// tárolt egérhorgony megmarad.
    pub fn mappa_valtas(&mut self) {
        self.kijelolt.clear();
        self.kurzor = None;
    }

    /// Eldönti, hogy mappaváltáskor törölni kell-e a kijelölést.
    ///
    /// A PicasaPy #1183 `_selectionInFolder` szabálya megtartja a kijelölést,
    /// ha az új mappa nem üres és a kurzor képe abban van. Az üres vagy hiányzó
    /// mappa, illetve a hiányzó vagy másik mappában lévő kurzor törlést jelent.
    pub(crate) fn mappa_valtas_szukseges(&self, uj_mappa: Option<CsoportTartomany>) -> bool {
        let Some(kurzor) = self.kurzor else {
            return true;
        };
        !uj_mappa.is_some_and(|csoport| {
            csoport.darab().is_some() && (csoport.elso..=csoport.utolso).contains(&kurzor)
        })
    }

    /// A rács szűkítésekor csak a látszó sor maradhat kijelölve. Az elrejtett kurzor az első
    /// megmaradt sorra áll, az elrejtett horgony elvész.
    pub(crate) fn szukit(&mut self, latszik: impl Fn(usize) -> bool) {
        self.kijelolt.retain(|&sor| latszik(sor));
        if self.kurzor.is_some_and(|sor| !latszik(sor)) {
            self.kurzor = self.kijelolt.first().copied();
        }
        self.horgony = self.horgony.filter(|&sor| latszik(sor));
    }

    /// A lista cseréje után a kijelölést és a kurzort fotóazonosító szerint állítja vissza.
    /// A PicasaPy külön `selectionAnchor` mezője a régi sorszámot tartja meg, ezért a
    /// horgony törlésnél és beszúrásnál is a régi sorszámon marad. Tiszta átrendezéskor
    /// viszont, amikor ugyanazok a képek állnak más sorrendben, a horgony a képét követi,
    /// ahogy az eredeti Picasa elemazonosítós horgonya, a kijelölés és a kurzor is: különben a Shift-tartomány másik mappából indulna
    /// (#1112).
    pub(crate) fn valtozas_utan(&mut self, regi: &[PathBuf], uj: &[PathBuf]) {
        let uj_sorok: HashMap<PathBuf, usize> = uj
            .iter()
            .enumerate()
            .map(|(sor, azonosito)| (azonosito.clone(), sor))
            .collect();
        let atrendezes = regi != uj
            && regi.len() == uj.len()
            && uj_sorok.len() == uj.len()
            && regi
                .iter()
                .all(|azonosito| uj_sorok.contains_key(azonosito));
        if atrendezes {
            self.horgony = self
                .horgony
                .and_then(|sor| regi.get(sor))
                .and_then(|azonosito| uj_sorok.get(azonosito).copied());
        }
        self.kijelolt = self
            .kijelolt
            .iter()
            .filter_map(|&sor| {
                regi.get(sor)
                    .and_then(|azonosito| uj_sorok.get(azonosito).copied())
            })
            .collect();
        self.kurzor = self
            .kurzor
            .and_then(|sor| regi.get(sor))
            .and_then(|azonosito| uj_sorok.get(azonosito).copied());
    }

    /// Elmenti a keret indulásakor érvényes kijelölést.
    pub fn lasszo_kezd(&mut self) {
        self.lasszo_pillanatkep.clone_from(&self.kijelolt);
        self.lasszo_aktiv = true;
    }

    /// A keret aktuális találataival újraszámolja a kijelölést.
    pub fn lasszo_frissit(&mut self, talalatok: &[usize], shift: bool, ctrl: bool) {
        if !self.lasszo_aktiv {
            self.lasszo_kezd();
        }
        self.kijelolt = Self::lasszo_egyesit(&self.lasszo_pillanatkep, talalatok, shift, ctrl);
    }

    /// Felengedéskor frissíti a kijelölést és a kurzort a legutóbbi találatra teszi.
    pub fn lasszo_felengedes(&mut self, talalatok: &[usize], shift: bool, ctrl: bool) {
        self.kijelolt = Self::lasszo_egyesit(&self.lasszo_pillanatkep, talalatok, shift, ctrl);
        if let Some(&utolso) = talalatok.last() {
            self.kurzor = Some(utolso);
        }
        self.lasszo_aktiv = false;
    }

    /// A kerettel metsző képek indexeit adja vissza csoporton belüli sorrendben.
    ///
    /// A téglalap koordinátái a csoport képfolyamának saját koordinátái. A
    /// `flow_szelesseg`, a névleges cellaszélesség és a cellamagasság a felülettől
    /// érkezik; a görgetéshez tartozó eltolás már a kapott koordináták része.
    pub fn lasszo_indexek(
        csoport: CsoportTartomany,
        geometria: LasszoGeometria,
        teglalap: LasszoTeglalap,
    ) -> Vec<usize> {
        let Some(darab) = csoport.darab() else {
            return Vec::new();
        };
        let LasszoGeometria {
            flow_szelesseg,
            nevleges_cellaszelesseg,
            cellamagassag,
        } = geometria;
        let LasszoTeglalap { x1, y1, x2, y2 } = teglalap;
        if darab == 0
            || !flow_szelesseg.is_finite()
            || !nevleges_cellaszelesseg.is_finite()
            || !cellamagassag.is_finite()
            || !x1.is_finite()
            || !y1.is_finite()
            || !x2.is_finite()
            || !y2.is_finite()
            || nevleges_cellaszelesseg <= 0.0
            || cellamagassag <= 0.0
        {
            return Vec::new();
        }

        let oszlopok_f64 = (flow_szelesseg / nevleges_cellaszelesseg).floor().max(1.0);
        if oszlopok_f64 >= usize::MAX as f64 {
            return Vec::new();
        }
        let oszlopok = oszlopok_f64 as usize;
        let osztas = (flow_szelesseg / oszlopok as f64).floor().max(1.0);

        let bal = x1.min(x2);
        let jobb = if x1.max(x2) == bal {
            bal + 1.0
        } else {
            x1.max(x2)
        };
        let felso = y1.min(y2);
        let also = if y1.max(y2) == felso {
            felso + 1.0
        } else {
            y1.max(y2)
        };

        let c0 = (bal / osztas).floor().max(0.0);
        let c1 = (jobb / osztas)
            .floor()
            .min(oszlopok.saturating_sub(1) as f64)
            .min(darab.saturating_sub(1) as f64);
        let r0 = (felso / cellamagassag).floor().max(0.0);
        let max_sor = (darab - 1) / oszlopok;
        let r1 = (also / cellamagassag).floor().min(max_sor as f64);
        if c0 > c1 || r0 > r1 || r0 > max_sor as f64 {
            return Vec::new();
        }

        let c0 = c0 as usize;
        let c1 = c1 as usize;
        let r0 = r0 as usize;
        let r1 = r1 as usize;
        let mut talalatok = Vec::new();
        for sor in r0..=r1 {
            for oszlop in c0..=c1 {
                let Some(index) = sor
                    .checked_mul(oszlopok)
                    .and_then(|index| index.checked_add(oszlop))
                else {
                    continue;
                };
                if index >= darab {
                    continue;
                }
                let cella_bal = oszlop as f64 * osztas;
                let cella_felso = sor as f64 * cellamagassag;
                if bal < cella_bal + osztas
                    && jobb > cella_bal
                    && felso < cella_felso + cellamagassag
                    && also > cella_felso
                {
                    if let Some(abszolut) = csoport.elso.checked_add(index) {
                        talalatok.push(abszolut);
                    }
                }
            }
        }
        talalatok
    }

    fn tartomany(elso: usize, utolso: usize) -> Vec<usize> {
        (elso.min(utolso)..=elso.max(utolso)).collect()
    }

    fn lasszo_egyesit(
        pillanatkep: &[usize],
        talalatok: &[usize],
        shift: bool,
        ctrl: bool,
    ) -> Vec<usize> {
        if shift {
            let mut kijelolt = pillanatkep.to_vec();
            for &talalat in talalatok {
                if !kijelolt.contains(&talalat) {
                    kijelolt.push(talalat);
                }
            }
            return kijelolt;
        }
        if ctrl {
            let mut kijelolt = Vec::new();
            for &sor in pillanatkep {
                if !talalatok.contains(&sor) {
                    kijelolt.push(sor);
                }
            }
            for &talalat in talalatok {
                if !pillanatkep.contains(&talalat) {
                    kijelolt.push(talalat);
                }
            }
            return kijelolt;
        }
        talalatok.to_vec()
    }
}

#[cfg(test)]
#[path = "kijeloles_tesztek.rs"]
mod tesztek;
