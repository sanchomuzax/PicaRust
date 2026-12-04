//! A zenefájl mentendő útvonala a PicasaPy `to_local_path` függvénye szerint (#279).
//!
//! Az útvonalszabály paraméter, nem a futó gépé, és a Python `pathlib` alakját a modul maga
//! állítja elő: a Windows-ág Linuxon, a POSIX-ág Windowson is ugyanazt adja.

use super::szelek_nelkul;

/// Melyik rendszer útvonalszabályai érvényesek.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum UtSzabaly {
    /// Linux és macOS.
    Posix,
    /// Meghajtóbetűk, hálózati megosztások, fordított perjel.
    Windows,
}

impl UtSzabaly {
    /// A futó program rendszerének szabálya.
    #[must_use]
    pub const fn futo() -> Self {
        if cfg!(windows) {
            Self::Windows
        } else {
            Self::Posix
        }
    }
}

/// A zenefájl mentendő alakja: szélső szóköz le, `file:` URL helyi útra, a fölös
/// elválasztók és `.` részek nélkül. Üres bemenet üres marad.
#[must_use]
pub fn helyi_utvonal(szoveg: &str, szabaly: UtSzabaly) -> String {
    let be = szelek_nelkul(szoveg);
    let ut = be
        .strip_prefix("file:")
        .map_or_else(|| be.to_owned(), |resz| url_utvonal(resz, szabaly));
    if ut.is_empty() {
        return ut;
    }
    match szabaly {
        UtSzabaly::Posix => posix_alak(&ut),
        UtSzabaly::Windows => windows_alak(&ut),
    }
}

/// A `file:` utáni rész helyi útvonalként; a lekérdezés és a horgony elmarad.
fn url_utvonal(resz: &str, szabaly: UtSzabaly) -> String {
    let resz = resz.find(['?', '#']).map_or(resz, |hely| &resz[..hely]);
    let (gep, ut) = resz.strip_prefix("//").map_or(("", resz), |tobbi| {
        tobbi.split_at(tobbi.find('/').unwrap_or(tobbi.len()))
    });
    let ut = szazalek_nelkul(ut);
    if !gep.is_empty() {
        return format!("//{gep}{ut}");
    }
    match szabaly {
        UtSzabaly::Posix => ut,
        UtSzabaly::Windows => meghajto_perjel_nelkul(&ut).to_owned(),
    }
}

/// A `/C:/...` alak elejéről a perjel lekerül (Windows `file:///C:/...`).
pub(super) fn meghajto_perjel_nelkul(ut: &str) -> &str {
    match ut.as_bytes() {
        [b'/', betu, b':'] | [b'/', betu, b':', b'/' | b'\\', ..] if betu.is_ascii_alphabetic() => {
            &ut[1..]
        }
        _ => ut,
    }
}

/// A `%XX` sorozatok feloldása; a csonka sorozat szó szerint marad.
fn szazalek_nelkul(szoveg: &str) -> String {
    let hexa = |bajt: Option<&u8>| bajt.and_then(|&b| char::from(b).to_digit(16));
    let be = szoveg.as_bytes();
    let mut ki = Vec::with_capacity(be.len());
    let mut hely = 0;
    while let Some(&bajt) = be.get(hely) {
        let kod = (bajt == b'%')
            .then(|| Some(hexa(be.get(hely + 1))? * 16 + hexa(be.get(hely + 2))?))
            .flatten()
            .and_then(|kod| u8::try_from(kod).ok());
        ki.push(kod.unwrap_or(bajt));
        hely += if kod.is_some() { 3 } else { 1 };
    }
    String::from_utf8_lossy(&ki).into_owned()
}

/// Az útvonal nem üres részei a `.` nélkül.
fn reszek(ut: &str, elvalaszto: char) -> Vec<&str> {
    ut.split(elvalaszto)
        .filter(|resz| !resz.is_empty() && *resz != ".")
        .collect()
}

fn pont_ha_ures(ut: String) -> String {
    if ut.is_empty() {
        ".".to_owned()
    } else {
        ut
    }
}

/// A Python `PurePosixPath` szöveges alakja; a pontosan két kezdő perjel megmarad.
fn posix_alak(ut: &str) -> String {
    let gyoker = match ut.len() - ut.trim_start_matches('/').len() {
        0 => "",
        2 => "//",
        _ => "/",
    };
    pont_ha_ures(format!("{gyoker}{}", reszek(ut, '/').join("/")))
}

/// A Python `PureWindowsPath` szöveges alakja.
fn windows_alak(ut: &str) -> String {
    let ut = ut.replace('/', "\\");
    let (meghajto, gyoker, maradek) = windows_gyoker(&ut);
    let gyoker = if gyoker.is_empty() && megosztas_gyokere_hianyzik(meghajto) {
        "\\"
    } else {
        gyoker
    };
    let reszek = reszek(maradek, '\\');
    // meghajtó és gyökér nélkül a meghajtónak látszó első rész `.\` előtagot kap
    let elotag = if meghajto.is_empty()
        && gyoker.is_empty()
        && reszek.first().is_some_and(|r| meghajto_hossza(r).is_some())
    {
        ".\\"
    } else {
        ""
    };
    pont_ha_ures(format!("{meghajto}{gyoker}{elotag}{}", reszek.join("\\")))
}

/// A meghajtójel bájthossza, ha a második karakter kettőspont.
fn meghajto_hossza(ut: &str) -> Option<usize> {
    ut.char_indices()
        .nth(1)
        .filter(|&(_, jel)| jel == ':')
        .map(|(hely, _)| hely + 1)
}

/// A Python `ntpath.splitroot` a már fordított perjeles útra:
/// (meghajtó vagy hálózati megosztás, gyökér, maradék).
fn windows_gyoker(ut: &str) -> (&str, &str, &str) {
    if ut.starts_with("\\\\") {
        let unc = ut
            .get(..8)
            .is_some_and(|eleje| eleje.eq_ignore_ascii_case("\\\\?\\UNC\\"));
        let kezdet = if unc { 8 } else { 2 };
        let kovetkezo = |tol: usize| ut[tol..].find('\\').map(|hely| tol + hely);
        return kovetkezo(kezdet)
            .and_then(|elso| kovetkezo(elso + 1))
            .map_or((ut, "", ""), |veg| {
                (&ut[..veg], &ut[veg..=veg], &ut[veg + 1..])
            });
    }
    if let Some(maradek) = ut.strip_prefix('\\') {
        return ("", "\\", maradek);
    }
    let (meghajto, utana) = ut.split_at(meghajto_hossza(ut).unwrap_or(0));
    match utana.strip_prefix('\\') {
        Some(maradek) if !meghajto.is_empty() => (meghajto, "\\", maradek),
        _ => (meghajto, "", utana),
    }
}

/// A gyökér nélküli `\\gép\megosztás` alak gyökeret kap (a `\\?\` és `\\.\` eszköz nem).
fn megosztas_gyokere_hianyzik(meghajto: &str) -> bool {
    if !meghajto.starts_with('\\') || meghajto.ends_with('\\') {
        return false;
    }
    let reszek: Vec<&str> = meghajto.split('\\').collect();
    match reszek.as_slice() {
        [_, _, gep, _] => !"?.".contains(gep),
        _ => reszek.len() == 6,
    }
}
