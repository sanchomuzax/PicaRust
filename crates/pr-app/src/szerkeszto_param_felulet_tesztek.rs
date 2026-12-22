//! A paraméteres effektpanel valós egéreseményes és képpontos próbái (#550).

use super::*;
use crate::felulet::nezo_felulet;
use crate::EffektAllapot;
use slint::Model;
use std::io::Write;

fn csempek_keszek(p: &Proba) -> bool {
    let csempek = p.app.global::<EffektAllapot>().get_csempek();
    csempek.row_count() == 12
        && csempek.iter().all(|adat| {
            adat.kep.size().width > 0 && (!adat.van_shift || adat.shift_kep.size().width > 0)
        })
}

fn csempe_kozep(sorszam: u32) -> (f32, f32) {
    (
        51.0 + (sorszam % 3) as f32 * 88.0,
        165.0 + (sorszam / 3) as f32 * 92.0,
    )
}

fn kiadas_kep(nev: &str, kep: &RgbImage) -> Result<(), String> {
    let mut png = Vec::new();
    image::DynamicImage::ImageRgb8(kep.clone())
        .write_to(
            &mut std::io::Cursor::new(&mut png),
            image::ImageFormat::Png,
        )
        .map_err(|hiba| hiba.to_string())?;
    let mut stdout = std::io::stdout().lock();
    for (sorszam, darab) in png.chunks(1800).enumerate() {
        write!(stdout, "KIADASKEP {nev} {sorszam} ").map_err(|hiba| hiba.to_string())?;
        for bajt in darab {
            write!(stdout, "{bajt:02x}").map_err(|hiba| hiba.to_string())?;
        }
        writeln!(stdout).map_err(|hiba| hiba.to_string())?;
    }
    Ok(())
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
    varj_hosszu(
        p,
        "a paraméterpanel csempe-előnézetei nem készültek el",
        |p| csempek_keszek(p),
    )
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
                tenyleges.r == elvart[0] && tenyleges.g == elvart[1] && tenyleges.b == elvart[2]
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

fn recent_hexek(p: &Proba) -> Vec<String> {
    let modell = p.app.global::<EffektAllapot>().get_param_recent_hexek();
    (0..modell.row_count())
        .filter_map(|index| modell.row_data(index))
        .map(|szin| szin.to_string())
        .collect()
}

#[test]
fn tdd550_parampanel_mru_beallitasbol_toltodik() -> Result<(), String> {
    let hely = crate::kepernyokep::racs_tesztek::TesztMappa::uj("550-mru-betoltes")?;
    let adatmappa = hely.0.join("adat");
    std::fs::create_dir_all(&adatmappa).map_err(|hiba| hiba.to_string())?;
    std::fs::write(
        adatmappa.join(crate::beallitas_tar::BEALLITAS_FAJL),
        "picker/mru_0=#123456\npicker/mru_1=#abcdef\npicker/mru_2=#112233\npicker/mru_3=#445566\npicker/mru_4=#778899\n",
    )
    .map_err(|hiba| hiba.to_string())?;
    let album = hely.0.join("album");
    std::fs::create_dir_all(&album).map_err(|hiba| hiba.to_string())?;
    let mut p = Proba::uj(&album, &[])?;
    let tarolt = crate::beallitas_tar::beolvas(&adatmappa);
    p.kezelo.egy_eredmeny(
        &p.app,
        Eredmeny::InduloBeallitas(crate::munkasok::InduloBeallitas {
            tarolt,
            ..Default::default()
        }),
    );
    assert_eq!(
        recent_hexek(&p),
        ["#123456", "#abcdef", "#112233", "#445566", "#778899"]
    );
    let iro = crate::beallitas_tar::BeallitasIro::indit(adatmappa.clone());
    nezo_felulet::param_recent_szin(&p.app, "#fedcba", Some(&iro));
    assert!(iro.varj_hataridovel(Duration::from_secs(5)));
    assert_eq!(
        crate::beallitas_tar::beolvas(&adatmappa).szin_mru,
        [
            Some("#fedcba".to_owned()),
            Some("#123456".to_owned()),
            Some("#abcdef".to_owned()),
            Some("#112233".to_owned()),
            Some("#445566".to_owned()),
        ]
    );
    Ok(())
}

fn kep_pont(p: &Proba, nx: f32, ny: f32) -> Result<(f32, f32), String> {
    let meret = p.app.window().size();
    let nezoterulet_x = 294.0;
    let nezoterulet_y = 89.0;
    let nezoterulet_szel = meret.width as f32 - 308.0;
    let nezoterulet_mag = meret.height as f32 - 224.0;
    let elonezet = p
        .kezelo
        .szerkeszto
        .borrow()
        .elonezet()
        .ok_or("a kép meg van nyitva")?;
    let kep_szel = elonezet.kep.width() as f32;
    let kep_mag = elonezet.kep.height() as f32;
    let skala = (nezoterulet_szel / kep_szel).min(nezoterulet_mag / kep_mag);
    let rajz_szel = kep_szel * skala;
    let rajz_mag = kep_mag * skala;
    Ok((
        nezoterulet_x + (nezoterulet_szel - rajz_szel) / 2.0 + nx * rajz_szel,
        nezoterulet_y + (nezoterulet_mag - rajz_mag) / 2.0 + ny * rajz_mag,
    ))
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

fn puffer_eltetes(actual: &slint::SharedPixelBuffer<Rgb8Pixel>, vart: &RgbImage) -> String {
    let eltero = actual
        .as_slice()
        .iter()
        .zip(vart.pixels())
        .filter(|(tenyleges, elvart)| {
            tenyleges.r != elvart[0] || tenyleges.g != elvart[1] || tenyleges.b != elvart[2]
        })
        .count();
    let elso = actual
        .as_slice()
        .iter()
        .zip(vart.pixels())
        .position(|(tenyleges, elvart)| {
            tenyleges.r != elvart[0] || tenyleges.g != elvart[1] || tenyleges.b != elvart[2]
        })
        .map_or_else(
            || "nincs első eltérő pixel".to_owned(),
            |index| {
                let tenyleges = actual.as_slice()[index];
                let elvart = vart.as_raw();
                format!(
                    "első eltérés pixel={index} tényleges=#{:02x}{:02x}{:02x} várt=#{:02x}{:02x}{:02x}",
                    tenyleges.r,
                    tenyleges.g,
                    tenyleges.b,
                    elvart[index * 3],
                    elvart[index * 3 + 1],
                    elvart[index * 3 + 2]
                )
            },
        );
    format!(
        "tényleges={}x{}, várt={}x{}, eltérő pixel={eltero}, {elso}",
        actual.size().width,
        actual.size().height,
        vart.width(),
        vart.height()
    )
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
        picasapy.width(),
        picasapy.height(),
        meres.eltero_pixel,
        meres.osszes_pixel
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

#[test]
fn tdd550_parampanel_elonezet_alkalmazas_megse_fokusz_es_ujranyitas() -> Result<(), String> {
    let minta = crate::kepernyokep::picasapy_referencia_fajl("picasapy-effekt-param/minta.jpg")?;
    let alap = crate::kepernyokep::racs_tesztek::TesztMappa::uj("550-param-panel")?;
    let album = alap.0.join("album");
    std::fs::create_dir_all(&album).map_err(|hiba| hiba.to_string())?;
    let elso_ut = album.join("kep-0.jpg");
    let masodik_ut = album.join("kep-1.jpg");
    std::fs::copy(&minta, &elso_ut).map_err(|hiba| hiba.to_string())?;
    std::fs::copy(&minta, &masodik_ut).map_err(|hiba| hiba.to_string())?;
    let foto = |ut: std::path::PathBuf| -> Result<Foto, String> {
        let meret = std::fs::metadata(&ut)
            .map_err(|hiba| hiba.to_string())?
            .len();
        Ok(Foto {
            ut,
            meret,
            mtime_ns: 1,
        })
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
        if let Err(hiba) = varj_hosszu(&mut p, "a kezdő Holga előnézet", |p| {
            p.app
                .get_nezo_kep()
                .to_rgb8()
                .is_some_and(|actual| puffer_egyezik(&actual, &vart_kezdo))
        }) {
            let tenyleges = p
                .app
                .get_nezo_kep()
                .to_rgb8()
                .map_or_else(|| "nincs nézőkép".to_owned(), |kep| puffer_eltetes(&kep, &vart_kezdo));
            let verzio = p.kezelo.szerkeszto.borrow().verzio();
            let eredmeny_ervenyes = p
                .kezelo
                .szerkeszto
                .borrow()
                .eredmeny_ervenyes(0, verzio);
            let lanc = p
                .kezelo
                .szerkeszto
                .borrow()
                .effekt_piszkozat_lanc()
                .unwrap_or_default();
            let hibasav = p.app.global::<HibasavAllapot>().get_szoveg();
            return Err(format!(
                "{hiba}; verzió={verzio}, érvényes-eredmény={eredmeny_ervenyes}, piszkozat={lanc}, hibasáv={hibasav}, {tenyleges}"
            ));
        }

        let rust_kep = p.rajzol();
        let py_kep = image::open(crate::kepernyokep::picasapy_referencia_fajl(
            "picasapy-effekt-param/holga.png",
        )?)
        .map_err(|hiba| hiba.to_string())?
        .into_rgb8();
        let py_panel = image::imageops::crop_imm(&py_kep, 0, 110, 280, 384).to_image();
        felulethuseg_sor("effekt-param-holga", 0, 110, &rust_kep, &py_panel)?;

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
        assert_ne!(
            kimeneti_pont(&vart_elonezet, 8, 8),
            kimeneti_pont(&alap_kep, 8, 8)
        );
        valos_huzas_felengedese(&mut p, s0_x1, s0_y);
        p.kattint(s0_x1, s0_y);
        p.app.window().dispatch_event(WindowEvent::KeyPressed {
            text: "+".into(),
        });
        p.kezelo.utem(&p.app);
        assert!((param_ertekek(&p)[0] - 92.0).abs() < 0.01, "+ növeli a PicasaPy szerint");
        p.app.window().dispatch_event(WindowEvent::KeyPressed {
            text: "_".into(),
        });
        p.kezelo.utem(&p.app);
        assert!((param_ertekek(&p)[0] - 90.0).abs() < 0.01, "_ csökkent a PicasaPy szerint");
        for (billentyu, vart) in [("=", 92.0), ("-", 90.0)] {
            p.app.window().dispatch_event(WindowEvent::KeyPressed {
                text: billentyu.into(),
            });
            p.kezelo.utem(&p.app);
            assert!((param_ertekek(&p)[0] - vart).abs() < 0.01, "{billentyu} billentyű");
        }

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
        let alkalmazas_utani_allapot = p.app.get_szerkeszto_allapot();
        assert_eq!(alkalmazas_utani_allapot.visszavonas.as_str(), "Visszavonás: Holga-szerű");
        assert_eq!(alkalmazas_utani_allapot.ujra.as_str(), "Újra");
        assert!(alkalmazas_utani_allapot.visszavonhato);
        assert!(!alkalmazas_utani_allapot.ujranezheto);

        // A nyitott paraméterpanel mellett egyik szerkesztési lépés sem mozdíthatja el a láncot.
        p.kattint(holga_pont.0, holga_pont.1);
        varj_hosszu(&mut p, "az alkalmazás utáni paraméterpanel", |p| {
            p.app.global::<EffektAllapot>().get_param_panel_nyitva()
        })?;
        let undo_sor_y = 75.0
            + (p.app.window().size().height as f32 - 75.0 - 36.0).min(43.0 + 376.0)
            + 13.0;
        p.kattint(72.0, undo_sor_y);
        p.kattint(209.0, undo_sor_y);
        assert!(p.kezelo.szerkeszto.borrow().effekt_piszkozat_aktiv());
        assert_eq!(p.kezelo.szerkeszto.borrow().lanc(), elonezeti_lanc);
        p.kattint(192.0, gombsor_kozepe_sorokbol(3));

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
        let (radblur_lanc, radblur_elonezet) = {
            let szerkeszto = p.kezelo.szerkeszto.borrow();
            (
                szerkeszto
                    .effekt_piszkozat_lanc()
                    .ok_or("nincs aktív Radblur-piszkozat")?,
                szerkeszto
                    .elonezet()
                    .ok_or("nincs Radblur-előnézet")?,
            )
        };
        let vart_radblur = crate::szerkeszto::render_vagassal(
            &radblur_elonezet.kep,
            &radblur_lanc,
            None,
            radblur_elonezet.arany,
        )?;
        varj_hosszu(&mut p, "a kezdő Lágy fókusz előnézet", |p| {
            p.app
                .get_nezo_kep()
                .to_rgb8()
                .is_some_and(|actual| puffer_egyezik(&actual, &vart_radblur))
        })?;
        let rust_kep = p.rajzol();
        let py_kep = image::open(crate::kepernyokep::picasapy_referencia_fajl(
            "picasapy-effekt-param/radblur.png",
        )?)
        .map_err(|hiba| hiba.to_string())?
        .into_rgb8();
        let py_radblur_panel = image::imageops::crop_imm(&py_kep, 0, 110, 280, 384).to_image();
        felulethuseg_sor("effekt-param-radblur", 0, 110, &rust_kep, &py_radblur_panel)?;
        let puck_kozep = kep_pont(&p, 0.5, 0.5)?;
        // Mindkét kivágás az adott néző képének tényleges középpontját használja.
        let puck_x = puck_kozep.0.round() as u32;
        let puck_y = puck_kozep.1.round() as u32;
        let py_puck = image::open(crate::kepernyokep::picasapy_referencia_fajl(
            "picasapy-effekt-param/radblur-puck.png",
        )?)
        .map_err(|hiba| hiba.to_string())?
        .into_rgb8();
        felulethuseg_sor(
            "effekt-param-radblur-puck",
            puck_x - 12,
            puck_y - 12,
            &rust_kep,
            &py_puck,
        )?;

        let puck_kozbenso = kep_pont(&p, 0.375, 0.375)?;
        let puck_cel = kep_pont(&p, 0.25, 0.25)?;
        let ablak = p.app.window();
        ablak.dispatch_event(WindowEvent::PointerMoved {
            position: LogicalPosition::new(puck_kozep.0, puck_kozep.1),
        });
        ablak.dispatch_event(WindowEvent::PointerPressed {
            position: LogicalPosition::new(puck_kozep.0, puck_kozep.1),
            button: PointerEventButton::Left,
        });
        p.kezelo.utem(&p.app);
        let verziokor = p.kezelo.szerkeszto.borrow().verzio();
        ablak.dispatch_event(WindowEvent::PointerMoved {
            position: LogicalPosition::new(puck_kozbenso.0, puck_kozbenso.1),
        });
        p.kezelo.utem(&p.app);
        assert_eq!(
            p.kezelo.szerkeszto.borrow().verzio(),
            verziokor + 1,
            "egy fókuszpont-mozgás egy renderkérést ad"
        );
        let verziokor = p.kezelo.szerkeszto.borrow().verzio();
        ablak.dispatch_event(WindowEvent::PointerMoved {
            position: LogicalPosition::new(puck_cel.0, puck_cel.1),
        });
        p.kezelo.utem(&p.app);
        assert_eq!(
            p.kezelo.szerkeszto.borrow().verzio(),
            verziokor + 1,
            "a következő fókuszpont-mozgás is egy renderkérést ad"
        );
        let ertekek = param_ertekek(&p);
        assert!(
            (ertekek[0] - 0.25).abs() <= 0.01,
            "a puck X értéke követi az egeret"
        );
        assert!(
            (ertekek[1] - 0.25).abs() <= 0.01,
            "a puck Y értéke követi az egeret"
        );
        valos_huzas_felengedese(&mut p, puck_cel.0, puck_cel.1);
        p.kattint(192.0, gombsor_kozepe_sorokbol(4));
        assert!(p.kezelo.szerkeszto.borrow().lanc().is_empty());

        // Színválasztó: az üres MRU-s PicasaPy állapottal mérjük a nyitott palettát.
        let tint_pont = csempe_kozep(5);
        p.kattint(tint_pont.0, tint_pont.1);
        varj_hosszu(&mut p, "az Árnyalás paraméterpanel", |p| {
            p.app.global::<EffektAllapot>().get_param_panel_nyitva()
        })?;
        let tint_rust = p.rajzol();
        let tint_py = image::open(crate::kepernyokep::picasapy_referencia_fajl(
            "picasapy-effekt-param/picniktint.png",
        )?)
        .map_err(|hiba| hiba.to_string())?
        .into_rgb8();
        let tint_panel = image::imageops::crop_imm(&tint_py, 0, 110, 280, 384).to_image();
        felulethuseg_sor("effekt-param-tint", 0, 110, &tint_rust, &tint_panel)?;
        // 2. sor (index 1): szín-sor y=226, spektrum-ikon közepe x=43,y=254.
        p.kattint(10.0 + 20.0 + 13.0, 226.0 + 15.0 + 13.0);
        assert!(p
            .app
            .global::<EffektAllapot>()
            .get_param_szinvalaszto_nyitva());
        let picker_rust = p.rajzol();
        kiadas_kep("szinvalaszto", &picker_rust)?;
        let picker_py = image::open(crate::kepernyokep::picasapy_referencia_fajl(
            "picasapy-effekt-param/color-picker.png",
        )?)
        .map_err(|hiba| hiba.to_string())?
        .into_rgb8();
        let picker_panel = image::imageops::crop_imm(&picker_py, 0, 311, 280, 225).to_image();
        felulethuseg_sor(
            "effekt-param-szinvalaszto",
            0,
            311,
            &picker_rust,
            &picker_panel,
        )?;
        // Az üres MRU-palettán a második mintát választjuk ki; a PicasaPy szerint a popup nyitva marad.
        p.kattint(10.0 + 21.0 + 6.0 + 3.0, 311.0 + 43.0 + 6.0);
        assert!(p
            .app
            .global::<EffektAllapot>()
            .get_param_szinvalaszto_nyitva());
        assert_eq!(
            p.kezelo.szerkeszto.borrow().effekt_piszkozat_parameterei()[1].szin,
            "#b10039"
        );
        p.kattint(270.0, 300.0);
        assert!(!p
            .app
            .global::<EffektAllapot>()
            .get_param_szinvalaszto_nyitva());
        assert_eq!(
            p.kezelo.szerkeszto.borrow().effekt_piszkozat_parameterei()[1].szin,
            "#b10039"
        );
        assert_eq!(recent_hexek(&p), ["#b10039", "", "", "", ""]);
        p.kattint(10.0 + 20.0 + 2.0 * 19.0 + 8.0, 226.0 + 50.0 + 8.0);
        assert_eq!(
            p.kezelo.szerkeszto.borrow().effekt_piszkozat_parameterei()[1].szin,
            "#ff0000"
        );
        assert_eq!(recent_hexek(&p), ["#ff0000", "#b10039", "", "", ""]);
        p.kattint(244.0, 241.0);
        assert_eq!(p.app.global::<EffektAllapot>().get_param_pipetta_cel(), 1);
        let (id, foto, alap_lanc, generacio) = {
            let mut szerkeszto = p.kezelo.szerkeszto.borrow_mut();
            (
                szerkeszto.kep_id().ok_or("nincs aktív kép")?,
                szerkeszto
                    .foto_ut()
                    .ok_or("nincs aktív fotóútvonal")?
                    .to_owned(),
                szerkeszto
                    .effekt_piszkozat_lanc()
                    .ok_or("nincs aktív színpiszkozat")?,
                szerkeszto.minta_kerese(),
            )
        };
        let csuszka_cel = (csuszka_x(0.7), csuszka_y(0));
        valos_huzas_tobb_lepesben(
            &mut p,
            &[(csuszka_x(0.2), csuszka_cel.1), csuszka_cel],
        );
        valos_huzas_felengedese(&mut p, csuszka_cel.0, csuszka_cel.1);
        let elmentett_fokozat = param_ertekek(&p)[0];
        assert!(elmentett_fokozat > 60.0);
        nezo_felulet::param_minta_erkezett(
            &p.app,
            &p.kezelo.allapot,
            &p.kezelo.szerkeszto,
            p.kezelo.szerkeszto_munkas.as_ref(),
            nezo_felulet::MintaValasz {
                id,
                foto,
                alap: alap_lanc,
                generacio,
                minta: Some([12, 34, 56]),
            },
            1,
            None,
        );
        assert_eq!(
            p.kezelo.szerkeszto.borrow().effekt_piszkozat_parameterei()[1].szin,
            "#0c2238",
            "a csúszkamozgás közben beérkező pipettaeredmény nem vész el"
        );
        assert_eq!(param_ertekek(&p)[0], elmentett_fokozat);
        p.app
            .global::<EffektAllapot>()
            .set_param_pipetta_cel(-1);
        p.kattint(244.0, 241.0);
        let jelenlegi_lanc = p
            .kezelo
            .szerkeszto
            .borrow()
            .effekt_piszkozat_lanc()
            .ok_or("nincs aktív színpiszkozat")?;
        let jelenlegi_elonezet = p
            .kezelo
            .szerkeszto
            .borrow()
            .elonezet()
            .ok_or("nincs színmintához előnézet")?;
        let vart_minta = crate::finomhangolas_minta::minta_szin(
            &jelenlegi_elonezet,
            &jelenlegi_lanc,
            None,
            0.5,
            0.5,
        )
        .ok_or("a középpont színe nem mintázható")?;
        let vart_hex = format!(
            "#{:02x}{:02x}{:02x}",
            vart_minta[0], vart_minta[1], vart_minta[2]
        );
        let mintapont = kep_pont(&p, 0.5, 0.5)?;
        p.kattint(mintapont.0, mintapont.1);
        assert_eq!(p.app.global::<EffektAllapot>().get_param_pipetta_cel(), -1);
        varj_hosszu(&mut p, "az effekt-színpipetta válasza", |p| {
            p.kezelo.szerkeszto.borrow().effekt_piszkozat_parameterei()[1].szin == vart_hex
        })?;
        assert!(p.kezelo.szerkeszto.borrow().lanc().is_empty());
        p.kattint(192.0, 110.0 + 47.0 + 52.0 + 110.0 + 16.0);
        assert!(p.kezelo.szerkeszto.borrow().lanc().is_empty());

        // Jelölőnégyzet + fülváltás: a Filmszemcse piszkozat felfüggesztve marad.
        let grain_pont = csempe_kozep(4);
        p.kattint(grain_pont.0, grain_pont.1);
        varj_hosszu(&mut p, "a Filmszemcse paraméterpanel", |p| {
            p.app.global::<EffektAllapot>().get_param_panel_nyitva()
        })?;
        p.kattint(10.0 + 7.0, 110.0 + 47.0 + 52.0 + 10.0);
        assert!(p.kezelo.szerkeszto.borrow().effekt_piszkozat_parameterei()[1].jelolo);
        let grain_rust = p.rajzol();
        let grain_py = image::open(crate::kepernyokep::picasapy_referencia_fajl(
            "picasapy-effekt-param/picnikgrain.png",
        )?)
        .map_err(|hiba| hiba.to_string())?
        .into_rgb8();
        // A vizsgált szerkesztőfül 110..420 között ér véget; az alatta induló
        // hisztogram nem része a felfüggeszthető panelnek.
        let grain_panel = image::imageops::crop_imm(&grain_py, 0, 110, 280, 310).to_image();
        felulethuseg_sor("effekt-param-filmszemcse", 0, 110, &grain_rust, &grain_panel)?;
        let aktiv_ful = p.app.global::<EffektAllapot>().get_ful();
        p.kattint(26.0, 97.0);
        assert!(p.app.global::<EffektAllapot>().get_param_panel_nyitva());
        assert!(p
            .app
            .global::<EffektAllapot>()
            .get_param_panel_felfuggesztve());
        assert_eq!(p.app.global::<EffektAllapot>().get_ful(), aktiv_ful);
        let suspended_rust = p.rajzol();
        let suspended_py = image::open(crate::kepernyokep::picasapy_referencia_fajl(
            "picasapy-effekt-param/suspended.png",
        )?)
        .map_err(|hiba| hiba.to_string())?
        .into_rgb8();
        let suspended_panel =
            image::imageops::crop_imm(&suspended_py, 0, 110, 280, 310).to_image();
        felulethuseg_sor(
            "effekt-param-felfuggesztett",
            0,
            110,
            &suspended_rust,
            &suspended_panel,
        )?;
        p.kattint(72.0, 97.0);
        assert_eq!(p.app.global::<EffektAllapot>().get_ful(), aktiv_ful);
        assert!(p.kezelo.szerkeszto.borrow().effekt_piszkozat_aktiv());
        p.app.window().dispatch_event(WindowEvent::KeyPressed {
            text: Key::Escape.into(),
        });
        p.kezelo.utem(&p.app);
        assert!(!p.app.global::<EffektAllapot>().get_param_panel_nyitva());
        assert!(!p
            .app
            .global::<EffektAllapot>()
            .get_param_panel_felfuggesztve());
        assert_eq!(p.app.global::<EffektAllapot>().get_ful(), 0);
        assert!(p.kezelo.szerkeszto.borrow().lanc().is_empty());

        for magassag in [675_u32, 685_u32] {
            p.ablak.set_size(PhysicalSize::new(1000, magassag));
            p.kezelo.utem(&p.app);
            let _ = p.rajzol();
            p.kattint(164.0, 97.0);
            varj_csempekepekre(&mut p)?;
            let holga_pont = csempe_kozep(2);
            p.kattint(holga_pont.0, holga_pont.1);
            varj_hosszu(
                &mut p,
                "paraméterpanel a módosított ablakmagasságon",
                |p| p.app.global::<EffektAllapot>().get_param_panel_nyitva(),
            )?;
            p.kattint(192.0, gombsor_kozepe_sorokbol(3));
            assert!(!p.app.global::<EffektAllapot>().get_param_panel_nyitva());
            assert!(p.kezelo.szerkeszto.borrow().lanc().is_empty());
        }
        Ok(())
    })
    .join()
    .map_err(|_| "a paraméterpanel próbája pánikolt".to_owned())?
}
