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

fn csuszka_y(sor_index: u32) -> f32 {
    // Menüsor (29) + felső sáv (46) + fülsáv alja (35) + belső margó (10) +
    // címsor (29 + 8) + előző sorok (sor_index * (44 + 8)) + felirat (17) + sáv közepe (13.5).
    110.0 + 10.0 + 37.0 + sor_index as f32 * 52.0 + 17.0 + 13.5
}

fn csuszka_x(arany: f32) -> f32 {
    // Belső margó (10) + csúszkadoboz (34.5) + fél fogantyú (8) + arány * 175.
    10.0 + 34.5 + 8.0 + arany * 175.0
}

fn gombsor_kozepe_sorokbol(csuszka_db: u32) -> f32 {
    // Címsor (10 + 29 + 8) + sorok (db * 52) + gomb felső eltolás (4) + fél gomb (12).
    110.0 + 47.0 + csuszka_db as f32 * 52.0 + 16.0
}

fn varj_hosszu(
    p: &mut Proba,
    hiba: &str,
    feltetel: impl Fn(&mut Proba) -> bool,
) -> Result<(), String> {
    let hatarido = Instant::now() + Duration::from_secs(180);
    while Instant::now() < hatarido {
        slint::platform::update_timers_and_animations();
        p.kezelo.utem(&p.app);
        if feltetel(p) {
            return Ok(());
        }
        std::thread::sleep(Duration::from_millis(50));
    }
    Err(format!("időtúllépés: {hiba}"))
}

fn varj_csempekepekre(p: &mut Proba) -> Result<(), String> {
    varj_hosszu(p, "a paraméterpanel csempe-előnézetei nem készültek el", |p| {
        csempek_keszek(p)
    })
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

fn valos_huzas_tobb_lepesben(p: &mut Proba, pontok: &[(f32, f32)]) {
    let ablak = p.app.window();
    let eleje = LogicalPosition::new(pontok[0].0, pontok[0].1);
    ablak.dispatch_event(WindowEvent::PointerMoved { position: eleje });
    ablak.dispatch_event(WindowEvent::PointerPressed {
        position: eleje,
        button: PointerEventButton::Left,
    });
    p.kezelo.utem(&p.app);
    for &(x, y) in &pontok[1..] {
        ablak.dispatch_event(WindowEvent::PointerMoved {
            position: LogicalPosition::new(x, y),
        });
        p.kezelo.utem(&p.app);
    }
}

fn valos_huzas_felengedese(p: &mut Proba, x: f32, y: f32) {
    p.app.window().dispatch_event(WindowEvent::PointerReleased {
        position: LogicalPosition::new(x, y),
        button: PointerEventButton::Left,
    });
    p.kezelo.utem(&p.app);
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

    std::thread::spawn(move || -> Result<(), String> {
        let mut p = Proba::uj(&album, &kepek)?;
        p.kezelo.nyiss_nezot(&p.app, 0);
        varj_hosszu(&mut p, "az első kép betöltése", |p| {
            p.app.get_szerkeszto_allapot().szerkesztheto
        })?;
        let elonezet = p
            .kezelo
            .szerkeszto
            .borrow()
            .elonezet()
            .ok_or("nincs betöltött előnézet")?;
        let alap_kep = (*elonezet.kep).clone();
        p.kattint(164.0, 97.0);
        varj_csempekepekre(&mut p)?;
        let holga_pont = csempe_kozep(2);
        p.kattint(holga_pont.0, holga_pont.1);
        varj_hosszu(&mut p, "a Holga-szerű paraméterpanel", |p| {
            p.app.global::<EffektAllapot>().get_param_panel_nyitva()
        })?;
        assert_eq!(param_ertekek(&p), [70.0, 30.0, 0.0]);
        let vart_kezdo = crate::szerkeszto::render_vagassal(
            &elonezet.kep,
            "Holga=1,70.000000,30.000000,0.000000;",
            None,
            elonezet.arany,
        )?;
        varj_hosszu(&mut p, "a kezdő Holga előnézet", |p| {
            p.app
                .get_nezo_kep()
                .to_rgb8()
                .is_some_and(|actual| puffer_egyezik(&actual, &vart_kezdo))
        })?;

        let rust_kep = p.rajzol();
        let py_kep = image::open(crate::kepernyokep::picasapy_referencia_fajl(
            "picasapy-effekt-param/holga.png",
        )?)
        .map_err(|hiba| hiba.to_string())?
        .into_rgb8();
        let py_panel = image::imageops::crop_imm(&py_kep, 0, 110, 280, 384).to_image();
        felulethuseg_sor("effekt-param-holga", 0, 110, &rust_kep, &py_panel)?;
        kiadas_kep(rust_kep.clone(), "550-effekt-param-holga")?;

        // A csúszka valódi, több lépéses és lenyomva maradó húzása közben élőben frissül a kép.
        let s0_y = csuszka_y(0);
        let s0_x0 = csuszka_x(0.7);
        let s0_xm = csuszka_x(0.8);
        let s0_x1 = csuszka_x(0.9);
        valos_huzas_tobb_lepesben(&mut p, &[(s0_x0, s0_y), (s0_xm, s0_y), (s0_x1, s0_y)]);
        assert!((param_ertekek(&p)[0] - 90.0).abs() < 0.01);
        let elonezeti_lanc = "Holga=1,90.000000,30.000000,0.000000;";
        let vart_elonezet = crate::szerkeszto::render_vagassal(
            &elonezet.kep,
            elonezeti_lanc,
            None,
            elonezet.arany,
        )?;
        varj_hosszu(&mut p, "a húzott csúszka élő előnézete", |p| {
            p.app
                .get_nezo_kep()
                .to_rgb8()
                .is_some_and(|actual| puffer_egyezik(&actual, &vart_elonezet))
        })?;
        assert_ne!(kimeneti_pont(&vart_elonezet, 8, 8), kimeneti_pont(&alap_kep, 8, 8));
        valos_huzas_felengedese(&mut p, s0_x1, s0_y);

        // A Mégse gomb visszaállítja a megnyitás előtti láncot és képet.
        let holga_gomb_y = gombsor_kozepe_sorokbol(3);
        p.kattint(192.0, holga_gomb_y);
        assert!(!p.app.global::<EffektAllapot>().get_param_panel_nyitva());
        assert_eq!(p.kezelo.szerkeszto.borrow().lanc(), "");
        varj_hosszu(&mut p, "a Mégse utáni kép visszaáll", |p| {
            p.app
                .get_nezo_kep()
                .to_rgb8()
                .is_some_and(|actual| puffer_egyezik(&actual, &alap_kep))
        })?;

        // Ismét megnyitja, ugyanazt az értéket húzza be, majd az Alkalmaz rögzíti.
        p.kattint(holga_pont.0, holga_pont.1);
        varj_hosszu(&mut p, "a második paraméterpanel", |p| {
            p.app.global::<EffektAllapot>().get_param_panel_nyitva()
        })?;
        valos_huzas_tobb_lepesben(&mut p, &[(s0_x0, s0_y), (s0_x1, s0_y)]);
        varj_hosszu(&mut p, "a második csúszka-előnézet", |p| {
            p.app
                .get_nezo_kep()
                .to_rgb8()
                .is_some_and(|actual| puffer_egyezik(&actual, &vart_elonezet))
        })?;
        valos_huzas_felengedese(&mut p, s0_x1, s0_y);
        p.kattint(88.0, holga_gomb_y);
        varj_hosszu(&mut p, "az Alkalmaz menti a Holga-paramétereket", |_| {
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
        varj_hosszu(&mut p, "újranyitás után ugyanaz a kép és lánc", |p| {
            p.app.get_szerkeszto_allapot().szerkesztheto
                && p.kezelo.szerkeszto.borrow().lanc() == elonezeti_lanc
                && p.app
                    .get_nezo_kep()
                    .to_rgb8()
                    .is_some_and(|actual| puffer_egyezik(&actual, &vart_elonezet))
        })?;

        // Második, tiszta fotón a Lágy fókusz panelt, a fókuszpont jelölőjének egérhúzását,
        // a színválasztót, a jelölőt és a fülváltással való megszakítást próbálja ki.
        p.jobb_nyil();
        varj_hosszu(&mut p, "a második, szerkesztetlen fotó", |p| {
            p.app.get_szerkeszto_allapot().szerkesztheto
                && p.kezelo.szerkeszto.borrow().lanc().is_empty()
        })?;
        p.kattint(118.0, 97.0);
        varj_csempekepekre(&mut p)?;
        let radblur_pont = csempe_kozep(7);
        p.kattint(radblur_pont.0, radblur_pont.1);
        varj_hosszu(&mut p, "a Lágy fókusz paraméterpanel", |p| {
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
        let py_radblur_panel = image::imageops::crop_imm(&py_kep, 0, 110, 280, 384).to_image();
        felulethuseg_sor("effekt-param-radblur", 0, 110, &rust_kep, &py_radblur_panel)?;
        // A PicasaPy nézője körüli keret/képaláírás miatt ott a (0.5, 0.5)-ös puck (635, 305)-ön áll.
        let py_puck = image::imageops::crop_imm(&py_kep, 635, 305, 24, 24).to_image();
        felulethuseg_sor("effekt-param-radblur-puck", 628, 313, &rust_kep, &py_puck)?;

        // 640x480-as kép a 720x500-as nézőterületen: x0=306.667, y0=75.0, w=666.667, h=500.0.
        let kep_szel = 500.0_f32 * (640.0 / 480.0);
        let kep_x0 = 280.0 + (720.0 - kep_szel) / 2.0;
        let puck_cel_x = kep_x0 + 0.25 * kep_szel;
        let puck_cel_y = 75.0 + 0.25 * 500.0;
        valos_huzas_tobb_lepesben(
            &mut p,
            &[(640.0, 325.0), (556.0, 262.0), (puck_cel_x, puck_cel_y)],
        );
        let ertekek = param_ertekek(&p);
        assert!((ertekek[0] - 0.25).abs() <= 0.01, "a puck X értéke követi az egeret");
        assert!((ertekek[1] - 0.25).abs() <= 0.01, "a puck Y értéke követi az egeret");
        valos_huzas_felengedese(&mut p, puck_cel_x, puck_cel_y);
        p.kattint(192.0, gombsor_kozepe_sorokbol(4));
        assert!(p.kezelo.szerkeszto.borrow().lanc().is_empty());

        // Színválasztó: Árnyalás (2. fül, 5. csempe), fix palettamező + spektrum-minta, majd Mégse.
        let tint_pont = csempe_kozep(5);
        p.kattint(tint_pont.0, tint_pont.1);
        varj_hosszu(&mut p, "az Árnyalás paraméterpanel", |p| {
            p.app.global::<EffektAllapot>().get_param_panel_nyitva()
        })?;
        // 2. sor (index 1): y0 = 110 + 47 + 52 = 209; szín-sor y0 = 209 + 17 = 226.
        p.kattint(10.0 + 20.0 + 2.0 * 19.0 + 8.0, 226.0 + 50.0 + 8.0);
        assert_eq!(p.kezelo.szerkeszto.borrow().effekt_piszkozat_parameterei()[1].szin, "#ff0000");
        p.kattint(10.0 + 20.0 + 13.0, 226.0 + 15.0 + 13.0);
        assert!(p.app.global::<EffektAllapot>().get_param_szinvalaszto_nyitva());
        p.kattint(20.0 + 20.0 + 18.0 + 7.0, 110.0 + 112.0 + 14.0 + 5.0);
        assert!(!p.app.global::<EffektAllapot>().get_param_szinvalaszto_nyitva());
        assert_eq!(p.kezelo.szerkeszto.borrow().effekt_piszkozat_parameterei()[1].szin, "#b10039");
        p.kattint(192.0, 110.0 + 47.0 + 52.0 + 110.0 + 16.0);
        assert!(p.kezelo.szerkeszto.borrow().lanc().is_empty());

        // Jelölőnégyzet + fülváltás: Filmszemcse (2. fül, 4. csempe) bezárul, a lánc tiszta marad.
        let grain_pont = csempe_kozep(4);
        p.kattint(grain_pont.0, grain_pont.1);
        varj_hosszu(&mut p, "a Filmszemcse paraméterpanel", |p| {
            p.app.global::<EffektAllapot>().get_param_panel_nyitva()
        })?;
        p.kattint(10.0 + 7.0, 110.0 + 47.0 + 52.0 + 10.0);
        assert!(p.kezelo.szerkeszto.borrow().effekt_piszkozat_parameterei()[1].jelolo);
        p.kattint(164.0, 97.0);
        assert!(!p.app.global::<EffektAllapot>().get_param_panel_nyitva());
        assert!(p.kezelo.szerkeszto.borrow().lanc().is_empty());

        for magassag in [675_u32, 685_u32] {
            p.ablak.set_size(PhysicalSize::new(1000, magassag));
            p.kezelo.utem(&p.app);
            let _ = p.rajzol();
            p.kattint(164.0, 97.0);
            varj_csempekepekre(&mut p)?;
            let holga_pont = csempe_kozep(2);
            p.kattint(holga_pont.0, holga_pont.1);
            varj_hosszu(&mut p, "paraméterpanel a módosított ablakmagasságon", |p| {
                p.app.global::<EffektAllapot>().get_param_panel_nyitva()
            })?;
            p.kattint(192.0, gombsor_kozepe_sorokbol(3));
            assert!(!p.app.global::<EffektAllapot>().get_param_panel_nyitva());
            assert!(p.kezelo.szerkeszto.borrow().lanc().is_empty());
        }
        Ok(())
    })
    .join()
    .map_err(|_| "a paraméterpanel próbája pánikolt".to_owned())?
}
