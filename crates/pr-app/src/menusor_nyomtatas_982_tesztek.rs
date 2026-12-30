//! A Nyomtatás menüpont és gyorsbillentyű első bekötési próbái (#982).

use slint::ComponentHandle;
use slint::{PhysicalSize, Rgb8Pixel};
use std::cell::Cell;
use std::fs;
use std::io::Write;
use std::path::Path;
use std::rc::Rc;

#[test]
fn a_fajl_nyomtatas_menuponthoz_valodi_parancs_tartozik() {
    assert!(
        crate::menusor_felulet::tetel_parancsa("menuFilePrint").is_some(),
        "a Fájl ▸ Nyomtatás menüpontnak parancsot kell nyitnia"
    );
}

#[test]
fn a_kijeloles_engedelyezi_a_talca_nyomtatas_gombjat() -> Result<(), String> {
    let proba = super::Proba::uj()?;
    let global = proba.app.global::<crate::NyomtatasAllapot>();
    assert!(!global.get_engedelyezett(), "kijelölés nélkül tiltott");
    proba.app.set_van_foto_kijeloles(true);
    proba.rajz();
    assert!(global.get_engedelyezett(), "fotókijelölésnél engedélyezett");
    proba.app.set_van_foto_kijeloles(false);
    proba.rajz();
    assert!(!global.get_engedelyezett(), "a kijelölés törlése letiltja");
    Ok(())
}

#[test]
fn menubol_ctrl_p_es_talcarol_valodi_esemeny_nyitja_a_parbeszedet() -> Result<(), String> {
    let proba = super::Proba::uj()?;
    proba.app.set_van_kijeloles(true);
    proba.app.set_van_foto_kijeloles(true);
    proba.rajz();
    let global = proba.app.global::<crate::NyomtatasAllapot>();
    assert!(global.get_engedelyezett(), "kijelöléssel engedélyezett");
    let nyitasok = Rc::new(Cell::new(0));
    let jegyzet = Rc::clone(&nyitasok);
    let gyenge = proba.app.as_weak();
    global.on_nyitas_kerve(move || {
        jegyzet.set(jegyzet.get() + 1);
        if let Some(app) = gyenge.upgrade() {
            app.global::<crate::NyomtatasAllapot>().set_nyitva(true);
        }
    });

    let fajl = proba.menut_nyit(0)?;
    let nyomtatas = proba.keresd(&fajl, "menuFilePrint")?;
    proba.sorra_kattint(&nyomtatas);
    assert!(
        global.get_nyitva(),
        "az egérrel választott Fájl ▸ Nyomtatás megnyit"
    );
    assert_eq!(nyitasok.get(), 1);

    global.set_nyitva(false);
    proba.billentyuzik("Ctrl+P")?;
    assert!(global.get_nyitva(), "a Ctrl+P megnyit");
    assert_eq!(nyitasok.get(), 2);

    global.set_nyitva(false);
    let meret = proba.ablak.size();
    let talca_x = (meret.width as f32 * 0.365).round() + 140.0 + 1.0 + 53.0 / 2.0;
    let talca_y = meret.height as f32 - 105.0 + 14.0 + 46.0 + 18.0;
    proba.kattint(talca_x, talca_y);
    assert!(global.get_nyitva(), "a tálca Nyomtatás gombja megnyit");
    assert_eq!(nyitasok.get(), 3);
    Ok(())
}

#[test]
fn a_parbeszed_gombjai_egerrel_modositjak_a_nyomtatasi_allapotot() -> Result<(), String> {
    let proba = super::Proba::uj_magassag(800)?;
    proba.app.set_van_kijeloles(true);
    proba.app.set_van_foto_kijeloles(true);
    let global = proba.app.global::<crate::NyomtatasAllapot>();
    let menu_magassag = proba.app.global::<crate::MenuAllapot>().get_magassag();
    let felso = menu_magassag;
    let gyenge = proba.app.as_weak();
    let cel = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../.tmp")
        .join(format!("nyomtatas-982-valaszto-{}.pdf", std::process::id()));
    global.on_pdf_tallozas_kerve(move || {
        if let Some(app) = gyenge.upgrade() {
            app.global::<crate::NyomtatasAllapot>()
                .set_pdf_ut(cel.to_string_lossy().into_owned().into());
        }
    });
    let nyomtatasi_keresek = Rc::new(Cell::new(0));
    let keresek = Rc::clone(&nyomtatasi_keresek);
    global.on_nyomtatas_kerve(move || keresek.set(keresek.get() + 1));
    global.set_nyitva(true);
    global.set_fotok_db(2);
    global.set_peldany(1);
    global.set_lap_db(2);
    global.set_meret_index(4);
    global.set_elonezet_index(0);
    global.set_lapkitolto(true);

    proba.kattint(217.0, felso + 238.0);
    assert_eq!(
        global.get_peldany(),
        2,
        "a plusz gomb növeli a példányszámot"
    );
    proba.kattint(159.0, felso + 238.0);
    assert_eq!(
        global.get_peldany(),
        1,
        "a mínusz gomb csökkenti a példányszámot"
    );
    proba.kattint(121.0, felso + 407.0);
    assert_eq!(
        global.get_elonezet_index(),
        1,
        "a következő lap gombja lapoz"
    );
    proba.kattint(43.0, felso + 407.0);
    assert_eq!(
        global.get_elonezet_index(),
        0,
        "az előző lap gombja visszalapoz"
    );
    proba.kattint(14.0, felso + 702.0);
    assert!(!global.get_lapkitolto(), "a teljes kép rádiógombja vált");
    proba.kattint(140.0, felso + 702.0);
    assert!(global.get_lapkitolto(), "a lapkitöltés rádiógombja vált");
    proba.kattint(108.0, felso + 200.0);
    assert_eq!(
        global.get_meret_index(),
        0,
        "a méretgomb az első fotóméretet választja"
    );
    proba.kattint(953.0, felso + 632.0);
    assert!(
        !global.get_pdf_ut().is_empty(),
        "a Tallózás gomb beállítja a PDF célját"
    );
    proba.kattint(884.0, 773.0);
    assert_eq!(
        nyomtatasi_keresek.get(),
        1,
        "a Nyomtatás gomb kiadja a kérést"
    );
    proba.kattint(958.0, 773.0);
    assert!(!global.get_nyitva(), "a Bezárás gomb bezárja az ablakot");
    Ok(())
}

#[test]
fn a_nyomtatas_ablaka_picasapyval_egyezik_harom_magassagban() -> Result<(), String> {
    let proba = super::Proba::uj()?;
    let ablak = &proba.ablak;
    let app = &proba.app;
    app.set_van_kijeloles(true);
    app.set_van_foto_kijeloles(true);
    let global = app.global::<crate::NyomtatasAllapot>();
    global.set_nyitva(true);
    global.set_fotok_db(1);
    global.set_peldany(1);
    global.set_meret_index(4);
    global.set_lap_db(1);
    global.set_elonezet_index(0);
    global.set_lapkitolto(true);
    let munkamappa = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../.tmp")
        .join(format!("nyomtatas-982-kepernyo-{}", std::process::id()));
    fs::create_dir_all(&munkamappa).map_err(|hiba| hiba.to_string())?;

    for magassag_elteres in [-5i32, 0, 5] {
        let magassag = u32::try_from(800 + magassag_elteres).map_err(|hiba| hiba.to_string())?;
        ablak.set_size(PhysicalSize::new(1280, magassag));
        slint::platform::update_timers_and_animations();
        let kep = nyomtatas_kepernyokep(ablak, 1280, magassag);
        let kimenet = munkamappa.join(format!("magassag-{magassag_elteres:+}.png"));
        kep.save(&kimenet).map_err(|hiba| hiba.to_string())?;
        let referencia = crate::kepernyokep::picasapy_referencia_fajl(&format!(
            "picasapy-nyomtatas-982/magassag-{magassag_elteres:+}.png"
        ))?;
        let meres = crate::kepernyokep::png_osszevetese(&kimenet, &referencia, 64)?;
        let sor = format!(
            "FELULETHUSEG: nyomtatas-982 terulet=0,0,1280x{magassag} kuszob=64 eltero={}/{}\n",
            meres.eltero_pixel, meres.osszes_pixel
        );
        std::io::stdout()
            .write_all(sor.as_bytes())
            .map_err(|hiba| hiba.to_string())?;
        assert!(meres.eltero_arany() <= 0.05, "{sor}");
        if magassag_elteres != 0 {
            continue;
        }
    }
    fs::remove_dir_all(&munkamappa).map_err(|hiba| hiba.to_string())?;
    Ok(())
}

fn nyomtatas_kepernyokep(
    ablak: &slint::platform::software_renderer::MinimalSoftwareWindow,
    szelesseg: u32,
    magassag: u32,
) -> image::RgbImage {
    let mut puffer = vec![Rgb8Pixel::default(); szelesseg as usize * magassag as usize];
    ablak.request_redraw();
    ablak.draw_if_needed(|rajzolo| {
        rajzolo.render(&mut puffer, szelesseg as usize);
    });
    image::RgbImage::from_fn(szelesseg, magassag, |x, y| {
        let pixel = puffer[y as usize * szelesseg as usize + x as usize];
        image::Rgb([pixel.r, pixel.g, pixel.b])
    })
}
