//! Dekódolás, kicsinyítés és a bélyegképek lemezes gyorstára.

use std::collections::hash_map::DefaultHasher;
use std::fs::File;
use std::hash::{Hash, Hasher};
use std::io::{BufRead, BufReader, Cursor, Seek};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicUsize, Ordering};

use crate::lanczos4::belyegre_kicsinyit;
use image::codecs::jpeg::JpegEncoder;
use image::metadata::Orientation;
use image::{DynamicImage, ImageDecoder, ImageReader, ImageResult, Limits, RgbImage};

static IDEIGLENES_SORSZAM: AtomicUsize = AtomicUsize::new(0);

pub const MERET: u32 = 144;
const MINOSEG: u8 = 85;
/// Ennyiszer nagyobb a dekódolt kép a célnál, hogy legyen miből kicsinyíteni (PicasaPy).
const DEKOD_TARTALEK: u32 = 2;
/// A bélyegkép tartalmának változata a gyorstár kulcsában (2: EXIF-tájolás szerinti forgatás,
/// #399; 3: a Picasa magja útján kicsinyít, #1109): a régi bejegyzés nem kerülhet elő.
const BELYEG_VALTOZAT: u8 = 3;
/// A szerkesztett bélyegkép bázisának hosszabbik oldala, itt fut a lánc (PicasaPy `_EDIT_BASE_MIN`).
pub const SZERKESZTETT_ALAP: u32 = 1536;
/// A szerkesztett bélyegképek változata a kulcsban (PicasaPy `_EDIT_CACHE_VERSION`).
const SZERKESZTETT_VALTOZAT: u8 = 2;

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
    dekodol_tajolassal(ut, legalabb, None).map(|(kep, _)| kep)
}

/// Dekódolás az EXIF-tájolás alkalmazásával, ahogy a bélyegképnél.
pub fn dekodol_tajolva(ut: &Path, legalabb: u16) -> Result<RgbImage, String> {
    let (kep, tajolas) = dekodol_tajolassal(ut, legalabb, None)?;
    Ok(forgat(kep, tajolas))
}

/// A még forgatatlan képpontok és a fájl EXIF-tájolása.
type KepEredmeny = Result<(RgbImage, Orientation), String>;

fn dekodol_tajolassal(ut: &Path, legalabb: u16, dekoder: Option<&Path>) -> KepEredmeny {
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
    if crate::dhash::nyers_fajl(ut) {
        if let Ok(bajtok) = std::fs::read(ut) {
            if let Some(eredmeny) = crate::keresoraszter::beagyazott_elonezet_tajolva(&bajtok) {
                return Ok(eredmeny);
            }
        }
    }
    if video_fajl(ut) {
        return video_kocka(ut, legalabb, dekoder);
    }
    teljes_meretben(ut).map_err(|e| format!("{}: {e}", ut.display()))
}

fn video_fajl(ut: &Path) -> bool {
    const VIDEOK: [&str; 24] = [
        "3g2", "3gp", "asf", "avi", "divx", "m2t", "m2ts", "m2v", "m4v", "mkv", "mmv", "mod",
        "mov", "mp4", "mpeg", "mpg", "mts", "ogg", "ogv", "tod", "tp", "ts", "ty", "wmv",
    ];
    ut.extension()
        .and_then(|k| k.to_str())
        .is_some_and(|k| VIDEOK.iter().any(|v| k.eq_ignore_ascii_case(v)))
}

/// Az első videókocka kinyerése: előbb `ffmpeg`, Windowson annak hiányában vagy hibájánál
/// a rendszer saját Shell-bélyegkép-dekódolója (`IShellItemImageFactory`, #777).
fn video_kocka(ut: &Path, legalabb: u16, dekoder: Option<&Path>) -> KepEredmeny {
    // A PicasaPy határa az egész dekódolás öt másodperc, nem külön ágakra:
    // a tartalék csak a maradék időt kapja.
    let hatar = std::time::Instant::now() + VIDEO_IDOHATAR;
    match ffmpeg_video_kocka(ut, dekoder, hatar) {
        Ok(eredmeny) => Ok(eredmeny),
        #[cfg(windows)]
        Err(_) => windows_video_kocka(ut, legalabb, hatar),
        #[cfg(not(windows))]
        Err(hiba) => {
            let _ = legalabb;
            Err(hiba)
        }
    }
}

/// Beragadt videó dekódoló nem állíthatja meg a rácsot.
/// A PicasaPy határa öt másodperc, az `ffmpeg` ága is annyi.
pub const VIDEO_IDOHATAR: std::time::Duration = std::time::Duration::from_secs(5);

fn varj_folyamat(
    gyerek: &mut std::process::Child,
    hatar: std::time::Instant,
    ut: &Path,
    eszkoz: &str,
) -> Result<std::process::ExitStatus, String> {
    loop {
        match gyerek.try_wait() {
            Ok(Some(s)) => return Ok(s),
            Ok(None) if std::time::Instant::now() < hatar => {
                std::thread::sleep(std::time::Duration::from_millis(20));
            }
            Ok(None) | Err(_) => {
                let _ = gyerek.kill();
                let _ = gyerek.wait();
                return Err(format!("{}: {eszkoz} időtúllépés", ut.display()));
            }
        }
    }
}

/// Az első videókocka kinyerése az `ffmpeg` paranccsal (ahogy a PicasaPy-ban).
fn ffmpeg_video_kocka(ut: &Path, dekoder: Option<&Path>, hatar: std::time::Instant) -> KepEredmeny {
    let mut parancs = std::process::Command::new(dekoder.unwrap_or(Path::new("ffmpeg")));
    parancs
        .args(["-v", "error", "-nostdin", "-i"])
        .arg(ut)
        .args(["-frames:v", "1", "-f", "image2pipe", "-vcodec", "png", "-"])
        .stdin(std::process::Stdio::null())
        .stdout(std::process::Stdio::piped())
        .stderr(std::process::Stdio::null());
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        parancs.creation_flags(0x0800_0000);
    }
    let mut gyerek = parancs
        .spawn()
        .map_err(|e| format!("{}: {e}", ut.display()))?;
    let kimenet = gyerek
        .stdout
        .take()
        .ok_or_else(|| format!("{}: nincs ffmpeg kimenet", ut.display()))?;
    let olvaso = std::thread::spawn(move || -> Vec<u8> {
        use std::io::Read;
        let mut buf = Vec::new();
        let mut csatorna = kimenet;
        let _ = csatorna.read_to_end(&mut buf);
        buf
    });
    let statusz = match varj_folyamat(&mut gyerek, hatar, ut, "ffmpeg") {
        Ok(s) => s,
        Err(hiba) => {
            let _ = olvaso.join();
            return Err(hiba);
        }
    };
    let bajtok = olvaso.join().unwrap_or_default();
    if !statusz.success() || bajtok.is_empty() {
        return Err(format!("{}: nem dekódolható videó", ut.display()));
    }
    let kep = image::load_from_memory_with_format(&bajtok, image::ImageFormat::Png)
        .map_err(|e| format!("{}: {e}", ut.display()))?
        .to_rgb8();
    Ok((kep, Orientation::NoTransforms))
}

#[cfg(any(windows, test))]
fn windows_video_parancs(oldal: u32) -> String {
    format!(
        "$ErrorActionPreference='Stop'; try {{ Add-Type -AssemblyName System.Drawing; Add-Type -ReferencedAssemblies System.Drawing -TypeDefinition ' using System; using System.Drawing; using System.Drawing.Imaging; \
         using System.Runtime.InteropServices; [StructLayout(LayoutKind.Sequential)] public struct PicaVideoSize {{ public int cx; public int cy; }} [ComImport] [Guid(\"bcc18b79-ba16-442f-80c4-8a59c30c463b\")] [InterfaceType(ComInterfaceType.InterfaceIsIUnknown)] \
         public interface IPicaShellItemImageFactory {{ [PreserveSig] int GetImage(PicaVideoSize size, int flags, out IntPtr phbm); }} public static class PicaVideoKocka {{ [DllImport(\"shell32.dll\", CharSet = CharSet.Unicode)] \
         public static extern int SHCreateItemFromParsingName(string pszPath, IntPtr pbc, ref Guid riid, out IPicaShellItemImageFactory ppv); [DllImport(\"gdi32.dll\")] public static extern bool DeleteObject(IntPtr hObject); \
         public static int Ment(string forras, string cel, int oldal) {{ Guid iid = new Guid(\"bcc18b79-ba16-442f-80c4-8a59c30c463b\"); \
         IPicaShellItemImageFactory gyar = null; int hr = SHCreateItemFromParsingName(forras, IntPtr.Zero, ref iid, out gyar); \
         if (hr != 0 || gyar == null) {{ return hr != 0 ? hr : 1; }} IntPtr hbm = IntPtr.Zero; \
         try {{ PicaVideoSize meret = new PicaVideoSize(); meret.cx = oldal; meret.cy = oldal; \
         hr = gyar.GetImage(meret, 0x08, out hbm); if (hr != 0 || hbm == IntPtr.Zero) {{ return hr != 0 ? hr : 2; }} \
         using (Bitmap kep = Image.FromHbitmap(hbm)) {{ kep.Save(cel, ImageFormat.Png); }} \
         return 0; \
         }} finally {{ if (hbm != IntPtr.Zero) {{ DeleteObject(hbm); }} Marshal.ReleaseComObject(gyar); }} }} }}'; \
         $kod = [PicaVideoKocka]::Ment($env:PICARUST_VIDEO_FORRAS, $env:PICARUST_VIDEO_CEL, {oldal}); \
         if ($kod -ne 0) {{ exit 1 }} \
         }} catch {{ [Console]::Error.WriteLine($_); exit 2 }}"
    )
}

#[cfg(windows)]
fn powershell_ut() -> PathBuf {
    std::env::var_os("SystemRoot")
        .map_or_else(|| PathBuf::from(r"C:\Windows"), PathBuf::from)
        .join("System32")
        .join("WindowsPowerShell")
        .join("v1.0")
        .join("powershell.exe")
}

#[cfg(windows)]
struct IdeiglenesKep(PathBuf);

#[cfg(windows)]
impl Drop for IdeiglenesKep {
    fn drop(&mut self) {
        let _ = std::fs::remove_file(&self.0);
    }
}

/// Windowson `ffmpeg` nélkül a Shell `IShellItemImageFactory::GetImage` (`SIIGBF_THUMBNAILONLY`)
/// adja a videó képkockáját a telepített Windows-dekódolókkal (#777).
#[cfg(windows)]
fn windows_video_kocka(ut: &Path, legalabb: u16, hatar: std::time::Instant) -> KepEredmeny {
    use std::os::windows::process::CommandExt;

    let abszolut = std::path::absolute(ut).unwrap_or_else(|_| ut.to_path_buf());
    let cel = IdeiglenesKep(std::env::temp_dir().join(format!(
        "picarust-vk-{}-{}.png",
        std::process::id(),
        IDEIGLENES_SORSZAM.fetch_add(1, Ordering::Relaxed)
    )));
    let oldal = u32::from(legalabb).clamp(256, 800);
    let mut parancs = std::process::Command::new(powershell_ut());
    parancs
        .args([
            "-NoProfile",
            "-NonInteractive",
            "-STA",
            "-Command",
            &windows_video_parancs(oldal),
        ])
        .env("PICARUST_VIDEO_FORRAS", &abszolut)
        .env("PICARUST_VIDEO_CEL", &cel.0)
        .stdin(std::process::Stdio::null())
        .stdout(std::process::Stdio::null())
        .stderr(std::process::Stdio::null())
        .creation_flags(0x0800_0000);
    let mut gyerek = parancs
        .spawn()
        .map_err(|e| format!("{}: {e}", ut.display()))?;
    let statusz = varj_folyamat(&mut gyerek, hatar, ut, "powershell")?;
    if !statusz.success() {
        return Err(format!("{}: nem dekódolható videó", ut.display()));
    }
    let bajtok = std::fs::read(&cel.0).map_err(|e| format!("{}: {e}", ut.display()))?;
    let kep = image::load_from_memory_with_format(&bajtok, image::ImageFormat::Png)
        .map_err(|e| format!("{}: {e}", ut.display()))?
        .to_rgb8();
    Ok((kep, Orientation::NoTransforms))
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

/// Arányosan befér a dobozba, nagyítás nincs; a bélyegkép a [`belyegre_kicsinyit`] magján készül.
pub fn kicsinyit(kep: RgbImage, szel: u32, mag: u32) -> RgbImage {
    if kep.width() <= szel && kep.height() <= mag {
        return kep;
    }
    let kep = DynamicImage::ImageRgb8(kep);
    kep.thumbnail(szel, mag).into_rgb8()
}

fn kicsi_belyeg_rgb(ut: &Path, dekoder: Option<&Path>) -> Result<RgbImage, String> {
    let (kep, tajolas) = dekodol_tajolassal(ut, (MERET * DEKOD_TARTALEK) as u16, dekoder)?;
    Ok(forgat(belyegre_kicsinyit(kep, MERET), tajolas))
}

/// Mint a kicsi bélyegkép, de a megadott hosszabbik oldallal (#1027 szintjei).
pub(crate) fn belyeg_rgb_merettel(ut: &Path, meret: u32) -> Result<RgbImage, String> {
    let (kep, tajolas) = dekodol_tajolassal(ut, (meret * DEKOD_TARTALEK) as u16, None)?;
    // a forgatás a már kicsi képen olcsó, a négyzetes dobozba illesztés méretét nem változtatja
    Ok(forgat(belyegre_kicsinyit(kep, meret), tajolas))
}

/// A kép EXIF szerint tájolt, legfeljebb [`MERET`] oldalméretű bélyegképe lemez-gyorstár nélkül.
pub fn tajolt_belyegkep(ut: &Path) -> Result<Pixelek, String> {
    Ok(kicsi_belyeg_rgb(ut, None)?.into())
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
    betolt_vagy_keszit_dekoderrel(ut, meret, mtime_ns, gyorstar, None, cache_hiba)
}

/// Mint a [`betolt_vagy_keszit`], cserélhető videó dekóder-paranccsal (próba).
pub fn betolt_vagy_keszit_dekoderrel(
    ut: &Path,
    meret: u64,
    mtime_ns: i128,
    gyorstar: &Path,
    dekoder: Option<&Path>,
    cache_hiba: impl FnOnce(&str),
) -> Result<Pixelek, String> {
    let cel = gyorstar_ut(gyorstar, ut, meret, mtime_ns);
    if let Ok(kep) = image::open(&cel) {
        return Ok(kep.into_rgb8().into());
    }
    let kicsi = kicsi_belyeg_rgb(ut, dekoder)?;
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
    let (kep, tajolas) = dekodol_tajolassal(ut, SZERKESZTETT_ALAP as u16, None)?;
    let bazis = forgat(
        kicsinyit(kep, SZERKESZTETT_ALAP, SZERKESZTETT_ALAP),
        tajolas,
    );
    let arany = bazis_arany(ut, &bazis);
    let Some(szerkesztett) = szerkeszt(bazis, arany) else {
        return betolt_vagy_keszit(ut, meret, mtime_ns, gyorstar, cache_hiba);
    };
    let kicsi = belyegre_kicsinyit(szerkesztett, MERET);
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
pub(crate) fn ment(cel: &Path, kep: &RgbImage) -> Result<(), String> {
    let mappa = cel.parent().ok_or("nincs szulomappa")?;
    std::fs::create_dir_all(mappa).map_err(|e| e.to_string())?;
    let mut puffer = Vec::new();
    JpegEncoder::new_with_quality(&mut puffer, MINOSEG)
        .encode_image(kep)
        .map_err(|e| e.to_string())?;
    let ideiglenes = cel.with_extension(format!(
        "{}.tmp",
        IDEIGLENES_SORSZAM.fetch_add(1, Ordering::Relaxed)
    ));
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

    fn jpeg_exif_rotate90(szel: u32, mag: u32, szin: [u8; 3]) -> Result<Vec<u8>, String> {
        let kep = RgbImage::from_pixel(szel, mag, image::Rgb(szin));
        let mut kodolt = Vec::new();
        image::DynamicImage::ImageRgb8(kep)
            .write_to(
                &mut std::io::Cursor::new(&mut kodolt),
                image::ImageFormat::Jpeg,
            )
            .map_err(|e| e.to_string())?;
        // APP1 Exif fejlec Orientation=6 (Rotate90) ertekkel az SOI utan.
        let app1: [u8; 36] = [
            0xff, 0xe1, 0x00, 0x22, b'E', b'x', b'i', b'f', 0x00, 0x00, // Exif\0\0
            b'I', b'I', 0x2a, 0x00, 0x08, 0x00, 0x00, 0x00, // TIFF LE + IFD0@8
            0x01, 0x00, // 1 bejegyzes
            0x12, 0x01, 0x03, 0x00, 0x01, 0x00, 0x00, 0x00, 0x06, 0x00, 0x00,
            0x00, // Orientation=6
            0x00, 0x00, 0x00, 0x00, // kovetkezo IFD = 0
        ];
        let mut kimenet = Vec::with_capacity(kodolt.len() + app1.len());
        kimenet.extend_from_slice(&kodolt[..2]);
        kimenet.extend_from_slice(&app1);
        kimenet.extend_from_slice(&kodolt[2..]);
        Ok(kimenet)
    }

    #[test]
    fn beagyazott_elonezetes_raw_belyegkepet_ad_777() -> Result<(), String> {
        let gy = std::env::temp_dir().join(format!("pr-thumbs-raw-preview-{}", std::process::id()));
        if gy.exists() {
            std::fs::remove_dir_all(&gy).map_err(|e| e.to_string())?;
        }
        std::fs::create_dir_all(&gy).map_err(|e| e.to_string())?;
        let jpeg = jpeg_exif_rotate90(240, 180, [215, 45, 35])?;
        let mut tarolo = b"CR2-ELONEZET-TAROLO".to_vec();
        tarolo.extend_from_slice(&jpeg);

        let raw = gy.join("minta.cr2");
        let serult_jpg = gy.join("serult.jpg");
        std::fs::write(&raw, &tarolo).map_err(|e| e.to_string())?;
        std::fs::write(&serult_jpg, &tarolo).map_err(|e| e.to_string())?;

        let kapott = dekodol_tajolva(&raw, 144)?;
        assert_eq!(kapott.dimensions(), (180, 240));
        let p = kapott.get_pixel(90, 120).0;
        assert!(p[0] > 180 && p[1] < 70 && p[2] < 70, "váratlan szín: {p:?}");
        assert!(
            dekodol_tajolva(&serult_jpg, 144).is_err(),
            "a sérült JPEG nem nyitható meg nyers előnézetként"
        );
        let _ = std::fs::remove_dir_all(&gy);
        Ok(())
    }

    /// `ffmpeg` nélkül (a GitHub futtatóin nincs) a videó hibát ad, vele az első képkockát.
    #[test]
    fn a_valodi_videobol_az_elso_kockat_dekodolja_777() -> Result<(), String> {
        let gy = std::env::temp_dir().join(format!("pr-thumbs-video-{}", std::process::id()));
        if gy.exists() {
            std::fs::remove_dir_all(&gy).map_err(|e| e.to_string())?;
        }
        std::fs::create_dir_all(&gy).map_err(|e| e.to_string())?;
        let kocka = gy.join("forras.png");
        RgbImage::from_pixel(240, 180, image::Rgb([220, 40, 35]))
            .save(&kocka)
            .map_err(|e| e.to_string())?;
        let video = gy.join("minta.mp4");
        let statusz = std::process::Command::new("ffmpeg")
            .args(["-v", "error", "-y", "-loop", "1", "-i"])
            .arg(&kocka)
            .args(["-t", "0.2", "-pix_fmt", "yuv420p"])
            .arg(&video)
            .status();
        match statusz {
            Ok(statusz) => {
                assert!(statusz.success(), "az ffmpeg tesztvideó készítése elbukott");
                let kapott = dekodol_tajolva(&video, 144)?;
                assert_eq!(kapott.dimensions(), (240, 180));
                let p = kapott.get_pixel(120, 90).0;
                assert!(
                    p[0] > 180 && p[1] < 70 && p[2] < 70,
                    "váratlan videószín: {p:?}"
                );
            }
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => {
                std::fs::write(&video, b"nincs dekoder").map_err(|e| e.to_string())?;
                assert!(dekodol_tajolva(&video, 144).is_err());
            }
            Err(e) => return Err(format!("ffmpeg indítási hiba: {e}")),
        }

        let hibas = gy.join("hibas.mp4");
        std::fs::write(&hibas, b"nem video").map_err(|e| e.to_string())?;
        assert!(dekodol_tajolva(&hibas, 144).is_err());

        let _ = std::fs::remove_dir_all(&gy);
        Ok(())
    }

    #[test]
    fn a_windows_video_parancs_helykitolto_nelkuli_shell_belyeget_ker_777() {
        let parancs = windows_video_parancs(256);
        assert!(parancs.contains("Add-Type -AssemblyName System.Drawing"));
        assert!(parancs.contains("SHCreateItemFromParsingName"));
        assert!(parancs.contains("0x08"));
        assert!(parancs.contains("$env:PICARUST_VIDEO_FORRAS"));
        assert!(parancs.contains("$env:PICARUST_VIDEO_CEL"));
        assert!(parancs.contains("DeleteObject"));
        assert!(parancs.contains("Marshal.ReleaseComObject"));
        assert!(parancs.contains(", 256)"));
    }

    #[cfg(windows)]
    #[test]
    fn windowson_a_shell_dekoder_lefut_es_a_hibas_videot_elutasitja_777() -> Result<(), String> {
        let gy = std::env::temp_dir().join(format!("pr-thumbs-win-shell-{}", std::process::id()));
        if gy.exists() {
            std::fs::remove_dir_all(&gy).map_err(|e| e.to_string())?;
        }
        std::fs::create_dir_all(&gy).map_err(|e| e.to_string())?;
        let kep = gy.join("minta.png");
        RgbImage::from_pixel(240, 180, image::Rgb([220, 40, 35]))
            .save(&kep)
            .map_err(|e| e.to_string())?;
        let (kapott, _) =
            windows_video_kocka(&kep, 144, std::time::Instant::now() + VIDEO_IDOHATAR)?;
        let p = kapott.get_pixel(kapott.width() / 2, kapott.height() / 2).0;
        assert!(p[0] > 180 && p[2] < 70, "váratlan szín: {p:?}");

        let hibas = gy.join("hibas.mp4");
        std::fs::write(&hibas, b"nem video").map_err(|e| e.to_string())?;
        assert!(
            windows_video_kocka(&hibas, 144, std::time::Instant::now() + VIDEO_IDOHATAR).is_err()
        );

        let _ = std::fs::remove_dir_all(&gy);
        Ok(())
    }

    /// A beragadt videó dekódoló az határnál megáll, és nem tartja fel a
    /// következő bélyegképet sem.
    #[cfg(unix)]
    #[test]
    fn a_beragadt_video_dekodolo_az_idohatarnal_megall() -> Result<(), String> {
        assert!(VIDEO_IDOHATAR > std::time::Duration::ZERO);
        assert!(VIDEO_IDOHATAR <= std::time::Duration::from_secs(5));

        let mut gyerek = std::process::Command::new("sleep")
            .arg("3")
            .spawn()
            .map_err(|hiba| hiba.to_string())?;
        let kezdete = std::time::Instant::now();
        let eredmeny = varj_folyamat(
            &mut gyerek,
            std::time::Instant::now() + std::time::Duration::from_millis(150),
            Path::new("beragadt.mp4"),
            "ffmpeg",
        );

        assert!(eredmeny.is_err(), "a beragadt dekódoló nem állt meg");
        assert!(
            kezdete.elapsed() < std::time::Duration::from_secs(2),
            "a határ után is tovább várt"
        );

        // A következő bélyegkép is elkészül a beragadt dekódoló után: a
        // sor nem ragad be, a következő kép dekódolása végigmegy.
        let gy = std::env::temp_dir().join(format!("pr-thumbs-beragadt-{}", std::process::id()));
        if gy.exists() {
            std::fs::remove_dir_all(&gy).map_err(|hiba| hiba.to_string())?;
        }
        std::fs::create_dir_all(&gy).map_err(|hiba| hiba.to_string())?;
        let kovetkezo = gy.join("kovetkezo.png");
        RgbImage::from_pixel(160, 80, image::Rgb([40, 90, 220]))
            .save(&kovetkezo)
            .map_err(|hiba| hiba.to_string())?;
        // Előbb hibás videó, utána fotó: a videó hibája után is elkészül a következő bélyegkép.
        let sor_kezdete = std::time::Instant::now();
        let hibas = gy.join("hibas.mp4");
        std::fs::write(&hibas, b"nem video").map_err(|e| e.to_string())?;
        assert!(
            dekodol_tajolva(&hibas, 144).is_err(),
            "a hibás videó átment"
        );
        let kapott = dekodol_tajolva(&kovetkezo, 144)?;
        assert_eq!(kapott.dimensions(), (160, 80));
        assert!(
            sor_kezdete.elapsed() < std::time::Duration::from_secs(20),
            "a következő bélyegkép túl sokáig várt"
        );
        let _ = std::fs::remove_dir_all(&gy);
        Ok(())
    }
}
