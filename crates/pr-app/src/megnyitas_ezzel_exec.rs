//! A `.desktop` `Exec` sorából az indító argumentumlista (#332), a PicasaPy `exec_argv`
//! szabályai szerint. Héj nem értelmezi a sort: a kép útvonala mindig egyetlen argumentum.

use std::ffi::OsString;
use std::path::Path;

use super::Hiba;

/// A fájlt jelölő mezőkódok; az önálló kód helyére a kép útvonala kerül.
const FAJL_KODOK: [&str; 4] = ["%f", "%F", "%u", "%U"];

/// Az `Exec` sor argumentumai a képre. Ha a sorban nincs önálló fájlkód, a kép a végére kerül.
/// Hibás idézőjelezésre, illetve ha program híján a kép maga indulna, [`Hiba::HibasParancs`].
pub fn parancs_argumentumai(exec: &str, ut: &Path) -> Result<Vec<OsString>, Hiba> {
    let szavak = szavak(exec).ok_or(Hiba::HibasParancs)?;
    let fajlkod = |szo: &String| FAJL_KODOK.contains(&szo.as_str());
    let kep = || ut.as_os_str().to_owned();
    let potlas = (!szavak.iter().any(fajlkod)).then(kep);
    let argv: Vec<OsString> = szavak
        .iter()
        .filter_map(|szo| {
            if fajlkod(szo) {
                return Some(kep());
            }
            Some(kodok_nelkul(szo))
                .filter(|tiszta| !tiszta.is_empty())
                .map(OsString::from)
        })
        .chain(potlas)
        .collect();
    if argv.first().is_some_and(|elso| elso == ut.as_os_str()) {
        return Err(Hiba::HibasParancs);
    }
    Ok(argv)
}

/// A Python `shlex.split` (POSIX) szabályai: elválasztó a szóköz, a tabulátor és a sorvég;
/// idézőjelen kívül a `\` a következő jelet szó szerint veszi. `None`: lezáratlan sor.
fn szavak(sor: &str) -> Option<Vec<String>> {
    let mut ki = Vec::new();
    let mut szo: Option<String> = None;
    let mut jelek = sor.chars();
    while let Some(jel) = jelek.next() {
        match jel {
            ' ' | '\t' | '\r' | '\n' => ki.extend(szo.take()),
            '\\' => szo.get_or_insert_default().push(jelek.next()?),
            '"' | '\'' => idezett(&mut jelek, jel, szo.get_or_insert_default())?,
            egyeb => szo.get_or_insert_default().push(egyeb),
        }
    }
    ki.extend(szo.take());
    Some(ki)
}

/// Az idézett szakasz a nyitó jel után. Aposztrófok közt minden szó szerinti; idézőjelek közt a
/// `\` csak az idézőjel és a `\` elől tűnik el. `None`, ha a szakasz nem zárul le.
fn idezett(jelek: &mut impl Iterator<Item = char>, idezo: char, szo: &mut String) -> Option<()> {
    loop {
        match jelek.next()? {
            jel if jel == idezo => return Some(()),
            '\\' if idezo == '"' => {
                let utana = jelek.next()?;
                if utana != '"' && utana != '\\' {
                    szo.push('\\');
                }
                szo.push(utana);
            }
            jel => szo.push(jel),
        }
    }
}

/// A `%x` mezőkódok (`x` angol betű) kivétele; a `%%` egy valódi `%`.
fn kodok_nelkul(szo: &str) -> String {
    let mut ki = String::new();
    let mut jelek = szo.chars().peekable();
    while let Some(jel) = jelek.next() {
        if jel != '%' {
            ki.push(jel);
        } else if jelek.next_if(char::is_ascii_alphabetic).is_none() {
            // `%%` vagy magányos `%`: egy `%` marad
            jelek.next_if_eq(&'%');
            ki.push('%');
        }
    }
    ki
}
