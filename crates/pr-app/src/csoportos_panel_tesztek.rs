//! A folyamatpanel képe és helye a futtatott PicasaPy-hoz mérve
//! (`tests/csoportos_panel_kep_picasapy.py`), a rétegsorrendje és a mappanév rövidítése.

use super::*;
use crate::felulet_generalt::BeallitasokAllapot;
use crate::kepernyokep::kepek_osszevetese;
use crate::nezo_kijelzo::tesztek::kirajzol;
use crate::DiavetitesAllapot;
use image::{Rgb, RgbImage};
use std::collections::HashMap;
use std::io::Write as _;

const HOSSZU_NEV: &str = "Nyaralas-2024-Balaton-es-Tihany-kirandulas-valogatott-kepek";
/// A `Text.ElideMiddle` eredménye a PicasaPy 230 képpontos mezőjében.
const HOSSZU_ROVIDITVE: &str = "Nyaralas-2024-Bala…s-valogatott-kepek";

/// Hely a panel bal felső sarkához képest és méret.
type Terulet = (i64, i64, u32, u32);
/// Név, terület, és a benne álló felirat helye, ha van: az ellenpróba azt törli ki.
type Resz = (&'static str, Terulet, Option<Terulet>);

fn reszek(mappa_szel: u32) -> [Resz; 6] {
    let (cim, mappa) = ((10, 10, 230, 17), (10, 33, mappa_szel, 17));
    let (darab, gomb) = ((10, 75, 64, 15), (160, 70, 80, 25));
    [
        ("cim", cim, Some(cim)),
        ("mappa", mappa, Some(mappa)),
        ("sav", (10, 56, 230, 8), None),
        ("darab", darab, Some(darab)),
        ("gomb", gomb, Some((180, 74, 40, 17))),
        ("keret", (-1, -1, 252, 107), None),
    ]
}

fn kivagas(kep: &RgbImage, x: i64, y: i64, szel: u32, mag: u32) -> RgbImage {
    let hely = |v: i64| u32::try_from(v).unwrap_or(0);
    image::imageops::crop_imm(kep, hely(x), hely(y), szel, mag).to_image()
}

/// A kivágás a felirata nélkül: a leggyakoribb színnel kitöltve.
fn egyszinu(kep: &RgbImage) -> RgbImage {
    let mut darab = HashMap::new();
    for pont in kep.pixels() {
        *darab.entry(pont.0).or_insert(0u32) += 1;
    }
    let hatter = darab
        .into_iter()
        .max_by_key(|(_, db)| *db)
        .map_or([255; 3], |(szin, _)| szin);
    RgbImage::from_pixel(kep.width(), kep.height(), Rgb(hatter))
}

/// A minta a panel 1 képpontos külső gyűrűjével együtt készült: a panel a (1, 1) pontján kezdődik.
fn minta(allapot: &str) -> Result<RgbImage, String> {
    let ut = picasapy_referencia_fajl(&format!("picasapy-csoportos/{allapot}.png"))?;
    Ok(image::open(ut).map_err(|h| h.to_string())?.into_rgb8())
}

/// Részenkénti összevetés 5%-os küszöbbel; a feliratos részeknél az ellenpróba is fut: a
/// felirat nélküli kivágásnak a küszöb fölött kell lennie.
fn osszevet(
    kep: &RgbImage,
    allapot: &str,
    minta: &RgbImage,
    (x0, y0): (i64, i64),
    reszek: &[Resz],
) -> Result<Vec<String>, String> {
    let mut hibak = Vec::new();
    for &(nev, (rx, ry, szel, mag), felirat) in reszek {
        let sajat = kivagas(kep, x0 + rx, y0 + ry, szel, mag);
        let vart = kivagas(minta, 1 + rx, 1 + ry, szel, mag);
        let elteres = kepek_osszevetese(&sajat, &vart, 64)?;
        let sor = format!(
            "{allapot}-{nev} terulet={},{},{szel}x{mag} kuszob=64 eltero={}/{}",
            x0 + rx,
            y0 + ry,
            elteres.eltero_pixel,
            elteres.osszes_pixel
        );
        writeln!(std::io::stdout(), "FELULETHUSEG: {sor}").map_err(|h| h.to_string())?;
        if elteres.eltero_arany() > 0.05 {
            hibak.push(sor);
        }
        let Some((fx, fy, fszel, fmag)) = felirat else {
            continue;
        };
        let mut ures = sajat.clone();
        let hatter = egyszinu(&kivagas(kep, x0 + fx, y0 + fy, fszel, fmag));
        image::imageops::replace(&mut ures, &hatter, fx - rx, fy - ry);
        let ellen = kepek_osszevetese(&ures, &vart, 64)?;
        writeln!(
            std::io::stdout(),
            "ELLENPROBA: {allapot}-{nev} felirat nélkül eltero={}/{}",
            ellen.eltero_pixel,
            ellen.osszes_pixel
        )
        .map_err(|h| h.to_string())?;
        if ellen.eltero_arany() <= 0.05 {
            hibak.push(format!(
                "ellenpróba: {allapot}-{nev} felirat nélkül is átmenne"
            ));
        }
    }
    Ok(hibak)
}

fn panelt_mutat(proba: &mut Proba, mappa: &str, kesz: i32, osszes: i32) {
    let allapot = panel(proba);
    allapot.set_mappa(mappa.into());
    allapot.set_kesz(kesz);
    allapot.set_osszes(osszes);
    allapot.set_aktiv(true);
    utemek(proba, 2);
}

#[test]
fn a_panel_kepe_es_helye_a_picasapy_szerint() -> Eredmeny {
    let (mut proba, _tar, _mappa, _orzo) = felulettel("csoportos-panel-kep")?;
    let mut hibak = Vec::new();
    for (allapot, mappa, kesz, osszes, szel) in [
        ("panel-rovid", "mappa", 1, 2, 50),
        ("panel-hosszu", HOSSZU_ROVIDITVE, 0, 3, 230),
    ] {
        panelt_mutat(&mut proba, mappa, kesz, osszes);
        let kep = kirajzol(&proba.ablak);
        // a PicasaPy panelje 1000x680-as ablakban a (726, 232) pontban áll
        hibak.extend(osszevet(
            &kep,
            allapot,
            &minta(allapot)?,
            (726, 232),
            &reszek(szel),
        )?);
    }
    assert!(hibak.is_empty(), "{}", hibak.join("\n"));
    Ok(())
}

/// A nézőben nincs eszköztár a menüsor alatt: a panel a PicasaPy szerint 35 képponttal feljebb áll.
#[test]
fn a_panel_a_nezoben_feljebb_all() -> Eredmeny {
    let (mut proba, _tar, _mappa, _orzo) = felulettel("csoportos-panel-nezo")?;
    assert!(proba.kezelo.nyiss_nezot(&proba.app, 0));
    var(&mut proba, "nézőkép", |proba| {
        proba.app.get_nezo_kep().size().width > 0
    })?;
    panelt_mutat(&mut proba, "mappa", 1, 2);
    let kep = kirajzol(&proba.ablak);
    // a gyűrű alatt a néző háttere látszik, a mintában a rácsé: a keret itt kimarad
    let hibak = osszevet(
        &kep,
        "panel-nezo",
        &minta("panel-rovid")?,
        (726, 197),
        &reszek(50)[..5],
    )?;
    assert!(hibak.is_empty(), "{}", hibak.join("\n"));
    Ok(())
}

#[test]
fn a_diavetites_es_a_beallitasok_eltakarja_a_panelt() -> Eredmeny {
    let (mut proba, _tar, _mappa, _orzo) = felulettel("csoportos-panel-reteg")?;
    panelt_mutat(&mut proba, "mappa", 1, 2);
    // a panel jobb széle: a háttere látszik, felirat nincs rajta, és a Beállítások ablakán kívül esik
    let pont = |proba: &mut Proba| {
        utemek(proba, 2);
        kirajzol(&proba.ablak).get_pixel(960, 236).0
    };
    let hatter = [248, 248, 248];
    assert_eq!(pont(&mut proba), hatter, "a panel a könyvtárban látszik");
    proba.app.global::<DiavetitesAllapot>().set_nyitva(true);
    assert_ne!(pont(&mut proba), hatter, "a panel a diavetítés fölött van");
    proba.app.global::<DiavetitesAllapot>().set_nyitva(false);
    proba.app.global::<BeallitasokAllapot>().set_nyitva(true);
    assert_ne!(pont(&mut proba), hatter, "a panel a Beállítások fölött van");
    Ok(())
}

#[test]
fn a_hosszu_mappanev_kozepen_rovidul() -> Eredmeny {
    allapot_nullazasa();
    let jpg = fs::read(picasapy_referencia_fajl(
        "picasapy-idobelyeg/bemenet_1.jpg",
    )?)
    .map_err(|hiba| hiba.to_string())?;
    let tar = Tar::uj("csoportos-hosszu-nev")?;
    let (lib, gyorstar) = (tar.mappa("keptar")?, tar.mappa("gyorstar")?);
    ir(&lib.join(HOSSZU_NEV).join("a.jpg"), &jpg)?;
    let (mut proba, _orzo) = indit_proba(&gyorstar, &lib)?;
    utemek(&mut proba, 4);
    proba.kep_kattintas(0, &[])?;
    proba.menupont_kattintas("menuPicture", "menuBatchSepia")?;
    assert_eq!(panel(&proba).get_mappa().as_str(), HOSSZU_ROVIDITVE);
    var(&mut proba, "effekt", |_| van_visszavonas())?;
    assert_eq!(panel(&proba).get_mappa().as_str(), HOSSZU_ROVIDITVE);
    Ok(())
}
