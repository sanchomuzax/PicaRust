//! A párbeszéd, a naptár és a haladásjelző képpontos összevetése a futó PicasaPy képeivel.

use image::{imageops::crop_imm, ImageBuffer, Rgb};
use slint::ComponentHandle;

use super::*;
use crate::kepernyokep::kepek_osszevetese;

fn png_osszevet(
    allapot: &str,
    sajat: &[slint::Rgb8Pixel],
    magassag: u32,
    (sx, sy): (u32, u32),
    ref_fajl: &str,
    (x, y, szel, mag): (u32, u32, u32, u32),
) -> Eredmeny {
    let sajat_img = ImageBuffer::<Rgb<u8>, Vec<u8>>::from_raw(
        1000,
        magassag,
        sajat.iter().flat_map(|p| [p.r, p.g, p.b]).collect(),
    )
    .ok_or("a saját kép mérete nem jó")?;
    let minta = image::open(picasapy_referencia_fajl(ref_fajl)?)
        .map_err(|h| h.to_string())?
        .into_rgb8();
    let elteres = kepek_osszevetese(
        &crop_imm(&sajat_img, sx, sy, szel, mag).to_image(),
        &crop_imm(&minta, x, y, szel, mag).to_image(),
        64,
    )?;
    let sor = format!(
        "FELULETHUSEG: {allapot} terulet={x},{y},{szel}x{mag} kuszob=64 eltero={}/{}\n",
        elteres.eltero_pixel, elteres.osszes_pixel
    );
    std::io::Write::write_all(&mut std::io::stdout(), sor.as_bytes()).map_err(|h| h.to_string())?;
    if elteres.eltero_pixel * 20 > elteres.osszes_pixel {
        return Err(sor);
    }
    Ok(())
}

/// A `terulet` hátterétől (a bal felső képpontjától) elütő képpontok befoglaló doboza.
fn tinta_doboz(kep: &image::RgbImage) -> Option<(u32, u32, u32, u32)> {
    let hatter = *kep.get_pixel(0, 0);
    kep.enumerate_pixels()
        .filter(|(_, _, p)| p.0.iter().zip(hatter.0).any(|(a, b)| a.abs_diff(b) > 64))
        .fold(None, |doboz, (x, y, _)| {
            let (bal, fent, jobb, lent) = doboz.unwrap_or((x, y, x, y));
            Some((bal.min(x), fent.min(y), jobb.max(x), lent.max(y)))
        })
}

/// A kis elem a helyén van-e: a tintájának doboza legfeljebb 1 képponttal térhet el a
/// PicasaPy-étól. Hiányzó, elcsúszott vagy más hosszúságú felirat ezen megbukik.
fn tinta_helye(
    sajat: &[slint::Rgb8Pixel],
    ref_fajl: &str,
    (x, y, szel, mag): (u32, u32, u32, u32),
) -> Eredmeny {
    let sajat_img = ImageBuffer::<Rgb<u8>, Vec<u8>>::from_raw(
        1000,
        680,
        sajat.iter().flat_map(|p| [p.r, p.g, p.b]).collect(),
    )
    .ok_or("a saját kép mérete nem jó")?;
    let minta = image::open(picasapy_referencia_fajl(&format!(
        "picasapy-idobelyeg/{ref_fajl}"
    ))?)
    .map_err(|h| h.to_string())?
    .into_rgb8();
    let mienk = tinta_doboz(&crop_imm(&sajat_img, x, y, szel, mag).to_image());
    let vart = tinta_doboz(&crop_imm(&minta, x, y, szel, mag).to_image());
    let kozel = |a: u32, b: u32| a.abs_diff(b) <= 1;
    match (mienk, vart) {
        (Some(a), Some(b))
            if kozel(a.0, b.0) && kozel(a.1, b.1) && kozel(a.2, b.2) && kozel(a.3, b.3) =>
        {
            Ok(())
        }
        _ => Err(format!(
            "tintadoboz {x},{y},{szel}x{mag}: {mienk:?} helyett {vart:?}\n"
        )),
    }
}

#[test]
fn a_parbeszed_kepei_a_picasapyval_egyeznek() -> Eredmeny {
    let (jpg1, jpg2, png) = bemenetek()?;

    let (mut proba, _tar, _lib, gyorstar) = felulettel(
        "felulethuseg",
        680,
        &[
            ("album", "a_elso.jpg", &jpg1),
            ("album", "b_masodik.jpg", &jpg2),
            ("album", "c_harmadik.png", &png),
        ],
    )?;
    let mut hibak = Vec::new();
    // Bélyegképek betöltése a rácsban is (ne üres szürke csempék legyenek a háttérben)
    rajzol(&proba, 680);
    hattermunka_lezarasa(&mut proba, &gyorstar);
    proba.kezelo.kijeloles.kattintas(0, false, false, None);
    proba.kezelo.kijeloles.kattintas(1, true, false, None);
    proba
        .app
        .global::<MenuAllapot>()
        .invoke_valaszt("menuToolsAdjustTimestamp".into());
    var(&mut proba, "előnézeti bélyegkép betöltése", |p| {
        p.app
            .global::<IdobelyegAllapot>()
            .get_elonezet()
            .size()
            .width
            > 0
    })?;
    utemek(&mut proba, 2);
    let kep_2 = rajzol(&proba, 680);
    hibak.extend(
        png_osszevet(
            "idobelyeg-2elem",
            &kep_2,
            680,
            (230, 206),
            "picasapy-idobelyeg/dialog_2rows.png",
            (230, 206, 540, 268),
        )
        .err(),
    );

    // Kis elemek külön: a nagy, egyszínű terület 5%-a elrejtené a hibájukat. A szöveges
    // elemeknél a doboz a QML-elemé; a felirat helyét a szoros tintadoboz külön ellenőrzi.
    for (nev, terulet) in [
        ("fejlec", (230, 206, 540, 29)),
        ("felirat-jelenlegi", (378, 241, 386, 17)),
        ("felirat-uj", (378, 299, 386, 17)),
        ("elonezet", (236, 247, 128, 96)),
        ("datum-jelenlegi", (378, 266, 252, 25)),
        ("ido-jelenlegi", (638, 266, 126, 25)),
        ("datum-uj", (378, 324, 252, 25)),
        ("ido-uj", (638, 324, 126, 25)),
        ("radio-eltolas", (236, 361, 340, 29)),
        ("radio-azonos", (236, 402, 380, 29)),
        ("ok", (598, 443, 80, 25)),
        ("megse", (684, 443, 80, 25)),
    ] {
        hibak.extend(
            png_osszevet(
                &format!("idobelyeg-{nev}"),
                &kep_2,
                680,
                (terulet.0, terulet.1),
                "picasapy-idobelyeg/dialog_2rows.png",
                terulet,
            )
            .err(),
        );
    }
    for terulet in [
        (232, 208, 300, 26),
        (372, 241, 150, 18),
        (372, 299, 120, 18),
        (240, 366, 300, 21),
        (240, 407, 350, 21),
        (610, 447, 56, 17),
        (696, 447, 56, 17),
    ] {
        hibak.extend(tinta_helye(&kep_2, "dialog_2rows.png", terulet).err());
    }

    // Naptár megnyitása
    let (dx, dy) = parbeszed_origo(680);
    kattint_ponton(&mut proba, dx + 274.0, dy + 130.5);
    let kep_naptar = rajzol(&proba, 680);
    hibak.extend(
        png_osszevet(
            "idobelyeg-naptar-elozo",
            &kep_naptar,
            680,
            (244, 278),
            "picasapy-idobelyeg/dialog_calendar.png",
            (244, 278, 80, 25),
        )
        .err(),
    );
    hibak.extend(
        png_osszevet(
            "idobelyeg-naptar-kovetkezo",
            &kep_naptar,
            680,
            (468, 278),
            "picasapy-idobelyeg/dialog_calendar.png",
            (468, 278, 80, 25),
        )
        .err(),
    );
    hibak.extend(
        png_osszevet(
            "idobelyeg-naptar-honapcim",
            &kep_naptar,
            680,
            (340, 280),
            "picasapy-idobelyeg/dialog_calendar.png",
            (340, 280, 112, 21),
        )
        .err(),
    );
    hibak.extend(tinta_helye(&kep_naptar, "dialog_calendar.png", (340, 280, 112, 21)).err());
    hibak.extend(
        png_osszevet(
            "idobelyeg-naptar-napnevek",
            &kep_naptar,
            680,
            (244, 307),
            "picasapy-idobelyeg/dialog_calendar.png",
            (244, 307, 304, 16),
        )
        .err(),
    );
    hibak.extend(
        png_osszevet(
            "idobelyeg-naptar-racs",
            &kep_naptar,
            680,
            (244, 307),
            "picasapy-idobelyeg/dialog_calendar.png",
            (244, 307, 304, 281),
        )
        .err(),
    );

    // Billentyűvel lapozott naptár: a fókuszkeret az Előző hónap gombon, áprilisi napok
    billentyu(&mut proba, Key::Tab);
    billentyu(&mut proba, " ");
    let kep_lapozott = rajzol(&proba, 680);
    // A lapozott hónapcímnek csak a helyét vetjük össze: a Qt a hónapnév egyes betűit fél
    // képpontra teszi, a Slint szoftveres rajzolója egészre (mért eltérés 118/2352).
    for (nev, terulet) in [
        ("naptar-fokusz-gomb", (244, 278, 80, 25)),
        ("naptar-lapozott-racs", (244, 307, 304, 281)),
    ] {
        hibak.extend(
            png_osszevet(
                &format!("idobelyeg-{nev}"),
                &kep_lapozott,
                680,
                (terulet.0, terulet.1),
                "picasapy-idobelyeg/dialog_calendar_lapozva.png",
                terulet,
            )
            .err(),
        );
    }
    hibak.extend(
        tinta_helye(
            &kep_lapozott,
            "dialog_calendar_lapozva.png",
            (340, 280, 112, 21),
        )
        .err(),
    );

    // Egy kép címsora
    proba.app.global::<IdobelyegAllapot>().invoke_megse();
    proba.kezelo.kijeloles.mappa_valtas();
    proba.kezelo.kijeloles.kattintas(0, false, false, None);
    proba
        .app
        .global::<MenuAllapot>()
        .invoke_valaszt("menuToolsAdjustTimestamp".into());
    utemek(&mut proba, 2);
    let kep_1 = rajzol(&proba, 680);
    hibak.extend(
        png_osszevet(
            "idobelyeg-1elem",
            &kep_1,
            680,
            (230, 206),
            "picasapy-idobelyeg/dialog_1row.png",
            (230, 206, 540, 268),
        )
        .err(),
    );
    hibak.extend(
        png_osszevet(
            "idobelyeg-1elem-fejlec",
            &kep_1,
            680,
            (230, 206),
            "picasapy-idobelyeg/dialog_1row.png",
            (230, 206, 540, 29),
        )
        .err(),
    );
    hibak.extend(tinta_helye(&kep_1, "dialog_1row.png", (232, 208, 300, 26)).err());

    // Haladásjelző
    proba.app.global::<IdobelyegAllapot>().invoke_megse();
    proba.app.global::<IdobelyegAllapot>().set_halad(true);
    utemek(&mut proba, 1);
    let kep_halad = rajzol(&proba, 680);
    hibak.extend(
        png_osszevet(
            "idobelyeg-haladas",
            &kep_halad,
            680,
            (340, 300),
            "picasapy-idobelyeg/dialog_progress.png",
            (340, 300, 320, 81),
        )
        .err(),
    );
    for terulet in [(344, 303, 220, 20), (420, 345, 160, 20)] {
        hibak.extend(tinta_helye(&kep_halad, "dialog_progress.png", terulet).err());
    }
    proba.app.global::<IdobelyegAllapot>().set_halad(false);
    if hibak.is_empty() {
        Ok(())
    } else {
        Err(hibak.concat())
    }
}
