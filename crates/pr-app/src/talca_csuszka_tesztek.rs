//! Az alsó tálca bélyegméret-csúszkája és képtálca-doboza a PicasaPy szerint (#415).
//!
//! A mérce a PicasaPy `TrayTopRow.qml` `traySizeSlider`-e (`EditorSlider`, `scaleslider` család) és a
//! `TrayScratchPanel.qml` doboza. A számokat a `tests/talca_csuszka_picasapy.py` offscreen futása mérte
//! (1000x680-as ablak, alapméret 144, a `QTest` egérkattintásaival).

use std::io::Write;
use std::path::{Path, PathBuf};

use image::RgbImage;
use slint::platform::{PointerEventButton, WindowEvent};
use slint::{ComponentHandle, LogicalPosition, PhysicalSize, Rgb8Pixel};

use super::racs_tesztek::Proba;
use crate::kepernyokep::kepek_osszevetese;

const ABLAK_MAG: u32 = 680;
/// A csúszka vájatának függőleges közepe a 680 px magas ablakon (foglalat y 595, 22 px magas).
const VAJAT_Y: f32 = 606.0;
const KUSZOBOK: [u8; 3] = [0, 16, 64];

/// A foglalat bal széle: a PicasaPy-ban az ablak szélessége mínusz 402 (598, 398, 798).
fn foglalat_x(szelesseg: u32) -> f32 {
    szelesseg as f32 - 402.0
}

fn uj_proba(szelesseg: u32) -> Result<Proba, String> {
    let proba = Proba::uj(ABLAK_MAG)?;
    proba
        .ablak
        .set_size(PhysicalSize::new(szelesseg, ABLAK_MAG));
    Ok(proba)
}

fn egeresemeny(proba: &Proba, esemeny: WindowEvent) {
    proba.app.window().dispatch_event(esemeny);
}

fn mozgat(proba: &Proba, x: f32) {
    let position = LogicalPosition::new(x, VAJAT_Y);
    egeresemeny(proba, WindowEvent::PointerMoved { position });
}

fn lenyom(proba: &Proba, x: f32) {
    mozgat(proba, x);
    egeresemeny(
        proba,
        WindowEvent::PointerPressed {
            position: LogicalPosition::new(x, VAJAT_Y),
            button: PointerEventButton::Left,
        },
    );
}

fn felenged(proba: &Proba, x: f32) {
    egeresemeny(
        proba,
        WindowEvent::PointerReleased {
            position: LogicalPosition::new(x, VAJAT_Y),
            button: PointerEventButton::Left,
        },
    );
}

fn alapmeretre_all(proba: &Proba) {
    proba.app.set_cella_meret(144.0);
}

fn oszlopok_egyeznek_a_merettel(proba: &Proba, szoveg: &str) {
    let meret = proba.app.get_cella_meret();
    let vart = crate::elrendezes::oszlopok_merettel(proba.app.get_racs_szelesseg(), meret);
    assert_eq!(
        proba.kezelo.allapot.borrow().oszlop,
        vart,
        "a rács oszlopai nem a CellaMeret eseményúton igazodtak: {szoveg}"
    );
}

fn kirajzol(proba: &Proba, szelesseg: u32) -> Result<RgbImage, String> {
    proba
        .ablak
        .set_size(PhysicalSize::new(szelesseg, ABLAK_MAG));
    let mut puffer = vec![Rgb8Pixel::default(); (szelesseg * ABLAK_MAG) as usize];
    // az első rajz kiszámolja az elrendezést, a második már a végleges kép
    for _ in 0..2 {
        slint::platform::update_timers_and_animations();
        proba.ablak.request_redraw();
        proba.ablak.draw_if_needed(|rajzolo| {
            rajzolo.render(&mut puffer, szelesseg as usize);
        });
    }
    let nyers: Vec<u8> = puffer.iter().flat_map(|p| [p.r, p.g, p.b]).collect();
    RgbImage::from_raw(szelesseg, ABLAK_MAG, nyers)
        .ok_or_else(|| "a puffer mérete nem a kép mérete".to_string())
}

#[track_caller]
fn kep_pontja(kep: &RgbImage, x: u32, y: u32, vart: [u8; 3], eltures: u8) {
    let kapott = kep.get_pixel(x, y).0;
    let legnagyobb = kapott
        .iter()
        .zip(vart)
        .map(|(a, b)| a.abs_diff(b))
        .max()
        .unwrap_or(0);
    assert!(
        legnagyobb <= eltures,
        "a(z) ({x}, {y}) képpont {kapott:02x?}, a PicasaPy-ban mért {vart:02x?} (eltűrés {eltures})"
    );
}

/// A PicasaPy `QTest.mouseClick` kattintásaival mért bélyegméretek: (ablak x, méret), y = 606.
/// A fogantyú közepe kerül a kurzor alá, az érték a tartományból levágott egész szám.
const MERT_KATTINTAS: [(f32, f32); 10] = [
    (598.0, 72.0),
    (602.0, 72.0),
    (606.0, 72.0),
    (620.0, 95.0),
    (641.0, 130.0),
    (649.0, 143.0),
    (662.0, 164.0),
    (700.0, 227.0),
    (716.0, 254.0),
    (721.0, 256.0),
];

#[test]
fn a_vajatra_kattintva_a_picasapy_meresei_szerint_all_a_belyegmeret() -> Result<(), String> {
    let mut proba = uj_proba(1000)?;
    for (x, vart) in MERT_KATTINTAS {
        alapmeretre_all(&proba);
        proba.kattint(x, VAJAT_Y, &[]);
        proba.kezelo.utem(&proba.app);

        assert_eq!(proba.app.get_cella_meret(), vart, "kattintás x={x}");
        oszlopok_egyeznek_a_merettel(&proba, &format!("kattintás x={x}"));
    }
    Ok(())
}

#[test]
fn a_foglalaton_kivuli_kattintas_nem_valtoztatja_a_belyegmeretet() -> Result<(), String> {
    let mut proba = uj_proba(1000)?;
    // a foglalat x 598..725, y 595..617: a PicasaPy-ban az 590, 725 és 735 mért, a többi a geometriából
    for (x, y) in [
        (590.0, VAJAT_Y),
        (597.0, VAJAT_Y),
        (725.0, VAJAT_Y),
        (735.0, VAJAT_Y),
        (649.0, 592.0),
        (649.0, 640.0),
    ] {
        alapmeretre_all(&proba);
        proba.kattint(x, y, &[]);
        proba.kezelo.utem(&proba.app);

        assert_eq!(proba.app.get_cella_meret(), 144.0, "kattintás ({x}, {y})");
    }
    Ok(())
}

#[test]
fn a_fogantyut_huzva_a_kurzor_a_fogantyu_kozepe_alatt_marad() -> Result<(), String> {
    let mut proba = uj_proba(1000)?;
    alapmeretre_all(&proba);
    // a fogantyú bal részén (x 644) megfogva sincs eltolás: a PicasaPy-ban a 644, 649 és 654 pontról
    // indított húzás is 227-re ér a 700-as pontnál
    lenyom(&proba, 644.0);
    for (x, vart) in [
        (700.0, 227.0),
        (560.0, 72.0),
        (740.0, 256.0),
        (649.0, 143.0),
    ] {
        mozgat(&proba, x);
        proba.kezelo.utem(&proba.app);
        assert_eq!(proba.app.get_cella_meret(), vart, "húzás x={x}");
        oszlopok_egyeznek_a_merettel(&proba, &format!("húzás x={x}"));
    }
    felenged(&proba, 649.0);
    mozgat(&proba, 700.0);
    proba.kezelo.utem(&proba.app);
    assert_eq!(
        proba.app.get_cella_meret(),
        143.0,
        "felengedés után a mozgatás már nem húzhatja a csúszkát"
    );
    Ok(())
}

#[test]
fn a_csuszka_kirajzolt_kepe_a_picasapy_meresei_szerint_all() -> Result<(), String> {
    let proba = uj_proba(1000)?;
    let kep = kirajzol(&proba, 1000)?;

    // vájat: 121x9, x 601..721, y 602..610, kékesszürke kitöltés és keret
    kep_pontja(&kep, 610, 606, [0xca, 0xd5, 0xe5], 0);
    kep_pontja(&kep, 610, 602, [0x9a, 0xa2, 0xae], 0);
    kep_pontja(&kep, 610, 610, [0x9a, 0xa2, 0xae], 0);
    kep_pontja(&kep, 610, 601, [0xf8, 0xf8, 0xf8], 0);
    kep_pontja(&kep, 610, 611, [0xf8, 0xf8, 0xf8], 0);
    kep_pontja(&kep, 700, 606, [0xca, 0xd5, 0xe5], 0);
    // a három világos jelölővonal: x 602, 661, 720
    for x in [602, 661, 720] {
        kep_pontja(&kep, x, 606, [0xf3, 0xf5, 0xf9], 0);
    }
    // a fogantyú 16x22-es doboz a 641. oszlopnál (alapméretnél), a tömör rajz 14x19
    for (x, y) in [(641, 605), (654, 605), (648, 597), (648, 615)] {
        kep_pontja(&kep, x, y, [0xb5, 0xb5, 0xb5], 0);
    }
    kep_pontja(&kep, 647, 606, [0xc7, 0xc7, 0xc7], 0);
    kep_pontja(&kep, 648, 606, [0xf4, 0xf4, 0xf4], 0);
    // az átlós átmenet: a bal fél világosabb, a jobb sötétebb, lefelé mindkettő sötétedik
    kep_pontja(&kep, 644, 598, [0xf3, 0xf3, 0xf3], 6);
    kep_pontja(&kep, 644, 606, [0xeb, 0xeb, 0xeb], 6);
    kep_pontja(&kep, 644, 614, [0xe3, 0xe3, 0xe3], 6);
    kep_pontja(&kep, 650, 598, [0xe8, 0xe8, 0xe8], 6);
    kep_pontja(&kep, 650, 606, [0xdf, 0xdf, 0xdf], 6);
    kep_pontja(&kep, 650, 614, [0xd5, 0xd5, 0xd5], 6);
    // a lágy árnyék a fogantyú alatt két sorban
    kep_pontja(&kep, 648, 617, [0xdd, 0xdd, 0xdd], 8);
    kep_pontja(&kep, 648, 618, [0xee, 0xee, 0xee], 8);
    Ok(())
}

#[test]
fn a_fogantyu_a_tartomany_vegein_a_picasapy_helyen_all() -> Result<(), String> {
    let proba = uj_proba(1000)?;
    // (bélyegméret, a fogantyú bal és jobb keretoszlopa a PicasaPy képén, y 605)
    for (meret, bal, jobb) in [(72.0, 598, 611), (256.0, 709, 722)] {
        proba.app.set_cella_meret(meret);
        let kep = kirajzol(&proba, 1000)?;
        kep_pontja(&kep, bal, 605, [0xb5, 0xb5, 0xb5], 0);
        kep_pontja(&kep, jobb, 605, [0xb5, 0xb5, 0xb5], 0);
    }
    Ok(())
}

#[test]
fn a_nyomott_fogantyu_sotetebb_keretet_es_kitoltest_kap() -> Result<(), String> {
    let proba = uj_proba(1000)?;
    lenyom(&proba, 649.0);
    let kep = kirajzol(&proba, 1000)?;
    felenged(&proba, 649.0);

    kep_pontja(&kep, 641, 605, [0x8f, 0x8f, 0x8f], 0);
    kep_pontja(&kep, 644, 606, [0xd7, 0xd7, 0xd7], 6);
    kep_pontja(&kep, 650, 606, [0xcb, 0xcb, 0xcb], 6);
    Ok(())
}

/// A tálcadoboz (`trayScratchBack`): x 5, y 595, 81 px magas, szélessége `kerekít(0,365 * W) - 20`,
/// fehér, 1 px-es `#d0d0c8` kerettel, a sáv háttere `#f8f8f8`, fölötte 1 px-es `#d0d0c8` vonal.
#[test]
fn a_talcadoboz_es_a_csuszka_helye_kovetik_az_ablak_szelesseget() -> Result<(), String> {
    let mut proba = uj_proba(1000)?;
    for (szelesseg, doboz_szel) in [(800u32, 272u32), (1000, 345), (1200, 418)] {
        let kep = kirajzol(&proba, szelesseg)?;
        let jobb = 5 + doboz_szel - 1;
        let keret = [0xd0, 0xd0, 0xc8];
        let sav = [0xf8, 0xf8, 0xf8];
        kep_pontja(&kep, 100, 595, keret, 0);
        kep_pontja(&kep, 100, 596, [0xff, 0xff, 0xff], 0);
        kep_pontja(&kep, 100, 675, keret, 0);
        kep_pontja(&kep, 100, 676, sav, 0);
        kep_pontja(&kep, 5, 630, keret, 0);
        kep_pontja(&kep, 4, 630, sav, 0);
        kep_pontja(&kep, jobb, 630, keret, 0);
        kep_pontja(&kep, jobb + 1, 630, sav, 0);
        // a kék állapotsor után 1 px vonal, majd a sáv háttere
        kep_pontja(&kep, szelesseg / 2, 588, [0x56, 0x8f, 0xb7], 0);
        kep_pontja(&kep, szelesseg / 2, 589, keret, 0);
        kep_pontja(&kep, szelesseg / 2, 590, sav, 0);
        // a fogantyú alapméretnél a foglalat 43. oszlopán kezdődik
        let fogantyu_bal = foglalat_x(szelesseg) as u32 + 43;
        kep_pontja(&kep, fogantyu_bal, 605, [0xb5, 0xb5, 0xb5], 0);
        // a foglalat jobb széle után már a sáv háttere áll
        kep_pontja(&kep, foglalat_x(szelesseg) as u32 + 127, 606, sav, 0);
    }
    // a kattintás is a jobbra horgonyzott helyen talál: 1000 px-en x 598 + 8 + 55,5 a vájat közepe
    proba.ablak.set_size(PhysicalSize::new(1000, ABLAK_MAG));
    proba.kattint(foglalat_x(1000) + 8.0 + 55.5, VAJAT_Y, &[]);
    proba.kezelo.utem(&proba.app);
    assert_ne!(proba.app.get_cella_meret(), 144.0);
    Ok(())
}

/// Keskeny ablakban a csúszka nem csúszik a tálcadoboz alá: a foglalat az osztóponttól indul.
#[test]
fn keskeny_ablakban_a_csuszka_a_talcadoboz_jobb_oldalan_marad() -> Result<(), String> {
    let mut proba = uj_proba(500)?;
    // 500 px-en az osztópont kerekítve 183, a foglalat x 183..310; a doboz x 5..168
    alapmeretre_all(&proba);
    proba.kattint(100.0, 630.0, &[]);
    proba.kezelo.utem(&proba.app);
    assert_eq!(proba.app.get_cella_meret(), 144.0, "a doboz nem csúszka");

    proba.kattint(183.0 + 8.0 + 55.5, VAJAT_Y, &[]);
    proba.kezelo.utem(&proba.app);
    let meret = proba.app.get_cella_meret();
    assert!(
        (163.0..=164.0).contains(&meret),
        "a foglalat közepe a tartomány közepére esik, kaptam {meret}"
    );
    Ok(())
}

/// A PicasaPy-referenciaképek mappája (a `talca_csuszka_picasapy.py` kimenete): a környezeti változóból,
/// annak híján a munkafa `.meres/picasapy-talca/` mappájából. Ha egyik sincs (például a CI-n, mert a
/// `.meres` gitből kizárt), az összevetés kimarad; a Colabon futó `ell teszt` megkapja.
fn picasapy_referencia() -> Result<Option<PathBuf>, String> {
    if let Some(mappa) = std::env::var_os("PICARUST_PICASAPY_TALCA_DIR").map(PathBuf::from) {
        return Ok(Some(mappa));
    }
    let munkafa = Path::new(env!("CARGO_MANIFEST_DIR"))
        .ancestors()
        .nth(2)
        .ok_or_else(|| "nem található a munkafa gyökere".to_string())?;
    let alap = munkafa.join(".meres").join("picasapy-talca");
    Ok(alap.is_dir().then_some(alap))
}

fn py_kep(mappa: &Path, nev: &str) -> Result<RgbImage, String> {
    let ut = mappa.join(nev);
    if !ut.is_file() {
        return Err(format!("hiányzik a PicasaPy-kép: {}", ut.display()));
    }
    Ok(image::open(&ut)
        .map_err(|h| format!("{} nem nyitható meg: {h}", ut.display()))?
        .into_rgb8())
}

fn kivag(kep: &RgbImage, x: u32, y: u32, szel: u32, mag: u32) -> RgbImage {
    image::imageops::crop_imm(kep, x, y, szel, mag).to_image()
}

/// A mért összevetés: a csúszka és a tálcadoboz területe, a PicasaPy offscreen képéhez.
#[test]
fn a_talca_csuszkaja_es_doboza_egyezik_a_picasapyvel() -> Result<(), String> {
    let Some(mappa) = picasapy_referencia()? else {
        return Ok(());
    };
    // (név, x, y, szélesség, magasság): a csúszka foglalata 6 px ráhagyással, a doboz a három gomb nélkül
    let teruletek = [
        ("talca-csuszka", 590, 592, 150, 30),
        ("talca-doboz", 0, 589, 300, 91),
    ];
    let proba = uj_proba(1000)?;
    let mut kimenet = std::io::stdout();
    let mut allapotok: Vec<(String, f32, String, bool)> = [72.0, 144.0, 256.0]
        .into_iter()
        .map(|meret| {
            (
                format!("meret{meret}"),
                meret,
                format!("picasapy-talca-{meret}.png"),
                false,
            )
        })
        .collect();
    allapotok.push((
        "nyomva".to_string(),
        144.0,
        "picasapy-talca-nyomva.png".to_string(),
        true,
    ));

    for (allapot, meret, py_nev, nyomva) in allapotok {
        proba.app.set_cella_meret(meret);
        if nyomva {
            lenyom(&proba, 649.0);
        }
        let pr = kirajzol(&proba, 1000)?;
        if nyomva {
            felenged(&proba, 649.0);
        }
        let py = py_kep(&mappa, &py_nev)?;
        for (terulet, x, y, szel, mag) in teruletek {
            let pr_resz = kivag(&pr, x, y, szel, mag);
            let py_resz = kivag(&py, x, y, szel, mag);
            for kuszob in KUSZOBOK {
                let e = kepek_osszevetese(&pr_resz, &py_resz, kuszob)?;
                assert!(e.osszes_pixel > 0, "üres összevetés: {allapot} {terulet}");
                // a felülethűségi kapu sorformája (FELULETHUSEG)
                writeln!(
                    kimenet,
                    "FELULETHUSEG: {terulet}-{allapot} kuszob={kuszob} eltero={}/{}",
                    e.eltero_pixel, e.osszes_pixel
                )
                .map_err(|hiba| hiba.to_string())?;
                if kuszob == 64 {
                    assert!(
                        e.eltero_arany() <= 0.05,
                        "{terulet}-{allapot} eltérése 5% felett: {}/{}",
                        e.eltero_pixel,
                        e.osszes_pixel
                    );
                }
            }
        }
        // tájékoztató: a teljes tálcasáv, amelyben a jegyen kívüli gombok és a képtálca tartalma is van
        let teljes = kepek_osszevetese(
            &kivag(&pr, 0, 589, 1000, 91),
            &kivag(&py, 0, 589, 1000, 91),
            64,
        )?;
        writeln!(
            kimenet,
            "TAJEKOZTATO: talca-teljes-sav-{allapot} kuszob=64 eltero={}/{} (a jegyen kívüli gombokkal)",
            teljes.eltero_pixel, teljes.osszes_pixel
        )
        .map_err(|hiba| hiba.to_string())?;
    }
    Ok(())
}
