//! A kódolásnevek Python szerinti feloldása és az egybájtos kódlapok.
//!
//! Az `expat` a beépített nevein (UTF-8, UTF-16, ISO-8859-1, US-ASCII) kívül mindent a Python
//! kódlapjától kér: a név az `encodings.search_function` szerint oldódik fel, a definiálatlan bájt
//! hibás XML. Az álnevek és a táblák mértek (`kodlap_tablak.rs`); a `windows-1250` táblája az
//! `iptc` modulé, itt nincs másolata.

use super::kodlap_tablak as tablak;
use std::sync::LazyLock;

/// A definiálatlan bájt jele a táblákban (a Python `replace` hibakezelésének helyettesítő jele).
const DEFINIALATLAN: u16 = 0xfffd;

/// A 0x80..0xff bájtok kódpontjai.
pub(super) type Magas = [u16; 128];

/// Egy egybájtos kódlap: (Python modulnév, álnevek, a magas bájtok táblája).
type Kodlap = (
    &'static str,
    &'static [&'static str],
    fn() -> &'static Magas,
);

const KODLAPOK: &[Kodlap] = &[
    ("cp1250", tablak::CP1250_ALNEVEK, cp1250),
    ("cp1252", tablak::CP1252_ALNEVEK, || tablak::CP1252_MAGAS),
    ("iso8859_2", tablak::ISO8859_2_ALNEVEK, || {
        tablak::ISO8859_2_MAGAS
    }),
    ("iso8859_15", tablak::ISO8859_15_ALNEVEK, || {
        tablak::ISO8859_15_MAGAS
    }),
    ("koi8_r", tablak::KOI8_R_ALNEVEK, || tablak::KOI8_R_MAGAS),
    ("mac_roman", tablak::MAC_ROMAN_ALNEVEK, || {
        tablak::MAC_ROMAN_MAGAS
    }),
];

/// A Python névfeloldása egy kódlapra: az álnév (a pontokkal, vagy azok helyén aláhúzással),
/// illetve maga a modulnév. A `normalt` a Python szerint normalizált név.
pub(super) fn python_nev(normalt: &str, modul: &str, alnevek: &[&str]) -> bool {
    let pont_nelkul = normalt.replace('.', "_");
    alnevek
        .iter()
        .any(|alnev| *alnev == normalt || *alnev == pont_nelkul)
        || normalt == modul
}

/// A névhez tartozó egybájtos tábla; `None`, ha a kódlapot a csomag nem ismeri.
pub(super) fn tabla(normalt: &str) -> Option<&'static Magas> {
    KODLAPOK
        .iter()
        .find(|(modul, alnevek, _)| python_nev(normalt, modul, alnevek))
        .map(|(_, _, magas)| magas())
}

/// A bájtok dekódolása; definiálatlan bájtnál `None` (az `expat` ott hibát ad).
pub(super) fn dekodol(bajtok: &[u8], magas: &Magas) -> Option<String> {
    bajtok
        .iter()
        .map(|&bajt| match bajt.checked_sub(0x80) {
            None => Some(char::from(bajt)),
            Some(hely) => magas
                .get(usize::from(hely))
                .filter(|&&kod| kod != DEFINIALATLAN)
                .and_then(|&kod| char::from_u32(u32::from(kod))),
        })
        .collect()
}

fn cp1250() -> &'static Magas {
    static TABLA: LazyLock<Magas> = LazyLock::new(cp1250_az_iptc_modulbol);
    &TABLA
}

/// A `windows-1250` magas bájtjai az `iptc` modul dekódolójából.
///
/// A tábla ott magánelem, a modul nyilvános felülete pedig JPEG IPTC-mezőket olvas, ezért a 128
/// bájt egy emlékezetben épített JPEG 128 egybájtos kulcsszavaként megy át rajta. A definiálatlan
/// bájtnál az `iptc` a Latin-1 tartalékra esik (`U+0080` és `U+009F` közötti jel); a `windows-1250`
/// definiált bájtja soha nem képez ide.
fn cp1250_az_iptc_modulbol() -> Magas {
    let szavak = crate::iptc::olvas(&magas_bajtok_jpeg()).kulcsszavak;
    let teljes = szavak.len() == 128;
    std::array::from_fn(|hely| {
        szavak
            .get(hely)
            .filter(|_| teljes)
            .map_or(DEFINIALATLAN, |szo| iptc_kodpont(szo))
    })
}

fn iptc_kodpont(szo: &str) -> u16 {
    let mut jelek = szo.chars();
    match (jelek.next(), jelek.next()) {
        (Some(jel), None) if !('\u{80}'..='\u{9f}').contains(&jel) => {
            u16::try_from(u32::from(jel)).unwrap_or(DEFINIALATLAN)
        }
        _ => DEFINIALATLAN,
    }
}

/// SOI, `APP13` (Photoshop IPTC erőforrás, a magas bájtok egy-egy kulcsszóként), `SOF0` és `SOS`.
fn magas_bajtok_jpeg() -> Vec<u8> {
    let iptc: Vec<u8> = (0x80..=0xff_u8)
        .flat_map(|bajt| [0x1c, 2, 25, 0, 1, bajt])
        .collect();
    let iptc_hossz = u32::try_from(iptc.len()).unwrap_or_default().to_be_bytes();
    let app13 = [
        b"Photoshop 3.0\0".as_slice(),
        b"8BIM",
        &[0x04, 0x04, 0, 0],
        &iptc_hossz,
        &iptc,
    ]
    .concat();
    let szegmensek: [(u8, &[u8]); 3] = [
        (0xed, &app13),
        (0xc0, &[8, 0, 1, 0, 1, 1, 1, 0x11, 0]),
        (0xda, &[1, 1, 0, 0, 63, 0]),
    ];
    let mut jpeg = vec![0xff, 0xd8];
    for (jelolo, adat) in szegmensek {
        let hossz = u16::try_from(adat.len() + 2).unwrap_or_default();
        jpeg.extend_from_slice(&[0xff, jelolo]);
        jpeg.extend_from_slice(&hossz.to_be_bytes());
        jpeg.extend_from_slice(adat);
    }
    jpeg
}
