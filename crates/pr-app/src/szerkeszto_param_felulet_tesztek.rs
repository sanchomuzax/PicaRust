//! A paraméteres effektpanel valós egéreseményes és képpontos próbái (#550).

use super::*;
use slint::Model;
use std::io::{Cursor, Write};
use crate::EffektAllapot;

fn csempek_keszek(p: &Proba) -> bool {
    let csempek = p.app.global::<EffektAllapot>().get_csempek();
    csempek.row_count() == 12
        && csempek
            .iter()
            .all(|adat| adat.kep.size().width > 0 && (!adat.van_shift || adat.shift_kep.size().width > 0))
}

fn csempe_kozep(sorszam: u32) -> (f32, f32) {
    (
        51.0 + (sorszam % 3) as f32 * 88.0,
        165.0 + (sorszam / 3) as f32 * 92.0,
    )
}

fn varj_csempekepekre(p: &mut Proba) -> Result<(), String> {
    let hatarido = Instant::now() + Duration::from_secs(180);
    while Instant::now() < hatarido {
        slint::platform::update_timers_and_animations();
        p.kezelo.utem(&p.app);
        let _ = p.rajzol();
        if csempek_keszek(p) {
            return Ok(());
        }
        std::thread::sleep(Duration::from_millis(100));
    }
    Err("a paraméterpanel csempe-előnézetei nem készültek el".to_owned())
}

fn kimeneti_pont(kep: &RgbImage, x: u32, y: u32) -> [u8; 3] {
    kep.get_pixel(x, y).0
}

fn puffer_egyezik(actual: &slint::SharedPixelBuffer<Rgb8Pixel>, vart: &RgbImage) -> bool {
    actual.as_slice().len() == vart.as_raw().len() / 3
        && actual
            .as_slice()
            .iter()
            .zip(vart.pixels())
            .all(|(tenyleges, elvart)| {
                tenyleges.r == elvart[0]
                    && tenyleges.g == elvart[1]
                    && tenyleges.b == elvart[2]
            })
}

fn param_ertekek(p: &Proba) -> Vec<f64> {
    p.kezelo
        .szerkeszto
        .borrow()
        .effekt_piszkozat_parameterei()
        .into_iter()
        .map(|adat| adat.szam)
        .collect()
}

fn valos_huzas_inditasa(p: &mut Proba, kezdet: (f32, f32), cel: (f32, f32)) {
    let ablak = p.app.window();
    let eleje = LogicalPosition::new(kezdet.0, kezdet.1);
    let vege = LogicalPosition::new(cel.0, cel.1);
    ablak.dispatch_event(WindowEvent::PointerMoved { position: eleje });
    ablak.dispatch_event(WindowEvent::PointerPressed {
        position: eleje,
        button: PointerEventButton::Left,
    });
    ablak.dispatch_event(WindowEvent::PointerMoved { position: vege });
    p.kezelo.utem(&p.app);
}

fn valos_huzas_felengedese(p: &mut Proba, x: f32, y: f32) {
    p.app.window().dispatch_event(WindowEvent::PointerReleased {
        position: LogicalPosition::new(x, y),
        button: PointerEventButton::Left,
    });
    p.kezelo.utem(&p.app);
}

fn gombsor_kozepe(ablakmagassag: u32) -> f32 {
    // A NezoSzerkeszto és a PhotoViewerEditorPanel méreteiből, valamint az
    // effektfül undo-sorának tényleges y-korlátjából származtatott gombközép.
    let panelmagassag = ablakmagassag as f32 - 180.0;
    let undo_y = (panelmagassag - 36.0).min(419.0);
    let parammagassag = (panelmagassag - 70.0).min(undo_y - 35.0).max(0.0);
    90.0 + parammagassag
}

fn felulethuseg_sor(
    nev: &str,
    x: u32,
    y: u32,
    rust: &RgbImage,
    picasapy: &RgbImage,
) -> Result<(), String> {
    let pr = image::imageops::crop_imm(rust, x, y, picasapy.width(), picasapy.height()).to_image();
    let meres = crate::kepernyokep::kepek_osszevetese(&pr, picasapy, 64)?;
    let sor = format!(
        "FELULETHUSEG: {nev} terulet={x},{y},{}x{} kuszob=64 eltero={}/{}\n",
        picasapy.width(), picasapy.height(), meres.eltero_pixel, meres.osszes_pixel
    );
    std::io::stdout()
        .write_all(sor.as_bytes())
        .map_err(|hiba| hiba.to_string())?;
    if meres.eltero_arany() >= 0.05 {
        return Err(format!(
            "a(z) {nev} felülethűsége {:.2}%, legfeljebb 5% lehet",
            meres.eltero_arany() * 100.0
        ));
    }
    Ok(())
}

fn kiadas_kep(kep: RgbImage, nev: &str) -> Result<(), String> {
    let mut adat = Vec::new();
    image::DynamicImage::ImageRgb8(kep)
        .write_to(&mut Cursor::new(&mut adat), ImageFormat::Png)
        .map_err(|hiba| hiba.to_string())?;
    for (sorszam, darab) in adat.chunks(2_000).enumerate() {
        let mut sor = format!("KIADASKEP {nev} {sorszam} ");
        for bajt in darab {
            use std::fmt::Write as FmtWrite;
            write!(&mut sor, "{bajt:02x}").map_err(|hiba| hiba.to_string())?;
        }
        sor.push('\n');
        std::io::stdout()
            .write_all(sor.as_bytes())
            .map_err(|hiba| hiba.to_string())?;
    }
    Ok(())
}

#[test]
fn tdd550_parampanel_elonezet_alkalmazas_megse_fokusz_es_ujranyitas() -> Result<(), String> {
    let minta = crate::kepernyokep::picasapy_referencia_fajl(
        "picasapy-effekt-param/minta.jpg",
    )?;
    let alap = crate::kepernyokep::racs_tesztek::TesztMappa::uj("550-param-panel")?;
    let album = alap.0.join("album");
    std::fs::create_dir_all(&album).map_err(|hiba| hiba.to_string())?;
    let elso_ut = album.join("kep-0.jpg");
    let masodik_ut = album.join("kep-1.jpg");
    std::fs::copy(&minta, &elso_ut).map_err(|hiba| hiba.to_string())?;
    std::fs::copy(&minta, &masodik_ut).map_err(|hiba| hiba.to_string())?;
    let foto = |ut: std::path::PathBuf| -> Result<Foto, String> {
        let meret = std::fs::metadata(&ut).map_err(|hiba| hiba.to_string())?.len();
        Ok(Foto { ut, meret, mtime_ns: 1 })
    };
    let kepek = vec![foto(elso_ut.clone())?, foto(masodik_ut)?];
    let kep = image::open(&minta).map_err(|hiba| hiba.to_string())?.into_rgb8();
    let alap_kep = pr_render::alkalmaz("", &kep).map_err(|hiba| hiba.to_string())?;

    std::thread::spawn(move || -> Result<(), String> {
        let mut p = Proba::uj(&album, &kepek)?;
        p.kezelo.nyiss_nezot(&p.app, 0);
        p.varj("az első kép betöltése", |p| p.app.get_szerkeszto_allapot().szerkesztheto)?;
        p.kattint(164.0, 97.0);
        varj_csempekepekre(&mut p)?;
        let holga_pont = csempe_kozep(2);
        p.kattint(holga_pont.0, holga_pont.1);
        p.varj("a Holga-szerű paraméterpanel", |p| {
            p.app.global::<EffektAllapot>().get_param_panel_nyitva()
        })?;
        assert_eq!(param_ertekek(&p), [70.0, 30.0, 0.0]);

        let rust_kep = p.rajzol();
        let py_kep = image::open(crate::kepernyokep::picasapy_referencia_fajl(
            "picasapy-effekt-param/holga.png",
        )?)
        .map_err(|hiba| hiba.to_string())?
        .into_rgb8();
        let py_panel = image::imageops::crop_imm(&py_kep, 0, 110, 280, 384).to_image();
        felulethuseg_sor("effekt-param-holga", 0, 110, &rust_kep, &py_panel)?;
        kiadas_kep(rust_kep.clone(), "550-effekt-param-holga")?;

        // A csúszka valódi, lenyomva maradó egérhúzása alatt megvárja az új képet.
        valos_huzas_inditasa(&mut p, (153.0, 170.0), (182.0, 170.0));
        assert!((param_ertekek(&p)[0] - 90.0).abs() < 0.01);
        let elonezeti_lanc = "Holga=1,90.000000,30.000000,0.000000;";
        let vart_elonezet = pr_render::alkalmaz(elonezeti_lanc, &kep)
            .map_err(|hiba| hiba.to_string())?;
        p.varj("a húzott csúszka élő előnézete", |p| {
            p.app
                .get_nezo_kep()
                .to_rgb8()
                .is_some_and(|actual| puffer_egyezik(&actual, &vart_elonezet))
        })?;
        assert_ne!(kimeneti_pont(&vart_elonezet, 8, 8), kimeneti_pont(&alap_kep, 8, 8));
        valos_huzas_felengedese(&mut p, 182.0, 170.0);

        // A Mégse gomb visszaállítja a megnyitás előtti láncot és képet.
        let gomb_y = gombsor_kozepe(680);
        p.kattint(192.0, gomb_y);
        assert!(!p.app.global::<EffektAllapot>().get_param_panel_nyitva());
        assert_eq!(p.kezelo.szerkeszto.borrow().lanc(), "");
        p.varj("a Mégse utáni kép visszaáll", |p| {
            p.app
                .get_nezo_kep()
                .to_rgb8()
                .is_some_and(|actual| puffer_egyezik(&actual, &alap_kep))
        })?;

        // Ismét megnyitja, ugyanazt az értéket húzza be, majd az Alkalmaz rögzíti.
        p.kattint(holga_pont.0, holga_pont.1);
        p.varj("a második paraméterpanel", |p| {
            p.app.global::<EffektAllapot>().get_param_panel_nyitva()
        })?;
        valos_huzas_inditasa(&mut p, (153.0, 170.0), (182.0, 170.0));
        p.varj("a második csúszka-előnézet", |p| {
            p.app
                .get_nezo_kep()
                .to_rgb8()
                .is_some_and(|actual| puffer_egyezik(&actual, &vart_elonezet))
        })?;
        valos_huzas_felengedese(&mut p, 182.0, 170.0);
        p.kattint(88.0, gomb_y);
        p.varj("az Alkalmaz menti a Holga-paramétereket", |_| {
            std::fs::read_to_string(album.join(".picasa.ini")).is_ok_and(|szoveg| {
                szoveg.contains("filters=Holga=1,90.000000,30.000000,0.000000;")
            })
        })?;
        assert_eq!(
            p.kezelo.szerkeszto.borrow().lanc(),
            elonezeti_lanc,
            "az Alkalmaz egyetlen effektet rögzít"
        );

        // Kattintással bezár, majd valódi dupla kattintással újranyitja ugyanazt a fotót.
        p.kattint(67.0, 52.0);
        assert!(!p.app.get_nezo_nyitva());
        let racs_szel = 1000.0 - 278.0;
        let cella_szel = crate::elrendezes::cella_kiosztott_szelesseg(racs_szel, 144.0);
        p.dupla_kattint(272.0 + cella_szel / 2.0, 90.0 + 135.0 + 9.0 + 72.0);
        p.varj("újranyitás után ugyanaz a kép és lánc", |p| {
            p.app.get_szerkeszto_allapot().szerkesztheto
                && p.kezelo.szerkeszto.borrow().lanc() == elonezeti_lanc
        })?;

        // Második, tiszta fotón a fókuszpontot is egérrel húzza, és ±5 px-en is
        // a vezérlő forrás-geometriájából számított Mégse gombot kattintja.
        p.jobb_nyil();
        p.varj("a második, szerkesztetlen fotó", |p| {
            p.app.get_szerkeszto_allapot().szerkesztheto
                && p.kezelo.szerkeszto.borrow().lanc().is_empty()
        })?;
        p.kattint(118.0, 97.0);
        varj_csempekepekre(&mut p)?;
        p.kattint(139.0, 349.0);
        p.varj("a Lágy fókusz paraméterpanel", |p| {
            p.app.global::<EffektAllapot>().get_param_panel_nyitva()
        })?;
        assert_eq!(param_ertekek(&p), [0.5, 0.5, 0.0, 0.0]);
        let rust_kep = p.rajzol();
        kiadas_kep(rust_kep.clone(), "550-effekt-param-radblur")?;
        let py_kep = image::open(crate::kepernyokep::picasapy_referencia_fajl(
            "picasapy-effekt-param/radblur.png",
        )?)
        .map_err(|hiba| hiba.to_string())?
        .into_rgb8();
        let py_puck = image::imageops::crop_imm(&py_kep, 628, 313, 24, 24).to_image();
        felulethuseg_sor("effekt-param-radblur-puck", 628, 313, &rust_kep, &py_puck)?;

        valos_huzas_inditasa(&mut p, (640.0, 325.0), (460.0, 200.0));
        let ertekek = param_ertekek(&p);
        assert!((ertekek[0] - 0.25).abs() <= 0.01, "a puck X értéke követi az egeret");
        assert!((ertekek[1] - 0.25).abs() <= 0.01, "a puck Y értéke követi az egeret");
        valos_huzas_felengedese(&mut p, 460.0, 200.0);
        p.kattint(192.0, gomb_y);
        assert!(p.kezelo.szerkeszto.borrow().lanc().is_empty());

        for magassag in [675_u32, 685_u32] {
            p.ablak.set_size(PhysicalSize::new(1000, magassag));
            p.kezelo.utem(&p.app);
            let _ = p.rajzol();
            p.kattint(164.0, 97.0);
            varj_csempekepekre(&mut p)?;
            let holga_pont = csempe_kozep(2);
            p.kattint(holga_pont.0, holga_pont.1);
            p.varj("paraméterpanel a módosított ablakmagasságon", |p| {
                p.app.global::<EffektAllapot>().get_param_panel_nyitva()
            })?;
            p.kattint(192.0, gombsor_kozepe(magassag));
            assert!(!p.app.global::<EffektAllapot>().get_param_panel_nyitva());
            assert!(p.kezelo.szerkeszto.borrow().lanc().is_empty());
        }
        Ok(())
    })
    .join()
    .map_err(|_| "a paraméterpanel próbája pánikolt".to_owned())?
}
