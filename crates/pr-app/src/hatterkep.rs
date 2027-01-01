//! A kijelölt kép asztali háttérképként (#930), a PicasaPy mérése szerint: a szerkesztett
//! kép BMP másolata a Képek/Picasa/Hátterek mappába kerül, középre illesztve, felirat nélkül.
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::sync::Mutex;
use std::time::Duration;
pub const HATTER_FAJL: &str = "picasabackground.bmp"; // a mért fájlnév
/// A beállító parancsok időkorlátja, a PicasaPy `timeout=15` értéke.
const HIVAS_KORLAT: Duration = Duration::from_secs(15);
static ELOZO_SWAYBG: Mutex<Option<Child>> = Mutex::new(None); // a saját előző példány
/// A Hátterek mappa: előbb a nyelv szerinti név, ha létezik, utána a másik.
pub fn hatterek_mappa(kepek_mappa: &Path, magyar: bool) -> PathBuf {
    hatterek_mappa_szomszed(&kepek_mappa.join("Picasa"), magyar)
}
/// A Hátterek mappa a kollázs célmappájának szomszédja, ahogy a PicasaPy.
pub fn hatterek_mappa_szomszed(szulo: &Path, magyar: bool) -> PathBuf {
    let picasa = szulo.to_path_buf();
    let nevek = if magyar {
        ["Hátterek", "Backgrounds"]
    } else {
        ["Backgrounds", "Hátterek"]
    };
    for nev in nevek {
        let jelolt = picasa.join(nev);
        if jelolt.is_dir() {
            return jelolt;
        }
    }
    picasa.join(nevek[0])
}
pub fn bmp_bajtok(kep: &image::RgbImage) -> Vec<u8> {
    let (szel, mag) = kep.dimensions();
    let sor_hossz = (szel as usize * 3).div_ceil(4) * 4;
    let kep_meret = sor_hossz * mag as usize;
    let mut bajtok = Vec::with_capacity(54 + kep_meret);
    bajtok.extend_from_slice(b"BM");
    for ertek in [(54 + kep_meret) as u32, 0, 54, 40, szel, mag] {
        bajtok.extend_from_slice(&ertek.to_le_bytes());
    }
    bajtok.extend_from_slice(&1u16.to_le_bytes());
    bajtok.extend_from_slice(&24u16.to_le_bytes());
    bajtok.extend_from_slice(&0u32.to_le_bytes());
    bajtok.extend_from_slice(&(kep_meret as u32).to_le_bytes());
    bajtok.extend_from_slice(&[0; 16]);
    let kitoltes = sor_hossz - szel as usize * 3;
    for y in (0..mag).rev() {
        for x in 0..szel {
            let [r, g, b] = kep.get_pixel(x, y).0;
            bajtok.extend_from_slice(&[b, g, r]);
        }
        bajtok.resize(bajtok.len() + kitoltes, 0);
    }
    bajtok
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
/// A szerkesztett kép BMP másolata, felirat nélkül, ideiglenes fájlon át.
pub fn hatterkep_irasa(forras: &Path, mappa: &Path) -> Result<PathBuf, String> {
    if video_fajl(forras) {
        return Err(format!("a kép nem olvasható: {}", forras.display()));
    }
    let mut szerkesztes = crate::exportalas::szerkesztes(forras)
        .map_err(|_| format!("a kép nem olvasható: {}", forras.display()))?;
    szerkesztes.feliratok.clear();
    let mut szemcsek = 0usize;
    let (kep, _) = crate::exportalas::renderelt(forras, &szerkesztes, &mut szemcsek)
        .map_err(|_| format!("a kép nem olvasható: {}", forras.display()))?;
    std::fs::create_dir_all(mappa)
        .map_err(|hiba| format!("a Hátterek mappa nem hozható létre: {hiba}"))?;
    let cel = mappa.join(HATTER_FAJL);
    let ideiglenes = mappa.join(format!(".{HATTER_FAJL}.ideiglenes"));
    let iras = std::fs::write(&ideiglenes, bmp_bajtok(&kep))
        .and_then(|()| std::fs::rename(&ideiglenes, &cel));
    if let Err(hiba) = iras {
        let _ = std::fs::remove_file(&ideiglenes);
        return Err(format!("a háttérkép kiírása nem sikerült: {hiba}"));
    }
    Ok(cel)
}
pub struct Eszkoz {
    pub nev: &'static str,
    pub parancsok: Vec<Vec<String>>,
}
fn eszkoz(nev: &'static str, sablonok: &[&str], ut: &str) -> Eszkoz {
    let parancsok = sablonok
        .iter()
        .map(|s| {
            s.split_whitespace()
                .map(|r| r.replace("{ut}", ut))
                .collect()
        })
        .collect();
    Eszkoz { nev, parancsok }
}
fn asztali_azonosito_van(kornyezet: &str, azonositok: &[&str]) -> bool {
    kornyezet
        .to_lowercase()
        .split([':', ';', ',', ' '])
        .filter(|e| !e.is_empty())
        .any(|elem| {
            azonositok
                .iter()
                .any(|a| elem == *a || elem.starts_with(&format!("{a}-")))
        })
}
/// A Linux beállító lánc a PicasaPy sorrendjében, minden ág középre illeszt.
pub fn linux_lanc(asztal: &str, bmp: &Path) -> Vec<Eszkoz> {
    let ut = bmp.to_string_lossy();
    if asztali_azonosito_van(asztal, &["kde", "plasma"]) {
        return vec![eszkoz(
            "plasma-apply-wallpaperimage",
            &["plasma-apply-wallpaperimage {ut}"],
            &ut,
        )];
    }
    if asztali_azonosito_van(
        asztal,
        &["wlroots", "labwc", "sway", "hyprland", "wayfire", "river"],
    ) {
        return vec![eszkoz("swaybg", &["swaybg -i {ut} -m center"], &ut)];
    }
    let mut lanc = vec![eszkoz(
        "gsettings",
        &[
            "gsettings set org.gnome.desktop.background picture-uri file://{ut}",
            "gsettings set org.gnome.desktop.background picture-uri-dark file://{ut}",
            "gsettings set org.gnome.desktop.background picture-options centered",
        ],
        &ut,
    )];
    if asztali_azonosito_van(asztal, &["lxde", "raspberrypi", "rpd"]) {
        lanc.push(eszkoz(
            "pcmanfm",
            &["pcmanfm --set-wallpaper={ut} --wallpaper-mode=center"],
            &ut,
        ));
    }
    lanc.push(eszkoz(
        "xfconf-query",
        &[
            "xfconf-query -c xfce4-desktop -p /backdrop/screen0/monitor0/workspace0/last-image -s {ut}",
            "xfconf-query -c xfce4-desktop -p /backdrop/screen0/monitor0/workspace0/image-style -s 1",
        ],
        &ut,
    ));
    lanc.push(eszkoz("feh", &["feh --bg-center {ut}"], &ut));
    lanc
}
pub fn lanc_vegrehajtasa(
    lanc: &[Eszkoz],
    letezik: &dyn Fn(&str) -> bool,
    futtat: &dyn Fn(&[String]) -> bool,
) -> Option<&'static str> {
    for eszkoz in lanc {
        if !letezik(eszkoz.nev) {
            continue;
        }
        if eszkoz.parancsok.iter().all(|parancs| futtat(parancs)) {
            return Some(eszkoz.nev);
        }
    }
    None
}
/// A PowerShell szöveg első része: a típus betöltése. A valódi folyamattal
/// futó próba csak ezt futtatja, a háttérkép átírása nélkül.
fn windows_tipus() -> &'static str {
    "Add-Type -TypeDefinition 'using System; using System.Runtime.InteropServices; \
     public class Hatter { [DllImport(\"user32.dll\", CharSet=CharSet.Unicode)] \
     public static extern bool SystemParametersInfoW(uint muvelet, uint parameter, \
     string ertek, uint jelzo); }';"
}
pub fn windows_szoveg() -> String {
    format!(
        "$ErrorActionPreference = 'Stop'; {} \
         $ut = $env:PICARUST_HATTERKEP_UT; \
         $siker = [Hatter]::SystemParametersInfoW(0x0014, 0, $ut, 0); \
         $kulcs = 'HKCU:\\Control Panel\\Desktop'; \
         Set-ItemProperty -Path $kulcs -Name Wallpaper -Value $ut; \
         Set-ItemProperty -Path $kulcs -Name WallpaperStyle -Value '0'; \
         Set-ItemProperty -Path $kulcs -Name TileWallpaper -Value '0'; \
         if (-not $siker) {{ exit 1 }}",
        windows_tipus()
    )
}
/// A PowerShell hívás parancsa adott szöveggel.
fn windows_parancs(szoveg: String) -> [String; 4] {
    [
        "powershell.exe".to_owned(),
        "-NoProfile".to_owned(),
        "-Command".to_owned(),
        szoveg,
    ]
}
fn futtathato(ut: &Path) -> bool {
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        std::fs::metadata(ut)
            .is_ok_and(|adat| adat.is_file() && adat.permissions().mode() & 0o111 != 0)
    }
    #[cfg(not(unix))]
    {
        ut.is_file()
    }
}
fn eszkoz_letezik(nev: &str) -> bool {
    std::env::var_os("PATH")
        .map(|utak| std::env::split_paths(&utak).any(|mappa| futtathato(&mappa.join(nev))))
        .unwrap_or(false)
}
fn parancs_futtatasa_kornyezettel(
    parancs: &[String],
    korlat: Duration,
    kornyezet: Option<(&str, &Path)>,
) -> bool {
    let Some((program, ervek)) = parancs.split_first() else {
        return false;
    };
    let mut indito = Command::new(program);
    indito
        .args(ervek)
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null());
    if let Some((nev, ertek)) = kornyezet {
        indito.env(nev, ertek);
    }
    #[cfg(windows)]
    std::os::windows::process::CommandExt::creation_flags(&mut indito, 0x0800_0000);
    let Ok(mut folyamat) = indito.spawn() else {
        return false;
    };
    let kezdet = std::time::Instant::now();
    loop {
        match folyamat.try_wait() {
            Ok(Some(allapot)) => return allapot.success(),
            Ok(None) if kezdet.elapsed() < korlat => {
                std::thread::sleep(Duration::from_millis(20));
            }
            _ => {
                let _ = folyamat.kill();
                let _ = folyamat.wait();
                return false;
            }
        }
    }
}
/// Új folyamatcsoportban indul; a PicasaPy munkamenetet nyit, itt a fogantyú
/// kell az előző saját példány miatt. Csak futva maradó példány siker.
fn swaybg_inditasa(parancs: &[String]) -> bool {
    swaybg_inditasa_tarba(parancs, &ELOZO_SWAYBG)
}
fn swaybg_inditasa_tarba(parancs: &[String], tar: &Mutex<Option<Child>>) -> bool {
    let Some((program, ervek)) = parancs.split_first() else {
        return false;
    };
    let mut indito = Command::new(program);
    indito
        .args(ervek)
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null());
    #[cfg(unix)]
    std::os::unix::process::CommandExt::process_group(&mut indito, 0);
    let Ok(mut folyamat) = indito.spawn() else {
        return false;
    };
    std::thread::sleep(Duration::from_millis(250));
    if !matches!(folyamat.try_wait(), Ok(None)) {
        return false;
    }
    if let Ok(mut elozo) = tar.lock() {
        if let Some(mut regi) = elozo.replace(folyamat) {
            let _ = regi.kill();
            let _ = regi.wait();
        }
    }
    true
}
/// A rendszer felé menő hívások cserélhető rétege; a próbák naplózó helyettesítőt adnak.
trait Hivo {
    fn letezik(&self, nev: &str) -> bool;
    /// Időkorláttal futtatott parancs; igaz, ha sikerrel ért véget.
    fn futtat(
        &self,
        parancs: &[String],
        korlat: Duration,
        kornyezet: Option<(&str, &Path)>,
    ) -> bool;
    /// A háttérben futva maradó `swaybg` indítása; igaz, ha futva maradt.
    fn futva_marad(&self, parancs: &[String]) -> bool;
}
struct Rendszer;
impl Hivo for Rendszer {
    fn letezik(&self, nev: &str) -> bool {
        eszkoz_letezik(nev)
    }
    fn futtat(
        &self,
        parancs: &[String],
        korlat: Duration,
        kornyezet: Option<(&str, &Path)>,
    ) -> bool {
        parancs_futtatasa_kornyezettel(parancs, korlat, kornyezet)
    }
    fn futva_marad(&self, parancs: &[String]) -> bool {
        swaybg_inditasa(parancs)
    }
}
/// A platform ágát a hívó mondja meg, ezért mindkét ág minden gépen próbálható.
fn beallitas_hivoval(
    bmp: &Path,
    windows: bool,
    asztal: &str,
    hivo: &dyn Hivo,
) -> Option<&'static str> {
    if windows {
        let parancs = windows_parancs(windows_szoveg());
        let kornyezet = Some(("PICARUST_HATTERKEP_UT", bmp));
        return hivo
            .futtat(&parancs, HIVAS_KORLAT, kornyezet)
            .then_some("windows");
    }
    let lanc = linux_lanc(asztal, bmp);
    lanc_vegrehajtasa(&lanc, &|nev| hivo.letezik(nev), &|parancs| {
        if parancs.first().is_some_and(|program| program == "swaybg") {
            hivo.futva_marad(parancs)
        } else {
            hivo.futtat(parancs, HIVAS_KORLAT, None)
        }
    })
}
/// A beállítás háttérszálról hívandó; sikerre az eszköz neve tér vissza.
pub fn beallitas(bmp: &Path) -> Option<&'static str> {
    let mut reszek = ["XDG_CURRENT_DESKTOP", "XDG_SESSION_DESKTOP"]
        .map(|nev| std::env::var(nev).unwrap_or_default())
        .to_vec();
    if std::env::var_os("KDE_SESSION_VERSION").is_some() {
        reszek.push("kde".to_owned());
    }
    beallitas_hivoval(bmp, cfg!(windows), &reszek.join(":"), &Rendszer)
}
#[cfg(test)]
#[path = "hatterkep_hivasok_tesztek.rs"]
mod hivasok_tesztek;
#[cfg(test)]
mod tesztek {
    use super::*;
    use std::cell::RefCell;
    type Eredmeny = Result<(), String>;
    fn hiba(e: impl std::fmt::Display) -> String {
        e.to_string()
    }
    fn szam(bajtok: &[u8], kezdet: usize) -> Result<i32, String> {
        let resz: [u8; 4] = bajtok
            .get(kezdet..kezdet + 4)
            .ok_or("rövid BMP")?
            .try_into()
            .map_err(hiba)?;
        Ok(i32::from_le_bytes(resz))
    }
    fn ideiglenes_mappa(nev: &str) -> Result<PathBuf, String> {
        let mappa = std::env::temp_dir().join(format!("pr-hatterkep-{nev}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&mappa);
        std::fs::create_dir_all(&mappa).map_err(hiba)?;
        Ok(mappa)
    }
    fn keppont(bajtok: &[u8], x: usize, y: usize) -> Result<[u8; 3], String> {
        let szel = usize::try_from(szam(bajtok, 18)?).map_err(hiba)?;
        let mag = usize::try_from(szam(bajtok, 22)?).map_err(hiba)?;
        let sor_hossz = (szel * 3).div_ceil(4) * 4;
        let hely = 54 + (mag - 1 - y) * sor_hossz + x * 3;
        let resz = bajtok.get(hely..hely + 3).ok_or("képpont kívül")?;
        Ok([resz[2], resz[1], resz[0]])
    }
    #[test]
    fn a_hatterek_mappa_a_nyelv_szerinti_letezot_valasztja() -> Eredmeny {
        let gyoker = ideiglenes_mappa("mappa")?;
        let (magyar, angol) = (
            gyoker.join("Picasa/Hátterek"),
            gyoker.join("Picasa/Backgrounds"),
        );
        assert_eq!(hatterek_mappa(&gyoker, true), magyar);
        assert_eq!(hatterek_mappa(&gyoker, false), angol);
        std::fs::create_dir_all(&angol).map_err(hiba)?;
        assert_eq!(hatterek_mappa(&gyoker, true), angol);
        std::fs::create_dir_all(&magyar).map_err(hiba)?;
        assert_eq!(hatterek_mappa(&gyoker, true), magyar);
        assert_eq!(hatterek_mappa(&gyoker, false), angol);
        let kollazs = gyoker.join("masik/Kollazsok");
        assert_eq!(
            hatterek_mappa_szomszed(kollazs.parent().ok_or("szülő")?, true),
            gyoker.join("masik/Hátterek")
        );
        assert_eq!(
            hatterek_mappa_szomszed(kollazs.parent().ok_or("szülő")?, false),
            gyoker.join("masik/Backgrounds")
        );
        let _ = std::fs::remove_dir_all(&gyoker);
        Ok(())
    }
    #[test]
    fn a_bmp_fejlece_es_kepsorai_a_mert_alakot_kovetik() -> Eredmeny {
        let mut kep = image::RgbImage::new(3, 2);
        kep.put_pixel(0, 0, image::Rgb([10, 20, 30]));
        kep.put_pixel(2, 1, image::Rgb([200, 100, 50]));
        let bajtok = bmp_bajtok(&kep);
        assert_eq!(&bajtok[0..2], b"BM");
        assert_eq!(
            szam(&bajtok, 2)?,
            i32::try_from(bajtok.len()).map_err(hiba)?
        );
        assert_eq!(szam(&bajtok, 18)?, 3);
        assert_eq!(szam(&bajtok, 22)?, 2);
        assert_eq!(bajtok.len(), 54 + 2 * 12);
        assert_eq!(keppont(&bajtok, 2, 1)?, [200, 100, 50]);
        assert_eq!(keppont(&bajtok, 0, 0)?, [10, 20, 30]);
        assert_eq!(&bajtok[54 + 9..54 + 12], &[0, 0, 0]);
        Ok(())
    }
    #[test]
    fn a_szerkesztett_kep_bmp_masolata_felirat_nelkul_keszul() -> Eredmeny {
        let gyoker = ideiglenes_mappa("iras")?;
        let forras_mappa = gyoker.join("album");
        std::fs::create_dir_all(&forras_mappa).map_err(hiba)?;
        let forras = forras_mappa.join("kep.png");
        let mut kep = image::RgbImage::new(64, 32);
        for (x, _, keppont) in kep.enumerate_pixels_mut() {
            *keppont = if x < 32 {
                image::Rgb([200, 30, 30])
            } else {
                image::Rgb([30, 30, 200])
            };
        }
        kep.save(&forras).map_err(hiba)?;
        let forras_elotte = std::fs::read(&forras).map_err(hiba)?;
        let ini = "[kep.png]\nrotate=rotate(1)\n\
            text=1;131;7;Felirat;Open Sans;0.300000,0.600000,0.400000,0.000000;\
            v1,4294967295,4278190080,128.000000,1.000000,0.000000,1.000000,400,0,49152;;\n";
        std::fs::write(forras_mappa.join(".picasa.ini"), ini).map_err(hiba)?;
        // ellenpróba: a felirat valóban rákerülne a képre, ha a háttérkép nem hagyná el
        let szerkesztes = crate::exportalas::szerkesztes(&forras).map_err(hiba)?;
        assert_eq!(szerkesztes.feliratok.len(), 1);
        let (feliratos, _) = crate::exportalas::renderelt(&forras, &szerkesztes, &mut 0)?;
        assert!(feliratos
            .pixels()
            .any(|p| p.0 != [200, 30, 30] && p.0 != [30, 30, 200]));
        let mappa = gyoker.join("Picasa").join("Hátterek");
        let cel = hatterkep_irasa(&forras, &mappa)?;
        assert_eq!(cel, mappa.join("picasabackground.bmp"));
        let bajtok = std::fs::read(&cel).map_err(hiba)?;
        assert_eq!(szam(&bajtok, 18)?, 32);
        assert_eq!(szam(&bajtok, 22)?, 64);
        // A teljes BMP képpontonként a futtatott PicasaPy mért kimenete:
        // felső fél pontosan piros, alsó fél pontosan kék, felirat nélkül.
        for y in 0..64 {
            for x in 0..32 {
                let vart = if y < 32 { [200, 30, 30] } else { [30, 30, 200] };
                assert_eq!(keppont(&bajtok, x, y)?, vart, "képpont {x},{y}");
            }
        }
        assert_eq!(std::fs::read(&forras).map_err(hiba)?, forras_elotte);
        assert_eq!(
            std::fs::read_to_string(forras_mappa.join(".picasa.ini")).map_err(hiba)?,
            ini
        );
        assert!(!mappa.join(".picasabackground.bmp.ideiglenes").exists());
        let _ = std::fs::remove_dir_all(&gyoker);
        Ok(())
    }
    #[test]
    fn a_szerkesztett_exif_kep_es_az_atlatszo_png_pixelei_picasapy_szerintiek() -> Eredmeny {
        let gyoker = ideiglenes_mappa("picasapy-pixelek")?;
        let exif = gyoker.join("szerkesztett.tif");
        std::fs::write(
            &exif,
            include_bytes!("../referencia/picasapy-hatterkep-930/szerkesztett-exif.tif"),
        )
        .map_err(hiba)?;
        std::fs::write(
            gyoker.join(".picasa.ini"),
            "[szerkesztett.tif]\nfilters=Invert=1;crop64=1,40004000c000c000;\n\
             crop=rect64(40004000c000c000)\nflipped=flipped(2)\nrotate=rotate(1)\n",
        )
        .map_err(hiba)?;
        let exif_bmp = hatterkep_irasa(&exif, &gyoker.join("hatterek"))?;
        let exif_bajtok = std::fs::read(exif_bmp).map_err(hiba)?;
        let exif_vart = [
            [205, 150, 170],
            [180, 150, 153],
            [155, 150, 136],
            [130, 150, 119],
            [205, 185, 187],
            [180, 185, 170],
            [155, 185, 153],
            [130, 185, 136],
        ];
        assert_eq!(szam(&exif_bajtok, 18)?, 4);
        assert_eq!(szam(&exif_bajtok, 22)?, 2);
        for (index, vart) in exif_vart.iter().enumerate() {
            assert_eq!(
                keppont(&exif_bajtok, index % 4, index / 4)?,
                *vart,
                "EXIF-szerkesztett képpont {index}"
            );
        }

        let atlatszo = gyoker.join("atlatszo.png");
        let pixelek = [
            [230, 10, 20, 0],
            [20, 220, 30, 96],
            [40, 50, 210, 255],
            [3, 80, 190, 32],
            [200, 150, 2, 128],
            [70, 90, 110, 0],
        ];
        let png =
            image::RgbaImage::from_fn(3, 2, |x, y| image::Rgba(pixelek[(y * 3 + x) as usize]));
        png.save(&atlatszo).map_err(hiba)?;
        std::fs::write(gyoker.join(".picasa.ini"), "[atlatszo.png]\n").map_err(hiba)?;
        let png_bmp = hatterkep_irasa(&atlatszo, &gyoker.join("hatterek-png"))?;
        let png_bajtok = std::fs::read(png_bmp).map_err(hiba)?;
        let png_vart = [
            [230, 10, 20],
            [20, 220, 30],
            [40, 50, 210],
            [3, 80, 190],
            [200, 150, 2],
            [70, 90, 110],
        ];
        assert_eq!(szam(&png_bajtok, 18)?, 3);
        assert_eq!(szam(&png_bajtok, 22)?, 2);
        for (index, vart) in png_vart.iter().enumerate() {
            assert_eq!(
                keppont(&png_bajtok, index % 3, index / 3)?,
                *vart,
                "átlátszó PNG képpont {index}"
            );
        }
        let _ = std::fs::remove_dir_all(&gyoker);
        Ok(())
    }
    #[test]
    fn az_olvashatatlan_forras_es_a_video_hibat_ad_a_serult_ini_nem() -> Eredmeny {
        let gyoker = ideiglenes_mappa("hiba")?;
        let mappa = gyoker.join("Hátterek");
        let hiba_szoveg = match hatterkep_irasa(&gyoker.join("nincs.jpg"), &mappa) {
            Ok(_) => return Err("hiányzó forrásra siker járt".to_owned()),
            Err(hiba) => hiba,
        };
        assert!(hiba_szoveg.contains("a kép nem olvasható"), "{hiba_szoveg}");
        assert!(!mappa.join("picasabackground.bmp").exists());
        let film = gyoker.join("film.mp4");
        std::fs::write(&film, b"nem video").map_err(hiba)?;
        assert!(hatterkep_irasa(&film, &mappa).is_err());
        assert!(!mappa.join("picasabackground.bmp").exists());
        let forras = gyoker.join("kep.jpg");
        image::RgbImage::from_pixel(4, 4, image::Rgb([1, 2, 3]))
            .save(&forras)
            .map_err(hiba)?;
        // a sérült ini a PicasaPy-ban sem hiba (`load_document`): a kép szerkesztés nélkül készül el
        std::fs::write(gyoker.join(".picasa.ini"), [0xff, 0xfe, 0x00]).map_err(hiba)?;
        let bmp = hatterkep_irasa(&forras, &mappa)?;
        assert_eq!(bmp, mappa.join("picasabackground.bmp"));
        assert!(bmp.exists());
        let _ = std::fs::remove_dir_all(&gyoker);
        Ok(())
    }
    #[test]
    fn a_linux_lanc_teljes_parancsai_kozepre_tesznek() -> Eredmeny {
        let bmp = Path::new("/kepek/Picasa/Hátterek/picasabackground.bmp");
        let ut = "/kepek/Picasa/Hátterek/picasabackground.bmp";
        let sorok = |lanc: &[Eszkoz]| {
            lanc.iter()
                .map(|e| e.parancsok.iter().map(|p| p.join(" ")).collect::<Vec<_>>())
                .collect::<Vec<_>>()
        };
        assert_eq!(
            sorok(&linux_lanc("KDE", bmp)),
            [[format!("plasma-apply-wallpaperimage {ut}")]]
        );
        assert_eq!(
            sorok(&linux_lanc("labwc:wlroots", bmp)),
            [[format!("swaybg -i {ut} -m center")]]
        );
        let lxde = linux_lanc("LXDE", bmp);
        let nevek: Vec<&str> = lxde.iter().map(|eszkoz| eszkoz.nev).collect();
        assert_eq!(nevek, ["gsettings", "pcmanfm", "xfconf-query", "feh"]);
        assert_eq!(
            sorok(&lxde)[1],
            [format!(
                "pcmanfm --set-wallpaper={ut} --wallpaper-mode=center"
            )]
        );
        let gnome = linux_lanc("GNOME", bmp);
        assert_eq!(
            sorok(&gnome),
            [
                vec![
                    format!("gsettings set org.gnome.desktop.background picture-uri file://{ut}"),
                    format!("gsettings set org.gnome.desktop.background picture-uri-dark file://{ut}"),
                    "gsettings set org.gnome.desktop.background picture-options centered".to_owned(),
                ],
                vec![
                    format!("xfconf-query -c xfce4-desktop -p /backdrop/screen0/monitor0/workspace0/last-image -s {ut}"),
                    "xfconf-query -c xfce4-desktop -p /backdrop/screen0/monitor0/workspace0/image-style -s 1".to_owned(),
                ],
                vec![format!("feh --bg-center {ut}")],
            ]
        );
        let szokozos = linux_lanc("GNOME", Path::new("/kepek/saját mappa/kép.bmp"));
        assert_eq!(
            szokozos[0].parancsok[0][4],
            "file:///kepek/saját mappa/kép.bmp"
        );
        assert_eq!(szokozos[2].parancsok[0][2], "/kepek/saját mappa/kép.bmp");
        Ok(())
    }
    #[test]
    fn a_lanc_kudarc_utan_tovabb_megy_es_az_elso_sikernel_megall() {
        let bmp = Path::new("/kepek/picasabackground.bmp");
        let lanc = linux_lanc("GNOME", bmp);
        let futtatott = RefCell::new(Vec::new());
        let eredmeny = lanc_vegrehajtasa(&lanc, &|_| true, &|parancs| {
            futtatott.borrow_mut().push(parancs[0].clone());
            !(parancs[0] == "gsettings" && parancs[3] == "picture-options")
        });
        assert_eq!(eredmeny, Some("xfconf-query"));
        assert_eq!(
            *futtatott.borrow(),
            [
                "gsettings",
                "gsettings",
                "gsettings",
                "xfconf-query",
                "xfconf-query"
            ]
        );
        let eredmeny = lanc_vegrehajtasa(&lanc, &|nev| nev != "gsettings", &|_| true);
        assert_eq!(eredmeny, Some("xfconf-query"));
        assert_eq!(lanc_vegrehajtasa(&lanc, &|_| true, &|_| false), None);
        assert_eq!(lanc_vegrehajtasa(&lanc, &|_| false, &|_| true), None);
    }
    #[test]
    fn a_windows_szoveg_az_utat_kornyezetbol_veszi() {
        let szoveg = windows_szoveg();
        assert!(!szoveg.contains("picasabackground"));
        for resz in [
            "$ErrorActionPreference = 'Stop'",
            "$ut = $env:PICARUST_HATTERKEP_UT",
            "SystemParametersInfoW(0x0014, 0, $ut, 0)",
            "Set-ItemProperty -Path $kulcs -Name Wallpaper -Value $ut",
            "WallpaperStyle -Value '0'",
            "TileWallpaper -Value '0'",
            "if (-not $siker) { exit 1 }",
        ] {
            assert!(szoveg.contains(resz), "hiányzik: {resz}");
        }
        assert!(szoveg.find("SystemParametersInfoW(0x0014") < szoveg.find("WallpaperStyle"));
    }
    #[cfg(unix)]
    #[test]
    fn a_beakadt_parancs_a_korlatnal_leall() {
        let parancs = vec!["sleep".to_owned(), "5".to_owned()];
        let kezdet = std::time::Instant::now();
        let rovid = Duration::from_millis(100);
        assert!(!parancs_futtatasa_kornyezettel(&parancs, rovid, None));
        assert!(kezdet.elapsed() < Duration::from_secs(2));
        let fut = |nev: &str| parancs_futtatasa_kornyezettel(&[nev.to_owned()], HIVAS_KORLAT, None);
        assert!(fut("true"));
        assert!(!fut("false"));
        assert!(!fut("nincs-ilyen-eszkoz-930"));
    }
    #[test]
    fn az_eszkoz_keresese_a_futtathatosagot_is_nezi() -> Eredmeny {
        let gyoker = ideiglenes_mappa("eszkoz")?;
        let fajl = gyoker.join("hamis-eszkoz");
        std::fs::write(&fajl, b"#!/bin/sh\n").map_err(hiba)?;
        #[cfg(unix)]
        assert!(!futtathato(&fajl), "futtatható jel nélkül nem eszköz");
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            std::fs::set_permissions(&fajl, std::fs::Permissions::from_mode(0o755))
                .map_err(hiba)?;
            assert!(futtathato(&fajl));
        }
        assert!(!futtathato(&gyoker.join("nincs")));
        let _ = std::fs::remove_dir_all(&gyoker);
        Ok(())
    }
    #[cfg(unix)]
    #[test]
    fn a_kornyezeti_ut_atmegy_es_a_kudarc_hamis() {
        let jo = vec![
            "sh".to_owned(),
            "-c".to_owned(),
            "test \"$PICARUST_HATTERKEP_UT\" = /kepek/hatter.bmp".to_owned(),
        ];
        assert!(parancs_futtatasa_kornyezettel(
            &jo,
            Duration::from_secs(5),
            Some(("PICARUST_HATTERKEP_UT", Path::new("/kepek/hatter.bmp"))),
        ));
        let rossz = vec!["sh".to_owned(), "-c".to_owned(), "exit 3".to_owned()];
        assert!(!parancs_futtatasa_kornyezettel(
            &rossz,
            Duration::from_secs(5),
            Some(("PICARUST_HATTERKEP_UT", Path::new("/kepek/hatter.bmp"))),
        ));
    }
    #[cfg(unix)]
    #[test]
    fn a_swaybg_utja_futva_marado_programot_var() {
        assert!(!swaybg_inditasa(&["true".to_owned()]));
        assert!(swaybg_inditasa(&["sleep".to_owned(), "30".to_owned()]));
        assert!(swaybg_inditasa(&["sleep".to_owned(), "30".to_owned()]));
        if let Ok(mut elozo) = ELOZO_SWAYBG.lock() {
            if let Some(mut regi) = elozo.take() {
                let _ = regi.kill();
                let _ = regi.wait();
            }
        }
    }
}
