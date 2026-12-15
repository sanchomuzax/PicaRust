//! Az állapotsor szövege a futtatott PicasaPy `status_text` kimenetével (#377). Az elvárt értékek
//! a `tests/data/allapotsor_picasapy_meres.rs` táblából jönnek, amelyet a `tests/allapotsor_meres.py`
//! a PicasaPy `app/formatting_status.py` futtatásával, magyar fordítással állít elő.

use super::*;

#[test]
fn a_sav_szelessege_elott_az_elotag_marad_el() {
    let teljes = "Mappa > ABCDEFGHIJKLMNOPQRSTUVWXYZ.jpg   DATE   SIZE";
    let elotag_nelkul = "ABCDEFGHIJKLMNOPQRSTUVWXYZ.jpg   DATE   SIZE";
    let szelesseg = |szoveg: &str| szoveg.chars().count() as f32 * 10.0;

    assert_eq!(allapot_roviditese(teljes, 440.0, szelesseg), elotag_nelkul);
}

#[test]
fn a_sav_nevkozepen_vag_es_megtartja_a_jobb_mezoket() {
    let teljes = "Mappa > ABCDEFGHIJKLMNOPQRSTUVWXYZ.jpg   DATE   SIZE";
    let vart = "ABCDEFG...Z.jpg   DATE   SIZE";
    let szelesseg = |szoveg: &str| szoveg.chars().count() as f32 * 10.0;

    assert_eq!(allapot_roviditese(teljes, 300.0, szelesseg), vart);
}

#[test]
fn a_fejnel_a_picasapy_meresi_hataran_torik() {
    let szelesseg = |szoveg: &str| match szoveg {
        "..." | "   DATE   SIZE" | "H" => 1.0,
        "A" => 11.3,
        _ => 100.0,
    };

    assert_eq!(
        allapot_roviditese("Mappa > ABCDEFGH   DATE   SIZE", 20.0, szelesseg),
        "...H   DATE   SIZE"
    );
}

#[test]
fn a_racsosszesito_tul_hosszu_farka_mellett_az_elso_mezo_harompont() {
    let teljes =
        "12 kép   2026. január 2., péntek   14 MB a lemezen   Címkék: család (12), természet (8)";
    let farok = "   2026. január 2., péntek   14 MB a lemezen   Címkék: család (12), természet (8)";
    let szelesseg = |szoveg: &str| szoveg.chars().count() as f32 * 10.0;

    assert_eq!(
        allapot_roviditese(teljes, 100.0, szelesseg),
        format!("...{farok}")
    );
}

#[test]
fn a_savba_fero_szoveg_valtozatlan_marad() {
    let teljes = "Mappa > kep.jpg   DATE   SIZE";
    let szelesseg = |szoveg: &str| szoveg.chars().count() as f32 * 10.0;

    assert_eq!(allapot_roviditese(teljes, 400.0, szelesseg), teljes);
}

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

#[test]
fn a_nezo_rovid_alakja_a_picasapy_viewer_info_short_kimenete() {
    use crate::feladat::Sorban;
    use crate::munkasok::Mappa;

    for sor in PICASAPY_NEZO_ROVID {
        let mut racs = Allapot::uj(4, std::sync::Arc::new(Sorban::uj()));
        let fotok: Vec<Foto> = (0..sor.osszes)
            .map(|idx| Foto {
                ut: std::path::Path::new(sor.mappa).join(if idx + 1 == sor.sorszam {
                    sor.nev.to_string()
                } else {
                    format!("masik_{idx}.jpg")
                }),
                meret: 100,
                mtime_ns: 0,
            })
            .collect();
        let cel_id = sor.sorszam - 1;
        let cel_ut = fotok[cel_id].ut.clone();
        racs.hozzaad(
            Mappa {
                ut: std::path::PathBuf::from(sor.mappa),
                nev: sor.mappa.to_string(),
                fotok,
            },
            sor.osszes,
        );
        let mut adatok = AllapotAdatok::new();
        adatok.insert(
            cel_ut.into_os_string(),
            AllapotAdat {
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
            },
        );
        racs.felirat_adatok_beallit(adatok);
        racs.nezett = Some(cel_id);

        let kapott = nezo_rovid_szoveg(&racs);
        assert_eq!(kapott, sor.vart, "eset: {}", sor.eset);
        assert!(
            !kapott.contains(&format!("{} > ", sor.mappa)),
            "mappa-előtag maradt a rövid alakban ({}): {kapott:?}",
            sor.eset
        );
        assert!(
            !kapott.contains(&format!("({} / {})", sor.osszes, sor.sorszam)),
            "számláló maradt a rövid alakban ({}): {kapott:?}",
            sor.eset
        );
    }
}

#[test]
fn a_kollazs_varakozas_szovege_a_picasapy_kimenete() {
    assert_eq!(KOLLAZS_VARAKOZAS, PICASAPY_KOLLAZS_VARAKOZAS);
}
