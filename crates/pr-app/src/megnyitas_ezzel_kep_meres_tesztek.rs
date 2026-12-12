//! A Társítás almenü képének mérése a PicasaPy-val szemben (#395): a kép helyi menüje nyitott
//! Társítás almenüvel, Linuxon. A PicasaPy-oldalt a `tests/megnyitas_ezzel_kep_picasapy.py
//! almenu` készíti a `.meres/395/` mappába. A két menü ott külön popup-ablak, ezért két
//! kivágás van: a gyökérmenü (`picasapy-almenu-menu.png`) és az almenü
//! (`picasapy-almenu-panel.png`).
//!
//! A PicaRust-oldal a próbapad (`Tarsitas`) ablaka: ugyanaz a három program van benne, mint a
//! PicasaPy mérőjének XDG-fájljaiban (`HAROM`), ezért a kép nem függ a gép saját társításaitól.
//! A `--kepernyokep` ezt nem tudná, mert a gép valódi XDG-könyvtárait olvassa. A kivágások
//! helyét a Társítás sor helye és a PicasaPy-ban mért eltolás adja.
//!
//! A mért eltérés (2026-12-12) 9,2%, a cél 5%. A teszt a mért értékre tett korlátot őrzi, hogy
//! az eltérés ne nőjön, és kiírja a valódi `FELULETHUSEG:` sort. Az okok mind a menü rajzából
//! jönnek, a #395 Linuxon nem érinti őket:
//!
//! 1. A PicaRust gyökérmenüje 236 px széles, a PicasaPy-é 280 px: a PicasaPy `PicasaMenu`-je a
//!    rejtett tételeket is beleméri (a legszélesebb rejtett tétel az "Eltávolítás az Emberek
//!    albumból", 277,6 px), a PicaRust csak a látható sorokat. Ezért az almenü 42 px-szel
//!    balrébb nyílik, a jobbra igazított gyorsbillentyűk és a nyilak is elcsúsznak.
//! 2. Tizenegy sor (Forgatás, Elrejtés, Áthelyezés, Mappa felosztása, Fájl megnyitása, Keresés a
//!    lemezen, Törlés a lemezről, Teljes elérési út másolása, Arcok alaphelyzetbe állítása,
//!    Tulajdonságok) szürkén, letiltva rajzolódik, mert a műveletük még nincs bekötve; a
//!    PicasaPy-ban engedélyezettek.
//! 3. Az almenü első sora (a Qt Menu aktuális sora) a PicasaPy-ban élénk kék (#308cc6), a
//!    PicaRust-ban a halvány kiemelés (#83a7bd, `menusor.slint`).

use std::io::Write;
use std::path::{Path, PathBuf};

use image::{imageops, Rgb, RgbImage};
use slint::Rgb8Pixel;

use super::super::probapad::SZELES;
use super::pad::Tarsitas;
use crate::kepernyokep::{kepek_osszevetese, KepElteres};

/// Az almenü panelje a gyökérmenü bal felső sarkához képest. A futó PicasaPyról mért:
/// a gyökérmenü ablaka a főablakban a 310, 215 pontban, az almenüé a 588, 491 pontban áll.
const ALMENU_ELTOLAS: (u32, u32) = (278, 276);
/// A jobb kattintás helye a rács 8-as képén (a rács 7..11 cellái 180 px-esek, a 8-as a 452. oszloptól).
const KATTINTAS: (f32, f32) = (480.0, 306.0);
/// A mért eltérés felső korlátja százalékban (mért: 9,2%); a cél 5%, lásd a modul leírását.
const HATAR_SZAZALEK: usize = 10;
/// A csatornánkénti eltérés küszöbe, a többi képösszevetéssel azonosan.
const KUSZOB: u8 = 64;
/// Az egérrel érintett (nyitott almenüt tartó) sor háttere a gyökérmenüben.
const KIEMELT: Rgb<u8> = Rgb([0x83, 0xa7, 0xbd]);

/// A gyökérmenü kivágása a PicasaPy-ból.
const PY_MENU: &str = "picasapy-almenu-menu.png";
/// Az almenü kivágása a PicasaPy-ból.
const PY_ALMENU: &str = "picasapy-almenu-panel.png";

/// A referenciaképek mappája, ha mindkét kép megvan (a `.meres` gitből kizárt, a CI-n nincs).
/// A mappa létéből nem lehet következtetni: az ell sor törléskor csak a fájlt veszi le a
/// Colabról, az üres mappa ott marad.
fn referencia() -> Result<Option<PathBuf>, String> {
    let munkafa = Path::new(env!("CARGO_MANIFEST_DIR"))
        .ancestors()
        .nth(2)
        .ok_or("nem található a munkafa gyökere")?;
    let mappa = munkafa.join(".meres").join("395");
    let megvan = [PY_MENU, PY_ALMENU]
        .iter()
        .all(|nev| mappa.join(nev).is_file());
    Ok(megvan.then_some(mappa))
}

fn kep_olvas(mappa: &Path, nev: &str) -> Result<RgbImage, String> {
    let ut = mappa.join(nev);
    Ok(image::open(&ut)
        .map_err(|hiba| format!("{} nem olvasható: {hiba}", ut.display()))?
        .into_rgb8())
}

/// A rajzolt puffer képként.
fn puffer_kepe(puffer: &[Rgb8Pixel]) -> Result<RgbImage, String> {
    let magassag = u32::try_from(puffer.len() / SZELES).map_err(|hiba| hiba.to_string())?;
    let nyers: Vec<u8> = puffer.iter().flat_map(|p| [p.r, p.g, p.b]).collect();
    RgbImage::from_raw(SZELES as u32, magassag, nyers)
        .ok_or_else(|| "a puffer mérete nem egyezik a kép méretével".to_string())
}

/// A PicasaPy kivágásán a kiemelt háttér első (legfelső, azon belül bal szélső) képpontja.
fn kiemelt_sarok(kep: &RgbImage) -> Result<(u32, u32), String> {
    kep.enumerate_pixels()
        .find(|(_, _, pont)| **pont == KIEMELT)
        .map(|(x, y, _)| (x, y))
        .ok_or_else(|| "nincs kiemelt sor a képen".to_string())
}

/// A `rust` kép `(x, y)` pontjától a `minta` méretű kivágás összevetése a mintával.
fn resz_osszevetese(
    rust: &RgbImage,
    (x, y): (u32, u32),
    minta: &RgbImage,
) -> Result<KepElteres, String> {
    let (szelesseg, magassag) = minta.dimensions();
    if x + szelesseg > rust.width() || y + magassag > rust.height() {
        return Err(format!(
            "a kivágás ({x}, {y}, {szelesseg}x{magassag}) kilóg a {}x{} képből",
            rust.width(),
            rust.height()
        ));
    }
    let kivagas = imageops::crop_imm(rust, x, y, szelesseg, magassag).to_image();
    kepek_osszevetese(&kivagas, minta, KUSZOB)
}

fn kiir(sor: &str) -> Result<(), String> {
    // közvetlenül a stdoutra: a libtest a `println!` kimenetét eldobja
    writeln!(std::io::stdout().lock(), "{sor}").map_err(|hiba| hiba.to_string())
}

/// A PicaRust képe (kép helyi menüje, nyitott Társítás almenüvel) és a kiemelt Társítás sor
/// bal felső sarka az ablakban. A jobb kattintás a 8-as kép celláján esik (a 7-es képhez a próbapad
/// csak egy programot ad), úgy, hogy a PicasaPy-ban mért helyű almenü is kiférjen az ablakba.
fn picarust_kep() -> Result<(RgbImage, (u32, u32)), String> {
    let tarsitas = Tarsitas::uj("almenu-kep")?;
    tarsitas.almenut_nyit_helyen(KATTINTAS.0, KATTINTAS.1)?;
    let sor = Tarsitas::sor(&tarsitas.gyokerpanel(), "Társítás")?;
    let kep = puffer_kepe(&tarsitas.proba.rajz())?;
    let sarok = (sor.x.round() as u32, sor.y.round() as u32);
    // a sor a rajzon is kiemelt: a geometria és a kép egyezik
    if *kep.get_pixel(sarok.0 + 3, sarok.1 + 5) != KIEMELT {
        return Err(format!(
            "a Társítás sor a {sarok:?} pontban nem kiemelt a rajzon"
        ));
    }
    Ok((kep, sarok))
}

#[test]
fn a_megnyitas_ezzel_almenu_kepe_a_mert_hataron_belul_marad() -> Result<(), String> {
    if cfg!(windows) {
        return kiir("FELULETHUSEG: kimarad, Windowson nincs Társítás almenü");
    }
    let Some(mappa) = referencia()? else {
        return kiir("FELULETHUSEG: kimarad, nincs PicasaPy-referencia (.meres)");
    };
    let py_menu = kep_olvas(&mappa, PY_MENU)?;
    let py_almenu = kep_olvas(&mappa, PY_ALMENU)?;
    let (rust, (rust_x, rust_y)) = picarust_kep()?;

    // a PicasaPy popup-ja a képernyőhöz, a PicaRust menüje az ablakhoz igazodik, ezért a
    // gyökérmenü helyét a kiemelt Társítás sor adja
    let (py_x, py_y) = kiemelt_sarok(&py_menu)?;
    let menu_hely = (
        rust_x
            .checked_sub(py_x)
            .ok_or("a kiemelt sor a PicasaPyhoz képest a menü bal széle mögé esik")?,
        rust_y
            .checked_sub(py_y)
            .ok_or("a kiemelt sor a PicasaPyhoz képest a menü teteje fölé esik")?,
    );
    let almenu_hely = (
        menu_hely.0 + ALMENU_ELTOLAS.0,
        menu_hely.1 + ALMENU_ELTOLAS.1,
    );
    kiir(&format!(
        "MENUGEO: tarsitas-menu={menu_hely:?} almenu={almenu_hely:?} (PicaRust, ablakban)"
    ))?;

    let menu = resz_osszevetese(&rust, menu_hely, &py_menu)?;
    let almenu = resz_osszevetese(&rust, almenu_hely, &py_almenu)?;
    for (nev, resz) in [("menu", &menu), ("almenu", &almenu)] {
        kiir(&format!(
            "FELULETHUSEG-RESZ: tarsitas-{nev} kuszob={KUSZOB} eltero={}/{}",
            resz.eltero_pixel, resz.osszes_pixel
        ))?;
    }
    let eltero = menu.eltero_pixel + almenu.eltero_pixel;
    let osszes = menu.osszes_pixel + almenu.osszes_pixel;
    kiir(&format!(
        "FELULETHUSEG: tarsitas-almenu kuszob={KUSZOB} eltero={eltero}/{osszes}"
    ))?;
    assert!(osszes > 0, "üres összevetés");
    assert!(
        eltero * 100 <= osszes * HATAR_SZAZALEK,
        "a Társítás almenü eltérése nőtt a mért {HATAR_SZAZALEK}% fölé: {eltero}/{osszes}"
    );
    Ok(())
}
