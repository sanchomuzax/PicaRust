//! A néző egykattintásos kilépése valódi egéreseményekkel (#874, PicasaPy `viewerPanArea` és
//! `VideoExitGestureArea`).

use std::fs;
use std::time::Duration;

use slint::platform::{PointerEventButton, WindowEvent};
use slint::LogicalPosition;

use super::beallitasok_874_kornyezet::Kornyezet;
use super::beallitasok_felulet_tesztek::kattint;
use crate::ures_allapot::tesztek::ProbaOra;

const ALLOKEP: usize = 0;
const VIDEO: usize = 1;
/// A képterület közepe 1000x680-as ablakban (`nezo_szerkeszto.slint` elrendezése).
const KOZEP: (f32, f32) = (640.0, 317.0);
const MELLETTE: (f32, f32) = (680.0, 317.0);

/// Egy álló- és egy videófájl, bekapcsolt egykattintásos kilépéssel.
fn kornyezet(nev: &str) -> Result<Kornyezet, String> {
    let mut p = Kornyezet::uj(nev)?;
    let album = p.keptar.join("Album");
    fs::create_dir_all(&album).map_err(|h| h.to_string())?;
    image::RgbImage::from_pixel(8, 8, image::Rgb([120, 140, 160]))
        .save_with_format(album.join("a.png"), image::ImageFormat::Png)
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
