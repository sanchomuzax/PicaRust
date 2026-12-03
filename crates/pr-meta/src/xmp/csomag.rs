//! Az XMP-csomag kinyerése a képből és az XMP-szöveg elemzése.
//!
//! A kép megnyithatóságát a `lib.rs` meglévő méretolvasója (`kepmeret`) dönti el, a JPEG
//! szegmensek bejárása ugyanazokat az alapfüggvényeket használja, mint az EXIF-olvasó.

use super::fa::Fa;
use super::{kodolas, png_szoveg, xml};
use std::borrow::Cow;

/// A JPEG APP1 szegmens XMP-előtagja (a záró nulla bájttal együtt).
const JPEG_XMP_ELOTAG: &[u8] = b"http://ns.adobe.com/xap/1.0/\0";
const PNG_ALAIRAS: &[u8] = b"\x89PNG\r\n\x1a\n";

/// A kép XMP-csomagja a Pillow `info["xmp"]` szabályai szerint.
pub(super) fn kepbol(kep: &[u8]) -> Option<Cow<'_, [u8]>> {
    crate::kepmeret(kep)?;
    if kep.starts_with(PNG_ALAIRAS) {
        png_szoveg::csomag(kep)
    } else if kep.starts_with(b"\xff\xd8\xff") {
        jpeg_csomag(kep).map(Cow::Borrowed)
    } else {
        None
    }
}

/// Az utolsó XMP-előtagú APP1 szegmens tartalma az első `SOS` jelölőig, a jelölőket a Pillow
/// `MARKER` táblája szerint kezelve.
fn jpeg_csomag(kep: &[u8]) -> Option<&[u8]> {
    let mut hely = 2usize;
    let mut csomag = None;
    while hely < kep.len() {
        let jelolo = crate::jpeg_kovetkezo_jelolo(kep, &mut hely)?;
        match jelolo {
            0xda => break,
            // nincs a táblában: a Pillow megnyitása elbukik
            0x01..=0xbf => return None,
            // kezelő nélküli jelölő: nincs hosszmező, a pásztázás a következő 0xFF-ig megy
            0xc8 | 0xd0..=0xd9 | 0xf0..=0xfd => continue,
            _ => {}
        }
        let hossz = usize::from(crate::be_u16(kep, hely)?);
        if hossz < 2 {
            hely = hely.checked_add(2)?;
            continue;
        }
        let veg = hely.checked_add(hossz)?;
        let adat = kep.get(hely.checked_add(2)?..veg)?;
        if jelolo == 0xe1 {
            if let Some(tartalom) = adat.strip_prefix(JPEG_XMP_ELOTAG) {
                csomag = Some(tartalom);
            }
        }
        hely = veg;
    }
    csomag
}

/// A csomag elemzése: a két szélen a `\0`, a szóköz, a tabulátor és a sortörés lekerül.
pub(super) fn elemez(xmp: &[u8]) -> Option<Fa> {
    let eleje = xmp
        .iter()
        .position(|bajt| !matches!(bajt, 0 | b' ' | b'\t' | b'\r' | b'\n'))?;
    let vege = xmp
        .iter()
        .rposition(|bajt| !matches!(bajt, 0 | b' ' | b'\t' | b'\r' | b'\n'))?;
    let tartalom = xmp.get(eleje..=vege)?;
    if tartalom.len() > xml::MAX_BAJT {
        return None;
    }
    let szoveg = kodolas::dekodol(tartalom)?;
    xml::elemez(&szoveg).ok()
}
