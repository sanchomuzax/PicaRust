//! A néző nagyítása valódi egéreseményekkel (#965, első szelet).

use super::{foto_iras, VagasProba};
use crate::felulet_generalt::{MenuAllapot, NagyitasMuveletek, NezoNagyitasAllapot};
use crate::kepernyokep::racs_tesztek::TesztMappa;
use crate::GyorsNezoAllapot;
use image::{ImageFormat, Rgb, RgbImage};
use slint::platform::{Key, PointerEventButton, WindowEvent};
use slint::{ComponentHandle, LogicalPosition, Model, SharedString};
use std::time::{Duration, Instant};

#[test]
fn a_nezo_nagyitas_965_merese_es_mukodese_sorban() -> Result<(), String> {
    a_nezo_nagyitasa_vezerlokkel_gorgovel_huzassal_es_visszaallitassal()?;
    a_24_megapixeles_teljes_kep_hatterszal_kozben_a_nezo_reagal()?;
    a_retusalas_nagyitott_pasznazott_keppontot_javit()?;
    a_vorosszem_nagyitott_pasznazott_kepponton_jelol_regiot()?;
    a_szoveg_nagyitott_pasznazott_felirata_kijelolheto()?;
    meres::a_nezo_illesztett_tenyleges_es_400_szazalekos_kepe_picasapyhoz_merve()
}

fn a_nezo_nagyitasa_vezerlokkel_gorgovel_huzassal_es_visszaallitassal() -> Result<(), String> {
    for magassag in [675, 680, 685] {
        kulon_slint_szal(move || nezo_nagyitas_proba(magassag))?;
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
        assert_eq!(
            nagyitas.get_ertek(),
            0.55,
            "a következő lépés elhagyja 1:1-et"
        );
    }

    let bal = proba.app.get_nezo_nagyitas_x() - 110.0;
    let zoom_y = proba.app.window().size().height as f32 - 74.0;
    proba.kattint(bal + 18.5, zoom_y);
    assert_eq!(
        proba.app.global::<NezoNagyitasAllapot>().get_ertek(),
        0.0,
        "az Illesztés gomb visszaállít"
    );
    proba.kattint(bal + 55.5, zoom_y);
    assert_eq!(
        proba.app.global::<NezoNagyitasAllapot>().get_ertek(),
        0.5,
        "a Tényleges méret gomb 1:1-re állít"
    );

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
    assert!(
        (proba.app.global::<NezoNagyitasAllapot>().get_ertek() - 0.8).abs() < 0.011,
        "Ctrl+görgő +0,05-öt lép"
    );

    proba.app.global::<NezoNagyitasAllapot>().set_ertek(0.5);
    let kepterulet_szel = proba.app.get_nezo_kepterulet_szel();
    let kepterulet_mag = proba.app.get_nezo_kepterulet_mag();
    let bal = proba.app.window().size().width as f32 - kepterulet_szel;
    let felso = proba.app.global::<MenuAllapot>().get_magassag() + 60.0;
    let kozep_y = felso + kepterulet_mag / 2.0;
    let kozep_x = bal + kepterulet_szel / 2.0;
    for _ in 0..4 {
        huz(
            ablak,
            (bal + 4.0, kozep_y),
            (bal + kepterulet_szel - 4.0, kozep_y),
        );
        huz(
            ablak,
            (kozep_x, felso + 4.0),
            (kozep_x, felso + kepterulet_mag - 4.0),
        );
    }
    let max_x = (2400.0 - kepterulet_szel) / 2.0;
    let max_y = (1600.0 - kepterulet_mag) / 2.0;
    {
        let nagyitas = proba.app.global::<NezoNagyitasAllapot>();
        assert!(
            (nagyitas.get_pan_x() - max_x).abs() <= 2.0,
            "a húzás a jobb képszélig ér: {} / {max_x}",
            nagyitas.get_pan_x()
        );
        assert!(
            (nagyitas.get_pan_y() - max_y).abs() <= 2.0,
            "a húzás az alsó képszélig ér: {} / {max_y}",
            nagyitas.get_pan_y()
        );
    }

    // a Tényleges méret gomb megtartja az eltolást (PicasaPy `zoomActual`)
    let elotte = {
        let nagyitas = proba.app.global::<NezoNagyitasAllapot>();
        (nagyitas.get_pan_x(), nagyitas.get_pan_y())
    };
    proba.kattint(proba.app.get_nezo_nagyitas_x() - 110.0 + 55.5, zoom_y);
    {
        let nagyitas = proba.app.global::<NezoNagyitasAllapot>();
        assert_eq!(nagyitas.get_ertek(), 0.5);
        assert_eq!((nagyitas.get_pan_x(), nagyitas.get_pan_y()), elotte);
    }

    proba.app.global::<NezoNagyitasAllapot>().set_ertek(0.75);
    proba.app.invoke_nezo_lapozas(1);
    assert_eq!(
        proba.app.global::<NezoNagyitasAllapot>().get_ertek(),
        0.0,
        "képváltáskor illesztésre áll"
    );

    let masodik_kep = mappa.join("b.jpg");
    proba.varj("a második kép megnyitása", |p| {
        p.kezelo.szerkeszto.borrow().foto_ut() == Some(masodik_kep.as_path())
    })?;
    proba.app.global::<NezoNagyitasAllapot>().set_ertek(0.75);
    proba
        .app
        .invoke_szerkeszto_esemeny("crop-enter".into(), 0.0);
    proba.varj("a Vágás eszköz megnyitása", |p| {
        p.app.get_szerkeszto_allapot().aktiv_eszkoz == "crop"
    })?;
    assert_eq!(
        proba.app.global::<NezoNagyitasAllapot>().get_ertek(),
        0.0,
        "a vágás megnyitásakor illesztésre áll"
    );
    Ok(())
}

fn a_24_megapixeles_teljes_kep_hatterszal_kozben_a_nezo_reagal() -> Result<(), String> {
    let alap = TesztMappa::uj("965-24-megapixel-hattermunka")?;
    let mappa = alap.0.join("album");
    std::fs::create_dir_all(&mappa).map_err(|hiba| hiba.to_string())?;
    let kep = RgbImage::from_fn(6000, 4000, |x, y| {
        let n = x
            .wrapping_mul(0x9e37_79b9)
            .wrapping_add(y.wrapping_mul(0x85eb_ca6b));
        let m = n ^ n.rotate_left(13) ^ x.wrapping_mul(y);
        let n_bajtok = n.to_le_bytes();
        let m_bajtok = m.to_le_bytes();
        Rgb([n_bajtok[0], m_bajtok[1], m_bajtok[2]])
    });
    let foto = foto_iras(&mappa.join("24mp.png"), &kep, ImageFormat::Png)?;
    let mut proba = VagasProba::uj_merettel(&mappa, &[foto], 1000, 680)?;
    if !proba.kezelo.nyiss_nezot(&proba.app, 0) {
        return Err("a 24 megapixeles próbakép nem nyílt meg".to_owned());
    }
    proba.varj("a 24 megapixeles előnézet betöltése", |p| {
        p.kezelo.szerkeszto.borrow().eredeti().is_some()
    })?;

    let _orzo =
        crate::gyorsnezo_932::bekot(&proba.app, &proba.kezelo.allapot, &proba.kezelo.modell);
    proba.app.global::<NezoNagyitasAllapot>().set_ertek(0.5);
    let hatarido = Instant::now() + Duration::from_secs(3);
    let inditas = Instant::now();
    let mut dekodolas_folyamatban = false;
    while Instant::now() < hatarido {
        slint::platform::update_timers_and_animations();
        proba.kezelo.utem(&proba.app);
        let teljes = proba.app.global::<GyorsNezoAllapot>().get_teljes_kep();
        if teljes.size().width > 0 {
            break;
        }
        if inditas.elapsed() >= Duration::from_millis(50) {
            dekodolas_folyamatban = true;
            break;
        }
        std::thread::sleep(Duration::from_millis(10));
    }
    assert!(
        dekodolas_folyamatban,
        "a 24 megapixeles nagyításnak a felület válasza mellett, háttérben kell dekódolódnia"
    );

    let zoom_x = proba.app.get_nezo_nagyitas_x() - 110.0 + 18.5;
    let zoom_y = proba.app.window().size().height as f32 - 74.0;
    proba.kattint(zoom_x, zoom_y);
    assert_eq!(
        proba.app.global::<NezoNagyitasAllapot>().get_ertek(),
        0.0,
        "a felület a dekódolás közben is fogadja az Illesztés kattintását"
    );

    proba.varj("a teljes felbontású kép dekódolása", |p| {
        let meret = p.app.global::<GyorsNezoAllapot>().get_teljes_kep().size();
        meret.width == 6000 && meret.height == 4000
    })?;
    Ok(())
}

fn kulon_slint_szal(
    proba: impl FnOnce() -> Result<(), String> + Send + 'static,
) -> Result<(), String> {
    std::thread::Builder::new()
        .name("965-slint-proba".to_owned())
        .spawn(proba)
        .map_err(|hiba| hiba.to_string())?
        .join()
        .map_err(|_| "a Slint próbafonal hibával leállt".to_owned())?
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
    huz(proba.app.window(), kozep, (kozep.0 + 80.0, kozep.1 + 40.0));
    let nagyitas = proba.app.global::<NezoNagyitasAllapot>();
    let pan_x = nagyitas.get_pan_x();
    let pan_y = nagyitas.get_pan_y();
    assert!(pan_x > 70.0, "a kép eltolása megmarad: {pan_x}");
    assert!(pan_y > 30.0, "a kép függőleges eltolása megmarad: {pan_y}");
    Ok((alap, proba, kozep, pan_x, pan_y))
}

fn a_retusalas_nagyitott_pasznazott_keppontot_javit() -> Result<(), String> {
    for magassag in [675, 680, 685] {
        kulon_slint_szal(move || {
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
            Ok(())
        })?;
    }
    Ok(())
}

fn a_vorosszem_nagyitott_pasznazott_kepponton_jelol_regiot() -> Result<(), String> {
    for magassag in [675, 680, 685] {
        kulon_slint_szal(move || {
            let (_alap, mut proba, kozep, pan_x, pan_y) =
                nyitott_pasznazott("965-vorosszem-eltolas", magassag)?;
            proba
                .app
                .invoke_szerkeszto_esemeny("redeye-enter".into(), 0.0);
            proba.varj("Vörösszem eszköz", |p| {
                p.app.get_szerkeszto_allapot().aktiv_eszkoz == "redeye"
                    && p.app.global::<crate::VorosszemAllapot>().get_talalt() >= 0
            })?;
            huz(proba.app.window(), kozep, (kozep.0 + 60.0, kozep.1 + 40.0));
            let regiok = proba.app.global::<crate::VorosszemAllapot>().get_regiok();
            let regio = regiok.row_data(0).ok_or("a kézi régió nem jött létre")?;
            let vart_x = 0.5 - f64::from(pan_x) / 2400.0;
            let vart_y = 0.5 - f64::from(pan_y) / 1600.0;
            assert!((f64::from(regio.x) - vart_x).abs() < 0.02);
            assert!((f64::from(regio.y) - vart_y).abs() < 0.02);
            assert!((f64::from(regio.szel) - 60.0 / 2400.0).abs() < 0.02);
            assert!((f64::from(regio.mag) - 40.0 / 1600.0).abs() < 0.02);
            Ok(())
        })?;
    }
    Ok(())
}

fn a_szoveg_nagyitott_pasznazott_felirata_kijelolheto() -> Result<(), String> {
    for magassag in [675, 680, 685] {
        kulon_slint_szal(move || szoveg_nagyitas_proba(magassag))?;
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
    huz(proba.app.window(), kozep, (kozep.0 + 80.0, kozep.1 + 40.0));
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
    assert!(
        szoveg.get_kijelolt(),
        "a pásztázott felirat marad kijelölve"
    );
    assert!((szoveg.get_x() - 0.4).abs() < 0.02);
    assert!((szoveg.get_y() - 0.4).abs() < 0.02);
    Ok(())
}

#[path = "nezo_nagyitas_965_meres_tesztek.rs"]
mod meres;

#[path = "nezo_nagyitas_965_atnezes_tesztek.rs"]
mod atnezes;

#[path = "nezo_nagyitas_965_lelet_tesztek.rs"]
mod lelet;

#[path = "nezo_navigator_1071_tesztek.rs"]
mod navigator_1071;
