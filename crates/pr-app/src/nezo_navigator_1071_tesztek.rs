//! A nagyított nézet áttekintő navigátora, a kiegyenesítés csúszkájának nagyítása,
//! a gyors eszköztár három gombja, valamint a képlet- és 24 MP-es próbák (#1071).

use std::time::{Duration, Instant};

use image::{ImageFormat, Rgb, RgbImage};
use slint::platform::{Key, PointerEventButton, WindowEvent};
use slint::{ComponentHandle, LogicalPosition, PhysicalSize, SharedString};

use super::atnezes::{allit, egyszinu, ertek, eszkozt_nyit, frissit, nyit};
use super::{foto_iras, kulon_slint_szal, VagasProba};
use crate::felulet_generalt::{
    KepalairasAllapot, MenuAllapot, NagyitasMuveletek, NezoNagyitasAllapot,
};
use crate::kepernyokep::racs_tesztek::TesztMappa;
use crate::{GyorsNezoAllapot, VagasAllapot};

struct NavGeometria {
    nav_x: f32,
    nav_y: f32,
    nav_w: f32,
    nav_h: f32,
    preview_x: f32,
    preview_y: f32,
    preview_w: f32,
    preview_h: f32,
}

impl NavGeometria {
    fn szamol(p: &VagasProba, display_aspect: f32, felirat_latszik: bool) -> Self {
        let ablak = p.app.window().size();
        let menu_h = p.app.global::<MenuAllapot>().get_magassag();
        let overlay_x = 280.0;
        let overlay_y = menu_h + 46.0;
        let overlay_w = p.app.get_nezo_kepterulet_szel() + 28.0;
        let overlay_h = (ablak.height as f32) - 105.0 - overlay_y;
        let max_w = (overlay_w * 0.28).min(224.0) - 12.0;
        let max_h = (overlay_h * 0.24).clamp(64.0, 140.0);
        let preview_w = max_w.max(80.0).min(max_h * display_aspect);
        let preview_h = preview_w / display_aspect.max(0.01);
        let nav_w = preview_w + 12.0;
        let nav_h = preview_h + 38.0;
        let bottom_margin = if felirat_latszik { 29.0 } else { 8.0 };
        let nav_x = overlay_x + overlay_w - 8.0 - nav_w;
        let nav_y = overlay_y + overlay_h - bottom_margin - nav_h;
        Self {
            nav_x,
            nav_y,
            nav_w,
            nav_h,
            preview_x: nav_x + 6.0,
            preview_y: nav_y + 6.0,
            preview_w,
            preview_h,
        }
    }

    fn close_kozep(&self) -> (f32, f32) {
        (self.preview_x + self.preview_w - 9.5, self.preview_y + 9.5)
    }

    fn preview_kozep(&self) -> (f32, f32) {
        (
            self.preview_x + self.preview_w / 2.0,
            self.preview_y + self.preview_h / 2.0,
        )
    }
}

fn huz_lassan(ablak: &slint::Window, honnan: (f32, f32), hova: (f32, f32)) {
    let p0 = LogicalPosition::new(honnan.0, honnan.1);
    let p1 = LogicalPosition::new((honnan.0 + hova.0) / 2.0, (honnan.1 + hova.1) / 2.0);
    let p2 = LogicalPosition::new(hova.0, hova.1);
    ablak.dispatch_event(WindowEvent::PointerMoved { position: p0 });
    ablak.dispatch_event(WindowEvent::PointerPressed {
        position: p0,
        button: PointerEventButton::Left,
    });
    ablak.dispatch_event(WindowEvent::PointerMoved { position: p1 });
    ablak.dispatch_event(WindowEvent::PointerMoved { position: p2 });
    ablak.dispatch_event(WindowEvent::PointerReleased {
        position: p2,
        button: PointerEventButton::Left,
    });
}

fn hatter_rgb_darab(kep: &RgbImage, x0: u32, y0: u32, szel: u32, mag: u32, szin: Rgb<u8>) -> usize {
    (y0..y0 + mag)
        .flat_map(|y| (x0..x0 + szel).map(move |x| (x, y)))
        .filter(|&(x, y)| *kep.get_pixel(x, y) == szin)
        .count()
}

fn kek_keret_darab(kep: &RgbImage, x0: u32, y0: u32, szel: u32, mag: u32) -> usize {
    (y0..y0 + mag)
        .flat_map(|y| (x0..x0 + szel).map(move |x| (x, y)))
        .filter(|&(x, y)| {
            let p = kep.get_pixel(x, y).0;
            p[2] > 200 && p[0] < 100 && p[1] > 100 && p[1] < 180
        })
        .count()
}

fn navigator_latszik(kep: &RgbImage, g: &NavGeometria) -> bool {
    let alul_sav = hatter_rgb_darab(
        kep,
        g.nav_x.round() as u32 + 2,
        (g.nav_y + g.nav_h).round() as u32 - 6,
        g.nav_w.round() as u32 - 4,
        4,
        Rgb([243, 243, 243]),
    );
    let kek = kek_keret_darab(
        kep,
        g.preview_x.round() as u32,
        g.preview_y.round() as u32,
        g.preview_w.round() as u32,
        g.preview_h.round() as u32,
    );
    alul_sav > 200 && kek > 40
}

#[test]
fn tdd1071_a_nagyito_navigator_helye_merete_es_ablakmagassag_kovetese() -> Result<(), String> {
    for magassag in [540_u32, 675, 680, 685, 760] {
        kulon_slint_szal(move || {
            let alap = TesztMappa::uj(&format!("1071-nav-meret-{magassag}"))?;
            let mappa = alap.0.join("album");
            std::fs::create_dir_all(&mappa).map_err(|h| h.to_string())?;
            let kep = RgbImage::from_pixel(2400, 1600, Rgb([210, 40, 40]));
            let foto = foto_iras(&mappa.join("a.png"), &kep, ImageFormat::Png)?;
            let mut proba = VagasProba::uj_merettel(&mappa, &[foto], 1000, magassag)?;
            crate::nezo_kijelzo::bekot(&proba.app);
            if !proba.kezelo.nyiss_nezot(&proba.app, 0) {
                return Err("a próbakép nem nyílt meg".to_owned());
            }
            proba.varj("a kép megnyitása", |p| {
                p.kezelo.szerkeszto.borrow().eredeti().is_some()
            })?;

            let g = NavGeometria::szamol(&proba, 1.5, true);
            let illesztett = proba.rajzol();
            assert!(
                !navigator_latszik(&illesztett, &g),
                "{magassag}: illesztett nézetben nem látszhat a navigátor"
            );

            allit(&mut proba, 0.5);
            let nagyitott = proba.rajzol();
            assert!(
                navigator_latszik(&nagyitott, &g),
                "{magassag}: nagyításkor a PicasaPy szerinti helyen és méretben látszik ({}, {}, {}x{})",
                g.nav_x,
                g.nav_y,
                g.nav_w,
                g.nav_h
            );

            // A "Nagyítás: 100%" felirat sötét betűképpontjai a szöveg sávjában jelennek meg.
            let felirat_tinta = (g.nav_y.round() as u32 + g.nav_h.round() as u32 - 24
                ..g.nav_y.round() as u32 + g.nav_h.round() as u32 - 6)
                .flat_map(|y| {
                    (g.nav_x.round() as u32 + 12
                        ..g.nav_x.round() as u32 + g.nav_w.round() as u32 - 12)
                        .map(move |x| (x, y))
                })
                .filter(|&(x, y)| {
                    let p = nagyitott.get_pixel(x, y).0;
                    p[0] < 100 && p[1] < 100 && p[2] < 100
                })
                .count();
            assert!(
                felirat_tinta > 40,
                "{magassag}: a Nagyítás felirat látszik a navigátor alján: {felirat_tinta}"
            );

            // A feliratsáv elrejtésekor a navigátor lejjebb költözik (8 px-re az aljától).
            proba
                .app
                .global::<KepalairasAllapot>()
                .set_sav_latszik(false);
            frissit(&mut proba);
            let g_rejtett = NavGeometria::szamol(&proba, 1.5, false);
            let rejtett_kep = proba.rajzol();
            assert!(
                navigator_latszik(&rejtett_kep, &g_rejtett),
                "{magassag}: rejtett képaláírás-sávval az ablak aljához igazodik"
            );
            Ok(())
        })?;
    }
    Ok(())
}

#[test]
fn tdd1071_a_nezetkeret_huzasa_pasztazza_a_fotot_es_a_bezaro_elrejti() -> Result<(), String> {
    for magassag in [675_u32, 680, 685] {
        kulon_slint_szal(move || {
            let mut n = nyit(
                &format!("1071-huzas-bezar-{magassag}"),
                &egyszinu(180),
                None,
            )?;
            let p = &mut n.proba;
            allit(p, 0.5);

            let g = NavGeometria::szamol(p, 1.5, true);
            let rajz = p.rajzol();
            assert!(navigator_latszik(&rajz, &g), "nagyításkor látszik");

            // A navigátor fölött a görgő a képet nagyítja, a feliratsáv húzása a képet viszi.
            let felirat = (g.nav_x + g.nav_w / 2.0, g.nav_y + g.nav_h - 15.0);
            for (hol, pont) in [("a felirat", felirat), ("a keret", g.preview_kozep())] {
                let ctrl: SharedString = Key::Control.into();
                let ablak = p.app.window();
                ablak.dispatch_event(WindowEvent::KeyPressed { text: ctrl.clone() });
                ablak.dispatch_event(WindowEvent::PointerScrolled {
                    position: LogicalPosition::new(pont.0, pont.1),
                    delta_x: 0.0,
                    delta_y: 60.0,
                });
                ablak.dispatch_event(WindowEvent::KeyReleased { text: ctrl });
                assert!(
                    (ertek(p) - 0.55).abs() < 1e-4,
                    "{magassag}: {hol} fölött a Ctrl+görgő nagyít: {}",
                    ertek(p)
                );
                allit(p, 0.5);
            }
            huz_lassan(
                p.app.window(),
                felirat,
                (felirat.0 + 30.0, felirat.1 + 10.0),
            );
            frissit(p);
            let vitt_x = p.app.global::<NezoNagyitasAllapot>().get_pan_x();
            assert!(
                (vitt_x - 30.0).abs() <= 1.0,
                "{magassag}: a feliratsávról húzva a kép az egérrel megy: {vitt_x}"
            );
            allit(p, 0.0);
            allit(p, 0.5);

            let kozep_nav = g.preview_kozep();
            huz_lassan(
                p.app.window(),
                kozep_nav,
                (kozep_nav.0 + 25.0, kozep_nav.1 + 15.0),
            );
            frissit(p);
            let pan_x = p.app.global::<NezoNagyitasAllapot>().get_pan_x();
            let pan_y = p.app.global::<NezoNagyitasAllapot>().get_pan_y();
            assert!(
                pan_x < -200.0 && pan_y < -120.0,
                "{magassag}: a keret jobbra-le húzása a képet balra-fel mozgatja: ({pan_x}, {pan_y})"
            );

            // A kép jobb és alsó széléig elhúzható, de azon túl nem csúszik.
            huz_lassan(
                p.app.window(),
                kozep_nav,
                (kozep_nav.0 + g.preview_w, kozep_nav.1 + g.preview_h),
            );
            frissit(p);
            let max_x = (2400.0 - p.app.get_nezo_kepterulet_szel()) / 2.0;
            let max_y = (1600.0 - p.app.get_nezo_kepterulet_mag()) / 2.0;
            let nagy = p.app.global::<NezoNagyitasAllapot>();
            assert!(
                (nagy.get_pan_x() + max_x).abs() <= 2.5,
                "{magassag}: a jobb szélen megáll: {} / -{max_x}",
                nagy.get_pan_x()
            );
            assert!(
                (nagy.get_pan_y() + max_y).abs() <= 2.5,
                "{magassag}: az alsó szélen megáll: {} / -{max_y}",
                nagy.get_pan_y()
            );

            // A bezáró gombra kattintva eltűnik, és további nagyításnál rejtve marad.
            let close = g.close_kozep();
            p.kattint(close.0, close.1);
            frissit(p);
            assert!(
                !navigator_latszik(&p.rajzol(), &g),
                "{magassag}: a bezáró gomb elrejti a navigátort"
            );

            let bal = p.app.get_nezo_nagyitas_x() - 110.0;
            let zoom_y = (p.app.window().size().height as f32) - 74.0;
            p.kattint(bal + 110.0 + 0.75 * 111.0 + 8.0, zoom_y);
            frissit(p);
            assert!(
                ertek(p) > 0.6,
                "{magassag}: a csúszka tovább nagyított: {}",
                ertek(p)
            );
            assert!(
                !navigator_latszik(&p.rajzol(), &g),
                "{magassag}: már nagyított nézetben tovább nagyítva nem jön vissza"
            );

            // Illesztés (Fit gomb) után újra nagyítva ismét megjelenik (PicasaPy setZoomValue).
            p.kattint(bal + 18.5, zoom_y);
            frissit(p);
            assert_eq!(ertek(p), 0.0);
            p.kattint(bal + 55.5, zoom_y);
            frissit(p);
            assert!(
                navigator_latszik(&p.rajzol(), &g),
                "{magassag}: illesztés után újra nagyítva ismét megjelenik"
            );
            Ok(())
        })?;
    }
    Ok(())
}

#[test]
fn tdd1071_nagyitas_eltolas_keplete_forgatott_kepen_es_navigator_huzas() -> Result<(), String> {
    let mut n = nyit(
        "1071-forgatott-keplet",
        &egyszinu(160),
        Some("[a.png]\nrotate=rotate(1)\n"),
    )?;
    let p = &mut n.proba;
    let cw = p.app.get_nezo_kepterulet_szel();
    let ch = p.app.get_nezo_kepterulet_mag();
    // 2400x1600 90 fokkal elforgatva 1600x2400 látott képet ad.
    let r = (1600.0_f32 / cw).max(2400.0 / ch);
    let muveletek = p.app.global::<NagyitasMuveletek>();
    for (v, vart) in [
        (0.0_f32, 1.0_f32),
        (0.25, 1.0 + (2.0_f32.sqrt() - 1.0) * (r - 1.0)),
        (0.5, r),
        (0.75, 2.0 * r),
        (1.0, 4.0 * r),
    ] {
        let kapott = muveletek.invoke_skala_ertekbol(v, r);
        assert!((kapott - vart).abs() < 1e-4, "v={v}: {kapott} != {vart}");
    }

    allit(p, 0.5);
    // Elforgatva a látott képarány 1600 / 2400 = 2/3.
    let g = NavGeometria::szamol(p, 1600.0 / 2400.0, true);
    let rajz = p.rajzol();
    assert!(
        navigator_latszik(&rajz, &g),
        "elforgatott képen az álló előnézet méretében jelenik meg"
    );

    let kozep_nav = g.preview_kozep();
    huz_lassan(
        p.app.window(),
        kozep_nav,
        (kozep_nav.0 - g.preview_w, kozep_nav.1 - g.preview_h),
    );
    frissit(p);
    let max_x = (1600.0 - cw) / 2.0;
    let max_y = (2400.0 - ch) / 2.0;
    let nagy = p.app.global::<NezoNagyitasAllapot>();
    assert!(
        (nagy.get_pan_x() - max_x).abs() <= 2.5,
        "elforgatva a bal szél határa {max_x}, kapott {}",
        nagy.get_pan_x()
    );
    assert!(
        (nagy.get_pan_y() - max_y).abs() <= 2.5,
        "elforgatva a felső szél határa {max_y}, kapott {}",
        nagy.get_pan_y()
    );
    Ok(())
}

#[test]
fn tdd1071_a_kiegyenesites_csuszka_nagyitaskor_picasapy_szerint_no() -> Result<(), String> {
    let alap = TesztMappa::uj("1071-tilt-skala")?;
    let mappa = alap.0.join("album");
    std::fs::create_dir_all(&mappa).map_err(|h| h.to_string())?;
    // Kis 240x120-as kép: 1:1 fölött is teljes egészében befér a képterületbe, így a nagyított
    // csúszka mindkét gombja és teljes sávja látható és kattintható marad.
    let kep = RgbImage::from_pixel(240, 120, Rgb([130, 150, 130]));
    let foto = foto_iras(&mappa.join("a.png"), &kep, ImageFormat::Png)?;
    let mut proba = VagasProba::uj_merettel(&mappa, &[foto], 1000, 680)?;
    crate::nezo_kijelzo::bekot(&proba.app);
    if !proba.kezelo.nyiss_nezot(&proba.app, 0) {
        return Err("a próbakép nem nyílt meg".to_owned());
    }
    proba.varj("a kép megnyitása", |p| {
        p.kezelo.szerkeszto.borrow().eredeti().is_some()
    })?;

    eszkozt_nyit(&mut proba, "tilt-enter", "tilt")?;
    // 240x120: actual_zoom_factor = 240 / 692 = 0.3468; v = 0.95 -> skala = 0.3468 * 2^1.8 = 1.2079
    allit(&mut proba, 0.95);
    frissit(&mut proba);

    let cw = proba.app.get_nezo_kepterulet_szel();
    let ch = proba.app.get_nezo_kepterulet_mag();
    let menu_h = proba.app.global::<MenuAllapot>().get_magassag();
    let r = (240.0_f32 / cw).max(120.0 / ch);
    let skala = proba
        .app
        .global::<NagyitasMuveletek>()
        .invoke_skala_ertekbol(0.95, r);
    assert!(skala > 1.18, "a nagyítás skálája nagyobb 1-nél: {skala}");

    let illesztes = (cw / 240.0).min(ch / 120.0);
    let fw = (240.0 * illesztes * skala).round();
    let fh = (120.0 * illesztes * skala).round();
    let fx = 294.0 + (cw - fw) / 2.0;
    let fy = (menu_h + 60.0) + (ch - fh) / 2.0;
    let sav_szel = 447.0 * skala;
    let sav_mag = 28.0 * skala;
    let sav_x = (fx + (fw - sav_szel) / 2.0).round();
    let sav_y = (fy + fh - 38.0 * skala).round();

    // A navigátor a PicasaPy szerint látható marad nyitott eszköznél is; zárjuk be a gombbal,
    // hogy a MÉGSE gomb jobb széle is akadálytalanul mérhető legyen.
    let csuszka_elozetes = proba.rajzol();
    let csuszka_bal_pixel = csuszka_elozetes
        .get_pixel(
            (sav_x + 4.0 * skala).round() as u32,
            (sav_y + 14.0 * skala).round() as u32,
        )
        .0;
    assert!(
        csuszka_bal_pixel[0] < 120 && csuszka_bal_pixel[1] < 130,
        "a nagyított csúszkasáv bal sötét kerete már bezárás előtt a skálázott helyen áll: {csuszka_bal_pixel:?}"
    );
    let nav = NavGeometria::szamol(&proba, 2.0, true);
    let close = nav.close_kozep();
    proba.kattint(close.0, close.1);
    assert!(proba
        .app
        .global::<NezoNagyitasAllapot>()
        .get_navigator_bezarva());
    frissit(&mut proba);

    // A nagyított sáv jobb széle túlnyúlik az eredeti 447 px szélességű határon.
    let rajz = proba.rajzol();
    let jobb_gomb_szel_x = (sav_x + 435.0 * skala).round() as u32;
    let jobb_gomb_kozep_y = (sav_y + 14.0 * skala).round() as u32;
    let eredeti_jobb_szel = (fx + (fw + 447.0) / 2.0).round() as u32;
    assert!(
        jobb_gomb_szel_x > eredeti_jobb_szel,
        "a nagyított Mégse gomb túlnyúlik a nem nagyított 447 px-es határon: {jobb_gomb_szel_x} > {eredeti_jobb_szel}"
    );
    let gomb_pixel = rajz.get_pixel(jobb_gomb_szel_x, jobb_gomb_kozep_y).0;
    assert!(
        gomb_pixel[0] < 120 && gomb_pixel[1] < 130,
        "a nagyított Mégse gomb sötét háttere valóban nagyobb területen rajzolódik: {gomb_pixel:?}"
    );

    // A nagyított csúszka húzása és a nagyított ALKALMAZ gomb kattintása működik.
    let csuszka_bal = sav_x + 7.0 * skala;
    let csuszka_szel = 253.0 * skala;
    let y = sav_y + 14.0 * skala;
    huz_lassan(
        proba.app.window(),
        (csuszka_bal + 0.5 * csuszka_szel, y),
        (csuszka_bal + 0.8 * csuszka_szel, y),
    );
    frissit(&mut proba);
    let tilt = proba.app.global::<VagasAllapot>().get_tilt_ertek();
    assert!(
        (tilt - 0.6).abs() < 0.03,
        "a nagyított csúszka 80%-os pontja 0.6 értéket ad: {tilt}"
    );
    proba.kattint(sav_x + (278.0 + 41.0) * skala, y);
    frissit(&mut proba);
    assert_ne!(
        proba.app.get_szerkeszto_allapot().aktiv_eszkoz,
        "tilt",
        "a nagyított ALKALMAZ gomb bezárja és alkalmazza a kiegyenesítést"
    );
    assert!(sav_mag > 32.0);
    Ok(())
}

#[test]
fn tdd1071_a_gyorssav_harom_gombja_es_ctrl_gorgovel_is_jo() -> Result<(), String> {
    let mut proba = crate::felulet::racs_tesztek::Proba::uj(800)?;
    proba.ablak.set_size(PhysicalSize::new(800, 800));
    let alap = TesztMappa::uj("1071-gyorssav")?;
    let mappa = alap.0.join("kepek");
    std::fs::create_dir_all(&mappa).map_err(|h| h.to_string())?;
    let kep = RgbImage::from_pixel(1200, 800, Rgb([90, 120, 180]));
    let minta = mappa.join("0.png");
    kep.save(&minta).map_err(|h| h.to_string())?;
    {
        let mut allapot = proba.kezelo.allapot.borrow_mut();
        for (i, foto) in allapot.fotok.iter_mut().enumerate() {
            foto.ut = mappa.join(format!("{i}.png"));
            // az első kép maga a minta: Windowson a fájl önmagára másolása hiba
            if foto.ut != minta {
                std::fs::copy(&minta, &foto.ut).map_err(|h| h.to_string())?;
            }
        }
    }
    crate::nezo_kijelzo::bekot(&proba.app);
    proba.kezelo.gyorsinditas.kep = Some(minta);
    proba.app.global::<GyorsNezoAllapot>().set_aktiv(true);
    proba.kezelo.gyorsnezo_utem(&proba.app);
    proba
        .kezelo
        .varj_nagy_kepre(&proba.app, Duration::from_secs(3))?;

    let gomb_kozep =
        |alap_x: f32, szel: f32| ((800.0 - 1024.0) / 2.0 + alap_x + szel / 2.0, 744.0 + 9.5);
    let plusz = gomb_kozep(253.0, 29.0);
    let minusz = gomb_kozep(283.0, 28.0);
    let egy = gomb_kozep(312.0, 28.0);

    // Háromszor + majd háromszor -: a lebegőpontos maradék nélkül pontosan 0.0-ra tér vissza.
    for _ in 0..3 {
        proba.kattint(plusz.0, plusz.1, &[]);
    }
    assert!((proba.app.global::<GyorsNezoAllapot>().get_nagyitas() - 0.15).abs() < 1e-4);
    for _ in 0..3 {
        proba.kattint(minusz.0, minusz.1, &[]);
    }
    assert_eq!(
        proba.app.global::<GyorsNezoAllapot>().get_nagyitas(),
        0.0,
        "a gyors eszköztár mínusz gombja lebegőpontos maradék nélkül tér vissza 0-ra"
    );
    proba.kattint(egy.0, egy.1, &[]);
    assert_eq!(proba.app.global::<GyorsNezoAllapot>().get_nagyitas(), 0.5);

    // Gyorsnézőben a PicasaPy szerint nem jelenik meg a ZoomNavigator.
    let ablak = proba.app.window();
    let ctrl: SharedString = Key::Control.into();
    ablak.dispatch_event(WindowEvent::KeyPressed { text: ctrl.clone() });
    ablak.dispatch_event(WindowEvent::PointerScrolled {
        position: LogicalPosition::new(400.0, 400.0),
        delta_x: 0.0,
        delta_y: 60.0,
    });
    ablak.dispatch_event(WindowEvent::KeyReleased { text: ctrl });
    assert!((proba.app.global::<GyorsNezoAllapot>().get_nagyitas() - 0.55).abs() < 1e-4);
    Ok(())
}

#[cfg(target_os = "linux")]
fn aktualis_rss_kb() -> Option<u64> {
    let status = std::fs::read_to_string("/proc/self/status").ok()?;
    for sor in status.lines() {
        if let Some(rest) = sor.strip_prefix("VmRSS:") {
            let szam = rest.split_whitespace().next()?;
            return szam.parse().ok();
        }
    }
    None
}

#[test]
fn tdd1071_24mp_kep_navigatorral_memoriacsucs_es_hibas_dekodolas_ujraprobalasa(
) -> Result<(), String> {
    let alap = TesztMappa::uj("1071-24mp-memoria")?;
    let mappa = alap.0.join("album");
    std::fs::create_dir_all(&mappa).map_err(|h| h.to_string())?;
    let kep = RgbImage::from_fn(6000, 4000, |x, y| {
        let v = ((x / 100 + y / 100) % 2) as u8 * 180 + 30;
        Rgb([v, 100, 180])
    });
    let ut = mappa.join("24mp.png");
    let foto = foto_iras(&ut, &kep, ImageFormat::Png)?;
    let mut proba = VagasProba::uj_merettel(&mappa, &[foto], 1000, 680)?;
    crate::nezo_kijelzo::bekot(&proba.app);
    if !proba.kezelo.nyiss_nezot(&proba.app, 0) {
        return Err("a 24 MP próbakép nem nyílt meg".to_owned());
    }
    proba.varj("a 24 MP előnézet betöltése", |p| {
        p.kezelo.szerkeszto.borrow().eredeti().is_some()
    })?;

    #[cfg(target_os = "linux")]
    let alap_rss = aktualis_rss_kb().unwrap_or(0);

    let _orzo =
        crate::gyorsnezo_932::bekot(&proba.app, &proba.kezelo.allapot, &proba.kezelo.modell);
    allit(&mut proba, 0.5);
    let g = NavGeometria::szamol(&proba, 1.5, true);
    let rajz_elobb = proba.rajzol();
    assert!(
        navigator_latszik(&rajz_elobb, &g),
        "24 MP-nél a navigátor a háttérdekódolás előtt is megjelenik a felület szálán történő dekódolás nélkül"
    );

    proba.varj("a 24 MP teljes kép dekódolása", |p| {
        let meret = p.app.global::<GyorsNezoAllapot>().get_teljes_kep().size();
        meret.width == 6000 && meret.height == 4000
    })?;
    frissit(&mut proba);

    #[cfg(target_os = "linux")]
    if alap_rss > 0 {
        let csucs_rss = aktualis_rss_kb().unwrap_or(0);
        let novekedes_mb = csucs_rss.saturating_sub(alap_rss) / 1024;
        assert!(
            novekedes_mb < 450,
            "24 MP nagyított nézet memórianövekedése korlátozott marad: {novekedes_mb} MiB"
        );
    }

    // A nézőt bezárva a teljes felbontású puffer felszabadul.
    proba.app.invoke_vissza();
    proba.varj("a teljes puffer elengedése", |p| {
        p.app
            .global::<GyorsNezoAllapot>()
            .get_teljes_kep()
            .size()
            .width
            == 0
    })?;
    if !proba.kezelo.nyiss_nezot(&proba.app, 0) {
        return Err("a 24 MP próbakép újranyitása nem sikerült".to_owned());
    }
    proba.varj("a 24 MP előnézet ismételt betöltése", |p| {
        p.kezelo.szerkeszto.borrow().eredeti().is_some()
    })?;

    // Hibás dekódolás utáni újrapróbálás: hibás fájl nagyításkor elveti a régi éles képet,
    // majd helyreállítva illesztés -> újra nagyítás után újra dekódolódik.
    allit(&mut proba, 1.0);
    proba.varj("400% teljes kép", |p| {
        p.app
            .global::<GyorsNezoAllapot>()
            .get_teljes_kep()
            .size()
            .width
            == 6000
    })?;
    std::fs::write(&ut, b"hibas").map_err(|h| h.to_string())?;
    let mut mappak = proba.kezelo.allapot.borrow().konyvtar_pillanatkep();
    mappak[0].fotok[0].meret = 5;
    mappak[0].fotok[0].mtime_ns = 2;
    proba.kezelo.valtozasok_erkeztek(
        &proba.app,
        pr_scan::Valtozasok {
            modosult_kepek: vec![ut.clone()],
            ..Default::default()
        },
        mappak,
    );
    proba.varj(
        "hibás dekódolásnál a régi éles kép eldobódik",
        |p| {
            p.app
                .global::<GyorsNezoAllapot>()
                .get_teljes_kep()
                .size()
                .width
                == 0
        },
    )?;

    let _ = foto_iras(&ut, &kep, ImageFormat::Png)?;
    allit(&mut proba, 0.0);
    let hatar = Instant::now() + Duration::from_millis(50);
    while Instant::now() < hatar {
        slint::platform::update_timers_and_animations();
        proba.kezelo.utem(&proba.app);
    }
    allit(&mut proba, 0.5);
    proba.varj("helyreállított 24 MP újradekódolása", |p| {
        p.app
            .global::<GyorsNezoAllapot>()
            .get_teljes_kep()
            .size()
            .width
            == 6000
    })?;
    Ok(())
}

/// A PicasaPy `test_a_nagyitas_felirat_a_picasa_displayfont14_beallitasat_tartja` párja: a
/// felirat szövege és 14 képpontos betűje a forrásban rögzített.
#[test]
fn tdd1071_a_nagyitas_felirat_szovege_es_betumerete() {
    let forras = include_str!("../ui/nezo_navigator.slint");
    let szoveg = r#"text: "Nagyítás: " + round(root.nagyitas-szazalek) + "%";"#;
    let elotte = forras.split(szoveg).next().unwrap_or_default();
    assert!(
        elotte.len() < forras.len(),
        "a felirat szövege megváltozott"
    );
    let elem = elotte.rsplit("Text {").next().unwrap_or_default();
    assert!(
        elem.contains("font-size: 14px;"),
        "a betűméret nem 14: {elem}"
    );
}
