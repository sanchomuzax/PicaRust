//! A megjegyzett választás fájljának tesztjei (#332).

use super::{irj, olvas};
use crate::megnyitas_ezzel_felulet::probamappa::Probamappa;

type Eredmeny = Result<(), String>;

#[test]
fn tipusonkent_egy_program_marad_meg_es_a_kesobbi_valasztas_nyer() -> Eredmeny {
    let mappa = Probamappa::uj("emlekfajl")?;
    // a program adatmappája az első választáskor még hiányozhat
    let fajl = mappa.ut().join("adat").join("tarsitasok.ini");
    assert_eq!(olvas(&fajl, "image/jpeg"), None);
    for (tipus, program) in [
        ("image/png", "eog.desktop"),
        ("image/jpeg", "gimp.desktop"),
        ("image/jpeg", "al/ristretto.desktop"),
    ] {
        irj(&fajl, tipus, program).map_err(|hiba| hiba.to_string())?;
    }
    assert_eq!(
        olvas(&fajl, "image/jpeg").as_deref(),
        Some("al/ristretto.desktop")
    );
    assert_eq!(olvas(&fajl, "image/png").as_deref(), Some("eog.desktop"));
    assert_eq!(olvas(&fajl, "image/tiff"), None);
    assert_eq!(
        std::fs::read_to_string(&fajl).map_err(|hiba| hiba.to_string())?,
        "image/jpeg=al/ristretto.desktop\nimage/png=eog.desktop\n"
    );
    // az írás átnevezéssel történik, ideiglenes fájl nem marad
    let maradt = std::fs::read_dir(mappa.ut().join("adat"))
        .map_err(|hiba| hiba.to_string())?
        .count();
    assert_eq!(maradt, 1);
    Ok(())
}

#[test]
fn a_serult_fajl_uresnek_szamit_es_ujra_irhato() -> Eredmeny {
    let mappa = Probamappa::uj("emlekserult")?;
    let fajl = mappa.ut().join("tarsitasok.ini");
    std::fs::write(&fajl, b"\xff\xfe nem szoveg").map_err(|hiba| hiba.to_string())?;
    assert_eq!(olvas(&fajl, "image/jpeg"), None);
    irj(&fajl, "image/jpeg", "gimp.desktop").map_err(|hiba| hiba.to_string())?;
    assert_eq!(olvas(&fajl, "image/jpeg").as_deref(), Some("gimp.desktop"));
    Ok(())
}

#[test]
fn a_sort_megtoro_ertek_nem_kerul_a_fajlba() -> Eredmeny {
    let mappa = Probamappa::uj("emlektores")?;
    let fajl = mappa.ut().join("tarsitasok.ini");
    for (tipus, program) in [
        ("image/jpeg", "a\nimage/png=b"),
        ("image/jpeg", "a\r"),
        ("x=y", "a"),
    ] {
        assert!(irj(&fajl, tipus, program).is_err(), "{tipus} {program}");
    }
    assert!(!fajl.exists());
    Ok(())
}
