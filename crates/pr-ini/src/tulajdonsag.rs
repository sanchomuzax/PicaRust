//! Az új mappa tulajdonságai a `.picasa.ini` `[Picasa]` szakaszában (#548).

use std::io;
use std::path::Path;

use crate::iras::{betolt_vagy_ures, dokumentum_frissit};
use crate::{IniDocument, IniError};

/// A Mappa tulajdonságai ablak mezői; a `datum` ISO alakú (`ÉÉÉÉ-HH-NN`) vagy üres.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct MappaTulajdonsagok {
    pub datum: String,
    pub zene_be: bool,
    pub zene: String,
    pub hely: String,
    pub leiras: String,
}

/// A mezők kiírása a mappa ini-jébe a PicasaPy `moveSelectionToNewFolder` sorrendjében. Az üres
/// (vagy érvénytelen dátumú) mező kimarad; ha semmi nem írandó, a fájl sem keletkezik.
pub fn mappa_tulajdonsagok_ir(mappa: &Path, t: &MappaTulajdonsagok) -> io::Result<()> {
    dokumentum_frissit(&mappa.join(".picasa.ini"), true, |dokumentum| {
        let mut uj = mezo(
            dokumentum,
            "date",
            &variant_napok(&t.datum).unwrap_or_default(),
        )?;
        uj = mezo(&uj, "usemusic", if t.zene_be { "1" } else { "" })?;
        uj = mezo(&uj, "music", &t.zene)?;
        uj = mezo(&uj, "location", &t.hely)?;
        mezo(&uj, "description", &t.leiras)
    })
    .map(|_| ())
}

/// Egy meglévő mappa `[Picasa]/name` sora (#968). Egyező értéknél a fájlhoz nem nyúl.
pub fn mappa_nevet_ir(mappa: &Path, nev: &str) -> io::Result<()> {
    let cel = mappa.join(".picasa.ini");
    let jelenlegi = betolt_vagy_ures(&cel)?;
    if jelenlegi.section("Picasa").and_then(|sz| sz.get("name")) == Some(nev) {
        return Ok(());
    }
    mappa_modosit(&cel, |dokumentum| mezo(dokumentum, "name", nev))
}

/// Egy meglévő mappa helyszíne (`location`); a csupa szóköz érték törli a kulcsot.
pub fn mappa_helyszin_ir(mappa: &Path, helyszin: &str) -> io::Result<()> {
    mappa_modosit(&mappa.join(".picasa.ini"), |dokumentum| {
        mezo(dokumentum, "location", helyszin)
    })
}

/// Egy meglévő mappa kézi dátuma ISO napként; üres (vagy hibás) érték törli a kulcsot, ekkor a
/// dátum a képekből számolódik.
pub fn mappa_datum_ir(mappa: &Path, iso: &str) -> io::Result<()> {
    let ertek = variant_napok(iso).unwrap_or_default();
    mappa_modosit(&mappa.join(".picasa.ini"), |dokumentum| {
        mezo(dokumentum, "date", &ertek)
    })
}

/// Egy meglévő mappa zenéje: a `usemusic` jelző és a `music` útvonal egy írásban.
pub fn mappa_zene_ir(mappa: &Path, bekapcsolva: bool, zene: &str) -> io::Result<()> {
    mappa_modosit(&mappa.join(".picasa.ini"), |dokumentum| {
        let jelzo = mezo(dokumentum, "usemusic", if bekapcsolva { "1" } else { "" })?;
        mezo(&jelzo, "music", zene)
    })
}

fn mappa_modosit<F>(cel: &Path, modosit: F) -> io::Result<()>
where
    F: FnMut(&IniDocument) -> Result<IniDocument, IniError>,
{
    dokumentum_frissit(cel, true, modosit).map(|_| ())
}

/// Egy `[Picasa]` kulcs beállítása egy sorba húzott értékkel; a csupa szóköz érték törli.
/// Minden sortörés helyére egy szóköz kerül: a PicasaPy nyersen írná ki, ami az ini-t elrontja.
fn mezo(dokumentum: &IniDocument, kulcs: &str, ertek: &str) -> Result<IniDocument, IniError> {
    let egy_soros = ertek.replace("\r\n", "\n").replace(['\r', '\n'], " ");
    if egy_soros.trim().is_empty() {
        dokumentum.kulcs_torolve("Picasa", kulcs)
    } else {
        dokumentum.ertek_beallitva("Picasa", kulcs, &egy_soros)
    }
}

/// ISO nap a Picasa OLE Variant alakjában (napok 1899-12-30 óta, hat tizedessel); hibás dátumra
/// `None`. ISO-t a Picasa nem olvas vissza helyesen (PicasaPy `variant_ertek`).
fn variant_napok(iso: &str) -> Option<String> {
    let mut reszek = iso.trim().split('-');
    let (ev, ho, nap) = (reszek.next()?, reszek.next()?, reszek.next()?);
    if reszek.next().is_some() || (ev.len(), ho.len(), nap.len()) != (4, 2, 2) {
        return None;
    }
    let ev: i64 = ev.parse().ok()?;
    let ho: i64 = ho.parse().ok()?;
    let nap: i64 = nap.parse().ok()?;
    let szokoev = ev % 4 == 0 && (ev % 100 != 0 || ev % 400 == 0);
    let hossz = match ho {
        1 | 3 | 5 | 7 | 8 | 10 | 12 => 31,
        4 | 6 | 9 | 11 => 30,
        2 if szokoev => 29,
        2 => 28,
        _ => return None,
    };
    if ev < 1 || !(1..=hossz).contains(&nap) {
        return None;
    }
    // márciussal kezdődő év: a szökőnap az év végére kerül
    let (e, h) = if ho > 2 {
        (ev, ho - 3)
    } else {
        (ev - 1, ho + 9)
    };
    let napok = 365 * e + e / 4 - e / 100 + e / 400 + (153 * h + 2) / 5 + nap - 1;
    // 1899-12-30 ugyanebben a számolásban a 693899. nap
    Some(format!("{}.000000", napok - 693_899))
}

#[cfg(test)]
#[path = "tulajdonsag_tesztek.rs"]
mod tesztek;
