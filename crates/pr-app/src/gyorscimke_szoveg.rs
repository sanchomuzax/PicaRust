//! A gyorscímke-modell szövegszabályai a PicasaPy Python- és QML-oldali viselkedése szerint.

/// A Python `str.split()` és `str.strip()` elválasztója: a Rust szóközei és az U+001C..U+001F.
pub(super) fn python_ures(jel: char) -> bool {
    jel.is_whitespace() || ('\u{1c}'..='\u{1f}').contains(&jel)
}

/// A Python `str.strip()`.
pub(super) fn vagott(szoveg: &str) -> &str {
    szoveg.trim_matches(python_ures)
}

/// A PicasaPy `_clean_keyword`-je: a vessző a címketár elválasztója, ezért szóközzé válik,
/// a szóközsorok egy szóközre húzódnak, a két vég levágódik.
pub(super) fn tisztitott(szoveg: &str) -> String {
    szoveg
        .split(|jel| jel == ',' || python_ures(jel))
        .filter(|resz| !resz.is_empty())
        .collect::<Vec<_>>()
        .join(" ")
}

/// Egy kép címkéi az index nyers értékeiből: levágva, az üresek nélkül (`_split_keywords`).
pub(super) fn kep_cimkei(nyers: &[String]) -> impl Iterator<Item = &str> + '_ {
    nyers
        .iter()
        .map(|cimke| vagott(cimke))
        .filter(|cimke| !cimke.is_empty())
}

/// Az Autofill jelöltforrásának tokenjei (`0x00437380`, `0x009881d0`): az elemek vesszőnél
/// bontva, szóközvágás nélkül; csak az üres token marad ki. A bontó 128 bájtos levágása
/// tudatosan hiányzik (ld. a modell fejkommentjét).
pub(super) fn jelolt_tokenek(nyers: &[String]) -> impl Iterator<Item = &str> + '_ {
    nyers
        .iter()
        .flat_map(|elem| elem.split(','))
        .filter(|token| !token.is_empty())
}

/// A QML `text.trim().length === 0` feltétele: a Rust szóközei és az U+FEFF.
pub(super) fn qml_ures(szoveg: &str) -> bool {
    szoveg
        .chars()
        .all(|jel| jel.is_whitespace() || jel == '\u{feff}')
}

/// A Python `str.casefold()` a szabványkönyvtár betűváltásaiból összerakva. A teljes
/// jelkészletet teszt veti össze a mért eltéréstáblával.
pub(super) fn casefold(szoveg: &str) -> String {
    szoveg.chars().map(hajtott_jel).collect()
}

fn hajtott_jel(jel: char) -> String {
    match jel {
        // a pont nélküli i a nagybetűjén át az ASCII i betűvé válna; az U+1DF95 újabb, mint
        // a PicasaPy Pythonjának Unicode-táblája, ott változatlan marad
        'ı' | '\u{1df95}' => String::from(jel),
        // a cseroki betűk hajtott alakja a nagybetű
        '\u{13a0}'..='\u{13f5}' | '\u{13f8}'..='\u{13fd}' | '\u{ab70}'..='\u{abbf}' => {
            jel.to_uppercase().collect()
        }
        _ => jel
            .to_lowercase()
            .flat_map(char::to_uppercase)
            .flat_map(char::to_lowercase)
            .collect(),
    }
}
