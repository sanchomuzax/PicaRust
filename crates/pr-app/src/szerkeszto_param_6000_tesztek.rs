//! Nagy JPEG-en végzett effektcsúszka- és fókuszpont-húzási késleltetésmérés (#550).

use super::*;
use slint::Model;
use std::io::Write;
use std::time::{Duration, Instant};

fn varj_hosszu(p: &mut Proba, hiba: &str, kesz: impl Fn(&Proba) -> bool) -> Result<(), String> {
    let hatarido = Instant::now() + Duration::from_secs(180);
    loop {
        slint::platform::update_timers_and_animations();
        p.kezelo.utem(&p.app);
        let _ = p.rajzol();
        if kesz(p) {
            return Ok(());
        }
        if Instant::now() >= hatarido {
            return Err(format!("időtúllépés: {hiba}"));
        }
        std::thread::sleep(Duration::from_millis(50));
    }
}

fn varj_csempekre(p: &mut Proba) -> Result<(), String> {
    let hatarido = Instant::now() + Duration::from_secs(180);
    loop {
        p.kezelo.utem(&p.app);
        let kesz = {
            let csempek = p.app.global::<crate::EffektAllapot>().get_csempek();
            csempek.row_count() == 12
                && csempek.iter().all(|adat| {
                    adat.kep.size().width > 0
                        && (!adat.van_shift || adat.shift_kep.size().width > 0)
                })
        };
        if kesz {
            return Ok(());
        }
        if Instant::now() >= hatarido {
            return Err("időtúllépés: a nagy kép effektcsempéi nem készültek el".to_owned());
        }
        std::thread::sleep(Duration::from_millis(50));
    }
}

fn varj_renderre(p: &mut Proba, id: usize, verzio: u64) -> Result<Duration, String> {
    let kezdet = Instant::now();
    let hatarido = kezdet + Duration::from_secs(180);
    loop {
        slint::platform::update_timers_and_animations();
        p.kezelo.utem(&p.app);
        if !p.kezelo.szerkeszto.borrow().eredmeny_ervenyes(id, verzio) {
            return Ok(kezdet.elapsed());
        }
        if Instant::now() >= hatarido {
            return Err(format!(
                "időtúllépés: a {verzio}. nagy képes render nem érkezett meg"
            ));
        }
        std::thread::sleep(Duration::from_millis(20));
    }
}

fn render_meretek(p: &Proba) -> Vec<(u32, u32)> {
    p.kezelo
        .szerkeszto_munkas
        .as_ref()
        .map_or_else(Vec::new, SzerkesztoMunkas::render_meretek)
}

fn render_elkeszult(p: &Proba) -> Vec<crate::szerkeszto_munkas::RenderBefejezve> {
    p.kezelo
        .szerkeszto_munkas
        .as_ref()
        .map_or_else(Vec::new, SzerkesztoMunkas::render_elkeszult)
}

fn kepterulet_meret(p: &Proba) -> Result<(u32, u32), String> {
    let ablak = p
        .app
        .window()
        .size()
        .to_logical(p.app.window().scale_factor());
    let elonezet = p
        .kezelo
        .szerkeszto
        .borrow()
        .elonezet()
        .ok_or("nincs renderelendő előnézet")?;
    Ok(elonezet.kepernyo_meret(
        (ablak.width - 280.0).max(1.0) as u32,
        (ablak.height - 46.0).max(1.0) as u32,
    ))
}

fn kep_pont(p: &Proba, nx: f32, ny: f32) -> Result<(f32, f32), String> {
    let meret = p.app.window().size();
    let kep = p
        .kezelo
        .szerkeszto
        .borrow()
        .elonezet()
        .ok_or("nincs betöltött nagy kép")?;
    let nezoterulet_x = 280.0;
    let nezoterulet_y = 75.0;
    let nezoterulet_szel = meret.width as f32 - nezoterulet_x;
    let nezoterulet_mag = meret.height as f32 - 180.0;
    let skala =
        (nezoterulet_szel / kep.kep.width() as f32).min(nezoterulet_mag / kep.kep.height() as f32);
    let rajz_szel = kep.kep.width() as f32 * skala;
    let rajz_mag = kep.kep.height() as f32 * skala;
    Ok((
        nezoterulet_x + (nezoterulet_szel - rajz_szel) / 2.0 + nx * rajz_szel,
        nezoterulet_y + (nezoterulet_mag - rajz_mag) / 2.0 + ny * rajz_mag,
    ))
}

fn meresi_sor(nev: &str, ido: Duration) -> Result<(), String> {
    let sor = format!(
        "HURASI_KESLELTETES: 6000x4000 JPEG, {nev}, {} ms\n",
        ido.as_millis()
    );
    std::io::stdout()
        .write_all(sor.as_bytes())
        .map_err(|hiba| hiba.to_string())
}

#[test]
fn tdd550_6000x4000_jpegen_merve_a_csuszka_es_puck_huzasi_kesleltetes() -> Result<(), String> {
    let alap = crate::kepernyokep::racs_tesztek::TesztMappa::uj("550-param-6000x4000")?;
    let album = alap.0.join("album");
    let minta = RgbImage::from_fn(6000, 4000, |x, y| {
        Rgb([
            ((x / 24 + y / 12) % 220 + 20) as u8,
            ((y / 16 * 3 + x / 60) % 200 + 30) as u8,
            ((x / 15 + y / 40) % 180 + 40) as u8,
        ])
    });
    let foto = foto_iras(&album.join("nagy.jpg"), &minta, ImageFormat::Jpeg)?;
    drop(minta);

    std::thread::spawn(move || -> Result<(), String> {
        let mut p = Proba::uj(&album, &[foto])?;
        p.kezelo.nyiss_nezot(&p.app, 0);
        varj_hosszu(&mut p, "a 6000x4000 JPEG betöltése", |p| {
            p.app.get_szerkeszto_allapot().szerkesztheto
        })?;

        p.kattint(164.0, 97.0);
        varj_csempekre(&mut p)?;
        let panel_render_alap = render_meretek(&p).len();
        let panel_elkeszult_alap = render_elkeszult(&p).len();
        p.kattint(227.0, 165.0); // Holga.
        varj_hosszu(&mut p, "a Holga paraméterpanel megnyitása", |p| {
            p.app
                .global::<crate::EffektAllapot>()
                .get_param_panel_nyitva()
        })?;
        let panel_render = render_meretek(&p)
            .get(panel_render_alap)
            .copied()
            .ok_or("a Holga-panel nyitása nem indított előnézeti rendert")?;
        let panel_elonezeti_meret = kepterulet_meret(&p)?;
        assert_eq!(
            panel_render, panel_elonezeti_meret,
            "a panelnyitás a képterület méretű előnézetet használja"
        );
        let panel_verzio = p.kezelo.szerkeszto.borrow().verzio();
        let id = p
            .kezelo
            .szerkeszto
            .borrow()
            .kep_id()
            .ok_or("nincs aktív kép")?;
        varj_renderre(&mut p, id, panel_verzio)?;
        assert_eq!(
            render_meretek(&p).len(),
            panel_render_alap + 1,
            "a panelnyitás egy renderkérést indít"
        );
        assert_eq!(
            render_elkeszult(&p).len(),
            panel_elkeszult_alap + 1,
            "a panelnyitás egy rendert fejez be"
        );
        let panel_befejezett = render_elkeszult(&p);
        let panel_befejezett = panel_befejezett
            .last()
            .ok_or("nem érkezett befejezett panel-render")?;
        assert_eq!(panel_befejezett.verzio, panel_verzio);
        assert_eq!(panel_befejezett.meret, Some(panel_elonezeti_meret));
        assert_eq!(
            p.kezelo
                .szerkeszto_munkas
                .as_ref()
                .ok_or("nincs renderelő munkás")?
                .render_kicsinyitesek(),
            1,
            "a panel első képernyőméretű renderje elkészíti az egyszer használható kicsinyítést"
        );
        let elonezeti_meret = kepterulet_meret(&p)?;
        let slider_render_alap = p
            .kezelo
            .szerkeszto_munkas
            .as_ref()
            .ok_or("nincs renderelő munkás")?
            .render_meretek()
            .len();
        let slider_elkeszult_alap = render_elkeszult(&p).len();
        let slider_kezd = Instant::now();
        let slider_start = LogicalPosition::new(175.0, 187.5);
        let slider_veg = LogicalPosition::new(210.0, 187.5);
        p.app.window().dispatch_event(WindowEvent::PointerMoved {
            position: slider_start,
        });
        p.app.window().dispatch_event(WindowEvent::PointerPressed {
            position: slider_start,
            button: PointerEventButton::Left,
        });
        p.app.window().dispatch_event(WindowEvent::PointerMoved {
            position: slider_veg,
        });
        p.kezelo.utem(&p.app);
        let slider_verzio = p.kezelo.szerkeszto.borrow().verzio();
        assert!(
            slider_verzio > panel_verzio,
            "a csúszkahúzás renderkérést ad"
        );
        varj_renderre(&mut p, id, slider_verzio)?;
        let slider_ido = slider_kezd.elapsed();
        let slider_meret = p
            .kezelo
            .szerkeszto_munkas
            .as_ref()
            .ok_or("nincs renderelő munkás")?
            .render_meretek()
            .get(slider_render_alap)
            .copied()
            .ok_or("a csúszkahúzás nem küldött előnézeti rendert")?;
        assert_eq!(
            slider_meret, elonezeti_meret,
            "húzás közben a képterület méretű előnézet készül"
        );
        assert_eq!(
            render_meretek(&p).len(),
            slider_render_alap + 1,
            "a csúszkahúzás egy renderkérést ad"
        );
        assert_eq!(
            render_elkeszult(&p).len(),
            slider_elkeszult_alap + 1,
            "a csúszkahúzás egy rendert fejez be"
        );
        let elkeszult = render_elkeszult(&p);
        let befejezett = elkeszult.last().ok_or("nem érkezett befejezett render")?;
        assert_eq!(befejezett.verzio, slider_verzio);
        assert_eq!(befejezett.meret, Some(elonezeti_meret));
        assert_eq!(
            p.kezelo
                .szerkeszto_munkas
                .as_ref()
                .ok_or("nincs renderelő munkás")?
                .render_kicsinyitesek(),
            1,
            "az első csúszkahúzás újrahasználja a panelnyitás kicsinyítését"
        );
        meresi_sor("Holga csúszka egéresemény", slider_ido)?;
        assert!(
            slider_ido <= Duration::from_millis(300),
            "a csúszka-előnézet {} ms ({}x{}), legfeljebb 300 ms lehet",
            slider_ido.as_millis(),
            slider_meret.0,
            slider_meret.1
        );
        p.app.window().dispatch_event(WindowEvent::PointerReleased {
            position: slider_veg,
            button: PointerEventButton::Left,
        });
        p.kezelo.utem(&p.app);
        let slider_vegleges = p.kezelo.szerkeszto.borrow().verzio();
        varj_renderre(&mut p, id, slider_vegleges)?;
        let teljes_meret = p
            .kezelo
            .szerkeszto
            .borrow()
            .elonezet()
            .ok_or("nincs eredeti előnézet")?
            .kep
            .dimensions();
        let render_meretek = p
            .kezelo
            .szerkeszto_munkas
            .as_ref()
            .ok_or("nincs renderelő munkás")?
            .render_meretek();
        assert_eq!(
            render_meretek.last(),
            Some(&teljes_meret),
            "felengedéskor teljes méretű render indul"
        );

        let slider2_kezd = LogicalPosition::new(175.0, 187.5);
        let slider2_veg = LogicalPosition::new(210.0, 187.5);
        p.app.window().dispatch_event(WindowEvent::PointerMoved {
            position: slider2_kezd,
        });
        p.app.window().dispatch_event(WindowEvent::PointerPressed {
            position: slider2_kezd,
            button: PointerEventButton::Left,
        });
        p.app
            .window()
            .dispatch_event(WindowEvent::PointerMoved { position: slider2_veg });
        p.kezelo.utem(&p.app);
        let slider2_verzio = p.kezelo.szerkeszto.borrow().verzio();
        let slider2_kezdete = Instant::now();
        varj_renderre(&mut p, id, slider2_verzio)?;
        let slider2_ido = slider2_kezdete.elapsed();
        meresi_sor("Holga második csúszkahúzás", slider2_ido)?;
        assert!(
            slider2_ido <= Duration::from_millis(300),
            "a második csúszka-előnézet {} ms, legfeljebb 300 ms lehet",
            slider2_ido.as_millis()
        );
        assert_eq!(
            p.kezelo
                .szerkeszto_munkas
                .as_ref()
                .ok_or("nincs renderelő munkás")?
                .render_kicsinyitesek(),
            1,
            "a második csúszkahúzás is újrahasználja a képernyőméretű forrást"
        );
        p.app.window().dispatch_event(WindowEvent::PointerReleased {
            position: slider2_veg,
            button: PointerEventButton::Left,
        });
        p.kezelo.utem(&p.app);
        let slider2_vegleges = p.kezelo.szerkeszto.borrow().verzio();
        varj_renderre(&mut p, id, slider2_vegleges)?;

        p.kattint(192.0, 329.0); // Mégse.
        p.kattint(118.0, 97.0);
        varj_csempekre(&mut p)?;
        p.kattint(139.0, 349.0); // Lágy fókusz.
        varj_hosszu(&mut p, "a Lágy fókusz paraméterpanel megnyitása", |p| {
            p.app
                .global::<crate::EffektAllapot>()
                .get_param_panel_nyitva()
        })?;
        let (puck_x, puck_y) = kep_pont(&p, 0.5, 0.5)?;
        let (cel_x, cel_y) = kep_pont(&p, 0.375, 0.375)?;
        let puck_render_alap = p
            .kezelo
            .szerkeszto_munkas
            .as_ref()
            .ok_or("nincs renderelő munkás")?
            .render_meretek()
            .len();
        let puck_elkeszult_alap = render_elkeszult(&p).len();
        let puck_pont = LogicalPosition::new(puck_x, puck_y);
        let puck_veg = LogicalPosition::new(cel_x, cel_y);
        let puck_kezd = Instant::now();
        p.app.window().dispatch_event(WindowEvent::PointerMoved {
            position: puck_pont,
        });
        p.app.window().dispatch_event(WindowEvent::PointerPressed {
            position: puck_pont,
            button: PointerEventButton::Left,
        });
        p.app
            .window()
            .dispatch_event(WindowEvent::PointerMoved { position: puck_veg });
        p.kezelo.utem(&p.app);
        let puck_verzio = p.kezelo.szerkeszto.borrow().verzio();
        varj_renderre(&mut p, id, puck_verzio)?;
        let puck_ido = puck_kezd.elapsed();
        meresi_sor("Lágy fókusz puck egéresemény", puck_ido)?;
        assert!(
            puck_ido <= Duration::from_millis(300),
            "a puck előnézete {} ms, legfeljebb 300 ms lehet",
            puck_ido.as_millis()
        );
        let puck_render_meretek = p
            .kezelo
            .szerkeszto_munkas
            .as_ref()
            .ok_or("nincs renderelő munkás")?
            .render_meretek();
        assert_eq!(
            puck_render_meretek.len(),
            puck_render_alap + 1,
            "az x és y együtt egy renderkérést ad"
        );
        assert_eq!(
            render_elkeszult(&p).len(),
            puck_elkeszult_alap + 1,
            "a puckhúzás egy rendert fejez be"
        );
        p.app.window().dispatch_event(WindowEvent::PointerReleased {
            position: puck_veg,
            button: PointerEventButton::Left,
        });
        p.kezelo.utem(&p.app);
        let puck_vegleges = p.kezelo.szerkeszto.borrow().verzio();
        varj_renderre(&mut p, id, puck_vegleges)?;
        let puck_render_meretek = p
            .kezelo
            .szerkeszto_munkas
            .as_ref()
            .ok_or("nincs renderelő munkás")?
            .render_meretek();
        assert_eq!(
            puck_render_meretek.last(),
            Some(&teljes_meret),
            "puck felengedéskor teljes méretű render indul"
        );
        Ok(())
    })
    .join()
    .map_err(|_| "a 6000x4000-es egéreseményes próba pánikolt".to_owned())?
}
