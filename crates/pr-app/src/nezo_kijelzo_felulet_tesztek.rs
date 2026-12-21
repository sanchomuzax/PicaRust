//! A néző nagy képe a PicasaPy-jal összevetve (#627): ugyanaz a valódi fotó
//! ugyanabban az 1000x680-as ablakban. A referenciát a
//! `crates/pr-app/tests/nezo_kep_627_picasapy.py` készíti (`referencia/README.md`).

use std::sync::mpsc;

use image::imageops::crop_imm;
use image::RgbImage;
use pr_thumbs::belyegkep::Pixelek;
use slint::Image;

use super::tesztek::{kirajzol, varj_kijelzore};
use super::{bekot, illesztett};
use crate::kepernyokep::{kepek_osszevetese, picasapy_referencia_fajl};
use crate::racsmodell::kep_slintbe;
use crate::ures_allapot::tesztek::probaablak;

/// A PicasaPy képterülete a `geometria.txt` szerint: x, y, szélesség, magasság.
const TERULET: (u32, u32, u32, u32) = (294, 89, 692, 456);
/// A PicasaPy a fotó jobb alsó sarkába gombokat rajzol: az alsó sáv kimarad.
const ALSO_SAV: u32 = 40;
/// A fotó szélén a két program fél képpontnyi kerekítése eltérhet.
const SZEGELY: u32 = 4;
/// Csatornánkénti tűrés: a két JPEG-dekódoló és a két simító szűrő eltérése.
const KUSZOB: u8 = 8;

/// A fotó festett része a képterületen: a háttértől eltérő oszlopok.
fn festett(kep: &RgbImage) -> Option<RgbImage> {
    let (tx, ty, szel, mag) = TERULET;
    let hatter = *kep.get_pixel(tx, ty + mag / 2);
    let mut oszlopok = (tx..tx + szel)
        .filter(|&x| (ty..ty + mag - ALSO_SAV).any(|y| *kep.get_pixel(x, y) != hatter));
    let elso = oszlopok.next()?;
    let utolso = oszlopok.next_back().unwrap_or(elso);
    Some(crop_imm(kep, elso, ty, utolso - elso + 1, mag).to_image())
}

/// Az összevetett belső rész: a szegély és az alsó gombsáv nélkül.
fn belso(kep: &RgbImage) -> RgbImage {
    let (szel, mag) = kep.dimensions();
    crop_imm(
        kep,
        SZEGELY,
        SZEGELY,
        szel.saturating_sub(2 * SZEGELY),
        mag.saturating_sub(SZEGELY + ALSO_SAV),
    )
    .to_image()
}

fn eltero_arany(kapott: &RgbImage, vart: &RgbImage) -> Result<(f64, String), String> {
    let elteres = kepek_osszevetese(&belso(kapott), &belso(vart), KUSZOB)?;
    let arany = elteres.eltero_pixel as f64 / elteres.osszes_pixel as f64;
    Ok((
        arany,
        format!("{}/{}", elteres.eltero_pixel, elteres.osszes_pixel),
    ))
}

fn kep(relativ: &str) -> Result<RgbImage, String> {
    let ut = picasapy_referencia_fajl(relativ)?;
    Ok(image::open(ut).map_err(|h| h.to_string())?.into_rgb8())
}

fn proba() -> Result<(), String> {
    let minta = kep("picasapy-nezo-627/minta.jpg")?;
    let picasapy = festett(&kep("picasapy-nezo-627/picasapy-nezo-627.png")?)
        .ok_or("a PicasaPy-képen nincs fotó")?;
    let (ablak, app) = probaablak()?;
    let (ki, be) = mpsc::channel();
    bekot(&app, &ki);
    app.set_nezo_nyitva(true);
    app.set_nezo_kep(kep_slintbe(&Pixelek::from(minta.clone())));
    let doboz = (TERULET.2, TERULET.3);
    varj_kijelzore(&app, &be, illesztett(minta.dimensions(), doboz))?;
    let uj = festett(&kirajzol(&ablak)).ok_or("a PicaRust-képen nincs fotó")?;
    // kontroll: a kész kép nélkül a Slint simítás nélkül méretez
    app.set_nezo_kijelzo(Image::default());
    let nyers = festett(&kirajzol(&ablak)).ok_or("a nyers képen nincs fotó")?;
    let (uj_arany, uj_szam) = eltero_arany(&uj, &picasapy)?;
    let (nyers_arany, nyers_szam) = eltero_arany(&nyers, &picasapy)?;
    // az összevetett belső rész helye az ablakban; a fotó a képterületen középen áll
    let (szel, mag) = belso(&picasapy).dimensions();
    let x = TERULET.0 + (TERULET.2 - picasapy.width()) / 2 + SZEGELY;
    let y = TERULET.1 + SZEGELY;
    let sor = format!(
        "FELULETHUSEG: nezo-nagy-kep terulet={x},{y},{szel}x{mag} kuszob={KUSZOB} eltero={uj_szam} (simitas nelkul {nyers_szam})\n"
    );
    std::io::Write::write_all(&mut std::io::stdout(), sor.as_bytes()).map_err(|h| h.to_string())?;
    // mérve 2026-12-21 (Colab): simítva 4034/278512 (1,45%), simítás nélkül 77068/278512 (27,7%)
    assert!(uj_arany <= 0.025, "a nagy kép eltér a PicasaPytól: {sor}");
    assert!(
        nyers_arany >= 2.0 * uj_arany,
        "a kontroll nem különbözik, a mérés nem érzékeny: {sor}"
    );
    Ok(())
}

#[test]
fn a_nagy_kep_simitva_ugyanaz_mint_a_picasapy_nezojeben() -> Result<(), String> {
    std::thread::spawn(proba)
        .join()
        .map_err(|_| "a próbaszál összeomlott".to_owned())?
}
