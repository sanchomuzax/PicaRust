//! A Slint billentyűeseményének fordítása a kötéstábla billentyűnevére.

use slint::platform::Key;

fn billentyunev(karakter: char) -> Option<String> {
    const NEVESEK: &[(Key, &str)] = &[
        (Key::Escape, "Esc"),
        (Key::Return, "Enter"),
        (Key::Delete, "Delete"),
        (Key::Home, "Home"),
        (Key::End, "End"),
        (Key::LeftArrow, "Left"),
        (Key::RightArrow, "Right"),
        (Key::Tab, "Tab"),
        // a Shift+Tab külön karakterként érkezik
        (Key::Backtab, "Tab"),
        (Key::F1, "F1"),
        (Key::F2, "F2"),
        (Key::F3, "F3"),
        (Key::F4, "F4"),
        (Key::F5, "F5"),
        (Key::F6, "F6"),
        (Key::F7, "F7"),
        (Key::F8, "F8"),
        (Key::F9, "F9"),
        (Key::F10, "F10"),
        (Key::F11, "F11"),
        (Key::F12, "F12"),
    ];
    if let Some((_, nev)) = NEVESEK.iter().find(|(k, _)| char::from(*k) == karakter) {
        return Some((*nev).to_string());
    }
    karakter
        .is_ascii_alphanumeric()
        .then(|| karakter.to_ascii_uppercase().to_string())
}

/// A Slint billentyűeseményéből a kötéstábla billentyűneve, például `Ctrl+Shift+O`.
pub fn billentyu_neve(szoveg: &str, ctrl: bool, shift: bool, alt: bool) -> Option<String> {
    // az AltGr Ctrl+Alt-ként érkezik: karaktert ír, nem parancs
    if ctrl && alt {
        return None;
    }
    let mut karakterek = szoveg.chars();
    let (Some(karakter), None) = (karakterek.next(), karakterek.next()) else {
        return None;
    };
    let elotag: String = [(ctrl, "Ctrl+"), (alt, "Alt+"), (shift, "Shift+")]
        .into_iter()
        .filter_map(|(lenyomva, nev)| lenyomva.then_some(nev))
        .collect();
    billentyunev(karakter).map(|nev| elotag + &nev)
}
