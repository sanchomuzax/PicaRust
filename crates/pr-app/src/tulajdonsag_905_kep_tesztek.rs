//! #905: a Tulajdonságok panel PicaRust-képe a futó PicasaPy paneljéhez mérve.
//!
//! A mérce a `referencia/picasapy-tulajdonsagok/panel.png` (1000x680, magyar felület, Open Sans,
//! a `01_minta.jpg` kijelölésével); a területek a mellette álló `geometria.txt` elemei.

use std::io::Write;

use image::{imageops::crop_imm, RgbImage};
use slint::{ComponentHandle, Model};

use super::{
    elokeszit_ablakot, kepek_osszevetese, pngt_ment, rajzol_pufferbe, surgos_belyegkepeket_tolt,
    ElokeszitettAblak, KepernyokepCel, VARAKOZAS,
};
use crate::tulajdonsag_munkas::tulajdonsag_905_sorok::{referencia, referencia_sorok, Minta};
use crate::{TulajdonsagAllapot, TulajdonsagSor};

const SZELES: u32 = 1000;
const MAGAS: u32 = 680;
/// (név, x, y, szélesség, magasság, az eltérés határa ezrelékben)
///
/// A fájlnévsor határa 7%: a PicasaPy Qt-je a 12 px-es félkövér betűt függőlegesen képponthoz
/// igazítja (a sor teteje 1 px-szel magasabb), a Slint szoftveres rajzolója nem. Azonos elrendezésnél itt
/// 6,2% a mért eltérés, egyetlen képpontos elcsúszás már 12% fölötti értéket ad.
///
/// Az útvonalsorból csak az érték mérhető: a címkéje az eredeti Picasa szerint Hely, a futó magyar
/// PicasaPy viszont a nyers "Fájl útvonala" címkét rajzolja. A feliratot a sorok próbája védi, a
/// címke és az érték elrendezését a fájlméret teljes sora. A szűk terület csupa betű, ezért a
/// rajzolók eltérése itt 7,6%; hogy a 9% még fogja a hibát, azt egy képpontos elcsúszás ellenpróbája őrzi.
const TERULETEK: [(&str, u32, u32, u32, u32, usize); 6] = [
    ("fejlec", 720, 64, 280, 30, 50),
    ("csoportcim", 730, 103, 260, 17, 70),
    ("adatsor-utvonal-ertek", 730, 142, 260, 16, 90),
    ("adatsor-fajlmeret", 730, 162, 260, 32, 50),
    ("kulcsszosor", 730, 538, 260, 29, 50),
    ("teljes-panel", 720, 64, 280, 511, 50),
];

fn hiba(e: impl std::fmt::Display) -> String {
    e.to_string()
}

fn ki(sor: &str) -> Result<(), String> {
    std::io::stdout().write_all(sor.as_bytes()).map_err(hiba)
}

#[test]
fn a_tulajdonsag_panel_kepe_a_futo_picasapyval_egyezik() -> Result<(), String> {
    std::thread::spawn(meres)
        .join()
        .map_err(|_| "a mérőszál pánikolt".to_owned())?
}

fn meres() -> Result<(), String> {
    let minta = Minta::uj("kep")?;
    let cel = KepernyokepCel {
        gyoker: minta.keptar(),
        gyorstar: minta.gyorstar(),
        kimenet: minta.gyorstar().join("panel.png"),
        szelesseg: SZELES,
        magassag: MAGAS,
        aktiv_mappa: None,
        allapot: None,
        nezo_id: None,
        kereses: None,
        kijelolt: Some(0),
        cella_meret: 144,
        felirat_mod: "none".to_owned(),
    };
    let ElokeszitettAblak {
        ablak,
        app,
        mut kezelo,
        munkak,
        tarsitas: _tarsitas,
        _beallitasok,
    } = elokeszit_ablakot(&cel, false)?;
    kezelo.kepernyokep_tulajdonsagok(&app, &cel.gyorstar, VARAKOZAS)?;
    // a rács a fiók mellé tördel, és a bélyegképei újra elkészülnek
    for _ in 0..3 {
        let _ = rajzol_pufferbe(&ablak, SZELES, MAGAS);
        kezelo.kepernyokep_utem(&app);
    }
    surgos_belyegkepeket_tolt(
        &ablak,
        &app,
        &mut kezelo,
        &munkak,
        &cel.gyorstar,
        SZELES,
        MAGAS,
    );

    let panel = app.global::<TulajdonsagAllapot>();
    // a helyi útvonal helyére semleges kerül, a megmaradó modell soraiban
    let sorok = panel.get_sorok();
    for sorszam in 0..sorok.row_count() {
        if let Some(sor) = sorok.row_data(sorszam) {
            let ertek = minta.semlegesit(&sor.ertek).into();
            sorok.set_row_data(sorszam, TulajdonsagSor { ertek, ..sor });
        }
    }
    let puffer = rajzol_pufferbe(&ablak, SZELES, MAGAS);
    pngt_ment(&cel.kimenet, SZELES, MAGAS, &puffer)?;

    let mezo = |nev: &str| {
        referencia_sorok("01_minta.jpg")?
            .into_iter()
            .find(|(cimke, _)| cimke == nev)
            .map(|(_, ertek)| ertek)
            .ok_or_else(|| format!("hiányzó referenciamező: {nev}"))
    };
    let picarust = image::open(&cel.kimenet).map_err(hiba)?.into_rgb8();
    let picasapy = image::open(referencia("panel.png")?)
        .map_err(hiba)?
        .into_rgb8();
    let mut tul_nagy = Vec::new();
    for (nev, x, y, szel, mag, hatar) in TERULETEK {
        let kivag = |kep: &RgbImage| crop_imm(kep, x, y, szel, mag).to_image();
        let e = kepek_osszevetese(&kivag(&picarust), &kivag(&picasapy), 64)?;
        ki(&format!(
            "FELULETHUSEG: 905-tulajdonsagok-{nev} terulet={x},{y},{szel}x{mag} kuszob=64 eltero={}/{}\n",
            e.eltero_pixel, e.osszes_pixel
        ))?;
        if e.eltero_pixel * 1000 > e.osszes_pixel * hatar {
            tul_nagy.push(nev);
        }
        if nev == "adatsor-utvonal-ertek" {
            for elcsuszott_y in [y - 1, y + 1] {
                let elcsuszott = crop_imm(&picarust, x, elcsuszott_y, szel, mag).to_image();
                let e = kepek_osszevetese(&elcsuszott, &kivag(&picasapy), 64)?;
                assert!(
                    e.eltero_pixel * 1000 > e.osszes_pixel * hatar,
                    "a határ nem fogja az elcsúszást: {}/{}",
                    e.eltero_pixel,
                    e.osszes_pixel
                );
            }
        }
    }
    assert_eq!(panel.get_fajl_cim().as_str(), mezo("@cim")?);
    assert_eq!(panel.get_kulcsszavak().as_str(), mezo("@kulcsszavak")?);
    assert!(
        tul_nagy.is_empty(),
        "az eltérés a határ fölött: {tul_nagy:?}"
    );
    Ok(())
}
