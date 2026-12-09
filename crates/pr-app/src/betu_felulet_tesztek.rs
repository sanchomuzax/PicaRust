//! A beágyazott Open Sans a PicasaPy-ban mért szélességekkel (#419).
//!
//! A PicasaPy az egész felületen a csomagolt Open Sans Regular és Bold betűt használja. A
//! PicaRust ugyanezt a két fájlt ágyazza a programba, ezért a feliratok szélessége a rendszer
//! betűitől függetlenül egyezik a PicasaPy-ban mért értékkel (`betu_picasapy_meres.py`). A
//! Regular feliratokat a menüsor címei mérik (a szélesség a felirat + belső margó), a vastagokat
//! az állapotsor szövege; mindkettő a valódi főablakban, a valódi `app.slint` betűjével.

use std::io::Write;

use slint::{ComponentHandle, ModelRc, VecModel};

use super::probapad::Proba;
use crate::{MenuAllapot, MenuCim};

include!("../tests/data/betu_picasapy_meres.rs");

/// A menüsor címének belső margója a felirat két oldalán: a `MenuCimElem` szélessége a felirat
/// természetes szélessége + 12 px.
const CIM_MARGO: f32 = 12.0;
/// A megengedett eltérés a PicasaPy Qt-szövegelrendezésétől képpontban. A Qt törtképpontos
/// szélességet ad, a Slint egész képpontra kerekítettet, és a Bold előrehaladásait kissé
/// szélesebbnek számolja: a mért legnagyobb eltérés Regularnál 0,73, Boldnál 1,19 px (280 px
/// széles mondaton). A Colab tartalékbetűjével a mondatok 59-87 px-t, a hosszabb címek 4-15 px-t
/// tértek el, egy hamis vastagítás pedig legalább 3 px-t (a Kilépés Regular 39,9, Bold 43,0 px).
const TURES: f32 = 1.5;

/// A mért szélesség és a PicaRust szélessége egy sorban, hogy a futás kimenete mutassa a számokat.
fn jelent(fajta: &str, mert: &SzovegMeres, tenyleges: f32) -> Result<(), String> {
    writeln!(
        std::io::stdout(),
        "BETU_MERES: {fajta} {:?} picasapy={} picarust={tenyleges:.3} elteres={:.3}",
        mert.szoveg,
        mert.szelesseg,
        tenyleges - mert.szelesseg
    )
    .map_err(|hiba| hiba.to_string())
}

fn egyezik(fajta: &str, mert: &SzovegMeres, tenyleges: f32) -> Result<(), String> {
    jelent(fajta, mert, tenyleges)?;
    if (tenyleges - mert.szelesseg).abs() > TURES {
        return Err(format!(
            "a(z) {:?} felirat {fajta} szélessége {tenyleges:.3} px, a PicasaPy-ban mért \
             {} px (megengedett eltérés: {TURES} px)",
            mert.szoveg, mert.szelesseg
        ));
    }
    Ok(())
}

#[test]
fn a_regular_feliratok_szelessege_a_picasapy_meresevel_egyezik() -> Result<(), String> {
    let proba = Proba::uj()?;
    let mertek: Vec<&SzovegMeres> = SZOVEG_MERESEK.iter().filter(|m| !m.vastag).collect();
    let cimek: Vec<MenuCim> = mertek
        .iter()
        .enumerate()
        .map(|(sorszam, mert)| MenuCim {
            azonosito: format!("betu-{sorszam}").into(),
            felirat: mert.szoveg.into(),
            panel: 0,
        })
        .collect();
    proba.rajzoltak.borrow_mut().clear();
    proba
        .app
        .global::<MenuAllapot>()
        .set_cimek(ModelRc::new(VecModel::from(cimek)));
    proba.rajz();

    let rajzoltak = proba.panel_sorai(-1);
    assert_eq!(
        rajzoltak.len(),
        mertek.len(),
        "nem rajzolódott ki minden mért felirat: {rajzoltak:?}"
    );
    let mut hibak = Vec::new();
    for (mert, sor) in mertek.iter().zip(&rajzoltak) {
        assert_eq!(sor.felirat, mert.szoveg, "a sorrend nem egyezik");
        if let Err(hiba) = egyezik("Regular", mert, sor.szelesseg - CIM_MARGO) {
            hibak.push(hiba);
        }
    }
    assert!(hibak.is_empty(), "{}", hibak.join("\n"));
    Ok(())
}

#[test]
fn a_vastag_feliratok_szelessege_a_picasapy_meresevel_egyezik() -> Result<(), String> {
    let proba = Proba::uj()?;
    let mut hibak = Vec::new();
    let mut vastagok = 0;
    for mert in SZOVEG_MERESEK.iter().filter(|m| m.vastag) {
        proba.app.set_allapot(mert.szoveg.into());
        proba.rajz();
        vastagok += 1;
        if let Err(hiba) = egyezik("Bold", mert, proba.app.get_allapot_szoveg_szelesseg()) {
            hibak.push(hiba);
        }
    }
    assert!(vastagok >= 4, "kevés a mért vastag felirat: {vastagok}");
    assert!(hibak.is_empty(), "{}", hibak.join("\n"));
    Ok(())
}
