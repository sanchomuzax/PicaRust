//! A húzással átrendezett rács képe a PicasaPy képe mellett (#970). A két kivágást a
//! `kezi_sorrend_kep_picasapy.py` készíti, hiányuk bukás.
use super::*;
use crate::kepernyokep::{kepek_osszevetese, picasapy_referencia_fajl};
use image::{Rgb, RgbImage};
use std::io::Write;

const TERULET: [u32; 4] = [280, 240, 530, 132];
const KUSZOB: u8 = 64;
const HATAR: f64 = 0.01;
const SEMLEGES_HELY: (f32, f32) = (640.0, 480.0);

fn kivagas(k: &mut Kepernyo) -> Result<RgbImage, String> {
    let bajtok = k.rajzol().iter().flat_map(|p| [p.r, p.g, p.b]).collect();
    let kep = RgbImage::from_raw(1000, 680, bajtok).ok_or("hibás képméret")?;
    let [x, y, szel, mag] = TERULET;
    Ok(image::imageops::crop_imm(&kep, x, y, szel, mag).to_image())
}

/// Megvárja, amíg a bélyegképek betöltődnek, és a rajz fél másodpercig nem változik.
fn allo_kep(k: &mut Kepernyo) -> Result<RgbImage, String> {
    let veg = Instant::now() + Duration::from_secs(20);
    let mut elozo = kivagas(k)?;
    let mut egyezik = 0;
    while egyezik < 10 && Instant::now() < veg {
        std::thread::sleep(Duration::from_millis(50));
        k.utemek(1);
        let uj = kivagas(k)?;
        egyezik = if uj == elozo { egyezik + 1 } else { 0 };
        elozo = uj;
    }
    Ok(elozo)
}

fn referencia(nev: &str) -> Result<RgbImage, String> {
    let ut = picasapy_referencia_fajl(&format!("picasapy-kezi-sorrend/{nev}.png"))?;
    Ok(image::open(&ut)
        .map_err(|h| format!("{} nem olvasható: {h}", ut.display()))?
        .into_rgb8())
}

#[test]
fn a_huzassal_atrendezett_racs_kepe_a_picasapyval_egyezik() -> Eredmeny {
    let tar = Tar::uj("kezi-kep")?;
    let (lib, gyorstar) = (tar.mappa("Képtár")?, tar.mappa("gyorstar")?);
    let mappa = lib.join("csalad");
    fs::create_dir_all(&mappa).map_err(|h| h.to_string())?;
    for (nev, szin) in [
        ("a.png", [200, 40, 40]),
        ("b.png", [40, 160, 60]),
        ("c.png", [40, 70, 200]),
    ] {
        RgbImage::from_pixel(640, 480, Rgb(szin))
            .save(mappa.join(nev))
            .map_err(|h| h.to_string())?;
    }
    let mut k = kepernyo_tarbol(tar, &gyorstar, lib, mappa.clone(), mappa.clone())?;
    let _orzo = rendezoszallal(&k)?;
    crate::munkasok::indit_belyegkep_szalak(
        1,
        &k.proba.kezelo.munkak,
        k.proba.kezelo.eredmeny_kuldo(),
        &gyorstar,
    );
    let (huzott, cel) = (
        k.cella(&mappa.join("c.png"))?,
        k.cella(&mappa.join("a.png"))?,
    );
    k.kattint(huzott, &[]);
    k.mozgat(SEMLEGES_HELY);
    let elotte = allo_kep(&mut k)?;
    k.kattint(huzott, &[]);
    k.huz(huzott, cel);
    k.felenged(cel);
    k.var("a rács rendeződik", |k| {
        racs_nevek(k) == ["c.png", "a.png", "b.png"]
    })?;
    k.mozgat(SEMLEGES_HELY);
    let utana = allo_kep(&mut k)?;

    let [x, y, szel, mag] = TERULET;
    for (nev, kep, masik) in [("elotte", &elotte, &utana), ("utana", &utana, &elotte)] {
        let minta = referencia(nev)?;
        let e = kepek_osszevetese(kep, &minta, KUSZOB)?;
        writeln!(
            std::io::stdout(),
            "FELULETHUSEG: kezi-sorrend-{nev} terulet={x},{y},{szel}x{mag} kuszob={KUSZOB} eltero={}/{}",
            e.eltero_pixel, e.osszes_pixel
        )
        .map_err(|h| h.to_string())?;
        // ellenpróba: a másik sorrend képe nem férhet bele a határba
        let rossz = kepek_osszevetese(masik, &minta, KUSZOB)?;
        assert!(
            e.eltero_arany() <= HATAR && rossz.eltero_arany() > HATAR,
            "{nev}: eltérés {}/{}, ellenpróba {}",
            e.eltero_pixel,
            e.osszes_pixel,
            rossz.eltero_pixel
        );
    }
    Ok(())
}
