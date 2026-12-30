//! Az asztali fájl és a képek telepítésének próbái (#1147). Minden próba saját
//! ideiglenes mappába ír, a valódi adatmappa alá soha.

use std::path::PathBuf;

use super::{
    adatmappa_ertekekbol, asztali_szoveg, gyorstar_parancs, indits, parancs_futtat, telepit,
    telepit_belso, GYORSTAR_HATARIDO,
};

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
fn a_hatterszal_hiba_eseten_is_vege_er_1147() -> Result<(), String> {
    let mappa = Ideiglenes::uj("hatter")?;
    let fajl = mappa.0.join("nem-mappa");
    std::fs::write(&fajl, b"x").map_err(|hiba| hiba.to_string())?;
    // a hívó tovább indul: a szál nem akad el és nem omlik össze
    let szal = indits(Some(fajl), Some(mappa.0.join("picarust")), None)
        .ok_or_else(|| "a háttérszál nem indult el".to_string())?;
    szal.join()
        .map_err(|_| "a háttérszál összeomlott".to_string())?;
    let szal = indits(None, None, None).ok_or_else(|| "a háttérszál nem indult el".to_string())?;
    szal.join()
        .map_err(|_| "a háttérszál összeomlott".to_string())?;
    Ok(())
}

#[test]
fn a_kesz_asztali_fajlrol_jelzes_megy_1147() -> Result<(), String> {
    let mappa = Ideiglenes::uj("jelzes")?;
    let (jel_ki, jel_be) = std::sync::mpsc::channel();
    let szal = indits(
        Some(mappa.0.clone()),
        Some(mappa.0.join("picarust")),
        Some(jel_ki),
    )
    .ok_or_else(|| "a háttérszál nem indult el".to_string())?;
    // a jelzés csak kész asztali fájl után érkezhet, a felület erre állítja
    // újra az ablak azonosítóját
    jel_be
        .recv_timeout(std::time::Duration::from_secs(5))
        .map_err(|hiba| format!("nem érkezett jelzés: {hiba}"))?;
    let asztali = mappa.0.join("applications").join("picarust.desktop");
    assert!(
        asztali.is_file(),
        "a jelzés idején az asztali fájl már kész"
    );
    szal.join()
        .map_err(|_| "a háttérszál összeomlott".to_string())?;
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
    let irt = telepit_belso(&mappa.0, &mappa.0.join("picarust"), None, &gyorstar)?;
    assert_eq!(irt, 6, "a gyorstár hibája csak naplóba kerül");
    assert!(latta.get(), "az asztali fájl a gyorstár előtt elkészült");
    assert!(asztali.is_file());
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
