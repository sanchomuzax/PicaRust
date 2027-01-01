//! A PicasaPy-val egyező médiafajta-felismerés kiterjesztés alapján.

use std::path::Path;

/// A bejárás által ismert médiafajták.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Fajta {
    Foto,
    Nyers,
    Video,
}

/// A PicasaPy beállításaiban külön kapcsolható fájltípus-csoport.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Csoport {
    Bmp,
    Gif,
    Png,
    Tga,
    Tiff,
    Webp,
    Psd,
    Raw,
    Filmek,
    Quicktime,
}

impl Csoport {
    /// A PicasaPy beállításban használt csoportnév.
    pub const fn nev(self) -> &'static str {
        match self {
            Self::Bmp => "bmp",
            Self::Gif => "gif",
            Self::Png => "png",
            Self::Tga => "tga",
            Self::Tiff => "tiff",
            Self::Webp => "webp",
            Self::Psd => "psd",
            Self::Raw => "raw",
            Self::Filmek => "movies",
            Self::Quicktime => "quicktime",
        }
    }
}

/// A beállítási sorrendben felsorolt összes kapcsolható csoport.
pub const CSOPORTOK: [Csoport; 10] = [
    Csoport::Bmp,
    Csoport::Gif,
    Csoport::Png,
    Csoport::Tga,
    Csoport::Tiff,
    Csoport::Webp,
    Csoport::Psd,
    Csoport::Raw,
    Csoport::Filmek,
    Csoport::Quicktime,
];

const JPEG: [&str; 3] = ["jpg", "jpeg", "jpe"];
const FOTO: [&str; 8] = ["tif", "tiff", "bmp", "gif", "psd", "png", "tga", "webp"];
const BMP: [&str; 1] = ["bmp"];
const GIF: [&str; 1] = ["gif"];
const PNG: [&str; 1] = ["png"];
const TGA: [&str; 1] = ["tga"];
const TIFF: [&str; 2] = ["tif", "tiff"];
const WEBP: [&str; 1] = ["webp"];
const PSD: [&str; 1] = ["psd"];
const QUICKTIME: [&str; 1] = ["mov"];
const NYERS: [&str; 18] = [
    "3fr", "arw", "cr2", "crw", "dcr", "dng", "kdc", "mrw", "nef", "nrw", "orf", "pef", "raf",
    "raw", "rw2", "sr2", "srf", "x3f",
];
const FILMEK: [&str; 23] = [
    "3g2", "3gp", "asf", "avi", "divx", "m2t", "m2ts", "m2v", "m4v", "mkv", "mmv", "mod", "mp4",
    "mpeg", "mpg", "mts", "ogg", "ogv", "tod", "tp", "ts", "ty", "wmv",
];

fn csoport_kiterjesztesek(csoport: Csoport) -> &'static [&'static str] {
    match csoport {
        Csoport::Bmp => &BMP,
        Csoport::Gif => &GIF,
        Csoport::Png => &PNG,
        Csoport::Tga => &TGA,
        Csoport::Tiff => &TIFF,
        Csoport::Webp => &WEBP,
        Csoport::Psd => &PSD,
        Csoport::Raw => &NYERS,
        Csoport::Filmek => &FILMEK,
        Csoport::Quicktime => &QUICKTIME,
    }
}

/// A fájltallózó szűrőinek kiterjesztései pont nélkül, ábécésorrendben: (képek, filmek). A nyers
/// formátum a képek része, ahogy a PicasaPy `pictureGlobs` listájában.
pub fn tallozo_kiterjesztesek() -> (Vec<&'static str>, Vec<&'static str>) {
    let mut kepek: Vec<&str> = JPEG.iter().chain(FOTO.iter()).copied().collect();
    kepek.sort_unstable();
    kepek.extend(NYERS);
    let mut filmek: Vec<&str> = FILMEK.iter().chain(QUICKTIME.iter()).copied().collect();
    filmek.sort_unstable();
    (kepek, filmek)
}

/// A kikapcsolt csoportok ponttal kezdődő kiterjesztései, rendezve.
pub fn kikapcsolt_kiterjesztesek(kikapcsolt: &[Csoport]) -> Vec<String> {
    let mut kiterjesztesek: Vec<String> = CSOPORTOK
        .iter()
        .copied()
        .filter(|csoport| kikapcsolt.contains(csoport))
        .flat_map(|csoport| {
            csoport_kiterjesztesek(csoport)
                .iter()
                .map(|kiterjesztes| format!(".{kiterjesztes}"))
        })
        .collect();
    kiterjesztesek.sort();
    kiterjesztesek
}

fn kiterjesztes(ut: &Path) -> Option<&str> {
    ut.extension().and_then(|k| k.to_str())
}

fn egyike(kiterjesztes: &str, listak: &[&str]) -> bool {
    listak
        .iter()
        .any(|minta| kiterjesztes.eq_ignore_ascii_case(minta))
}

fn csoport(kiterjesztes: &str) -> Option<Csoport> {
    if egyike(kiterjesztes, &FOTO) {
        Some(match kiterjesztes.to_ascii_lowercase().as_str() {
            "bmp" => Csoport::Bmp,
            "gif" => Csoport::Gif,
            "png" => Csoport::Png,
            "tga" => Csoport::Tga,
            "tif" | "tiff" => Csoport::Tiff,
            "webp" => Csoport::Webp,
            "psd" => Csoport::Psd,
            _ => return None,
        })
    } else if egyike(kiterjesztes, &NYERS) {
        Some(Csoport::Raw)
    } else if kiterjesztes.eq_ignore_ascii_case("mov") {
        Some(Csoport::Quicktime)
    } else if egyike(kiterjesztes, &FILMEK) {
        Some(Csoport::Filmek)
    } else {
        None
    }
}

/// A fájl kapcsolható csoportja; JPEG és ismeretlen kiterjesztés esetén nincs.
pub fn fajlcsoport(ut: &Path) -> Option<Csoport> {
    kiterjesztes(ut).and_then(csoport)
}

/// A fájlnév PicasaPy szerinti fajtája, a csoportbeállításoktól függetlenül.
pub fn media_fajta(ut: &Path) -> Option<Fajta> {
    let kiterjesztes = kiterjesztes(ut)?;
    if egyike(kiterjesztes, &JPEG) {
        Some(Fajta::Foto)
    } else {
        match csoport(kiterjesztes)? {
            Csoport::Raw => Some(Fajta::Nyers),
            Csoport::Filmek | Csoport::Quicktime => Some(Fajta::Video),
            _ => Some(Fajta::Foto),
        }
    }
}

/// A fájl fajtája, ha egyetlen kikapcsolt csoportja sem vonatkozik rá.
pub fn media_fajta_engedelyezessel(ut: &Path, kikapcsolt: &[Csoport]) -> Option<Fajta> {
    let kiterjesztes = kiterjesztes(ut)?;
    let fajta = media_fajta(ut)?;
    // A JPEG mindig engedélyezett, a többi ismert kiterjesztés egy csoporthoz tartozik.
    if egyike(kiterjesztes, &JPEG) {
        return Some(fajta);
    }
    if csoport(kiterjesztes).is_some_and(|c| kikapcsolt.contains(&c)) {
        None
    } else {
        Some(fajta)
    }
}
