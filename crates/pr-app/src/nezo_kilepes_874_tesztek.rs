//! A néző egykattintásos kilépése valódi egéreseményekkel (#874, PicasaPy `viewerPanArea` és
//! `VideoExitGestureArea`).

use std::fs;
use std::time::Duration;

use slint::platform::{PointerEventButton, WindowEvent};
use slint::LogicalPosition;

use super::beallitasok_874_kornyezet::Kornyezet;
use super::beallitasok_felulet_tesztek::kattint;
use crate::ures_allapot::tesztek::ProbaOra;

/// A kép és a mellette lévő sáv közös dupla kattintása.
#[path = "nezo_kilepes_1098_tesztek.rs"]
mod kozos_1098;

const ALLOKEP: usize = 0;
const VIDEO: usize = 2;
/// A képterület közepe 1000x680-as ablakban (`nezo_szerkeszto.slint` elrendezése).
const KOZEP: (f32, f32) = (640.0, 317.0);
const MELLETTE: (f32, f32) = (680.0, 317.0);
/// A négyzetes kép (412..868) melletti sáv.
const SAV: (f32, f32) = (330.0, 317.0);

/// Egy álló- és egy videófájl, bekapcsolt egykattintásos kilépéssel.
fn kornyezet(nev: &str) -> Result<Kornyezet, String> {
    let mut p = Kornyezet::uj(nev)?;
    let album = p.keptar.join("Album");
    fs::create_dir_all(&album).map_err(|h| h.to_string())?;
    image::RgbImage::from_pixel(8, 8, image::Rgb([120, 140, 160]))
        .save_with_format(album.join("a.png"), image::ImageFormat::Png)
        .map_err(|h| h.to_string())?;
    image::RgbImage::from_pixel(8, 8, image::Rgb([160, 140, 120]))
        .save_with_format(album.join("a2.png"), image::ImageFormat::Png)
        .map_err(|h| h.to_string())?;
    fs::write(album.join("b.mp4"), b"mp4").map_err(|h| h.to_string())?;
    let mappak = pr_scan::fa_beolvas(&p.keptar);
    p.kezelo.teszt_betolt_figyelo_nelkul(&p.app, mappak)?;
    p.app.set_nezo_egy_kattintas_kilepes(true);
    Ok(p)
}

fn nezot_nyit(p: &mut Kornyezet, sorszam: usize) {
    assert!(p.kezelo.nyiss_nezot(&p.app, sorszam));
    p.rajzol();
}

fn mozdit(p: &Kornyezet, (x, y): (f32, f32)) {
    p.ablak.dispatch_event(WindowEvent::PointerMoved {
        position: LogicalPosition::new(x, y),
    });
}

fn lenyom(p: &Kornyezet, (x, y): (f32, f32), button: PointerEventButton) {
    mozdit(p, (x, y));
    p.ablak.dispatch_event(WindowEvent::PointerPressed {
        position: LogicalPosition::new(x, y),
        button,
    });
}

fn felenged(p: &Kornyezet, (x, y): (f32, f32), button: PointerEventButton) {
    p.ablak.dispatch_event(WindowEvent::PointerReleased {
        position: LogicalPosition::new(x, y),
        button,
    });
}

/// Videó nyitva, egykattintásos kilépés nélkül (#1099).
fn video_kornyezet(nev: &str) -> Result<Kornyezet, String> {
    let mut p = kornyezet(nev)?;
    p.app.set_nezo_egy_kattintas_kilepes(false);
    nezot_nyit(&mut p, VIDEO);
    Ok(p)
}

/// Lenyom, feldolgoz, felenged: igaz, ha a lenyomás bezárta a nézőt (#1099).
fn lenyomas_zar(p: &mut Kornyezet, pont: (f32, f32)) -> bool {
    lenyom(p, pont, PointerEventButton::Left);
    p.kezelo.utem(&p.app);
    let zar = !p.app.get_nezo_nyitva();
    felenged(p, pont, PointerEventButton::Left);
    zar
}

/// Az időzítőket a megadott idővel előrébb viszi, majd a felület eseményeit feldolgozza.
fn telik(p: &mut Kornyezet, ms: u64) {
    ProbaOra::megallit().leptet(Duration::from_millis(ms));
    p.kezelo.utem(&p.app);
}

#[test]
fn videon_bekapcsolva_mar_a_bal_gomb_lenyomasa_kilep_874() -> Result<(), String> {
    let mut p = kornyezet("kilepes-video")?;
    nezot_nyit(&mut p, VIDEO);
    assert!(p.app.get_nezo_aktualis_video());

    lenyom(&p, KOZEP, PointerEventButton::Left);
    p.kezelo.utem(&p.app);
    assert!(
        !p.app.get_nezo_nyitva(),
        "videón a lenyomás még nem zárta be a nézőt"
    );
    felenged(&p, KOZEP, PointerEventButton::Left);
    // a felengedés egy későbbi kilépést sem indít
    telik(&mut p, 600);

    // a jobb gomb a helyi menüé; utoljára, mert a megnyíló menü elfogná a következő kattintást
    nezot_nyit(&mut p, VIDEO);
    lenyom(&p, KOZEP, PointerEventButton::Right);
    felenged(&p, KOZEP, PointerEventButton::Right);
    telik(&mut p, 600);
    assert!(p.app.get_nezo_nyitva(), "a jobb gomb bezárta a videót");
    Ok(())
}

#[test]
fn az_egy_kattintas_a_beallitott_dupla_kattintasi_idot_varja_ki_874() -> Result<(), String> {
    let mut p = kornyezet("kilepes-ido")?;
    p.app.set_nezo_dupla_kattintas_ido(900);
    nezot_nyit(&mut p, ALLOKEP);
    {
        let ora = ProbaOra::megallit();
        kattint(&p.ablak, KOZEP);
        ora.leptet(Duration::from_millis(600));
    }
    p.kezelo.utem(&p.app);
    assert!(
        p.app.get_nezo_nyitva(),
        "a 900 ms-os dupla kattintási idő előtt bezárta a nézőt"
    );
    telik(&mut p, 400);
    assert!(!p.app.get_nezo_nyitva(), "az idő lejárta után sem zárt be");
    Ok(())
}

#[test]
fn a_dupla_kattintas_a_masodik_felengedeskor_zar_874() -> Result<(), String> {
    let mut p = kornyezet("kilepes-dupla")?;
    nezot_nyit(&mut p, ALLOKEP);
    kattint(&p.ablak, KOZEP);
    lenyom(&p, KOZEP, PointerEventButton::Left);
    p.kezelo.utem(&p.app);
    assert!(p.app.get_nezo_nyitva(), "a második lenyomás már bezárt");
    felenged(&p, KOZEP, PointerEventButton::Left);
    p.kezelo.utem(&p.app);
    assert!(!p.app.get_nezo_nyitva());
    Ok(())
}

#[test]
fn a_megszakadt_masodik_lenyomas_jelzoje_nem_ragad_be_874() -> Result<(), String> {
    let mut p = kornyezet("kilepes-beragad")?;
    nezot_nyit(&mut p, ALLOKEP);
    kattint(&p.ablak, KOZEP);
    lenyom(&p, KOZEP, PointerEventButton::Left);
    // az egér elhagyja az ablakot: a lenyomás felengedés nélkül szakad meg
    p.ablak.dispatch_event(WindowEvent::PointerExited);
    telik(&mut p, 900);
    assert!(p.app.get_nezo_nyitva());

    kattint(&p.ablak, KOZEP);
    p.kezelo.utem(&p.app);
    assert!(
        p.app.get_nezo_nyitva(),
        "a beragadt jelző a következő egyes kattintást azonnali kilépésnek vette"
    );
    telik(&mut p, 600);
    assert!(
        !p.app.get_nezo_nyitva(),
        "a következő egyes kattintás a várakozás után sem zárt be"
    );
    Ok(())
}

#[test]
fn huzas_utan_a_nezo_nyitva_marad_874() -> Result<(), String> {
    let mut p = kornyezet("kilepes-huzas")?;
    nezot_nyit(&mut p, ALLOKEP);
    for vegpont in [MELLETTE, KOZEP] {
        lenyom(&p, KOZEP, PointerEventButton::Left);
        mozdit(&p, MELLETTE);
        mozdit(&p, vegpont);
        felenged(&p, vegpont, PointerEventButton::Left);
        telik(&mut p, 900);
        assert!(
            p.app.get_nezo_nyitva(),
            "a {vegpont:?} pontig tartó húzás bezárta a nézőt"
        );
    }
    Ok(())
}

#[test]
fn a_szerkesztoeszkozok_alatt_a_kepre_kattintas_nem_lep_ki_874() -> Result<(), String> {
    let mut p = kornyezet("kilepes-eszkozok")?;
    for (eszkoz, muvelet) in [
        ("crop", "crop-enter"),
        ("tilt", "tilt-enter"),
        ("retouch", "retouch"),
        ("text", "text"),
        ("redeye", "redeye-enter"),
    ] {
        nezot_nyit(&mut p, ALLOKEP);
        // a kép betöltése a szerkesztő állapotát is felülírja: előbb megvárjuk
        p.porget(Duration::from_millis(500));
        p.app.invoke_szerkeszto_esemeny(muvelet.into(), 0.0);
        p.porget(Duration::from_millis(500));
        p.rajzol();
        kattint(&p.ablak, KOZEP);
        telik(&mut p, 900);
        assert!(p.app.get_nezo_nyitva(), "{eszkoz}: az egy kattintás zárt");
        assert_eq!(
            p.app.get_szerkeszto_allapot().aktiv_eszkoz,
            eszkoz,
            "az eszköz a próba közben bezárult"
        );
        // a PicasaPy-ban is csak a Vágás és a Kiegyenesítés alatt marad nyitva dupla kattintásra
        if matches!(eszkoz, "crop" | "tilt") {
            kattint(&p.ablak, KOZEP);
            kattint(&p.ablak, KOZEP);
            telik(&mut p, 900);
            assert!(p.app.get_nezo_nyitva(), "{eszkoz}: a dupla kattintás zárt");
        }
    }
    Ok(())
}

/// A mért PicasaPy-eredmény: `referencia/picasapy-eszkoz-mellekattintas-874/meres.txt`.
#[test]
fn a_kep_melletti_sav_a_szoveg_eszkozbol_kilep_a_vagasbol_nem_874() -> Result<(), String> {
    let meres_ut = crate::kepernyokep::picasapy_referencia_fajl(
        "picasapy-eszkoz-mellekattintas-874/meres.txt",
    )?;
    let meres = fs::read_to_string(&meres_ut).map_err(|h| h.to_string())?;
    let mut p = kornyezet("kilepes-sav")?;
    let mut kapott = Vec::new();
    for (bekapcsolva, nev, eszkoz, muvelet) in [
        (true, "szoveg", "text", "text"),
        (true, "vagas", "crop", "crop-enter"),
        (false, "szoveg", "text", "text"),
        (false, "vagas", "crop", "crop-enter"),
    ] {
        p.app.set_nezo_egy_kattintas_kilepes(bekapcsolva);
        nezot_nyit(&mut p, ALLOKEP);
        p.porget(Duration::from_millis(500));
        p.app.invoke_szerkeszto_esemeny(muvelet.into(), 0.0);
        p.porget(Duration::from_millis(500));
        p.rajzol();
        assert_eq!(p.app.get_szerkeszto_allapot().aktiv_eszkoz, eszkoz);
        {
            let ora = ProbaOra::megallit();
            kattint(&p.ablak, SAV);
            ora.leptet(Duration::from_millis(200));
        }
        p.kezelo.utem(&p.app);
        assert!(
            p.app.get_nezo_nyitva(),
            "{eszkoz}: a dupla kattintási idő előtt zárt"
        );
        let sor_elotte = |p: &Kornyezet, allapot: &str| {
            let aktiv = p.app.get_szerkeszto_allapot().aktiv_eszkoz;
            format!(
                "eset={nev}-egykattintas-{}-{allapot} nezo_nyitva={} szoveg={} vagas={}",
                usize::from(bekapcsolva),
                usize::from(p.app.get_nezo_nyitva()),
                usize::from(aktiv == "text"),
                usize::from(aktiv == "crop"),
            )
        };
        kapott.push(sor_elotte(&p, "elotte"));
        telik(&mut p, 900);
        kapott.push(sor_elotte(&p, "utana"));
    }
    assert_eq!(kapott.join("\n") + "\n", meres);
    Ok(())
}

#[test]
fn a_video_dupla_kattintasa_a_rendszer_idejet_koveti_874() -> Result<(), String> {
    let mut p = kornyezet("kilepes-video-dupla")?;
    p.app.set_nezo_egy_kattintas_kilepes(false);
    // a rendszer ideje, a két lenyomás közti szünet, és hogy ez dupla kattintás-e
    for (rendszer_ms, szunet_ms, dupla) in [(900, 700, true), (900, 1000, false), (200, 300, false)]
    {
        p.app.set_nezo_dupla_kattintas_ido(rendszer_ms);
        nezot_nyit(&mut p, VIDEO);
        {
            let ora = ProbaOra::megallit();
            kattint(&p.ablak, KOZEP);
            ora.leptet(Duration::from_millis(szunet_ms));
            lenyom(&p, KOZEP, PointerEventButton::Left);
        }
        p.kezelo.utem(&p.app);
        assert_eq!(
            p.app.get_nezo_nyitva(),
            !dupla,
            "{rendszer_ms} ms-os rendszeridő, {szunet_ms} ms szünet"
        );
        felenged(&p, KOZEP, PointerEventButton::Left);
        telik(&mut p, 1500);
    }
    Ok(())
}

#[test]
fn az_allokep_huzaskuszobe_a_regi_osszeg_marad_1099() -> Result<(), String> {
    let mut p = kornyezet("kilepes-allokep-huzas")?;
    // az álló kép küszöbe marad: |dx| + |dy| > 4 (#1099)
    p.app.set_nezo_dupla_kattintas_tavolsag(12.0);
    for (eltolas, huzas) in [((4.0, 4.0), true), ((5.0, 0.0), true), ((2.0, 2.0), false)] {
        nezot_nyit(&mut p, ALLOKEP);
        let vegpont = (KOZEP.0 + eltolas.0, KOZEP.1 + eltolas.1);
        lenyom(&p, KOZEP, PointerEventButton::Left);
        mozdit(&p, vegpont);
        felenged(&p, vegpont, PointerEventButton::Left);
        telik(&mut p, 900);
        assert_eq!(p.app.get_nezo_nyitva(), huzas, "{eltolas:?} eltolás");
    }
    Ok(())
}

#[test]
fn a_video_masodik_kattintasa_ot_kepponton_belul_zar_1099() -> Result<(), String> {
    let mut p = video_kornyezet("kilepes-video-tavolsag-belul")?;
    kattint(&p.ablak, KOZEP);
    let masodik = (KOZEP.0 + 5.0, KOZEP.1 + 5.0);
    assert!(
        lenyomas_zar(&mut p, masodik),
        "5 képponttal arrébb nem zárt"
    );
    Ok(())
}

#[test]
fn a_video_fuggo_kattintasat_a_tavoli_eger_torli_1099() -> Result<(), String> {
    let mut p = video_kornyezet("kilepes-video-tavoli-eger")?;
    kattint(&p.ablak, KOZEP);
    // az egér messzire megy, majd visszatér: a függő kattintás törlődik (#1099)
    mozdit(&p, MELLETTE);
    assert!(!lenyomas_zar(&mut p, KOZEP), "visszatérés után is zárt");
    assert!(
        lenyomas_zar(&mut p, KOZEP),
        "az új első kattintás után nem zárt"
    );
    Ok(())
}

#[test]
fn a_video_masodik_kattintasa_hat_kepponttal_arrebb_nem_zar_1099() -> Result<(), String> {
    let mut p = video_kornyezet("kilepes-video-tavolsag-vizszint")?;
    kattint(&p.ablak, KOZEP);
    let masodik = (KOZEP.0 + 6.0, KOZEP.1);
    assert!(!lenyomas_zar(&mut p, masodik), "6 képponttal arrébb zárt");
    assert!(
        lenyomas_zar(&mut p, (masodik.0 + 5.0, masodik.1)),
        "közel nem zárt"
    );
    Ok(())
}

#[test]
fn a_video_masodik_kattintasa_hat_kepponttal_feljebb_nem_zar_1099() -> Result<(), String> {
    let mut p = video_kornyezet("kilepes-video-tavolsag-fuggoleges")?;
    kattint(&p.ablak, KOZEP);
    let masodik = (KOZEP.0, KOZEP.1 - 6.0);
    assert!(!lenyomas_zar(&mut p, masodik), "6 képponttal feljebb zárt");
    assert!(
        lenyomas_zar(&mut p, (masodik.0, masodik.1 - 5.0)),
        "közel nem zárt"
    );
    Ok(())
}

#[test]
fn a_video_elso_kattintasa_a_fajlhoz_kotodik_1099() -> Result<(), String> {
    let mut p = video_kornyezet("kilepes-video-fajl")?;
    kattint(&p.ablak, KOZEP);
    nezot_nyit(&mut p, ALLOKEP);
    nezot_nyit(&mut p, VIDEO);
    kattint(&p.ablak, KOZEP);
    p.kezelo.utem(&p.app);
    assert!(
        p.app.get_nezo_nyitva(),
        "a másik fájl előtti kattintás zárt"
    );
    assert!(
        lenyomas_zar(&mut p, KOZEP),
        "az új első kattintás után nem zárt"
    );
    Ok(())
}

#[test]
fn a_video_atnevezese_nem_torli_a_fuggo_kattintast_1099() -> Result<(), String> {
    let mut p = video_kornyezet("kilepes-video-atnevezes")?;
    kattint(&p.ablak, KOZEP);
    // a valódi út: a modell már az új utat adja, az igazítás viszi át az azonosítót
    let regi_ut = std::path::PathBuf::from(p.app.get_nezo_cim().as_str());
    let uj_ut = regi_ut.with_file_name("c.mp4");
    let azonosito = p.app.get_nezo_azonosito();
    let mut foto = p.kezelo.allapot.borrow().fotok[VIDEO].clone();
    foto.ut = uj_ut.clone();
    p.kezelo.allapot.borrow_mut().fotok[VIDEO].ut = uj_ut.clone();
    fs::rename(&regi_ut, &uj_ut).map_err(|h| h.to_string())?;
    p.kezelo.atnevezett_nezot_igazit(
        &p.app,
        &crate::valtozas_alkalmaz::NezoEredmeny::Atnevezve {
            id: VIDEO,
            foto,
            regi_ut,
        },
    );
    assert_eq!(
        p.app.get_nezo_azonosito(),
        azonosito,
        "az azonosító változott"
    );
    assert!(p.app.get_nezo_cim().ends_with("c.mp4"), "a cím nem követte");
    p.rajzol();
    assert!(
        lenyomas_zar(&mut p, KOZEP),
        "az átnevezés törölte a függő kattintást"
    );
    Ok(())
}

#[test]
fn a_video_dupla_kattintasa_a_beallitott_tavolsagot_koveti_1099() -> Result<(), String> {
    let mut p = video_kornyezet("kilepes-video-rendszer-tavolsag")?;
    p.app.set_nezo_dupla_kattintas_tavolsag(12.0);
    kattint(&p.ablak, KOZEP);
    assert!(
        lenyomas_zar(&mut p, (KOZEP.0 + 10.0, KOZEP.1)),
        "12 képpontnál nem zárt"
    );

    p.app.set_nezo_dupla_kattintas_tavolsag(2.0);
    nezot_nyit(&mut p, VIDEO);
    kattint(&p.ablak, KOZEP);
    let tavoli = (KOZEP.0 + 5.0, KOZEP.1);
    assert!(
        !lenyomas_zar(&mut p, tavoli),
        "2 képpontos határon kívül zárt"
    );
    assert!(
        lenyomas_zar(&mut p, (tavoli.0 + 2.0, tavoli.1)),
        "határon belül nem zárt"
    );
    Ok(())
}

#[test]
fn a_video_pontosan_egyenlo_szunete_mar_nem_dupla_kattintas_1099() -> Result<(), String> {
    let mut p = kornyezet("kilepes-video-egyenlo-szunet")?;
    p.app.set_nezo_egy_kattintas_kilepes(false);
    p.app.set_nezo_dupla_kattintas_ido(900);
    // a Qt feltétele szigorú: a szünet kisebb, mint az idő (#1099)
    for (szunet_ms, zar) in [(899, true), (900, false)] {
        nezot_nyit(&mut p, VIDEO);
        {
            let ora = ProbaOra::megallit();
            kattint(&p.ablak, KOZEP);
            ora.leptet(Duration::from_millis(szunet_ms));
            lenyom(&p, KOZEP, PointerEventButton::Left);
        }
        p.kezelo.utem(&p.app);
        assert_eq!(p.app.get_nezo_nyitva(), !zar, "{szunet_ms} ms szünet");
        felenged(&p, KOZEP, PointerEventButton::Left);
        if !zar {
            assert!(
                lenyomas_zar(&mut p, KOZEP),
                "az új első kattintás után nem zárt"
            );
        }
        telik(&mut p, 1500);
    }
    Ok(())
}

#[test]
fn a_videon_a_huzas_utani_masodik_lenyomas_nem_zar_1099() -> Result<(), String> {
    let mut p = video_kornyezet("kilepes-video-huzas")?;
    lenyom(&p, KOZEP, PointerEventButton::Left);
    mozdit(&p, MELLETTE);
    felenged(&p, MELLETTE, PointerEventButton::Left);
    assert!(!lenyomas_zar(&mut p, KOZEP), "a húzás utáni lenyomás zárt");
    assert!(
        lenyomas_zar(&mut p, KOZEP),
        "az új első kattintás után nem zárt"
    );
    Ok(())
}

#[test]
fn a_video_elso_kattintasa_kozben_megremego_kez_nem_szamit_huzasnak_1099() -> Result<(), String> {
    let mut p = video_kornyezet("kilepes-video-remeges")?;
    // 3 + 2 képpont: az álló kép 4 képpontos húzásküszöbén túl, a dupla kattintás távolságán belül
    let remeges = (KOZEP.0 + 3.0, KOZEP.1 + 2.0);
    lenyom(&p, KOZEP, PointerEventButton::Left);
    mozdit(&p, remeges);
    felenged(&p, remeges, PointerEventButton::Left);
    assert!(lenyomas_zar(&mut p, KOZEP), "a remegés után nem zárt");
    Ok(())
}

#[test]
fn a_bezaras_es_ujranyitas_torli_a_fuggo_kattintast_1099() -> Result<(), String> {
    let mut p = video_kornyezet("kilepes-video-ujranyitas")?;
    kattint(&p.ablak, KOZEP);
    p.app.invoke_vissza();
    p.kezelo.utem(&p.app);
    assert!(!p.app.get_nezo_nyitva(), "a vissza nem zárt");
    nezot_nyit(&mut p, VIDEO);
    kattint(&p.ablak, KOZEP);
    p.kezelo.utem(&p.app);
    assert!(
        p.app.get_nezo_nyitva(),
        "az újranyitás előtti kattintás zárt"
    );
    assert!(
        lenyomas_zar(&mut p, KOZEP),
        "az új első kattintás után nem zárt"
    );
    Ok(())
}

#[test]
fn az_azonos_nevu_masik_videora_lapozas_nem_viszi_at_a_kattintast_1099() -> Result<(), String> {
    let mut p = Kornyezet::uj("kilepes-video-azonos-cim")?;
    for mappa in ["Album", "Masik"] {
        let album = p.keptar.join(mappa);
        fs::create_dir_all(&album).map_err(|h| h.to_string())?;
        fs::write(album.join("b.mp4"), b"mp4").map_err(|h| h.to_string())?;
    }
    let mappak = pr_scan::fa_beolvas(&p.keptar);
    p.kezelo.teszt_betolt_figyelo_nelkul(&p.app, mappak)?;
    p.app.set_nezo_egy_kattintas_kilepes(false);
    nezot_nyit(&mut p, 0);
    assert!(p.app.get_nezo_aktualis_video());
    kattint(&p.ablak, KOZEP);
    nezot_nyit(&mut p, 1);
    assert!(p.app.get_nezo_aktualis_video());
    kattint(&p.ablak, KOZEP);
    p.kezelo.utem(&p.app);
    assert!(p.app.get_nezo_nyitva(), "a másik videón zárt");
    assert!(
        lenyomas_zar(&mut p, KOZEP),
        "az új első kattintás után nem zárt"
    );
    Ok(())
}

/// Az azonos helyen adott második kattintás azonnal zár, a távolabbi új várakozást indít.
#[test]
fn a_savon_a_tavoli_masodik_kattintas_ujrainditja_a_varakozast_874() -> Result<(), String> {
    let mut p = kornyezet("kilepes-sav-dupla")?;
    for (masodik, azonnal) in [(SAV, true), ((SAV.0, SAV.1 + 60.0), false)] {
        nezot_nyit(&mut p, ALLOKEP);
        p.porget(Duration::from_millis(500));
        p.app.invoke_szerkeszto_esemeny("text".into(), 0.0);
        p.porget(Duration::from_millis(500));
        p.rajzol();
        assert_eq!(p.app.get_szerkeszto_allapot().aktiv_eszkoz, "text");
        {
            let ora = ProbaOra::megallit();
            kattint(&p.ablak, SAV);
            ora.tovabb(Duration::from_millis(300));
            kattint(&p.ablak, masodik);
            // az első kattintástól 600, a másodiktól 300 ezredmásodperc
            ora.leptet(Duration::from_millis(300));
        }
        p.kezelo.utem(&p.app);
        assert_eq!(!p.app.get_nezo_nyitva(), azonnal, "{masodik:?}");
        telik(&mut p, 900);
        assert!(
            !p.app.get_nezo_nyitva(),
            "{masodik:?}: a várakozás után sem zárt"
        );
    }
    Ok(())
}
