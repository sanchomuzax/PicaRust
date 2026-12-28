//! A néző azonnali állapotfrissítése és a két helyi menü élő forgatósorai (#987).
use super::*;
use slint::Model;

const NEZO_KOZEP: (f32, f32) = (500.0, 345.0);

fn negyedes_minta() -> RgbImage {
    RgbImage::from_fn(96, 72, |x, y| match (x < 48, y < 36) {
        (true, true) => image::Rgb([220, 30, 40]),
        (false, true) => image::Rgb([30, 200, 50]),
        (true, false) => image::Rgb([40, 60, 220]),
        (false, false) => image::Rgb([220, 190, 30]),
    })
}

fn kozepsoszinu(proba: &Proba) -> Result<[u8; 3], String> {
    let cella = proba
        .app
        .get_nezo_filmszalag()
        .row_data(3)
        .ok_or("hiányzik a filmszalag középső cellája")?;
    let kep = cella
        .kep
        .to_rgb8()
        .ok_or("a középső bélyegkép még nem kész")?;
    if kep.width() < 4 || kep.height() < 4 {
        return Err(format!(
            "túl kicsi középső bélyegkép: {}x{}",
            kep.width(),
            kep.height()
        ));
    }
    let x = kep.width() / 4;
    let y = kep.height() / 4;
    let offset = ((y * kep.width() + x) * 3) as usize;
    let b = kep.as_bytes();
    Ok([b[offset], b[offset + 1], b[offset + 2]])
}

fn negyedes_600x400() -> RgbImage {
    RgbImage::from_fn(600, 400, |x, y| match (x < 300, y < 200) {
        (true, true) => image::Rgb([230, 20, 20]),
        (false, true) => image::Rgb([20, 200, 20]),
        (true, false) => image::Rgb([20, 20, 230]),
        (false, false) => image::Rgb([230, 220, 20]),
    })
}

fn huz(proba: &mut Proba, x1: f32, y1: f32, x2: f32, y2: f32) {
    proba
        .app
        .window()
        .dispatch_event(WindowEvent::PointerPressed {
            position: LogicalPosition::new(x1, y1),
            button: PointerEventButton::Left,
        });
    proba
        .app
        .window()
        .dispatch_event(WindowEvent::PointerMoved {
            position: LogicalPosition::new(x2, y2),
        });
    utemek(proba, 1);
    proba
        .app
        .window()
        .dispatch_event(WindowEvent::PointerReleased {
            position: LogicalPosition::new(x2, y2),
            button: PointerEventButton::Left,
        });
    utemek(proba, 2);
}

fn kurzort_kivezet(proba: &mut Proba) {
    proba.ablak.dispatch_event(WindowEvent::PointerMoved {
        position: LogicalPosition::new(950.0, 650.0),
    });
    utemek(proba, 2);
}

#[test]
fn a_nezoi_tukrozes_a_filmszalagot_frissiti_a_nagy_kepet_nem() -> Eredmeny {
    let mut k = kornyezet_felkeszitve("987-nezo-azonnal", &["nezo_tukrozes"], |lib| {
        let kep = image::DynamicImage::ImageRgb8(negyedes_minta());
        kep.save(lib.join("nezo_tukrozes/a.jpg"))
            .map_err(|hiba| hiba.to_string())
    })?;
    k.nezoben("nezo_tukrozes")?;
    belyegkepekkel(&k.proba, &k.gyorstar);
    var(&mut k.proba, "az eredeti bélyegkép betöltése", |p| {
        kozepsoszinu(p).is_ok_and(|szin| u16::from(szin[0]) > u16::from(szin[1]) * 2)
    })?;
    let nagy_kep = k
        .proba
        .app
        .get_nezo_kep()
        .to_rgb8()
        .ok_or("a nagy kép puffere hiányzik")?
        .as_bytes()
        .to_vec();
    nyom(&mut k.proba, "ctrl+shift+h");
    k.varj_mintara("nezo_tukrozes")?;
    var(
        &mut k.proba,
        "a filmszalag bélyegképének tükrözése",
        |p| kozepsoszinu(p).is_ok_and(|szin| u16::from(szin[1]) > u16::from(szin[0]) * 2),
    )?;
    assert_eq!(
        k.proba
            .app
            .get_nezo_kep()
            .to_rgb8()
            .ok_or("a nagy kép puffere eltűnt")?
            .as_bytes(),
        nagy_kep,
        "a PicasaPy a nagy nézőképen nem tükrözi a képet"
    );
    Ok(())
}

#[test]
fn a_nezoi_csillagallapot_azonnal_frissul() -> Eredmeny {
    let mut k = kornyezet("987-nezo-csillag-azonnal", &["nezo_csillag_f4"])?;
    k.nezoben("nezo_csillag_f4")?;
    let csillag = k.proba.app.global::<GyorsNezoAllapot>();
    assert!(!csillag.get_csillagos(), "a kiinduló kép nem csillagos");
    nyom(&mut k.proba, "f4");
    k.varj_mintara("nezo_csillag_f4")?;
    var(&mut k.proba, "a nézett kép csillagállapota", |p| {
        p.app.global::<GyorsNezoAllapot>().get_csillagos()
    })
}

/// Egy menüsor szövegének bal és jobb széle és képpontjainak száma a sáv képén.
fn szoveg_merete(sav: &RgbImage, teteje: u32) -> Option<(u32, u32, u32)> {
    const SOR_MAG: u32 = 27;
    let hatter = *sav.get_pixel(0, teteje + 3);
    let mut szoveg: Option<(u32, u32, u32)> = None;
    for y in teteje + 1..(teteje + 1 + SOR_MAG).min(sav.height()) {
        for x in 0..sav.width() {
            let pixel = sav.get_pixel(x, y);
            if (0..3).any(|szin| pixel[szin].abs_diff(hatter[szin]) > 64) {
                let (bal, jobb, darab) = szoveg.unwrap_or((x, x, 0));
                szoveg = Some((bal.min(x), jobb.max(x), darab + 1));
            }
        }
    }
    szoveg
}

fn menu_sor_kivagasa(
    proba: &Proba,
    azonosito: &str,
    kep: &RgbImage,
    referencia: &RgbImage,
    (ref_x, ref_y, ref_szel): (u32, u32, u32),
    nev: &str,
) -> Eredmeny {
    let (panel, forgatas_sor, tiltott) = menutetel(proba, azonosito)?;
    assert!(!tiltott, "a {azonosito} sor kijelölt képnél élő");
    let menu = proba.app.global::<MenuAllapot>().get_panelek();
    let panel_adat = menu.row_data(panel).ok_or("a helyi menüpanel hiányzik")?;
    let tetelek = &panel_adat.tetelek;
    let jobbra = tetelek
        .iter()
        .position(|tetel| {
            tetel.azonosito == "contextMenuRotateRight"
                || tetel.azonosito == "viewerMenuRotateRight"
        })
        .ok_or("a forgatás jobbra sora hiányzik")?;
    if jobbra != forgatas_sor {
        return Err(format!(
            "a mért {azonosito} sor indexe eltér: {forgatas_sor} != {jobbra}"
        ));
    }
    let balra_forgat = tetelek
        .iter()
        .position(|tetel| {
            tetel.azonosito == "contextMenuRotateLeft" || tetel.azonosito == "viewerMenuRotateLeft"
        })
        .ok_or("a forgatás balra sora hiányzik")?;
    let felso = (0..forgatas_sor)
        .rev()
        .find(|&sor| tetelek.row_data(sor).is_some_and(|tetel| !tetel.elvalaszto))
        .ok_or("hiányzik a felső szomszédos menüsor")?;
    let also = (balra_forgat + 1..tetelek.row_count())
        .find(|&sor| tetelek.row_data(sor).is_some_and(|tetel| !tetel.elvalaszto))
        .ok_or("hiányzik az alsó szomszédos menüsor")?;
    let rajzolt = proba.menupontok.borrow();
    let geometria = |sor: usize| {
        rajzolt
            .iter()
            .find(|(p, s, ..)| *p == panel as i32 && *s == sor as i32)
            .map(|(_, _, x, y, w, h)| (*x, *y, *w, *h))
    };
    let (x, y, szel, _) = geometria(felso).ok_or("a felső szomszédos sor nem rajzolódott ki")?;
    let (_, alja, _, mag) = geometria(also).ok_or("az alsó szomszédos sor nem rajzolódott ki")?;
    let mag = (alja + mag - y).round() as u32;
    let mut forgatas_tetejei = Vec::new();
    for sor in [forgatas_sor, balra_forgat] {
        let (_, sor_y, ..) = geometria(sor).ok_or("a forgatás sora nem rajzolódott ki")?;
        forgatas_tetejei.push((sor_y - y).round() as u32);
    }
    // a feliratok a menü bal, a billentyűnevek a jobb széléhez igazodnak; a két menü szélessége a
    // betűk kerekítése miatt 1 képponttal eltérhet, ezért a két oszlop a saját széléhez mérve
    let menu_x = x.round() as u32;
    let bal = szel.round() as u32 - 82;
    for (oszlop, sajat_x, picasapy_x, sav_szel) in [
        ("felirat", menu_x + 2, ref_x + 2, bal.min(ref_szel - 82)),
        (
            "billentyu",
            menu_x + szel.round() as u32 - 80,
            ref_x + ref_szel - 80,
            78,
        ),
    ] {
        let picasapy = crop_imm(referencia, picasapy_x, ref_y, sav_szel, mag).to_image();
        let mut legjobb: Option<(u32, crate::kepernyokep::KepElteres)> = None;
        for eltol in [0, -1, 1] {
            let sav_y = (y.round() as i32 + eltol) as u32;
            let sajat = crop_imm(kep, sajat_x, sav_y, sav_szel, mag).to_image();
            let elteres = kepek_osszevetese(&sajat, &picasapy, 64)?;
            if legjobb
                .as_ref()
                .is_none_or(|(_, eddigi)| elteres.eltero_pixel < eddigi.eltero_pixel)
            {
                legjobb = Some((sav_y, elteres));
            }
        }
        let (sav_y, elteres) = legjobb.ok_or("nem készült menükép-összevetés")?;
        let sor = format!(
            "FELULETHUSEG: {nev}-{oszlop} terulet={sajat_x},{sav_y},{sav_szel}x{mag} kuszob=64 eltero={}/{}",
            elteres.eltero_pixel, elteres.osszes_pixel
        );
        std::io::stdout()
            .write_all(format!("{sor}\n").as_bytes())
            .map_err(|hiba| hiba.to_string())?;
        assert!(elteres.eltero_pixel * 20 <= elteres.osszes_pixel, "{sor}");
        // az élsimítás eltérése nagyobb egy hiányzó feliraténál, ezért a két forgatósor szövege
        // külön is mérve: a két széle 1 képpontra, a mennyisége arányra egyezzen
        let sajat = crop_imm(kep, sajat_x, sav_y, sav_szel, mag).to_image();
        let arany = if oszlop == "felirat" { 10 } else { 25 };
        for &teteje in &forgatas_tetejei {
            let meretek = [&sajat, &picasapy].map(|sav| szoveg_merete(sav, teteje));
            let [Some(mienk), Some(vart)] = meretek else {
                return Err(format!("{sor}: nincs szöveg a {teteje}. képpontsornál"));
            };
            assert!(
                mienk.0.abs_diff(vart.0) <= 1
                    && mienk.1.abs_diff(vart.1) <= 1
                    && mienk.2.abs_diff(vart.2) * 100 <= vart.2 * arany,
                "{sor}, {teteje}: {mienk:?}, a PicasaPy: {vart:?}"
            );
        }
    }
    Ok(())
}

#[test]
fn a_racs_helyi_menu_eloforgatosorai_picasapyval_egyeznek() -> Eredmeny {
    let mut racs = kornyezet("987-menu-racs", &["csillag_menu"])?;
    for magassag in [675, 680, 685] {
        racs_menu_magassag_merese(&mut racs, magassag)?;
    }
    Ok(())
}

#[test]
fn a_nezo_helyi_menu_eloforgatosorai_picasapyval_egyeznek() -> Eredmeny {
    let mut nezo = kornyezet("987-menu-nezo", &["csillag_menu"])?;
    nezo.nezoben("csillag_menu")?;
    for magassag in [675, 680, 685] {
        nezo_menu_magassag_merese(&mut nezo, magassag)?;
    }
    Ok(())
}

fn racs_menu_magassag_merese(k: &mut Kornyezet, magassag: u32) -> Eredmeny {
    k.proba
        .ablak
        .set_size(slint::PhysicalSize::new(1000, magassag));
    utemek(&mut k.proba, 2);
    let mappa = k.mappa("csillag_menu");
    kijelol(&mut k.proba, &mappa, A)?;
    let id = idk(&k.proba, &mappa, A)?[0];
    let pont = k.proba.cella_kozepe(id)?;
    k.proba.menupontok.borrow_mut().clear();
    helyi_nyit(&mut k.proba, pont);
    kurzort_kivezet(&mut k.proba);
    let racs = ablakkep(&k.proba)?;
    let racs_ref = picasapy_referencia_fajl("picasapy-vissza-873/racs-menu.png")?;
    let racs_ref = image::open(racs_ref)
        .map_err(|hiba| hiba.to_string())?
        .into_rgb8();
    menu_sor_kivagasa(
        &k.proba,
        "contextMenuRotateRight",
        &racs,
        &racs_ref,
        (321, 246, 278),
        &format!("kep-helyi-menu-forgatas-szomszedok-{magassag}"),
    )?;
    k.proba.app.global::<MenuAllapot>().invoke_zarj();
    utemek(&mut k.proba, 2);
    Ok(())
}

fn nezo_menu_magassag_merese(k: &mut Kornyezet, magassag: u32) -> Eredmeny {
    k.proba
        .ablak
        .set_size(slint::PhysicalSize::new(1000, magassag));
    utemek(&mut k.proba, 2);
    k.proba.menupontok.borrow_mut().clear();
    helyi_nyit(&mut k.proba, NEZO_KOZEP);
    kurzort_kivezet(&mut k.proba);
    let nezo = ablakkep(&k.proba)?;
    let nezo_ref = picasapy_referencia_fajl("picasapy-vissza-873/nezo-menu.png")?;
    let nezo_ref = image::open(nezo_ref)
        .map_err(|hiba| hiba.to_string())?
        .into_rgb8();
    menu_sor_kivagasa(
        &k.proba,
        "viewerMenuRotateRight",
        &nezo,
        &nezo_ref,
        (641, 188, 211),
        &format!("nezo-helyi-menu-forgatas-szomszedok-{magassag}"),
    )?;
    k.proba.app.global::<MenuAllapot>().invoke_zarj();
    utemek(&mut k.proba, 2);
    Ok(())
}

/// Nyitott vágás mellett a billentyűs forgatás után a nagy kép ugyanúgy áll, mint a PicasaPy-ban
/// (`vagas_forgatas.png`, 1013x680: a PicasaPy főablakának legkisebb szélessége).
#[test]
fn nyitott_vagasnal_a_forgatas_a_nagy_kepen_is_latszik() -> Eredmeny {
    let mut k = kornyezet_felkeszitve("987-vagas-kep", &["forgatas_jobbra"], |lib| {
        let kep = RgbImage::from_fn(320, 240, |x, _| {
            image::Rgb(if x < 160 {
                [230, 20, 20]
            } else {
                [20, 20, 230]
            })
        });
        kep.save(lib.join("forgatas_jobbra").join("a.jpg"))
            .map_err(|hiba| hiba.to_string())
    })?;
    k.proba.ablak.set_size(slint::PhysicalSize::new(1013, 680));
    utemek(&mut k.proba, 2);
    k.nezoben_kep("forgatas_jobbra", "a.jpg")?;
    var(&mut k.proba, "a nézett kép betöltése", |p| {
        p.app.get_nezo_kep().size().width > 0
    })?;
    k.proba.kattint(59.0, 152.0, &[]);
    var(&mut k.proba, "a nyitott vágás", |p| {
        p.app.get_szerkeszto_allapot().aktiv_eszkoz == "crop"
    })?;
    nyom(&mut k.proba, "ctrl+r");
    var(&mut k.proba, "a forgatott nagy kép", |p| {
        p.app.get_nezo_forgatas() == 1
    })?;

    let fajl = picasapy_referencia_fajl("picasapy-forgatas-csillag/vagas_forgatas.png")?;
    let picasapy = image::open(fajl)
        .map_err(|hiba| hiba.to_string())?
        .to_rgb8();
    // a fotóterület: a panel mellett, a felső sáv alatt, a képaláírás sávja fölött
    let (x, y, szel, mag) = (282, 76, 730, 477);
    let sajat = crop_imm(&ablakkep(&k.proba)?, x, y, szel, mag).to_image();
    let minta = crop_imm(&picasapy, x, y, szel, mag).to_image();
    let elteres = kepek_osszevetese(&sajat, &minta, 64)?;
    let sor = format!(
        "FELULETHUSEG: nezo-vagas-forgatas-billentyuvel terulet={x},{y},{szel}x{mag} kuszob=64 eltero={}/{}",
        elteres.eltero_pixel, elteres.osszes_pixel
    );
    std::io::stdout()
        .write_all(format!("{sor}\n").as_bytes())
        .map_err(|hiba| hiba.to_string())?;
    assert!(elteres.eltero_pixel * 20 <= elteres.osszes_pixel, "{sor}");
    Ok(())
}

/// A nézőben a nagy kép Ctrl+Shift+H után is ugyanúgy áll, mint a futó PicasaPy-ban (`nezo_tukrozes.png`).
#[test]
fn a_nezo_nagy_kep_tukrozes_utan_picasapyval_egyezik() -> Eredmeny {
    let mut k = kornyezet_felkeszitve("987-nezo-tukrozes-kep", &["nezo_tukrozes"], |lib| {
        let kep = image::DynamicImage::ImageRgb8(negyedes_600x400());
        for nev in AB {
            kep.save(lib.join("nezo_tukrozes").join(nev))
                .map_err(|h| h.to_string())?;
        }
        Ok(())
    })?;
    k.nezoben_kep("nezo_tukrozes", "b.jpg")?;
    var(&mut k.proba, "a nagy kép betöltése", |p| {
        p.app.get_nezo_kep().size().width > 0
    })?;
    nyom(&mut k.proba, "ctrl+shift+h");
    let mappa = k.mappa("nezo_tukrozes");
    varj_inire(
        &mut k.proba,
        &mappa,
        Some("[b.jpg]\r\nflipped=flipped(1)\r\n"),
    )?;
    utemek(&mut k.proba, 3);
    let fajl = picasapy_referencia_fajl("picasapy-forgatas-csillag/nezo_tukrozes.png")?;
    let picasapy = image::open(fajl).map_err(|h| h.to_string())?.to_rgb8();
    let (x, y, szel, mag) = (294, 89, 692, 456);
    let sajat = crop_imm(&ablakkep(&k.proba)?, x, y, szel, mag).to_image();
    let minta = crop_imm(&picasapy, x, y, szel, mag).to_image();
    let elteres = kepek_osszevetese(&sajat, &minta, 64)?;
    let sor = format!(
        "FELULETHUSEG: nezo-tukrozes-nagykep terulet={x},{y},{szel}x{mag} kuszob=64 eltero={}/{}",
        elteres.eltero_pixel, elteres.osszes_pixel
    );
    std::io::stdout()
        .write_all(format!("{sor}\n").as_bytes())
        .map_err(|h| h.to_string())?;
    assert!(elteres.eltero_pixel * 20 <= elteres.osszes_pixel, "{sor}");
    Ok(())
}

/// Nyitott vágásnál megrajzolt kijelöléssel, Ctrl+R után a kijelölés és a kép ugyanúgy
/// áll, mint a PicasaPy-ban (`vagas_kijeloles_forgatva.png`).
#[test]
fn nyitott_vagasnal_a_megrajzolt_kijeloles_forgatas_utan_picasapyval_egyezik() -> Eredmeny {
    let mut k = kornyezet_felkeszitve("987-vagas-kijeloles", &["forgatas_jobbra"], |lib| {
        image::DynamicImage::ImageRgb8(negyedes_600x400())
            .save(lib.join("forgatas_jobbra").join("a.jpg"))
            .map_err(|h| h.to_string())
    })?;
    k.proba.ablak.set_size(slint::PhysicalSize::new(1013, 680));
    utemek(&mut k.proba, 2);
    k.nezoben_kep("forgatas_jobbra", "a.jpg")?;
    var(&mut k.proba, "a nézett kép betöltése", |p| {
        p.app.get_nezo_kep().size().width > 0
    })?;
    k.proba.kattint(59.0, 152.0, &[]);
    var(&mut k.proba, "a nyitott vágás", |p| {
        p.app.get_szerkeszto_allapot().aktiv_eszkoz == "crop"
    })?;
    let cw = 1013.0_f32 - 280.0 - 28.0;
    let ch = 680.0_f32 - 29.0 - 105.0 - 46.0 - 44.0;
    let skala = (cw / 600.0).min(ch / 400.0);
    let fw = (600.0 * skala).round();
    let fh = (400.0 * skala).round();
    let fx = 294.0 + (cw - fw) / 2.0;
    let fy = 89.0 + (ch - fh) / 2.0;
    huz(
        &mut k.proba,
        fx + fw * 0.1,
        fy + fh * 0.1,
        fx + fw * 0.5,
        fy + fh * 0.6,
    );
    let vagas = k.proba.app.global::<crate::VagasAllapot>();
    assert!(vagas.get_sel_van(), "a vágási kijelölés nem rajzolódott ki");
    let (bal0, felso0) = (vagas.get_sel_bal(), vagas.get_sel_felso());
    nyom(&mut k.proba, "ctrl+r");
    var(&mut k.proba, "a forgatott nagy kép", |p| {
        p.app.get_nezo_forgatas() == 1
    })?;
    let vagas = k.proba.app.global::<crate::VagasAllapot>();
    assert!(vagas.get_sel_van(), "a kijelölés eltűnt forgatás után");
    assert!((vagas.get_sel_bal() - bal0).abs() < 0.01);
    assert!((vagas.get_sel_felso() - felso0).abs() < 0.01);

    let fajl = picasapy_referencia_fajl("picasapy-forgatas-csillag/vagas_kijeloles_forgatva.png")?;
    let picasapy = image::open(fajl).map_err(|h| h.to_string())?.to_rgb8();
    let (x, y, szel, mag) = (282, 76, 730, 477);
    let sajat = crop_imm(&ablakkep(&k.proba)?, x, y, szel, mag).to_image();
    let minta = crop_imm(&picasapy, x, y, szel, mag).to_image();
    let elteres = kepek_osszevetese(&sajat, &minta, 64)?;
    let sor = format!(
        "FELULETHUSEG: nezo-vagas-kijeloles-forgatva terulet={x},{y},{szel}x{mag} kuszob=64 eltero={}/{}",
        elteres.eltero_pixel, elteres.osszes_pixel
    );
    std::io::stdout()
        .write_all(format!("{sor}\n").as_bytes())
        .map_err(|h| h.to_string())?;
    assert!(elteres.eltero_pixel * 20 <= elteres.osszes_pixel, "{sor}");
    Ok(())
}

/// Sérült kép betöltésekor megjelenik a PicasaPy `brokenPhotoDialog`-ja, összemérve a
/// referenciával; elrejtésnél `.picasa.ini`-be ír és eltűnik a rácsból.
#[test]
fn a_serult_kep_betoltesi_hibaablaka_megjelenik_es_elrejt() -> Eredmeny {
    let mut k = kornyezet_felkeszitve("987-broken-elvet", &["forgatas_jobbra"], |lib| {
        let m = lib.join("forgatas_jobbra");
        fs::remove_file(m.join("b.jpg")).map_err(|e| e.to_string())?;
        ir(&m.join("s.jpg"), b"ez nem kep")
    })?;
    let mappa = k.mappa("forgatas_jobbra");
    belyegkepekkel(&k.proba, &k.gyorstar);
    kijelol(&mut k.proba, &mappa, &["s.jpg"])?;
    nyom(&mut k.proba, "ctrl+r");
    var(&mut k.proba, "sérült kép ablak megjelenik", |p| {
        p.app.global::<crate::FigyelmeztetoAllapot>().get_ablak() == 5
    })?;
    let fajl = picasapy_referencia_fajl("picasapy-forgatas-csillag/broken_photo_dialog.png")?;
    let picasapy = image::open(fajl).map_err(|h| h.to_string())?.to_rgb8();
    let (x, y, szel, mag) = (334, 259, 332, 162);
    let sajat = crop_imm(&ablakkep(&k.proba)?, x, y, szel, mag).to_image();
    let minta = crop_imm(&picasapy, x, y, szel, mag).to_image();
    let elteres = kepek_osszevetese(&sajat, &minta, 64)?;
    let sor = format!(
        "FELULETHUSEG: racs-serult-kep-ablak terulet={x},{y},{szel}x{mag} kuszob=64 eltero={}/{}",
        elteres.eltero_pixel, elteres.osszes_pixel
    );
    std::io::stdout()
        .write_all(format!("{sor}\n").as_bytes())
        .map_err(|h| h.to_string())?;
    assert!(elteres.eltero_pixel * 20 <= elteres.osszes_pixel, "{sor}");

    let meret = k.proba.ablak.size();
    k.proba.kattint(
        meret.width as f32 / 2.0 + 53.0,
        meret.height as f32 / 2.0 + 60.5,
        &[],
    );
    var(&mut k.proba, "elvetés bezárja az ablakot", |p| {
        p.app.global::<crate::FigyelmeztetoAllapot>().get_ablak() == 0
    })?;
    varj_inire(
        &mut k.proba,
        &mappa,
        Some("[s.jpg]\r\nrotate=rotate(1)\r\nbackuphash=X\r\n"),
    )?;

    drop(k);
    std::thread::spawn(move || -> Eredmeny {
        let mut k2 = kornyezet_felkeszitve("987-broken-elrejt", &["forgatas_jobbra"], |lib| {
            ir(&lib.join("forgatas_jobbra").join("s.jpg"), b"ez nem kep")
        })?;
        let mappa2 = k2.mappa("forgatas_jobbra");
        belyegkepekkel(&k2.proba, &k2.gyorstar);
        let _ = ablakkep(&k2.proba)?;
        var(&mut k2.proba, "sérült kép ablak másodszor", |p| {
            p.app.global::<crate::FigyelmeztetoAllapot>().get_ablak() == 5
        })?;
        let meret2 = k2.proba.ablak.size();
        k2.proba.kattint(
            meret2.width as f32 / 2.0 - 49.0,
            meret2.height as f32 / 2.0 + 60.5,
            &[],
        );
        var(&mut k2.proba, "elrejtés bezárja az ablakot", |p| {
            p.app.global::<crate::FigyelmeztetoAllapot>().get_ablak() == 0
        })?;
        varj_inire(&mut k2.proba, &mappa2, Some("[s.jpg]\r\nhidden=yes\r\n"))?;
        // az írás után a felület üzenete még úton lehet
        let s = mappa2.join("s.jpg");
        var(&mut k2.proba, "a rejtett kép eltűnik a rácsból", |p| {
            let a = p.kezelo.allapot.borrow();
            !a.fotok
                .iter()
                .enumerate()
                .any(|(id, f)| f.ut == s && a.foto_helye(id).is_some())
        })?;
        Ok(())
    })
    .join()
    .map_err(|_| "a sérült kép elrejtése szálon elszállt".to_owned())??;
    Ok(())
}
