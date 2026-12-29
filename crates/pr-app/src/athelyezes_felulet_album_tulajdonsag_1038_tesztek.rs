use super::*;
use image::RgbImage;
use slint::Rgb8Pixel;
use std::io::Write;
use std::rc::Rc;

fn geometria(nev: &str) -> Result<(u32, u32, u32, u32), String> {
    let ut =
        crate::kepernyokep::picasapy_referencia_fajl("picasapy-album-tulajdonsagok/geometria.txt")?;
    let szoveg = std::fs::read_to_string(ut).map_err(|hiba| hiba.to_string())?;
    let sor = szoveg
        .lines()
        .find_map(|sor| sor.strip_prefix(nev)?.strip_prefix(' '))
        .ok_or_else(|| format!("nincs {nev} sor a geometriában"))?;
    let szamok = sor
        .split_whitespace()
        .map(|szam| szam.parse::<u32>().map_err(|hiba| hiba.to_string()))
        .collect::<Result<Vec<_>, _>>()?;
    match szamok[..] {
        [x, y, szelesseg, magassag] => Ok((x, y, szelesseg, magassag)),
        _ => Err(format!("hibás {nev} sor a geometriában: {sor}")),
    }
}

fn albumot_valaszt(k: &mut Kornyezet, token: &str) {
    let oldalsav = Rc::clone(&k.p.kezelo.oldalsav_kezelo);
    let modell = Rc::clone(&k.p.kezelo.modell);
    let mut allapot = k.p.kezelo.allapot.borrow_mut();
    oldalsav.borrow_mut().albumok.album_valasztas(
        &k.p.app,
        &mut allapot,
        &mut k.p.kezelo.kijeloles,
        &modell,
        token,
    );
}

fn vissza_konyvtarba(k: &mut Kornyezet) {
    let oldalsav = Rc::clone(&k.p.kezelo.oldalsav_kezelo);
    let modell = Rc::clone(&k.p.kezelo.modell);
    let mut allapot = k.p.kezelo.allapot.borrow_mut();
    oldalsav.borrow_mut().albumok.vissza_konyvtarba(
        &k.p.app,
        &mut allapot,
        &mut k.p.kezelo.kijeloles,
        &modell,
    );
}

#[test]
fn album_1038_a_fomenu_cime_menu_nyitasa_nelkul_valtozik() -> Eredmeny {
    let mut k = kornyezet(INI)?;
    assert_eq!(fomenu_cime(&k).as_deref(), Some("Mappa"));
    assert_eq!(k.p.app.global::<MenuAllapot>().get_nyitott(), -1);

    albumot_valaszt(&mut k, "tok");
    assert_eq!(k.p.app.get_aktiv_album(), "tok");
    assert_eq!(fomenu_cime(&k).as_deref(), Some("Album"));
    assert_eq!(k.p.app.global::<MenuAllapot>().get_nyitott(), -1);

    vissza_konyvtarba(&mut k);
    assert!(k.p.app.get_aktiv_album().is_empty());
    assert_eq!(fomenu_cime(&k).as_deref(), Some("Mappa"));
    assert_eq!(k.p.app.global::<MenuAllapot>().get_nyitott(), -1);
    Ok(())
}

#[test]
fn album_1038_csillagozott_mappa_nelkul_az_a_betu_nem_valaszt() -> Eredmeny {
    let mut k = kornyezet(INI)?;
    k.mappa_menu();
    assert!(
        tetel(&k).is_some_and(|(tiltott, _)| tiltott),
        "mappa nélkül él a Mappa tétel"
    );
    assert!(!crate::menusor_felulet::elerheto(
        &k.p.app,
        "menuFolderEditDescription"
    ));
    k.p.app.global::<MenuAllapot>().invoke_zarj();
    k.p.kezelo.utem(&k.p.app);

    k.p.app.set_aktiv_album("]star".into());
    k.mappa_menu();
    assert_eq!(
        tetel(&k),
        Some((true, "Albumleírás szerkesztése...".into()))
    );
    assert!(!crate::menusor_felulet::elerheto(
        &k.p.app,
        "menuFolderEditDescription"
    ));

    let menu = k.p.app.global::<MenuAllapot>();
    let nyitott = menu.get_nyitott();
    assert!(nyitott >= 0, "a főmenü nem nyílt meg");
    menu.invoke_billentyu("a".into(), false, false, false, false);
    k.p.kezelo.utem(&k.p.app);
    assert_eq!(
        menu.get_nyitott(),
        nyitott,
        "a tiltott gyorsbetű bezárta a menüt"
    );
    assert_eq!(k.lap(), AthelyezesLap::Nincs, "az a betű ablakot nyitott");
    Ok(())
}

#[test]
fn album_1038_naptar_hibas_datum_es_kikapcsolt_zene_mezoi() -> Eredmeny {
    let mut k = kornyezet(ZENE_NELKUL)?;
    nyit(&mut k, "tok")?;
    assert!(mezok(&k).get_album_mod());

    atir(&mut k, DATUM, "2024. 02. 30.");
    kattint(&mut k, OK);
    assert_eq!(k.lap(), AthelyezesLap::UjMappa, "február 30. elfogadódott");
    assert_eq!(mezok(&k).get_datum(), "2024. 02. 30.");
    assert!(!mezok(&k).get_zene_be());
    kattint(&mut k, ZENE_UTJA);
    gepel(&mut k, "uj.mp3");
    assert_eq!(mezok(&k).get_zene(), "", "a tiltott mezőbe írt");

    atir(&mut k, DATUM, "2024. 07. 12.");
    kattint(&mut k, NAPTAR_JEL);
    assert!(
        mezok(&k).get_naptar_nyitva(),
        "az album naptára nem nyílt meg"
    );
    assert_eq!(mezok(&k).get_naptar_honap(), 2024 * 12 + 6);
    kattint(&mut k, NAPTAR_17);
    assert_eq!(mezok(&k).get_datum(), "2024. 07. 17.");
    kattint(&mut k, MEGSE);
    zar(&mut k)
}

#[test]
fn album_1038_tulajdonsag_ablak_egyezik_a_picasapy_kepevel() -> Eredmeny {
    let ures = "[.album:tok]\ntoken=tok\ndate=2026-12-22\n[a.jpg]\nalbums=tok\n";
    let mut k = kornyezet(ures)?;
    nyit(&mut k, "tok")?;
    let referencia = image::open(crate::kepernyokep::picasapy_referencia_fajl(
        "picasapy-album-tulajdonsagok/album-tulajdonsagok.png",
    )?)?
    .into_rgb8();
    let (x, y, szelesseg, magassag) = geometria("album-parbeszed")?;
    let kozep = |mag: u32| ((mag as f32 - magassag as f32) / 2.0).round() as i32;
    let mut hibas = String::new();
    for ablakmagassag in [675_u32, 680, 685] {
        k.p.ablak
            .set_size(slint::PhysicalSize::new(1000, ablakmagassag));
        k.p.ablak.request_redraw();
        slint::platform::update_timers_and_animations();
        let mut puffer = vec![Rgb8Pixel::default(); 1000 * ablakmagassag as usize];
        k.p.ablak.draw_if_needed(|rajzolo| {
            rajzolo.render(&mut puffer, 1000);
        });
        let nyers = puffer.iter().flat_map(|p| [p.r, p.g, p.b]).collect();
        let kep = RgbImage::from_raw(1000, ablakmagassag, nyers).ok_or("hibás képpuffer")?;
        let rust_y = (y as i32 + kozep(ablakmagassag) - kozep(referencia.height())) as u32;
        let rust_ut = k
            .gyorstar
            .join(format!("album-ablak-{ablakmagassag}-picarust.png"));
        let picasapy_ut = k
            .gyorstar
            .join(format!("album-ablak-{ablakmagassag}-picasapy.png"));
        image::imageops::crop_imm(&kep, x, rust_y, szelesseg, magassag)
            .to_image()
            .save(&rust_ut)?;
        image::imageops::crop_imm(&referencia, x, y, szelesseg, magassag)
            .to_image()
            .save(&picasapy_ut)?;
        let elteres = crate::kepernyokep::png_osszevetese(&rust_ut, &picasapy_ut, 64)?;
        let sor = format!(
            "FELULETHUSEG: album-tulajdonsagok-{ablakmagassag} terulet={x},{rust_y},{szelesseg}x{magassag} kuszob=64 eltero={}/{}\n",
            elteres.eltero_pixel, elteres.osszes_pixel
        );
        std::io::stdout().write_all(sor.as_bytes())?;
        if elteres.eltero_pixel * 20 > elteres.osszes_pixel {
            hibas.push_str(&sor);
        }
    }
    if hibas.is_empty() {
        Ok(())
    } else {
        Err(hibas.into())
    }
}

/// Az eltűnt album azonosítója elakad, a relatív gyökérrel indított képtár mappája nem.
#[test]
fn album_1038_a_relativ_gyoker_mappaja_megnyithato_az_eltunt_token_nem() -> Eredmeny {
    use crate::felulet::athelyezes_felulet::Szakasz;
    let mut k = kornyezet(INI)?;
    let kezelo = &mut k.p.kezelo;
    kezelo.gyoker = std::path::PathBuf::from("relativ-1038");
    kezelo.mappa_tulajdonsag_nyitas("eltunt-token".into());
    assert!(matches!(kezelo.athelyezes.szakasz, Szakasz::Nyugalom));
    kezelo.mappa_tulajdonsag_nyitas("relativ-1038/alma".into());
    assert!(matches!(kezelo.athelyezes.szakasz, Szakasz::Tulajdonsag(_)));
    Ok(())
}
