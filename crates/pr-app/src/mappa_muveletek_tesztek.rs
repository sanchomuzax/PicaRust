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
        // feloldott út kell, de a program Windowson `\\?\` előtag nélkül tartja az útvonalait
        let feloldott = fs::canonicalize(&ut).map_err(|h| h.to_string())?;
        let ut = match feloldott.to_str().and_then(|ut| ut.strip_prefix(r"\\?\")) {
            Some(ut) => PathBuf::from(ut),
            None => feloldott,
        };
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
    for muvelet in [Torles, Eltavolitas, Elrejtes] {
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
    assert!(kerdes(MenuAllapot::default(), Frissites));
    assert!(kerdes(
        MenuAllapot {
            album: true,
            ..MenuAllapot::default()
        },
        Frissites
    ));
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
fn a_fomenubeli_frissites_mappa_nelkul_is_engedelyezett() {
    assert!(MenuAllapot::default().engedelyezett(MappaMuvelet::Frissites, MappaCel::Megnyitott));
}

#[test]
fn az_eltavolitas_a_pontosan_figyelt_mappat_veszi_ki_es_a_lemezhez_nem_nyul() -> Result<(), String>
{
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
        "az eltávolított mappa alatti, külön figyelt mappa is lekerül (#1205)"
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
fn hianyzo_adatmappaba_nem_menti_el_az_eltavolitast() -> Result<(), String> {
    let p = Proba::uj("hianyzo-adat")?;
    let gyoker = p.0.join("kepek");
    let mappa = gyoker.join("nyar");
    kep(&mappa.join("kep.jpg"))?;
    let adat = p.0.join("nincs-adatmappa");

    let eredmeny = eltavolitas_mentese(&adat, &gyoker, &mappa);

    assert!(
        eredmeny.is_err(),
        "hiányzó adatmappát nem hoz létre csendben"
    );
    assert!(mappa.join("kep.jpg").is_file(), "a lemez érintetlen");
    assert!(!adat.exists(), "nem keletkezik új adatmappa");
    Ok(())
}

#[cfg(unix)]
#[test]
fn nem_utf8_mappanevnel_az_eltavolitas_uzenettel_megall() -> Result<(), String> {
    use std::os::unix::ffi::OsStringExt;

    let p = Proba::uj("nem-utf8")?;
    let gyoker = p.0.join("kepek");
    let adat = p.0.join("adat");
    let mappa = gyoker.join(std::ffi::OsString::from_vec(b"nyar-\xff".to_vec()));
    kep(&mappa.join("kep.jpg"))?;
    fs::create_dir_all(&adat).map_err(|h| h.to_string())?;

    let eredmeny = eltavolitas_mentese(&adat, &gyoker, &mappa);

    assert!(eredmeny.is_err(), "a hibás útvonal nem menthető szövegként");
    assert!(mappa.join("kep.jpg").is_file(), "a lemez érintetlen");
    assert!(
        !adat.join(SCANLIST_FAJL).exists(),
        "a hibás útvonal nem kerül a bejárási listába"
    );
    Ok(())
}

#[test]
fn olvashatatlan_bejarasi_listanal_az_eltavolitas_semmit_nem_ir() -> Result<(), String> {
    let p = Proba::uj("olvashatatlan-lista")?;
    let gyoker = p.0.join("kepek");
    let adat = p.0.join("adat");
    let mappa = gyoker.join("nyar");
    kep(&mappa.join("kep.jpg"))?;
    // a lista helyén mappa áll: az olvasása hibát ad, de nem "nincs ilyen fájl" hibát
    fs::create_dir_all(adat.join(SCANLIST_FAJL)).map_err(|hiba| hiba.to_string())?;

    let eredmeny = eltavolitas_mentese(&adat, &gyoker, &mappa);

    assert!(
        eredmeny.is_err_and(|hiba| hiba.starts_with("a bejárási lista nem olvasható")),
        "az olvasási hiba üzenete"
    );
    assert!(
        !adat.join("watchedfolders.txt").exists(),
        "a figyelt mappák listája nem íródik"
    );
    assert!(mappa.join("kep.jpg").is_file(), "a lemez érintetlen");
    Ok(())
}

#[test]
fn az_eltavolitas_masodik_beallitashibaja_visszaallitja_a_bejarasi_listat() -> Result<(), String> {
    let p = Proba::uj("masodik-beallitas-hiba")?;
    let gyoker = p.0.join("kepek");
    let adat = p.0.join("adat");
    let mappa = gyoker.join("nyar");
    kep(&mappa.join("kep.jpg"))?;
    fs::create_dir_all(&adat).map_err(|hiba| hiba.to_string())?;
    let regi_figyelt = pr_scan::watched::write_watched_folders(&[szoveg(&gyoker), szoveg(&mappa)]);
    let regi_scan = pr_scan::scanlist::write_scan_list(&[szoveg(&mappa)], &[], &[szoveg(&mappa)]);
    fs::write(adat.join("watchedfolders.txt"), &regi_figyelt).map_err(|hiba| hiba.to_string())?;
    fs::write(adat.join(SCANLIST_FAJL), &regi_scan).map_err(|hiba| hiba.to_string())?;
    fs::create_dir(adat.join("watchedfolders.txt.tmp")).map_err(|hiba| hiba.to_string())?;

    let eredmeny = eltavolitas_mentese(&adat, &gyoker, &mappa);

    assert!(eredmeny.is_err(), "az írási hiba látható");
    assert_eq!(
        fs::read(adat.join(SCANLIST_FAJL)).map_err(|hiba| hiba.to_string())?,
        regi_scan
    );
    assert_eq!(
        fs::read(adat.join("watchedfolders.txt")).map_err(|hiba| hiba.to_string())?,
        regi_figyelt
    );
    assert!(
        crate::munkasok::figyelt_gyokerek::sirkovek(&adat).is_empty(),
        "a meghiúsult eltávolítás sírköve sem marad meg"
    );
    assert!(mappa.join("kep.jpg").is_file(), "a forráslemez érintetlen");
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

#[test]
fn olvashatatlan_figyelt_listanal_az_eltavolitas_megall_es_semmit_nem_ir() -> Result<(), String> {
    let p = Proba::uj("olvashatatlan-figyelt")?;
    let gyoker = p.0.join("kepek");
    let adat = p.0.join("adat");
    kep(&gyoker.join("kep.jpg"))?;
    // a mappa a fájl helyén: a lista létezik, de nem olvasható
    let lista = adat.join("watchedfolders.txt");
    fs::create_dir_all(&lista).map_err(|h| h.to_string())?;

    let eredmeny = eltavolitas_mentese(&adat, &gyoker, &gyoker);

    assert!(matches!(&eredmeny, Err(hiba) if hiba.contains("nem olvasható")));
    assert!(lista.is_dir(), "a figyelt lista érintetlen");
    assert!(!adat.join(SCANLIST_FAJL).exists(), "félig sem ment");
    Ok(())
}

/// A frissített mappa alatti kizárt mappában külön felvett almappa a képtárban marad.
#[test]
fn az_ujraolvasas_a_kizart_alatti_kulon_felvett_mappat_megtartja() -> Result<(), String> {
    let p = Proba::uj("kulon-felvett")?;
    let gyoker = p.0.join("kepek");
    let adat = p.0.join("adat");
    let kizart = gyoker.join("kizart");
    fs::create_dir_all(&adat).map_err(|h| h.to_string())?;
    kep(&gyoker.join("a.jpg"))?;
    kep(&kizart.join("felvett").join("b.jpg"))?;
    let kizart_szoveg = kizart.to_str().ok_or("nem szöveg")?;
    let bajtok = set_scan_state(&mut ScanList::default(), kizart_szoveg, ScanAllapot::Kizar);
    fs::write(adat.join(SCANLIST_FAJL), bajtok).map_err(|h| h.to_string())?;
    let elozo = pr_scan::fa_beolvas_kizarasokkal(&gyoker, &[]);
    assert_eq!(elozo.len(), 2);
    kep(&gyoker.join("uj.jpg"))?;
    let (ki, be) = mpsc::channel();

    crate::munkasok::picasa::indit_mappa_ujraolvasas(
        gyoker.clone(),
        gyoker.clone(),
        adat,
        elozo,
        move |_, valtozasok, friss| drop(ki.send((valtozasok, friss))),
    );

    let (valtozasok, friss) = be
        .recv_timeout(std::time::Duration::from_secs(20))
        .map_err(|h| h.to_string())?;
    let utak: Vec<_> = friss.iter().map(|mappa| mappa.ut.clone()).collect();
    assert_eq!(utak, [gyoker.clone(), kizart.join("felvett")]);
    assert_eq!(friss[0].fotok.len(), 2, "az új kép is bekerült");
    assert!(valtozasok.megszunt_mappak.is_empty());
    Ok(())
}

/// PicasaPy `removeFolder`: az eltávolított mappa külön figyelt almappája sem tér vissza, és ha
/// csak ott voltak képek, a képtár kiürül (#1083).
#[test]
fn a_helyi_menubol_eltavolitott_mappa_reszfaja_nem_ter_vissza_1083() -> Result<(), String> {
    use crate::munkasok::figyelt_gyokerek::{indulo_beallitas, sirkovek};
    let p = Proba::uj("sirko-reszfa")?;
    let gyoker = p.0.join("kepek");
    let adat = p.0.join("adat");
    let mappa = p.0.join("kulso");
    let alatta = mappa.join("belso");
    fs::create_dir_all(&gyoker).map_err(|h| h.to_string())?;
    kep(&alatta.join("b.jpg"))?;
    fs::create_dir_all(&adat).map_err(|h| h.to_string())?;
    fs::write(
        adat.join("watchedfolders.txt"),
        pr_scan::watched::write_watched_folders(&[
            szoveg(&gyoker),
            szoveg(&mappa),
            szoveg(&alatta),
        ]),
    )
    .map_err(|h| h.to_string())?;
    let (ki, be) = mpsc::channel();
    let mut emlek = FigyeloEmlek::default();
    let mut elozo = Vec::new();
    mappafigyelo_lepes(&gyoker, &adat, &mut elozo, &mut emlek, &ki);
    assert!(elozo.iter().any(|m| m.ut == alatta), "{elozo:?}");
    let _ = be.try_recv();

    let mentett = eltavolitas_mentese(&adat, &gyoker, &mappa)?;

    assert_eq!(sirkovek(&adat), [szoveg(&mappa)]);
    // a külön figyelt almappa is lekerül a listáról (#1205)
    assert_eq!(mentett.figyelt, [szoveg(&gyoker)]);
    assert!(
        !mentett.befoglalo.contains(&szoveg(&alatta)),
        "a sírkő alatti figyelt mappa nem tesz láthatóvá semmit"
    );
    assert_eq!(
        mappafigyelo_lepes(&gyoker, &adat, &mut elozo, &mut emlek, &ki),
        Some(true),
        "a kiürülést semmi nem tartja vissza"
    );
    assert!(elozo.iter().all(|m| !m.ut.starts_with(&mappa)));
    let indulo = indulo_beallitas(&adat, &gyoker);
    assert!(!indulo.befoglalo_gyokerek.contains(&szoveg(&alatta)));
    assert!(indulo.kizart_gyokerek.contains(&szoveg(&mappa)));
    Ok(())
}
