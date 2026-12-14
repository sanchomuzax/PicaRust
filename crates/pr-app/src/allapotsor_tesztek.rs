//! Az állapotsor szövege a futtatott PicasaPy `status_text` kimenetével (#377). Az elvárt értékek
//! a `tests/data/allapotsor_picasapy_meres.rs` táblából jönnek, amelyet a `tests/allapotsor_meres.py`
//! a PicasaPy `app/formatting_status.py` futtatásával, magyar fordítással állít elő.

use super::*;
use crate::munkasok::Foto;
use std::path::PathBuf;

include!("../tests/data/allapotsor_picasapy_meres.rs");

fn tetelek(sor: &'static MeresSor) -> impl Iterator<Item = Tetel<'static>> {
    sor.kepek.iter().flat_map(|kep| {
        (0..kep.db).map(move |_| Tetel {
            meret: kep.meret,
            felvetel: kep.felvetel,
            fajlnap: kep.fajlnap,
            kulcsszavak: kep.kulcsszavak,
        })
    })
}

fn mert_szoveg(eset: &str) -> Result<(String, &'static str), String> {
    let sor = PICASAPY_MERES
        .iter()
        .find(|sor| sor.eset == eset)
        .ok_or_else(|| format!("nincs ilyen mérés: {eset}"))?;
    Ok((szoveg(tetelek(sor)), sor.vart))
}

#[test]
fn egy_datum_tartomany_es_datum_nelkul_a_picasapy_szovegevel() -> Result<(), String> {
    // a PicasaPy futtatásának kimenete: egy dátum (`il_GetSelectionInfo::5`), tartomány (`::4`)
    // és dátum nélküli alak
    for (eset, vart) in [
        (
            "egy_kep",
            "1 kép     2026. január 2., péntek      1,5 MB/lemez",
        ),
        (
            "tartomany",
            "2 kép     2026. január 2., péntek-2026. május 18., hétfő     37,5 MB a lemezen",
        ),
        ("datum_nelkul_kb", "1 kép   176 KB a lemezen"),
    ] {
        let (kapott, mert) = mert_szoveg(eset)?;
        assert_eq!(mert, vart, "a mért tábla eltér: {eset}");
        assert_eq!(kapott, vart, "eset: {eset}");
    }
    Ok(())
}

#[test]
fn minden_mert_eset_szovege_a_picasapy_status_text_kimenete() {
    for sor in PICASAPY_MERES {
        assert_eq!(szoveg(tetelek(sor)), sor.vart, "eset: {}", sor.eset);
    }
}

/// A mért egyképes eset úgy, ahogy az index és a bejárás adná.
fn egy_kep(sor: &EgyKepSor) -> (AllapotAdat, Foto) {
    let adat = AllapotAdat {
        meret: sor.meret,
        felveteli_ido: sor.felvetel.map(str::to_owned),
        fajl_ido: sor.fajlido.map(str::to_owned),
        fajl_ido_pozitiv: sor.fajlido_pozitiv,
        szelesseg: sor.szelesseg,
        magassag: sor.magassag,
        felirat: None,
        cimkek: Vec::new(),
        tajolas: 1,
        kulcsszavak: sor.kulcsszavak.map(str::to_owned),
    };
    let foto = Foto {
        ut: std::path::Path::new("album").join(sor.nev),
        meret: 0,
        mtime_ns: 0,
    };
    (adat, foto)
}

#[test]
fn egy_kijelolt_kep_sora_a_picasapy_photo_info_text_kimenete() {
    for sor in PICASAPY_EGY_KEP {
        let (adat, foto) = egy_kep(sor);
        assert_eq!(
            egy_kep_szovege(Some(&adat), &foto),
            sor.vart,
            "eset: {}",
            sor.eset
        );
    }
}

#[test]
fn egy_kep_indexadat_nelkul_a_nevet_es_a_bejaras_meretet_irja() {
    let foto = Foto {
        ut: std::path::PathBuf::from("album/kep.jpg"),
        meret: 2048,
        mtime_ns: 0,
    };
    assert_eq!(egy_kep_szovege(None, &foto), "kep.jpg   2 KB");
}

#[test]
fn a_nezo_sora_a_picasapy_mert_ekezetes_mappat_es_cimkesorrendet_hasznalja() -> Result<(), String> {
    let adat = AllapotAdat {
        meret: 826_368,
        felveteli_ido: Some("2026-01-02T10:11:12".to_owned()),
        fajl_ido: Some("2020-06-15T12:00:00".to_owned()),
        fajl_ido_pozitiv: true,
        szelesseg: Some(896),
        magassag: Some(1344),
        felirat: None,
        cimkek: Vec::new(),
        tajolas: 1,
        kulcsszavak: Some("AI image, tó".to_owned()),
    };
    let foto = Foto {
        ut: PathBuf::from("Nyaralás 2026/kep.jpg"),
        meret: 826_368,
        mtime_ns: 0,
    };
    let vart = PICASAPY_NEZO
        .iter()
        .find(|(eset, _)| *eset == "cimkek_a_szamlalo_utan")
        .map(|(_, vart)| *vart)
        .ok_or("hiányzik a PicasaPy nézőmérése")?;

    assert_eq!(nezo_sora(Some(&adat), &foto, 2, 3), vart);
    Ok(())
}

#[test]
fn a_mappafejlec_datuma_a_legkorabbi_felvetel_vagy_annak_hijan_a_fajlido() {
    let adat = |felvetel: Option<&str>, fajl: &str| AllapotAdat {
        meret: 1,
        felveteli_ido: felvetel.map(str::to_owned),
        fajl_ido: Some(fajl.to_owned()),
        fajl_ido_pozitiv: true,
        szelesseg: None,
        magassag: None,
        felirat: None,
        cimkek: Vec::new(),
        tajolas: 1,
        kulcsszavak: None,
    };
    let adatok: AllapotAdatok = [
        (
            "a/1.jpg",
            adat(Some("2026-05-18T10:00:00"), "2020-01-01T10:00:00"),
        ),
        ("a/2.jpg", adat(None, "2019-01-01T10:00:00")),
        ("b/1.jpg", adat(None, "2026-01-03T10:00:00")),
        ("b/2.jpg", adat(None, "2026-01-02T10:00:00")),
    ]
    .into_iter()
    .map(|(ut, adat)| (ut.into(), adat))
    .collect();
    let datumok = mappa_datumok(&adatok);
    let datum = |mappa: &str| datumok.get(std::path::Path::new(mappa)).map(String::as_str);
    assert_eq!(datum("a"), Some("2026. május 18., hétfő"));
    assert_eq!(datum("b"), Some("2026. január 2., péntek"));
    assert_eq!(datum("c"), None);
}
