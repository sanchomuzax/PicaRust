//! A nagy nézőkép hátterének és a vágás halványításának próbái.

use super::*;

/// A festett fotó befoglaló téglalapja a megadott szín képpontjaiból.
fn szin_doboz(kep: &RgbImage, szin: Rgb<u8>) -> Option<(u32, u32, u32, u32)> {
    let mut doboz: Option<(u32, u32, u32, u32)> = None;
    for (x, y, p) in kep.enumerate_pixels() {
        if *p == szin && x >= 280 && y >= 75 {
            doboz = Some(match doboz {
                None => (x, y, x, y),
                Some((x0, y0, x1, y1)) => (x0.min(x), y0.min(y), x1.max(x), y1.max(y)),
            });
        }
    }
    doboz
}

#[test]
fn a_nezo_hattere_a_picasapy_szerinti_es_nincs_utvonal_a_foton() -> Result<(), String> {
    // A PicasaPy offscreen mérése (#608): viewerBg világos #808080, sötét #1a1a1a;
    // a képterület margója 14 px, alul 30 px (a feliratsáv helye), a festett kép
    // és a rá igazított rétegek (vágás, rács, fókuszpont, pipetta) ebből számolnak.
    let alap = crate::kepernyokep::racs_tesztek::TesztMappa::uj("608-nezo-hatter")?;
    let album = alap.0.join("album");
    let szin = Rgb([70, 110, 161]);
    let f0 = foto_iras(
        &album.join("kep-0.png"),
        &RgbImage::from_pixel(640, 480, szin),
        ImageFormat::Png,
    )?;
    let py_ut = picasapy_referencia_fajl("picasapy-szerkeszto/picasapy-szerkeszto-alap.png")?;
    let py_kep = image::open(&py_ut).map_err(|h| h.to_string())?.into_rgb8();
    let gyorstar = alap.0.join("gyorstar");
    std::thread::spawn(move || -> Result<(), String> {
        let mut p = Proba::uj(&album, &[f0])?;
        // Bélyegképszál nélkül a kérés függőben maradna, és az állapotsor a haladást írná.
        munkasok::indit_belyegkep_szalak(1, &p.kezelo.munkak, p.kezelo.eredmeny_kuldo(), &gyorstar);
        let _ = p.rajzol();
        // Valódi megnyitási út: dupla kattintás az első rácscellára.
        let cella_szel =
            crate::elrendezes::cella_kiosztott_szelesseg(1000.0 - 278.0, 144.0);
        p.dupla_kattint(272.0 + cella_szel / 2.0, 90.0 + 135.0 + 9.0 + 72.0);
        assert!(p.app.get_nezo_nyitva(), "dupla kattintásra nyíljon a néző");
        p.varj("nagy kép betöltés", |p| {
            p.app.get_szerkeszto_allapot().szerkesztheto
        })?;
        // A bélyegképek készítése alatt az állapotsor átmenetileg a haladást írja.
        p.varj("a fájlnév az állapotsorban marad", |p| {
            p.app.get_allapot().contains("kep-0.png")
        })?;
        let szurke = Rgb([128, 128, 128]);
        // Három ablakméret: a háttér mindenhol a PicasaPy középszürkéje.
        for (szel, mag) in [(1000_u32, 680_u32), (1280, 800), (800, 600)] {
            p.ablak.set_size(PhysicalSize::new(szel, mag));
            let kep = p.rajzol();
            // az alsó margó alján a képaláírás sávja áll (#610), felső éle `mag - 126`
            for (x, y) in [(285, 80), (szel - 5, 80), (285, mag - 130)] {
                assert_eq!(*kep.get_pixel(x, y), szurke, "háttér {szel}x{mag} ({x},{y})");
            }
            // Belső terület: panel és felső sáv után 14 px margó, alul 30 px.
            let belso_szel = f64::from(szel - 280 - 28);
            let belso_mag = f64::from(mag - 180 - 44);
            let skala = (belso_szel / 640.0).min(belso_mag / 480.0);
            let vart_szel = (640.0 * skala).round() as i64;
            let vart_mag = (480.0 * skala).round() as i64;
            let vart_x = 294 + ((belso_szel - vart_szel as f64) / 2.0).round() as i64;
            let vart_y = 89 + ((belso_mag - vart_mag as f64) / 2.0).round() as i64;
            let (x0, y0, x1, y1) = szin_doboz(&kep, szin).ok_or("nincs festett fotó")?;
            assert!(
                (i64::from(x0) - vart_x).abs() <= 1
                    && (i64::from(y0) - vart_y).abs() <= 1
                    && (i64::from(x1 - x0 + 1) - vart_szel).abs() <= 1
                    && (i64::from(y1 - y0 + 1) - vart_mag).abs() <= 1,
                "festett fotó {szel}x{mag}: ({x0},{y0})-({x1},{y1}), várt ({vart_x},{vart_y}) {vart_szel}x{vart_mag}"
            );
            if (szel, mag) == (1000, 680) {
                // A fotón és a margón nincs szöveg: csak háttér és fotószín állhat.
                // A pásztázás a képterület tetejétől (y=75) indul, így a korábbi
                // cím sora (y=81) is beleesik, nem csak a fotó belseje. A sávig (y=554) tart.
                for y in 75..554_u32 {
                    for x in 280..1000_u32 {
                        let px = *kep.get_pixel(x, y);
                        assert!(px == szurke || px == szin, "idegen képpont ({x},{y}): {px:?}");
                    }
                }
                // FELULETHUSEG a PicasaPy-referenciához: bal háttérsáv és a festett fotó.
                for (nev, pr_x, py_x, y, sz, mg) in [
                    ("hatter-bal", 280_u32, 280_u32, 75_u32, 14_u32, 470_u32),
                    ("margo-fent", 294, 294, 75, 692, 14),
                    ("foto", 336, 342, 89, 608, 456),
                ] {
                    let pr_resz = image::imageops::crop_imm(&kep, pr_x, y, sz, mg).to_image();
                    let py_resz = image::imageops::crop_imm(&py_kep, py_x, y, sz, mg).to_image();
                    let e = kepek_osszevetese(&pr_resz, &py_resz, 64)?;
                    println!(
                        "FELULETHUSEG: nezo-{nev} terulet={py_x},{y},{sz}x{mg} kuszob=64 eltero={}/{} arany={:.4}%",
                        e.eltero_pixel,
                        e.osszes_pixel,
                        e.eltero_arany() * 100.0
                    );
                    assert!(e.eltero_arany() < 0.05, "nezo-{nev} eltérése 5% fölött");
                }
            }
        }
        // A vágás rétege is a margós festett képre igazodik: valódi csempekattintás
        // és húzás a fotó 20-70 százalékán, a margó közben háttér marad.
        p.ablak.set_size(PhysicalSize::new(1000, 680));
        let _ = p.rajzol();
        p.kattint(59.0, 152.0);
        p.varj("vágás megnyílt", |p| {
            p.app.get_szerkeszto_allapot().aktiv_eszkoz == "crop"
        })?;
        p.huz(458.0, 180.0, 762.0, 408.0);
        assert!(
            p.app.global::<VagasAllapot>().get_sel_van(),
            "húzásra legyen vágáskijelölés a margós fotón"
        );
        let kep = p.rajzol();
        assert_eq!(*kep.get_pixel(285, 80), szurke, "a margó vágás közben is háttér");
        let sarok = *kep.get_pixel(341, 94);
        assert!(
            sarok != szin && sarok != szurke,
            "a kijelölésen kívüli fotósarok halványított: {sarok:?}"
        );
        Ok(())
    })
    .join()
    .map_err(|_| "a tesztszál pánikolt".to_owned())?
}
