//! Az asztali fájl és a képek telepítésének próbái (#1147). Minden próba saját
//! ideiglenes mappába ír, a valódi adatmappa alá soha.

use std::collections::BTreeSet;
use std::path::{Path, PathBuf};

use pr_scan::fajltipusok::{media_fajta, tallozo_kiterjesztesek, Fajta};

use super::{
    adatmappa_ertekekbol, asztali_szoveg, gyorstar_parancs, indits_belso, parancs_futtat, telepit,
    telepit_belso, ABLAK_ELOTTI_VARAS, ASZTALI_ALAP, GYORSTAR_HATARIDO,
};

/// A fájlkezelő csak a vállalt típusú képekhez kínálja fel a programot (PicasaPy
/// `test_desktop_mime_types_cover_every_scanner_photo_extension`, #932).
#[test]
fn a_gyorsnezo_asztali_fajlja_minden_fotokiterjesztest_vallal() -> Result<(), String> {
    let vallalt: BTreeSet<&str> = ASZTALI_ALAP
        .lines()
        .find_map(|sor| sor.strip_prefix("MimeType="))
        .ok_or("nincs MimeType sor az asztali fájlban")?
        .split_terminator(';')
        .collect();
    let mut vart = BTreeSet::new();
    for kiterjesztes in tallozo_kiterjesztesek().0 {
        if media_fajta(Path::new(&format!("a.{kiterjesztes}"))) != Some(Fajta::Foto) {
            continue;
        }
        vart.insert(match kiterjesztes {
            "bmp" => "image/bmp",
            "gif" => "image/gif",
            "jpg" | "jpeg" | "jpe" => "image/jpeg",
            "png" => "image/png",
            "psd" => "image/vnd.adobe.photoshop",
            "tga" => "image/x-tga",
            "tif" | "tiff" => "image/tiff",
            "webp" => "image/webp",
            masik => return Err(format!("nincs MIME-típus a(z) {masik} kiterjesztéshez")),
        });
    }
    assert_eq!(vallalt, vart);
    Ok(())
}

/// A megnyitott fájlok az alap és a felhasználói asztali fájlon át is a programhoz jutnak.
#[test]
fn a_gyorsnezo_asztali_fajlja_atadja_a_megnyitott_fajlokat() -> Result<(), String> {
    assert!(ASZTALI_ALAP.lines().any(|sor| sor == "Exec=picarust %F"));
    let szoveg = asztali_szoveg(&PathBuf::from("/adat/picarust"))?;
    assert!(
        szoveg
            .lines()
            .any(|sor| sor == "Exec=\"/adat/picarust\" %F"),
        "{szoveg}"
    );
    // a telepített fájl is vállalja a képek típusait
    let tipusok = ASZTALI_ALAP
        .lines()
        .find(|sor| sor.starts_with("MimeType="))
        .ok_or("nincs MimeType sor az asztali fájlban")?;
    assert!(szoveg.lines().any(|sor| sor == tipusok), "{szoveg}");
    Ok(())
}

/// Saját ideiglenes mappa, a próba végén törlődik.
struct Ideiglenes(PathBuf);

impl Ideiglenes {
    fn uj(nev: &str) -> Result<Self, String> {
        let ut = std::env::temp_dir().join(format!("picarust-1147-{nev}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&ut);
        std::fs::create_dir_all(&ut).map_err(|hiba| hiba.to_string())?;
        Ok(Self(ut))
    }
}

impl Drop for Ideiglenes {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

#[test]
fn az_asztali_fajl_es_a_kepek_a_helyukre_kerulnek_1147() -> Result<(), String> {
    let mappa = Ideiglenes::uj("telepites")?;
    let program = mappa.0.join("program").join("picarust");
    assert_eq!(telepit(&mappa.0, &program)?, 6, "asztali fájl és öt kép");

    let asztali = std::fs::read_to_string(mappa.0.join("applications").join("picarust.desktop"))
        .map_err(|hiba| hiba.to_string())?;
    assert!(asztali.contains(&format!("Exec=\"{}\"", program.display())));
    assert!(asztali.contains("Icon=picarust"));
    assert!(asztali.contains("StartupWMClass=picarust"));

    // a várt méretek itt állnak, nem a kódból jönnek
    for meret in [16_u32, 24, 32, 48, 256] {
        let ut = mappa
            .0
            .join("icons")
            .join("hicolor")
            .join(format!("{meret}x{meret}"))
            .join("apps")
            .join("picarust.png");
        let kep = std::fs::read(&ut).map_err(|hiba| hiba.to_string())?;
        assert_eq!(&kep[1..4], b"PNG", "{meret} képpontos kép fejléce");
        let szelesseg = u32::from_be_bytes([kep[16], kep[17], kep[18], kep[19]]);
        let magassag = u32::from_be_bytes([kep[20], kep[21], kep[22], kep[23]]);
        assert_eq!((szelesseg, magassag), (meret, meret), "kép mérete");
    }
    Ok(())
}

#[test]
fn a_masodik_indulas_nem_ir_ujra_1147() -> Result<(), String> {
    let mappa = Ideiglenes::uj("masodik")?;
    let program = mappa.0.join("picarust");
    assert_eq!(telepit(&mappa.0, &program)?, 6);
    assert_eq!(telepit(&mappa.0, &program)?, 0, "változatlanul nem ír");

    // eltérő tartalom esetén csak az a fájl íródik újra
    let kep_ut = mappa
        .0
        .join("icons")
        .join("hicolor")
        .join("48x48")
        .join("apps")
        .join("picarust.png");
    std::fs::write(&kep_ut, b"regi").map_err(|hiba| hiba.to_string())?;
    assert_eq!(telepit(&mappa.0, &program)?, 1);

    // másik program esetén csak az asztali fájl íródik újra
    let masik = mappa.0.join("masik").join("picarust");
    assert_eq!(telepit(&mappa.0, &masik)?, 1);
    Ok(())
}

#[test]
fn az_exec_sor_idezi_a_kulonleges_jeleket_1147() -> Result<(), String> {
    // szóköz, százalékjel, idézőjel, fordított perjel, a $ jel, visszafelé dőlt idézőjel
    let program = PathBuf::from("/adat/a b/100%/pic\"arust\\$`x");
    let szoveg = asztali_szoveg(&program)?;
    assert!(
        szoveg.contains("Exec=\"/adat/a b/100%%/pic\\\\\\\"arust\\\\\\\\\\\\$\\\\`x\""),
        "{szoveg}"
    );
    Ok(())
}

#[test]
fn a_nem_szoveg_es_ujsoros_ut_hibat_ad_1147() {
    use std::os::unix::ffi::OsStringExt;
    let nem_szoveg = PathBuf::from(std::ffi::OsString::from_vec(vec![b'/', 0xff]));
    assert!(asztali_szoveg(&nem_szoveg).is_err());
    assert!(asztali_szoveg(&PathBuf::from("/adat/a\nb")).is_err());
}

#[test]
fn az_adatmappa_az_xdg_ertekbol_vagy_a_sajat_mappabol_jon_1147() {
    let sajat = PathBuf::from("/adat").join("valaki");
    assert_eq!(
        adatmappa_ertekekbol(Some(PathBuf::from("/adat")), Some(sajat.clone())),
        Some(PathBuf::from("/adat"))
    );
    assert_eq!(
        adatmappa_ertekekbol(Some(PathBuf::from("viszonylagos")), Some(sajat.clone())),
        Some(sajat.join(".local").join("share")),
        "a viszonylagos érték kimarad"
    );
    assert_eq!(adatmappa_ertekekbol(None, None), None);
}

#[test]
fn a_gyorstar_parancs_a_hicolor_mappat_frissiti_1147() {
    let hicolor = PathBuf::from("/adat").join("icons").join("hicolor");
    let (parancs, ertekek) = gyorstar_parancs(&hicolor);
    assert_eq!(parancs, "gtk-update-icon-cache");
    assert_eq!(ertekek.len(), 3);
    assert_eq!(ertekek[2], hicolor.to_string_lossy());
}

#[test]
fn a_fajl_az_adatmappa_helyen_hibat_ad_1147() -> Result<(), String> {
    let mappa = Ideiglenes::uj("hiba")?;
    let fajl = mappa.0.join("nem-mappa");
    std::fs::write(&fajl, b"x").map_err(|hiba| hiba.to_string())?;
    assert!(telepit(&fajl, &mappa.0.join("picarust")).is_err());
    Ok(())
}

#[test]
fn a_friss_adatmappaban_a_fajlok_az_ablak_elott_keszek_1147() -> Result<(), String> {
    assert_eq!(ABLAK_ELOTTI_VARAS, std::time::Duration::from_millis(300));
    let mappa = Ideiglenes::uj("ablak-elott")?;
    // a gyorstár frissítése háttérben vár, a hívó nem várja ki
    let (enged_ki, enged_be) = std::sync::mpsc::channel::<()>();
    let gyorstar = move |_: &std::path::Path| -> Result<(), String> {
        let _ = enged_be.recv();
        Ok(())
    };
    let kezdet = std::time::Instant::now();
    let szal = indits_belso(
        Some(mappa.0.clone()),
        Some(mappa.0.join("picarust")),
        gyorstar,
    )
    .ok_or_else(|| "a telepítés szála nem indult el".to_string())?;
    assert!(
        kezdet.elapsed() <= ABLAK_ELOTTI_VARAS,
        "a hívó a lassú gyorstár frissítését nem várja meg"
    );
    // az ablak építése előtt, csatlakozás nélkül is mindkettő a lemezen van
    assert!(
        mappa
            .0
            .join("applications")
            .join("picarust.desktop")
            .is_file(),
        "az asztali fájl kész"
    );
    for meret in [16_u32, 24, 32, 48, 256] {
        assert!(
            mappa
                .0
                .join("icons")
                .join("hicolor")
                .join(format!("{meret}x{meret}"))
                .join("apps")
                .join("picarust.png")
                .is_file(),
            "{meret} képpontos kép kész"
        );
    }
    let _ = enged_ki.send(());
    szal.join()
        .map_err(|_| "a telepítés szála összeomlott".to_string())?;
    Ok(())
}

#[test]
fn a_hatterszal_hiba_eseten_is_vege_er_1147() -> Result<(), String> {
    let mappa = Ideiglenes::uj("irhatatlan")?;
    let fajl = mappa.0.join("nem-mappa");
    std::fs::write(&fajl, b"x").map_err(|hiba| hiba.to_string())?;
    let kezdet = std::time::Instant::now();
    let szal = indits_belso(Some(fajl), Some(mappa.0.join("picarust")), |_| Ok(()))
        .ok_or_else(|| "a telepítés szála nem indult el".to_string())?;
    assert!(
        kezdet.elapsed() < std::time::Duration::from_secs(2),
        "a hívó várakozás nélkül tovább indul"
    );
    szal.join()
        .map_err(|_| "a telepítés szála összeomlott".to_string())?;
    let szal = indits_belso(None, None, |_| Ok(()))
        .ok_or_else(|| "a telepítés szála nem indult el".to_string())?;
    szal.join()
        .map_err(|_| "a telepítés szála összeomlott".to_string())?;
    Ok(())
}

#[test]
fn a_gyorstar_hibaja_nem_akadalyozza_az_asztali_fajlt_1147() -> Result<(), String> {
    let mappa = Ideiglenes::uj("gyorstar-hiba")?;
    let asztali = mappa.0.join("applications").join("picarust.desktop");
    let latta = std::cell::Cell::new(false);
    let gyorstar = |_: &std::path::Path| -> Result<(), String> {
        // a gyorstár frissítéskor az asztali fájl már a helyén van
        latta.set(asztali.is_file());
        Err("a gyorstár frissítése nem sikerült".to_string())
    };
    let irt = telepit_belso(&mappa.0, &mappa.0.join("picarust"), &gyorstar)?;
    assert_eq!(irt, 6, "a gyorstár hibája csak naplóba kerül");
    assert!(latta.get(), "az asztali fájl a gyorstár előtt elkészült");
    assert!(asztali.is_file());
    Ok(())
}

#[test]
fn a_gyorstar_hibaja_utan_a_kovetkezo_indulas_ujra_probalja_1147() -> Result<(), String> {
    let mappa = Ideiglenes::uj("gyorstar-ujra")?;
    let program = mappa.0.join("picarust");
    let hivasok = std::cell::Cell::new(0_u32);
    let hibas = |_: &std::path::Path| -> Result<(), String> {
        hivasok.set(hivasok.get() + 1);
        Err("a gyorstár frissítése nem sikerült".to_string())
    };
    assert_eq!(telepit_belso(&mappa.0, &program, &hibas)?, 6);
    assert_eq!(hivasok.get(), 1);
    // következő indítás: kép nem íródik, a frissítést mégis újra megpróbálja
    let jo = |_: &std::path::Path| -> Result<(), String> {
        hivasok.set(hivasok.get() + 1);
        Ok(())
    };
    assert_eq!(telepit_belso(&mappa.0, &program, &jo)?, 0);
    assert_eq!(hivasok.get(), 2, "hiba után újra próbálja");
    // siker után nincs több frissítés, amíg kép nem íródik
    assert_eq!(telepit_belso(&mappa.0, &program, &jo)?, 0);
    assert_eq!(hivasok.get(), 2);
    Ok(())
}

#[test]
fn a_gyorstar_legfeljebb_tiz_masodpercig_var_1147() -> Result<(), String> {
    assert_eq!(GYORSTAR_HATARIDO, std::time::Duration::from_secs(10));
    // a hosszú parancs a határidő után leáll, nem várja ki a végét
    let kezdet = std::time::Instant::now();
    let hiba = parancs_futtat(
        "sleep",
        &["5".to_string()],
        std::time::Duration::from_millis(100),
    );
    assert!(hiba.is_err(), "a túl hosszú parancs hiba");
    assert!(
        kezdet.elapsed() < std::time::Duration::from_secs(2),
        "a várakozás a határidő körül véget ér"
    );
    // a gyors parancs és a hiányzó parancs rendben van
    parancs_futtat("true", &[], std::time::Duration::from_secs(5))?;
    parancs_futtat(
        "picarust-nincs-ilyen-parancs-1147",
        &[],
        std::time::Duration::from_secs(5),
    )?;
    Ok(())
}

#[test]
fn a_gyorstar_jelzoje_a_sajat_adatmappaban_van_1147() -> Result<(), String> {
    let mappa = Ideiglenes::uj("jelzo-helye")?;
    let program = mappa.0.join("picarust");
    let regi_jel = mappa
        .0
        .join("icons")
        .join("hicolor")
        .join(".picarust-gyorstar-var");
    let uj_jel = mappa.0.join("picarust").join("gyorstar-var");
    // régi jelző a hicolor alatt: függő frissítés, egyszer törlődik
    std::fs::create_dir_all(regi_jel.parent().ok_or("nincs szülőmappa")?)
        .map_err(|hiba| hiba.to_string())?;
    std::fs::write(&regi_jel, b"").map_err(|hiba| hiba.to_string())?;
    let hivasok = std::cell::Cell::new(0_u32);
    let hibas = |_: &std::path::Path| -> Result<(), String> {
        hivasok.set(hivasok.get() + 1);
        Err("a gyorstár frissítése nem sikerült".to_string())
    };
    assert_eq!(telepit_belso(&mappa.0, &program, &hibas)?, 6);
    assert_eq!(hivasok.get(), 1);
    assert!(!regi_jel.is_file(), "a régi jelző törlődött");
    assert!(uj_jel.is_file(), "hiba után az új jelző marad");
    // siker után az új jelző is törlődik, újabb frissítés nem kell
    let jo = |_: &std::path::Path| -> Result<(), String> {
        hivasok.set(hivasok.get() + 1);
        Ok(())
    };
    assert_eq!(telepit_belso(&mappa.0, &program, &jo)?, 0);
    assert_eq!(hivasok.get(), 2);
    assert!(!uj_jel.is_file(), "siker után a jelző törlődik");
    assert_eq!(telepit_belso(&mappa.0, &program, &jo)?, 0);
    assert_eq!(hivasok.get(), 2);
    Ok(())
}

#[test]
fn a_nem_nulla_kilepesi_kod_hiba_es_ujra_probalja_1147() -> Result<(), String> {
    // a nem nulla kilépési kód hiba, nem siker
    assert!(
        parancs_futtat("false", &[], std::time::Duration::from_secs(5)).is_err(),
        "a nem nulla kilépési kód hiba"
    );
    let mappa = Ideiglenes::uj("kilepesi-kod")?;
    let program = mappa.0.join("picarust");
    let jel = mappa.0.join("picarust").join("gyorstar-var");
    let hibas = |_: &std::path::Path| -> Result<(), String> {
        parancs_futtat("false", &[], std::time::Duration::from_secs(5))
    };
    assert_eq!(telepit_belso(&mappa.0, &program, &hibas)?, 6);
    assert!(jel.is_file(), "hibás frissítés után a jelző megmarad");
    // a következő indítás kép írása nélkül is újra megpróbálja
    let hivasok = std::cell::Cell::new(0_u32);
    let jo = |_: &std::path::Path| -> Result<(), String> {
        hivasok.set(hivasok.get() + 1);
        Ok(())
    };
    assert_eq!(telepit_belso(&mappa.0, &program, &jo)?, 0);
    assert_eq!(hivasok.get(), 1, "a következő indítás újra próbálja");
    assert!(!jel.is_file());
    Ok(())
}
