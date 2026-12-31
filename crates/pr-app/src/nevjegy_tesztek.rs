//! A Súgó menü névjegyének próbái (#997): valódi kattintással nyílik, a próbák a rajzolt
//! ablakot nézik (üres névjegynél pirosak), és a képe a futó PicasaPy névjegyével egyezik.

use std::io::Write;
use std::path::Path;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use image::{imageops, Rgb, RgbImage};
use slint::{ComponentHandle, Model, Rgb8Pixel};

use super::{Proba, MAGAS, SZELES};
use crate::lemezen_megkeres::{Argumentumok, Indito, Parancssor, Platform, Varakozas};
use crate::FigyelmeztetoAllapot;

const NEVJEGY: i32 = 6;

/// Téglalap az 1000x680-as ablakban: bal, felső, szélesség, magasság.
type Terulet = (u32, u32, u32, u32);

// a mért elemek helye (referencia/picasapy-nevjegy/geometria.txt)
const ABLAK: Terulet = (254, 191, 492, 259);
const CIM: Terulet = (256, 196, 200, 20);
const JEL: Terulet = (340, 226, 320, 93);
const SZOVEG: Terulet = (260, 328, 480, 51);
const HIVATKOZAS: Terulet = (478, 390, 44, 17);
const GOMB: Terulet = (660, 419, 80, 25);
const GOMB_FELIRAT: Terulet = (690, 423, 20, 17);
const OK_KOZEPE: (f32, f32) = (700.0, 431.0);
const HONLAP_KOZEPE: (f32, f32) = (500.0, 398.0);

// a hosszú út egy sorral magasabb ablaka
const HOSSZU_ABLAK: Terulet = (254, 182, 492, 276);
const HOSSZU_HIVATKOZAS: Terulet = (478, 399, 44, 17);
const HOSSZU_GOMB: Terulet = (660, 427, 80, 25);
const HOSSZU_OK_KOZEPE: (f32, f32) = (700.0, 439.0);

const HATTER: [u8; 3] = [0xea, 0xea, 0xea];
const KERET: [u8; 3] = [0xa7, 0xa7, 0xa7];
/// A PicaRust jelének piros és kék szirma.
const SZIROM_PIROS: [u8; 3] = [0xef, 0x3e, 0x3a];
const SZIROM_KEK: [u8; 3] = [0x34, 0x78, 0xdb];

/// A mérés verziója és helye: a referenciaképen ugyanez áll.
const MERT_VERZIO: &str = "0.144.0";
const MERT_HELY: &str = "/opt/picarust";

fn ablak(p: &Proba) -> i32 {
    p.app.global::<FigyelmeztetoAllapot>().get_ablak()
}

fn sorok(p: &Proba) -> Vec<String> {
    p.app
        .global::<FigyelmeztetoAllapot>()
        .get_sorok()
        .iter()
        .map(|sor| sor.to_string())
        .collect()
}

/// A Súgó menü névjegy pontja valódi kattintásokkal; az ablak ki is rajzolódik.
fn nevjegyet_nyit(p: &Proba) -> Result<Vec<Rgb8Pixel>, String> {
    let menu = p.menut_nyit(7)?;
    let pont = p.keresd(&menu, "about-picasapy")?;
    assert!(
        !p.tetel(pont.panel, pont.sor)?.tiltott,
        "a névjegy pontja nem szürke"
    );
    p.sorra_kattint(&pont);
    assert_eq!(ablak(p), NEVJEGY, "a névjegy megnyílt");
    Ok(p.rajz())
}

/// A névjegy a menüből, a mérés rögzített verziójával és helyével: a futó próbaprogram
/// mappája hosszú, és az ablakot gépenként más magasra nyújtaná.
fn rogzitett_nevjegy(p: &Proba, hely: &str) -> Result<Vec<Rgb8Pixel>, String> {
    nevjegyet_nyit(p)?;
    crate::nevjegy::mutat(&p.app, MERT_VERZIO, hely);
    Ok(p.rajz())
}

fn keppontok((bal, felso, szel, mag): Terulet) -> impl Iterator<Item = usize> {
    (felso..felso + mag)
        .flat_map(move |y| (bal..bal + szel).map(move |x| y as usize * SZELES + x as usize))
}

fn darab(kep: &[Rgb8Pixel], terulet: Terulet, jo: impl Fn(Rgb8Pixel) -> bool) -> usize {
    keppontok(terulet)
        .filter(|&i| kep.get(i).is_some_and(|&p| jo(p)))
        .count()
}

fn kozel(p: Rgb8Pixel, szin: [u8; 3]) -> bool {
    p.r.abs_diff(szin[0]) <= 8 && p.g.abs_diff(szin[1]) <= 8 && p.b.abs_diff(szin[2]) <= 8
}

/// Sötét betű a világos lapon.
fn betu(p: Rgb8Pixel) -> bool {
    p.r < 0x80 && p.g < 0x80 && p.b < 0x80
}

#[test]
fn a_nevjegy_a_rajzon_latszik() -> Result<(), String> {
    let p = Proba::uj()?;
    let kep = rogzitett_nevjegy(&p, MERT_HELY)?;
    for pont in [(256, 250), (743, 440), (300, 440)] {
        assert_eq!(
            darab(&kep, (pont.0, pont.1, 1, 1), |k| kozel(k, HATTER)),
            1,
            "az ablak lapja: {pont:?}"
        );
    }
    assert!(darab(&kep, CIM, betu) > 100, "a cím");
    assert!(
        darab(&kep, JEL, |k| kozel(k, SZIROM_PIROS)) > 300,
        "a PicaRust jele: piros szirom"
    );
    assert!(
        darab(&kep, JEL, |k| kozel(k, SZIROM_KEK)) > 300,
        "a PicaRust jele: kék szirom"
    );
    for sor in 0..3 {
        let terulet = (SZOVEG.0, SZOVEG.1 + sor * 17, SZOVEG.2, 17);
        assert!(darab(&kep, terulet, betu) > 100, "a(z) {sor}. szövegsor");
    }
    assert!(
        darab(&kep, HIVATKOZAS, |k| k.b > 0x90 && k.r < 0xa0) > 100,
        "a Honlap és az aláhúzása"
    );
    assert!(
        darab(&kep, GOMB, |k| kozel(k, KERET)) > 180,
        "az OK gomb kerete"
    );
    assert!(darab(&kep, GOMB_FELIRAT, betu) > 15, "az OK felirat");
    Ok(())
}

#[test]
fn a_nevjegy_a_futo_peldany_mappajat_es_verziojat_mutatja() -> Result<(), String> {
    let p = Proba::uj()?;
    nevjegyet_nyit(&p)?;
    let program = std::env::current_exe().map_err(|h| h.to_string())?;
    let mappa = program
        .parent()
        .ok_or("a próbaprogramnak nincs mappája")?
        .display()
        .to_string();
    let vart: Vec<String> = crate::nevjegy::sorok(crate::nevjegy::VERZIO, &mappa)
        .iter()
        .map(ToString::to_string)
        .collect();
    assert_eq!(sorok(&p), vart);
    Ok(())
}

#[test]
fn a_nevjegy_ujranyitasa_a_meglevo_modellt_tolti_ujra() -> Result<(), String> {
    let p = Proba::uj()?;
    nevjegyet_nyit(&p)?;
    let modell = p.app.global::<FigyelmeztetoAllapot>().get_sorok();
    crate::nevjegy::mutat(&p.app, "9.9.9", "/masik/hely");
    assert_eq!(
        modell.row_data(1).map(|sor| sor.to_string()),
        Some("Hely: /masik/hely".to_owned())
    );
    Ok(())
}

#[test]
fn az_ok_gomb_bezarja_a_nevjegyet() -> Result<(), String> {
    let p = Proba::uj()?;
    let kep = rogzitett_nevjegy(&p, MERT_HELY)?;
    assert!(
        darab(&kep, GOMB, |k| kozel(k, KERET)) > 180,
        "a gomb látszik"
    );
    // az ablakon belül, a gomb mellett a kattintás nem zár be
    for (x, y) in [(500.0, 345.0), (650.0, 431.0), (300.0, 431.0)] {
        p.kattint(x, y);
        p.rajz();
        assert_eq!(ablak(&p), NEVJEGY, "({x}, {y}) után nyitva marad");
    }
    p.kattint(OK_KOZEPE.0, OK_KOZEPE.1);
    assert_eq!(ablak(&p), 0, "az OK bezárta");
    Ok(())
}

#[test]
fn az_enter_nem_zarja_be_a_nevjegyet() -> Result<(), String> {
    let p = Proba::uj()?;
    nevjegyet_nyit(&p)?;
    for billentyu in ["Enter", "Tab", "Enter"] {
        p.billentyuzik(billentyu)?;
        assert_eq!(ablak(&p), NEVJEGY, "{billentyu} után nyitva marad");
    }
    Ok(())
}

fn billentyu_bezar(billentyu: &str) -> Result<(), String> {
    let p = Proba::uj()?;
    nevjegyet_nyit(&p)?;
    p.billentyuzik(billentyu)?;
    assert_eq!(ablak(&p), 0, "{billentyu} bezárta");
    Ok(())
}

#[test]
fn a_szokoz_bezarja_a_nevjegyet() -> Result<(), String> {
    billentyu_bezar("Space")
}

#[test]
fn az_esc_bezarja_a_nevjegyet() -> Result<(), String> {
    billentyu_bezar("Esc")
}

#[test]
fn a_mellekattintas_bezarja_a_nevjegyet() -> Result<(), String> {
    let p = Proba::uj()?;
    // a lap széle mellett, az ablakon kívül
    for (x, y) in [(20.0, 660.0), (250.0, 300.0), (500.0, 455.0)] {
        rogzitett_nevjegy(&p, MERT_HELY)?;
        p.kattint(x, y);
        assert_eq!(ablak(&p), 0, "({x}, {y}) bezárta");
    }
    Ok(())
}

/// A böngésző helyett csak feljegyzi a parancsot.
struct HamisNyito(Arc<Mutex<Vec<Parancssor>>>);

impl Indito for HamisNyito {
    fn indit(&self, parancs: &Parancssor) -> std::io::Result<Varakozas> {
        if let Ok(mut lista) = self.0.lock() {
            lista.push(parancs.clone());
        }
        Ok(Box::new(|| Ok(0)))
    }
}

#[test]
fn a_honlap_hivatkozas_a_tarolot_nyitja_es_az_ablak_marad() -> Result<(), String> {
    let p = Proba::uj()?;
    let nyitott = Arc::new(Mutex::new(Vec::new()));
    crate::nevjegy::bekot(
        &p.app,
        Platform::Linux,
        Arc::new(HamisNyito(Arc::clone(&nyitott))),
    );
    rogzitett_nevjegy(&p, MERT_HELY)?;
    p.kattint(HONLAP_KOZEPE.0, HONLAP_KOZEPE.1);
    let hatarido = Instant::now() + Duration::from_secs(10);
    while nyitott.lock().map_err(|h| h.to_string())?.is_empty() {
        assert!(Instant::now() < hatarido, "a Honlap nem indított semmit");
        std::thread::sleep(Duration::from_millis(10));
    }
    assert_eq!(
        *nyitott.lock().map_err(|h| h.to_string())?,
        [Parancssor {
            program: "xdg-open",
            argumentumok: Argumentumok::Lista(vec![
                "https://github.com/sanchomuzax/PicaRust".into()
            ]),
        }]
    );
    assert_eq!(ablak(&p), NEVJEGY, "a hivatkozás nem zárja be az ablakot");
    Ok(())
}

fn kepre(kep: &[Rgb8Pixel]) -> RgbImage {
    RgbImage::from_fn(SZELES as u32, MAGAS as u32, |x, y| {
        let p = kep[y as usize * SZELES + x as usize];
        Rgb([p.r, p.g, p.b])
    })
}

/// A terület összevetése a referenciával; a `FELULETHUSEG:` sort a kimenetre írja.
fn osszevet(
    allapot: &str,
    kep: &RgbImage,
    referencia: &RgbImage,
    (x, y, szel, mag): Terulet,
) -> Result<(), String> {
    let a = imageops::crop_imm(kep, x, y, szel, mag).to_image();
    let b = imageops::crop_imm(referencia, x, y, szel, mag).to_image();
    let elteres = crate::kepernyokep::kepek_osszevetese(&a, &b, 64)?;
    let sor = format!(
        "\nFELULETHUSEG: {allapot} terulet={x},{y},{szel}x{mag} kuszob=64 eltero={}/{}\n",
        elteres.eltero_pixel, elteres.osszes_pixel
    );
    std::io::stdout()
        .write_all(sor.as_bytes())
        .map_err(|h| h.to_string())?;
    assert!(
        elteres.eltero_pixel * 20 <= elteres.osszes_pixel,
        "{allapot}: az eltérés 5% fölötti ({}/{})",
        elteres.eltero_pixel,
        elteres.osszes_pixel
    );
    Ok(())
}

fn referencia(nev: &str) -> Result<RgbImage, String> {
    let ut: std::path::PathBuf =
        crate::kepernyokep::picasapy_referencia_fajl(&format!("picasapy-nevjegy/{nev}"))?;
    Ok(image::open(Path::new(&ut))
        .map_err(|h| h.to_string())?
        .into_rgb8())
}

#[test]
fn a_nevjegy_kepe_egyezik_a_picasapyval() -> Result<(), String> {
    let p = Proba::uj()?;
    let kep = kepre(&rogzitett_nevjegy(&p, MERT_HELY)?);
    let referencia = referencia("picasapy-nevjegy.png")?;
    for (nev, terulet) in [
        ("nevjegy", ABLAK),
        ("nevjegy-cim", CIM),
        ("nevjegy-jel", JEL),
        ("nevjegy-szoveg", SZOVEG),
        ("nevjegy-honlap", HIVATKOZAS),
        ("nevjegy-ok", GOMB),
    ] {
        osszevet(nev, &kep, &referencia, terulet)?;
    }
    Ok(())
}

#[test]
fn a_hosszu_uttal_megnyult_nevjegy_egyezik_a_picasapyval() -> Result<(), String> {
    let p = Proba::uj()?;
    let hely = format!("/opt/{}picarust", "nagyon-hosszu-mappanev/".repeat(4));
    let kep = kepre(&rogzitett_nevjegy(&p, &hely)?);
    let referencia = referencia("picasapy-nevjegy-hosszu.png")?;
    for (nev, terulet) in [
        ("nevjegy-hosszu", HOSSZU_ABLAK),
        ("nevjegy-hosszu-honlap", HOSSZU_HIVATKOZAS),
        ("nevjegy-hosszu-ok", HOSSZU_GOMB),
    ] {
        osszevet(nev, &kep, &referencia, terulet)?;
    }
    // az OK a megnyúlt ablakkal együtt lejjebb került
    p.kattint(HOSSZU_OK_KOZEPE.0, HOSSZU_OK_KOZEPE.1);
    assert_eq!(ablak(&p), 0, "az OK bezárta");
    Ok(())
}
