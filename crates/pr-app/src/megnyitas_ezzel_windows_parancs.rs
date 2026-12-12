//! A Windows regisztrált megnyitó parancsából az indító argumentumlista (#395). A parancs a
//! `shell\open\command` alapértelmezett értéke, például `"C:\Program Files\X\x.exe" "%1"`.
//! Héj nem értelmezi a sort: a kép útvonala mindig egyetlen argumentum.
//!
//! Helyőrzők, mint a héjnál: `%1`, `%0`, `%l`, `%L` és `%*` a kép útvonala; `%2` és `%9` közt a
//! többi paraméter, itt üres. Ha a parancsban nincs a képet jelölő helyőrző, a kép a végére
//! kerül, mint a freedesktop-társításoknál (`megnyitas_ezzel_exec.rs`).

use std::ffi::{OsStr, OsString};
use std::path::Path;

use super::Hiba;

/// A végrehajtható fájlok kiterjesztései: az idézőjel nélküli, szóközös program útvonalát az
/// első ilyen kiterjesztés vége zárja, ha utána szóköz vagy a sor vége áll.
const VEGREHAJTHATOK: [&str; 4] = [".exe", ".cmd", ".bat", ".com"];

/// A parancs két része: a program útvonala és a hátralévő argumentumsor. `None`, ha a program
/// idézőjele lezáratlan, vagy a parancs üres.
pub fn program_es_argumentumok(parancs: &str) -> Option<(&str, &str)> {
    let eleje = parancs.trim_start();
    if let Some(idezett) = eleje.strip_prefix('"') {
        return idezett.split_once('"');
    }
    // az ASCII-kisbetűsítés nem változtat a bájtok számán, így a helyek az eredetire érvényesek
    let kisbetus = eleje.to_ascii_lowercase();
    let kiterjesztes_vege = VEGREHAJTHATOK
        .iter()
        .flat_map(|kiterjesztes| kisbetus.match_indices(kiterjesztes))
        .map(|(hely, jel)| hely + jel.len())
        .filter(|veg| {
            kisbetus[*veg..]
                .chars()
                .next()
                .is_none_or(char::is_whitespace)
        })
        .min();
    let veg = kiterjesztes_vege
        .or_else(|| eleje.find(char::is_whitespace))
        .unwrap_or(eleje.len());
    Some(eleje.split_at(veg)).filter(|(program, _)| !program.is_empty())
}

/// A parancs argumentumai a képre. Lezáratlan idézőjelre, üres programra és olyan programra,
/// amelynek a neve helyőrző vagy maga a kép (program híján a kép indulna), [`Hiba::HibasParancs`].
pub fn parancs_argumentumai(parancs: &str, ut: &Path) -> Result<Vec<OsString>, Hiba> {
    let (program, hatra) = program_es_argumentumok(parancs).ok_or(Hiba::HibasParancs)?;
    if program.is_empty() || program.contains('%') || OsStr::new(program) == ut.as_os_str() {
        return Err(Hiba::HibasParancs);
    }
    let (mut argumentumok, volt_kep) = szavak(hatra, ut.as_os_str()).ok_or(Hiba::HibasParancs)?;
    if !volt_kep {
        argumentumok.push(ut.as_os_str().to_owned());
    }
    let mut argv = vec![OsString::from(program)];
    argv.append(&mut argumentumok);
    Ok(argv)
}

/// Az argumentumsor szavai a helyőrzők behelyettesítésével; igaz, ha volt a képet jelölő
/// helyőrző. `None`: lezáratlan idézőjel.
fn szavak(sor: &str, kep: &OsStr) -> Option<(Vec<OsString>, bool)> {
    let mut ki = Vec::new();
    let mut volt_kep = false;
    let mut szo = OsString::new();
    let mut van_szo = false;
    // a szóban álló, üresen elhagyott helyőrző: ha más nem maradt, a szó sem marad
    let mut elhagyott = false;
    let mut idezetben = false;
    let mut jelek = sor.chars().peekable();
    while let Some(jel) = jelek.next() {
        match jel {
            '"' => {
                idezetben = !idezetben;
                van_szo = true;
            }
            jel if jel.is_whitespace() && !idezetben => {
                ki.extend(kesz_szo(szo, van_szo, elhagyott));
                (szo, van_szo, elhagyott) = (OsString::new(), false, false);
            }
            '%' => match jelek.peek().copied() {
                Some('0' | '1' | 'l' | 'L' | '*') => {
                    jelek.next();
                    szo.push(kep);
                    volt_kep = true;
                    van_szo = true;
                }
                // a további paraméterek helye: nincs mit behelyettesíteni
                Some('2'..='9') => {
                    jelek.next();
                    elhagyott = true;
                }
                _ => {
                    szo.push("%");
                    van_szo = true;
                }
            },
            egyeb => {
                szo.push(egyeb.to_string());
                van_szo = true;
            }
        }
    }
    if idezetben {
        return None;
    }
    ki.extend(kesz_szo(szo, van_szo, elhagyott));
    Some((ki, volt_kep))
}

/// A kész szó, kivéve, ha nincs, vagy csak elhagyott helyőrzőkből állt.
fn kesz_szo(szo: OsString, van_szo: bool, elhagyott: bool) -> Option<OsString> {
    (van_szo && !(szo.is_empty() && elhagyott)).then_some(szo)
}

#[cfg(test)]
#[path = "megnyitas_ezzel_windows_parancs_tesztek.rs"]
mod tesztek;
