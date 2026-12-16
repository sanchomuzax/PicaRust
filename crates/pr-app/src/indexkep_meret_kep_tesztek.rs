//! A Kis és Normál indexképek (#528) képösszevetése a PicasaPy-val: a rács, a csúszka és a
//! nyitott Nézet menü a pipával, mindkét méretnél.
//!
//! A referencia a `referencia/picasapy-indexkep-meret/`, az előállítója a
//! `tests/indexkep_meret_kep_picasapy.py`. A PicaRust-kép ugyanannak a próbaképtárnak a
//! képernyőkép-módbeli rajza `--cella-meret` szerint.

use std::io::Write;
use std::path::{Path, PathBuf};

use super::{keptar_ir, kivag_es_ment, TesztMappa, MAGASSAG, SZELESSEG};
use crate::kepernyokep::{
    keszit_menuvel, picasapy_referencia_fajl, png_osszevetese, KepernyokepCel,
};

/// A mért területek (x, y, szélesség, magasság): a rács belseje, a csúszka foglalata, a Nézet
/// menü Kis és Normál tétele együtt, azon belül a pipa oszlopa a saját tételénél.
const RACS: (u32, u32, u32, u32) = (272, 90, 722, 459);
const CSUSZKA: (u32, u32, u32, u32) = (598, 595, 127, 22);
const MENU_TETELEK: (u32, u32, u32, u32) = (109, 62, 230, 58);
const PIPA_KIS: (u32, u32, u32, u32) = (110, 66, 24, 21);
const PIPA_NORMAL: (u32, u32, u32, u32) = (110, 95, 24, 21);

/// A PicaRust-ablak a próbaképtárral, a kért bélyegmérettel, kérésre nyitott menüvel.
fn picarust_kep(alap: &Path, meret: u16, menu: Option<&'static str>) -> Result<PathBuf, String> {
    let keptar = alap.join("keptar");
    let gyorstar = alap.join("gyorstar");
    keptar_ir(&keptar, &gyorstar)?;
    let kimenet = alap.join(format!("pr-{meret}-{}.png", menu.unwrap_or("menu-nelkul")));
    let cel = KepernyokepCel {
        gyoker: keptar,
        gyorstar,
        kimenet: kimenet.clone(),
        szelesseg: SZELESSEG,
        magassag: MAGASSAG,
        aktiv_mappa: None,
        allapot: None,
        nezo_id: None,
        kereses: None,
        kijelolt: None,
        cella_meret: meret,
        felirat_mod: "none".to_owned(),
    };
    std::thread::spawn(move || keszit_menuvel(&cel, menu))
        .join()
        .map_err(|_| "a képernyőkép-szál pánikolt".to_string())??;
    Ok(kimenet)
}

/// Kivágja a területet mindkét képből, kiírja a `FELULETHUSEG:` sort, és 5% fölött a hibát adja.
fn osszevet(
    alap: &Path,
    nev: &str,
    (x, y, szel, mag): (u32, u32, u32, u32),
    picarust: &Path,
    picasapy: &str,
) -> Result<Option<String>, String> {
    let pr = alap.join(format!("{nev}-pr.png"));
    let py = alap.join(format!("{nev}-py.png"));
    kivag_es_ment(picarust, &pr, x, y, szel, mag)?;
    let referencia = picasapy_referencia_fajl(&format!("picasapy-indexkep-meret/{picasapy}"))?;
    kivag_es_ment(&referencia, &py, x, y, szel, mag)?;
    let elteres = png_osszevetese(&pr, &py, 64)?;
    let sor = format!(
        "FELULETHUSEG: {nev} terulet={x},{y},{szel}x{mag} kuszob=64 eltero={}/{}\n",
        elteres.eltero_pixel, elteres.osszes_pixel
    );
    std::io::stdout()
        .write_all(sor.as_bytes())
        .map_err(|hiba| hiba.to_string())?;
    Ok((elteres.eltero_pixel * 100 > elteres.osszes_pixel * 5).then(|| nev.to_owned()))
}

#[test]
fn a_ket_meret_racsa_csuszkaja_es_pipaja_egyezik_a_picasapyvel() -> Result<(), String> {
    let alap = TesztMappa::uj("indexkep-meret")?;
    let mut tul_nagy = Vec::new();
    for meret in [96_u16, 144] {
        let csukott = picarust_kep(&alap.0, meret, None)?;
        let nyitott = picarust_kep(&alap.0, meret, Some("menuView"))?;
        let py = format!("picasapy-{meret}.png");
        let py_menu = format!("picasapy-{meret}-menu.png");
        for (nev, terulet, pr, referencia) in [
            ("racs", RACS, &csukott, &py),
            ("csuszka", CSUSZKA, &csukott, &py),
            ("nezet-menu-tetelek", MENU_TETELEK, &nyitott, &py_menu),
            ("nezet-menu-pipa-kis", PIPA_KIS, &nyitott, &py_menu),
            ("nezet-menu-pipa-normal", PIPA_NORMAL, &nyitott, &py_menu),
        ] {
            let nev = format!("indexkep{meret}-{nev}");
            tul_nagy.extend(osszevet(&alap.0, &nev, terulet, pr, referencia)?);
        }
    }
    assert!(tul_nagy.is_empty(), "az eltérés 5% fölött: {tul_nagy:?}");
    Ok(())
}
