//! A Finomhangolás-látogatás modelljének próbái (#551). Az elvárt láncok a PicasaPy valódi
//! futtatásából valók: `referencia/picasapy-finomhangolas/lanc.tsv`.

use super::{FinomErtekek, FinomMezo};
use crate::finomhangolas_minta::{minta_szin, mintaablak_oldala, szin_becsles, teruletatlag};
use crate::kepernyokep::picasapy_referencia_fajl;
use crate::szerkeszto::{Elonezet, Szerkeszto};
use image::{Rgb, RgbImage};
use std::sync::Arc;

const MEZOK: [FinomMezo; 4] = [
    FinomMezo::Fill,
    FinomMezo::Highlights,
    FinomMezo::Shadows,
    FinomMezo::Temperature,
];

/// Négy csúszka húzása és elengedése: a fogantyúk előnézete, majd a mentés.
fn huzas(szerkeszto: &mut Szerkeszto, ertekek: [f64; 4]) -> bool {
    for (mezo, ertek) in MEZOK.into_iter().zip(ertekek) {
        let _ = szerkeszto.finom_elonezet(mezo, ertek);
    }
    szerkeszto.finom_veglegesitese()
}

fn kep_72x50() -> RgbImage {
    RgbImage::from_fn(72, 50, |x, y| {
        Rgb([
            ((x * 3 + 40) % 210 + 25) as u8,
            ((y * 2 + 60) % 180 + 30) as u8,
            ((x + y + 90) % 200 + 20) as u8,
        ])
    })
}

fn tsv_sorok() -> Result<Vec<Vec<String>>, String> {
    let ut = picasapy_referencia_fajl("picasapy-finomhangolas/lanc.tsv")?;
    let szoveg = std::fs::read_to_string(ut).map_err(|h| h.to_string())?;
    Ok(szoveg
        .lines()
        .map(|sor| sor.split('\t').map(str::to_owned).collect())
        .collect())
}

fn minta_elonezet() -> Result<Elonezet, String> {
    let ut = picasapy_referencia_fajl("picasapy-finomhangolas/minta.jpg")?;
    let kep = image::open(ut).map_err(|h| h.to_string())?.into_rgb8();
    Ok(Elonezet::from(Arc::new(kep)))
}

fn betoltott(lanc: &str) -> Result<Szerkeszto, String> {
    let mut szerkeszto = Szerkeszto::betolt(1, lanc.to_owned());
    szerkeszto.kep_betoltve(1, lanc.to_owned(), minta_elonezet()?.kep);
    Ok(szerkeszto)
}

#[test]
fn finomhangolas_az_elso_huzas_uj_reteget_es_egy_visszavonasi_lepest_ad() {
    let mut szerkeszto = Szerkeszto::betolt(1, "autocolor=1;".to_owned());
    let elonezet = szerkeszto.finom_elonezet(FinomMezo::Fill, 0.5);
    assert_eq!(
        elonezet,
        "autocolor=1;finetune2=1,0.500000,0.000000,0.000000,00000000,0.000000;"
    );
    assert_eq!(
        szerkeszto.lanc(),
        "autocolor=1;",
        "az előnézet nem ír láncot"
    );
    assert!(szerkeszto.finom_veglegesitese());
    assert_eq!(szerkeszto.lanc(), elonezet);
    assert_eq!(
        szerkeszto.visszavonas_felirat(),
        "Visszavonás: Finomhangolás"
    );
    assert!(szerkeszto.visszavonas());
    assert_eq!(szerkeszto.lanc(), "autocolor=1;");
    assert_eq!(
        szerkeszto.visszavonas_felirat(),
        "Visszavonás: Automatikus szín"
    );
}

#[test]
fn finomhangolas_a_latogatas_tovabbi_huzasai_ugyanazt_a_reteget_irjak_lepes_nelkul() {
    let mut szerkeszto = Szerkeszto::betolt(1, "autocolor=1;".to_owned());
    assert!(huzas(&mut szerkeszto, [0.5, 0.0, 0.0, 0.0]));
    assert!(huzas(&mut szerkeszto, [0.5, 0.2, 0.15, -0.25]));
    assert_eq!(
        szerkeszto.lanc(),
        "autocolor=1;finetune2=1,0.500000,0.200000,0.150000,00000000,-0.250000;"
    );
    // a látogatás egyetlen lépés: egy Visszavonás a látogatás előtti láncra áll
    assert!(szerkeszto.visszavonas());
    assert_eq!(szerkeszto.lanc(), "autocolor=1;");
}

#[test]
fn finomhangolas_a_csuszka_ertekei_a_picasapy_tartomanyara_szorulnak() {
    let mut szerkeszto = Szerkeszto::betolt(1, String::new());
    let lanc = szerkeszto.finom_elonezet(FinomMezo::Highlights, 0.9);
    assert_eq!(
        lanc,
        "finetune2=1,0.000000,0.480000,0.000000,00000000,0.000000;"
    );
    let lanc = szerkeszto.finom_elonezet(FinomMezo::Temperature, -3.0);
    assert_eq!(
        lanc,
        "finetune2=1,0.000000,0.480000,0.000000,00000000,-1.000000;"
    );
    let lanc = szerkeszto.finom_elonezet(FinomMezo::Fill, f64::NAN);
    assert_eq!(
        lanc,
        "finetune2=1,0.000000,0.480000,0.000000,00000000,-1.000000;"
    );
}

#[test]
fn finomhangolas_csupa_nulla_latogatas_nyom_nelkul_eltunik_es_az_ujra_visszaall() {
    let mut szerkeszto = Szerkeszto::betolt(1, "enhance=1;autocolor=1;".to_owned());
    assert!(szerkeszto.visszavonas());
    assert_eq!(szerkeszto.ujra_felirat(), "Újra: Automatikus szín");
    assert!(huzas(&mut szerkeszto, [0.0, 0.2, 0.0, 0.0]));
    assert_eq!(
        szerkeszto.ujra_felirat(),
        "Újra",
        "az első lépés üríti az Újra vermet"
    );
    assert!(huzas(&mut szerkeszto, [0.0, 0.0, 0.0, 0.0]));
    assert_eq!(szerkeszto.lanc(), "enhance=1;");
    assert_eq!(
        szerkeszto.visszavonas_felirat(),
        "Visszavonás: Jó napom van"
    );
    assert_eq!(szerkeszto.ujra_felirat(), "Újra: Automatikus szín");
}

#[test]
fn finomhangolas_nyitatlan_latogatasnal_az_ures_huzas_semmit_nem_valtoztat() {
    let mut szerkeszto = Szerkeszto::betolt(1, "autocolor=1;".to_owned());
    assert!(!huzas(&mut szerkeszto, [0.0; 4]));
    assert_eq!(szerkeszto.lanc(), "autocolor=1;");
    assert_eq!(
        szerkeszto.visszavonas_felirat(),
        "Visszavonás: Automatikus szín"
    );
}

#[test]
fn finomhangolas_masik_muvelet_lezarja_a_latogatast_es_a_kovetkezo_huzas_uj_reteg() {
    let mut szerkeszto = Szerkeszto::betolt(1, String::new());
    assert!(huzas(&mut szerkeszto, [0.5, 0.0, 0.0, 0.0]));
    assert!(szerkeszto.effekt_alkalmazasa("autolight"));
    assert!(huzas(&mut szerkeszto, [0.25, 0.0, 0.0, 0.0]));
    assert_eq!(
        szerkeszto.lanc(),
        "finetune2=1,0.500000,0.000000,0.000000,00000000,0.000000;autolight=1;\
         finetune2=1,0.250000,0.000000,0.000000,00000000,0.000000;"
    );
    assert!(szerkeszto.visszavonas());
    assert!(szerkeszto.visszavonas());
    assert_eq!(
        szerkeszto.lanc(),
        "finetune2=1,0.500000,0.000000,0.000000,00000000,0.000000;"
    );
}

#[test]
fn finomhangolas_a_megszakitott_huzas_visszaallitja_a_csuszkakat_es_nem_ir_lancot() {
    let mut szerkeszto = Szerkeszto::betolt(1, String::new());
    assert!(huzas(&mut szerkeszto, [0.5, 0.0, 0.0, 0.0]));
    let _ = szerkeszto.finom_elonezet(FinomMezo::Fill, 0.9);
    assert!((szerkeszto.finom_csuszkak().fill - 0.9).abs() < 1e-9);
    assert!(szerkeszto.finom_megszakitasa());
    assert!((szerkeszto.finom_csuszkak().fill - 0.5).abs() < 1e-9);
    assert_eq!(
        szerkeszto.lanc(),
        "finetune2=1,0.500000,0.000000,0.000000,00000000,0.000000;"
    );
    assert!(
        !szerkeszto.finom_megszakitasa(),
        "húzás nélkül nincs mit visszaállítani"
    );
}

#[test]
fn finomhangolas_visszavonas_es_ujra_alaphelyzetbe_viszi_a_csuszkakat_es_zarja_a_latogatast() {
    let mut szerkeszto = Szerkeszto::betolt(1, String::new());
    assert!(huzas(&mut szerkeszto, [0.5, 0.24, 0.12, 0.4]));
    assert!(szerkeszto.visszavonas());
    assert_eq!(szerkeszto.finom_csuszkak(), FinomErtekek::default());
    assert!(szerkeszto.ujra());
    assert_eq!(szerkeszto.finom_csuszkak(), FinomErtekek::default());
    // az Újra után a következő húzás új réteg és új lépés
    assert!(huzas(&mut szerkeszto, [0.3, 0.0, 0.0, 0.0]));
    assert_eq!(
        szerkeszto.lanc(),
        "finetune2=1,0.500000,0.240000,0.120000,00000000,0.400000;\
         finetune2=1,0.300000,0.000000,0.000000,00000000,0.000000;"
    );
}

#[test]
fn finomhangolas_a_semleges_szin_a_csuszkak_mellett_ugyanabba_a_retegbe_kerul() {
    let mut szerkeszto = Szerkeszto::betolt(1, "enhance=1;".to_owned());
    assert!(huzas(&mut szerkeszto, [0.5, 0.2, 0.15, -0.25]));
    assert!(szerkeszto.finom_semleges_beallitasa([0x11, 0x22, 0x33]));
    assert_eq!(
        szerkeszto.lanc(),
        "enhance=1;finetune2=1,0.500000,0.200000,0.150000,ff112233,-0.250000;"
    );
    assert_eq!(szerkeszto.finom_semleges_szin(), Some([0x11, 0x22, 0x33]));
    assert!(szerkeszto.visszavonas());
    assert_eq!(
        szerkeszto.lanc(),
        "enhance=1;",
        "a pipetta ugyanabban a látogatásban van"
    );
    assert_eq!(szerkeszto.finom_semleges_szin(), None);
}

#[test]
fn finomhangolas_a_pipetta_nyitatlan_latogatasnal_csuszka_nelkuli_reteget_fuz() {
    let mut szerkeszto = Szerkeszto::betolt(1, String::new());
    assert!(szerkeszto.finom_semleges_beallitasa([0x6b, 0x80, 0x88]));
    assert_eq!(
        szerkeszto.lanc(),
        "finetune2=1,0.000000,0.000000,0.000000,ff6b8088,0.000000;"
    );
    assert_eq!(
        szerkeszto.visszavonas_felirat(),
        "Visszavonás: Finomhangolás"
    );
    // a csúszka-húzás ezután a pipetta rétegét írja, a színt megtartva
    assert!(huzas(&mut szerkeszto, [0.0, 0.1, 0.0, 0.0]));
    assert_eq!(
        szerkeszto.lanc(),
        "finetune2=1,0.000000,0.100000,0.000000,ff6b8088,0.000000;"
    );
}

#[test]
fn finomhangolas_a_minta_alapja_a_latogatas_elotti_lanc() {
    let mut szerkeszto = Szerkeszto::betolt(1, "autocolor=1;".to_owned());
    assert_eq!(szerkeszto.finom_minta_alap(), "autocolor=1;");
    assert!(huzas(&mut szerkeszto, [0.5, 0.0, 0.0, 0.0]));
    assert_eq!(szerkeszto.finom_minta_alap(), "autocolor=1;");
    assert!(szerkeszto.effekt_alkalmazasa("autolight"));
    assert_eq!(szerkeszto.finom_minta_alap(), szerkeszto.lanc());
}

#[test]
fn finomhangolas_a_szin_palca_becslese_a_picasapy_ertekeit_adja() {
    // PicasaPy: `estimate_neutral_color` ugyanezen a mintaképen (.tmp-ben futtatva)
    assert_eq!(szin_becsles(&kep_72x50()), [136, 128, 147]);
    let meleg = RgbImage::from_pixel(30, 20, Rgb([180, 150, 120]));
    assert_eq!(szin_becsles(&meleg), [154, 128, 102]);
    let fekete = RgbImage::from_pixel(10, 10, Rgb([0, 0, 0]));
    assert_eq!(szin_becsles(&fekete), [128, 128, 128]);
}

#[test]
fn finomhangolas_a_pipetta_teruletatlaga_a_picasapy_ertekeit_adja() {
    let kep = kep_72x50();
    for (nx, ny, arany, oldal, vart) in [
        (0.5, 0.5, 1.0, 5, Some([173, 138, 170])),
        (0.0, 0.0, 1.0, 5, Some([68, 92, 112])),
        (1.0, 1.0, 1.0, 5, Some([65, 186, 28])),
        (0.31, 0.77, 1.0, 5, Some([131, 166, 170])),
        (0.5, 0.5, 0.4, 3, Some([173, 138, 170])),
    ] {
        assert_eq!(
            mintaablak_oldala(arany),
            oldal,
            "ablak a(z) {arany} aránynál"
        );
        assert_eq!(
            teruletatlag(&kep, nx, ny, mintaablak_oldala(arany)),
            vart,
            "({nx}, {ny}) pont"
        );
    }
    assert_eq!(
        teruletatlag(&kep, 1.2, 0.5, 5),
        None,
        "a képen kívüli pont nem minta"
    );
}

#[test]
fn finomhangolas_a_picasapy_lanc_sora_lepesenkent_egyezik() -> Result<(), String> {
    let sorok = tsv_sorok()?;
    assert!(sorok.len() >= 19, "a referencia lánc-táblája hiányos");
    let elonezet = minta_elonezet()?;
    let mut sz = betoltott("")?;
    for sor in &sorok {
        let [kulcs, lanc, undo, redo] = sor.as_slice() else {
            return Err(format!("hibás sor: {sor:?}"));
        };
        match kulcs.as_str() {
            "alap" => {}
            "derites-huzas" => {
                let _ = sz.finom_elonezet(FinomMezo::Fill, 0.504505);
                assert!(sz.finom_veglegesitese());
            }
            "tobb-csuszka" => assert!(huzas(&mut sz, [0.5, 0.24, 0.12, 0.4])),
            "visszavonas" => assert!(sz.visszavonas()),
            "ujra" => assert!(sz.ujra()),
            "fulvaltas-utan" => {
                sz.finom_latogatas_lezar();
                assert!(huzas(&mut sz, [0.3, 0.0, 0.0, 0.0]));
            }
            "ket-visszavonas" => {
                assert!(sz.visszavonas());
                assert!(sz.visszavonas());
            }
            "uj-latogatas" => {
                assert!(sz.ujra());
                assert!(sz.ujra());
                sz.finom_latogatas_lezar();
                assert!(huzas(&mut sz, [0.0, 0.2, 0.0, 0.0]));
            }
            "csupa-nulla" => assert!(huzas(&mut sz, [0.0; 4])),
            "tiszta" => {
                while sz.visszavonhato() {
                    assert!(sz.visszavonas());
                }
                sz.finom_latogatas_lezar();
            }
            "tiszta-ujra" => {}
            "feny-palca-1" => assert!(sz.effekt_alkalmazasa("autolight")),
            "feny-palca-ismet" => {
                assert!(
                    !sz.effekt_alkalmazasa("autolight"),
                    "az ismételt kattintás semmi"
                );
            }
            "feny-palca-es-huzas" => assert!(huzas(&mut sz, [0.5, 0.0, 0.0, 0.0])),
            "tiszta-feny-palca" => {
                assert!(sz.visszavonas());
                assert!(sz.visszavonas());
                sz.finom_latogatas_lezar();
            }
            k if k.starts_with("pipetta-") => {
                let (nx, ny) = if k.starts_with("pipetta-kozep") {
                    (0.5, 0.5)
                } else {
                    (0.31, 0.77)
                };
                let rgb = minta_szin(&elonezet, sz.finom_minta_alap(), sz.crop(), nx, ny)
                    .ok_or("a pipetta nem kapott mintát")?;
                assert!(sz.finom_semleges_beallitasa(rgb));
            }
            k if k.starts_with("szin-palca-") => assert!(sz.finom_szin_palca()),
            "huzott" => {
                assert!(huzas(&mut sz, [0.5, 0.24, 0.12, 0.4]));
                let rgb = minta_szin(&elonezet, sz.finom_minta_alap(), sz.crop(), 0.5, 0.5)
                    .ok_or("a pipetta nem kapott mintát")?;
                assert!(sz.finom_semleges_beallitasa(rgb));
            }
            masik => return Err(format!("ismeretlen lépés: {masik}")),
        }
        // a PicasaPy futásában a pipetta és a pálca után visszavonás és lezárás következik
        assert_eq!(sz.lanc(), lanc, "lánc a(z) {kulcs} lépés után");
        assert_eq!(
            sz.visszavonas_felirat(),
            *undo,
            "Visszavonás felirat: {kulcs}"
        );
        assert_eq!(sz.ujra_felirat(), *redo, "Újra felirat: {kulcs}");
        if kulcs.starts_with("pipetta-") || kulcs.starts_with("szin-palca-") {
            assert!(sz.visszavonas());
            sz.finom_latogatas_lezar();
        }
    }
    Ok(())
}
