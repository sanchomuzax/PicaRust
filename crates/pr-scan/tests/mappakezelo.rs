use std::any::Any;
use std::cell::RefCell;
use std::error::Error;
use std::fs;
use std::io;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicUsize, Ordering};

use pr_scan::exclude::{read_exclude_folders, write_exclude_folders};
use pr_scan::mappakezelo::{
    save_folder_manager, set_scan_state, MappakezeloPiszkozat, MentesiLepes, ScanAllapot,
};
use pr_scan::scanlist::{read_scan_list, write_scan_list, ScanList};
use pr_scan::watched::{read_watched_folders, write_watched_folders};

include!("adatok/mappakezelo_mintak.rs");

static KONYVTAR_SZAMLALO: AtomicUsize = AtomicUsize::new(0);

struct TempDir(PathBuf);

impl TempDir {
    fn new() -> io::Result<Self> {
        let gyoker = Path::new(env!("CARGO_MANIFEST_DIR"))
            .ancestors()
            .nth(2)
            .ok_or_else(|| io::Error::other("nem található a munkafa gyökere"))?;
        let ideiglenes = gyoker.join(".tmp");
        fs::create_dir_all(&ideiglenes)?;
        let nev = format!(
            "pr-scan-mappakezelo-{}-{}",
            std::process::id(),
            KONYVTAR_SZAMLALO.fetch_add(1, Ordering::Relaxed)
        );
        let ut = ideiglenes.join(nev);
        fs::create_dir(&ut)?;
        Ok(Self(ut))
    }

    fn path(&self) -> &Path {
        &self.0
    }
}

impl Drop for TempDir {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

fn szovegek(ertekek: &[&str]) -> Vec<String> {
    ertekek.iter().map(|ertek| (*ertek).to_owned()).collect()
}

fn hex(bajtok: &[u8]) -> String {
    bajtok.iter().map(|bajt| format!("{bajt:02x}")).collect()
}

fn hex_bajtok(ertek: &str) -> Result<Vec<u8>, Box<dyn Error>> {
    ertek
        .as_bytes()
        .chunks(2)
        .map(|par| -> Result<u8, Box<dyn Error>> {
            let szam = std::str::from_utf8(par)?;
            Ok(u8::from_str_radix(szam, 16)?)
        })
        .collect()
}

fn fajl_hex(ut: &Path) -> Option<String> {
    fs::read(ut).ok().map(|bajtok| hex(&bajtok))
}

fn meres(minta: &Minta) -> Result<(), Box<dyn Error>> {
    let ideiglenes = TempDir::new()?;
    let gyoker = ideiglenes.path();
    let figyelt_fajl = gyoker.join("WatchedFolders.txt");
    let kizart_fajl = gyoker.join("FRExcludeFolders.txt");
    let scanlista_fajl = gyoker.join("scanlist.txt");

    match minta.fajlmod {
        "letezo" => {
            fs::write(
                &figyelt_fajl,
                write_watched_folders(&szovegek(minta.kezdeti_figyelt)),
            )?;
            fs::write(
                &kizart_fajl,
                write_exclude_folders(&szovegek(minta.kezdeti_kizart)),
            )?;
        }
        "ures" => {
            fs::write(&figyelt_fajl, write_watched_folders(&[]))?;
            fs::write(&kizart_fajl, write_exclude_folders(&[]))?;
        }
        "serult_utf8" => {
            let bajtok = minta
                .figyelt_hex
                .ok_or_else(|| io::Error::other("hiányzó hibás UTF-8 minta"))?;
            fs::write(&figyelt_fajl, hex_bajtok(bajtok)?)?;
        }
        "serult_utf8_kizart" => {
            fs::write(
                &figyelt_fajl,
                write_watched_folders(&szovegek(minta.kezdeti_figyelt)),
            )?;
            let bajtok = minta
                .kizart_hex
                .ok_or_else(|| io::Error::other("hiányzó kizárt UTF-8 minta"))?;
            fs::write(&kizart_fajl, hex_bajtok(bajtok)?)?;
        }
        "serult_utf8_scanlista" => {
            fs::write(
                &figyelt_fajl,
                write_watched_folders(&szovegek(minta.kezdeti_figyelt)),
            )?;
            fs::write(
                &kizart_fajl,
                write_exclude_folders(&szovegek(minta.kezdeti_kizart)),
            )?;
        }
        "hianyzik" => {}
        mas => return Err(format!("ismeretlen fájlmód: {mas}").into()),
    }

    let kezdeti_figyelt_bajtok = fs::read(&figyelt_fajl).unwrap_or_default();
    let kezdeti_kizart_bajtok = fs::read(&kizart_fajl).unwrap_or_default();
    let kezdeti_figyelt = read_watched_folders(&kezdeti_figyelt_bajtok);
    if minta.read_error_source == Some("figyelt") {
        let byte_index = minta
            .read_error_byte_index
            .ok_or_else(|| io::Error::other("hiányzó UTF-8 hibahely"))?;
        let error = match kezdeti_figyelt {
            Err(error) => error,
            Ok(_) => return Err("a PicasaPy hibás UTF-8-ra hibát jelzett".into()),
        };
        assert_eq!(error.byte_index, byte_index, "{} UTF-8 hibahely", minta.nev);
        assert_eq!(fajl_hex(&figyelt_fajl).as_deref(), minta.figyelt_hex);
        assert_eq!(fajl_hex(&kizart_fajl).as_deref(), minta.kizart_hex);
        assert!(minta.callback_sorrend.is_empty());
        return Ok(());
    }
    let kezdeti_figyelt = kezdeti_figyelt?;
    assert_eq!(
        kezdeti_figyelt,
        szovegek(minta.kezdeti_figyelt),
        "{} kezdő figyelt",
        minta.nev
    );
    let kezdeti_kizart = read_exclude_folders(&kezdeti_kizart_bajtok);
    if minta.read_error_source == Some("kizart") {
        let byte_index = minta
            .read_error_byte_index
            .ok_or_else(|| io::Error::other("hiányzó UTF-8 hibahely"))?;
        let error = match kezdeti_kizart {
            Err(error) => error,
            Ok(_) => return Err("a PicasaPy hibás kizárt-lista UTF-8-ra hibát jelzett".into()),
        };
        assert_eq!(error.byte_index, byte_index, "{} UTF-8 hibahely", minta.nev);
        assert_eq!(fajl_hex(&kizart_fajl).as_deref(), minta.kizart_hex);
        assert!(minta.callback_sorrend.is_empty());
        return Ok(());
    }
    let kezdeti_kizart = kezdeti_kizart?;
    assert_eq!(
        kezdeti_kizart,
        szovegek(minta.kezdeti_kizart),
        "{} kezdő kizárt",
        minta.nev
    );

    if let Some(scan) = &minta.scan_indulo {
        let scan_bajtok = if minta.read_error_source == Some("scanlista") {
            hex_bajtok(
                minta
                    .scan_elotte_hex
                    .ok_or_else(|| io::Error::other("hiányzó hibás scanlista minta"))?,
            )?
        } else {
            write_scan_list(
                &szovegek(scan.scanned),
                &szovegek(scan.excluded),
                &szovegek(scan.included),
            )
        };
        fs::write(&scanlista_fajl, scan_bajtok)?;
        assert_eq!(
            fajl_hex(&scanlista_fajl).as_deref(),
            minta.scan_elotte_hex,
            "{} scanlista kezdő bájtjai",
            minta.nev
        );
        let bajtok = fs::read(&scanlista_fajl)?;
        let mut scanlista: ScanList = match read_scan_list(&bajtok) {
            Err(error) if minta.read_error_source == Some("scanlista") => {
                let byte_index = minta
                    .read_error_byte_index
                    .ok_or_else(|| io::Error::other("hiányzó UTF-8 hibahely"))?;
                assert_eq!(error.byte_index, byte_index, "{} UTF-8 hibahely", minta.nev);
                assert!(minta.callback_sorrend.is_empty());
                assert_eq!(fajl_hex(&scanlista_fajl).as_deref(), minta.scan_elotte_hex);
                return Ok(());
            }
            eredmeny => eredmeny?,
        };
        if let Some(muveletek) = minta.scan_muveletek {
            assert_eq!(
                muveletek.len(),
                minta.scan_lepesek_hex.len(),
                "{} scanminta méret",
                minta.nev
            );
            for (index, (ut, allapot)) in muveletek.iter().enumerate() {
                let uj_bajtok = set_scan_state(&mut scanlista, ut, *allapot);
                fs::write(&scanlista_fajl, uj_bajtok)?;
                assert_eq!(
                    fajl_hex(&scanlista_fajl).as_deref(),
                    minta.scan_lepesek_hex[index],
                    "{} scanlista állapotváltás {index}",
                    minta.nev
                );
            }
        }
    }

    let mut piszkozat = MappakezeloPiszkozat::default();
    for ut in minta.sirkovek {
        piszkozat = piszkozat.with_tombstone(ut);
    }
    for (ut, engedelyezett) in minta.arcvaltozasok {
        piszkozat = piszkozat.with_face_change(ut, *engedelyezett);
    }
    let terv = piszkozat.to_plan(&szovegek(minta.kesz_figyelt), &szovegek(minta.kesz_kizart));
    assert_eq!(
        terv.watched,
        szovegek(minta.kesz_figyelt),
        "{} terv figyelt",
        minta.nev
    );
    assert_eq!(
        terv.tombstones,
        szovegek(minta.sirkovek),
        "{} terv sírkő",
        minta.nev
    );
    assert_eq!(
        terv.faces_excluded,
        szovegek(minta.kesz_kizart),
        "{} terv kizárás",
        minta.nev
    );
    assert_eq!(
        terv.faces_added,
        szovegek(minta.faces_added),
        "{} terv archozzáadás",
        minta.nev
    );
    assert_eq!(
        terv.faces_removed,
        szovegek(minta.faces_removed),
        "{} terv arcvisszavonás",
        minta.nev
    );

    let callbackok = RefCell::new(Vec::new());
    let mut sirkovek = Vec::new();
    let lepesek = save_folder_manager(
        &terv,
        |bajtok| {
            callbackok.borrow_mut().push("watched");
            if minta.hibas_lepes == Some("watched") {
                return Err("mentesi_hiba".to_owned());
            }
            fs::write(&figyelt_fajl, bajtok).map_err(|error| error.to_string())
        },
        |mappak| {
            callbackok.borrow_mut().push("tombstone");
            if minta.hibas_lepes == Some("tombstone") {
                return Err("mentesi_hiba".to_owned());
            }
            sirkovek.extend_from_slice(mappak);
            Ok(())
        },
        |bajtok| {
            callbackok.borrow_mut().push("faces");
            if minta.hibas_lepes == Some("faces") {
                return Err("mentesi_hiba".to_owned());
            }
            fs::write(&kizart_fajl, bajtok).map_err(|error| error.to_string())
        },
        || {
            callbackok.borrow_mut().push("finish");
            match minta.finish_hiba {
                Some(hiba) => Err(hiba.to_owned()),
                None => Ok(()),
            }
        },
    );

    match minta.hiba {
        Some(vart) => match lepesek {
            Err(hiba) => assert_eq!(hiba, vart, "{} továbbadott hiba", minta.nev),
            Ok(_) => return Err(format!("{} várt hibája elmaradt", minta.nev).into()),
        },
        None => match lepesek {
            Ok(actual) => assert_eq!(actual, minta.lepesek, "{} lépések", minta.nev),
            Err(hiba) => return Err(format!("{} váratlan hiba: {hiba}", minta.nev).into()),
        },
    }
    assert_eq!(
        callbackok.into_inner(),
        minta.callback_sorrend,
        "{} callbackok",
        minta.nev
    );
    assert_eq!(
        sirkovek,
        szovegek(minta.sirkovek_callback),
        "{} sírkő callback kimenet",
        minta.nev
    );
    assert_eq!(
        fajl_hex(&figyelt_fajl).as_deref(),
        minta.figyelt_hex,
        "{} figyelt bájt",
        minta.nev
    );
    assert_eq!(
        fajl_hex(&kizart_fajl).as_deref(),
        minta.kizart_hex,
        "{} kizárt bájt",
        minta.nev
    );
    assert_eq!(
        fajl_hex(&scanlista_fajl).as_deref(),
        minta.scan_utana_hex,
        "{} scanlista bájt",
        minta.nev
    );
    Ok(())
}

#[test]
fn a_picasapybol_mert_mintak_kulon_hibauzenettel_egyeznek() {
    let hibak = MINTAK
        .iter()
        .filter_map(|minta| {
            match std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| meres(minta))) {
                Ok(Ok(())) => None,
                Ok(Err(error)) => Some(format!("{}: {error}", minta.nev)),
                Err(error) => Some(format!("{}: {}", minta.nev, panic_szoveg(error.as_ref()))),
            }
        })
        .collect::<Vec<_>>();

    assert!(hibak.is_empty(), "Hibás mért minták:\n{}", hibak.join("\n"));
}

fn panic_szoveg(error: &(dyn Any + Send)) -> &str {
    error
        .downcast_ref::<String>()
        .map(String::as_str)
        .or_else(|| error.downcast_ref::<&str>().copied())
        .unwrap_or("nem szöveges pánik")
}

#[test]
fn a_to_plan_kulon_figyelt_es_kizart_listat_tart_meg() {
    let watched = szovegek(&["/photos/watched"]);
    let faces_excluded = szovegek(&["/photos/private", "/photos/no_faces"]);

    let terv = MappakezeloPiszkozat::default().to_plan(&watched, &faces_excluded);

    assert_eq!(terv.watched, watched);
    assert_eq!(terv.faces_excluded, faces_excluded);
}

#[test]
fn a_piszkozat_utolso_arcvaltozasa_marad_es_a_sirkove_duplikatummentes() {
    let piszkozat = MappakezeloPiszkozat::default()
        .with_face_change("/photos/a", false)
        .with_face_change("/photos/b", false)
        .with_face_change("/photos/a", true)
        .with_tombstone("/photos/old")
        .with_tombstone("/photos/old");
    let terv = piszkozat.to_plan(&[], &[]);

    assert_eq!(terv.tombstones, vec!["/photos/old"]);
    assert_eq!(terv.faces_added, vec!["/photos/b"]);
    assert_eq!(terv.faces_removed, vec!["/photos/a"]);
    assert!(terv.faces_dirty());
}

#[test]
fn a_scanlista_mindharom_allapotat_minden_regi_elofordulasbol_atvezeti(
) -> Result<(), Box<dyn Error>> {
    let elotte = write_scan_list(
        &[
            "/photos/once".to_owned(),
            "/photos/move".to_owned(),
            "/photos/move".to_owned(),
        ],
        &[
            "/photos/move".to_owned(),
            "/photos/blocked".to_owned(),
            "/photos/move".to_owned(),
        ],
        &[
            "/photos/move".to_owned(),
            "/photos/root".to_owned(),
            "/photos/move".to_owned(),
        ],
    );
    let mut scanlista = read_scan_list(&elotte)?;
    for (path, state, vart) in [
        ("/photos/move", ScanAllapot::Mindig, (0, 0, 1)),
        ("/photos/move", ScanAllapot::Egyszer, (1, 0, 0)),
        ("/photos/move", ScanAllapot::Kizar, (0, 1, 0)),
        ("/photos/move", ScanAllapot::Mindig, (0, 0, 1)),
    ] {
        let bajtok = set_scan_state(&mut scanlista, path, state);
        assert_eq!(
            scanlista
                .scanned
                .iter()
                .filter(|item| item.as_str() == path)
                .count(),
            vart.0
        );
        assert_eq!(
            scanlista
                .excluded
                .iter()
                .filter(|item| item.as_str() == path)
                .count(),
            vart.1
        );
        assert_eq!(
            scanlista
                .included
                .iter()
                .filter(|item| item.as_str() == path)
                .count(),
            vart.2
        );
        assert_eq!(read_scan_list(&bajtok)?, scanlista);
    }
    Ok(())
}

#[test]
fn az_ures_utvonal_nem_valtoztatja_meg_a_scanlistat() -> Result<(), Box<dyn Error>> {
    let mut scanlista = ScanList {
        scanned: vec!["/photos/once".to_owned()],
        excluded: vec!["/photos/blocked".to_owned()],
        included: vec!["/photos/root".to_owned()],
    };
    let elotte = scanlista.clone();
    let bajtok_elotte =
        write_scan_list(&scanlista.scanned, &scanlista.excluded, &scanlista.included);

    let bajtok_utana = set_scan_state(&mut scanlista, "", ScanAllapot::Kizar);

    assert_eq!(scanlista, elotte);
    assert_eq!(bajtok_utana, bajtok_elotte);
    Ok(())
}
