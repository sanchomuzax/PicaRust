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
//! 2. (maszkolva) Kilenc sor (Elrejtés, Áthelyezés, Mappa felosztása, Fájl megnyitása, Keresés
//!    a lemezen, Törlés a lemezről, Teljes elérési út másolása, Arcok alaphelyzetbe állítása,
//!    Tulajdonságok) rajzolódhat szürkén, letiltva, mert a műveletük még nincs bekötve; a
//!    PicasaPy-ban engedélyezettek. A két forgatás sor a #987 óta él, és a mérésben marad. A bekötésük a saját funkciójegyeiké, ezért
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
use std::sync::atomic::Ordering;

use image::{imageops, Rgb, RgbImage};
use slint::{ComponentHandle, PhysicalSize, Rgb8Pixel};

use super::super::probapad::{MAGAS, SZELES};
use super::pad::Tarsitas;
use super::Probamappa;
use crate::kepernyokep::{kepek_osszevetese, KepElteres};

/// Az almenü panelje a gyökérmenü bal felső sarkához képest. A futó PicasaPyról mért:
/// a gyökérmenü ablaka a főablakban a 310, 215 pontban, az almenüé a 588, 491 pontban áll.
const ALMENU_ELTOLAS: (u32, u32) = (278, 276);
/// A jobb kattintás helye a rács 8-as képén (a rács 7..11 cellái 180 px-esek, a 8-as a 452. oszloptól).
const KATTINTAS: (f32, f32) = (480.0, 306.0);
/// A gyökérmenü első elválasztó vonalának képpontsora a kivágáson.
const ELVALASZTO_SOR: u32 = 60;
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
const MASZKOLHATO_AZONOSITOK: [&str; 6] = [
    "contextMenuHide",
    "contextMenuSplitFolder",
    "contextMenuOpenFile",
    "contextMenuDelete",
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
const LEHETO_LETILTOTT_AZONOSITOK: [&str; 11] = [
    "contextMenuUndoAllEdits",
    "contextMenuHide",
    "contextMenuSplitFolder",
    "contextMenuOpenFile",
    "contextMenuSave",
    "contextMenuRevert",
    "contextMenuDelete",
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

    // az almenü bal kerete és az elválasztó két vége képpontra a mért helyen van
    let keret = Rgb([0xa7, 0xa7, 0xa7]);
    let almenu_sora = almenu_hely.1 + 60;
    assert_eq!(*rust.get_pixel(almenu_hely.0, almenu_sora), keret);
    assert_ne!(*rust.get_pixel(almenu_hely.0 - 1, almenu_sora), keret);
    // a jobb vég a menü saját jobb keretéhez mérve: a PicaRust menüje a betűszélesség miatt
    // 1 px-szel szélesebb lehet
    let vonal = |kep: &RgbImage, x: u32, y: u32| -> Result<[Rgb<u8>; 4], String> {
        let y = y + ELVALASZTO_SOR;
        let jobb_keret = (x + 278..(x + 283).min(kep.width()))
            .find(|oszlop| *kep.get_pixel(*oszlop, y) == keret)
            .ok_or("nincs jobb keret az elválasztó sorában")?;
        Ok([x + 5, x + 6, jobb_keret - 6, jobb_keret - 5].map(|oszlop| *kep.get_pixel(oszlop, y)))
    };
    assert_eq!(
        vonal(&rust, menu_hely.0, menu_hely.1)?,
        vonal(&py_menu, 0, 0)?,
        "az elválasztó vonal két vége"
    );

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
    let almenu_szoveg_rust =
        imageops::crop_imm(&rust, almenu_hely.0 + 7, almenu_hely.1 + 10, 75, 72).to_image();
    let almenu_szoveg_py = imageops::crop_imm(&py_almenu, 7, 10, 75, 72).to_image();
    let almenu_szoveg = kepek_osszevetese(&almenu_szoveg_rust, &almenu_szoveg_py, KUSZOB)?;
    kiir(&format!(
        "FELULETHUSEG: tarsitas-almenu-szoveg terulet={},{},75x72 kuszob={KUSZOB} eltero={}/{}",
        almenu_hely.0 + 7,
        almenu_hely.1 + 10,
        almenu_szoveg.eltero_pixel,
        almenu_szoveg.osszes_pixel
    ))?;
    kiir(&format!(
        "FELULETHUSEG: tarsitas-almenu kuszob={KUSZOB} eltero={eltero}/{osszes} {maszkolt_jelzes}"
    ))?;

    assert!(osszes > 0, "üres összevetés");
    assert!(
        almenu_szoveg.eltero_pixel * 100 <= almenu_szoveg.osszes_pixel * HATAR_SZAZALEK,
        "a Társítás almenü szövegterülete az {HATAR_SZAZALEK}% fölé nőtt: {}/{}",
        almenu_szoveg.eltero_pixel,
        almenu_szoveg.osszes_pixel
    );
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

// A választó Mégse gombja Tab-bal fókuszba téve (#491). A PicasaPy natív stílus nélküli gombján
// nincs látható fókuszkeret, ezért a PicaRust sem rajzol újat: a fókuszos gomb képe a
// fókuszolatlanéval azonos. A PicasaPy-kivágást a `tests/megnyitas_ezzel_billentyu_picasapy.py`
// készíti a `referencia/megnyitas-ezzel-billentyu/` mappába (57x29 px, a sarkai áttetszők).

/// A fókuszos Mégse gomb PicasaPy-kivágása.
const PY_MEGSE_FOKUSZ: &str = "megnyitas-ezzel-billentyu/picasapy-megse-fokusz.png";
/// Az ablak háttere (`tarsitas.slint`), amire a gomb áttetsző sarkai kerülnek.
const ABLAK_HATTER: u32 = 0xf3;

/// A PicasaPy-kivágás az ablak hátterére téve: az áttetsző sarkok a PicaRust képén is a háttér
/// színét mutatják.
fn hatterre_tett_kep(ut: &Path) -> Result<RgbImage, String> {
    let kep = image::open(ut)
        .map_err(|hiba| format!("{} nem olvasható: {hiba}", ut.display()))?
        .into_rgba8();
    let (szelesseg, magassag) = kep.dimensions();
    let nyers: Vec<u8> = kep
        .pixels()
        .flat_map(|pont| {
            let atlatszatlansag = u32::from(pont.0[3]);
            [pont.0[0], pont.0[1], pont.0[2]].map(|csatorna| {
                let kevert =
                    u32::from(csatorna) * atlatszatlansag + ABLAK_HATTER * (255 - atlatszatlansag);
                // a keverék legfeljebb 255 * 255, ezért az osztás után is belefér egy bájtba
                u8::try_from((kevert + 127) / 255).unwrap_or(u8::MAX)
            })
        })
        .collect();
    RgbImage::from_raw(szelesseg, magassag, nyers)
        .ok_or_else(|| "a PicasaPy-kivágás képpontjai nem adnak ki képet".to_string())
}

/// Igaz, ha a `sajat` kép `(x, y)` képpontja a `masik` kép azonos pontjának 3x3-as
/// környezetében sem egyezik (a csatornánkénti eltérés a küszöbön belül).
fn nincs_egyezes_a_kornyezetben(sajat: &RgbImage, masik: &RgbImage, x: u32, y: u32) -> bool {
    let pont = sajat.get_pixel(x, y).0;
    let (szelesseg, magassag) = masik.dimensions();
    !(y.saturating_sub(1)..=(y + 1).min(magassag - 1)).any(|ky| {
        (x.saturating_sub(1)..=(x + 1).min(szelesseg - 1)).any(|kx| {
            let jelolt = masik.get_pixel(kx, ky).0;
            pont.iter()
                .zip(jelolt)
                .all(|(a, b)| a.abs_diff(b) <= KUSZOB)
        })
    })
}

/// A két kép eltérő képpontjainak száma 3x3-as környezettel: egy hely eltérő, ha bármelyik
/// kép képpontjának nincs párja a másik kép környezetében.
fn eltero_pontok_3x3(py: &RgbImage, rust: &RgbImage) -> usize {
    let (szelesseg, magassag) = py.dimensions();
    (0..magassag)
        .flat_map(|y| (0..szelesseg).map(move |x| (x, y)))
        .filter(|&(x, y)| {
            nincs_egyezes_a_kornyezetben(py, rust, x, y)
                || nincs_egyezes_a_kornyezetben(rust, py, x, y)
        })
        .count()
}

#[test]
fn a_megse_gomb_fokuszos_kepe_a_picasapy_kepevel_egyezik() -> Result<(), String> {
    let py = hatterre_tett_kep(&crate::kepernyokep::picasapy_referencia_fajl(
        PY_MEGSE_FOKUSZ,
    )?)?;
    let (szelesseg, magassag) = py.dimensions();
    let t = Tarsitas::uj("megse-fokusz-kep")?;
    t.valasztot_nyit(1)?;
    t.proba.billentyuzik("Tab")?;
    if t.allapot().get_fokusz() != 0 {
        return Err("a Tab nem a Mégse gombra lépett".into());
    }
    let megse = t.elem("megse")?;
    let meret = (
        megse.szelesseg.round() as u32,
        megse.magassag.round() as u32,
    );
    if meret != (szelesseg, magassag) {
        return Err(format!(
            "a Mégse gomb {meret:?} méretű, a PicasaPy-kivágás {szelesseg}x{magassag}"
        ));
    }
    let (x, y) = (megse.x.round() as u32, megse.y.round() as u32);
    let ablak = puffer_kepe(&t.proba.rajz())?;
    let rust = imageops::crop_imm(&ablak, x, y, szelesseg, magassag).to_image();

    let osszes = (szelesseg * magassag) as usize;
    let eltero = eltero_pontok_3x3(&py, &rust);
    let nyers = kepek_osszevetese(&rust, &py, KUSZOB)?;
    kiir(&format!(
        "FELULETHUSEG: megnyitas-valaszto-megse-fokusz terulet={x},{y},{szelesseg}x{magassag} \
         kuszob={KUSZOB} eltero={eltero}/{osszes}"
    ))?;
    kiir(&format!(
        "FELULETHUSEG-NYERS: megnyitas-valaszto-megse-fokusz kuszob={KUSZOB} eltero={}/{}",
        nyers.eltero_pixel, nyers.osszes_pixel
    ))?;
    assert!(
        eltero * 100 <= osszes * HATAR_SZAZALEK,
        "a fókuszos Mégse gomb eltérése az {HATAR_SZAZALEK}% fölé nőtt: {eltero}/{osszes}"
    );
    Ok(())
}

// A sikertelen indítás hibaablaka nyitás utáni állapotban (#519). A PicasaPy-képet a
// `tests/megnyitas_ezzel_kep_picasapy.py hiba` készíti a `referencia/picasapy-megnyitas-ezzel/`
// mappába: a teljes ablak és a hibaablak 392x95-ös kivágása. A futó PicasaPyról mért geometria
// 1000x680-as ablakban: a lap háttere a (304, 272) pontban, az OK gomb a (610, 336) pontban
// 80x25 képponttal; 1000x800-as ablakban 60 képponttal lejjebb (a lap az ablak aljától 41
// képponttal feljebb végződő területre van középre igazítva).

/// A hibaablak PicasaPy-kivágása.
const PY_HIBA: &str = "picasapy-megnyitas-ezzel/picasapy-hiba-panel.png";
/// A PicasaPy-kivágás bal felső sarka a 1000x680-as ablakban.
const PY_HIBA_HELY: (u32, u32) = (304, 272);
/// A mért OK gomb: x, y, szélesség, magasság a 1000x680-as ablakban.
const PY_HIBA_OK: (f32, f32, f32, f32) = (610.0, 336.0, 80.0, 25.0);
/// A PicasaPy hibaablakának háttere a kivágás első sorában még a mögötte lévő képet mutatja, a
/// keret felső vonala a második sorban van: a PicaRust lapja ennyivel lejjebb kezdődik.
const KERET_ELTOLAS: f32 = 1.0;

fn hibaablakot_nyit(t: &Tarsitas, magassag: usize) -> Result<(), String> {
    t.proba
        .app
        .window()
        .set_size(PhysicalSize::new(SZELES as u32, magassag as u32));
    t.naplo.bukik.store(true, Ordering::SeqCst);
    t.valasztot_nyit(1)?;
    t.elemre_kattint("megnyitas")?;
    t.varj("a hibaablak", |t| t.elem("hiba-rendben").is_ok())?;
    t.proba.rajz();
    Ok(())
}

fn kozel(a: f32, b: f32) -> bool {
    (a - b).abs() <= 1.0
}

fn hiba_geometria_ellenorzese(magassag: usize) -> Result<(), String> {
    let t = Tarsitas::uj(&format!("hiba-geometria-{magassag}"))?;
    hibaablakot_nyit(&t, magassag)?;
    let eltolas = (magassag - MAGAS) as f32 / 2.0;
    let ablak = t.elem("hibaablak")?;
    let ok = t.elem("hiba-rendben")?;
    let (py_x, py_y) = (PY_HIBA_HELY.0 as f32, PY_HIBA_HELY.1 as f32 + eltolas);
    assert!(
        kozel(ablak.x, py_x)
            && kozel(ablak.y, py_y + KERET_ELTOLAS)
            && kozel(ablak.szelesseg, 392.0)
            && kozel(ablak.magassag, 95.0),
        "a hibaablak lapja {ablak:?}, a PicasaPy-n ({py_x}, {py_y}) 392x95 (és {KERET_ELTOLAS} px keretvonal)"
    );
    let (ok_x, ok_y, ok_sz, ok_ma) = PY_HIBA_OK;
    assert!(
        kozel(ok.x, ok_x)
            && kozel(ok.y, ok_y + eltolas)
            && kozel(ok.szelesseg, ok_sz)
            && kozel(ok.magassag, ok_ma),
        "az OK gomb {ok:?}, a PicasaPy-n ({ok_x}, {}) {ok_sz}x{ok_ma}",
        ok_y + eltolas
    );
    Ok(())
}

#[test]
fn a_hibaablak_helye_es_merete_a_picasapy_meresevel_egyezik() -> Result<(), String> {
    hiba_geometria_ellenorzese(MAGAS)
}

#[test]
fn magasabb_ablakban_a_hibaablak_az_alja_felett_41_kepponttal_kozepre_all() -> Result<(), String> {
    hiba_geometria_ellenorzese(800)
}

#[test]
fn a_hibaablak_kepe_a_picasapy_kepevel_egyezik() -> Result<(), String> {
    let py = hatterre_tett_kep(&crate::kepernyokep::picasapy_referencia_fajl(PY_HIBA)?)?;
    let (szelesseg, magassag) = py.dimensions();
    let t = Tarsitas::uj("hiba-kep")?;
    hibaablakot_nyit(&t, MAGAS)?;
    let ablak = puffer_kepe(&t.proba.rajz())?;
    let (x, y) = PY_HIBA_HELY;
    let rust = imageops::crop_imm(&ablak, x, y, szelesseg, magassag).to_image();

    let osszes = (szelesseg * magassag) as usize;
    let eltero = eltero_pontok_3x3(&py, &rust);
    let nyers = kepek_osszevetese(&rust, &py, KUSZOB)?;
    kiir(&format!(
        "FELULETHUSEG: tarsitas-hibaablak terulet={x},{y},{szelesseg}x{magassag} \
         kuszob={KUSZOB} eltero={eltero}/{osszes}"
    ))?;
    kiir(&format!(
        "FELULETHUSEG-NYERS: tarsitas-hibaablak kuszob={KUSZOB} eltero={}/{}",
        nyers.eltero_pixel, nyers.osszes_pixel
    ))?;
    assert!(
        eltero * 100 <= osszes * HATAR_SZAZALEK,
        "a hibaablak eltérése az {HATAR_SZAZALEK}% fölé nőtt: {eltero}/{osszes}"
    );
    Ok(())
}

#[test]
fn a_kepernyokep_a_hibaablakot_nyitva_rajzolja_valodi_belyegkepek_folott() -> Result<(), String> {
    let mappa = Probamappa::uj("kep-hiba")?;
    let eredmeny = super::kepernyokep(&mappa, "fileOpsErrorDialog");
    // Windowson nincs saját választó, ezért a hibaablak sem nyitható a képernyőkép módban
    if cfg!(windows) {
        assert!(eredmeny.is_err());
        return Ok(());
    }
    let kep = eredmeny?;
    // a lap üres része a mért (304, 273) keretű lapon belül egyszínű, a főablak halványított
    assert_eq!(*kep.get_pixel(400, 335), image::Rgb([0xea, 0xea, 0xea]));
    assert_ne!(*kep.get_pixel(240, 600), image::Rgb([0xff, 0xff, 0xff]));
    Ok(())
}
