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
//! A kiinduló mért eltérés (2026-12-12) 9,2% volt, a cél 5%. Három oka volt, a #490 kettőt
//! megszüntetett, a harmadikat a mérés kimaszkolja:
//!
//! 1. (#490, megszűnt) A PicaRust gyökérmenüje 236 px széles volt, a PicasaPy-é 280 px: a
//!    PicasaPy `PicasaMenu`-je a rejtett tételeket is beleméri (a legszélesebb rejtett tétel az
//!    "Eltávolítás az Emberek albumból", 277,6 px). Most a PicaRust is beleméri őket, ezért az
//!    almenü ugyanott nyílik, a gyorsbillentyűk és a nyilak is ugyanoda esnek.
//! 2. (maszkolva) Tizenegy sor (Forgatás, Elrejtés, Áthelyezés, Mappa felosztása, Fájl
//!    megnyitása, Keresés a lemezen, Törlés a lemezről, Teljes elérési út másolása, Arcok
//!    alaphelyzetbe állítása, Tulajdonságok) szürkén, letiltva rajzolódik, mert a műveletük még
//!    nincs bekötve; a PicasaPy-ban engedélyezettek. A bekötésük a saját funkciójegyeiké, ezért
//!    a mérés ezeket a sorokat mindkét képen kimaszkolja, és a nevezőből is kiveszi. A maszk
//!    azokból a PicaRust-ban letiltott sorokból áll, amelyeknek a betűje a PicasaPy képén sötét
//!    (engedélyezett), így a bekötésekkel magától szűkül. Öt sor (Összes szerkesztés
//!    visszavonása, Mentés, Visszaállítás, a két Feltöltés sor) a PicasaPy-ban is szürke: ezek
//!    a méréssel együtt maradnak.
//! 3. (#490, megszűnt) Az almenü első sora (a Qt Menu aktuális sora) a PicasaPy-ban élénk kék
//!    (#308cc6), a PicaRust-ban halvány kiemelés volt (#83a7bd, `menusor.slint`).
//!
//! A teszt két értéket ír ki és őriz: a maszkolt `FELULETHUSEG:` sort (korlátja 5%) és a
//! maszkolatlan `FELULETHUSEG-NYERS:` sort (a mért érték fölötti korlát, hogy ne romoljon).
//! Végül a PicaRust képét `KIADASKEP` sorokban a kimenetre írja (a kiadás képernyőképe).

use std::io::{Cursor, Write};
use std::path::{Path, PathBuf};

use image::{imageops, DynamicImage, ImageFormat, Rgb, RgbImage};
use slint::Rgb8Pixel;

use super::super::probapad::SZELES;
use super::pad::Tarsitas;
use crate::kepernyokep::{kepek_osszevetese, KepElteres};

/// Az almenü panelje a gyökérmenü bal felső sarkához képest. A futó PicasaPyról mért:
/// a gyökérmenü ablaka a főablakban a 310, 215 pontban, az almenüé a 588, 491 pontban áll.
const ALMENU_ELTOLAS: (u32, u32) = (278, 276);
/// A jobb kattintás helye a rács 8-as képén (a rács 7..11 cellái 180 px-esek, a 8-as a 452. oszloptól).
const KATTINTAS: (f32, f32) = (480.0, 306.0);
/// A maszkolt mérés korlátja százalékban: a #490 célja, lásd a modul leírását.
const HATAR_SZAZALEK: usize = 5;
/// A maszkolatlan mérés korlátja százalékban (mért: 5,07%, a letiltott sorokkal együtt).
const HATAR_NYERS_SZAZALEK: usize = 6;
/// A maszk legfeljebb ennyi százalékot takarhat a gyökérmenüből, különben a mérés semmit sem mutat.
const MASZK_LEGFELJEBB_SZAZALEK: usize = 60;
/// A PicasaPy kivágásán az engedélyezett sor betűje majdnem fekete (a legsötétebb képpont
/// csatornái 0x30 alattiak), a letiltotté halvány szürke (0x7a körüli): ez a határ.
const ENGEDELYEZETT_BETU: u8 = 0x50;
/// A kimaszkolt sávok színe mindkét képen (az egyezést adja, a nevezőből kiveszi a mérés).
const MASZK: Rgb<u8> = Rgb([255, 0, 255]);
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

/// A PicasaPy kivágásán a `(felső, alsó)` képpontsorok közt van-e sötét (engedélyezett) betű.
fn engedelyezett_sor(py: &RgbImage, felso: u32, also: u32) -> bool {
    (felso..also.min(py.height())).any(|y| {
        (0..py.width()).any(|x| py.get_pixel(x, y).0.iter().all(|c| *c < ENGEDELYEZETT_BETU))
    })
}

/// Egy összevetés eredménye és a kimaszkolt képpontok száma.
struct Resz {
    elteres: KepElteres,
    maszkolt_pixel: usize,
}

/// A `rust` kép `(x, y)` pontjától a `minta` méretű kivágás összevetése a mintával. A `maszk`
/// az ablak függőleges sávjai (`(felső, alsó)` képpontsor, az alsó nélkül): ezeket a kivágás és
/// a minta is ugyanarra a színre festi, és az összes képpont számából is kiveszi.
fn resz_osszevetese(
    rust: &RgbImage,
    (x, y): (u32, u32),
    minta: &RgbImage,
    maszk: &[(u32, u32)],
) -> Result<Resz, String> {
    let (szelesseg, magassag) = minta.dimensions();
    if x + szelesseg > rust.width() || y + magassag > rust.height() {
        return Err(format!(
            "a kivágás ({x}, {y}, {szelesseg}x{magassag}) kilóg a {}x{} képből",
            rust.width(),
            rust.height()
        ));
    }
    let mut kivagas = imageops::crop_imm(rust, x, y, szelesseg, magassag).to_image();
    let mut minta = minta.clone();
    let mut maszkolt_sor = vec![false; magassag as usize];
    for &(felso, also) in maszk {
        for sor in felso.max(y)..also.min(y + magassag) {
            maszkolt_sor[(sor - y) as usize] = true;
        }
    }
    let mut maszkolt_pixel = 0;
    for (sor, maszkolt) in maszkolt_sor.iter().enumerate() {
        if !maszkolt {
            continue;
        }
        for oszlop in 0..szelesseg {
            kivagas.put_pixel(oszlop, sor as u32, MASZK);
            minta.put_pixel(oszlop, sor as u32, MASZK);
        }
        maszkolt_pixel += szelesseg as usize;
    }
    let mut elteres = kepek_osszevetese(&kivagas, &minta, KUSZOB)?;
    elteres.osszes_pixel -= maszkolt_pixel;
    Ok(Resz {
        elteres,
        maszkolt_pixel,
    })
}

fn kiir(sor: &str) -> Result<(), String> {
    // közvetlenül a stdoutra: a libtest a `println!` kimenetét eldobja
    writeln!(std::io::stdout().lock(), "{sor}").map_err(|hiba| hiba.to_string())
}

/// A kép PNG-ként, `KIADASKEP <név> <sorszám> <hexa>` sorokban a kimenetre (a kiadás
/// képernyőképe; a naplóból a `kiadaskep.py dekodol` állítja vissza).
fn kiadaskep(nev: &str, kep: &RgbImage) -> Result<(), String> {
    let mut png = Cursor::new(Vec::new());
    DynamicImage::ImageRgb8(kep.clone())
        .write_to(&mut png, ImageFormat::Png)
        .map_err(|hiba| hiba.to_string())?;
    for (sorszam, darab) in png.into_inner().chunks(1800).enumerate() {
        let hexa: String = darab.iter().map(|bajt| format!("{bajt:02x}")).collect();
        kiir(&format!("KIADASKEP {nev} {sorszam} {hexa}"))?;
    }
    Ok(())
}

/// A PicaRust képe (kép helyi menüje, nyitott Társítás almenüvel), a kiemelt Társítás sor
/// bal felső sarka az ablakban és a gyökérmenü letiltott sorainak függőleges sávjai (az ablak
/// képpontsoraiban). A jobb kattintás a 8-as kép celláján esik (a 7-es képhez a próbapad
/// csak egy programot ad), úgy, hogy a PicasaPy-ban mért helyű almenü is kiférjen az ablakba.
fn picarust_kep() -> Result<(RgbImage, (u32, u32), Vec<(u32, u32)>), String> {
    let tarsitas = Tarsitas::uj("almenu-kep")?;
    tarsitas.almenut_nyit_helyen(KATTINTAS.0, KATTINTAS.1)?;
    let gyoker = tarsitas.gyokerpanel();
    let sor = Tarsitas::sor(&gyoker, "Társítás")?;
    let kep = puffer_kepe(&tarsitas.proba.rajz())?;
    let sarok = (sor.x.round() as u32, sor.y.round() as u32);
    // a sor a rajzon is kiemelt: a geometria és a kép egyezik
    if *kep.get_pixel(sarok.0 + 3, sarok.1 + 5) != KIEMELT {
        return Err(format!(
            "a Társítás sor a {sarok:?} pontban nem kiemelt a rajzon"
        ));
    }
    let mut tiltott = Vec::new();
    for sor in &gyoker {
        if tarsitas.proba.tetel(sor.panel, sor.sor)?.tiltott {
            tiltott.push((sor.y.round() as u32, (sor.y + sor.magassag).round() as u32));
        }
    }
    Ok((kep, sarok, tiltott))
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
    let (rust, (rust_x, rust_y), tiltott) = picarust_kep()?;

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

    // A PicaRust-ban letiltott sorok közül azok maszkolódnak, amelyeket a PicasaPy engedélyez
    // (a műveletük még nincs bekötve). Ami ott is szürke, az a méréssel együtt marad.
    let (maszk, mindketto_tiltott): (Vec<_>, Vec<_>) =
        tiltott.iter().copied().partition(|&(felso, also)| {
            let (felso, also) = (
                felso.saturating_sub(menu_hely.1),
                also.saturating_sub(menu_hely.1),
            );
            engedelyezett_sor(&py_menu, felso, also)
        });
    // maszkolva: a kimaradó sorok mindkét képen kiesnek; nyersen: minden sor számít
    let menu = resz_osszevetese(&rust, menu_hely, &py_menu, &maszk)?;
    let menu_nyers = resz_osszevetese(&rust, menu_hely, &py_menu, &[])?;
    let almenu = resz_osszevetese(&rust, almenu_hely, &py_almenu, &[])?;
    let maszkolt_jelzes = format!(
        "maszkolt_letiltott_sor={} maszkolt_pixel={} mindketto_letiltott_sor={}",
        maszk.len(),
        menu.maszkolt_pixel,
        mindketto_tiltott.len()
    );
    kiir(&format!(
        "FELULETHUSEG-RESZ: tarsitas-menu kuszob={KUSZOB} eltero={}/{} {maszkolt_jelzes}",
        menu.elteres.eltero_pixel, menu.elteres.osszes_pixel
    ))?;
    kiir(&format!(
        "FELULETHUSEG-RESZ: tarsitas-almenu kuszob={KUSZOB} eltero={}/{}",
        almenu.elteres.eltero_pixel, almenu.elteres.osszes_pixel
    ))?;

    let eltero = menu.elteres.eltero_pixel + almenu.elteres.eltero_pixel;
    let osszes = menu.elteres.osszes_pixel + almenu.elteres.osszes_pixel;
    let nyers_eltero = menu_nyers.elteres.eltero_pixel + almenu.elteres.eltero_pixel;
    let nyers_osszes = menu_nyers.elteres.osszes_pixel + almenu.elteres.osszes_pixel;
    kiir(&format!(
        "FELULETHUSEG-NYERS: tarsitas-almenu kuszob={KUSZOB} eltero={nyers_eltero}/{nyers_osszes}"
    ))?;
    kiir(&format!(
        "FELULETHUSEG: tarsitas-almenu kuszob={KUSZOB} eltero={eltero}/{osszes} {maszkolt_jelzes}"
    ))?;
    kiadaskep("tarsitas-almenu", &rust)?;

    assert!(osszes > 0, "üres összevetés");
    assert!(
        menu.maszkolt_pixel * 100 <= menu_nyers.elteres.osszes_pixel * MASZK_LEGFELJEBB_SZAZALEK,
        "a maszk a menü {MASZK_LEGFELJEBB_SZAZALEK}%-ánál többet takar: {}/{}",
        menu.maszkolt_pixel,
        menu_nyers.elteres.osszes_pixel
    );
    assert!(
        eltero * 100 <= osszes * HATAR_SZAZALEK,
        "a Társítás almenü maszkolt eltérése az {HATAR_SZAZALEK}% fölé nőtt: {eltero}/{osszes}"
    );
    assert!(
        nyers_eltero * 100 <= nyers_osszes * HATAR_NYERS_SZAZALEK,
        "a Társítás almenü maszkolatlan eltérése a {HATAR_NYERS_SZAZALEK}% fölé nőtt: \
         {nyers_eltero}/{nyers_osszes}"
    );
    Ok(())
}
