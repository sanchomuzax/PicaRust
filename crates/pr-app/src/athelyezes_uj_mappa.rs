//! Áthelyezés új mappába (#548): a mappanév és a dátum ellenőrzése, a mappa létrehozása.
//!
//! Mérce: PicasaPy `fileops/new_folder.py`, `ujmappa_datum.js`, `FolderPropertiesDialog.qml` és
//! `fileops_controller_move_mixin.py` (`moveSelectionToNewFolder`).

use std::path::{Path, PathBuf};

use pr_ini::tulajdonsag::{mappa_tulajdonsagok_ir, MappaTulajdonsagok};

/// A Windowson tiltott karakterek Linuxon is tiltottak (PicasaPy `_TILTOTT_KARAKTEREK`).
const TILTOTT: &str = "<>:\"/\\|?*";

/// A levágott mappanév, vagy a felhasználónak szóló ok.
pub fn mappanev(nev: &str) -> Result<String, String> {
    let nev = nev.trim();
    if nev.is_empty() {
        return Err("A mappanév nem lehet üres.".to_owned());
    }
    if let Some(tiltott) = nev.chars().find(|c| TILTOTT.contains(*c)) {
        return Err(format!(
            "A mappanév nem tartalmazhatja ezt a karaktert: „{tiltott}”."
        ));
    }
    Ok(nev.to_owned())
}

/// Év, hónap, nap, ha a nap létezik.
fn nap(ev: &str, ho: &str, nap: &str) -> Option<(u32, u32, u32)> {
    let szam = |szoveg: &str| -> Option<u32> {
        let csak_szamjegy = !szoveg.is_empty() && szoveg.bytes().all(|b| b.is_ascii_digit());
        csak_szamjegy.then(|| szoveg.parse().ok()).flatten()
    };
    if ev.len() != 4 || ho.len() > 2 || nap.len() > 2 {
        return None;
    }
    let (ev, ho, nap) = (szam(ev)?, szam(ho)?, szam(nap)?);
    (ev > 0 && (1..=honap_hossza(ev, ho)?).contains(&nap)).then_some((ev, ho, nap))
}

fn honap_hossza(ev: u32, ho: u32) -> Option<u32> {
    let szokoev = ev.is_multiple_of(4) && (!ev.is_multiple_of(100) || ev.is_multiple_of(400));
    Some(match ho {
        1 | 3 | 5 | 7 | 8 | 10 | 12 => 31,
        4 | 6 | 9 | 11 => 30,
        2 if szokoev => 29,
        2 => 28,
        _ => return None,
    })
}

fn iso((ev, ho, nap): (u32, u32, u32)) -> String {
    format!("{ev:04}-{ho:02}-{nap:02}")
}

/// A hónapok magyar neve és rövid alakja januártól, ahogy a dátummező elfogadja.
const HONAPNEVEK: [(&str, &str); 12] = [
    ("január", "jan"),
    ("február", "febr"),
    ("március", concat!("má", "rc")),
    ("április", concat!("á", "pr")),
    ("május", "máj"),
    ("június", concat!("jú", "n")),
    ("július", concat!("jú", "l")),
    ("augusztus", "aug"),
    ("szeptember", "szept"),
    ("október", "okt"),
    ("november", "nov"),
    ("december", "dec"),
];

/// A hónap sorszáma és a mező szövege a hónapnév nélkül, ha a név szerepel benne. A hosszú alak
/// előbb kell keresni, mert a rövid a hosszú eleje is lehet.
fn honapnev(mezo: &str) -> Option<(u32, String)> {
    let kicsiben = mezo.to_lowercase();
    let keres = |rovid: bool| {
        HONAPNEVEK.iter().enumerate().find_map(|(hely, nevek)| {
            let nev = if rovid { nevek.1 } else { nevek.0 };
            // a név csak önálló szóként állhat: betű nem tapadhat hozzá egyik oldalról sem
            let kezdet = kicsiben
                .match_indices(nev)
                .map(|(hely, _)| hely)
                .find(|&kezdet| {
                    let elotte = kicsiben[..kezdet].chars().next_back();
                    let utana = kicsiben[kezdet + nev.len()..].chars().next();
                    elotte.is_none_or(|c| !c.is_alphabetic())
                        && utana.is_none_or(|c| !c.is_alphabetic())
                })?;
            // a maradék a kisbetűs szövegből jön, így a vágás helye nem csúszik el
            let maradek = format!("{}{}", &kicsiben[..kezdet], &kicsiben[kezdet + nev.len()..]);
            u32::try_from(hely + 1).ok().map(|ho| (ho, maradek))
        })
    };
    keres(false).or_else(|| keres(true))
}

/// A dátummező ISO alakja: üres mezőre üres szöveg, hibásra `None`. Az ISO alak mellett a magyar
/// sorrendet (év, hónap, nap) fogadja el, a hónap nevét is (a PicasaPy `_fieldToIso`
/// hónapnév-keresése szerint): ilyenkor az év és a nap száma marad a mezőben.
pub fn datum_iso(mezo: &str) -> Option<String> {
    let mezo = mezo.trim();
    if mezo.is_empty() {
        return Some(String::new());
    }
    if let Some((ho, maradek)) = honapnev(mezo) {
        // a hónap nevén kívül betű nem maradhat a mezőben
        if maradek.chars().any(|c| c.is_alphabetic()) {
            return None;
        }
        let reszek: Vec<&str> = maradek
            .split(|c: char| !c.is_ascii_digit())
            .filter(|resz| !resz.is_empty())
            .collect();
        return match reszek[..] {
            [ev, n] => nap(ev, &ho.to_string(), n).map(iso),
            _ => None,
        };
    }
    let reszek: Vec<&str> = mezo
        .split(|c: char| !c.is_ascii_digit())
        .filter(|resz| !resz.is_empty())
        .collect();
    match reszek[..] {
        [ev, ho, n] => nap(ev, ho, n).map(iso),
        _ => None,
    }
}

/// Az ISO dátum a magyar rövid alakban, ahogy a mező mutatja.
pub fn datum_mezo(iso: &str) -> String {
    if iso.is_empty() {
        String::new()
    } else {
        format!("{}.", iso.replace('-', ". "))
    }
}

/// A kép idejének napja egy másodperccel később (az eredeti Picasa `0x005e9a47`); idő nélkül,
/// vagy érvénytelen időnél a `ma`.
pub fn kezdo_datum(felvetel: Option<&str>, ma: &str) -> String {
    felvetel
        .and_then(masodperccel_kesobbi_nap)
        .unwrap_or_else(|| ma.to_owned())
}

/// Az „Új album…” kezdő dátuma a kép menüjéből (PicasaPy `albumDatum`): a kép ideje mínusz egy
/// másodperc napja; idő nélkül vagy érvénytelen időnél üres.
pub fn album_kezdo_datum(felvetel: Option<&str>) -> String {
    felvetel
        .and_then(masodperccel_korabbi_nap)
        .unwrap_or_default()
}

fn masodperccel_korabbi_nap(felvetel: &str) -> Option<String> {
    let (datum, ido) = match felvetel.trim().split_once(['T', ' ']) {
        Some((datum, ido)) => (datum, Some(ido)),
        None => (felvetel.trim(), None),
    };
    if ido.is_some_and(|ido| !ervenyes_ido(ido)) {
        return None;
    }
    let mut reszek = datum.split('-');
    let (ev, ho, n) = nap(reszek.next()?, reszek.next()?, reszek.next()?)?;
    // a PicasaPy csak a teljes `óó:pp:mm` alakot olvassa, minden más éjfélnek számít
    let ejfel_utan = ido.is_some_and(|ido| {
        ido.as_bytes().get(2) == Some(&b':')
            && ido.as_bytes().get(5) == Some(&b':')
            && !ido.starts_with("00:00:00")
    });
    if ejfel_utan {
        return Some(iso((ev, ho, n)));
    }
    Some(iso(if n > 1 {
        (ev, ho, n - 1)
    } else if ho > 1 {
        (ev, ho - 1, honap_hossza(ev, ho - 1)?)
    } else {
        (ev - 1, 12, 31)
    }))
}

/// Hamis, ha az `óó:pp:mm` alakú idő nem létezik; ami nem ilyen alakú, azt a PicasaPy `_IDO`
/// mintája sem olvassa, az nem hiba.
fn ervenyes_ido(ido: &str) -> bool {
    let ketjegyu = |resz: Option<&str>| {
        resz.filter(|resz| resz.len() == 2 && resz.bytes().all(|b| b.is_ascii_digit()))
            .and_then(|resz| resz.parse::<u32>().ok())
    };
    let kettospont = |hely: usize| ido.as_bytes().get(hely) == Some(&b':');
    let idopont = (
        ketjegyu(ido.get(0..2)),
        ketjegyu(ido.get(3..5)),
        ketjegyu(ido.get(6..8)),
    );
    match idopont {
        (Some(ora), Some(perc), Some(mp)) if kettospont(2) && kettospont(5) => {
            ora < 24 && perc < 60 && mp < 60
        }
        _ => true,
    }
}

fn masodperccel_kesobbi_nap(felvetel: &str) -> Option<String> {
    let (datum, ido) = match felvetel.trim().split_once(['T', ' ']) {
        Some((datum, ido)) => (datum, Some(ido)),
        None => (felvetel.trim(), None),
    };
    if ido.is_some_and(|ido| !ervenyes_ido(ido)) {
        return None;
    }
    let mut reszek = datum.split('-');
    let (ev, ho, n) = nap(reszek.next()?, reszek.next()?, reszek.next()?)?;
    if !ido.is_some_and(|ido| ido.starts_with("23:59:59")) {
        return Some(iso((ev, ho, n)));
    }
    Some(iso(if n < honap_hossza(ev, ho)? {
        (ev, ho, n + 1)
    } else if ho < 12 {
        (ev, ho + 1, 1)
    } else {
        (ev + 1, 1, 1)
    }))
}

/// Az új mappa a `szulo` alatt, a tulajdonságaival. Bukáskor a lemezen nem marad semmi.
pub fn letrehoz(szulo: &Path, nev: &str, t: &MappaTulajdonsagok) -> Result<PathBuf, String> {
    let ut = szulo.join(mappanev(nev)?);
    let foglalt = || format!("Már létezik ilyen nevű mappa: {}", ut.display());
    if ut.symlink_metadata().is_ok() {
        return Err(foglalt());
    }
    std::fs::create_dir(&ut).map_err(|hiba| match hiba.kind() {
        std::io::ErrorKind::AlreadyExists => foglalt(),
        _ => format!(
            "A mappát nem sikerült létrehozni ({}): {hiba}",
            ut.display()
        ),
    })?;
    if let Err(hiba) = mappa_tulajdonsagok_ir(&ut, t) {
        // a saját, még üres mappánkat visszavesszük
        let _ = std::fs::remove_dir(&ut);
        return Err(format!(
            "A mappa tulajdonságait nem sikerült menteni ({}): {hiba}",
            ut.display()
        ));
    }
    Ok(ut)
}

#[cfg(test)]
#[path = "athelyezes_uj_mappa_tesztek.rs"]
mod tesztek;
