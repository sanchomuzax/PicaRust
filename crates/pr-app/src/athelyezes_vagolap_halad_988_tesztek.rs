//! A beillesztés hibaablaka (`fileOpsErrorDialog`) és valódi haladási ablaka (`batchProgressDialog`, #988).

use super::*;

fn hibaablak_ok_kattintas(k: &mut Kepernyo, kep: &image::RgbImage, ablak_m: f32) -> bool {
    for sor in 1..=6 {
        let h = 78.0 + sor as f32 * 17.0;
        let y = ((ablak_m - 40.0 - h) / 2.0).ceil();
        let gomb_y = y + h - 18.0;
        let p = kep.get_pixel(650, gomb_y as u32).0;
        if p[0] > 200 && p[1] > 200 {
            k.kattint((650.0, gomb_y), &[]);
            if k.lap() == AthelyezesLap::Nincs {
                return true;
            }
        }
    }
    false
}

/// A Beillesztés hibaablaka (`fileOpsErrorDialog`): valódi hibával megnyílik, az OK gomb
/// bezárja (eltolt ablakmagasságokkal is), és az ablak kinézete a PicasaPy képével
/// (`picasapy-hiba-panel.png`) egyezik.
#[test]
#[cfg(unix)]
fn a_beillesztes_hibaablaka_valodi_hibaval_nyilik_es_picasapy_kepe() -> Eredmeny {
    let mut k = kepernyo("988-hibaablak")?;
    vagolapra(&mut k, "b.jpg", false)?;
    let cel = k.cel.clone();
    mappaba(&mut k, &cel)?;
    fs::remove_dir_all(&cel).map_err(|e| e.to_string())?;

    ctrl_billentyu(&mut k, "v");
    k.var("a hibaablak valódi hibára megnyílik", |k| {
        k.lap() == AthelyezesLap::Hiba
    })?;
    {
        let felulet = k.proba.app.global::<AthelyezesAllapot>();
        assert_eq!(felulet.get_cim().as_str(), "A fájlművelet nem sikerült");
        assert!(
            felulet.get_szoveg().contains(&*cel.to_string_lossy()),
            "a hibaüzenet megnevezi a hibás célmappát: {}",
            felulet.get_szoveg()
        );
    }
    k.utemek(2);
    let valodi_kep = pillanatkep(&k.proba)?;
    assert!(
        hibaablak_ok_kattintas(&mut k, &valodi_kep, 680.0),
        "az OK gomb valódi kattintása zárja be a hibaablakot"
    );

    // A 1 soros fileOpsErrorDialog összevetése a PicasaPy-referenciával (`picasapy-hiba-panel.png`)
    let py_ut = crate::kepernyokep::picasapy_referencia_fajl(
        "picasapy-megnyitas-ezzel/picasapy-hiba-panel.png",
    )?;
    let py = image::open(py_ut).map_err(|h| h.to_string())?.into_rgb8();
    {
        let felulet = k.proba.app.global::<AthelyezesAllapot>();
        felulet.set_cim("A fájlművelet nem sikerült".into());
        felulet.set_szoveg("Nem lehet megnyitni az alkalmazást".into());
        felulet.set_lap(AthelyezesLap::Hiba);
    }
    k.utemek(2);
    let kep = pillanatkep(&k.proba)?;
    let mut sajat = image::imageops::crop_imm(&kep, 304, 273, 392, 94).to_image();
    let mut minta = image::imageops::crop_imm(&py, 0, 1, 392, 94).to_image();
    let mut maszkolt = 0usize;
    for (x, y, p) in sajat.enumerate_pixels_mut() {
        let m = *minta.get_pixel(x, y);
        // a kerekített sarkok 2x2-es külső sarkai mögött a két próba más rácsot mutat
        let sarok = !(2..390).contains(&x) && !(2..92).contains(&y);
        let pont = slint::Rgb8Pixel::new(p.0[0], p.0[1], p.0[2]);
        let mpont = slint::Rgb8Pixel::new(m.0[0], m.0[1], m.0[2]);
        let betuszel = crate::menusor_felulet::tesztek::sajat::elsimitott_betuszel(
            pont,
            mpont,
            [0xea, 0xea, 0xea],
            [0x1c, 0x1b, 0x19],
        );
        if sarok || (!p.0.iter().zip(m.0).all(|(a, b)| a.abs_diff(b) <= 64) && betuszel) {
            *p = m;
            maszkolt += 1;
        } else {
            minta.put_pixel(x, y, m);
        }
    }
    let elteres = crate::kepernyokep::kepek_osszevetese(&sajat, &minta, 64)?;
    let osszes = elteres.osszes_pixel - maszkolt;
    let sor = format!(
        "FELULETHUSEG: beillesztes-hibaablak terulet=304,273,392x94 kuszob=64 eltero={}/{osszes} maszkolt_pixel={maszkolt}\n",
        elteres.eltero_pixel
    );
    std::io::Write::write_all(&mut std::io::stdout(), sor.as_bytes()).map_err(|h| h.to_string())?;
    assert!(
        elteres.eltero_pixel * 20 <= osszes,
        "a hibaablak eltérése 5% fölött: {sor}"
    );

    // ±5 px ablakmagasságon az OK gomb ugyanúgy kattintható és bezárja a hibaablakot
    for &mag in &[675u32, 685u32] {
        k.proba.ablak.set_size(slint::PhysicalSize::new(1000, mag));
        k.proba.kezelo.athelyezes.szakasz = super::super::Szakasz::Lezaras;
        {
            let felulet = k.proba.app.global::<AthelyezesAllapot>();
            felulet.set_cim("A fájlművelet nem sikerült".into());
            felulet.set_szoveg("Nem lehet megnyitni az alkalmazást".into());
            felulet.set_lap(AthelyezesLap::Hiba);
        }
        k.utemek(2);
        let mut puffer = vec![slint::Rgb8Pixel::default(); 1000 * mag as usize];
        k.proba.ablak.request_redraw();
        k.proba.ablak.draw_if_needed(|rajzolo| {
            rajzolo.render(&mut puffer, 1000);
        });
        let h = 95.0_f32;
        let y = ((mag as f32 - 40.0 - h) / 2.0).ceil();
        let gomb_y = y + h - 18.0;
        let ablak = k.proba.app.window();
        let pont = slint::LogicalPosition::new(650.0, gomb_y);
        ablak.dispatch_event(slint::platform::WindowEvent::PointerMoved { position: pont });
        ablak.dispatch_event(slint::platform::WindowEvent::PointerPressed {
            position: pont,
            button: slint::platform::PointerEventButton::Left,
        });
        ablak.dispatch_event(slint::platform::WindowEvent::PointerReleased {
            position: pont,
            button: slint::platform::PointerEventButton::Left,
        });
        k.utemek(2);
        assert_eq!(
            k.lap(),
            AthelyezesLap::Nincs,
            "{mag} px magasságon az OK gomb nem zárt"
        );
    }
    Ok(())
}

/// Valódi több fájlos másoláskor megnyílik a haladás ablaka (`AthelyezesLap::Halad`) a
/// másolási címmel, célúttal és előrehaladási számlálóval.
#[test]
fn masolasnal_a_halad_ablak_nyilik_es_masolas_szoveget_mutat() -> Eredmeny {
    static KAPU: std::sync::Mutex<Option<std::sync::mpsc::Receiver<()>>> =
        std::sync::Mutex::new(None);
    static ELINDULT: std::sync::Mutex<Option<std::sync::mpsc::Sender<()>>> =
        std::sync::Mutex::new(None);
    static LEPES: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);

    fn teszt_masol(forras: &Path, cel: &Path) -> std::io::Result<()> {
        let sorszam = LEPES.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
        if sorszam > 0 {
            if let Some(ki) = ELINDULT
                .lock()
                .map_err(|_| std::io::Error::other("lock"))?
                .as_ref()
            {
                let _ = ki.send(());
            }
            if let Some(be) = KAPU
                .lock()
                .map_err(|_| std::io::Error::other("lock"))?
                .as_ref()
            {
                let _ = be.recv();
            }
        }
        fs::copy(forras, cel).map(|_| ())
    }

    let mut k = kepernyo("988-halad-masolas")?;
    let mut muveletek = crate::athelyezes::Muveletek::valodi();
    muveletek.masol = teszt_masol;
    k.proba.kezelo.athelyezes.masolas_teszt_muveletek = Some(muveletek);

    let (enged_ki, enged_be) = std::sync::mpsc::channel();
    let (kesz_ki, kesz_be) = std::sync::mpsc::channel();
    LEPES.store(0, std::sync::atomic::Ordering::SeqCst);
    *KAPU.lock().map_err(|e| e.to_string())? = Some(enged_be);
    *ELINDULT.lock().map_err(|e| e.to_string())? = Some(kesz_ki);

    let utak = [
        k.forras.join("a 1.jpg"),
        k.forras.join("b.jpg"),
        k.forras.join("c.jpg"),
    ];
    {
        let felulet = k.proba.app.global::<AthelyezesAllapot>();
        let lista = utak
            .iter()
            .map(|u| u.to_string_lossy().into_owned().into())
            .collect::<Vec<_>>();
        felulet.set_fajl_vagolap_utak(ModelRc::new(VecModel::from(lista)));
        felulet.set_fajl_vagolap_vagas(false);
    }
    let cel = k.cel.clone();
    mappaba(&mut k, &cel)?;
    ctrl_billentyu(&mut k, "v");
    k.var("a másolás megerősítése megnyílik", |k| {
        k.lap() == AthelyezesLap::Megerosites
    })?;
    k.valaszol(ATHELYEZES_GOMB);

    kesz_be
        .recv_timeout(Duration::from_secs(5))
        .map_err(|e| format!("a 2. fájl másolása nem indult el: {e}"))?;
    k.var("a haladás ablaka az 1/3 fájlnál látszik", |k| {
        k.lap() == AthelyezesLap::Halad
            && k.proba
                .app
                .global::<AthelyezesAllapot>()
                .get_szamlalo()
                .starts_with("3 / 1 fájl másolása")
    })?;
    {
        let felulet = k.proba.app.global::<AthelyezesAllapot>();
        assert_eq!(felulet.get_cim().as_str(), "Fájlok másolása");
        assert_eq!(
            felulet.get_cel_szoveg().as_str(),
            format!("Fájlok másolása ide: {}", cel.display())
        );
    }

    enged_ki.send(()).map_err(|e| e.to_string())?;
    kesz_be
        .recv_timeout(Duration::from_secs(5))
        .map_err(|e| format!("a 3. fájl másolása nem indult el: {e}"))?;
    k.var("a haladás ablaka a 2/3 fájlnál is frissül", |k| {
        k.lap() == AthelyezesLap::Halad
            && k.proba
                .app
                .global::<AthelyezesAllapot>()
                .get_szamlalo()
                .starts_with("3 / 2 fájl másolása")
    })?;

    enged_ki.send(()).map_err(|e| e.to_string())?;
    k.var(
        "mindhárom másolat elkészül és a haladás bezárul",
        |k| {
            k.lap() == AthelyezesLap::Nincs
                && k.cel.join("a 1.jpg").is_file()
                && k.cel.join("b.jpg").is_file()
                && k.cel.join("c.jpg").is_file()
        },
    )?;
    *KAPU.lock().map_err(|e| e.to_string())? = None;
    *ELINDULT.lock().map_err(|e| e.to_string())? = None;
    Ok(())
}
