//! A csúszka-előnézet a tényleges képterület fizikai méretét használja (#677).

use super::*;
use crate::EffektAllapot;
use slint::Model;

fn render_meretek(p: &Proba) -> Vec<(u32, u32)> {
    p.kezelo
        .szerkeszto_munkas
        .as_ref()
        .map_or_else(Vec::new, SzerkesztoMunkas::render_meretek)
}

fn vart_meret(p: &Proba, scale_factor: f32) -> Result<(u32, u32), String> {
    let doboz = crate::nezo_kijelzo::fizikai_doboz(
        p.app.get_nezo_kepterulet_szel(),
        p.app.get_nezo_kepterulet_mag(),
        scale_factor,
    );
    let elonezet = p
        .kezelo
        .szerkeszto
        .borrow()
        .elonezet()
        .ok_or("nincs betöltött előnézet")?;
    Ok(elonezet.kepernyo_meret(doboz.0, doboz.1))
}

fn huzas_kozbeni_kep(p: &mut Proba, cel_x: f32) -> Result<(u32, u32, image::RgbImage), String> {
    let elotte = render_meretek(p).len();
    let kezdo = LogicalPosition::new(175.0, 187.5);
    let cel = LogicalPosition::new(cel_x, 187.5);
    p.app
        .window()
        .dispatch_event(WindowEvent::PointerMoved { position: kezdo });
    p.app.window().dispatch_event(WindowEvent::PointerPressed {
        position: kezdo,
        button: PointerEventButton::Left,
    });
    p.app
        .window()
        .dispatch_event(WindowEvent::PointerMoved { position: cel });
    p.varj("a húzás közbeni csúszka-előnézet", |p| {
        render_meretek(p).len() > elotte
    })?;
    let meret = render_meretek(p)
        .last()
        .copied()
        .ok_or("nem érkezett előnézeti render")?;
    let (id, verzio) = {
        let szerkeszto = p.kezelo.szerkeszto.borrow();
        (
            szerkeszto.kep_id().ok_or("nincs aktív kép")?,
            szerkeszto.verzio(),
        )
    };
    p.varj("a húzás közbeni kép elkészülése", |p| {
        // lassú gépen a panel nyitóképe még a képernyőn lehet: a mért előnézet kirajzolását várja
        let latszo = p.app.get_nezo_kep().size();
        !p.kezelo.szerkeszto.borrow().eredmeny_ervenyes(id, verzio)
            && (latszo.width, latszo.height) == (meret.0, meret.1)
    })?;
    let puffer = p
        .app
        .get_nezo_kep()
        .to_rgb8()
        .ok_or("nincs kirajzolt előnézeti kép")?;
    let puffer_szel = puffer.size().width;
    let puffer_mag = puffer.size().height;
    let pixelek = puffer.as_slice();
    let kep = image::RgbImage::from_fn(puffer_szel, puffer_mag, |x, y| {
        let pixel = pixelek[(y * puffer_szel + x) as usize];
        Rgb([pixel.r, pixel.g, pixel.b])
    });
    p.app.window().dispatch_event(WindowEvent::PointerReleased {
        position: cel,
        button: PointerEventButton::Left,
    });
    p.kezelo.utem(&p.app);
    Ok((meret.0, meret.1, kep))
}

fn felulethuseg_sor(p: &Proba, scale_factor: f32, kep: &image::RgbImage) -> Result<(), String> {
    let arany = if scale_factor == 1.0 { "1x" } else { "2x" };
    let rust_ut = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../.tmp/677-param-preview")
        .join(format!("picarust-{arany}.png"));
    if let Some(mappa) = rust_ut.parent() {
        std::fs::create_dir_all(mappa).map_err(|hiba| hiba.to_string())?;
    }
    kep.save(&rust_ut).map_err(|hiba| hiba.to_string())?;
    let picasapy_ut = crate::kepernyokep::picasapy_referencia_fajl(&format!(
        "picasapy-effekt-param-677/holga-{arany}.png"
    ))?;
    let elteres = crate::kepernyokep::png_osszevetese(&rust_ut, &picasapy_ut, 64)?;
    let doboz = crate::nezo_kijelzo::fizikai_doboz(
        p.app.get_nezo_kepterulet_szel(),
        p.app.get_nezo_kepterulet_mag(),
        scale_factor,
    );
    let x = (294.0 * scale_factor).round() as u32 + (doboz.0 - kep.width()) / 2;
    let y = (89.0 * scale_factor).round() as u32 + (doboz.1 - kep.height()) / 2;
    let sor = format!(
        "FELULETHUSEG: effekt-param-elonezet-{arany} terulet={x},{y},{}x{} kuszob=64 eltero={}/{}\n",
        kep.width(),
        kep.height(),
        elteres.eltero_pixel,
        elteres.osszes_pixel
    );
    std::io::Write::write_all(&mut std::io::stdout(), sor.as_bytes())
        .map_err(|hiba| hiba.to_string())?;
    assert!(
        elteres.eltero_pixel as f64 / elteres.osszes_pixel as f64 <= 0.05,
        "a {arany}-os effekt-előnézet több mint 5%-ban tér el a PicasaPy-tól"
    );
    Ok(())
}

fn csuszka_elonezet_merese(
    scale_factor: f32,
    szel: u32,
    mag: u32,
    slider_x: f32,
    merjen_felulethuseget: bool,
) -> Result<(), String> {
    let minta =
        crate::kepernyokep::picasapy_referencia_fajl("picasapy-effekt-param-677/minta.jpg")?;
    let alap = crate::kepernyokep::racs_tesztek::TesztMappa::uj("677-param-kepterulet")?;
    let album = alap.0.join("album");
    std::fs::create_dir_all(&album).map_err(|hiba| hiba.to_string())?;
    let foto_ut = album.join("kep.jpg");
    std::fs::copy(minta, &foto_ut).map_err(|hiba| hiba.to_string())?;
    let foto = Foto {
        meret: std::fs::metadata(&foto_ut)
            .map_err(|hiba| hiba.to_string())?
            .len(),
        ut: foto_ut,
        mtime_ns: 1,
    };

    let mut p = Proba::uj(&album, &[foto])?;
    p.ablak
        .dispatch_event(WindowEvent::ScaleFactorChanged { scale_factor });
    p.ablak.set_size(PhysicalSize::new(szel, mag));
    assert_eq!(p.app.window().scale_factor(), scale_factor);
    p.kezelo.nyiss_nezot(&p.app, 0);
    p.varj("a kép betöltése", |p| {
        p.app.get_szerkeszto_allapot().szerkesztheto
    })?;
    p.kattint(164.0, 97.0);
    p.varj("az effektcsempék betöltése", |p| {
        let csempek = p.app.global::<EffektAllapot>().get_csempek();
        csempek.row_count() == 12
            && csempek.iter().all(|adat| {
                adat.kep.size().width > 0 && (!adat.van_shift || adat.shift_kep.size().width > 0)
            })
    })?;
    p.kattint(227.0, 165.0);
    p.varj("a Holga paraméterpanel megnyitása", |p| {
        p.app.global::<EffektAllapot>().get_param_panel_nyitva()
    })?;

    let (kapott_szel, kapott_mag, kep) = huzas_kozbeni_kep(&mut p, slider_x)?;
    let vart = vart_meret(&p, scale_factor)?;
    assert_eq!(
        (kapott_szel, kapott_mag),
        vart,
        "a {scale_factor}x-os csúszka-előnézet a tényleges képterület fizikai méretét használja"
    );
    if merjen_felulethuseget {
        felulethuseg_sor(&p, scale_factor, &kep)?;
    }
    Ok(())
}

#[test]
fn tdd677_a_csuszka_elonezete_az_1x_es_2x_kepterulet_fizikai_meretet_hasznalja(
) -> Result<(), String> {
    for (scale_factor, szel, mag, slider_x, merjen_felulethuseget) in [
        (1.0, 1000, 675, 192.5, false),
        (1.0, 1000, 680, 192.5, true),
        (1.0, 1000, 685, 192.5, false),
        (2.0, 2000, 1355, 210.0, false),
        (2.0, 2000, 1360, 210.0, true),
        (2.0, 2000, 1365, 210.0, false),
    ] {
        std::thread::spawn(move || {
            csuszka_elonezet_merese(scale_factor, szel, mag, slider_x, merjen_felulethuseget)
        })
        .join()
        .map_err(|_| "a #677-es előnézetpróba összeomlott".to_owned())??;
    }
    Ok(())
}
