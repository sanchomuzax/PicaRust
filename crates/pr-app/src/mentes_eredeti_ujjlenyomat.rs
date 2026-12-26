//! A mentett kép tartalom-aláírása a külső módosítás észleléséhez (#873). Mérce a PicasaPy
//! `edit/saved_fingerprint.py` `content_signature` függvénye: JPEG-nél az APP0-APP15 és a COM
//! szegmensek kimaradnak, mert a feliratot a program maga írja a fájlba (IPTC, APP13).

use std::borrow::Cow;

const SOS: u8 = 0xDA;

/// Önálló jelölők, hossz nélkül: TEM, EOI és az újraindítók.
fn onallo(jelolo: u8) -> bool {
    jelolo == 0x01 || jelolo == 0xD9 || (0xD0..=0xD7).contains(&jelolo)
}

/// APP0-APP15 és COM: itt él az EXIF, az XMP, az IPTC és a felirat.
fn metaadat(jelolo: u8) -> bool {
    (0xE0..=0xEF).contains(&jelolo) || jelolo == 0xFE
}

/// A JPEG a metaadat-szegmensek nélkül; `None`, ha nem értelmezhető.
fn jpeg_metaadat_nelkul(adat: &[u8]) -> Option<Vec<u8>> {
    if !adat.starts_with(&[0xFF, 0xD8]) {
        return None;
    }
    let mut ki = adat[..2].to_vec();
    let mut hely = 2;
    while hely + 2 <= adat.len() {
        if adat[hely] != 0xFF {
            return None;
        }
        let jelolo = adat[hely + 1];
        if jelolo == 0xFF {
            hely += 1; // kitöltő bájt
        } else if onallo(jelolo) {
            ki.extend_from_slice(&adat[hely..hely + 2]);
            hely += 2;
        } else {
            let hossz = adat.get(hely + 2..hely + 4)?;
            let hossz = usize::from(u16::from_be_bytes([hossz[0], hossz[1]]));
            let veg = hely + 2 + hossz;
            if hossz < 2 || veg > adat.len() {
                return None;
            }
            if !metaadat(jelolo) {
                ki.extend_from_slice(&adat[hely..veg]);
            }
            hely = veg;
            if jelolo == SOS {
                ki.extend_from_slice(&adat[hely..]);
                return Some(ki);
            }
        }
    }
    None
}

/// SHA-256 a kép tartalmáról; ami nem értelmezhető JPEG, annak a teljes bájtsora számít.
pub(super) fn tartalom_alairas(adat: &[u8]) -> [u8; 32] {
    let alap = jpeg_metaadat_nelkul(adat).map_or(Cow::Borrowed(adat), Cow::Owned);
    crate::gyujtemeny_jelszo::sha256(&alap)
}
