use std::collections::HashSet;
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::mpsc;

use super::*;
use crate::munkasok::egyszeri::FigyeloEmlek;
use crate::munkasok::figyelt_gyokerek::mappafigyelo_lepes;
use crate::munkasok::Eredmeny;

struct Proba(PathBuf);

impl Proba {
    fn uj(nev: &str) -> Result<Self, String> {
        static SORSZAM: AtomicUsize = AtomicUsize::new(0);
        let gyoker = Path::new(env!("CARGO_MANIFEST_DIR"))
            .ancestors()
            .nth(2)
            .ok_or("nem található a munkafa gyökere")?;
        let sorszam = SORSZAM.fetch_add(1, Ordering::Relaxed);
        let ut = gyoker.join(".tmp").join(format!(
            "pr-942-muvelet-{nev}-{}-{sorszam}",
            std::process::id()
        ));
        if ut.exists() {
            fs::remove_dir_all(&ut).map_err(|h| h.to_string())?;
        }
        fs::create_dir_all(&ut).map_err(|h| h.to_string())?;
        // a bejárás és a feloldás kanonikus utakat ad
        let ut = fs::canonicalize(&ut).map_err(|h| h.to_string())?;
        Ok(Self(ut))
    }
}

impl Drop for Proba {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

fn kep(ut: &Path) -> Result<(), String> {
    if let Some(szulo) = ut.parent() {
        fs::create_dir_all(szulo).map_err(|h| h.to_string())?;
    }
    image::RgbImage::from_pixel(8, 8, image::Rgb([10, 20, 30]))
        .save(ut)
        .map_err(|h| h.to_string())
}

fn szoveg(ut: &Path) -> String {
    ut.to_string_lossy().into_owned()
}

#[test]
fn a_menupontok_a_sajat_muveletuket_kerik() {
    use MappaCel::{HelyiMenu, Megnyitott};
    use MappaMuvelet::{Elrejtes, Eltavolitas, Frissites, Megjelenites, Torles};
    for (azonosito, vart) in [
        ("folderMenuDeleteFolder", (Torles, HelyiMenu)),
        ("menuFolderDelete", (Torles, Megnyitott)),
        ("folderMenuRemoveFromPicasa", (Eltavolitas, HelyiMenu)),
        ("hierMenuRemoveFromPicasa", (Eltavolitas, HelyiMenu)),
        ("menuFolderRemoveFromPicasa", (Eltavolitas, Megnyitott)),
        ("menuFolderHide", (Elrejtes, Megnyitott)),
        ("menuFolderShow", (Megjelenites, Megnyitott)),
        ("folderMenuRefreshThumbnails", (Frissites, HelyiMenu)),
        ("refresh-thumbnails", (Frissites, Megnyitott)),
    ] {
        assert_eq!(menu_muvelet(azonosito), Some(vart), "{azonosito}");
    }
    assert_eq!(
        menu_muvelet("folderMenuHideFolder"),
        None,
        "a gyűjteményeké"
    );
    assert_eq!(menu_muvelet("menuFileDelete"), None);
}

#[test]
fn a_ket_kerdes_a_picasapy_szovege() {
    let mappa = Path::new("kepek").join("2025 tél");
    assert_eq!(
        torles_kerdese(&mappa),
        "Biztosan a Lomtárba helyezi a(z) \u{201e}2025 tél\" mappát és a teljes tartalmát?"
    );
    assert_eq!(
        eltavolitas_kerdese(&mappa),
        format!(
            "Eltávolítja a(z) \u{201e}{}\u{201d} mappát és a hozzá tartozó almappákat?",
            mappa.display()
        )
    );
}

#[test]
fn a_tetelek_a_picasapy_szerint_engedelyezettek() {
    use MappaCel::{HelyiMenu, Megnyitott};
    use MappaMuvelet::{Elrejtes, Eltavolitas, Frissites, Megjelenites, Torles};
    let mappa = MenuAllapot {
        mappa_nyitva: true,
        ..MenuAllapot::default()
    };
    let kerdes = |a: MenuAllapot, m| a.engedelyezett(m, Megnyitott);
    for muvelet in [Torles, Eltavolitas, Elrejtes, Frissites] {
        assert!(kerdes(mappa, muvelet), "{muvelet:?}");
        assert!(!kerdes(MenuAllapot::default(), muvelet), "{muvelet:?}");
        assert!(
            !kerdes(
                MenuAllapot {
                    album: true,
                    ..mappa
                },
                muvelet
            ),
            "albumnézet: {muvelet:?}"
        );
    }
    assert!(
        !kerdes(mappa, Megjelenites),
        "a látható mappa nem jeleníthető meg"
    );
    assert!(kerdes(
        MenuAllapot {
            rejtett: true,
            ..mappa
        },
        Megjelenites
    ));
    let kereses = MenuAllapot {
        kereses: true,
        ..mappa
    };
    assert!(!kerdes(kereses, Torles), "keresés közben nem törölhető");
    assert!(kerdes(kereses, Eltavolitas));
    let helyi = MenuAllapot {
        helyi_mappa: true,
        ..MenuAllapot::default()
    };
    for muvelet in [Torles, Eltavolitas, Frissites] {
        assert!(helyi.engedelyezett(muvelet, HelyiMenu), "{muvelet:?}");
        assert!(!MenuAllapot::default().engedelyezett(muvelet, HelyiMenu));
    }
}

#[test]
fn az_eltavolitas_kizarja_a_mappat_es_a_lemezhez_nem_nyul() -> Result<(), String> {
    let p = Proba::uj("mentes")?;
    let gyoker = p.0.join("kepek");
    let adat = p.0.join("adat");
    let mappa = gyoker.join("nyar");
    let alatta = mappa.join("al");
    let kulso = p.0.join("kulso");
    for ut in [
        mappa.join("a.jpg"),
        alatta.join("b.jpg"),
        kulso.join("c.jpg"),
    ] {
        kep(&ut)?;
    }
    fs::create_dir_all(&adat).map_err(|h| h.to_string())?;
    fs::write(
        adat.join("watchedfolders.txt"),
        pr_scan::watched::write_watched_folders(&[szoveg(&gyoker), szoveg(&alatta)]),
    )
    .map_err(|h| h.to_string())?;
    fs::write(
        adat.join(crate::beallitas_tar::SCANLIST_FAJL),
        pr_scan::scanlist::write_scan_list(&[szoveg(&alatta)], &[], &[szoveg(&alatta)]),
    )
    .map_err(|h| h.to_string())?;

    let mentett = eltavolitas_mentese(&adat, &gyoker, &mappa)?;

    assert_eq!(
        mentett.figyelt,
        [szoveg(&gyoker)],
        "az alatta figyelt is kikerül"
    );
    assert_eq!(mentett.kizart, [szoveg(&mappa)]);
    assert!(mentett.befoglalo.contains(&szoveg(&gyoker)));
    let figyelt = crate::beallitas_tar::figyelt_gyokerek_beolvas(&adat, &gyoker);
    assert_eq!(figyelt, [szoveg(&gyoker)]);
    let scanlista = crate::beallitas_tar::scanlista_beolvas(&adat);
    assert_eq!(scanlista.excluded, [szoveg(&mappa)]);
    assert!(scanlista.included.is_empty(), "{:?}", scanlista.included);
    assert!(scanlista.scanned.is_empty(), "{:?}", scanlista.scanned);
    for ut in [
        mappa.join("a.jpg"),
        alatta.join("b.jpg"),
        kulso.join("c.jpg"),
    ] {
        assert!(ut.is_file(), "a lemez érintetlen: {}", ut.display());
    }
    Ok(())
}

#[test]
fn a_torolt_figyelt_gyoker_nem_ter_vissza_a_figyelo_emlekebol() -> Result<(), String> {
    let p = Proba::uj("figyelo")?;
    let gyoker = p.0.join("kepek");
    let adat = p.0.join("adat");
    fs::create_dir_all(&adat).map_err(|h| h.to_string())?;
    kep(&gyoker.join("nyar").join("a.jpg"))?;
    let mut elozo = pr_scan::fa_beolvas_kizarasokkal(&gyoker, &[]);
    assert_eq!(elozo.len(), 1);
    fs::remove_dir_all(&gyoker).map_err(|h| h.to_string())?;
    let (ki, be) = mpsc::channel();

    // jelzés nélkül az olvashatatlan gyökér korábbi állapota megmarad
    let mut emlek = FigyeloEmlek::uj(HashSet::new());
    let mut masolat = elozo.clone();
    mappafigyelo_lepes(&gyoker, &adat, &mut masolat, &mut emlek, &ki);
    assert_eq!(masolat.len(), 1);
    assert!(be.try_recv().is_err());

    emlek.torolt = vec![gyoker.clone()];
    assert_eq!(
        mappafigyelo_lepes(&gyoker, &adat, &mut elozo, &mut emlek, &ki),
        Some(true)
    );
    assert!(elozo.is_empty(), "a törölt mappa nem marad meg");
    match be.try_recv() {
        Ok(Eredmeny::Valtozasok { valtozasok, mappak }) => {
            assert!(mappak.is_empty());
            assert_eq!(valtozasok.megszunt_mappak, [gyoker.join("nyar")]);
        }
        _ => return Err("nem jött változás".to_string()),
    }
    Ok(())
}
