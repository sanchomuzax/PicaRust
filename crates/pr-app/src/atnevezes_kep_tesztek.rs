//! Az Átnevezés ablakának összevetése a PicasaPy képével (#702): színek, vezérlők és a feliratok
//! helye.

use super::*;

/// A sötét képpontok határoló doboza a megadott területen: bal, felső, jobb, alsó széle.
fn festek_doboza(
    kep: &RgbImage,
    (x, y, szel, mag): (u32, u32, u32, u32),
) -> Result<[u32; 4], String> {
    let sotet: Vec<(u32, u32)> = (y..y + mag)
        .flat_map(|sor| (x..x + szel).map(move |oszlop| (oszlop, sor)))
        .filter(|&(oszlop, sor)| kep.get_pixel(oszlop, sor).0.iter().all(|&c| c < 120))
        .collect();
    let szele = |ertek: Option<u32>| ertek.ok_or_else(|| "nincs felirat a területen".to_owned());
    Ok([
        szele(sotet.iter().map(|p| p.0).min())?,
        szele(sotet.iter().map(|p| p.1).min())?,
        szele(sotet.iter().map(|p| p.0).max())?,
        szele(sotet.iter().map(|p| p.1).max())?,
    ])
}

/// A felirat alapvonala a PicasaPy-éval azonos, a többi széle legfeljebb 1 képponttal tér el.
fn felirat_helye(
    allapot: &str,
    sajat: &RgbImage,
    minta: &str,
    terulet: (u32, u32, u32, u32),
) -> Eredmeny {
    let ut =
        crate::kepernyokep::picasapy_referencia_fajl(&format!("picasapy-athelyezes/{minta}.png"))?;
    let minta = image::open(ut).map_err(|h| h.to_string())?.into_rgb8();
    let mert = festek_doboza(sajat, terulet)?;
    let vart = festek_doboza(&minta, terulet)?;
    let kozel = mert.iter().zip(&vart).all(|(m, v)| m.abs_diff(*v) <= 1);
    if !kozel || mert[3] != vart[3] {
        return Err(format!(
            "{allapot}: a felirat helye {mert:?}, elvárt {vart:?}"
        ));
    }
    Ok(())
}

/// Az Átnevezés ablaka (#702) üres és bejelölt jelölőkkel: a teljes ablak, a Példa sor és a gombok.
#[test]
fn az_atnevezes_ablaka_a_picasapy_kepevel_egyezik() -> Eredmeny {
    let proba = Proba::uj(680)?;
    let felulet = proba.app.global::<AthelyezesAllapot>();
    felulet.set_atnevezes_db(1);
    felulet.set_atnevezes_nev("kep".into());
    felulet.set_atnevezes_nyitott_nev("".into());
    felulet.set_lap(AthelyezesLap::Atnevezes);
    for (minta, jelolok) in [
        ("atnevezes", (false, false)),
        ("atnevezes-jelolok", (true, true)),
    ] {
        atnevezes::jelolok_frissit(&proba.app, jelolok);
        let kep = pillanatkep(&proba)?;
        for (resz, terulet) in [
            ("ablak", (344, 214, 312, 212)),
            ("jelolok", (477, 324, 14, 37)),
            ("gombok", (484, 395, 166, 25)),
        ] {
            let sarok = (terulet.0, terulet.1);
            osszevet(&format!("{minta}-{resz}"), &kep, sarok, minta, terulet)?;
        }
        for (resz, terulet) in [
            ("darab", (346, 247, 294, 21)),
            ("kerdes", (346, 269, 304, 20)),
            ("befoglalas", (346, 318, 129, 22)),
            ("datum", (495, 322, 105, 19)),
            ("felbontas", (495, 343, 105, 19)),
            ("pelda", (350, 364, 300, 21)),
            ("atnevezes", (488, 398, 72, 19)),
            ("megse", (574, 398, 72, 19)),
        ] {
            felirat_helye(&format!("{minta}-{resz}"), &kep, minta, terulet)?;
        }
    }
    Ok(())
}
