//! A rács bélyegképei a kép `.picasa.ini` szerkesztéseivel (#549). Minden itteni művelet lemezt
//! olvas, ezért csak háttérszálról hívható.

use crate::athelyezes::mappa::atirt_ut;
use crate::belyeg_szoveg::Felirat;
use crate::feladat::Sorban;
use crate::munkasok::{Eredmeny, Foto, Munka};
use crate::{naplo, prioritas};
use image::{imageops, RgbImage};
use pr_ini::mezok::photo_fields;
use pr_ini::IniDocument;
use pr_render::lanc::Lepes;
use pr_render::vagas::{alkalmaz_vagassal, tenyleges_lepesek};
use pr_thumbs::belyegkep::{self, Pixelek};
use std::collections::{HashMap, VecDeque};
use std::panic::{catch_unwind, AssertUnwindSafe};
use std::path::{Path, PathBuf};
use std::sync::mpsc::Sender;
use std::sync::{Arc, Mutex, MutexGuard, PoisonError, Weak};
use std::time::{Duration, SystemTime};

/// A futó bélyegkép-szálak nyilvántartásai: a mappaáthelyezés (#937) mindet átírja.
static FUTOK: Mutex<Vec<Weak<Szerkesztesek>>> = Mutex::new(Vec::new());

/// A `pr-index` sorrendje: a mappa első meglévő ini fájlja számít.
const INI_NEVEK: [&str; 2] = [".picasa.ini", "Picasa.ini"];
/// Ennyi időnként nézi meg a figyelő, változott-e a megjelenített képek ini fájlja.
const FIGYELES: Duration = Duration::from_secs(1);
/// Legfeljebb ennyi képet figyelünk, hogy a másodpercenkénti fájlvizsgálat ne nőjön a képtárral.
/// Bőven több, mint ahány bélyegkép a memóriában marad; a kieső kép újrakéréskor friss ini-t kap.
const FIGYELT_HATAR: usize = 1200;

/// A mappa ini fájljának azonosítója: amíg nem változik, a tartalmát nem olvassuk újra.
#[derive(Clone, PartialEq)]
struct Ujjlenyomat {
    nev: &'static str,
    modositva: Option<SystemTime>,
    hossz: u64,
}

fn ujjlenyomat(mappa: &Path) -> Option<Ujjlenyomat> {
    INI_NEVEK.iter().find_map(|&nev| {
        let adat = std::fs::metadata(mappa.join(nev)).ok()?;
        adat.is_file().then(|| Ujjlenyomat {
            nev,
            modositva: adat.modified().ok(),
            hossz: adat.len(),
        })
    })
}

#[derive(Clone, Default)]
struct Olvasat {
    ini: Option<Ujjlenyomat>,
    dokumentum: Option<Arc<IniDocument>>,
}

/// Egy kép érvényes szerkesztése. Üres kulcs: nincs szerkesztés.
pub(crate) struct Szerkesztes {
    lepesek: Vec<Lepes>,
    /// A lemezes gyorstár kulcsa: az effekt- és vágáslánc (`filters=` + `crop=`) és a látható
    /// felirat; a forgatás és a tükrözés a kész bélyegképen fut.
    gyorstar_kulcs: String,
    felirat: Felirat,
    forgatas: u32,
    tukrozes: u8,
    van_szerkesztese: bool,
    /// A teljes megjelenítési állapot kulcsa a figyelőnek és a verseny-védelemnek.
    kulcs: String,
    ini: Option<Ujjlenyomat>,
}

impl Szerkesztes {
    /// A lefutó lépések, a forgatás, a tükrözés és a látható felirat kulcsa.
    pub(crate) fn kulcs(&self) -> &str {
        &self.kulcs
    }

    /// A `rotate=` sor negyedfordulatai (0..3), a bélyegkép forgatásával azonos irányban.
    pub(crate) fn forgatas(&self) -> u8 {
        (self.forgatas % 4) as u8
    }

    /// Van-e a képen Picasa-szerkesztés a sarokjelhez (`filters=` nem üres, PicasaPy `_has_edits`).
    pub(crate) fn van_szerkesztese(&self) -> bool {
        self.van_szerkesztese
    }

    fn uj(olvasat: &Olvasat, ut: &Path) -> Self {
        let nev = ut.file_name().and_then(|nev| nev.to_str());
        let (lepesek, forgatas, tukrozes, van_szerkesztese, felirat) = olvasat
            .dokumentum
            .as_deref()
            .zip(nev)
            .and_then(|(ini, nev)| {
                let szakasz = ini.section(nev)?;
                let mezok = photo_fields(ini, nev);
                let lanc = mezok.filters.unwrap_or_default();
                let lepesek = tenyleges_lepesek(lanc, szakasz.get("crop"));
                // A PicasaPy `model_helpers._has_edits` szerint a nem üres `filters=` dönt;
                // a sima `rotate=` és `flipped=` nem számít szerkesztésnek.
                let van_szerkesztese = !lanc.trim().is_empty();
                Some((
                    lepesek,
                    mezok.rotate_steps,
                    mezok.flip_flags,
                    van_szerkesztese,
                    Felirat::olvas(szakasz),
                ))
            })
            .unwrap_or_default();
        let lanc_kulcs: String = lepesek
            .iter()
            .map(|lepes| format!("{}={};", lepes.nev, lepes.parameterek.join(",")))
            .collect();
        let mut kulcs = lanc_kulcs.clone();
        if forgatas != 0 {
            kulcs.push_str(&format!("r={forgatas};"));
        }
        if tukrozes != 0 {
            kulcs.push_str(&format!("fl={tukrozes};"));
        }
        kulcs.push_str(felirat.kulcs());
        let gyorstar_kulcs = lanc_kulcs + felirat.kulcs();
        Self {
            lepesek,
            gyorstar_kulcs,
            felirat,
            forgatas,
            tukrozes,
            van_szerkesztese,
            kulcs,
            ini: olvasat.ini.clone(),
        }
    }
}

/// Egy megjelenített kép: melyik ini-állapotból, milyen kulccsal és sarokjellel készült.
struct Figyelt {
    id: usize,
    foto: Foto,
    ini: Option<Ujjlenyomat>,
    kulcs: String,
    van_szerkesztese: bool,
}

#[derive(Default)]
struct Allapot {
    /// Mappánként az utoljára beolvasott ini.
    olvasatok: HashMap<PathBuf, Olvasat>,
    /// Mappánként a megjelenített képek, útvonal szerint.
    figyeltek: HashMap<PathBuf, HashMap<PathBuf, Figyelt>>,
    /// A figyelt képek útvonalai a legrégebben kérttől a legfrissebbig.
    sorrend: VecDeque<PathBuf>,
}

impl Allapot {
    fn nyilvantart(&mut self, mappa: &Path, figyelt: Figyelt) {
        let ut = figyelt.foto.ut.clone();
        let ismert = self
            .figyeltek
            .entry(mappa.to_path_buf())
            .or_default()
            .insert(ut.clone(), figyelt)
            .is_some();
        if ismert {
            self.sorrend.retain(|regi| regi != &ut);
        }
        self.sorrend.push_back(ut);
        while self.sorrend.len() > FIGYELT_HATAR {
            self.legregebbit_elenged();
        }
    }

    fn legregebbit_elenged(&mut self) {
        let Some(ut) = self.sorrend.pop_front() else {
            return;
        };
        let Some(mappa) = ut.parent() else {
            return;
        };
        if let Some(kepek) = self.figyeltek.get_mut(mappa) {
            kepek.remove(&ut);
            if kepek.is_empty() {
                self.figyeltek.remove(mappa);
            }
        }
    }
}

/// A bélyegkép-szálak közös tudása a szerkesztésekről.
#[derive(Default)]
pub(crate) struct Szerkesztesek {
    allapot: Mutex<Allapot>,
}

impl Szerkesztesek {
    pub(crate) fn uj() -> Self {
        Self::default()
    }

    /// Az áthelyezett mappa (#937) megjelenített képeit az új útvonalon figyeli tovább; az ini az
    /// új helyéről olvasódik újra.
    fn atir(&self, regi: &Path, uj: &Path) {
        let atirva = |ut: PathBuf| atirt_ut(&ut, regi, uj).unwrap_or(ut);
        let mut allapot = self.zar();
        allapot.figyeltek = std::mem::take(&mut allapot.figyeltek)
            .into_iter()
            .map(|(mappa, kepek)| {
                let kepek = kepek
                    .into_iter()
                    .map(|(ut, mut figyelt)| {
                        let ut = atirva(ut);
                        figyelt.foto.ut.clone_from(&ut);
                        (ut, figyelt)
                    })
                    .collect();
                (atirva(mappa), kepek)
            })
            .collect();
        allapot.sorrend = std::mem::take(&mut allapot.sorrend)
            .into_iter()
            .map(atirva)
            .collect();
        allapot
            .olvasatok
            .retain(|mappa, _| !mappa.starts_with(regi));
    }

    /// A kép mostani szerkesztése; az olvashatatlan vagy sérült ini nem szerkeszt.
    pub(crate) fn olvas(&self, ut: &Path) -> Szerkesztes {
        let olvasat = ut.parent().and_then(|mappa| self.mappa_olvasat(mappa));
        Szerkesztes::uj(&olvasat.unwrap_or_default(), ut)
    }

    /// Nyilvántartja a megjelenített képet, hogy a figyelő észrevegye a változását.
    pub(crate) fn figyel(&self, id: usize, foto: &Foto, szerkesztes: &Szerkesztes) {
        let Some(mappa) = foto.ut.parent() else {
            return;
        };
        let figyelt = Figyelt {
            id,
            foto: foto.clone(),
            ini: szerkesztes.ini.clone(),
            kulcs: szerkesztes.kulcs.clone(),
            van_szerkesztese: szerkesztes.van_szerkesztese,
        };
        self.zar().nyilvantart(mappa, figyelt);
    }

    /// Csak akkor futtatja a `tegyed`-et, ha a kép nyilvántartott kulcsa és sarokjele még a
    /// megadott. A zár alatt fut, így elavult kép nem előzheti meg a frisset.
    pub(crate) fn ha_ervenyes<R>(
        &self,
        ut: &Path,
        kulcs: &str,
        van_szerkesztese: bool,
        tegyed: impl FnOnce() -> R,
    ) -> Option<R> {
        let allapot = self.zar();
        let figyelt = ut
            .parent()
            .and_then(|mappa| allapot.figyeltek.get(mappa))
            .and_then(|kepek| kepek.get(ut));
        figyelt
            .is_none_or(|f| f.kulcs == kulcs && f.van_szerkesztese == van_szerkesztese)
            .then(tegyed)
    }

    /// Az ini változása óta más szerkesztésű megjelenített képek munkái; mindegyik egyszer jön.
    pub(crate) fn valtozasok(&self) -> Vec<Munka> {
        let mappak: Vec<PathBuf> = self.zar().figyeltek.keys().cloned().collect();
        mappak
            .iter()
            .flat_map(|mappa| self.mappa_valtozasai(mappa))
            .collect()
    }

    fn mappa_valtozasai(&self, mappa: &Path) -> Vec<Munka> {
        let most = ujjlenyomat(mappa);
        let valtozott = self
            .zar()
            .figyeltek
            .get(mappa)
            .is_some_and(|kepek| kepek.values().any(|figyelt| figyelt.ini != most));
        // az eltűnt vagy el nem érhető mappa a mappafigyelő dolga, a képei maradnak
        if !valtozott || !mappa.is_dir() {
            return Vec::new();
        }
        // az éppen nem olvasható ini a következő körben újra sorra kerül
        let Some(olvasat) = self.mappa_olvasat(mappa) else {
            return Vec::new();
        };
        let mut allapot = self.zar();
        let Some(kepek) = allapot.figyeltek.get_mut(mappa) else {
            return Vec::new();
        };
        let mut munkak = Vec::new();
        for figyelt in kepek.values_mut().filter(|f| f.ini != olvasat.ini) {
            let uj = Szerkesztes::uj(&olvasat, &figyelt.foto.ut);
            figyelt.ini = uj.ini;
            if figyelt.kulcs != uj.kulcs || figyelt.van_szerkesztese != uj.van_szerkesztese {
                figyelt.kulcs = uj.kulcs;
                figyelt.van_szerkesztese = uj.van_szerkesztese;
                munkak.push(Munka {
                    id: figyelt.id,
                    foto: figyelt.foto.clone(),
                    mutat: true,
                });
            }
        }
        munkak
    }

    /// A mappa ini fájlja a gyorsítótárból vagy a lemezről; `None`, ha van, de nem olvasható.
    fn mappa_olvasat(&self, mappa: &Path) -> Option<Olvasat> {
        let ini = ujjlenyomat(mappa);
        if let Some(olvasat) = self.zar().olvasatok.get(mappa).filter(|o| o.ini == ini) {
            return Some(olvasat.clone());
        }
        let dokumentum = match &ini {
            Some(ujj) => {
                let bajtok = std::fs::read(mappa.join(ujj.nev)).ok()?;
                IniDocument::parse(&bajtok).ok().map(Arc::new)
            }
            None => None,
        };
        let olvasat = Olvasat { ini, dokumentum };
        self.zar()
            .olvasatok
            .insert(mappa.to_path_buf(), olvasat.clone());
        Some(olvasat)
    }

    fn zar(&self) -> MutexGuard<'_, Allapot> {
        self.allapot.lock().unwrap_or_else(PoisonError::into_inner)
    }
}

/// A szerkesztett bélyegkép gyorstárfájlja; szerkesztés nélkül a szokásos név.
pub(crate) fn gyorstar_ut(foto: &Foto, gyorstar: &Path, szerkesztes: &Szerkesztes) -> PathBuf {
    belyegkep::gyorstar_ut_lanccal(
        gyorstar,
        &foto.ut,
        foto.meret,
        foto.mtime_ns,
        &szerkesztes.gyorstar_kulcs,
    )
}

/// A visszavonás az eredeti másolat fájlidejét adja a képnek: azonos méretnél és időnél a
/// lemezes gyorstár más tartalomról készült képet adhatna, ezért a mostani kulcs törlődik.
pub(crate) fn elavult_belyegek_torlese(ut: &Path, gyorstar: &Path) {
    let Ok(adat) = std::fs::metadata(ut) else {
        return;
    };
    let foto = Foto {
        ut: ut.to_path_buf(),
        meret: adat.len(),
        mtime_ns: pr_scan::modositasi_ido_ns(&adat),
    };
    let szerkesztes = Szerkesztesek::uj().olvas(ut);
    // mindkét szint törlődik, különben a nagy szint elavult képet adna vissza
    for cel in [
        gyorstar_ut(&foto, gyorstar, &szerkesztes),
        belyegkep::gyorstar_ut(gyorstar, ut, foto.meret, foto.mtime_ns),
    ] {
        // a hiányzó bejegyzés törlése nem hiba
        drop(std::fs::remove_file(pr_thumbs::szintek::nagy_szint_utja(
            &cel,
        )));
        drop(std::fs::remove_file(cel));
    }
}

/// A kép bélyegképe a szerkesztéssel, felirattal, forgatással és tükrözéssel; ha a renderelés
/// elhasal, a nyers kép jön.
pub(crate) fn belyegkep_szerkesztve(
    foto: &Foto,
    gyorstar: &Path,
    szerkesztes: &Szerkesztes,
    cache_hiba: impl FnOnce(&str),
) -> Result<Pixelek, String> {
    belyegkep_szerkesztve_dekoderrel(foto, gyorstar, szerkesztes, None, cache_hiba)
}

/// Mint a [`belyegkep_szerkesztve`], cserélhető videó dekóder-paranccsal: a
/// szerkesztetlen bélyegkép útján a megadott parancs fut `ffmpeg` helyett.
pub(crate) fn belyegkep_szerkesztve_dekoderrel(
    foto: &Foto,
    gyorstar: &Path,
    szerkesztes: &Szerkesztes,
    dekoder: Option<&Path>,
    cache_hiba: impl FnOnce(&str),
) -> Result<Pixelek, String> {
    if szerkesztes.gyorstar_kulcs.is_empty() {
        let kep = belyegkep::betolt_vagy_keszit_dekoderrel(
            &foto.ut,
            foto.meret,
            foto.mtime_ns,
            gyorstar,
            dekoder,
            cache_hiba,
        )?;
        return Ok(forgat_es_tukroz(
            kep,
            szerkesztes.forgatas,
            szerkesztes.tukrozes,
        ));
    }
    let kep = belyegkep::betolt_vagy_keszit_szerkesztve(
        &foto.ut,
        foto.meret,
        foto.mtime_ns,
        gyorstar,
        &szerkesztes.gyorstar_kulcs,
        |kep, arany| {
            catch_unwind(AssertUnwindSafe(|| {
                let kep = alkalmaz_vagassal(&szerkesztes.lepesek, &kep, arany);
                szerkesztes.felirat.rajzol(kep)
            }))
            .ok()
        },
        cache_hiba,
    )?;
    Ok(forgat_es_tukroz(
        kep,
        szerkesztes.forgatas,
        szerkesztes.tukrozes,
    ))
}

/// A PicasaPy `thumbnail_provider_render._render` sorrendje szerint előbb a 90 fokos
/// forgatások, utána a vízszintes/függőleges tükrözés a kész kis bélyegképen. A néző és a
/// diavetítés tükrözés nélkül ugyanezt használja (#683).
pub(crate) fn forgat_es_tukroz(kep: Pixelek, forgatas: u32, tukrozes: u8) -> Pixelek {
    let forgatas = forgatas % 4;
    let tukrozes = tukrozes & 0b11;
    if forgatas == 0 && tukrozes == 0 {
        return kep;
    }
    if kep.rgb.len()
        != (kep.szel as usize)
            .saturating_mul(kep.mag as usize)
            .saturating_mul(3)
    {
        return kep;
    }
    let Some(mut img) = RgbImage::from_raw(kep.szel, kep.mag, kep.rgb) else {
        return Pixelek {
            szel: 0,
            mag: 0,
            rgb: Vec::new(),
        };
    };
    img = match forgatas {
        1 => imageops::rotate90(&img),
        2 => imageops::rotate180(&img),
        3 => imageops::rotate270(&img),
        _ => img,
    };
    if tukrozes & 1 != 0 {
        imageops::flip_horizontal_in_place(&mut img);
    }
    if tukrozes & 2 != 0 {
        imageops::flip_vertical_in_place(&mut img);
    }
    img.into()
}

/// Minden futó nyilvántartás átírja az áthelyezett mappa képeit.
pub(crate) fn mappat_atir(regi: &Path, uj: &Path) {
    let mut futok = FUTOK.lock().unwrap_or_else(PoisonError::into_inner);
    futok.retain(|gyenge| gyenge.strong_count() > 0);
    for szerkesztesek in futok.iter().filter_map(Weak::upgrade) {
        szerkesztesek.atir(regi, uj);
    }
}

type Munkak = Arc<Sorban<Munka>>;

pub fn indit_belyegkep_szalak(db: usize, munkak: &Munkak, ki: &Sender<Eredmeny>, gyorstar: &Path) {
    indit_belyegkep_szalak_dekoderrel(db, munkak, ki, gyorstar, None)
}

/// Mint az [`indit_belyegkep_szalak`], cserélhető videó dekóder-paranccsal.
pub fn indit_belyegkep_szalak_dekoderrel(
    db: usize,
    munkak: &Munkak,
    ki: &Sender<Eredmeny>,
    gyorstar: &Path,
    dekoder: Option<PathBuf>,
) {
    let szerkesztesek = Arc::new(Szerkesztesek::uj());
    indit_figyelo(Arc::downgrade(&szerkesztesek), Arc::clone(munkak));
    for _ in 0..db {
        let (munkak, ki, gyorstar) = (Arc::clone(munkak), ki.clone(), gyorstar.to_path_buf());
        let dekoder = dekoder.clone();
        let szerkesztesek = Arc::clone(&szerkesztesek);
        std::thread::spawn(move || {
            prioritas::sajat_szal(prioritas::HATTER);
            loop {
                let Munka { id, foto, mutat } = munkak.kivesz();
                let szerkesztes = szerkesztesek.olvas(&foto.ut);
                if mutat {
                    szerkesztesek.figyel(id, &foto, &szerkesztes);
                } else if gyorstar_ut(&foto, &gyorstar, &szerkesztes).exists() {
                    continue;
                }
                let eredmeny = belyegkep_szerkesztve_dekoderrel(
                    &foto,
                    &gyorstar,
                    &szerkesztes,
                    dekoder.as_deref(),
                    naplo,
                );
                // a videót a bélyegkép dekóder időtúllépése jelöli sérültnek, a PicasaPy szerint
                let idotullepes = eredmeny
                    .as_ref()
                    .is_err_and(|e| pr_thumbs::belyegkep::video_idotullepes(e));
                let kep = eredmeny
                    .map_err(|e| naplo(&format!("belyegkep-hiba: {e}")))
                    .ok();
                if !mutat {
                    continue;
                }
                let ut = foto.ut.clone();
                let szerkesztett = szerkesztes.van_szerkesztese();
                let serult =
                    kep.is_none() && (idotullepes || crate::serult_kep::forras_serult(&ut));
                let elkuldve =
                    szerkesztesek.ha_ervenyes(&ut, szerkesztes.kulcs(), szerkesztett, || {
                        ki.send(Eredmeny::Belyegkep {
                            id,
                            foto,
                            kep,
                            szerkesztett,
                        })
                        .is_ok()
                    });
                crate::serult_kep::jelent(&ki, serult && elkuldve == Some(true), ut);
                // a felület bezárult
                if elkuldve == Some(false) {
                    break;
                }
            }
        });
    }
}

/// Másodpercenként sorba teszi a megváltozott szerkesztésű képeket, amíg a szálak élnek.
pub(crate) fn indit_figyelo(figyelt: Weak<Szerkesztesek>, munkak: Arc<Sorban<Munka>>) {
    let mut futok = FUTOK.lock().unwrap_or_else(PoisonError::into_inner);
    futok.retain(|gyenge| gyenge.strong_count() > 0);
    futok.push(figyelt.clone());
    drop(futok);
    std::thread::spawn(move || {
        prioritas::sajat_szal(prioritas::HATTER);
        loop {
            std::thread::sleep(FIGYELES);
            let Some(szerkesztesek) = figyelt.upgrade() else {
                break;
            };
            for munka in szerkesztesek.valtozasok() {
                munkak.surgos(munka);
            }
        }
    });
}

#[cfg(test)]
#[path = "belyeg_szerkesztes_tesztek.rs"]
mod tesztek;

#[cfg(test)]
#[path = "belyeg_felirat_813_tesztek.rs"]
mod felirat_813;
#[cfg(test)]
mod nyilvantartas_tesztek {
    use super::*;
    #[test]
    fn a_megszunt_belyegkepszal_nyilvantartasa_regisztralasnal_urul() {
        let munkak = Arc::new(Sorban::uj());
        let halott = Arc::downgrade(&Arc::new(Szerkesztesek::uj()));
        indit_figyelo(halott.clone(), Arc::clone(&munkak));
        let elo = Arc::new(Szerkesztesek::uj());
        let elo_gyenge = Arc::downgrade(&elo);
        indit_figyelo(elo_gyenge.clone(), munkak);
        {
            let futok = FUTOK.lock().unwrap_or_else(PoisonError::into_inner);
            assert!(!futok.iter().any(|gyenge| Weak::ptr_eq(gyenge, &halott)));
            assert!(futok.iter().any(|gyenge| Weak::ptr_eq(gyenge, &elo_gyenge)));
        }
        let halott2 = Arc::downgrade(&Arc::new(Szerkesztesek::uj()));
        FUTOK
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .push(halott2.clone());
        mappat_atir(Path::new("regi"), Path::new("uj"));
        let futok = FUTOK.lock().unwrap_or_else(PoisonError::into_inner);
        assert!(!futok.iter().any(|gyenge| Weak::ptr_eq(gyenge, &halott2)));
        assert!(futok.iter().any(|gyenge| Weak::ptr_eq(gyenge, &elo_gyenge)));
    }
}
