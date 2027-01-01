//! Az importálás panel háttérszálon futó lemez- és dekódolási műveletei (#629).

use std::collections::{HashMap, HashSet};
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::Sender;
use std::sync::{Arc, Condvar, Mutex};
use std::time::{Duration, Instant, UNIX_EPOCH};

use pr_ini::iras::dokumentum_frissit;
use pr_scan::fajltipusok::{media_fajta, Fajta};
use pr_scan::modositasi_ido_ns;
use pr_thumbs::belyegkep::{dekodol_tajolva, kicsinyit};

use crate::importalas::{ervenyes_mappanev, Elnevezes, Forras, Jelolt, MasolasUtan, Meghajto};
use crate::importalas_felulet_beallitas::{ImportBeallitasok, MediaSzuro};
use crate::mappalista_nezet::RendszerMappak;
use crate::naplo;
use crate::picasa_atvetel_felulet::figyelt_mappak_mentese;

/// A PicasaPy figyelmeztetése, ha egy másolási hiba miatt a forrás törlése elmarad.
const FORRAS_ERINTETLEN: &str =
    "Mivel legalább egy kép másolása nem sikerült, a forrásfájlok érintetlenek maradtak.";
/// Ennyi hibasor jelenik meg (PicasaPy `_IMPORT_FAILED_DETAILS_LIMIT`).
const HIBASOR_KORLAT: usize = 5;
/// A PicasaPy hibaüzenete, ha a forrásfájlok nem férnek el a célban.
pub(crate) const NINCS_ELEG_HELY: &str =
    "Sajnáljuk, nincs elég szabad lemezhely a képek biztonságos letöltéséhez.";

#[path = "importalas_felulet_fajlok.rs"]
mod fajlok;
#[path = "importalas_felulet_kiserok.rs"]
mod kiserok;
pub(crate) use fajlok::{szabad_bajt, van_eleg_hely};

#[derive(Debug, Clone)]
pub(crate) struct BeolvasottTetel {
    pub(crate) utvonal: PathBuf,
    pub(crate) datum_mappa: String,
    pub(crate) masodpeldany: bool,
}

#[derive(Debug, Clone)]
pub(crate) struct BeolvasasiEredmeny {
    pub(crate) tetelek: Vec<BeolvasottTetel>,
    pub(crate) idegen: usize,
    pub(crate) torlendo_fajlok: Vec<PathBuf>,
}

impl BeolvasasiEredmeny {
    pub(crate) fn jeloltek(&self) -> Vec<Jelolt> {
        self.tetelek
            .iter()
            .map(|t| Jelolt::uj(&t.utvonal.to_string_lossy(), t.masodpeldany))
            .collect()
    }
}

/// A futó importálás kilépéskori megvárása (#777): a PicasaPy `wait_for_all_background_workers`
/// mintájára az aktuális fájl, az ini és a figyelt mappák kiírása megvárható kilépéskor.
#[derive(Clone, Default)]
pub(crate) struct ImportVarakozas(Arc<(Mutex<usize>, Condvar)>);

pub(crate) struct ImportFutasiOr(ImportVarakozas);

impl Drop for ImportFutasiOr {
    fn drop(&mut self) {
        let (zar, jelzo) = &*self.0 .0;
        if let Ok(mut db) = zar.lock() {
            *db = db.saturating_sub(1);
            if *db == 0 {
                jelzo.notify_all();
            }
        }
    }
}

impl ImportVarakozas {
    pub(crate) fn feliratkozik(&self) -> ImportFutasiOr {
        let (zar, _) = &*self.0;
        if let Ok(mut db) = zar.lock() {
            *db += 1;
        }
        ImportFutasiOr(self.clone())
    }

    pub(crate) fn varj_kilepeskor(&self, hatarido: Duration) -> Option<bool> {
        let (zar, jelzo) = &*self.0;
        let mut db = zar.lock().ok()?;
        if *db == 0 {
            return None;
        }
        let hatar = Instant::now() + hatarido;
        loop {
            if *db == 0 {
                return Some(true);
            }
            let maradek = hatar.saturating_duration_since(Instant::now());
            if maradek.is_zero() {
                return Some(false);
            }
            let Ok((uj_db, _)) = jelzo.wait_timeout(db, maradek) else {
                return Some(false);
            };
            db = uj_db;
        }
    }
}

#[derive(Debug, Clone)]
pub(crate) struct ImportMasolando {
    pub(crate) forras: PathBuf,
    pub(crate) datum_mappa: String,
    pub(crate) forgatas: u8,
    pub(crate) csillagos: bool,
}

#[derive(Debug, Clone)]
pub(crate) struct ImportVegrehajtasiKerelem {
    pub(crate) generacio: u64,
    pub(crate) fo_gyoker: PathBuf,
    pub(crate) gyorstar: Option<PathBuf>,
    pub(crate) cel_gyoker: PathBuf,
    pub(crate) elnevezes: Elnevezes,
    pub(crate) kezi_mappanev: String,
    pub(crate) mai_datum: String,
    pub(crate) atmeretezes_hatar: u32,
    pub(crate) masolas_utan: MasolasUtan,
    pub(crate) forras_torolheto: bool,
    pub(crate) tetelek: Vec<ImportMasolando>,
    pub(crate) torlendo_fajlok: Vec<PathBuf>,
    /// A cél meghajtóján szabad bájtok; `None`, ha nem állapítható meg.
    pub(crate) szabad_hely: fn(&Path) -> Option<u64>,
}

pub(crate) enum ImportMunkaEsemeny {
    BeallitasBetoltve {
        beallitas: ImportBeallitasok,
        meghajtok: Vec<Meghajto>,
    },
    MeghajtokFrissitve {
        meghajtok: Vec<Meghajto>,
    },
    BeolvasasKesz {
        generacio: u64,
        eredmeny: Result<BeolvasasiEredmeny, String>,
    },
    BelyegDekodolva {
        generacio: u64,
        utvonal: String,
        szel: u32,
        mag: u32,
        rgb: Vec<u8>,
    },
    NagyKepDekodolva {
        generacio: u64,
        utvonal: String,
        szel: u32,
        mag: u32,
        rgb: Vec<u8>,
    },
    ImportHalad {
        generacio: u64,
        kesz: usize,
        osszes: usize,
        bajt_per_mp: f64,
    },
    ImportKesz {
        generacio: u64,
        cel_gyoker: PathBuf,
        masolt: usize,
        hibas: usize,
        hiba_reszletek: Vec<String>,
        gyoker_frissitve: bool,
    },
    TallozottForrasMappa(Result<Option<PathBuf>, String>),
    TallozottForrasFajlok(Result<Vec<PathBuf>, String>),
    TallozottCelMappa(Result<Option<PathBuf>, String>),
}

pub(crate) fn rendszermappak_alap() -> RendszerMappak {
    crate::beallitas_tar::rendszermappak_feloldasa()
}

fn szuro_elfogad(ut: &Path, szuro: MediaSzuro) -> bool {
    match media_fajta(ut) {
        Some(Fajta::Foto | Fajta::Nyers) => true,
        Some(Fajta::Video) => matches!(szuro, MediaSzuro::KepekEsFilmek | MediaSzuro::Osszes),
        None => false,
    }
}

/// Összegyűjti a már könyvtárban lévő médiafájlok méret szerinti térképét a duplikátum-ellenőrzéshez.
/// A betöltött lista albumnézetben csak az album képeit adja, ezért az index minden mappája
/// mindig hozzáadódik (PicasaPy: a teljes index).
pub(crate) fn konyvtar_fajlok_meretbol(
    betoltott_utak: &[PathBuf],
    gyorstar: Option<&Path>,
) -> HashMap<u64, Vec<PathBuf>> {
    let mut egyediek: HashSet<PathBuf> = betoltott_utak.iter().cloned().collect();
    if let Some(gyorstar) = gyorstar {
        egyediek.extend(index_kepei(&gyorstar.join("index.sqlite")));
    }
    let mut meretek: HashMap<u64, Vec<PathBuf>> = HashMap::new();
    for ut in egyediek {
        if let Ok(adat) = fs::metadata(&ut) {
            if adat.is_file() {
                meretek.entry(adat.len()).or_default().push(ut);
            }
        }
    }
    meretek
}

/// Az index összes képének útja; hiányzó vagy olvashatatlan indexnél üres.
fn index_kepei(index_ut: &Path) -> Vec<PathBuf> {
    if !index_ut.is_file() {
        return Vec::new();
    }
    let olvas = || {
        let index = pr_index::Index::megnyit(index_ut)?;
        let mut utak = Vec::new();
        for mappa in index.mappak()? {
            utak.extend(index.kepek(&mappa.ut)?.into_iter().map(|kep| kep.ut));
        }
        Ok::<_, pr_index::Hiba>(utak)
    };
    olvas().unwrap_or_else(|hiba| {
        naplo(&format!(
            "import: a könyvtár indexe nem olvasható, a másodpéldányok keresése hiányos: {hiba}"
        ));
        Vec::new()
    })
}

fn azonos_tartalmu_fajl(
    uj: &Path,
    uj_meret: u64,
    konyvtar_meretek: &HashMap<u64, Vec<PathBuf>>,
    konyvtar_gyors: &mut HashMap<PathBuf, Option<u64>>,
    konyvtar_sha: &mut HashMap<PathBuf, Option<[u8; 32]>>,
) -> bool {
    let Some(azonos_meretuek) = konyvtar_meretek.get(&uj_meret) else {
        return false;
    };
    // a 0 bájtos fájlnak nincs gyorskulcsa: a PicasaPy ekkor is összeveti, a teljes hash dönt
    let forras_gyors = crate::munkasok::kereso_szal::picasa_gyorskulcs(uj);
    let mut forras_sha: Option<Option<[u8; 32]>> = None;
    for jelolt in azonos_meretuek {
        let cel_gyors = *konyvtar_gyors
            .entry(jelolt.clone())
            .or_insert_with(|| crate::munkasok::kereso_szal::picasa_gyorskulcs(jelolt));
        if cel_gyors != forras_gyors {
            continue;
        }
        let uj_sha = *forras_sha.get_or_insert_with(|| {
            fs::read(uj)
                .ok()
                .map(|b| crate::gyujtemeny_jelszo::sha256(&b))
        });
        let cel_sha = *konyvtar_sha.entry(jelolt.clone()).or_insert_with(|| {
            fs::read(jelolt)
                .ok()
                .map(|b| crate::gyujtemeny_jelszo::sha256(&b))
        });
        if uj_sha.is_some() && uj_sha == cel_sha {
            return true;
        }
    }
    false
}

/// Egy beolvasott fájl a dátummappa megállapítása előtt.
struct Talalat {
    ut: PathBuf,
    mtime_ns: i128,
    masodpeldany: bool,
}

/// A felvétel napja a fájl tartalmából. A filmben nincs olvasható készítési idő: a több gigabájtos
/// fájlt nem olvassa be.
fn felveteli_nap(ut: &Path) -> Option<String> {
    let film = media_fajta(ut) == Some(Fajta::Video);
    let bajtok = (!film).then(|| fs::read(ut).ok()).flatten()?;
    datum_szovegbol(pr_meta::olvas(&bajtok).keszitve.as_ref()?)
}

fn modositas_mp(mtime_ns: i128) -> Option<i64> {
    (mtime_ns > 0)
        .then(|| i64::try_from(mtime_ns / 1_000_000_000).ok())
        .flatten()
}

fn napi_mappa(mp: i64, eltolas_mp: i64) -> Option<String> {
    let ido = UNIX_EPOCH.checked_add(Duration::from_secs(u64::try_from(mp).ok()?))?;
    let datum = crate::idorend_kartyak::helyi_most(ido, eltolas_mp)?;
    Some(format!(
        "{:04}-{:02}-{:02}",
        datum.ev(),
        datum.ho(),
        datum.nap()
    ))
}

/// A tételek a dátummappájukkal, útvonal szerint rendezve: a felvételi nap, különben a módosítási
/// idő a fájl saját dátumához tartozó eltolással. A `kulso` legfeljebb egyszer fut.
fn datumozott_tetelek(
    talalatok: Vec<Talalat>,
    helyi_eltolas_mp: i64,
    zona: impl Fn(i64) -> Option<i32>,
    kulso: impl FnOnce(&[i64]) -> Vec<Option<i32>>,
) -> Vec<BeolvasottTetel> {
    let napok: Vec<(Talalat, Option<String>)> = talalatok
        .into_iter()
        .map(|t| {
            let nap = felveteli_nap(&t.ut);
            (t, nap)
        })
        .collect();
    let idok: Vec<i64> = napok
        .iter()
        .filter(|(_, nap)| nap.is_none())
        .filter_map(|(t, _)| modositas_mp(t.mtime_ns))
        .collect();
    let eltolasok = idozona::eltolasok(&idok, zona, kulso);
    let modositas_napja = |mtime_ns: i128| {
        let mp = modositas_mp(mtime_ns)?;
        let eltolas = eltolasok.get(&mp).map(|&e| i64::from(e));
        napi_mappa(mp, eltolas.unwrap_or(helyi_eltolas_mp))
    };
    let mut tetelek: Vec<BeolvasottTetel> = napok
        .into_iter()
        .map(|(t, nap)| BeolvasottTetel {
            datum_mappa: nap
                .or_else(|| modositas_napja(t.mtime_ns))
                .unwrap_or_else(|| "Ismeretlen dátum".to_owned()),
            utvonal: t.ut,
            masodpeldany: t.masodpeldany,
        })
        .collect();
    tetelek.sort_by(|a, b| a.utvonal.cmp(&b.utvonal));
    tetelek
}

fn datum_szovegbol(szoveg: &str) -> Option<String> {
    let tisztitott = szoveg.trim().replace(':', "-");
    let reszek: Vec<&str> = tisztitott.split([' ', 'T']).next()?.split('-').collect();
    if reszek.len() >= 3 {
        let ev: u16 = reszek[0].parse().ok()?;
        let ho: u8 = reszek[1].parse().ok()?;
        let nap: u8 = reszek[2].parse().ok()?;
        if (1900..=2100).contains(&ev) && (1..=12).contains(&ho) && (1..=31).contains(&nap) {
            return Some(format!("{ev:04}-{ho:02}-{nap:02}"));
        }
    }
    None
}

/// Beolvassa a kiválasztott forrást háttérszálon: jelöltek, idegen fájlok, dátum és duplikátumok.
pub(crate) fn beolvas_forrast(
    forras: &Forras,
    szuro: MediaSzuro,
    helyi_eltolas_mp: i64,
    konyvtar_meretek: &HashMap<u64, Vec<PathBuf>>,
) -> Result<BeolvasasiEredmeny, String> {
    beolvas_forrast_zonaval(
        forras,
        szuro,
        helyi_eltolas_mp,
        konyvtar_meretek,
        pr_index::helyi_eltolas,
        idozona::rendszer_eltolasok,
    )
}

/// A `beolvas_forrast` a zónafájl és a külső kérdés megadásával.
fn beolvas_forrast_zonaval(
    forras: &Forras,
    szuro: MediaSzuro,
    helyi_eltolas_mp: i64,
    konyvtar_meretek: &HashMap<u64, Vec<PathBuf>>,
    zona: impl Fn(i64) -> Option<i32>,
    kulso: impl FnOnce(&[i64]) -> Vec<Option<i32>>,
) -> Result<BeolvasasiEredmeny, String> {
    let mut konyvtar_gyors = HashMap::new();
    let mut konyvtar_sha = HashMap::new();

    match forras {
        Forras::Nincs => Ok(BeolvasasiEredmeny {
            tetelek: Vec::new(),
            idegen: 0,
            torlendo_fajlok: Vec::new(),
        }),
        Forras::Fajlok(utak) if utak.iter().all(|ut| ut.trim().is_empty()) => {
            // üres kijelölés üzenettel hibázik, ahogy a PicasaPy `scanFiles` teszi (#4596)
            Err("Előbb válassz forrásmappát.".to_owned())
        }
        Forras::Fajlok(utak) => {
            let mut latott = HashSet::new();
            let mut talalatok = Vec::new();
            for nyers in utak {
                let ut = PathBuf::from(nyers);
                if !latott.insert(ut.clone()) || !szuro_elfogad(&ut, szuro) {
                    continue;
                }
                let Ok(adat) = fs::metadata(&ut) else {
                    continue;
                };
                if !adat.is_file() {
                    continue;
                }
                let masodpeldany = azonos_tartalmu_fajl(
                    &ut,
                    adat.len(),
                    konyvtar_meretek,
                    &mut konyvtar_gyors,
                    &mut konyvtar_sha,
                );
                talalatok.push(Talalat {
                    mtime_ns: modositasi_ido_ns(&adat),
                    ut,
                    masodpeldany,
                });
            }
            let tetelek = datumozott_tetelek(talalatok, helyi_eltolas_mp, zona, kulso);
            let torlendo_fajlok = tetelek.iter().map(|t| t.utvonal.clone()).collect();
            Ok(BeolvasasiEredmeny {
                tetelek,
                idegen: 0,
                torlendo_fajlok,
            })
        }
        Forras::Mappa(_) | Forras::Meghajto(_) | Forras::Elozmeny(_) | Forras::Wia(_) => {
            let Some(ut) = forras.utvonal_szoveg() else {
                return Ok(BeolvasasiEredmeny {
                    tetelek: Vec::new(),
                    idegen: 0,
                    torlendo_fajlok: Vec::new(),
                });
            };
            let gyoker = Path::new(&ut);
            if !gyoker.is_dir() {
                return Err(format!("A forrásmappa nem érhető el: {}", gyoker.display()));
            }
            let bejaras = pr_scan::fa_beolvas_hibaval(gyoker);
            // A bejárás az üres és a csak idegen fájlt tartalmazó gyökeret is ismeretlen részfának
            // jelzi; az itt nem hiba, hanem üres találat (PicasaPy `scan_source_detailed`). Hiba
            // csak az, ha a mappa nem listázható.
            if bejaras.mappak.is_empty() && fs::read_dir(gyoker).is_err() {
                return Err(format!("A forrásmappa nem olvasható: {}", gyoker.display()));
            }
            let mut talalatok = Vec::new();
            let mut idegen = 0usize;

            for mappa in &bejaras.mappak {
                let mut media_nevek = HashSet::new();
                for foto in &mappa.fotok {
                    if !szuro_elfogad(&foto.ut, szuro) {
                        continue;
                    }
                    if let Some(nev) = foto
                        .ut
                        .file_name()
                        .map(|n| n.to_string_lossy().into_owned())
                    {
                        media_nevek.insert(nev);
                    }
                    let masodpeldany = azonos_tartalmu_fajl(
                        &foto.ut,
                        foto.meret,
                        konyvtar_meretek,
                        &mut konyvtar_gyors,
                        &mut konyvtar_sha,
                    );
                    talalatok.push(Talalat {
                        ut: foto.ut.clone(),
                        mtime_ns: foto.mtime_ns,
                        masodpeldany,
                    });
                }
                // az idegen és a szűrő által kihagyott fájlokat csak megszámolja (a figyelmeztetéshez,
                // PicasaPy `scan_source_detailed`): törölni nem szabad őket
                if let Ok(bejar) = fs::read_dir(&mappa.ut) {
                    for bejegyzes in bejar.filter_map(Result::ok) {
                        if !bejegyzes.file_type().is_ok_and(|t| t.is_file()) {
                            continue;
                        }
                        let nev = bejegyzes.file_name().to_string_lossy().into_owned();
                        if !media_nevek.contains(&nev) {
                            idegen += 1;
                        }
                    }
                }
            }
            let tetelek = datumozott_tetelek(talalatok, helyi_eltolas_mp, zona, kulso);
            // A „Mindent töröl a kártyáról” csak a beolvasott médiajelölteket viszi el (PicasaPy
            // `all_candidates`): sem az idegen fájlt, sem a szűrő által kihagyott filmet.
            let torlendo_fajlok = tetelek.iter().map(|t| t.utvonal.clone()).collect();
            Ok(BeolvasasiEredmeny {
                tetelek,
                idegen,
                torlendo_fajlok,
            })
        }
    }
}

/// Dekódol egy forrásképet a kívánt maximális dobozméretbe és forgatással (háttérszálon hívandó).
pub(crate) fn dekodol_kep_dobozba(
    ut: &Path,
    max_oldal: u32,
    forgatas: u8,
) -> Option<(u32, u32, Vec<u8>)> {
    let mut kep = dekodol_tajolva(ut, max_oldal.min(u32::from(u16::MAX)) as u16)
        .ok()
        .map(|kep| kicsinyit(kep, max_oldal, max_oldal))
        .or_else(|| helykitolto_kep(ut, max_oldal))?;
    kep = match forgatas % 4 {
        1 => image::imageops::rotate90(&kep),
        2 => image::imageops::rotate180(&kep),
        3 => image::imageops::rotate270(&kep),
        _ => kep,
    };
    let (szel, mag) = kep.dimensions();
    Some((szel, mag, kep.into_raw()))
}

/// Videóhoz és előnézet nélküli RAW-hoz a PicasaPy helykitöltője (`PLACEHOLDER_COLOR`,
/// `#e8e8e8`), ha nem dekódolható képkocka vagy beágyazott előnézet.
fn helykitolto_kep(ut: &Path, max_oldal: u32) -> Option<image::RgbImage> {
    matches!(media_fajta(ut), Some(Fajta::Nyers | Fajta::Video)).then(|| {
        let oldal = max_oldal.clamp(48, 144);
        image::RgbImage::from_pixel(oldal, oldal, image::Rgb([232, 232, 232]))
    })
}

fn ini_beallitasok_mentese(
    cel_mappa: &Path,
    beallitasok: &[(String, u8, bool)],
) -> Result<(), String> {
    if beallitasok.is_empty() {
        return Ok(());
    }
    let ini_ut = cel_mappa.join(".picasa.ini");
    let backuphash = crate::szerkeszto::aktualis_backuphash()
        .map_err(|e| format!("{} írási hiba: {e}", ini_ut.display()))?;
    dokumentum_frissit(&ini_ut, true, |doc| {
        let mut aktualis = doc.clone();
        for (fajlnev, forgatas, csillagos) in beallitasok {
            if *csillagos {
                aktualis = aktualis.ertek_beallitva(fajlnev, "star", "yes")?;
            }
            let forg = forgatas % 4;
            if forg != 0 {
                aktualis =
                    aktualis.ertek_beallitva(fajlnev, "rotate", &format!("rotate({forg})"))?;
                aktualis = aktualis.ertek_beallitva(fajlnev, "backuphash", &backuphash)?;
            }
        }
        Ok(aktualis)
    })
    .map(|_| ())
    .map_err(|e| format!("{} írási hiba: {e}", ini_ut.display()))
}

/// Lefuttatja a tényleges másolást, átméretezést, INI-írást és opcionális kártyatörlést háttérszálon.
#[cfg(test)]
pub(crate) fn vegrehajt_importot(
    kerelem: &ImportVegrehajtasiKerelem,
    esemeny_ki: &Sender<ImportMunkaEsemeny>,
) {
    vegrehajt_importot_megszakithato(kerelem, esemeny_ki, &AtomicBool::new(false));
}

/// A másolás után törlendő források. Megszakított importnál egy sem: a PicasaPy is csak a teljes
/// másolási ciklus után töröl.
fn torlendo_forrasok<'a>(
    kerelem: &'a ImportVegrehajtasiKerelem,
    megszakitva: bool,
    masolt_forrasok: &'a [PathBuf],
) -> &'a [PathBuf] {
    match kerelem.masolas_utan {
        _ if megszakitva => &[],
        MasolasUtan::Marad => &[],
        MasolasUtan::MasoltTorlese => masolt_forrasok,
        MasolasUtan::MindTorlese => &kerelem.torlendo_fajlok,
    }
}

/// Ugyanaz, mint [`vegrehajt_importot`], de kilépési kérésre két fájl között tisztán leáll (#777).
pub(crate) fn vegrehajt_importot_megszakithato(
    kerelem: &ImportVegrehajtasiKerelem,
    esemeny_ki: &Sender<ImportMunkaEsemeny>,
    megszakit: &AtomicBool,
) {
    vegrehajt_importot_belso(kerelem, esemeny_ki, megszakit, None);
}

#[cfg(test)]
pub(crate) type MasolasReszHorog = Arc<dyn Fn(&Path) + Send + Sync>;

#[cfg(test)]
pub(crate) fn vegrehajt_importot_horoggal(
    kerelem: &ImportVegrehajtasiKerelem,
    esemeny_ki: &Sender<ImportMunkaEsemeny>,
    megszakit: &AtomicBool,
    resz_horog: Option<&(dyn Fn(&Path) + Send + Sync)>,
) {
    vegrehajt_importot_belso(
        kerelem,
        esemeny_ki,
        megszakit,
        resz_horog.map(|h| h as &dyn Fn(&Path)),
    );
}

fn vegrehajt_importot_belso(
    kerelem: &ImportVegrehajtasiKerelem,
    esemeny_ki: &Sender<ImportMunkaEsemeny>,
    megszakit: &AtomicBool,
    resz_horog: Option<&dyn Fn(&Path)>,
) {
    // a kézi mappanév ellenőrzése az indításkor is érvényes, nem csak a gomb állapotában (#1116)
    if kerelem.elnevezes == Elnevezes::Kezi && !ervenyes_mappanev(&kerelem.kezi_mappanev) {
        let _ = esemeny_ki.send(ImportMunkaEsemeny::ImportKesz {
            generacio: kerelem.generacio,
            cel_gyoker: kerelem.cel_gyoker.clone(),
            masolt: 0,
            hibas: kerelem.tetelek.len(),
            hiba_reszletek: vec!["Érvénytelen mappanév.".to_owned()],
            gyoker_frissitve: false,
        });
        return;
    }
    let forrasok = kerelem.tetelek.iter().map(|t| t.forras.as_path());
    if !fajlok::van_eleg_hely(forrasok, &kerelem.cel_gyoker, kerelem.szabad_hely) {
        let _ = esemeny_ki.send(ImportMunkaEsemeny::ImportKesz {
            generacio: kerelem.generacio,
            cel_gyoker: kerelem.cel_gyoker.clone(),
            masolt: 0,
            hibas: kerelem.tetelek.len(),
            hiba_reszletek: vec![NINCS_ELEG_HELY.to_owned()],
            gyoker_frissitve: false,
        });
        return;
    }
    let osszes = kerelem.tetelek.len();
    let kezdet = Instant::now();
    let mut masolt_bajt = 0u64;
    let mut masolt = 0usize;
    let mut hibas = 0usize;
    let mut hiba_reszletek = Vec::new();
    let mut masolt_forrasok = Vec::new();
    let mut ini_mappankent: HashMap<PathBuf, Vec<(String, u8, bool)>> = HashMap::new();

    for (index, tetel) in kerelem.tetelek.iter().enumerate() {
        if megszakit.load(Ordering::Relaxed) {
            break;
        }
        let almappa = match kerelem.elnevezes {
            Elnevezes::Kezi => kerelem.kezi_mappanev.trim(),
            Elnevezes::Ma => &kerelem.mai_datum,
            Elnevezes::Datum => &tetel.datum_mappa,
        };
        let cel_mappa = kerelem.cel_gyoker.join(almappa);
        let eredmeny: Result<(), String> = (|| {
            fs::create_dir_all(&cel_mappa).map_err(|e| format!("{}: {e}", cel_mappa.display()))?;
            let (cel_ut, bajt) = fajlok::masol_a_mappaba(
                &cel_mappa,
                &tetel.forras,
                kerelem.atmeretezes_hatar,
                resz_horog,
            )?;
            masolt_bajt += bajt;
            if tetel.csillagos || tetel.forgatas % 4 != 0 {
                if let Some(nev) = cel_ut.file_name().map(|n| n.to_string_lossy().into_owned()) {
                    ini_mappankent.entry(cel_mappa.clone()).or_default().push((
                        nev,
                        tetel.forgatas,
                        tetel.csillagos,
                    ));
                }
            }
            Ok(())
        })();

        match eredmeny {
            Ok(()) => {
                masolt += 1;
                masolt_forrasok.push(tetel.forras.clone());
            }
            Err(ok) => {
                hibas += 1;
                hiba_reszletek.push(ok);
            }
        }

        let eltelt = kezdet.elapsed().as_secs_f64();
        let bajt_per_mp = if eltelt >= 0.05 && masolt_bajt > 0 {
            masolt_bajt as f64 / eltelt
        } else {
            0.0
        };
        let _ = esemeny_ki.send(ImportMunkaEsemeny::ImportHalad {
            generacio: kerelem.generacio,
            kesz: index + 1,
            osszes,
            bajt_per_mp,
        });
    }

    // Akinek a csillaga vagy a forgatása nem írható be, az hibás tétel, nem másolt: a két szám
    // együtt sosem több az összesnél. A másolat a célban marad.
    let celba_kerult = masolt > 0;
    for (cel_mappa, bejegyzesek) in ini_mappankent {
        if let Err(ok) = ini_beallitasok_mentese(&cel_mappa, &bejegyzesek) {
            masolt = masolt.saturating_sub(bejegyzesek.len());
            hibas += bejegyzesek.len();
            hiba_reszletek.push(ok);
        }
    }

    let megszakitva = megszakit.load(Ordering::Relaxed);
    let torlendok = torlendo_forrasok(kerelem, megszakitva, &masolt_forrasok);
    if kerelem.forras_torolheto && !torlendok.is_empty() {
        if hibas > 0 {
            // Bármelyik másolási hiba letiltja a teljes forrástörlést.
            hiba_reszletek.insert(0, FORRAS_ERINTETLEN.to_owned());
        } else if masolt > 0 {
            for ut in torlendok {
                if let Err(sor) = kiserok::forrast_torol(ut) {
                    // a forráson maradt fájl hibás tétel, akkor is, ha a másolata kész (PicasaPy)
                    hibas += 1;
                    naplo(&format!("import forrastorles hiba ({sor})"));
                    hiba_reszletek.push(sor);
                }
            }
        }
    }

    let mut gyoker_frissitve = false;
    if celba_kerult {
        if let Some(ref gyorstar) = kerelem.gyorstar {
            match figyelt_mappak_mentese(
                &kerelem.fo_gyoker,
                gyorstar,
                &[kerelem.cel_gyoker.to_string_lossy().into_owned()],
            ) {
                Ok(_) => gyoker_frissitve = true,
                Err(ok) => {
                    naplo(&format!("import watched mentési hiba: {ok}"));
                    hiba_reszletek.push(ok);
                }
            }
        }
    }

    hiba_reszletek.truncate(HIBASOR_KORLAT);
    let _ = esemeny_ki.send(ImportMunkaEsemeny::ImportKesz {
        generacio: kerelem.generacio,
        cel_gyoker: kerelem.cel_gyoker.clone(),
        masolt,
        hibas,
        hiba_reszletek,
        gyoker_frissitve,
    });
}

#[path = "importalas_felulet_idozona.rs"]
pub(crate) mod idozona;

#[cfg(test)]
#[path = "importalas_felulet_munkas_lelet_tesztek.rs"]
mod lelet_tesztek;
#[cfg(test)]
#[path = "importalas_felulet_munkas_tesztek.rs"]
mod tesztek;
