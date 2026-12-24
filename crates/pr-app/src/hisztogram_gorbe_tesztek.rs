//! A kép után, külön érkező hisztogramgörbe felületi próbái (#716).

use super::*;

/// A csúszka húzása után a kép előbb érkezik, a görbe külön eredményben; a doboz csak a nyitott
/// kép görbéjét fogadja el.
#[test]
fn a_csuszka_huzasa_utan_a_doboz_gorbeje_frissul_716() -> Result<(), String> {
    std::thread::spawn(|| -> Result<(), String> {
        let alap = crate::kepernyokep::racs_tesztek::TesztMappa::uj("716-gorbe-felulet")?;
        let album = alap.0.join("album");
        let foto = foto_iras(&album.join("minta.png"), &meresi_minta(), ImageFormat::Png)?;
        let mut proba = Proba::uj(&album, &[foto])?;
        let _ = proba.rajzol();
        kepernyo_megnyitasa(&mut proba)?;
        proba.varj("a nyitási hisztogram megérkezik", |p| {
            p.app.get_hisztogram_kep().to_rgb8().is_some()
        })?;
        let eredeti_gorbe = hisztogram_pixelei(&proba)?;
        let kep = |p: &Proba| {
            p.app
                .get_nezo_kep()
                .to_rgb8()
                .map(|b| b.as_slice().to_vec())
        };
        let eredeti_kep = kep(&proba);
        // a görbe kapura vár: a kép nélküle is frissül, a doboz a régi görbét mutatja
        let (feloldas_ki, feloldas_be) = std::sync::mpsc::channel();
        let (elert_ki, elert_be) = std::sync::mpsc::channel();
        let munkas = proba
            .kezelo
            .szerkeszto_munkas
            .as_ref()
            .ok_or("nincs munkás")?;
        munkas.teszt_gorbe_kaput_beallit(feloldas_be, elert_ki);
        proba.huz(109.0, 350.0, 165.0, 350.0);
        proba.kezelo.utem(&proba.app);
        elert_be
            .recv_timeout(std::time::Duration::from_secs(30))
            .map_err(|h| h.to_string())?;
        proba.varj("a kép a görbe előtt frissül", |p| kep(p) != eredeti_kep)?;
        assert_eq!(hisztogram_pixelei(&proba)?, eredeti_gorbe);
        let _ = feloldas_ki.send(());
        proba.varj("a húzás utáni görbe a dobozban frissül", |p| {
            p.kezelo.szerkeszto.borrow().render_kesz()
                && hisztogram_pixelei(p).is_ok_and(|pixelek| {
                    pixelek != eredeti_gorbe
                        && lathato_kep_gorbeje(p).is_ok_and(|vart| vart == pixelek)
                })
        })?;
        assert_eq!(hisztogram_pixelei(&proba)?, lathato_kep_gorbeje(&proba)?);

        // a megnyitás előttről maradt görbe nem jelenik meg, a nyitott képé a mappaváltozás
        // miatt közben módosult sorszámmal is
        let (kep_id, (_, betoltes, kirajzolt)) = {
            let szerkeszto = proba.kezelo.szerkeszto.borrow();
            (
                szerkeszto.kep_id().ok_or("nincs nyitott kép")?,
                szerkeszto.verziok(),
            )
        };
        let gorbe = |id, verzio| Eredmeny::SzerkesztettGorbe {
            id,
            verzio,
            gorbe: hamis_hisztogram(),
        };
        let elotte = hisztogram_pixelei(&proba)?;
        erkezik(&proba, gorbe(kep_id, betoltes));
        assert_eq!(
            hisztogram_pixelei(&proba)?,
            elotte,
            "a megnyitás előtti görbe nem kerülhet a dobozba"
        );
        erkezik(&proba, gorbe(kep_id + 1, kirajzolt));
        assert_eq!(hisztogram_pixelei(&proba)?, hamis_hisztogram().rgb);
        Ok(())
    })
    .join()
    .map_err(|_| "a görbe felületi próbájának szála pánikolt".to_owned())?
}

/// Nagy fotón a Derítőfény utáni görbe és doboz a PicasaPy ugyanerről az állapotról mért
/// görbéjével és képével egyezik (`referencia/picasapy-hisztogram-nagy`).
#[test]
fn a_nagy_kep_deritofeny_utani_doboza_egyezik_a_picasapyeval_716() -> Result<(), String> {
    std::thread::spawn(|| -> Result<(), String> {
        let alap = crate::kepernyokep::racs_tesztek::TesztMappa::uj("716-nagy-felulet")?;
        let album = alap.0.join("2024-nyar");
        std::fs::create_dir_all(&album).map_err(|h| h.to_string())?;
        let ut = album.join("kep-0.png");
        let minta = picasapy_referencia_fajl("picasapy-hisztogram-nagy/minta.png")?;
        let meret = std::fs::copy(minta, &ut).map_err(|h| h.to_string())?;
        let foto = crate::munkasok::Foto {
            ut,
            meret,
            mtime_ns: 1,
        };
        let mut proba = Proba::uj(&album, &[foto])?;
        let _ = proba.rajzol();
        kepernyo_megnyitasa(&mut proba)?;
        proba.varj("a nyitási hisztogram megérkezik", |p| {
            p.app.get_hisztogram_kep().to_rgb8().is_some()
        })?;
        let nyitaskor = hisztogram_pixelei(&proba)?;
        proba
            .app
            .invoke_szerkeszto_esemeny("fill-preview".into(), 0.5);
        proba.varj("a Derítőfény görbéje megérkezik", |p| {
            p.kezelo.szerkeszto.borrow().render_kesz()
                && hisztogram_pixelei(p).is_ok_and(|pixelek| pixelek != nyitaskor)
        })?;
        let vart =
            crate::hisztogram::meresi_gorbe("picasapy-hisztogram-nagy/gorbe-derito.tsv")?;
        assert_eq!(
            hisztogram_pixelei(&proba)?,
            vart.rgb,
            "a görbe nem a PicasaPy Derítőfény utáni görbéje"
        );

        let kepernyo = proba.rajzol();
        let picasapy = image::open(picasapy_referencia_fajl(
            "picasapy-hisztogram-nagy/picasapy-hisztogram-nagy-680.png",
        )?)
        .map_err(|h| h.to_string())?
        .into_rgb8();
        let (x, y, szel, mag) = picasapy_geometria("picasapy-hisztogram-nagy", 680)?;
        let pica_rust = doboz_a_keprol(&kepernyo)?;
        assert!(
            pica_rust.0.abs_diff(x) <= GEOMETRIA_TURES
                && pica_rust.1.abs_diff(y) <= GEOMETRIA_TURES,
            "a doboz helye: PicaRust={pica_rust:?}, PicasaPy={:?}",
            (x, y, szel, mag)
        );
        let elteres = kepek_osszevetese(
            &imageops::crop_imm(&kepernyo, pica_rust.0, pica_rust.1, szel, mag).to_image(),
            &imageops::crop_imm(&picasapy, x, y, szel, mag).to_image(),
            64,
        )?;
        writeln!(
            std::io::stdout(),
            "FELULETHUSEG: hisztogram_nagy_derito terulet={},{},{szel}x{mag} kuszob=64 eltero={}/{}",
            pica_rust.0,
            pica_rust.1,
            elteres.eltero_pixel,
            elteres.osszes_pixel
        )
        .map_err(|h| h.to_string())?;
        assert!(
            elteres.eltero_arany() <= 0.05,
            "a doboz eltérése {:.2}% (küszöb 5%)",
            elteres.eltero_arany() * 100.0
        );
        Ok(())
    })
    .join()
    .map_err(|_| "a nagy képes felületi próba szála pánikolt".to_owned())?
}
