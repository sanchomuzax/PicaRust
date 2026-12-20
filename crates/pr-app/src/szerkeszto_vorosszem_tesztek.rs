//! A Vörösszem puffer próbái (#598): a három automatika-állapot a
//! PicasaPy futtatásából mért ini-sorokkal és képpontokkal.

use super::super::Szerkeszto;
use super::{SzemkorNorm, VorosszemAutoEredmeny};
use image::{Rgb, RgbImage};
use std::sync::Arc;

/// A PicasaPy futtatásából mért minta (#598): 400x300, háttér
/// (120,110,100), két szemfolt (200,40,30) a (100,100) és (200,100)
/// körül, piros ruha (210,50,40), csillanás az első szemben.
fn minta() -> RgbImage {
    let mut kep = RgbImage::from_pixel(400, 300, Rgb([120, 110, 100]));
    for y in 90..110 {
        for x in 90..110 {
            kep.put_pixel(x, y, Rgb([200, 40, 30]));
        }
        for x in 190..210 {
            kep.put_pixel(x, y, Rgb([200, 40, 30]));
        }
    }
    for y in 220..280 {
        for x in 260..380 {
            kep.put_pixel(x, y, Rgb([210, 50, 40]));
        }
    }
    kep.put_pixel(95, 95, Rgb([240, 240, 240]));
    kep
}

fn szerkeszto(lanc: &str) -> Szerkeszto {
    let mut szerkeszto = Szerkeszto::betolt(0, lanc.to_owned());
    assert!(szerkeszto.kep_betoltve(0, lanc.to_owned(), Arc::new(minta())));
    szerkeszto.set_aktiv_eszkoz("redeye");
    szerkeszto
}

/// Modell és arc: a mért szemkörök (100,100,20) és (200,100,20).
fn eredmeny_arc() -> VorosszemAutoEredmeny {
    VorosszemAutoEredmeny {
        talalt: 2,
        korok: Some(vec![
            SzemkorNorm {
                x: 0.25,
                y: 1.0 / 3.0,
                sugar: 20.0 / 300.0,
            },
            SzemkorNorm {
                x: 0.5,
                y: 1.0 / 3.0,
                sugar: 20.0 / 300.0,
            },
        ]),
        felismeresi_meret: (400, 300),
        megjelenesi_meret: (400, 300),
        szem_megjelenes: super::AZONOSSAG,
    }
}

/// Modell arc nélkül: semmi nem változik.
fn eredmeny_arc_nelkul() -> VorosszemAutoEredmeny {
    VorosszemAutoEredmeny {
        talalt: 0,
        korok: Some(Vec::new()),
        ..eredmeny_arc()
    }
}

/// Modell nélkül: teljes képes tartalék, a ruha is folt.
fn eredmeny_modell_nelkul() -> VorosszemAutoEredmeny {
    VorosszemAutoEredmeny {
        talalt: 3,
        korok: None,
        ..eredmeny_arc()
    }
}

fn render(lanc: &str) -> RgbImage {
    pr_render::vagas::alkalmaz_vagassal(
        &pr_render::vagas::tenyleges_lepesek(lanc, None),
        &minta(),
        1.0,
    )
}

#[test]
fn nyitas_keresest_indit_es_a_kepet_nem_valtoztatja() {
    let mut sz = szerkeszto("enhance=1;redeye=1,26662000599a6000;bw=1;");
    let keres = sz.vorosszem_nyitas();
    assert_eq!(keres.lanc, "enhance=1;redeye=1,26662000599a6000;bw=1;");
    assert_eq!(sz.vorosszem_puffer().regiok().len(), 1);
    assert_eq!(sz.vorosszem_puffer().talalt(), -1);
    assert!(!sz.vorosszem_puffer().auto_ujra());
    assert_eq!(sz.lanc(), "enhance=1;redeye=1,26662000599a6000;bw=1;");
}

#[test]
fn modell_es_arc_eye64_koroket_ad_es_a_ruha_marad() -> Result<(), &'static str> {
    let mut sz = szerkeszto("");
    let keres = sz.vorosszem_nyitas();
    let elonezet = sz
        .vorosszem_auto_eredmeny(keres.sorszam, eredmeny_arc())
        .ok_or("az eredmény érvényes")?;
    // A PicasaPy futtatásából mért teljes filters= sor.
    assert_eq!(
        elonezet,
        "redeye=1,eye64(400055551111),eye64(800055551111);"
    );
    assert_eq!(sz.vorosszem_puffer().talalt(), 2);
    assert_eq!(sz.vorosszem_puffer().regio_darab(), 2);
    assert_eq!(sz.vorosszem_puffer().keretek().len(), 2);
    assert!(sz.vorosszem_puffer().alaphelyzet_elerheto());
    let ki = render(&elonezet);
    assert_eq!(ki.get_pixel(100, 100).0, [30, 30, 30]);
    assert_eq!(ki.get_pixel(200, 100).0, [30, 30, 30]);
    assert_eq!(ki.get_pixel(95, 95).0, [240, 240, 240]);
    assert_eq!(ki.get_pixel(300, 250).0, [210, 50, 40]);
    assert_eq!(ki.get_pixel(0, 0).0, [120, 110, 100]);
    assert!(sz.vorosszem_alkalmazasa());
    assert_eq!(
        sz.lanc(),
        "redeye=1,eye64(400055551111),eye64(800055551111);"
    );
    Ok(())
}

#[test]
fn modell_arc_nelkul_semmi_nem_valtozik() -> Result<(), &'static str> {
    let mut sz = szerkeszto("");
    let keres = sz.vorosszem_nyitas();
    let elonezet = sz
        .vorosszem_auto_eredmeny(keres.sorszam, eredmeny_arc_nelkul())
        .ok_or("az eredmény érvényes")?;
    assert_eq!(elonezet, "redeye=1;");
    assert_eq!(sz.vorosszem_puffer().talalt(), 0);
    assert_eq!(sz.vorosszem_puffer().regio_darab(), 0);
    assert!(!sz.vorosszem_puffer().alaphelyzet_elerheto());
    assert!(sz.vorosszem_alaphelyzet().is_none());
    assert!(!sz.vorosszem_alkalmazasa());
    assert_eq!(render(&elonezet), minta());
    Ok(())
}

#[test]
fn modell_nelkul_teljes_kepes_tartalek_marad() -> Result<(), &'static str> {
    let mut sz = szerkeszto("");
    let keres = sz.vorosszem_nyitas();
    let elonezet = sz
        .vorosszem_auto_eredmeny(keres.sorszam, eredmeny_modell_nelkul())
        .ok_or("az eredmény érvényes")?;
    assert_eq!(elonezet, "redeye=1,autofull64();");
    assert_eq!(sz.vorosszem_puffer().talalt(), 3);
    // Régió híján az Alkalmaz tiltott, az Alaphelyzet él.
    assert!(!sz.vorosszem_alkalmazasa());
    assert!(sz.vorosszem_puffer().alaphelyzet_elerheto());
    let ki = render(&elonezet);
    assert_eq!(ki.get_pixel(100, 100).0, [30, 30, 30]);
    assert_eq!(ki.get_pixel(300, 250).0, [40, 40, 40]);
    // Kézi régióval az Alkalmaz él, a tartalék a bejegyzésben marad.
    let elonezet = sz
        .vorosszem_regio_hozzaadasa(0.15, 0.125, 0.2, 0.25)
        .ok_or("a húzás régiót ad")?;
    assert_eq!(elonezet, "redeye=1,26662000599a6000,autofull64();");
    assert!(sz.vorosszem_alkalmazasa());
    assert_eq!(sz.lanc(), "redeye=1,26662000599a6000,autofull64();");
    Ok(())
}

#[test]
fn alkalmaz_a_reteg_helyen_cserel_es_visszavonhato() {
    let mut sz = szerkeszto("redeye=1;redeye=1,26662000599a6000;bw=1;");
    let keres = sz.vorosszem_nyitas();
    sz.vorosszem_auto_eredmeny(keres.sorszam, eredmeny_arc());
    assert!(sz.vorosszem_alkalmazasa());
    assert_eq!(
        sz.lanc(),
        "redeye=1,eye64(400055551111),eye64(800055551111);bw=1;"
    );
    assert_eq!(sz.visszavonas_felirat(), "Visszavonás: Vörösszem");
    assert!(sz.visszavonas());
    assert_eq!(sz.lanc(), "redeye=1;redeye=1,26662000599a6000;bw=1;");
}

#[test]
fn mentett_kezi_regio_a_szemkorok_ele_kerul() -> Result<(), &'static str> {
    let mut sz = szerkeszto("enhance=1;redeye=1,26662000599a6000;bw=1;");
    let keres = sz.vorosszem_nyitas();
    let elonezet = sz
        .vorosszem_auto_eredmeny(keres.sorszam, eredmeny_arc())
        .ok_or("az eredmény érvényes")?;
    assert_eq!(
        elonezet,
        "enhance=1;redeye=1,26662000599a6000,eye64(400055551111),eye64(800055551111);bw=1;"
    );
    Ok(())
}

#[test]
fn vagott_kepen_huzott_regio_a_felismeresi_helyere_kerul() -> Result<(), &'static str> {
    // Vágás a redeye után: felismerés 400x300, megjelenítés a középső
    // 200x150, eltolás -100,-75.
    let mut sz = szerkeszto("redeye=1;crop64=1,40004000c000c000;");
    let keres = sz.vorosszem_nyitas();
    let mut eredmeny = eredmeny_arc_nelkul();
    eredmeny.megjelenesi_meret = (200, 150);
    eredmeny.szem_megjelenes = [1.0, 0.0, -100.0, 0.0, 1.0, -75.0];
    sz.vorosszem_auto_eredmeny(keres.sorszam, eredmeny);
    // A megjelenített kép bal felső negyede a felismerési kép
    // (0,25,0,25)-(0,5,0,5) téglalapja.
    let elonezet = sz
        .vorosszem_regio_hozzaadasa(0.0, 0.0, 0.5, 0.5)
        .ok_or("a húzás régiót ad")?;
    assert_eq!(
        elonezet,
        "redeye=1,4000400080008000;crop64=1,40004000c000c000;"
    );
    let keretek = sz.vorosszem_puffer().keretek();
    assert_eq!(keretek.len(), 1);
    assert_eq!(
        (
            keretek[0].bal,
            keretek[0].felso,
            keretek[0].jobb,
            keretek[0].also
        ),
        (0.0, 0.0, 0.5, 0.5)
    );
    Ok(())
}

#[test]
fn dontott_kepen_az_auto_keret_negyzetkent_vetitodik() {
    // 90 fokos forgatás a redeye után: 400x300 -> 300x400.
    let mut sz = szerkeszto("redeye=1;tilt=1,1.000000,0.000000;");
    let keres = sz.vorosszem_nyitas();
    let mut eredmeny = eredmeny_arc();
    eredmeny.megjelenesi_meret = (300, 400);
    eredmeny.szem_megjelenes = [0.0, -1.0, 300.0, 1.0, 0.0, 0.0];
    sz.vorosszem_auto_eredmeny(keres.sorszam, eredmeny);
    let keretek = sz.vorosszem_puffer().keretek();
    assert_eq!(keretek.len(), 2);
    // Az első kör középpontja (100,100) -> (200,100), oldala 40.
    assert!((keretek[0].bal - 180.0 / 300.0).abs() < 1e-9);
    assert!((keretek[0].felso - 80.0 / 400.0).abs() < 1e-9);
    assert!((keretek[0].jobb - 220.0 / 300.0).abs() < 1e-9);
    assert!((keretek[0].also - 120.0 / 400.0).abs() < 1e-9);
}

#[test]
fn kesve_erkezo_eredmeny_elodobodik() {
    let mut sz = szerkeszto("");
    let keres = sz.vorosszem_nyitas();
    // Kilépés közben: a Mégse érvényteleníti a keresést.
    sz.vorosszem_megse();
    assert!(sz
        .vorosszem_auto_eredmeny(keres.sorszam, eredmeny_arc())
        .is_none());
    assert!(sz.vorosszem_puffer().korok().is_empty());
    // Lapozás közben: a puffer törlése és újranyitás után a régi
    // sorszám nem egyezhet.
    sz.set_aktiv_eszkoz("redeye");
    let regi = sz.vorosszem_nyitas();
    sz.vorosszem_puffer_torlese();
    let uj = sz.vorosszem_nyitas();
    assert_ne!(regi.sorszam, uj.sorszam);
    assert!(sz
        .vorosszem_auto_eredmeny(regi.sorszam, eredmeny_arc())
        .is_none());
    assert!(sz
        .vorosszem_auto_eredmeny(uj.sorszam, eredmeny_arc())
        .is_some());
}

#[test]
fn kezi_regio_es_keret_torles() {
    let mut sz = szerkeszto("");
    let keres = sz.vorosszem_nyitas();
    sz.vorosszem_auto_eredmeny(keres.sorszam, eredmeny_arc());
    // Nulla méretű kijelölés néma no-op.
    assert!(sz.vorosszem_regio_hozzaadasa(0.5, 0.5, 0.0, 0.0).is_none());
    assert!(sz
        .vorosszem_regio_hozzaadasa(0.35, 0.375, -0.2, -0.25)
        .is_some());
    assert!(sz.vorosszem_regio_torlese(0.9, 0.9).is_none());
    // A kézi keret a szemkör fölött van: előbb az törlődik, az
    // Automatikus nem éled újra.
    assert!(sz.vorosszem_regio_torlese(0.25, 1.0 / 3.0).is_some());
    assert_eq!(sz.vorosszem_puffer().regiok().len(), 0);
    assert!(!sz.vorosszem_puffer().auto_ujra());
    // Az automatikus keret törlése után az Automatikus újra él.
    assert!(sz.vorosszem_regio_torlese(0.25, 1.0 / 3.0).is_some());
    assert_eq!(sz.vorosszem_puffer().korok().len(), 1);
    assert!(sz.vorosszem_puffer().auto_ujra());
}

#[test]
fn alaphelyzet_utan_az_automatikus_ujra_el() -> Result<(), &'static str> {
    let mut sz = szerkeszto("redeye=1,26662000599a6000;");
    let keres = sz.vorosszem_nyitas();
    sz.vorosszem_auto_eredmeny(keres.sorszam, eredmeny_arc());
    assert_eq!(sz.vorosszem_alaphelyzet(), Some("redeye=1;".to_owned()));
    assert!(sz.vorosszem_puffer().alaphelyzet_uzenet());
    assert!(sz.vorosszem_puffer().auto_ujra());
    assert!(sz.vorosszem_alaphelyzet().is_none());
    // Régió nélkül az Alkalmaz tiltott marad.
    assert!(!sz.vorosszem_alkalmazasa());
    let keres = sz.vorosszem_auto();
    let elonezet = sz
        .vorosszem_auto_eredmeny(keres.sorszam, eredmeny_arc())
        .ok_or("az eredmény érvényes")?;
    assert_eq!(
        elonezet,
        "redeye=1,eye64(400055551111),eye64(800055551111);"
    );
    assert!(!sz.vorosszem_puffer().alaphelyzet_uzenet());
    Ok(())
}

#[test]
fn megse_nem_valtoztatja_a_lancot() {
    let mut sz = szerkeszto("bw=1;");
    let keres = sz.vorosszem_nyitas();
    sz.vorosszem_auto_eredmeny(keres.sorszam, eredmeny_arc());
    sz.vorosszem_regio_hozzaadasa(0.1, 0.1, 0.2, 0.2);
    sz.vorosszem_megse();
    assert_eq!(sz.lanc(), "bw=1;");
    assert!(sz.vorosszem_puffer().regiok().is_empty());
    assert!(sz.vorosszem_puffer().korok().is_empty());
}

#[test]
fn hibas_mentett_regio_ures_puffert_ad() {
    let mut sz = szerkeszto("redeye=1,nem-rect64;");
    sz.vorosszem_nyitas();
    assert!(sz.vorosszem_puffer().regiok().is_empty());
}
