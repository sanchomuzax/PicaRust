//! A Csoportos szerkesztés almenü élő vörösszem-sora a PicasaPy sorához mérve (#944).
//! Referencia: `referencia/picasapy-csoportos-menu-944`, a
//! `tests/csoportos_menu_kep_picasapy_944.py` készíti.

use std::io::Write;

use image::{imageops, RgbImage};
use slint::PhysicalSize;

use super::probapad::{Proba, SZELES};
use crate::kepernyokep::oldalsav_olvasatlan_tesztek::ketiranyu_kepek;
use crate::kepernyokep::{kepek_osszevetese, picasapy_referencia_fajl};

const REFERENCIA: &str = "picasapy-csoportos-menu-944/vorosszem-sor.png";
// A felirat sávja a sor bal felső sarkához képest: x, y, szélesség, magasság.
const TARTALOM: [u32; 4] = [3, 3, 201, 23];

/// A sor tartalma az almenü valódi kattintásos megnyitása után, a mutató a menükön kívül.
fn sor_kepe(proba: &Proba, kijelolt: bool) -> Result<(RgbImage, u32, u32), String> {
    proba.app.set_van_kijeloles(kijelolt);
    proba.app.set_van_foto_kijeloles(kijelolt);
    crate::menusor_felulet::frissits(&proba.app);
    let cim = proba
        .cimek
        .iter()
        .position(|cim| cim.felirat.replace('&', "") == "Kép")
        .ok_or("a Kép menücím hiányzik")?;
    let sorok = proba.menut_nyit(cim)?;
    let nyito = proba.keresd(&sorok, "menuPictureBatchEdit")?;
    proba.rajzoltak.borrow_mut().clear();
    proba.sorra_kattint(&nyito);
    let panel = proba.tetel(nyito.panel, nyito.sor)?.almenu;
    proba.rajz();
    let sor = proba.keresd(&proba.panel_sorai(panel), "menuBatchAutoRedeye")?;
    assert_eq!(
        proba.tetel(sor.panel, sor.sor)?.tiltott,
        !kijelolt,
        "a vörösszem-sor a kijelölés szerint él"
    );
    proba.mutat(SZELES as f32 - 10.0, 660.0);
    let bajtok: Vec<u8> = proba.rajz().iter().flat_map(|p| [p.r, p.g, p.b]).collect();
    let magas = (bajtok.len() / (SZELES * 3)) as u32;
    let kep = RgbImage::from_raw(SZELES as u32, magas, bajtok).ok_or("hibás rajzpuffer")?;
    let [bal, fent, szeles, magas] = TARTALOM;
    let (x, y) = (sor.x.round() as u32 + bal, sor.y.round() as u32 + fent);
    let tartalom = imageops::crop_imm(&kep, x, y, szeles, magas).to_image();
    Ok((tartalom, x, y))
}

#[test]
fn a_csoportos_vorosszem_sora_a_picasapy_sorahoz_merheto_944() -> Result<(), String> {
    let teljes = image::open(picasapy_referencia_fajl(REFERENCIA)?)
        .map_err(|h| h.to_string())?
        .into_rgb8();
    let [bal, fent, szeles, magas] = TARTALOM;
    let minta = imageops::crop_imm(&teljes, bal, fent, szeles, magas).to_image();
    let proba = Proba::uj_magassag(680)?;
    proba.ablak.set_size(PhysicalSize::new(SZELES as u32, 680));
    let (elo, x, y) = sor_kepe(&proba, true)?;
    // a két rajzoló betűköze fél képponttal eltér: a döntő szám az 1 képpontos kétirányú
    // tűrésű, a tűrés nélküli is kiírva
    let szoros = kepek_osszevetese(&elo, &minta, 64)?;
    let (eltero, osszes) = ketiranyu_kepek(&elo, &minta)?;
    writeln!(
        std::io::stdout(),
        "FELULETHUSEG: csoportos-vorosszem-sor terulet={x},{y},{szeles}x{magas} kuszob=64 eltero={}/{osszes} ketiranyu-1px={eltero}/{osszes}",
        szoros.eltero_pixel
    )
    .map_err(|h| h.to_string())?;
    // ellenpróbák: a letiltott, halvány sor és a csonka felirat ugyanígy mérve bukik
    let (tiltott, _, _) = sor_kepe(&proba, false)?;
    let mut csonka = elo.clone();
    for (x, y) in (150..szeles).flat_map(|x| (0..magas).map(move |y| (x, y))) {
        csonka.put_pixel(x, y, image::Rgb([255; 3]));
    }
    for (nev, rontott) in [("letiltott", tiltott), ("csonka", csonka)] {
        let (rossz, _) = ketiranyu_kepek(&rontott, &minta)?;
        assert!(
            rossz * 100 > osszes * 3,
            "a(z) {nev} sor is átment: {rossz}"
        );
    }
    assert!(eltero * 100 <= osszes * 3, "a sor eltér: {eltero}/{osszes}");
    Ok(())
}
