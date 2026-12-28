//! Az új mappa logikájának próbái (#548), kizárólag ideiglenes mappán.

use std::fs;

use super::*;
use crate::athelyezes::tesztek::{ir, Tar};

type Eredmeny = Result<(), String>;

#[test]
fn a_mappanev_levagodik_es_a_tiltott_vagy_ures_nev_okot_ad() {
    assert_eq!(mappanev("  Nyaralás  "), Ok("Nyaralás".to_owned()));
    assert_eq!(
        mappanev("   "),
        Err("A mappanév nem lehet üres.".to_owned())
    );
    for tiltott in ['<', '>', ':', '"', '/', '\\', '|', '?', '*'] {
        assert_eq!(
            mappanev(&format!("a{tiltott}b")),
            Err(format!(
                "A mappanév nem tartalmazhatja ezt a karaktert: „{tiltott}”."
            ))
        );
    }
}

#[test]
fn a_datummezo_iso_es_magyar_alakot_is_elfogad() {
    for (mezo, iso) in [
        ("", Some("")),
        ("  ", Some("")),
        ("2024-07-05", Some("2024-07-05")),
        ("2024-7-5", Some("2024-07-05")),
        ("2024. 07. 05.", Some("2024-07-05")),
        ("2024.7.5", Some("2024-07-05")),
        ("2024. 02. 30.", None),
        ("24. 07. 05.", None),
        ("tavaly", None),
        // a hónap nevét is elfogadja, hosszú és rövid alakban, kis- és nagybetűvel
        ("2024. július 5.", Some("2024-07-05")),
        (concat!("2024. jú", "l. 5."), Some("2024-07-05")),
        ("2024. Július 5.", Some("2024-07-05")),
        ("2024. január 31.", Some("2024-01-31")),
        ("2024. december 24.", Some("2024-12-24")),
        ("2024. febr. 29.", Some("2024-02-29")),
        ("2024. február 30.", None),
        ("július 5.", None),
        ("2024. július", None),
        ("2024. 07. július 5.", None),
    ] {
        assert_eq!(datum_iso(mezo).as_deref(), iso, "{mezo}");
    }
    // minden hónap hosszú és rövid alakja a saját sorszámát adja
    for (hely, (hosszu, rovid)) in [
        ("január", "jan"),
        ("február", "febr"),
        ("március", concat!("má", "rc")),
        ("április", concat!("á", "pr")),
        ("május", "máj"),
        ("június", concat!("jú", "n")),
        ("július", concat!("jú", "l")),
        ("augusztus", "aug"),
        ("szeptember", "szept"),
        ("október", "okt"),
        ("november", "nov"),
        ("december", "dec"),
    ]
    .iter()
    .enumerate()
    {
        let iso = format!("2024-{:02}-05", hely + 1);
        for nev in [hosszu, rovid] {
            let mezo = format!("2024. {nev} 5.");
            assert_eq!(datum_iso(&mezo).as_deref(), Some(iso.as_str()), "{mezo}");
        }
    }
    // ékezet nélküli alak és betűvel hosszabb alak sem hónapnév
    for hibas in ["2024. januar 5.", "2024. julius 5.", "2024. decxyz 5."] {
        assert_eq!(datum_iso(hibas), None, "{hibas}");
    }
    assert_eq!(datum_mezo("2024-07-05"), "2024. 07. 05.");
    assert_eq!(datum_mezo(""), "");
}

#[test]
fn a_kezdo_datum_a_kep_napja_egy_masodperccel_kesobb() {
    let ma = "2026-12-16";
    assert_eq!(kezdo_datum(Some("2024-07-15T10:00:00"), ma), "2024-07-15");
    assert_eq!(kezdo_datum(Some("2024-07-15 23:59:59"), ma), "2024-07-16");
    assert_eq!(kezdo_datum(Some("2024-12-31T23:59:59"), ma), "2025-01-01");
    assert_eq!(kezdo_datum(Some("2024-02-28T23:59:59"), ma), "2024-02-29");
    assert_eq!(kezdo_datum(Some("2024-07-15"), ma), "2024-07-15");
    assert_eq!(kezdo_datum(Some("2024-02-30T00:00:00"), ma), ma);
    assert_eq!(kezdo_datum(None, ma), ma);
}

#[test]
fn hibas_ora_perc_vagy_masodperc_eseten_a_mai_nap() {
    let ma = "2026-12-16";
    for hibas in ["24:00:00", "10:60:00", "10:00:60", "99:99:99"] {
        let ido = format!("2024-07-15T{hibas}");
        assert_eq!(kezdo_datum(Some(&ido), ma), ma, "{ido}");
    }
    // ami nem idő alakú, az a PicasaPy mintájában kimarad: marad a nap
    for nem_ido in ["2024-07-15T10", "2024-07-15Tdélben"] {
        assert_eq!(kezdo_datum(Some(nem_ido), ma), "2024-07-15", "{nem_ido}");
    }
    assert_eq!(
        kezdo_datum(Some("2024-07-15T23:59:59.250"), ma),
        "2024-07-16"
    );
}

#[test]
fn a_mappa_a_tulajdonsagaival_jon_letre() -> Eredmeny {
    let tar = Tar::uj("uj-letrehoz")?;
    let szulo = tar.mappa("Nyári képek")?;
    let t = MappaTulajdonsagok {
        datum: "2024-07-15".to_owned(),
        leiras: "Tó".to_owned(),
        ..MappaTulajdonsagok::default()
    };

    let uj = letrehoz(&szulo, " Őszi válogatás ", &t)?;

    assert_eq!(uj, szulo.join("Őszi válogatás"));
    assert_eq!(
        fs::read_to_string(uj.join(".picasa.ini")).map_err(|h| h.to_string())?,
        "[Picasa]\r\ndate=45488.000000\r\ndescription=Tó\r\n"
    );
    Ok(())
}

#[test]
fn ures_tiltott_vagy_foglalt_nevnel_semmi_nem_irodik() -> Eredmeny {
    let tar = Tar::uj("uj-hibas")?;
    let szulo = tar.mappa("innen")?;
    ir(&szulo.join("van/a.jpg"), b"kep")?;
    ir(&szulo.join("fajl"), b"nem mappa")?;
    let elotte = nevek(&szulo)?;
    let t = MappaTulajdonsagok {
        datum: "2024-07-15".to_owned(),
        ..MappaTulajdonsagok::default()
    };

    for nev in ["", "  ", "a/b", "..", ".", "van", "fajl"] {
        let hiba = letrehoz(&szulo, nev, &t);
        assert!(hiba.is_err(), "{nev:?}: {hiba:?}");
    }
    assert!(letrehoz(&szulo, "van", &t)
        .is_err_and(|ok| ok.starts_with("Már létezik ilyen nevű mappa: ")));
    assert_eq!(nevek(&szulo)?, elotte);
    assert_eq!(nevek(&szulo.join("van"))?, vec!["a.jpg"]);
    Ok(())
}

fn nevek(mappa: &Path) -> Result<Vec<String>, String> {
    let mut nevek = Vec::new();
    for elem in fs::read_dir(mappa).map_err(|h| h.to_string())? {
        let elem = elem.map_err(|h| h.to_string())?;
        nevek.push(elem.file_name().to_string_lossy().into_owned());
    }
    nevek.sort();
    Ok(nevek)
}

#[test]
fn az_uj_album_datuma_a_kep_ideje_minusz_egy_masodperc_napja() {
    // PicasaPy `ujmappa_datum.js` `albumDatum` (#990)
    for (felvetel, vart) in [
        (Some("2024-07-15T10:00:00"), "2024-07-15"),
        (Some("2024-07-15T00:00:00"), "2024-07-14"),
        (Some("2024-07-15"), "2024-07-14"),
        (Some("2024-03-01 00:00:00"), "2024-02-29"),
        (Some("2024-01-01T00:00:00"), "2023-12-31"),
        (Some("2024-05-01T00:00:00"), "2024-04-30"),
        (Some("2024-02-30T10:00:00"), ""),
        (Some("2024-07-15T25:00:00"), ""),
        (Some("nem dátum"), ""),
        (None, ""),
    ] {
        assert_eq!(album_kezdo_datum(felvetel), vart, "{felvetel:?}");
    }
}
