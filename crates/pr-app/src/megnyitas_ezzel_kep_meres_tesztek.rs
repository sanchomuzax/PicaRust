//! A Társítás almenü képének mérése a PicasaPy-val szemben (#395): a kép helyi menüje nyitott
//! Társítás almenüvel, Linuxon. A PicasaPy-oldalt a `tests/megnyitas_ezzel_kep_picasapy.py
//! almenu` készíti a `referencia/picasapy-megnyitas-ezzel/` mappába. A két menü ott külön popup-ablak, ezért két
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

/// A PicasaPy-kivágások repóban rögzített mappája; hiányzó fájlt a teszt hibaként jelez.
fn referencia() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("referencia/picasapy-megnyitas-ezzel")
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

/// A PicaRust képe és két mért adata az ablak képpontjaiban.
struct PicarustKep {
    kep: RgbImage,
    /// a kiemelt Társítás sor bal felső sarka
    sarok: (u32, u32),
    /// a gyökérmenü letiltott sorainak függőleges sávjai (`(felső, alsó)` képpontsor)
    tiltott: Vec<TiltottSor>,
}

struct TiltottSor {
    azonosito: String,
    felso: u32,
    also: u32,
}

/// Csak a bekötetlen, a PicasaPy-ban aktív műveletek maszkolhatók. A lista a funkciójegyekkel
/// párhuzamosan szűkül, az ettől eltérő új tiltott sor viszont nem tűnhet el a mérésből.
const MASZKOLHATO_AZONOSITOK: [&str; 11] = [
    "contextMenuRotateRight",
    "contextMenuRotateLeft",
    "contextMenuHide",
    "contextMenuMove",
    "contextMenuSplitFolder",
    "contextMenuOpenFile",
    "contextMenuLocate",
    "contextMenuDelete",
    "contextMenuCopyFullPath",
    "contextMenuResetFaces",
    "contextMenuProperties",
];

/// A PicasaPy-ban is letiltott öt művelet; ezeknek a képek közti mérésben kell maradniuk.
const PICASAPYBAN_IS_LETILTOTT: [&str; 5] = [
    "contextMenuUndoAllEdits",
    "contextMenuSave",
    "contextMenuRevert",
    "contextMenuUploadToWebAlbums",
    "contextMenuBlockUpload",
];

/// A jelenleg PicaRustban szürkített képmenüsorok; a teszt az azonosítójukat is őrzi.
const LEHETO_LETILTOTT_AZONOSITOK: [&str; 16] = [
    "contextMenuRotateRight",
    "contextMenuRotateLeft",
    "contextMenuUndoAllEdits",
    "contextMenuHide",
    "contextMenuMove",
    "contextMenuSplitFolder",
    "contextMenuOpenFile",
    "contextMenuSave",
    "contextMenuRevert",
    "contextMenuLocate",
    "contextMenuDelete",
    "contextMenuCopyFullPath",
    "contextMenuUploadToWebAlbums",
    "contextMenuBlockUpload",
    "contextMenuResetFaces",
    "contextMenuProperties",
];

fn py_sor_engedelyezett(py: &RgbImage, sor: &TiltottSor, menu_y: u32) -> bool {
    let felso = sor.felso.saturating_sub(menu_y);
    let also = sor.also.saturating_sub(menu_y);
    engedelyezett_sor(py, felso, also)
}

/// A PicaRust képe (kép helyi menüje, nyitott Társítás almenüvel). A jobb kattintás a 8-as kép
/// celláján esik (a 7-es képhez a próbapad csak egy programot ad), úgy, hogy a PicasaPy-ban
/// mért helyű almenü is kiférjen az ablakba.
fn picarust_kep() -> Result<PicarustKep, String> {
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
        let tetel = tarsitas.proba.tetel(sor.panel, sor.sor)?;
        if tetel.tiltott {
            tiltott.push(TiltottSor {
                azonosito: tetel.azonosito.to_string(),
                felso: sor.y.round() as u32,
                also: (sor.y + sor.magassag).round() as u32,
            });
        }
    }
    Ok(PicarustKep {
        kep,
        sarok,
        tiltott,
    })
}

#[test]
fn a_megnyitas_ezzel_almenu_kepe_a_mert_hataron_belul_marad() -> Result<(), String> {
    if cfg!(windows) {
        return kiir("FELULETHUSEG: kimarad, Windowson nincs Társítás almenü");
    }
    let mappa = referencia();
    let py_menu = kep_olvas(&mappa, PY_MENU)?;
    let py_almenu = kep_olvas(&mappa, PY_ALMENU)?;
    let PicarustKep {
        kep: rust,
        sarok: (rust_x, rust_y),
        tiltott,
    } = picarust_kep()?;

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

    // A maszkolás azonosítókhoz kötött. Egy új vagy PicasaPy-ban is tiltott sor nem tűnhet el
    // attól, hogy véletlenül sötét képpont került a teljes sor szélességébe.
    let ismeretlen_tiltott: Vec<&str> = tiltott
        .iter()
        .filter(|sor| !LEHETO_LETILTOTT_AZONOSITOK.contains(&sor.azonosito.as_str()))
        .map(|sor| sor.azonosito.as_str())
        .collect();
    assert!(
        ismeretlen_tiltott.is_empty(),
        "új, besorolatlan letiltott képmenüsor: {ismeretlen_tiltott:?}"
    );
    let nem_maszkolo_tiltott: Vec<&str> = tiltott
        .iter()
        .filter(|sor| {
            !MASZKOLHATO_AZONOSITOK.contains(&sor.azonosito.as_str())
                && py_sor_engedelyezett(&py_menu, sor, menu_hely.1)
        })
        .map(|sor| sor.azonosito.as_str())
        .collect();
    assert!(
        nem_maszkolo_tiltott.is_empty(),
        "PicasaPy-ban aktív, de maszkolatlan sorok: {nem_maszkolo_tiltott:?}"
    );
    let maszk_sorok: Vec<&TiltottSor> = tiltott
        .iter()
        .filter(|sor| {
            MASZKOLHATO_AZONOSITOK.contains(&sor.azonosito.as_str())
                && py_sor_engedelyezett(&py_menu, sor, menu_hely.1)
        })
        .collect();
    assert!(
        maszk_sorok
            .iter()
            .all(|sor| MASZKOLHATO_AZONOSITOK.contains(&sor.azonosito.as_str())),
        "a maszk nem várt sorazonosítót tartalmaz"
    );
    assert!(
        tiltott
            .iter()
            .filter(|sor| PICASAPYBAN_IS_LETILTOTT.contains(&sor.azonosito.as_str()))
            .all(|sor| !py_sor_engedelyezett(&py_menu, sor, menu_hely.1)),
        "a PicasaPy-ban is letiltott sor engedélyezettként lett besorolva"
    );
    let mindketto_tiltott = tiltott
        .iter()
        .filter(|sor| !py_sor_engedelyezett(&py_menu, sor, menu_hely.1))
        .count();
    let maszk: Vec<(u32, u32)> = maszk_sorok
        .iter()
        .map(|sor| (sor.felso, sor.also))
        .collect();
    // maszkolva: a kimaradó sorok mindkét képen kiesnek; nyersen: minden sor számít
    let menu = resz_osszevetese(&rust, menu_hely, &py_menu, &maszk)?;
    let menu_nyers = resz_osszevetese(&rust, menu_hely, &py_menu, &[])?;
    let almenu = resz_osszevetese(&rust, almenu_hely, &py_almenu, &[])?;
    let maszkolt_jelzes = format!(
        "maszkolt_letiltott_sor={} maszkolt_pixel={} mindketto_letiltott_sor={}",
        maszk.len(),
        menu.maszkolt_pixel,
        mindketto_tiltott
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
        "FELULETHUSEG: kep-helyi-menu terulet={},{},{}x{} kuszob={KUSZOB} eltero={}/{} maszkolt_sor={} maszkolt_pixel={}",
        menu_hely.0,
        menu_hely.1,
        py_menu.width(),
        py_menu.height(),
        menu.elteres.eltero_pixel,
        menu.elteres.osszes_pixel,
        maszk.len(),
        menu.maszkolt_pixel
    ))?;
    kiir(&format!(
        "FELULETHUSEG: tarsitas-almenu terulet={},{},{}x{} kuszob={KUSZOB} eltero={}/{}",
        almenu_hely.0,
        almenu_hely.1,
        py_almenu.width(),
        py_almenu.height(),
        almenu.elteres.eltero_pixel,
        almenu.elteres.osszes_pixel
    ))?;
    kiir(&format!(
        "FELULETHUSEG: tarsitas-almenu kuszob={KUSZOB} eltero={eltero}/{osszes} {maszkolt_jelzes}"
    ))?;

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
