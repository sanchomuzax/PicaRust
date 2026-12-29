//! A futó háttérkép-beállítás letiltott menüsora a PicasaPy letiltott sorához mérve (#930).
//! Referencia: `referencia/picasapy-hatterkep-930-menu`, a
//! `tests/hatterkep_930_menu_picasapy.py` készíti.

use std::io::Write;

use image::{imageops, Rgb, RgbImage};
use slint::{ComponentHandle, PhysicalSize};

use super::probapad::{Proba, SZELES};
use crate::kepernyokep::{kepek_osszevetese, picasapy_referencia_fajl, KepElteres};

const REFERENCIA: &str = "picasapy-hatterkep-930-menu/letiltott-asztal.png";
// A sor tartalma (a felirat sávja) a sor bal felső sarkához képest: x, y, szélesség, magasság.
// A teljes 200x29-es sor üres széle felhígítaná az eltérés arányát.
const TARTALOM: [u32; 4] = [3, 3, 194, 23];

fn hiba(e: impl std::fmt::Display) -> String {
    e.to_string()
}

fn kiir(sor: &str) -> Result<(), String> {
    std::io::stdout().write_all(sor.as_bytes()).map_err(hiba)
}

/// Nyitott Létrehozás menü; a kép és a háttérkép-tétel bal felső sarka. A platform szálanként
/// egyszer állítható be, ezért egy próbapad méretezi át az ablakot.
fn nyitott_menu(proba: &Proba, magassag: u32, fut: bool) -> Result<(RgbImage, u32, u32), String> {
    proba
        .ablak
        .set_size(PhysicalSize::new(SZELES as u32, magassag));
    proba
        .app
        .global::<crate::felulet_generalt::HatterkepAllapot>()
        .set_fut(fut);
    crate::menusor_felulet::frissits(&proba.app);
    let cim = proba
        .cimek
        .iter()
        .position(|cim| cim.felirat.contains("Létrehozás"))
        .ok_or("a Létrehozás menücím hiányzik")?;
    let sorok = proba.menut_nyit(cim)?;
    let sor = proba.keresd(&sorok, "menuCreateWallpaper")?;
    assert_eq!(
        proba.tetel(sor.panel, sor.sor)?.tiltott,
        fut,
        "a futó beállítás nem szerint tiltott a menüpont"
    );
    let bajtok: Vec<u8> = proba.rajz().iter().flat_map(|p| [p.r, p.g, p.b]).collect();
    let magas = (bajtok.len() / (SZELES * 3)) as u32;
    let kep = RgbImage::from_raw(SZELES as u32, magas, bajtok)
        .ok_or("a menüsor rajzpufferének mérete hibás")?;
    Ok((kep, sor.x.round() as u32, sor.y.round() as u32))
}

fn tul_sok(elteres: &KepElteres) -> bool {
    elteres.eltero_pixel * 100 > elteres.osszes_pixel * 5
}

#[test]
fn a_futo_hatterkep_menusora_a_picasapy_letiltott_soraval_egyezik() -> Result<(), String> {
    let teljes = image::open(picasapy_referencia_fajl(REFERENCIA)?)
        .map_err(hiba)?
        .into_rgb8();
    let [bal, fent, szeles, magas] = TARTALOM;
    let minta = imageops::crop_imm(&teljes, bal, fent, szeles, magas).to_image();
    let mut hibasak = Vec::new();
    let proba = Proba::uj_magassag(680)?;
    proba.app.set_van_kijeloles(true);
    proba.app.set_van_foto_kijeloles(true);
    for magassag in [675, 680, 685] {
        let (kep, x, y) = nyitott_menu(&proba, magassag, true)?;
        let (x, y) = (x + bal, y + fent);
        let sor = imageops::crop_imm(&kep, x, y, szeles, magas).to_image();
        let elteres = kepek_osszevetese(&sor, &minta, 64)?;
        kiir(&format!(
            "FELULETHUSEG: hatterkep-futas-{magassag} terulet={x},{y},{szeles}x{magas} kuszob=64 eltero={}/{}\n",
            elteres.eltero_pixel, elteres.osszes_pixel
        ))?;
        if tul_sok(&elteres) {
            hibasak.push(magassag);
        }
    }
    // ellenpróba: az üres sort és az élő (fekete feliratú) sort is észreveszi
    let hatter = *minta.get_pixel(szeles - 4, magas / 2);
    let ures = RgbImage::from_pixel(szeles, magas, Rgb([hatter[0], hatter[1], hatter[2]]));
    let (elo_kep, x, y) = nyitott_menu(&proba, 680, false)?;
    let elo = imageops::crop_imm(&elo_kep, x + bal, y + fent, szeles, magas).to_image();
    for (nev, rontott) in [("ures-sor", ures), ("elo-sor", elo)] {
        let elteres = kepek_osszevetese(&rontott, &minta, 64)?;
        kiir(&format!(
            "ELLENPROBA: hatterkep-menu-{nev} eltero={}/{}\n",
            elteres.eltero_pixel, elteres.osszes_pixel
        ))?;
        assert!(tul_sok(&elteres), "a képösszevetés nem veszi észre: {nev}");
    }
    assert!(hibasak.is_empty(), "5% fölötti eltérés: {hibasak:?}");
    Ok(())
}
