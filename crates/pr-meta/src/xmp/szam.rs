//! A Python `float()` szövegértelmezése (a `_szam` segéd a régiók méreteihez).

use super::karakter::{python_szokoz, tizedes_szamjegy};

/// A Python `float(szoveg)` eredménye, vagy `None`, ha a Python `ValueError`-t dobna.
///
/// Szabályok: az ASCII jelek változatlanok maradnak, és a C `isspace` hat szóköze a két végen
/// eltűnik; a nem ASCII Unicode szóközök szóközzé válnak, így szintén eltűnnek a két végen; a
/// Unicode tizedes számjegyek ASCII-vá válnak; az alsóvonás csak két számjegy között állhat
/// (`1_0`); a `nan`, `inf` és `infinity` (előjellel, kis-nagybetű nélkül) is érvényes. A
/// túlcsordulás `inf`, az alulcsordulás `0.0`.
pub(super) fn python_float(szoveg: &str) -> Option<f64> {
    let mut atirt = String::with_capacity(szoveg.len());
    for jel in szoveg.chars() {
        if jel.is_ascii() {
            atirt.push(jel);
        } else if python_szokoz(jel) {
            atirt.push(' ');
        } else {
            let ertek = tizedes_szamjegy(jel)?;
            atirt.push(char::from(b'0' + ertek));
        }
    }
    let levagott =
        atirt.trim_matches(|jel| matches!(jel, ' ' | '\t' | '\n' | '\r' | '\x0b' | '\x0c'));
    let szam = alahuzas_nelkul(levagott)?;
    szam.parse::<f64>().ok()
}

/// Az alsóvonások eltávolítása a Python szabálya szerint: csak számjegyek között.
fn alahuzas_nelkul(szoveg: &str) -> Option<String> {
    if !szoveg.contains('_') {
        return Some(szoveg.to_owned());
    }
    let jelek: Vec<char> = szoveg.chars().collect();
    let mut ki = String::with_capacity(szoveg.len());
    for (hely, jel) in jelek.iter().enumerate() {
        if *jel != '_' {
            ki.push(*jel);
            continue;
        }
        let elozo_szamjegy = hely
            .checked_sub(1)
            .and_then(|elozo| jelek.get(elozo))
            .is_some_and(char::is_ascii_digit);
        let kovetkezo_szamjegy = jelek.get(hely + 1).is_some_and(char::is_ascii_digit);
        if !(elozo_szamjegy && kovetkezo_szamjegy) {
            return None;
        }
    }
    Some(ki)
}
