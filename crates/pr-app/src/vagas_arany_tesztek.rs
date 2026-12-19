//! A képarány-lista és az egyéni arányok egységpróbái (#552).
//!
//! A JSON-minták a PicasaPy `serialize_custom_aspect_ratios` és `parse_custom_aspect_ratios`
//! tényleges futásából valók (mércepillanatkép, PicasaPy venv), nem kézzel írt feltevések.

use super::{
    egyeni_arany_felvetele, egyeni_arany_torlese, egyeni_aranyok_olvasasa, egyeni_aranyok_szovege,
    kivalasztott_arany, meret_ertelmezese, meret_szurese, EgyeniArany,
};

fn arany(nev: &str, szelesseg: f64, magassag: f64) -> EgyeniArany {
    EgyeniArany {
        nev: nev.to_owned(),
        szelesseg,
        magassag,
    }
}

/// A PicasaPy által a három minta felvétele után kiírt szöveg (ékezetes névvel).
const PICASAPY_SZOVEG: &str = r#"[{"name": "Kisméretű nyomat", "width": 4.0, "height": 6.0}, {"name": "Panoráma", "width": 4.5, "height": 3.0}, {"name": "Szóköz", "width": 2.5, "height": 1.25}]"#;

fn picasapy_lista() -> Vec<EgyeniArany> {
    vec![
        arany("Kisméretű nyomat", 4.0, 6.0),
        arany("Panoráma", 4.5, 3.0),
        arany("Szóköz", 2.5, 1.25),
    ]
}

#[test]
fn a_picasapy_altal_irt_szoveget_beolvassa() {
    assert_eq!(
        egyeni_aranyok_olvasasa(Some(PICASAPY_SZOVEG)),
        picasapy_lista()
    );
}

#[test]
fn a_kiirt_szoveget_a_picasapy_alakjaban_irja_es_visszaolvassa() {
    let szoveg = egyeni_aranyok_szovege(&picasapy_lista());
    // a PicasaPy `json.dumps` kimenetével azonos alak, karakterre pontosan
    assert_eq!(szoveg, PICASAPY_SZOVEG);
    assert_eq!(egyeni_aranyok_olvasasa(Some(&szoveg)), picasapy_lista());
}

#[test]
fn sertett_vagy_hianyzo_beallitas_ures_listat_ad() {
    assert!(egyeni_aranyok_olvasasa(None).is_empty());
    assert!(egyeni_aranyok_olvasasa(Some("")).is_empty());
    assert!(egyeni_aranyok_olvasasa(Some("{nem json")).is_empty());
    assert!(egyeni_aranyok_olvasasa(Some(r#"{"name": "A"}"#)).is_empty());
}

#[test]
fn az_ervenytelen_elemeket_kihagyja_a_ervenyeseket_megtartja() {
    // a PicasaPy `parse_custom_aspect_ratios` ugyanerre a bemenetre csak a "B" tételt adta
    let nyers = r#"[{"name":"A","width":0,"height":2},{"name":"B","width":3,"height":2},{"name":"","width":3,"height":2},5]"#;
    assert_eq!(
        egyeni_aranyok_olvasasa(Some(nyers)),
        vec![arany("B", 3.0, 2.0)]
    );
}

#[test]
fn a_felvetel_a_picasapy_szabalyait_koveti() {
    let mut lista = Vec::new();
    lista = egyeni_arany_felvetele(&lista, 4.0, 6.0, "Kisméretű nyomat");
    lista = egyeni_arany_felvetele(&lista, 4.5, 3.0, "Panoráma");
    // pontos duplikátum, nulla méret és üres név változatlanul hagyja a listát
    lista = egyeni_arany_felvetele(&lista, 4.0, 6.0, "Kisméretű nyomat");
    lista = egyeni_arany_felvetele(&lista, 0.0, 6.0, "Hibás");
    lista = egyeni_arany_felvetele(&lista, 5.0, 7.0, "   ");
    lista = egyeni_arany_felvetele(&lista, 2.5, 1.25, "  Szóköz  ");
    assert_eq!(lista, picasapy_lista());
}

#[test]
fn a_torles_a_nev_es_a_ket_meret_egyezesere_torol() {
    let lista = picasapy_lista();
    assert_eq!(
        egyeni_arany_torlese(&lista, "Panoráma", 4.5, 3.0),
        vec![
            arany("Kisméretű nyomat", 4.0, 6.0),
            arany("Szóköz", 2.5, 1.25)
        ]
    );
    // másik méret vagy név esetén nincs törlés
    assert_eq!(egyeni_arany_torlese(&lista, "Panoráma", 4.5, 3.5), lista);
    assert_eq!(egyeni_arany_torlese(&lista, "panoráma", 4.5, 3.0), lista);
}

#[test]
fn a_felirat_szelesseg_x_magassag_harom_szokozzel_a_nev() {
    assert_eq!(
        arany("Kisméretű nyomat", 4.0, 6.0).felirat(),
        "4 x 6   Kisméretű nyomat"
    );
    assert_eq!(arany("Panoráma", 4.5, 3.0).felirat(), "4.5 x 3   Panoráma");
}

#[test]
fn a_kivalasztott_arany_a_picasapy_kepletevel_szamol() {
    let egyeni = picasapy_lista();
    // Kézi: nincs rögzített arány
    assert_eq!(kivalasztott_arany(0, false, (400, 300), &egyeni), 0.0);
    assert_eq!(kivalasztott_arany(0, true, (400, 300), &egyeni), 0.0);
    // 4:3 és elforgatva
    let negy_harom = kivalasztott_arany(9, false, (400, 300), &egyeni);
    assert!((negy_harom - 4.0 / 3.0).abs() < 1e-12);
    assert!((kivalasztott_arany(9, true, (400, 300), &egyeni) - 0.75).abs() < 1e-12);
    // 9x13 (13/9) mindig fekvő arány
    assert!((kivalasztott_arany(3, false, (300, 400), &egyeni) - 13.0 / 9.0).abs() < 1e-12);
    // Jelenlegi méretarány: fekvő képnél a kép aránya, álló képnél a PicasaPy megfordítja
    assert!((kivalasztott_arany(1, false, (400, 300), &egyeni) - 4.0 / 3.0).abs() < 1e-12);
    assert!((kivalasztott_arany(1, false, (300, 400), &egyeni) - 4.0 / 3.0).abs() < 1e-12);
    // egyéni arány: a 13. index az első egyéni tétel (4 x 6, tehát 1,5)
    assert!((kivalasztott_arany(13, false, (400, 300), &egyeni) - 1.5).abs() < 1e-12);
    assert!((kivalasztott_arany(13, true, (400, 300), &egyeni) - 2.0 / 3.0).abs() < 1e-12);
    // álló egyéni arány (2 x 5) is fekvő alakot ad
    let allo = vec![arany("Álló", 2.0, 5.0)];
    assert!((kivalasztott_arany(13, false, (400, 300), &allo) - 2.5).abs() < 1e-12);
}

#[test]
fn a_tulindexelt_kivalasztas_az_utolso_tetelre_esik() {
    // törlés után a tárolt index a lista végére szorul (PicasaPy `selectedPreset`)
    let egyeni = picasapy_lista();
    let utolso = kivalasztott_arany(15, false, (400, 300), &egyeni);
    assert!((kivalasztott_arany(99, false, (400, 300), &egyeni) - utolso).abs() < 1e-12);
    assert!((utolso - 2.0).abs() < 1e-12);
}

#[test]
fn a_meret_vesszovel_es_ponttal_is_ertelmezheto_es_legalabb_0_01() {
    // a PicasaPy `parseDimension`: a vessző pontra cserélődik, a legkisebb méret 0,01
    assert_eq!(meret_ertelmezese("4"), Some(4.0));
    assert_eq!(meret_ertelmezese("2,5"), Some(2.5));
    assert_eq!(meret_ertelmezese("2.5"), Some(2.5));
    assert_eq!(meret_ertelmezese("4."), Some(4.0));
    assert_eq!(meret_ertelmezese(".5"), Some(0.5));
    assert_eq!(meret_ertelmezese("0,01"), Some(0.01));
    assert_eq!(meret_ertelmezese(""), None);
    assert_eq!(meret_ertelmezese("."), None);
    assert_eq!(meret_ertelmezese("0"), None);
    assert_eq!(meret_ertelmezese("0,009"), None);
    assert_eq!(meret_ertelmezese(&"9".repeat(400)), None);
}

#[test]
fn a_mezo_csak_szamjegyet_es_egy_tizedesjelet_enged() {
    // a PicasaPy `^[0-9]*[.,]?[0-9]*$` ellenőrzője: a tiltott billentyű nem jut a mezőbe
    assert_eq!(meret_szurese("12"), "12");
    assert_eq!(meret_szurese("12a3"), "123");
    assert_eq!(meret_szurese("-5"), "5");
    assert_eq!(meret_szurese("1,2,3"), "1,23");
    assert_eq!(meret_szurese("1.2.3"), "1.23");
    assert_eq!(meret_szurese("1,2.3"), "1,23");
    assert_eq!(meret_szurese(","), ",");
    assert_eq!(meret_szurese("1e5"), "15");
    assert_eq!(meret_szurese(""), "");
}
