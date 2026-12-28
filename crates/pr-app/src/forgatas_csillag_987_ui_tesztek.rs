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
