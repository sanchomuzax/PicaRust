//! Az alapértelmezett levelező nevének (#983) próbái.

use super::*;
use crate::megnyitas_ezzel_felulet::probamappa::Probamappa;

const DESKTOP: &str = "[Desktop Entry]\nName=Mail Program\nName[hu]=Levelező\nExec=mail %u\n\
                       [Desktop Action uj]\nName[hu_HU]=Új levél\n";

fn nyelvek(ertekek: &[&str]) -> Vec<String> {
    nyelv_jeloltek(&ertekek.iter().map(|e| (*e).to_owned()).collect::<Vec<_>>())
}

#[test]
fn a_nyelvi_alakok_a_pontosabbal_kezdodnek() {
    assert_eq!(nyelvek(&["", "hu_HU.UTF-8", "C"]), ["hu_HU", "hu"]);
    assert!(nyelvek(&["POSIX"]).is_empty());
}

#[test]
fn a_desktop_nev_a_nyelv_szerinti_csak_a_fo_szakaszbol() {
    assert_eq!(
        desktop_nev(DESKTOP, &nyelvek(&["hu_HU.UTF-8"])).as_deref(),
        Some("Levelező")
    );
    assert_eq!(
        desktop_nev(DESKTOP, &nyelvek(&["de_DE"])).as_deref(),
        Some("Mail Program")
    );
    assert_eq!(desktop_nev("[Desktop Entry]\nExec=x\n", &[]), None);
}

#[test]
fn a_kezelo_fajlja_az_adatmappakbol_utvonal_nelkul_keresett() -> Result<(), String> {
    let tar = Probamappa::uj("983-desktop")?;
    let alkalmazasok = tar.ut().join("applications");
    std::fs::create_dir_all(&alkalmazasok).map_err(|h| h.to_string())?;
    std::fs::write(alkalmazasok.join("posta.desktop"), DESKTOP).map_err(|h| h.to_string())?;
    let mappak = [tar.ut().join("nincs"), tar.ut().to_path_buf()];
    for azonosito in ["posta", "posta.desktop"] {
        assert_eq!(
            desktop_fajl_neve(azonosito, &mappak, &[]).as_deref(),
            Some("Mail Program")
        );
    }
    assert_eq!(
        desktop_fajl_neve("../applications/posta", &mappak, &[]),
        None
    );
    Ok(())
}

#[test]
fn az_elakadt_lekerdezes_nem_tartja_fel_a_kuldest() {
    let (enged, var) = std::sync::mpsc::channel::<()>();
    let elakadt = idokorlattal(Duration::from_millis(50), move || var.recv().is_ok());
    assert_eq!(elakadt, None);
    assert!(
        enged.send(()).is_ok(),
        "a lekérdezés nem a határidőn állt meg"
    );
    assert_eq!(idokorlattal(Duration::from_secs(30), || 7), Some(7));
}

/// A `shlwapi` lekérdezés lefordul és lefut (a gépen nem biztos, hogy van `mailto` társítás).
#[cfg(windows)]
#[test]
fn windowson_a_tarsitas_lekerdezese_lefut() {
    let kimenet = crate::elso_inditas::meghajtok::powershell_kimenet(WINDOWS_PARANCS);
    assert!(kimenet.is_ok(), "{kimenet:?}");
}
