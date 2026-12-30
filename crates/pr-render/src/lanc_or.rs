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
                let mut sor = format!("  • {}. lépés ('{tag}'): {fajta} - {reszlet}", sorszam + 1);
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

/// A szűrőnév kanonikus alakja a regiszter szerint, kis- és nagybetűtől
/// függetlenül keresve; ismeretlen névnél `None` (PicasaPy
/// `canonical_filter_name`, a `desat` örökölt alias is).
pub fn kanonikus_nev(nev: &str) -> Option<&'static str> {
    let kicsi = nev.to_lowercase();
    KANONIKUS_EFFEKTEK
        .iter()
        .chain(OROKOLT_ALIASOK)
        .find(|jelolt| jelolt.to_lowercase() == kicsi)
        .copied()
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

fn regi_szin(ertek: &str) -> bool {
    let ertek = ertek.trim();
    ertek.parse::<f64>().is_err()
        && matches!(ertek.len(), 6 | 8)
        && ertek.bytes().all(|bajt| bajt.is_ascii_hexdigit())
}

/// A lánc bővítése: az effekt a végére fűződik. A meglévő lánc a PicasaPy
/// írása szerint alakul (`EditSession.to_value`): üres tag kimarad, minden
/// tag pontosvesszővel zárul, az ismert név kanonikus alakot kap
/// (`Sepia=1;` helyett `sepia=1;`), a régi `colorfix` szín és hőmérséklet
/// sorrendje a natív sorrendre áll, az egyenlőségjel nélküli vagy üres
/// nevű tagra nincs eredmény (`None`), és a mappa nem íródik.
pub fn lanc_bovitese(lanc: &str, nev: &str) -> Option<String> {
    let mut uj_lanc = String::new();
    for tag in lanc.split(';').filter(|tag| !tag.is_empty()) {
        let (nyers_nev, maradek) = tag.split_once('=').filter(|(n, _)| !n.is_empty())?;
        let regi_nev = kanonikus_nev(nyers_nev).unwrap_or(nyers_nev);
        let mut parameterek: Vec<&str> = if maradek.is_empty() {
            Vec::new()
        } else {
            maradek.split(',').collect()
        };
        // a PicasaPy íráskor igazít, a pontos nevű tagot olvasáskor is: két hexa
        // mezőnél a két csere kioltja egymást
        let igazitasok = match (regi_nev, nyers_nev) {
            ("colorfix", "colorfix") => 2,
            ("colorfix", _) => 1,
            _ => 0,
        };
        for _ in 0..igazitasok {
            if parameterek.len() >= 2 && regi_szin(parameterek[1]) {
                if parameterek.len() == 2 {
                    parameterek.insert(1, "0.000000");
                } else {
                    parameterek.swap(1, 2);
                }
            }
        }
        uj_lanc.push_str(regi_nev);
        uj_lanc.push('=');
        uj_lanc.push_str(&parameterek.join(","));
        uj_lanc.push(';');
    }
    uj_lanc.push_str(match nev {
        "unsharp" => "unsharp2=1,0.600000;",
        _ => return Some(format!("{uj_lanc}{nev}=1;")),
    });
    Some(uj_lanc)
}

#[cfg(test)]
#[path = "lanc_or_tesztek.rs"]
mod tesztek;
