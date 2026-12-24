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
        std::thread::sleep(Duration::from_millis(5));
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
    let doboz = crate::nezo_kijelzo::fizikai_doboz(
        p.app.get_nezo_kepterulet_szel(),
        p.app.get_nezo_kepterulet_mag(),
        p.app.window().scale_factor(),
    );
    let elonezet = p
        .kezelo
        .szerkeszto
        .borrow()
        .elonezet()
        .ok_or("nincs renderelendő előnézet")?;
    Ok(elonezet.kepernyo_meret(doboz.0, doboz.1))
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

/// Ugyanannak az előnézetnek a puszta képszámítása, ugyanabban a pillanatban, tehát ugyanakkora terhelés mellett.
fn kontroll_render(p: &Proba, meret: (u32, u32)) -> Result<Duration, String> {
    let (elonezet, lanc) = {
        let szerkeszto = p.kezelo.szerkeszto.borrow();
        (
            szerkeszto.elonezet().ok_or("nincs kontroll-előnézet")?,
            szerkeszto
                .effekt_piszkozat_lanc()
                .ok_or("nincs kontroll-lánc")?,
        )
    };
    let kicsi = elonezet.kepernyo_mereture(meret.0, meret.1);
    let kezdet = Instant::now();
    crate::szerkeszto::render_vagassal(&kicsi.kep, &lanc, None, kicsi.arany)?;
    Ok(kezdet.elapsed())
}

/// A többi próba párhuzamos terhelése a képszámítást is lassítja, ezért a csupasz idő a gépet mérné. A határ a
/// program saját többletére vonatkozik (időzítő, másolás, várakozás) a kontrollhoz képest: terhelés nélkül ez kb.
/// 100 ms, a húzásonkénti kicsinyítésnél kb. 1000 ms volt.
fn huzas_hatarai(nev: &str, huzasok: &[Duration], kontrollok: &[Duration]) -> Result<(), String> {
    let huzas = *huzasok.iter().min().ok_or("nincs húzásmérés")?;
    let kontroll = *kontrollok.iter().min().ok_or("nincs kontrollmérés")?;
    meresi_sor(&format!("{nev} legjobb az öt húzásból"), huzas)?;
    meresi_sor(&format!("{nev} legjobb kontroll"), kontroll)?;
    let tobblet = huzas.saturating_sub(kontroll);
    assert!(
        tobblet <= Duration::from_millis(400),
        "{nev}: a program többlete {} ms, legfeljebb 400 ms lehet",
        tobblet.as_millis()
    );
    Ok(())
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
        // A megnyitás korábbi renderje terhelt gépen a panelnyitás után is befejeződhet.
        assert_eq!(
            render_elkeszult(&p)[panel_elkeszult_alap..]
                .iter()
                .filter(|kesz| kesz.verzio == panel_verzio)
                .count(),
            1,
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
        let teljes_meret = p
            .kezelo
            .szerkeszto
            .borrow()
            .elonezet()
            .ok_or("nincs eredeti előnézet")?
            .kep
            .dimensions();
        let mut slider_idok = Vec::with_capacity(5);
        let mut slider_kontrollok = Vec::with_capacity(5);
        for sorszam in 0..5 {
            let (kezdo_x, cel_x) = if sorszam % 2 == 0 {
                (175.0, 210.0)
            } else {
                (210.0, 175.0)
            };
            let slider_start = LogicalPosition::new(kezdo_x, 187.5);
            let slider_veg = LogicalPosition::new(cel_x, 187.5);
            let slider_render_alap = render_meretek(&p).len();
            let slider_elkeszult_alap = render_elkeszult(&p).len();
            let slider_kezd = Instant::now();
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
            let slider_meretek = render_meretek(&p);
            let slider_meret = slider_meretek
                .get(slider_render_alap)
                .copied()
                .ok_or("a csúszkahúzás nem küldött előnézeti rendert")?;
            assert_eq!(
                slider_meret, elonezeti_meret,
                "húzás közben a képterület méretű előnézet készül"
            );
            assert_eq!(
                slider_meretek.len(),
                slider_render_alap + 1,
                "minden csúszkahúzás egy renderkérést ad"
            );
            let slider_elkeszult = render_elkeszult(&p);
            assert_eq!(
                slider_elkeszult.len(),
                slider_elkeszult_alap + 1,
                "minden csúszkahúzás egy rendert fejez be"
            );
            let befejezett = slider_elkeszult
                .last()
                .ok_or("nem érkezett befejezett render")?;
            assert_eq!(befejezett.verzio, slider_verzio);
            assert_eq!(befejezett.meret, Some(elonezeti_meret));
            assert_eq!(
                p.kezelo
                    .szerkeszto_munkas
                    .as_ref()
                    .ok_or("nincs renderelő munkás")?
                    .render_kicsinyitesek(),
                1,
                "minden csúszkahúzás a panelnyitás kicsinyítését használja"
            );
            meresi_sor(
                &format!("Holga csúszka húzás {}/5", sorszam + 1),
                slider_ido,
            )?;
            slider_idok.push(slider_ido);
            slider_kontrollok.push(kontroll_render(&p, elonezeti_meret)?);

            p.app.window().dispatch_event(WindowEvent::PointerReleased {
                position: slider_veg,
                button: PointerEventButton::Left,
            });
            p.kezelo.utem(&p.app);
            let slider_vegleges = p.kezelo.szerkeszto.borrow().verzio();
            varj_renderre(&mut p, id, slider_vegleges)?;
            assert_eq!(
                render_meretek(&p).last(),
                Some(&teljes_meret),
                "felengedéskor teljes méretű render indul"
            );
        }
        huzas_hatarai("Holga csúszka", &slider_idok, &slider_kontrollok)?;

        p.kattint(192.0, 329.0); // Mégse.
        p.kattint(118.0, 97.0);
        varj_csempekre(&mut p)?;
        p.kattint(139.0, 349.0); // Lágy fókusz.
        varj_hosszu(&mut p, "a Lágy fókusz paraméterpanel megnyitása", |p| {
            p.app
                .global::<crate::EffektAllapot>()
                .get_param_panel_nyitva()
        })?;
        let puck_pontok = [
            (0.5, 0.375),
            (0.375, 0.25),
            (0.25, 0.375),
            (0.375, 0.25),
            (0.25, 0.375),
        ];
        let mut puck_idok = Vec::with_capacity(5);
        let mut puck_kontrollok = Vec::with_capacity(5);
        let mut puck_kiindulo = 0.5;
        for (sorszam, cel_arany) in puck_pontok.into_iter().enumerate() {
            let kezdo = kep_pont(&p, puck_kiindulo, puck_kiindulo)?;
            let cel_pont = kep_pont(&p, cel_arany.0, cel_arany.1)?;
            let puck_pont = LogicalPosition::new(kezdo.0, kezdo.1);
            let puck_veg = LogicalPosition::new(cel_pont.0, cel_pont.1);
            let puck_render_alap = render_meretek(&p).len();
            let puck_elkeszult_alap = render_elkeszult(&p).len();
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
            let puck_render_meretek = render_meretek(&p);
            assert_eq!(
                puck_render_meretek.len(),
                puck_render_alap + 1,
                "az x és y együtt egy renderkérést ad"
            );
            assert_eq!(
                puck_render_meretek.get(puck_render_alap),
                Some(&elonezeti_meret),
                "puckhúzás közben a képterület méretű előnézet készül"
            );
            let puck_elkeszult = render_elkeszult(&p);
            assert_eq!(
                puck_elkeszult.len(),
                puck_elkeszult_alap + 1,
                "a puckhúzás egy rendert fejez be"
            );
            let befejezett = puck_elkeszult
                .last()
                .ok_or("nem érkezett befejezett puck-render")?;
            assert_eq!(befejezett.verzio, puck_verzio);
            assert_eq!(befejezett.meret, Some(elonezeti_meret));
            assert_eq!(
                p.kezelo
                    .szerkeszto_munkas
                    .as_ref()
                    .ok_or("nincs renderelő munkás")?
                    .render_kicsinyitesek(),
                1,
                "minden puckhúzás a panelnyitás kicsinyítését használja"
            );
            meresi_sor(
                &format!("Lágy fókusz puck húzás {}/5", sorszam + 1),
                puck_ido,
            )?;
            puck_idok.push(puck_ido);
            puck_kontrollok.push(kontroll_render(&p, elonezeti_meret)?);

            p.app.window().dispatch_event(WindowEvent::PointerReleased {
                position: puck_veg,
                button: PointerEventButton::Left,
            });
            p.kezelo.utem(&p.app);
            let puck_vegleges = p.kezelo.szerkeszto.borrow().verzio();
            varj_renderre(&mut p, id, puck_vegleges)?;
            assert_eq!(
                render_meretek(&p).last(),
                Some(&teljes_meret),
                "puck felengedéskor teljes méretű render indul"
            );
            puck_kiindulo = cel_arany.0;
        }
        huzas_hatarai("Lágy fókusz puck", &puck_idok, &puck_kontrollok)?;
        Ok(())
    })
    .join()
    .map_err(|_| "a 6000x4000-es egéreseményes próba pánikolt".to_owned())?
}
