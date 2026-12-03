//! Karakterosztályok: XML-nevek, érvényes XML-karakterek, a Python szóköz- és számjegyfogalma.
//!
//! A névkarakterek és a Python-osztályok a PicasaPy olvasójából mért táblákból valók
//! (`tablak.rs`), az ASCII tartományt a kód maga kezeli.

use super::tablak::{NEV_FOLYT, NEV_KEZDET, PY_SZOKOZ, SZAMJEGY_KEZDET};
use std::cmp::Ordering;

fn tartomanyban(tabla: &[(u32, u32)], kod: u32) -> bool {
    tabla
        .binary_search_by(|&(elso, utolso)| {
            if kod < elso {
                Ordering::Greater
            } else if kod > utolso {
                Ordering::Less
            } else {
                Ordering::Equal
            }
        })
        .is_ok()
}

/// Az XML-név (kettőspont nélküli rész) első karaktere.
pub(super) fn nev_kezdo(jel: char) -> bool {
    if jel.is_ascii() {
        jel.is_ascii_alphabetic() || jel == '_'
    } else {
        tartomanyban(NEV_KEZDET, u32::from(jel))
    }
}

/// Az XML-név (kettőspont nélküli rész) további karaktere.
pub(super) fn nev_folytato(jel: char) -> bool {
    if jel.is_ascii() {
        jel.is_ascii_alphanumeric() || matches!(jel, '_' | '-' | '.')
    } else {
        tartomanyban(NEV_FOLYT, u32::from(jel))
    }
}

/// Érvényes XML-karakter a sorvég-normalizálás után (a `\r` már nem fordul elő).
pub(super) fn xml_karakter(jel: char) -> bool {
    matches!(jel, '\t' | '\n') || (jel >= ' ' && jel != '\u{fffe}' && jel != '\u{ffff}')
}

/// Az XML szóköze (a `\r` a normalizálás után `\n`).
pub(super) fn xml_szokoz(jel: char) -> bool {
    matches!(jel, ' ' | '\t' | '\n' | '\r')
}

/// A Python `str.isspace()` szerinti szóköz.
pub(super) fn python_szokoz(jel: char) -> bool {
    tartomanyban(PY_SZOKOZ, u32::from(jel))
}

/// A Python `str.strip()` argumentum nélkül.
pub(super) fn python_levag(szoveg: &str) -> &str {
    szoveg.trim_matches(python_szokoz)
}

/// A Python `float()` által elfogadott tizedes számjegy értéke (ASCII és Unicode `Nd`).
pub(super) fn tizedes_szamjegy(jel: char) -> Option<u8> {
    if jel.is_ascii_digit() {
        return u8::try_from(u32::from(jel) - u32::from('0')).ok();
    }
    if jel.is_ascii() {
        return None;
    }
    let kod = u32::from(jel);
    let hely = SZAMJEGY_KEZDET.partition_point(|&kezdet| kezdet <= kod);
    let kezdet = *SZAMJEGY_KEZDET.get(hely.checked_sub(1)?)?;
    let eltolas = kod.checked_sub(kezdet)?;
    if eltolas < 10 {
        u8::try_from(eltolas).ok()
    } else {
        None
    }
}
