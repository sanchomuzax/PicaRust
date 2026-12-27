//! A néző nagyítása valódi egéreseményekkel (#965, első szelet).

use super::{foto_iras, VagasProba};
use crate::kepernyokep::racs_tesztek::TesztMappa;
use crate::felulet_generalt::{MenuAllapot, NagyitasMuveletek, NezoNagyitasAllapot};
use image::{ImageFormat, Rgb, RgbImage};
use slint::platform::{Key, PointerEventButton, WindowEvent};
use slint::{ComponentHandle, LogicalPosition, Model, SharedString};

#[test]
fn a_nezo_nagyitasa_vezerlokkel_gorgovel_huzassal_es_visszaallitassal() -> Result<(), String> {
    for magassag in [675, 680, 685] {
        nezo_nagyitas_proba(magassag)?;
    }
    Ok(())
}

fn nezo_nagyitas_proba(magassag: u32) -> Result<(), String> {
    let alap = TesztMappa::uj(&format!("965-nezo-nagyitas-{magassag}"))?;
    let mappa = alap.0.join("album");
    std::fs::create_dir_all(&mappa).map_err(|hiba| hiba.to_string())?;
    let kep = RgbImage::from_fn(2400, 1600, |x, y| {
        Rgb([(x / 10) as u8, (y / 8) as u8, ((x + y) / 16) as u8])
    });
    let fotok = [
        foto_iras(&mappa.join("a.jpg"), &kep, ImageFormat::Jpeg)?,
        foto_iras(&mappa.join("b.jpg"), &kep, ImageFormat::Jpeg)?,
    ];
    let mut proba = VagasProba::uj_merettel(&mappa, &fotok, 1000, magassag)?;
    if !proba.kezelo.nyiss_nezot(&proba.app, 0) {
        return Err("a próbakép nem nyílt meg".to_owned());
    }
    proba.varj("a kép megnyitása", |p| {
        p.kezelo.szerkeszto.borrow().eredeti().is_some()
    })?;

    {
        let muveletek = proba.app.global::<NagyitasMuveletek>();
        let pontok = [
            (0.0, 1.0),
            (0.25, 1.828_427_1),
            (0.5, 3.0),
            (0.75, 6.0),
            (1.0, 12.0),
        ];
        for (ertek, vart) in pontok {
            let kapott = muveletek.invoke_skala_ertekbol(ertek, 3.0);
            assert!((kapott - vart).abs() < 1e-6, "{ertek}: {kapott} != {vart}");
        }
    }

    {
        let nagyitas = proba.app.global::<NezoNagyitasAllapot>();
        nagyitas.set_ertek(0.45);
        nagyitas.invoke_lepj(0.1);
        assert_eq!(nagyitas.get_ertek(), 0.5, "a lépés beakad 1:1-nél");
        nagyitas.invoke_lepj(0.05);
        assert_eq!(nagyitas.get_ertek(), 0.55, "a következő lépés elhagyja 1:1-et");
    }

    let bal = proba.app.get_nezo_nagyitas_x() - 110.0;
    let zoom_y = proba.app.window().size().height as f32 - 74.0;
    proba.kattint(bal + 18.5, zoom_y);
    assert_eq!(proba.app.global::<NezoNagyitasAllapot>().get_ertek(), 0.0, "az Illesztés gomb visszaállít");
    proba.kattint(bal + 55.5, zoom_y);
    assert_eq!(proba.app.global::<NezoNagyitasAllapot>().get_ertek(), 0.5, "a Tényleges méret gomb 1:1-re állít");

    let csuszka = bal + 110.0;
    proba.kattint(csuszka + 0.75 * 111.0 + 8.0, zoom_y);
    assert!((proba.app.global::<NezoNagyitasAllapot>().get_ertek() - 0.75).abs() < 0.011);

    let ablak = proba.app.window();
    let ctrl: SharedString = Key::Control.into();
    ablak.dispatch_event(WindowEvent::KeyPressed { text: ctrl.clone() });
    ablak.dispatch_event(WindowEvent::PointerScrolled {
        position: LogicalPosition::new(640.0, 320.0),
        delta_x: 0.0,
        delta_y: 60.0,
    });
    ablak.dispatch_event(WindowEvent::KeyReleased { text: ctrl });
    assert!((proba.app.global::<NezoNagyitasAllapot>().get_ertek() - 0.8).abs() < 0.011, "Ctrl+görgő +0,05-öt lép");

    proba.app.global::<NezoNagyitasAllapot>().set_ertek(0.5);
    let kepterulet_szel = proba.app.get_nezo_kepterulet_szel();
    let kepterulet_mag = proba.app.get_nezo_kepterulet_mag();
    let bal = proba.app.window().size().width as f32 - kepterulet_szel;
    let felso = proba.app.global::<MenuAllapot>().get_magassag() + 60.0;
    let kozep_y = felso + kepterulet_mag / 2.0;
    let kozep_x = bal + kepterulet_szel / 2.0;
    for _ in 0..4 {
        huz(ablak, (bal + 4.0, kozep_y), (bal + kepterulet_szel - 4.0, kozep_y));
        huz(ablak, (kozep_x, felso + 4.0), (kozep_x, felso + kepterulet_mag - 4.0));
    }
    let max_x = (2400.0 - kepterulet_szel) / 2.0;
    let max_y = (1600.0 - kepterulet_mag) / 2.0;
    {
        let nagyitas = proba.app.global::<NezoNagyitasAllapot>();
        assert!((nagyitas.get_pan_x() - max_x).abs() <= 2.0, "a húzás a jobb képszélig ér: {} / {max_x}", nagyitas.get_pan_x());
        assert!((nagyitas.get_pan_y() - max_y).abs() <= 2.0, "a húzás az alsó képszélig ér: {} / {max_y}", nagyitas.get_pan_y());
    }

    proba.app.global::<NezoNagyitasAllapot>().set_ertek(0.75);
    proba.app.invoke_nezo_lapozas(1);
    assert_eq!(proba.app.global::<NezoNagyitasAllapot>().get_ertek(), 0.0, "képváltáskor illesztésre áll");

    let masodik_kep = mappa.join("b.jpg");
    proba.varj("a második kép megnyitása", |p| {
        p.kezelo.szerkeszto.borrow().foto_ut() == Some(masodik_kep.as_path())
    })?;
    proba.app.global::<NezoNagyitasAllapot>().set_ertek(0.75);
    proba.app.invoke_szerkeszto_esemeny("crop-enter".into(), 0.0);
    proba.varj("a Vágás eszköz megnyitása", |p| {
        p.app.get_szerkeszto_allapot().aktiv_eszkoz == "crop"
    })?;
    assert_eq!(proba.app.global::<NezoNagyitasAllapot>().get_ertek(), 0.0, "a vágás megnyitásakor illesztésre áll");
    Ok(())
}

fn huz(ablak: &slint::Window, from: (f32, f32), to: (f32, f32)) {
    let from = LogicalPosition::new(from.0, from.1);
    let to = LogicalPosition::new(to.0, to.1);
    ablak.dispatch_event(WindowEvent::PointerMoved { position: from });
    ablak.dispatch_event(WindowEvent::PointerPressed {
        position: from,
        button: PointerEventButton::Left,
    });
    ablak.dispatch_event(WindowEvent::PointerMoved { position: to });
    ablak.dispatch_event(WindowEvent::PointerReleased {
        position: to,
        button: PointerEventButton::Left,
    });
}

type PasznazottProba = (TesztMappa, VagasProba, (f32, f32), f32, f32);

fn nyitott_pasznazott(nev: &str, magassag: u32) -> Result<PasznazottProba, String> {
    let alap = TesztMappa::uj(&format!("{nev}-{magassag}"))?;
    let mappa = alap.0.join("album");
    std::fs::create_dir_all(&mappa).map_err(|hiba| hiba.to_string())?;
    let kep = RgbImage::from_pixel(2400, 1600, Rgb([120, 120, 120]));
    let foto = foto_iras(&mappa.join("kep.png"), &kep, ImageFormat::Png)?;
    let mut proba = VagasProba::uj_merettel(&mappa, &[foto], 1000, magassag)?;
    if !proba.kezelo.nyiss_nezot(&proba.app, 0) {
        return Err("a próbakép nem nyílt meg".to_owned());
    }
    proba.varj("a kép megnyitása", |p| {
        p.kezelo.szerkeszto.borrow().eredeti().is_some()
    })?;
    proba.app.global::<NezoNagyitasAllapot>().set_ertek(0.5);

    let view_w = proba.app.get_nezo_kepterulet_szel();
    let view_h = proba.app.get_nezo_kepterulet_mag();
    let view_x = proba.app.window().size().width as f32 - view_w;
    let view_y = proba.app.global::<MenuAllapot>().get_magassag() + 60.0;
    let kozep = (view_x + view_w / 2.0, view_y + view_h / 2.0);
    huz(
        proba.app.window(),
        kozep,
        (kozep.0 + 80.0, kozep.1 + 40.0),
    );
    let nagyitas = proba.app.global::<NezoNagyitasAllapot>();
    let pan_x = nagyitas.get_pan_x();
    let pan_y = nagyitas.get_pan_y();
    assert!(pan_x > 70.0, "a kép eltolása megmarad: {pan_x}");
    assert!(pan_y > 30.0, "a kép függőleges eltolása megmarad: {pan_y}");
    Ok((alap, proba, kozep, pan_x, pan_y))
}

#[test]
fn a_retusalas_nagyitott_pasznazott_keppontot_javit() -> Result<(), String> {
    for magassag in [675, 680, 685] {
        let (_alap, mut proba, kozep, pan_x, _pan_y) =
            nyitott_pasznazott("965-retusalas-eltolas", magassag)?;
        let _ = proba.kezelo.szerkeszto.borrow_mut().retouch_megnyitasa();
        proba
            .app
            .set_szerkeszto_allapot(proba.kezelo.szerkeszto.borrow().feluleti_allapot());
        proba.kattint(kozep.0, kozep.1);
        let cel = proba.app.get_szerkeszto_allapot().retouch_cel_x;
        let vart = 0.5 - f64::from(pan_x) / 2400.0;
        assert!(
            (f64::from(cel) - vart).abs() < 0.02,
            "a retusálás célja a pásztázott képponton marad: mért={cel}, várt={vart}"
        );
    }
    Ok(())
}

#[test]
fn a_vorosszem_nagyitott_pasznazott_kepponton_jelol_regiot() -> Result<(), String> {
    for magassag in [675, 680, 685] {
        let (_alap, mut proba, kozep, pan_x, pan_y) =
            nyitott_pasznazott("965-vorosszem-eltolas", magassag)?;
        proba.app.invoke_szerkeszto_esemeny("redeye-enter".into(), 0.0);
        proba.varj("Vörösszem eszköz", |p| {
            p.app.get_szerkeszto_allapot().aktiv_eszkoz == "redeye"
                && p.app.global::<crate::VorosszemAllapot>().get_talalt() >= 0
        })?;
        huz(
            proba.app.window(),
            kozep,
            (kozep.0 + 60.0, kozep.1 + 40.0),
        );
        let regiok = proba.app.global::<crate::VorosszemAllapot>().get_regiok();
        let regio = regiok.row_data(0).ok_or("a kézi régió nem jött létre")?;
        let vart_x = 0.5 - f64::from(pan_x) / 2400.0;
        let vart_y = 0.5 - f64::from(pan_y) / 1600.0;
        assert!((f64::from(regio.x) - vart_x).abs() < 0.02);
        assert!((f64::from(regio.y) - vart_y).abs() < 0.02);
        assert!((f64::from(regio.szel) - 60.0 / 2400.0).abs() < 0.02);
        assert!((f64::from(regio.mag) - 40.0 / 1600.0).abs() < 0.02);
    }
    Ok(())
}

#[test]
fn a_szoveg_nagyitott_pasznazott_felirata_kijelolheto() -> Result<(), String> {
    for magassag in [675, 680, 685] {
        szoveg_nagyitas_proba(magassag)?;
    }
    Ok(())
}

fn szoveg_nagyitas_proba(magassag: u32) -> Result<(), String> {
    use pr_render::lanc::szoveg::{sorosit, SzovegBlokk};

    let alap = TesztMappa::uj(&format!("965-szoveg-eltolas-{magassag}"))?;
    let mappa = alap.0.join("album");
    std::fs::create_dir_all(&mappa).map_err(|hiba| hiba.to_string())?;
    let kep = RgbImage::from_pixel(2400, 1600, Rgb([120, 120, 120]));
    let foto = foto_iras(&mappa.join("kep.png"), &kep, ImageFormat::Png)?;
    let mut blokk = SzovegBlokk::uj("ZOOM".to_owned(), 0.4, 0.4);
    blokk.meret = 48.0 / 360.0;
    std::fs::write(
        mappa.join(".picasa.ini"),
        format!("[kep.png]\ntext={}\ntextactive=1\n", sorosit(&[blokk])),
    )
    .map_err(|hiba| hiba.to_string())?;
    let mut proba = VagasProba::uj_merettel(&mappa, &[foto], 1000, magassag)?;
    if !proba.kezelo.nyiss_nezot(&proba.app, 0) {
        return Err("a próbakép nem nyílt meg".to_owned());
    }
    proba.varj("a szöveges kép megnyitása", |p| {
        p.kezelo.szerkeszto.borrow().eredeti().is_some()
    })?;
    proba.app.global::<NezoNagyitasAllapot>().set_ertek(0.5);
    let view_w = proba.app.get_nezo_kepterulet_szel();
    let view_h = proba.app.get_nezo_kepterulet_mag();
    let view_x = proba.app.window().size().width as f32 - view_w;
    let view_y = proba.app.global::<MenuAllapot>().get_magassag() + 60.0;
    let kozep = (view_x + view_w / 2.0, view_y + view_h / 2.0);
    huz(
        proba.app.window(),
        kozep,
        (kozep.0 + 80.0, kozep.1 + 40.0),
    );
    proba.app.invoke_szerkeszto_esemeny("text".into(), 0.0);
    proba.varj("Szöveg eszköz", |p| {
        p.app.get_szerkeszto_allapot().aktiv_eszkoz == "text"
            && p.app.global::<crate::SzovegAllapot>().get_van_hely()
    })?;
    let pan_x = proba.app.global::<NezoNagyitasAllapot>().get_pan_x();
    let pan_y = proba.app.global::<NezoNagyitasAllapot>().get_pan_y();
    let image_x = kozep.0 - 1200.0 + pan_x;
    let image_y = kozep.1 - 800.0 + pan_y;
    proba.kattint(image_x + 980.0, image_y + 660.0);
    let szoveg = proba.app.global::<crate::SzovegAllapot>();
    assert!(szoveg.get_kijelolt(), "a pásztázott felirat marad kijelölve");
    assert!((szoveg.get_x() - 0.4).abs() < 0.02);
    assert!((szoveg.get_y() - 0.4).abs() < 0.02);
    Ok(())
}

#[path = "nezo_nagyitas_965_meres_tesztek.rs"]
mod meres;
