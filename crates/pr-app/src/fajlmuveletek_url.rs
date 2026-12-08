//! A `file:` URL-ek és a helyi utak Qt nélküli megfeleltetése (#302).
//!
//! A PicasaPy a célt a QML `selectedFolder.toString()` alakjában kapja
//! (`QUrl.fromLocalFile`), és a `formatting.to_local_path` (`QUrl(...).toLocalFile()`)
//! oldja fel helyi úttá. A szabályokat a `tests/fajlmuveletek_meres.py` mért
//! táblái rögzítik.
//!
//! Nem követett Qt-viselkedés, mert a `std` nem ad hozzá eszközt, illetve a
//! mappaválasztó nem ad ilyen bemenetet: a nem ASCII kiszolgálónév IDNA
//! (punycode) alakja, az IPv4 rövid alakok átírása (`123` -> `0.0.0.123`) és a
//! szögletes zárójeles IPv6 kiszolgálónév.

use std::path::Path;

use super::ut::UtSzabaly;

/// Az ASCII jelek, amelyeket a `QUrl.toString()` az útrészben a vezérlőkön felül
/// is kódolva hagy.
const KODOLT_JELEK: &str = "\"#%<>?[\\]^`{|}";

/// A kiszolgálónév egy címkéjének leghosszabb megengedett alakja.
const LEGHOSSZABB_CIMKE: usize = 63;

/// A `QUrl("file:" + maradek).toLocalFile()` eredménye.
pub(crate) fn url_helyi_utja(maradek: &str) -> String {
    // A `#` a töredéket, az előtte álló `?` a lekérdezést nyitja meg.
    let hierarchia = maradek.split(['#', '?']).next().unwrap_or_default();
    let Some(tobbi) = hierarchia.strip_prefix("//") else {
        return szazalek_feloldas(hierarchia);
    };
    let (jogosultsag, ut) = tobbi.split_at(tobbi.find('/').unwrap_or(tobbi.len()));
    let ut = szazalek_feloldas(ut);
    match url_kiszolgalo(jogosultsag) {
        Some(nev) => format!("//{nev}{ut}"),
        None => ut,
    }
}

/// A QML `FolderDialog.selectedFolder.toString()` alakja a `moveConfirmDialog`
/// üzenetéhez. A már URL alakú bemenet változatlanul marad.
pub(crate) fn file_url_szoveg(ut: &Path, szabaly: UtSzabaly) -> String {
    let nyers = ut.to_string_lossy();
    if nyers.trim_start().starts_with("file:") {
        return nyers.into_owned();
    }
    let perjeles = match szabaly {
        UtSzabaly::Posix => nyers.into_owned(),
        UtSzabaly::Windows => nyers.replace('\\', "/"),
    };
    let perjeles = if !perjeles.starts_with('/') && perjeles.chars().nth(1) == Some(':') {
        format!("/{perjeles}")
    } else {
        perjeles
    };
    if let Some(halozati) = perjeles.strip_prefix("//") {
        let (nev, tobbi) = halozati.split_at(halozati.find('/').unwrap_or(halozati.len()));
        let nev = nev.to_lowercase();
        if ervenyes_kiszolgalo(&nev) {
            return format!("file://{nev}{}", utresz_kodolas(tobbi));
        }
    }
    // Az érvénytelen kiszolgálónév az útrészben marad (`file:////wsl$/...`).
    let sema = if perjeles.starts_with('/') {
        "file://"
    } else {
        "file:"
    };
    format!("{sema}{}", utresz_kodolas(&perjeles))
}

/// Az URL jogosultság-részéből a kiszolgálónév; a felhasználó és a kapu elmarad.
fn url_kiszolgalo(jogosultsag: &str) -> Option<String> {
    let gazda_es_kapu = jogosultsag.split_once('@').map_or(jogosultsag, |(_, g)| g);
    let gazda = gazda_es_kapu.split(':').next().unwrap_or_default();
    let nev = szazalek_feloldas(gazda).to_lowercase();
    ervenyes_kiszolgalo(&nev).then_some(nev)
}

fn ervenyes_kiszolgalo(nev: &str) -> bool {
    nev.strip_suffix('.')
        .unwrap_or(nev)
        .split('.')
        .all(|cimke| {
            !cimke.is_empty()
                && cimke.len() <= LEGHOSSZABB_CIMKE
                && !cimke.starts_with('-')
                && !cimke.ends_with('-')
                && cimke
                    .chars()
                    .all(|j| !j.is_ascii() || j.is_ascii_alphanumeric() || j == '-' || j == '_')
        })
}

fn utresz_kodolas(ut: &str) -> String {
    ut.chars()
        .map(|jel| {
            if jel.is_ascii_control() || KODOLT_JELEK.contains(jel) {
                format!("%{:02X}", u32::from(jel))
            } else {
                jel.to_string()
            }
        })
        .collect()
}

/// Egy URL-összetevő százalékos feloldása UTF-8-ként. Ha az összetevőben akár egy
/// `%` mögött nem áll két hexajegy, a Qt toleráns módja minden `%`-ot szó szerint hagy.
fn szazalek_feloldas(resz: &str) -> String {
    let mut darabok = resz.split('%');
    let eleje = darabok.next().unwrap_or_default();
    let Some(kodoltak) = darabok.map(kodolt_darab).collect::<Option<Vec<_>>>() else {
        return resz.to_owned();
    };
    let mut ki = eleje.to_owned();
    let mut bajtok = Vec::new();
    for (bajt, szo_szerint) in kodoltak {
        bajtok.push(bajt);
        if !szo_szerint.is_empty() {
            utf8_hozzafuzes(&mut ki, &bajtok);
            bajtok.clear();
            ki.push_str(szo_szerint);
        }
    }
    utf8_hozzafuzes(&mut ki, &bajtok);
    ki
}

/// Egy `%` utáni darab: a kódolt bájt és a mögötte szó szerint álló rész.
fn kodolt_darab(darab: &str) -> Option<(u8, &str)> {
    let hexa = darab.get(..2)?;
    if !hexa.bytes().all(|b| b.is_ascii_hexdigit()) {
        return None;
    }
    let bajt = u8::from_str_radix(hexa, 16).ok()?;
    Some((bajt, &darab[2..]))
}

/// Egymást követő kódolt bájtok UTF-8-ként: minden értelmezhetetlen bájt (a Unicode
/// nem-karaktereinek bájtjai is) egy-egy U+FFFD.
fn utf8_hozzafuzes(ki: &mut String, bajtok: &[u8]) {
    let mut maradek = bajtok;
    while let Some(&elso) = maradek.first() {
        let hossz = match elso {
            0xC2..=0xDF => 2,
            0xE0..=0xEF => 3,
            0xF0..=0xF4 => 4,
            _ => 1,
        };
        let jel = maradek
            .get(..hossz)
            .and_then(|r| std::str::from_utf8(r).ok())
            .and_then(|s| s.chars().next())
            .filter(|j| !nem_karakter(*j));
        ki.push(jel.unwrap_or(char::REPLACEMENT_CHARACTER));
        maradek = &maradek[jel.map_or(1, |_| hossz)..];
    }
}

fn nem_karakter(jel: char) -> bool {
    let kod = u32::from(jel);
    (0xFDD0..=0xFDEF).contains(&kod) || (kod & 0xFFFE) == 0xFFFE
}
