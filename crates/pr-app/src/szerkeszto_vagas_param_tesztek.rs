//! A beállítópanel eszközcsempéinek Vágás és Kiegyenesítés alatti egérpróbái (#550).

use super::*;
use std::io::Write;

fn csempek_keszek(p: &VagasProba) -> bool {
    let csempek = p.app.global::<crate::EffektAllapot>().get_csempek();
    csempek.row_count() == 12
        && csempek.iter().all(|adat| {
            adat.kep.size().width > 0 && (!adat.van_shift || adat.shift_kep.size().width > 0)
        })
}

fn varj_csempekre(p: &mut VagasProba) -> Result<(), String> {
    p.varj("az effektcsempék elkészültek", |p| csempek_keszek(p))
}

fn osszevetesi_sor(
    nev: &str,
    py: &RgbImage,
    pr: &RgbImage,
    py_doboz: (u32, u32, u32, u32),
    pr_doboz: (u32, u32),
) -> Result<(), String> {
    let (x, y, szel, mag) = py_doboz;
    let py_resz = image::imageops::crop_imm(py, x, y, szel, mag).to_image();
    let pr_resz = image::imageops::crop_imm(pr, pr_doboz.0, pr_doboz.1, szel, mag).to_image();
    let elteres = kepek_osszevetese(&pr_resz, &py_resz, 64)?;
    let sor = format!(
        "FELULETHUSEG: {nev} terulet={x},{y},{szel}x{mag} kuszob=64 eltero={}/{}\n",
        elteres.eltero_pixel, elteres.osszes_pixel
    );
    std::io::stdout()
        .write_all(sor.as_bytes())
        .map_err(|hiba| hiba.to_string())?;
    assert!(
        elteres.eltero_arany() < 0.05,
        "{nev}: {} / {} eltérő képpont",
        elteres.eltero_pixel,
        elteres.osszes_pixel
    );
    Ok(())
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

fn kis_keproi(p: &VagasProba, meret: u32) -> (u32, u32) {
    let (x, y, szel, mag) = p.festett_kep_doboz();
    (
        (x + szel / 2.0 - meret as f32 / 2.0).round() as u32,
        (y + mag / 2.0 - meret as f32 / 2.0).round() as u32,
    )
}

fn panel_teszt_keppel(nev: &str) -> Result<VagasProba, String> {
    let alap = crate::kepernyokep::racs_tesztek::TesztMappa::uj(nev)?;
    let album = alap.0.join("album");
    std::fs::create_dir_all(&album).map_err(|hiba| hiba.to_string())?;
    let kep = RgbImage::from_pixel(320, 240, Rgb([80, 120, 160]));
    let foto = foto_iras(&album.join("kep-0.png"), &kep, ImageFormat::Png)?;
    let mut p = VagasProba::uj_merettel(&album, &[foto], 888, 636)?;
    let racs_szel = 888.0 - 278.0;
    let cella_szel = crate::elrendezes::cella_kiosztott_szelesseg(racs_szel, 144.0);
    p.dupla_kattint(272.0 + cella_szel / 2.0, 90.0 + 135.0 + 9.0 + 72.0);
    p.varj("a tesztkép megnyílt", |p| {
        p.app.get_szerkeszto_allapot().szerkesztheto
    })?;
    Ok(p)
}

#[test]
fn tdd550_crop_alatt_rejti_a_parampanelt_es_a_puckot() -> Result<(), String> {
    let py = image::open(crate::kepernyokep::picasapy_referencia_fajl(
        "picasapy-szerkeszto/picasapy-szerkeszto-vagas-alap.png",
    )?)
    .map_err(|hiba| hiba.to_string())?
    .into_rgb8();

    let mut p = panel_teszt_keppel("550-crop-parampanel")?;
    for (index, magassag) in [636_u32, 631, 641].into_iter().enumerate() {
        if index > 0 {
            p.app.invoke_szerkeszto_esemeny("crop-cancel".into(), 0.0);
            p.varj("a Vágás bezárult", |p| {
                p.app.get_szerkeszto_allapot().aktiv_eszkoz.is_empty()
            })?;
        } else {
            p.kattint(118.0, 97.0);
            varj_csempekre(&mut p)?;
            kiadas_kep("vagas-hisztogram", &p.rajzol())?;
            p.kattint(139.0, 349.0); // Lágy fókusz csempéje.
            p.varj("a Lágy fókusz panel megnyílt", |p| {
                p.app
                    .global::<crate::EffektAllapot>()
                    .get_param_panel_nyitva()
            })?;
        }
        p.ablak.set_size(PhysicalSize::new(888, magassag));
        p.szel = 888;
        p.mag = magassag;
        let _ = p.rajzol();
        for (x, y) in [(59.0, 152.0), (140.0, 152.0)] {
            p.kattint(x, y);
            assert!(p
                .app
                .global::<crate::EffektAllapot>()
                .get_param_panel_nyitva());
            assert!(p.app.get_szerkeszto_allapot().aktiv_eszkoz.is_empty());
        }

        p.app.invoke_szerkeszto_esemeny("crop-enter".into(), 0.0);
        p.varj(
            "a Vágás megnyílt a rejtett paraméterpanel mellett",
            |p| {
                p.app.get_szerkeszto_allapot().aktiv_eszkoz == "crop"
                    && p.kezelo.szerkeszto.borrow().render_kesz()
            },
        )?;
        assert!(p
            .app
            .global::<crate::EffektAllapot>()
            .get_param_panel_nyitva());

        let rust = p.rajzol();
        let panel_kep = (252, 214, 24, 24);
        let panel_pr = (panel_kep.0, panel_kep.1);
        let puck_meret = 32;
        let puck_pr = kis_keproi(&p, puck_meret);
        if magassag == 636 {
            osszevetesi_sor(
                "crop-alatti-rejtett-parampanel",
                &py,
                &rust,
                panel_kep,
                panel_pr,
            )?;
            osszevetesi_sor(
                "crop-alatti-rejtett-fokuszpont",
                &py,
                &rust,
                (
                    646 - puck_meret / 2,
                    317 - puck_meret / 2,
                    puck_meret,
                    puck_meret,
                ),
                puck_pr,
            )?;
        }
    }
    Ok(())
}

#[test]
fn tdd550_kiegyenesites_alatt_az_effektcsempe_nem_kattinthato() -> Result<(), String> {
    let mut p = panel_teszt_keppel("550-tilt-effektcsempe")?;
    p.kattint(140.0, 152.0);
    p.varj("a Kiegyenesítés megnyílt", |p| {
        p.app.get_szerkeszto_allapot().aktiv_eszkoz == "tilt"
    })?;
    for magassag in [636_u32, 631, 641] {
        p.ablak.set_size(PhysicalSize::new(888, magassag));
        p.szel = 888;
        p.mag = magassag;
        let _ = p.rajzol();
        p.app.global::<crate::EffektAllapot>().set_ful(0);
        p.kattint(118.0, 97.0);
        assert_eq!(
            p.app.global::<crate::EffektAllapot>().get_ful(),
            0,
            "nyitott eszköznél a fülváltó tiltott (#580)"
        );
        // a csempék védelme a fül tiltásától függetlenül is álljon
        p.app.global::<crate::EffektAllapot>().set_ful(2);
        varj_csempekre(&mut p)?;
        p.kattint(139.0, 349.0);
        assert_eq!(p.app.get_szerkeszto_allapot().aktiv_eszkoz, "tilt");
        assert!(
            !p.kezelo.szerkeszto.borrow().effekt_piszkozat_aktiv(),
            "a tilt eszköz alatt nem indulhat effekt-piszkozat"
        );
        assert!(
            !p.app
                .global::<crate::EffektAllapot>()
                .get_param_panel_nyitva(),
            "kiegyenesítés alatt az effektcsempe nem nyithat paraméterpanelt"
        );
    }
    Ok(())
}
