//! Dekódolás, kicsinyítés és a bélyegképek lemezes gyorstára.

use std::collections::hash_map::DefaultHasher;
use std::fs::File;
use std::hash::{Hash, Hasher};
use std::io::{BufRead, BufReader, Cursor, Seek};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicUsize, Ordering};

use image::codecs::jpeg::JpegEncoder;
use image::metadata::Orientation;
use image::{DynamicImage, ImageDecoder, ImageReader, ImageResult, Limits, RgbImage};

pub const MERET: u32 = 144;
const MINOSEG: u8 = 85;
/// A bélyegkép tartalmának változata a gyorstár kulcsában: ha ugyanabból a fájlból más kép
/// készül (2: EXIF-tájolás szerinti forgatás, #399), a régi bejegyzés nem kerülhet elő.
const BELYEG_VALTOZAT: u8 = 2;
/// A szerkesztett bélyegkép bázisa: a lánc ezen a hosszabbik oldalon fut, és csak az eredmény
/// kicsinyül a bélyegképre (PicasaPy `_edit_base_size`, `_EDIT_BASE_MIN`).
pub const SZERKESZTETT_ALAP: u32 = 1536;
/// A szerkesztett bélyegképek tartalmának változata a kulcsban: ha a renderelés változik, a régi
/// bejegyzés nem kerülhet elő (PicasaPy `_EDIT_CACHE_VERSION`).
const SZERKESZTETT_VALTOZAT: u8 = 1;

/// Kész képpontok, amelyek szálak között átadhatók (a Slint képe nem az).
pub struct Pixelek {
    pub szel: u32,
    pub mag: u32,
    pub rgb: Vec<u8>,
}

impl From<RgbImage> for Pixelek {
    fn from(k: RgbImage) -> Self {
        let (szel, mag) = k.dimensions();
        Self {
            szel,
            mag,
            rgb: k.into_raw(),
        }
    }
}

/// A gyorstárfájl neve az útvonalból, a méretből és a módosítás idejéből.
pub fn gyorstar_ut(gyorstar: &Path, ut: &Path, meret: u64, mtime_ns: i128) -> PathBuf {
    gyorstar_ut_lanccal(gyorstar, ut, meret, mtime_ns, "")
}

/// Mint a [`gyorstar_ut`], szerkesztett képnél a lánccal is: más lánc más fájl. Üres láncnál
/// pontosan a [`gyorstar_ut`] neve.
pub fn gyorstar_ut_lanccal(
    gyorstar: &Path,
    ut: &Path,
    meret: u64,
    mtime_ns: i128,
    lanc: &str,
) -> PathBuf {
    let mut h = DefaultHasher::new();
    BELYEG_VALTOZAT.hash(&mut h);
    ut.hash(&mut h);
    meret.hash(&mut h);
    mtime_ns.hash(&mut h);
    if !lanc.is_empty() {
        SZERKESZTETT_VALTOZAT.hash(&mut h);
        lanc.hash(&mut h);
    }
    gyorstar
        .join("belyegkep")
        .join(format!("{:016x}.jpg", h.finish()))
}

/// Dekódolás. JPEG-nél DCT-léptékezéssel: csak annyi képpont, hogy `legalabb` még meglegyen.
/// Az EXIF-tájolást nem alkalmazza.
pub fn dekodol(ut: &Path, legalabb: u16) -> Result<RgbImage, String> {
    dekodol_tajolassal(ut, legalabb).map(|(kep, _)| kep)
}

/// Dekódolás az EXIF-tájolás alkalmazásával, ahogy a bélyegképnél.
pub fn dekodol_tajolva(ut: &Path, legalabb: u16) -> Result<RgbImage, String> {
    let (kep, tajolas) = dekodol_tajolassal(ut, legalabb)?;
    Ok(forgat(kep, tajolas))
}

/// A még forgatatlan képpontok és a fájl EXIF-tájolása.
fn dekodol_tajolassal(ut: &Path, legalabb: u16) -> Result<(RgbImage, Orientation), String> {
    let jpeg = ut
        .extension()
        .and_then(|k| k.to_str())
        .map(|k| k.eq_ignore_ascii_case("jpg") || k.eq_ignore_ascii_case("jpeg"))
        .unwrap_or(false);
    if jpeg {
        if let Some(eredmeny) = jpeg_kicsiben(ut, legalabb) {
            return Ok(eredmeny);
        }
    }
    teljes_meretben(ut).map_err(|e| format!("{}: {e}", ut.display()))
}

/// Dekódolás az `image` crate-tel, ugyanazzal a memóriakorláttal, mint az `image::open`.
fn teljes_meretben(ut: &Path) -> ImageResult<(RgbImage, Orientation)> {
    olvasobol(ImageReader::open(ut)?)
}

/// A már beolvasott fájl dekódolása EXIF-tájolással; a formátumot a tartalom adja, nem a
/// kiterjesztés.
pub(crate) fn dekodol_bajtokbol_tajolva(bajtok: &[u8]) -> ImageResult<(RgbImage, Orientation)> {
    let olvaso = ImageReader::new(Cursor::new(bajtok)).with_guessed_format()?;
    olvasobol(olvaso)
}

/// A már beolvasott fájl dekódolása; a formátumot a tartalom adja, nem a kiterjesztés.
/// Az EXIF-tájolást nem alkalmazza.
pub(crate) fn dekodol_bajtokbol(bajtok: &[u8]) -> ImageResult<RgbImage> {
    dekodol_bajtokbol_tajolva(bajtok).map(|(kep, _)| kep)
}

fn olvasobol<R: BufRead + Seek>(olvaso: ImageReader<R>) -> ImageResult<(RgbImage, Orientation)> {
    let mut dekoder = olvaso.into_decoder()?;
    // ugyanaz a sorrend, mint az `ImageReader::decode`-ban: a lefoglalt bájtokkal csökkentett
    // korlát a dekóderre is érvényes
    let mut korlat = Limits::default();
    korlat.reserve(dekoder.total_bytes())?;
    dekoder.set_limits(korlat)?;
    // a sérült EXIF nem akadálya a kép megjelenítésének
    let tajolas = dekoder.orientation().unwrap_or(Orientation::NoTransforms);
    let kep = DynamicImage::from_decoder(dekoder)?;
    Ok((kep.into_rgb8(), tajolas))
}

/// `None`, ha nem sima RGB JPEG: azt az `image` crate dekódolja.
fn jpeg_kicsiben(ut: &Path, legalabb: u16) -> Option<(RgbImage, Orientation)> {
    let mut dekoder = jpeg_decoder::Decoder::new(BufReader::new(File::open(ut).ok()?));
    let (szel, mag) = dekoder.scale(legalabb, legalabb).ok()?;
    let adat = dekoder.decode().ok()?;
    if adat.len() != usize::from(szel) * usize::from(mag) * 3 {
        return None;
    }
    let tajolas = dekoder
        .exif_data()
        .and_then(Orientation::from_exif_chunk)
        .unwrap_or(Orientation::NoTransforms);
    let kep = RgbImage::from_raw(u32::from(szel), u32::from(mag), adat)?;
    Some((kep, tajolas))
}

/// A kép az EXIF-tájolás szerint forgatva és tükrözve.
pub(crate) fn forgat(kep: RgbImage, tajolas: Orientation) -> RgbImage {
    let mut kep = DynamicImage::ImageRgb8(kep);
    kep.apply_orientation(tajolas);
    kep.into_rgb8()
}

/// Arányosan befér a megadott dobozba; nagyítás nincs.
pub fn kicsinyit(kep: RgbImage, szel: u32, mag: u32) -> RgbImage {
    if kep.width() <= szel && kep.height() <= mag {
        return kep;
    }
    DynamicImage::ImageRgb8(kep)
        .thumbnail(szel, mag)
        .into_rgb8()
}

fn kicsi_belyeg_rgb(ut: &Path) -> Result<RgbImage, String> {
    let (kep, tajolas) = dekodol_tajolassal(ut, MERET as u16)?;
    // a forgatás a már kicsi képen olcsó, a négyzetes dobozba illesztés méretét nem változtatja
    Ok(forgat(kicsinyit(kep, MERET, MERET), tajolas))
}

/// A kép EXIF szerint tájolt, legfeljebb [`MERET`] oldalméretű bélyegképe lemez-gyorstár nélkül.
pub fn tajolt_belyegkep(ut: &Path) -> Result<Pixelek, String> {
    Ok(kicsi_belyeg_rgb(ut)?.into())
}

/// A bélyegkép a gyorstárból; ha nincs meg vagy sérült, elkészíti és elmenti.
/// Az elkészült bélyegkép az EXIF-tájolás szerint áll, ahogy a PicasaPy-ban.
pub fn betolt_vagy_keszit(
    ut: &Path,
    meret: u64,
    mtime_ns: i128,
    gyorstar: &Path,
    cache_hiba: impl FnOnce(&str),
) -> Result<Pixelek, String> {
    let cel = gyorstar_ut(gyorstar, ut, meret, mtime_ns);
    if let Ok(kep) = image::open(&cel) {
        return Ok(kep.into_rgb8().into());
    }
    let kicsi = kicsi_belyeg_rgb(ut)?;
    if let Err(hiba) = ment(&cel, &kicsi) {
        cache_hiba(&format!("gyorstar-iras sikertelen: {hiba}"));
    }
    Ok(kicsi.into())
}

/// Szerkesztett bélyegkép: a `szerkeszt` az EXIF szerint álló, legfeljebb [`SZERKESZTETT_ALAP`]
/// hosszabbik oldalú bázist kapja a bázis és a teljes kép arányával, az eredménye kicsinyül a
/// bélyegképre. Üres láncnál a [`betolt_vagy_keszit`] fut. Ha a `szerkeszt` `None`-t ad, a
/// szerkesztetlen bélyegkép jön, hogy a kép mindig megjelenjen.
pub fn betolt_vagy_keszit_szerkesztve(
    ut: &Path,
    meret: u64,
    mtime_ns: i128,
    gyorstar: &Path,
    lanc: &str,
    szerkeszt: impl FnOnce(RgbImage, f64) -> Option<RgbImage>,
    cache_hiba: impl FnOnce(&str),
) -> Result<Pixelek, String> {
    if lanc.is_empty() {
        return betolt_vagy_keszit(ut, meret, mtime_ns, gyorstar, cache_hiba);
    }
    let cel = gyorstar_ut_lanccal(gyorstar, ut, meret, mtime_ns, lanc);
    if let Ok(kep) = image::open(&cel) {
        return Ok(kep.into_rgb8().into());
    }
    let (kep, tajolas) = dekodol_tajolassal(ut, SZERKESZTETT_ALAP as u16)?;
    let bazis = forgat(
        kicsinyit(kep, SZERKESZTETT_ALAP, SZERKESZTETT_ALAP),
        tajolas,
    );
    let arany = bazis_arany(ut, &bazis);
    let Some(szerkesztett) = szerkeszt(bazis, arany) else {
        return betolt_vagy_keszit(ut, meret, mtime_ns, gyorstar, cache_hiba);
    };
    let kicsi = kicsinyit(szerkesztett, MERET, MERET);
    if let Err(hiba) = ment(&cel, &kicsi) {
        cache_hiba(&format!("gyorstar-iras sikertelen: {hiba}"));
    }
    Ok(kicsi.into())
}

/// A bázis és a teljes felbontású kép hosszabbik oldalának aránya, legfeljebb 1 (PicasaPy
/// `_bazis_arany`): a képpontban megadott keretvastagságok ezzel kicsinyülnek.
fn bazis_arany(ut: &Path, bazis: &RgbImage) -> f64 {
    let hosszabb = bazis.width().max(bazis.height());
    let teljes = ImageReader::open(ut)
        .ok()
        .and_then(|olvaso| olvaso.with_guessed_format().ok())
        .and_then(|olvaso| olvaso.into_dimensions().ok())
        .map_or(hosszabb, |(szel, mag)| szel.max(mag));
    (f64::from(hosszabb) / f64::from(teljes.max(1))).min(1.0)
}

/// Ideiglenes fájlba ír, majd átnevez, hogy más szál ne lásson félkész képet.
fn ment(cel: &Path, kep: &RgbImage) -> Result<(), String> {
    static SORSZAM: AtomicUsize = AtomicUsize::new(0);
    let mappa = cel.parent().ok_or("nincs szulomappa")?;
    std::fs::create_dir_all(mappa).map_err(|e| e.to_string())?;
    let mut puffer = Vec::new();
    JpegEncoder::new_with_quality(&mut puffer, MINOSEG)
        .encode_image(kep)
        .map_err(|e| e.to_string())?;
    let ideiglenes = cel.with_extension(format!("{}.tmp", SORSZAM.fetch_add(1, Ordering::Relaxed)));
    std::fs::write(&ideiglenes, puffer).map_err(|e| e.to_string())?;
    std::fs::rename(&ideiglenes, cel).map_err(|e| e.to_string())
}

#[cfg(test)]
#[path = "belyegkep_lanc_tesztek.rs"]
mod lanc_tesztek;

#[cfg(test)]
mod tesztek {
    use super::*;

    type BelyegEredmeny = ((u32, u32), usize, bool);

    #[cfg(unix)]
    fn irasvedett_konyvtar(ut: &Path, irasvedett: bool) -> Result<(), String> {
        use std::os::unix::fs::PermissionsExt;

        let jog = if irasvedett { 0o555 } else { 0o755 };
        std::fs::set_permissions(ut, std::fs::Permissions::from_mode(jog))
            .map_err(|e| e.to_string())
    }

    #[cfg(not(unix))]
    fn irasvedett_konyvtar(_ut: &Path, _irasvedett: bool) -> Result<(), String> {
        Ok(())
    }

    #[test]
    fn a_kicsinyites_megtartja_az_aranyt_es_nem_nagyit() -> Result<(), String> {
        let nagy = kicsinyit(RgbImage::new(400, 300), 144, 144);
        assert_eq!(nagy.dimensions(), (144, 108));
        let kicsi = kicsinyit(RgbImage::new(20, 10), 144, 144);
        assert_eq!(kicsi.dimensions(), (20, 10));
        Ok(())
    }

    /// 2x2-es egyszínű képek: sárga TIFF, zöld BMP, kék GIF és lila WebP.
    const TOVABBI_FORMATUMOK: [(&str, &str); 4] = [
        (
            "minta.tif",
            "49492a00080000000a0000010400010000000200000001010400010000000200000002010300030000008600000003010300010000000100000006010300010000000200000011010400010000008c00000015010300010000000300000016010400010000000200000017010400010000000c0000001c010300010000000100000000000000080008000800ffff00ffff00ffff00ffff00",
        ),
        (
            "minta.bmp",
            "424d460000000000000036000000280000000200000002000000010018000000000010000000c40e0000c40e0000000000000000000000ff0000ff00000000ff0000ff000000",
        ),
        (
            "minta.gif",
            "474946383761020002008100000000ff0000000000000000002c0000000002000200000806000108041010003b",
        ),
        (
            "minta.webp",
            "524946461c000000574542505650384c100000002f01400000071005ec7fff0311d1ff00",
        ),
    ];

    #[test]
    fn a_tovabbi_formatumokbol_is_keszul_belyegkep() -> Result<(), String> {
        let gy = Path::new(env!("CARGO_MANIFEST_DIR"))
            .ancestors()
            .nth(2)
            .ok_or_else(|| "nem talalhato a munkafa gyokere".to_string())?
            .join(".tmp")
            .join(format!("pr-444-belyeg-{}", std::process::id()));
        std::fs::create_dir_all(&gy).map_err(|e| e.to_string())?;
        let eredmenyek: Vec<_> = TOVABBI_FORMATUMOK
            .iter()
            .map(|(nev, hex)| {
                let bajtok = (0..hex.len())
                    .step_by(2)
                    .filter_map(|i| u8::from_str_radix(hex.get(i..i + 2)?, 16).ok())
                    .collect::<Vec<_>>();
                let ut = gy.join(nev);
                let meret = std::fs::write(&ut, bajtok)
                    .map_err(|e| e.to_string())
                    .and_then(|()| betolt_vagy_keszit(&ut, 1, 1, &gy.join("gyorstar"), |_| {}))
                    .map(|kep| (kep.szel, kep.mag));
                (*nev, meret)
            })
            .collect();
        let _ = std::fs::remove_dir_all(&gy);
        for (nev, meret) in eredmenyek {
            assert_eq!(meret, Ok((2, 2)), "{nev}");
        }
        Ok(())
    }

    #[test]
    fn a_belyegkep_a_gyorstarba_kerul() -> Result<(), String> {
        let munkafa = Path::new(env!("CARGO_MANIFEST_DIR"))
            .ancestors()
            .nth(2)
            .ok_or_else(|| "nem talalhato a munkafa gyokere".to_string())?;
        let gy = munkafa
            .join(".tmp")
            .join(format!("picarust-belyeg-{}", std::process::id()));
        if gy.exists() {
            std::fs::remove_dir_all(&gy).map_err(|e| e.to_string())?;
        }
        let keptar = gy.join("keptar");
        let gyorstar = gy.join("felhasznaloi-adat");
        std::fs::create_dir_all(&keptar).map_err(|e| e.to_string())?;
        std::fs::create_dir_all(&gyorstar).map_err(|e| e.to_string())?;
        let mut fotok = Vec::new();
        for nev in ["a.jpg", "b.png"] {
            let ut = keptar.join(nev);
            RgbImage::new(1600, 1200)
                .save(&ut)
                .map_err(|e| e.to_string())?;
            fotok.push(ut);
        }
        irasvedett_konyvtar(&keptar, true)?;
        let eredmenyek = (|| -> Result<Vec<BelyegEredmeny>, String> {
            let mut eredmenyek = Vec::new();
            for ut in &fotok {
                let elso = betolt_vagy_keszit(ut, 1, 1, &gyorstar, |_| {})?;
                let gyorsitotarban = gyorstar_ut(&gyorstar, ut, 1, 1).is_file();
                let masodik = betolt_vagy_keszit(ut, 1, 1, &gyorstar, |_| {})?;
                eredmenyek.push(((elso.szel, elso.mag), masodik.rgb.len(), gyorsitotarban));
            }
            Ok(eredmenyek)
        })();
        let visszaallitas = irasvedett_konyvtar(&keptar, false);
        let eredmenyek = eredmenyek?;
        visszaallitas?;
        for ((meret, rgb_hossz, gyorsitotarban), nev) in eredmenyek.iter().zip(["a.jpg", "b.png"]) {
            assert_eq!(*meret, (144, 108), "{nev}");
            assert_eq!(*rgb_hossz, 144 * 108 * 3);
            assert!(*gyorsitotarban);
        }
        let keptar_fajlok = std::fs::read_dir(&keptar)
            .map_err(|e| e.to_string())?
            .map(|f| f.map_err(|e| e.to_string()))
            .collect::<Result<Vec<_>, _>>()?;
        assert_eq!(keptar_fajlok.len(), 2);
        let _ = std::fs::remove_dir_all(&gy);
        Ok(())
    }
}
