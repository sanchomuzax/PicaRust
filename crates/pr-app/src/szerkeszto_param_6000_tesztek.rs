//! Nagy JPEG-en végzett effektcsúszka- és fókuszpont-húzási késleltetésmérés (#550).

use super::*;
use std::io::Write;
use std::time::{Duration, Instant};
use slint::Model;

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
                    adat.kep.size().width > 0 && (!adat.van_shift || adat.shift_kep.size().width > 0)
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
        p.kezelo.utem(&p.app);
        if !p.kezelo.szerkeszto.borrow().eredmeny_ervenyes(id, verzio) {
            let _ = p.rajzol();
            return Ok(kezdet.elapsed());
        }
        if Instant::now() >= hatarido {
            return Err(format!("időtúllépés: a {verzio}. nagy képes render nem érkezett meg"));
        }
        std::thread::sleep(Duration::from_millis(20));
    }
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
    let skala = (nezoterulet_szel / kep.kep.width() as f32)
        .min(nezoterulet_mag / kep.kep.height() as f32);
    let rajz_szel = kep.kep.width() as f32 * skala;
    let rajz_mag = kep.kep.height() as f32 * skala;
    Ok((
        nezoterulet_x + (nezoterulet_szel - rajz_szel) / 2.0 + nx * rajz_szel,
        nezoterulet_y + (nezoterulet_mag - rajz_mag) / 2.0 + ny * rajz_mag,
    ))
}

fn meresi_sor(nev: &str, ido: Duration) -> Result<(), String> {
    let sor = format!("HURASI_KESLELTETES: 6000x4000 JPEG, {nev}, {} ms\n", ido.as_millis());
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
        p.kattint(227.0, 165.0); // Holga.
        varj_hosszu(&mut p, "a Holga paraméterpanel megnyitása", |p| {
            p.app.global::<crate::EffektAllapot>().get_param_panel_nyitva()
        })?;
        let panel_verzio = p.kezelo.szerkeszto.borrow().verzio();
        let id = p.kezelo.szerkeszto.borrow().kep_id().ok_or("nincs aktív kép")?;
        let slider_kezd = Instant::now();
        p.huz(175.0, 187.5, 210.0, 187.5);
        let slider_verzio = p.kezelo.szerkeszto.borrow().verzio();
        assert!(slider_verzio > panel_verzio, "a csúszkahúzás renderkérést ad");
        varj_renderre(&mut p, id, slider_verzio)?;
        let slider_ido = slider_kezd.elapsed();
        meresi_sor("Holga csúszka egéresemény", slider_ido)?;

        p.kattint(192.0, 329.0); // Mégse.
        p.kattint(118.0, 97.0);
        varj_csempekre(&mut p)?;
        p.kattint(139.0, 349.0); // Lágy fókusz.
        varj_hosszu(&mut p, "a Lágy fókusz paraméterpanel megnyitása", |p| {
            p.app.global::<crate::EffektAllapot>().get_param_panel_nyitva()
        })?;
        let (puck_x, puck_y) = kep_pont(&p, 0.5, 0.5)?;
        let (cel_x, cel_y) = kep_pont(&p, 0.375, 0.375)?;
        let puck_verzio_elotte = p.kezelo.szerkeszto.borrow().verzio();
        let puck_kezd = Instant::now();
        p.huz(puck_x, puck_y, cel_x, cel_y);
        let puck_verzio = p.kezelo.szerkeszto.borrow().verzio();
        // A PointerPressed a kezdőpontot, a PointerMoved az új koordinátapárt küldi;
        // mindkét egéresemény pontosan egy renderkérést ad.
        assert_eq!(puck_verzio, puck_verzio_elotte + 2, "a lenyomás és a mozgatás egy-egy renderkérést ad");
        varj_renderre(&mut p, id, puck_verzio)?;
        meresi_sor("Lágy fókusz puck egéresemény és render", puck_kezd.elapsed())?;
        Ok(())
    })
    .join()
    .map_err(|_| "a 6000x4000-es egéreseményes próba pánikolt".to_owned())?
}
