//! A Szöveg csempe (#814): az export már ráírja a feliratot, ezért a csempe kapcsoló nélkül él.

use super::*;

#[test]
fn a_szoveg_csempe_alapbol_kattinthato_es_a_panelt_nyitja_814() -> Result<(), String> {
    let alap = crate::kepernyokep::racs_tesztek::TesztMappa::uj("814-csempe")?;
    let album = alap.0.join("album");
    let minta = RgbImage::from_fn(720, 500, |x, y| Rgb([(x / 4) as u8, (y / 3) as u8, 140]));
    let foto = foto_iras(&album.join("kep-0.png"), &minta, ImageFormat::Png)?;
    let py_ut = picasapy_referencia_fajl("picasapy-szerkeszto/picasapy-szerkeszto-alap.png")?;
    let py_kep = image::open(&py_ut).map_err(|h| h.to_string())?.into_rgb8();
    std::thread::spawn(move || -> Result<(), String> {
        let mut p = Proba::uj(&album, &[foto])?;
        let _ = p.rajzol();
        let cella = crate::elrendezes::cella_kiosztott_szelesseg(722.0, 144.0);
        p.dupla_kattint(272.0 + cella / 2.0, 306.0);
        p.varj("nagy kép", |p| {
            p.app.get_szerkeszto_allapot().szerkesztheto
        })?;

        // a csempe a PicasaPy-képhez mérve: a kapcsolót a próba nem állítja
        let csempe = |k: &RgbImage| image::imageops::crop_imm(k, 100, 248, 80, 64).to_image();
        let (sajat, merce) = (csempe(&p.rajzol()), csempe(&py_kep));
        let e = kepek_osszevetese(&sajat, &merce, 64)?;
        let sor = format!(
            "FELULETHUSEG: szoveg-csempe terulet=100,248,80x64 kuszob=64 eltero={}/{}\n",
            e.eltero_pixel, e.osszes_pixel
        );
        std::io::stdout()
            .write_all(sor.as_bytes())
            .map_err(|h| h.to_string())?;
        // ellenpróba: a kikapcsolt, a panel szürkéjébe halványított csempe távolabb áll a mércétől
        let halvany = RgbImage::from_fn(80, 64, |x, y| {
            let p = merce.get_pixel(x, y);
            Rgb(p
                .0
                .map(|c| (0.4_f32 * f32::from(c) + 0.6_f32 * 226.0).round() as u8))
        });
        let h = kepek_osszevetese(&sajat, &halvany, 64)?;
        assert!(e.eltero_arany() <= 0.05, "a csempe eltér: {e:?}");
        assert!(
            h.eltero_pixel > e.eltero_pixel,
            "a csempe kikapcsoltnak látszik: {e:?} / {h:?}"
        );

        p.kattint(140.0, 263.0);
        p.varj("szöveg panel", |p| {
            p.app.get_szerkeszto_allapot().aktiv_eszkoz == "text"
        })
    })
    .join()
    .map_err(|_| "a tesztszál pánikolt".to_owned())?
}
