//! A rács nagyítójának képe a PicasaPy mért képe mellett, és a csoport alsó határa (#1015).
use super::racs_tesztek::Proba;
use crate::felulet_generalt::RacsNagyitoAllapot;
use slint::platform::{PointerEventButton, WindowEvent};
use slint::{ComponentHandle, LogicalPosition};
use std::io::Write;
use std::time::Duration;

const KESZLET: &str = "picasapy-racs-nagyito-1015";
const MERO: &str = "racs_nagyito_kep_picasapy_1015.py";
const KAPCSOLO: (f32, f32) = (578.5, 606.0);

/// A mérő kockamintája (`minta`): két képpontos elcsúszás is a határ fölé viszi az eltérést.
fn minta(x: u32, y: u32) -> image::Rgb<u8> {
    let (ox, oy) = (x / 13, y / 11);
    let csatorna = |a: u32, b: u32| ((ox * a + oy * b) % 256) as u8;
    image::Rgb([csatorna(37, 91), csatorna(101, 53), csatorna(67, 29)])
}

fn kepernyo(proba: &Proba) -> Result<image::RgbImage, String> {
    let meret = proba.ablak.size();
    let mut puffer = vec![slint::Rgb8Pixel::default(); (meret.width * meret.height) as usize];
    proba.ablak.request_redraw();
    proba.ablak.draw_if_needed(|rajzolo| {
        rajzolo.render(&mut puffer, meret.width as usize);
    });
    let bajtok = puffer.iter().flat_map(|p| [p.r, p.g, p.b]).collect();
    image::RgbImage::from_raw(meret.width, meret.height, bajtok)
        .ok_or_else(|| "a kirajzolt kép mérete hibás".to_string())
}

fn utemez(proba: &mut Proba) {
    slint::platform::update_timers_and_animations();
    proba.kezelo.utem(&proba.app);
    std::thread::sleep(Duration::from_millis(10));
}

fn mozgat(proba: &Proba, (x, y): (f32, f32)) {
    let position = LogicalPosition::new(x, y);
    proba
        .app
        .window()
        .dispatch_event(WindowEvent::PointerMoved { position });
}

fn lenyom(proba: &mut Proba, (x, y): (f32, f32)) {
    mozgat(proba, (x, y));
    proba
        .app
        .window()
        .dispatch_event(WindowEvent::PointerPressed {
            position: LogicalPosition::new(x, y),
            button: PointerEventButton::Left,
        });
    proba.kezelo.utem(&proba.app);
}

/// Egy terület eltérése a PicasaPy-képtől; a hibaüzenet üres, ha a határon belül van.
fn merj(
    allapot: &str,
    fajl: &str,
    kep: &image::RgbImage,
    py_hely: (u32, u32),
    hely: (u32, u32),
    (szel, mag): (u32, u32),
) -> Result<Option<String>, String> {
    let mappa = crate::kepernyokep::picasapy_referencia_mappa(KESZLET, MERO, None)?;
    let ut = crate::kepernyokep::referencia_mappabol(&mappa, KESZLET, fajl, MERO)?;
    let py = image::open(&ut)
        .map_err(|hiba| format!("{} nem olvasható: {hiba}", ut.display()))?
        .into_rgb8();
    let vart = image::imageops::crop_imm(&py, py_hely.0, py_hely.1, szel, mag).to_image();
    let kapott = image::imageops::crop_imm(kep, hely.0, hely.1, szel, mag).to_image();
    let e = crate::kepernyokep::kepek_osszevetese(&vart, &kapott, 64)?;
    writeln!(
        std::io::stdout().lock(),
        "FELULETHUSEG: {allapot} terulet={},{},{szel}x{mag} kuszob=64 eltero={}/{}",
        hely.0,
        hely.1,
        e.eltero_pixel,
        e.osszes_pixel
    )
    .map_err(|hiba| hiba.to_string())?;
    Ok((!e.egyezik(0.05)).then(|| format!("{allapot}: {:.2}% eltérés", e.eltero_arany() * 100.0)))
}

#[test]
fn a_kapcsolo_es_a_lencse_a_picasapy_kepevel_egyezik_1015() -> Result<(), String> {
    let mut proba = Proba::uj(680)?;
    let mappa = super::mappalista_felulet_tesztek::TesztGyorstar::uj("1015-nagyito-kep")?;
    let kep_ut = mappa.0.join("minta.png");
    image::RgbImage::from_fn(300, 200, minta)
        .save(&kep_ut)
        .map_err(|hiba| hiba.to_string())?;
    {
        let mut allapot = proba.kezelo.allapot.borrow_mut();
        allapot.fotok[1].meret = std::fs::metadata(&kep_ut).map_or(0, |m| m.len());
        allapot.fotok[1].ut = kep_ut;
        allapot.fotok[1].mtime_ns = 1;
    }
    let mut hibak = Vec::new();
    // a `trayLoupeButton` mért helye 566,596, mérete 25x19
    let gomb = ((566, 596), (566, 596), (25, 19));
    mozgat(&proba, (5.0, 400.0));
    let kep = kepernyo(&proba)?;
    hibak.extend(merj(
        "nagyito-kapcsolo-ki",
        "1000/picasapy-ki.png",
        &kep,
        gomb.0,
        gomb.1,
        gomb.2,
    )?);
    proba.kattint(KAPCSOLO.0, KAPCSOLO.1, &[]);
    mozgat(&proba, (5.0, 400.0));
    let kep = kepernyo(&proba)?;
    hibak.extend(merj(
        "nagyito-kapcsolo-be",
        "1000/picasapy-be.png",
        &kep,
        gomb.0,
        gomb.1,
        gomb.2,
    )?);

    // a mérő kurzorának helye: így a lencse helye is összevethető, nem csak a képe
    lenyom(&mut proba, (542.0, 306.0));
    for _ in 0..300 {
        utemez(&mut proba);
        let nagyito = proba.app.global::<RacsNagyitoAllapot>();
        if nagyito.get_kep_id() == 1 && nagyito.get_lencse_atlatszatlansag() >= 1.0 {
            break;
        }
    }
    let nagyito = proba.app.global::<RacsNagyitoAllapot>();
    if nagyito.get_kep_id() != 1 || nagyito.get_lencse_atlatszatlansag() < 1.0 {
        return Err("a lencse képe nem jelent meg".to_string());
    }
    let kep = kepernyo(&proba)?;
    // a teljes 103x103-as lencse; a körön kívüli sarkokban a mögötte álló rács látszik,
    // ezért a körbe írt 73x73-as négyzet a mért terület: a kép és a körülötte álló gyűrű
    let hely = (490 + 15, 254 + 15);
    hibak.extend(merj(
        "nagyito-lencse",
        "1000/picasapy-lencse.png",
        &kep,
        hely,
        hely,
        (73, 73),
    )?);
    if hibak.is_empty() {
        Ok(())
    } else {
        Err(hibak.join("; "))
    }
}

/// A várt határ a rajzolt sorokból jön, nem a kód által beállított értékből: a csoport alja
/// a mappa utolsó képsorának alja, a mappák közti térköz nélkül.
#[test]
fn a_lencse_a_mappa_utolso_kepsoranak_aljan_all_meg_1015() -> Result<(), String> {
    let mut proba = Proba::ket_mappas()?;
    proba.kattint(KAPCSOLO.0, KAPCSOLO.1, &[]);
    let kozep = proba.cella_kozepe(0)?;
    let (kepsorok, sor_magassag, fejlec) = {
        let allapot = proba.kezelo.allapot.borrow();
        let db = allapot
            .sorok
            .iter()
            .skip(1)
            .take_while(|sor| matches!(sor, crate::elrendezes::SorTipus::Kepek { .. }))
            .count();
        (db, allapot.sor_magassag(), allapot.fejlec_magassag())
    };
    lenyom(&mut proba, kozep);
    let alja = proba.app.global::<RacsNagyitoAllapot>().get_csoport_alja();
    let vart = fejlec + kepsorok as f32 * sor_magassag;
    if (alja - vart).abs() > 1.0 {
        return Err(format!(
            "a csoport alja {alja}, a képsorokból számolt {vart}"
        ));
    }
    Ok(())
}
