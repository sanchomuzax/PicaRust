//! Az importálás panel háttérszálon futó lemez- és dekódolási műveletei (#629).

use std::collections::{HashMap, HashSet};
use std::fs;
use std::io::BufWriter;
use std::path::{Path, PathBuf};
use std::sync::mpsc::Sender;
use std::time::{Duration, Instant, UNIX_EPOCH};

use image::codecs::jpeg::JpegEncoder;
use image::RgbImage;
use pr_ini::iras::dokumentum_frissit;
use pr_scan::fajltipusok::{media_fajta, Fajta};
use pr_scan::modositasi_ido_ns;
use pr_thumbs::belyegkep::{dekodol_tajolva, kicsinyit};

use crate::importalas::{Elnevezes, Forras, Jelolt, MasolasUtan, Meghajto};
use crate::importalas_felulet_beallitas::{ImportBeallitasok, MediaSzuro};
use crate::mappalista_nezet::RendszerMappak;
use crate::naplo;
use crate::picasa_atvetel_felulet::figyelt_mappak_mentese;

/// A PicasaPy figyelmeztetése, ha egy másolási hiba miatt a forrás törlése elmarad.
const FORRAS_ERINTETLEN: &str =
    "Mivel legalább egy kép másolása nem sikerült, a forrásfájlok érintetlenek maradtak.";
/// Ennyi hibasor jelenik meg (PicasaPy `_IMPORT_FAILED_DETAILS_LIMIT`).
const HIBASOR_KORLAT: usize = 5;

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
        forgatas: u8,
        szel: u32,
        mag: u32,
        rgb: Vec<u8>,
    },
    NagyKepDekodolva {
        generacio: u64,
        utvonal: String,
        forgatas: u8,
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
pub(crate) fn konyvtar_fajlok_meretbol(
    betoltott_utak: &[PathBuf],
    gyorstar: Option<&Path>,
) -> HashMap<u64, Vec<PathBuf>> {
    let mut egyediek: HashSet<PathBuf> = betoltott_utak.iter().cloned().collect();
    if egyediek.is_empty() {
        if let Some(gyorstar) = gyorstar {
            let index_ut = gyorstar.join("index.sqlite");
            if index_ut.is_file() {
                if let Ok(index) = pr_index::Index::megnyit(&index_ut) {
                    if let Ok(mappak) = index.mappak() {
                        for mappa in mappak {
                            if let Ok(kepek) = index.kepek(&mappa.ut) {
                                for kep in kepek {
                                    egyediek.insert(kep.ut);
                                }
                            }
                        }
                    }
                }
            }
        }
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
    let Some(forras_gyors) = crate::munkasok::kereso_szal::picasa_gyorskulcs(uj) else {
        return false;
    };
    let mut forras_sha: Option<Option<[u8; 32]>> = None;
    for jelolt in azonos_meretuek {
        let cel_gyors = *konyvtar_gyors
            .entry(jelolt.clone())
            .or_insert_with(|| crate::munkasok::kereso_szal::picasa_gyorskulcs(jelolt));
        if cel_gyors != Some(forras_gyors) {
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

fn kep_datum_mappa(ut: &Path, mtime_ns: i128, helyi_eltolas_mp: i64) -> String {
    if let Ok(bajtok) = fs::read(ut) {
        let meta = pr_meta::olvas(&bajtok);
        if let Some(ref keszitve) = meta.keszitve {
            if let Some(nap) = datum_szovegbol(keszitve) {
                return nap;
            }
        }
    }
    if mtime_ns > 0 {
        let mp = (mtime_ns / 1_000_000_000) as u64;
        if let Some(ido) = UNIX_EPOCH.checked_add(Duration::from_secs(mp)) {
            if let Some(datum) = crate::idorend_kartyak::helyi_most(ido, helyi_eltolas_mp) {
                return format!("{:04}-{:02}-{:02}", datum.ev(), datum.ho(), datum.nap());
            }
        }
    }
    "Ismeretlen dátum".to_owned()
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
    let mut konyvtar_gyors = HashMap::new();
    let mut konyvtar_sha = HashMap::new();

    match forras {
        Forras::Nincs => Ok(BeolvasasiEredmeny {
            tetelek: Vec::new(),
            idegen: 0,
            torlendo_fajlok: Vec::new(),
        }),
        Forras::Fajlok(utak) => {
            let mut latott = HashSet::new();
            let mut tetelek = Vec::new();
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
                let datum_mappa = kep_datum_mappa(&ut, modositasi_ido_ns(&adat), helyi_eltolas_mp);
                tetelek.push(BeolvasottTetel {
                    utvonal: ut,
                    datum_mappa,
                    masodpeldany,
                });
            }
            tetelek.sort_by(|a, b| a.utvonal.cmp(&b.utvonal));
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
            if bejaras.mappak.is_empty() && !bejaras.olvashatatlan_mappak.is_empty() {
                return Err(format!("A forrásmappa nem olvasható: {}", gyoker.display()));
            }
            let mut tetelek = Vec::new();
            let mut idegen = 0usize;
            let mut torlendo_fajlok = Vec::new();

            for mappa in &bejaras.mappak {
                let mut media_nevek = HashSet::new();
                for foto in &mappa.fotok {
                    if let Some(nev) = foto
                        .ut
                        .file_name()
                        .map(|n| n.to_string_lossy().into_owned())
                    {
                        media_nevek.insert(nev);
                    }
                    if !szuro_elfogad(&foto.ut, szuro) {
                        continue;
                    }
                    let masodpeldany = azonos_tartalmu_fajl(
                        &foto.ut,
                        foto.meret,
                        konyvtar_meretek,
                        &mut konyvtar_gyors,
                        &mut konyvtar_sha,
                    );
                    let datum_mappa = kep_datum_mappa(&foto.ut, foto.mtime_ns, helyi_eltolas_mp);
                    tetelek.push(BeolvasottTetel {
                        utvonal: foto.ut.clone(),
                        datum_mappa,
                        masodpeldany,
                    });
                }
                if let Ok(bejar) = fs::read_dir(&mappa.ut) {
                    for bejegyzes in bejar.filter_map(Result::ok) {
                        if !bejegyzes.file_type().is_ok_and(|t| t.is_file()) {
                            continue;
                        }
                        let teljes = bejegyzes.path();
                        let nev = bejegyzes.file_name().to_string_lossy().into_owned();
                        if !media_nevek.contains(&nev) && media_fajta(&teljes).is_none() {
                            idegen += 1;
                            torlendo_fajlok.push(teljes);
                        }
                    }
                }
            }
            tetelek.sort_by(|a, b| a.utvonal.cmp(&b.utvonal));
            // A szűrő által kihagyott (nem másolt) médiafájlt a „minden törlése” sem viheti el.
            torlendo_fajlok.extend(tetelek.iter().map(|t| t.utvonal.clone()));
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
    let mut kep = dekodol_tajolva(ut, max_oldal.min(u32::from(u16::MAX)) as u16).ok()?;
    kep = kicsinyit(kep, max_oldal, max_oldal);
    kep = match forgatas % 4 {
        1 => image::imageops::rotate90(&kep),
        2 => image::imageops::rotate180(&kep),
        3 => image::imageops::rotate270(&kep),
        _ => kep,
    };
    let (szel, mag) = kep.dimensions();
    Some((szel, mag, kep.into_raw()))
}

fn egyedi_cel(cel_mappa: &Path, forras: &Path) -> PathBuf {
    let torzs = forras
        .file_stem()
        .map(|s| s.to_string_lossy().into_owned())
        .filter(|s| !s.is_empty())
        .unwrap_or_else(|| "import".to_owned());
    let kiterj = forras
        .extension()
        .map(|e| format!(".{}", e.to_string_lossy()))
        .unwrap_or_default();
    let elso = cel_mappa.join(format!("{torzs}{kiterj}"));
    if !elso.exists() {
        return elso;
    }
    let mut sorszam = 1usize;
    loop {
        let jelolt = cel_mappa.join(format!("{torzs}-{sorszam}{kiterj}"));
        if !jelolt.exists() {
            return jelolt;
        }
        sorszam += 1;
    }
}

fn masol_vagy_atmeretez(forras: &Path, cel: &Path, hatar: u32) -> Result<u64, String> {
    if hatar > 0 {
        if let Ok(kep) = dekodol_tajolva(forras, u16::MAX) {
            if kep.width().max(kep.height()) > hatar {
                let kicsi = kicsinyit(kep, hatar, hatar);
                ment_atmeretezettet(&kicsi, forras, cel)?;
                return fs::metadata(cel)
                    .map(|m| m.len())
                    .map_err(|e| e.to_string());
            }
        }
    }
    let bajt = fs::copy(forras, cel).map_err(|e| format!("{}: {e}", forras.display()))?;
    idot_atvisz(forras, cel);
    Ok(bajt)
}

/// A PicasaPy `copy2` a módosítási időt is átviszi (a dátum szerinti nézet ebből dolgozik).
/// Windowson a `fs::copy` ezt magától megteszi.
fn idot_atvisz(forras: &Path, cel: &Path) {
    if !cfg!(unix) {
        return;
    }
    let atvitel = fs::metadata(forras)
        .and_then(|adat| adat.modified())
        .and_then(|ido| fs::File::open(cel)?.set_modified(ido));
    if let Err(e) = atvitel {
        naplo(&format!(
            "import: a módosítási idő nem vihető át ({}): {e}",
            cel.display()
        ));
    }
}

fn ment_atmeretezettet(kep: &RgbImage, forras: &Path, cel: &Path) -> Result<(), String> {
    let kiterj = forras
        .extension()
        .map(|k| k.to_string_lossy().to_ascii_lowercase())
        .unwrap_or_default();
    if matches!(kiterj.as_str(), "jpg" | "jpeg" | "jpe") {
        let fajl = fs::File::create(cel).map_err(|e| e.to_string())?;
        let iro = BufWriter::new(fajl);
        let encoder = JpegEncoder::new_with_quality(iro, 90);
        kep.write_with_encoder(encoder)
            .map_err(|e| format!("JPEG mentési hiba: {e}"))?;
        return Ok(());
    }
    kep.save(cel)
        .map_err(|e| format!("Átméretezett kép mentési hiba: {e}"))
}

fn ini_beallitasok_mentese(
    cel_mappa: &Path,
    beallitasok: &[(String, u8, bool)],
) -> Result<(), String> {
    if beallitasok.is_empty() {
        return Ok(());
    }
    let ini_ut = cel_mappa.join(".picasa.ini");
    dokumentum_frissit(&ini_ut, false, |doc| {
        let mut aktualis = doc.clone();
        for (fajlnev, forgatas, csillagos) in beallitasok {
            if *csillagos {
                aktualis = aktualis.ertek_beallitva(fajlnev, "star", "yes")?;
            }
            let forg = forgatas % 4;
            if forg != 0 {
                aktualis =
                    aktualis.ertek_beallitva(fajlnev, "rotate", &format!("rotate({forg})"))?;
            }
        }
        Ok(aktualis)
    })
    .map(|_| ())
    .map_err(|e| format!("{} írási hiba: {e}", ini_ut.display()))
}

/// Lefuttatja a tényleges másolást, átméretezést, INI-írást és opcionális kártyatörlést háttérszálon.
pub(crate) fn vegrehajt_importot(
    kerelem: &ImportVegrehajtasiKerelem,
    esemeny_ki: &Sender<ImportMunkaEsemeny>,
) {
    let osszes = kerelem.tetelek.len();
    let kezdet = Instant::now();
    let mut masolt_bajt = 0u64;
    let mut masolt = 0usize;
    let mut hibas = 0usize;
    let mut hiba_reszletek = Vec::new();
    let mut masolt_forrasok = Vec::new();
    let mut ini_mappankent: HashMap<PathBuf, Vec<(String, u8, bool)>> = HashMap::new();

    for (index, tetel) in kerelem.tetelek.iter().enumerate() {
        let almappa = match kerelem.elnevezes {
            Elnevezes::Kezi => kerelem.kezi_mappanev.trim(),
            Elnevezes::Ma => &kerelem.mai_datum,
            Elnevezes::Datum => &tetel.datum_mappa,
        };
        let cel_mappa = kerelem.cel_gyoker.join(almappa);
        let eredmeny: Result<(), String> = (|| {
            fs::create_dir_all(&cel_mappa).map_err(|e| format!("{}: {e}", cel_mappa.display()))?;
            let cel_ut = egyedi_cel(&cel_mappa, &tetel.forras);
            let bajt = masol_vagy_atmeretez(&tetel.forras, &cel_ut, kerelem.atmeretezes_hatar)?;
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

    for (cel_mappa, bejegyzesek) in ini_mappankent {
        if let Err(ok) = ini_beallitasok_mentese(&cel_mappa, &bejegyzesek) {
            hibas += 1;
            hiba_reszletek.push(ok);
        }
    }

    let torlendok: &[PathBuf] = match kerelem.masolas_utan {
        MasolasUtan::Marad => &[],
        MasolasUtan::MasoltTorlese => &masolt_forrasok,
        MasolasUtan::MindTorlese => &kerelem.torlendo_fajlok,
    };
    if kerelem.forras_torolheto && !torlendok.is_empty() {
        if hibas > 0 {
            // Bármelyik másolási hiba letiltja a teljes forrástörlést.
            hiba_reszletek.insert(0, FORRAS_ERINTETLEN.to_owned());
        } else if masolt > 0 {
            for ut in torlendok {
                if let Err(e) = fs::remove_file(ut) {
                    let sor = format!("{}: {e}", ut.display());
                    naplo(&format!("import forrastorles hiba ({sor})"));
                    hibas += 1;
                    hiba_reszletek.push(sor);
                }
            }
        }
    }

    let mut gyoker_frissitve = false;
    if masolt > 0 {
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
        masolt,
        hibas,
        hiba_reszletek,
        gyoker_frissitve,
    });
}

#[cfg(test)]
#[path = "importalas_felulet_munkas_tesztek.rs"]
mod tesztek;
