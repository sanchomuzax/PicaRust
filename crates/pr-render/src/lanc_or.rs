//! A `filters=` lánc őre (PicasaPy `ini/filter_guard.py`, #643).
//!
//! Az eredeti Picasa lánc-bejárója az első hibás tagnál megáll, és ami utána áll, az sem fut le.
//! Ezért új hibás tagot nem írunk ki; a kulcs előző értékében már ott lévőt változatlanul
//! megőrizzük (nem mi rontottuk el, eldobni adatvesztés volna).

use crate::kanonikus_adatok::{KANONIKUS_EFFEKTEK, OROKOLT_ALIASOK, PARAMETER_SZAMOK};

/// A `desat` örökölt alias paraméterkorlátja (`_LEGACY_ALIAS_MAX_PARAM_COUNTS`).
const ALIAS_PARAMETEREK: usize = 3;

/// A visszautasítás indoklása, ha az `uj` lánc olyan hibás tagot hoz, amely az `elozo`-ben nem
/// volt. A `hely` az ini-szakasz neve. A szöveg a PicasaPy üzenete, nagykötőjel nélkül.
pub fn visszautasitas(elozo: &str, uj: &str, hely: &str) -> Option<String> {
    let tagok: Vec<&str> = uj.split(';').filter(|tag| !tag.is_empty()).collect();
    let sorok: Vec<String> = tagok
        .iter()
        .enumerate()
        .filter(|(_, tag)| !elozo.split(';').any(|regi| regi == **tag))
        .filter_map(|(sorszam, tag)| {
            hiba(tag).map(|(fajta, reszlet)| {
                let mut sor = format!(
                    "  • {}. lépés ('{tag}'): {fajta} - {reszlet}",
                    sorszam + 1
                );
                let elveszo: Vec<String> = tagok[sorszam + 1..]
                    .iter()
                    .map(|tag| format!("'{tag}'"))
                    .collect();
                if !elveszo.is_empty() {
                    sor.push_str("; emiatt a Picasában NEM fut le utána: ");
                    sor.push_str(&elveszo.join(", "));
                }
                sor
            })
        })
        .collect();
    if sorok.is_empty() {
        return None;
    }
    Some(format!(
        "A szerkesztés nem menthető ([{hely}]): olyan lépés került a szerkesztési sorba, amelyet \
         az eredeti Picasa nem tud feldolgozni. A Picasa az ilyen lépésnél megáll, ezért nála az \
         utána következő szerkesztések sem futnának le - a kép egészen máshogy nézne ki, mint \
         itt.\nEzért a mentést visszautasítottuk: a kép korábbi, működő szerkesztése érintetlen \
         maradt.\n{}\n(Technikai részlet: filters='{uj}')",
        sorok.join("\n")
    ))
}

/// Egy lánc-tag hibája (fajta és magyarázat); hibátlan tagnál `None`.
fn hiba(tag: &str) -> Option<(&'static str, String)> {
    let Some((nev, maradek)) = tag.split_once('=').filter(|(nev, _)| !nev.is_empty()) else {
        return Some((
            "hiányzó `=`",
            "a tagnak `<név>=<flag>[,<paraméter>...]` alakúnak kell lennie".to_owned(),
        ));
    };
    let kicsi = nev.to_lowercase();
    let egyezik = |jelolt: &&&str| jelolt.to_lowercase() == kicsi;
    let kanonikus = KANONIKUS_EFFEKTEK
        .iter()
        .find(egyezik)
        .or_else(|| OROKOLT_ALIASOK.iter().find(egyezik));
    let Some(kanonikus) = kanonikus else {
        return Some((
            "ismeretlen szűrőnév",
            format!(
                "a(z) '{nev}' nevű szerkesztést az eredeti Picasa nem ismeri (nincs a kanonikus \
                 szűrőnév-táblában)"
            ),
        ));
    };
    let korlat = if OROKOLT_ALIASOK.contains(kanonikus) {
        ALIAS_PARAMETEREK
    } else {
        // ahol a regiszterből nem vezethető le a darabszám, ott nem ellenőrzünk
        PARAMETER_SZAMOK
            .iter()
            .find(|(jelolt, _)| jelolt == kanonikus)?
            .1
    };
    let mut mezok: Vec<&str> = maradek.split(',').skip(1).collect();
    while mezok.last() == Some(&"") {
        mezok.pop();
    }
    (mezok.len() > korlat).then(|| {
        (
            "túl sok paraméter",
            format!(
                "a(z) '{kanonikus}' legfeljebb {korlat} paramétert vár az engedélyező flag után, \
                 de {} érkezett",
                mezok.len()
            ),
        )
    })
}

#[cfg(test)]
#[path = "lanc_or_tesztek.rs"]
mod tesztek;
