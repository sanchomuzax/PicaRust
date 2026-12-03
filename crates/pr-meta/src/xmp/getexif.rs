//! A Pillow `PngImageFile.getexif()` azon lépései, amelyeken a PicasaPy `read_exif_details`
//! hívása XMP-adat nélkül marad.
//!
//! A hívás kivételt dob (`TypeError`, `struct.error`), vagy a PicasaPy elkapott hibája
//! (`OSError`, `ValueError`, `SyntaxError`) után üres eredményt ad; itt a két út azonos. A
//! `TypeError`: ha az EXIF-ben nincs tájolás, és nincs `XML:com.adobe.xmp` érték sem, a Pillow a
//! `str` típusú `info["xmp"]` (`xmp` kulcsú szövegdarab) értékében bájtmintával keresi a tájolást.
//! A mért határok: `data/xmp_kepek.rs`, a `png_getexif_` kezdetű esetek.

use crate::{Bajsorrend, Tiff};

const EXIF_ELOTAG: &[u8] = b"Exif\0\0";
/// A Pillow által elfogadott TIFF-fejlécek.
const TIFF_ELOTAGOK: [&[u8]; 6] = [
    b"MM\x00\x2a",
    b"II\x2a\x00",
    b"MM\x2a\x00",
    b"II\x00\x2a",
    b"MM\x00\x2b",
    b"II\x2b\x00",
];
const TAJOLAS_CIMKE: u16 = 0x0112;

/// Az `info["exif"]` értéke.
enum Exif {
    Bajtok(Vec<u8>),
    /// A `zTXt` és `iTXt` `exif` kulcsa szöveget ad, amelyet a Pillow nem tud EXIF-ként olvasni.
    Szoveg {
        ures: bool,
    },
}

/// A PNG darabjaiból a `getexif()` által olvasott `info` értékek.
#[derive(Default)]
pub(super) struct Info {
    /// Az `info["xmp"]` típusa `str`.
    xmp_szoveg: bool,
    /// Az `info["XML:com.adobe.xmp"]` létezik és nem üres.
    adobe_xmp: bool,
    exif: Option<Exif>,
    /// Az `info["Raw profile type exif"]` értéke.
    profil: Option<Vec<u8>>,
}

impl Info {
    /// Egy szövegdarab értéke a kulcsa alatt; a `tEXt` `exif` értéke bájt marad (`exif_bajt`).
    pub(super) fn szoveg(&mut self, kulcs: &[u8], ertek: &[u8], exif_bajt: bool) {
        match kulcs {
            b"xmp" => self.xmp_szoveg = true,
            b"XML:com.adobe.xmp" => self.adobe_xmp = !ertek.is_empty(),
            b"exif" if exif_bajt => self.exif = Some(Exif::Bajtok(ertek.to_vec())),
            b"exif" => {
                self.exif = Some(Exif::Szoveg {
                    ures: ertek.is_empty(),
                });
            }
            b"Raw profile type exif" => self.profil = Some(ertek.to_vec()),
            _ => {}
        }
    }

    /// Az `XML:com.adobe.xmp` kulcsú `iTXt` a nyers bájtokat írja az `info["xmp"]` helyére.
    pub(super) fn bajtos_xmp(&mut self) {
        self.xmp_szoveg = false;
    }

    pub(super) fn exif_darab(&mut self, adat: &[u8]) {
        self.exif = Some(Exif::Bajtok(adat.to_vec()));
    }

    /// Van-e `exif` az `info`-ban; ha nincs, a `getexif()` előbb betölti a képet.
    pub(super) fn van_exif(&self) -> bool {
        self.exif.is_some()
    }

    /// Igaz, ha a PicasaPy ezen a `getexif()` híváson XMP-adat nélkül marad.
    pub(super) fn elbukik(&self, xmp_nem_ures: bool) -> bool {
        let Some(tajolas) = self.van_tajolas() else {
            return true;
        };
        !tajolas && !self.adobe_xmp && self.xmp_szoveg && xmp_nem_ures
    }

    /// Van-e tájolás a beolvasott EXIF-ben; `None`, ha az EXIF olvasása hibát ad.
    fn van_tajolas(&self) -> Option<bool> {
        match (&self.exif, &self.profil) {
            (Some(Exif::Bajtok(adat)), _) => tiff_tajolas(adat),
            (Some(Exif::Szoveg { ures }), _) => ures.then_some(false),
            (None, Some(profil)) => tiff_tajolas(&profil_bajtok(profil)?),
            (None, None) => Some(false),
        }
    }
}

/// A `Raw profile type exif` szöveg bájtjai: a negyedik sortól, a Python `bytes.fromhex`
/// szabályaival (szóköz csak a bájtok között állhat).
fn profil_bajtok(profil: &[u8]) -> Option<Vec<u8>> {
    let mut jelek = profil.split(|bajt| *bajt == b'\n').skip(3).flatten();
    let mut bajtok = Vec::new();
    while let Some(elso) = jelek.find(|bajt| !matches!(bajt, b' ' | b'\t'..=b'\r')) {
        let masodik = jelek.next()?;
        bajtok.push(hexa_jegy(*elso)? * 16 + hexa_jegy(*masodik)?);
    }
    Some(bajtok)
}

fn hexa_jegy(jel: u8) -> Option<u8> {
    char::from(jel)
        .to_digit(16)
        .and_then(|jegy| u8::try_from(jegy).ok())
}

/// A tájolás jelenléte az első IFD-ben a Pillow `Exif.load` és `ImageFileDirectory_v2` szerint.
fn tiff_tajolas(adat: &[u8]) -> Option<bool> {
    let mut tiff = adat;
    while let Some(maradek) = tiff.strip_prefix(EXIF_ELOTAG) {
        tiff = maradek;
    }
    if tiff.is_empty() {
        return Some(false);
    }
    if !TIFF_ELOTAGOK.iter().any(|elotag| tiff.starts_with(elotag)) {
        return None;
    }
    // A 8 bájtnál rövidebb fejléc és a kis bájtsorrendű BigTIFF `struct.error`-t ad.
    if tiff.len() < 8 || tiff.get(2) == Some(&0x2b) {
        return None;
    }
    let sorrend = if tiff.starts_with(b"MM") {
        Bajsorrend::Nagy
    } else {
        Bajsorrend::Kis
    };
    let olvaso = Tiff {
        bajtok: tiff,
        sorrend,
        elso_ifd: 0,
        // A BigTIFF fejlécet a fenti feltétel már kiszűrte.
        bigtiff: false,
    };
    let ifd = usize::try_from(olvaso.u32(4)?).ok()?;
    Some(ifd_tajolas(&olvaso, ifd))
}

/// A bejegyzések bejárása a Pillow szabályaival: az ismeretlen típusú és az üres bejegyzés
/// kimarad, a fájlon túlra mutató vagy csonka bejegyzés a bejárást megállítja.
fn ifd_tajolas(tiff: &Tiff<'_>, ifd: usize) -> bool {
    let Some(darab) = tiff.u16(ifd) else {
        return false;
    };
    for index in 0..usize::from(darab) {
        let kezdet = ifd.saturating_add(2).saturating_add(index * 12);
        let veg = kezdet.saturating_add(12);
        if tiff.bajtok.get(kezdet..veg).is_none() {
            return false;
        }
        let (Some(cimke), Some(tipus), Some(szam), Some(ertek)) = (
            tiff.u16(kezdet),
            tiff.u16(kezdet + 2),
            tiff.u32(kezdet + 4),
            tiff.u32(kezdet + 8),
        ) else {
            return false;
        };
        let egyseg: u64 = match tipus {
            1 | 2 | 6 | 7 => 1,
            3 | 8 => 2,
            4 | 9 | 11 | 13 => 4,
            5 | 10 | 12 | 16 => 8,
            _ => continue,
        };
        let meret = u64::from(szam) * egyseg;
        let hossz = u64::try_from(tiff.bajtok.len()).unwrap_or(u64::MAX);
        if meret > 4 && u64::from(ertek).saturating_add(meret) > hossz {
            return false;
        }
        if meret > 0 && cimke == TAJOLAS_CIMKE {
            return true;
        }
    }
    false
}
