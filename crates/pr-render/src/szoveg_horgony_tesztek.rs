//! #843: a felirat helye az eredeti Picasa 3.9 mérése szerint. A négy mérés (`975.ini`: 800x800
//! középre, 768x512 jobbra; `974.ini`: ugyanez `rotate(1)` mellett) képernyőképein a kép bal
//! felső sarka (382; 88), (398; 232), (382; 88), illetve (526; 104). A képek az eredeti program
//! grafikái, ezért nem kerülnek a repóba: itt a leolvasott számok vannak, a látott kép
//! képpontjaiban, a feliratsorok festékének zárt befoglalójaként (bal, felső, jobb, alsó).
//!
//! A kattintás helye mind a négynél a képernyő (701; 451) pontja volt, és a doboz bal felső
//! sarka itt van. Az alapvonal az eredetiben a saroktól egy betűméretnyire van, a mi első
//! sorunk a betű felnyúlásánál (kb. 0,9 betűméret): a balra igazított, álló felirat helye nem
//! változhat, ezért a függőleges tűrés 3-4 képpont, a sorköz viszont 1 képpontra egyezik.

use super::uj_felirat_szoge;
use crate::lanc::szoveg::{SzovegBlokk, SzovegErtek};
use crate::szoveg_rajz::felirat_rajzolas;
use crate::szoveg_rajzolo::{szoveg_rendereles, SzovegRajzolasParam};
use image::{imageops, Rgb, RgbImage};

type Befoglalo = [i32; 4];

struct Meres {
    nev: &'static str,
    ertek: &'static str,
    /// A forráskép (forgatás előtti) mérete.
    meret: (u32, u32),
    forgatott: bool,
    sorok: [Befoglalo; 2],
}

const MERESEK: [Meres; 4] = [
    Meres {
        nev: "allo-kozepre",
        ertek: "1;135;12;FEL&#010;IRAT abc;Times;0.398750,0.453750,0.033333,0.000000;v1,\
                4294967295,4278190080,128.000000,1.000000,0.000000,1.000000,400,256,49152;;",
        meret: (800, 800),
        forgatott: false,
        sorok: [[352, 371, 397, 389], [322, 398, 424, 415]],
    },
    Meres {
        nev: "allo-jobbra",
        ertek: "1;135;12;FEL&#010;IRAT abc;Times;0.394531,0.427734,0.033333,0.000000;v1,\
                4294967295,4278190080,128.000000,1.000000,0.000000,1.000000,400,512,49152;;",
        meret: (768, 512),
        forgatott: false,
        sorok: [[344, 224, 373, 235], [304, 241, 373, 252]],
    },
    Meres {
        nev: "forgatott-kozepre",
        ertek: "1;136;12;FEL&#010;IRAT abc;Times;0.453750,0.601250,0.033333,-1.570796;v1,\
                4294967295,4278190080,128.000000,1.000000,0.000000,1.000000,400,256,49152;;",
        meret: (800, 800),
        forgatott: true,
        sorok: [[352, 371, 397, 389], [321, 398, 424, 415]],
    },
    Meres {
        nev: "forgatott-jobbra",
        ertek: "1;136;12;FEL&#010;IRAT abc;Times;0.451823,0.658203,0.050000,-1.570796;v1,\
                4294967295,4278190080,128.000000,1.000000,0.000000,1.000000,400,512,49152;;",
        meret: (768, 512),
        forgatott: true,
        sorok: [[237, 355, 280, 372], [177, 380, 280, 397]],
    },
];

fn blokk(ertek: &str) -> Result<SzovegBlokk, String> {
    match SzovegErtek::ertelmez(ertek) {
        SzovegErtek::Blokkok(mut b) if b.len() == 1 => Ok(b.remove(0)),
        masik => Err(format!("a mérés sora nem olvasható: {masik:?}")),
    }
}

/// A fehér festék (legalább fél fedés) befoglalója soronként; a sorokat üres képsor választja el.
fn festek_sorok(kep: &RgbImage) -> Vec<Befoglalo> {
    let mut sorok: Vec<Befoglalo> = Vec::new();
    for y in 0..kep.height() {
        let xek: Vec<i32> = (0..kep.width())
            .filter(|&x| kep.get_pixel(x, y)[0] >= 128)
            .map(|x| x as i32)
            .collect();
        let (Some(&bal), Some(&jobb)) = (xek.first(), xek.last()) else {
            continue;
        };
        let y = y as i32;
        match sorok.last_mut() {
            Some(s) if y <= s[3] + 1 => *s = [s[0].min(bal), s[1], s[2].max(jobb), y],
            _ => sorok.push([bal, y, jobb, y]),
        }
    }
    sorok
}

fn egyezik(nev: &str, kapott: &[Befoglalo], vart: &[Befoglalo; 2]) -> Result<(), String> {
    if kapott.len() != 2 {
        return Err(format!("{nev}: két sor helyett {kapott:?}"));
    }
    for (i, (k, v)) in kapott.iter().zip(vart).enumerate() {
        // Vízszintesen 3 képpont: az eredeti egész képpontos betűszélességekkel ír. Függőlegesen
        // 4: a mi első alapvonalunk a betű emelkedése (0,905 em), az eredetié 1 em, és a balra
        // igazított álló felirat helye nem változhat. A sorközt külön, 1 képpontra mérjük.
        let turesek = [3, 4, 3, 4];
        if k.iter()
            .zip(v)
            .zip(turesek)
            .any(|((k, v), t)| (k - v).abs() > t)
        {
            return Err(format!("{nev}: a(z) {}. sor {k:?}, a mért {v:?}", i + 1));
        }
    }
    let (sorkoz, mert) = (kapott[1][1] - kapott[0][1], vart[1][1] - vart[0][1]);
    if (sorkoz - mert).abs() > 1 {
        return Err(format!("{nev}: a sorköz {sorkoz}, a mért {mert}"));
    }
    Ok(())
}

fn lattatva(kep: RgbImage, forgatott: bool) -> RgbImage {
    if forgatott {
        imageops::rotate90(&kep)
    } else {
        kep
    }
}

#[test]
fn tdd843_a_mentett_felirat_ott_all_ahol_az_eredeti_picasa_mutatja() -> Result<(), String> {
    let mut hibak = Vec::new();
    for m in &MERESEK {
        let fekete = RgbImage::new(m.meret.0, m.meret.1);
        let kep = lattatva(felirat_rajzolas(&fekete, &[blokk(m.ertek)?]), m.forgatott);
        hibak.extend(egyezik(m.nev, &festek_sorok(&kep), &m.sorok).err());
    }
    assert!(hibak.is_empty(), "{hibak:#?}");
    Ok(())
}

/// A szerkesztő rajza a látott képre téve: a doboz bal felső sarka a mentett pont látott helye.
fn szerkeszto_kepe(m: &Meres) -> Result<RgbImage, String> {
    let b = blokk(m.ertek)?;
    let (szel, mag) = (f64::from(m.meret.0), f64::from(m.meret.1));
    let (px, py) = (b.x * szel, b.y * mag);
    // rotate(1): a forráskép (x, y) pontja a látott kép (mag - y, x) pontja
    let (hx, hy, latott_szog, latott) = if m.forgatott {
        let szog = b.forgatas + std::f64::consts::FRAC_PI_2;
        (mag - py, px, szog, (m.meret.1, m.meret.0))
    } else {
        (px, py, b.forgatas, m.meret)
    };
    let szog = if latott_szog.abs() < 0.001 {
        0.0
    } else {
        latott_szog
    };
    let rajz = szoveg_rendereles(&SzovegRajzolasParam {
        tartalom: &b.tartalom,
        betu_bajtok: crate::szoveg_rajz::beepitett_bajtok("Arial", false, false),
        subfont: 0,
        betu_px: (b.meret * mag).round(),
        szintetikus_felkover: false,
        szintetikus_dolt: false,
        alahuzott: false,
        igazitas: b.igazitas(),
        kitolto_rgb: 0xffffff,
        korvonal_rgb: 0,
        korvonal_vastagsag: 0.0,
        csak_korvonal: false,
        atlatszosag: 1.0,
        forgatas: szog,
        kurzor: None,
        kijeloles: None,
    });
    let reteg = rajz.kep.ok_or("a szerkesztő nem rajzolt")?;
    let (bal, fent) = (
        hx.round() as i64 + i64::from(rajz.eltolas_x),
        hy.round() as i64 + i64::from(rajz.eltolas_y),
    );
    let mut vaszon = RgbImage::new(latott.0, latott.1);
    for (x, y, p) in reteg.enumerate_pixels() {
        let (cx, cy) = (bal + i64::from(x), fent + i64::from(y));
        if (0..i64::from(latott.0)).contains(&cx) && (0..i64::from(latott.1)).contains(&cy) {
            let feher = (u32::from(p[0]) * u32::from(p[3]) / 255) as u8;
            vaszon.put_pixel(cx as u32, cy as u32, Rgb([feher; 3]));
        }
    }
    Ok(vaszon)
}

#[test]
fn tdd843_a_szerkeszto_rajza_is_ott_all_es_ugyanakkora_a_sorkoze() -> Result<(), String> {
    let mut hibak = Vec::new();
    for m in &MERESEK {
        let kep = szerkeszto_kepe(m)?;
        hibak.extend(egyezik(m.nev, &festek_sorok(&kep), &m.sorok).err());
    }
    assert!(hibak.is_empty(), "{hibak:#?}");
    Ok(())
}

fn festek_befoglalo(kep: &RgbImage) -> Option<Befoglalo> {
    festek_sorok(kep).into_iter().reduce(|a, b| {
        [
            a[0].min(b[0]),
            a[1].min(b[1]),
            a[2].max(b[2]),
            a[3].max(b[3]),
        ]
    })
}

/// Kétsoros próbafelirat a 400x400-as kép közepén; a második sor a hosszabb.
fn ketsoros(igazitas: u32, forgatas: f64) -> SzovegBlokk {
    let mut b = SzovegBlokk::uj("FEL\nIRAT abc".to_owned(), 0.5, 0.5);
    (b.meret, b.forgatas, b.elrendezes) = (40.0 / 400.0, forgatas, igazitas << 8);
    b
}

/// Egy 400x400-as fekete képre írt kétsoros felirat festékének befoglalója.
fn rajzolt(igazitas: u32, forgatas: f64) -> Result<Befoglalo, String> {
    let b = ketsoros(igazitas, forgatas);
    let kep = felirat_rajzolas(&RgbImage::new(400, 400), &[b]);
    festek_befoglalo(&kep).ok_or_else(|| "nincs festék".to_owned())
}

#[test]
fn tdd843_az_igazitas_nem_mozditja_a_doboz_bal_szelet() -> Result<(), String> {
    let bal = rajzolt(0, 0.0)?;
    assert!(
        (bal[0] - 200).abs() <= 5,
        "a doboz bal széle a ponton: {bal:?}"
    );
    // a leghosszabb (második) sor tölti ki a dobozt: ennek a helye nem függhet az igazítástól
    let hosszu = |igazitas| -> Result<(i32, i32), String> {
        let kep = felirat_rajzolas(&RgbImage::new(400, 400), &[ketsoros(igazitas, 0.0)]);
        let sor = festek_sorok(&kep)
            .get(1)
            .copied()
            .ok_or("nincs második sor")?;
        Ok((sor[0], sor[2]))
    };
    for igazitas in [1, 2] {
        assert_eq!(hosszu(igazitas)?, hosszu(0)?, "igazítás {igazitas}");
    }
    Ok(())
}

#[test]
fn tdd843_forgatva_a_bal_felso_sarok_korul_fordul() -> Result<(), String> {
    use std::f64::consts::{FRAC_PI_2, PI};
    // a doboz a pont (200; 200) körül fordul: negyedenként a pont más oldalán van
    for (forgatas, x_min, x_max, y_min, y_max) in [
        (0.0, 199, 400, 199, 400),
        (FRAC_PI_2, 0, 201, 199, 400),
        (PI, 0, 201, 0, 201),
        (-FRAC_PI_2, 199, 400, 0, 201),
    ] {
        for igazitas in 0..3 {
            let [x0, y0, x1, y1] = rajzolt(igazitas, forgatas)?;
            assert!(
                x0 >= x_min && x1 <= x_max && y0 >= y_min && y1 <= y_max,
                "{forgatas} {igazitas}: {:?}",
                [x0, y0, x1, y1]
            );
        }
    }
    Ok(())
}

#[test]
fn tdd843_a_balra_igazitott_allo_felirat_helye_valtozatlan() -> Result<(), String> {
    use ab_glyph::{point, Font, FontRef, PxScale, ScaleFont};
    // a #843 előtti hely: a doboz bal felső sarka a kerekített pont, az alapvonal a betű
    // felnyúlásánál. Itt a betűből számolva, a rajzolótól függetlenül.
    let bajtok = crate::szoveg_rajz::beepitett_bajtok("Arial", false, false);
    let betu = FontRef::try_from_slice(bajtok).map_err(|h| h.to_string())?;
    let em = betu.units_per_em().ok_or("nincs em-méret")?;
    let skala = 50.0 * (betu.ascent_unscaled() - betu.descent_unscaled()) / em;
    let skalazott = betu.as_scaled(PxScale::from(skala));
    let (mut x, mut vart) = (100.0_f32, [i32::MAX, i32::MAX, i32::MIN, i32::MIN]);
    for jel in "HIH".chars() {
        let id = skalazott.glyph_id(jel);
        let glifa =
            id.with_scale_and_position(skalazott.scale(), point(x, 80.0 + skalazott.ascent()));
        let hatar = skalazott
            .outline_glyph(glifa)
            .ok_or("nincs körvonal")?
            .px_bounds();
        vart = [
            vart[0].min(hatar.min.x as i32),
            vart[1].min(hatar.min.y as i32),
            vart[2].max(hatar.max.x as i32 - 1),
            vart[3].max(hatar.max.y as i32 - 1),
        ];
        x += skalazott.h_advance(id);
    }
    let mut b = SzovegBlokk::uj("HIH".to_owned(), 0.25, 0.2);
    b.meret = 50.0 / 400.0;
    let kep = felirat_rajzolas(&RgbImage::new(400, 400), &[b]);
    let kapott = festek_befoglalo(&kep).ok_or("nincs festék")?;
    assert!(
        kapott.iter().zip(vart).all(|(k, v)| (k - v).abs() <= 1),
        "{kapott:?} helyett {vart:?}"
    );
    Ok(())
}

#[test]
fn tdd843_az_uj_felirat_szoge_a_kep_fordulataval_ellentetes() {
    use std::f64::consts::{FRAC_PI_2, PI};
    assert_eq!(uj_felirat_szoge(0), 0.0);
    // 974.ini: `rotate(1)` mellett a szerkesztőben írt felirat szöge -1.570796
    assert_eq!(format!("{:.6}", uj_felirat_szoge(1)), "-1.570796");
    assert!((uj_felirat_szoge(2) + PI).abs() < 1e-9);
    assert!((uj_felirat_szoge(3) - FRAC_PI_2).abs() < 1e-9);
}
