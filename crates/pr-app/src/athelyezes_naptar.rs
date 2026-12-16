//! A dátummező lenyíló naptára (#548): a PicasaPy `DateCalendarPopup.qml` számításai. A hónap
//! egyetlen szám (`év * 12 + hónap - 1`), így a lapozás egyszerű összeadás.

use crate::oldalsav::{naptar_datum, HONAPOK};

use super::uj_mappa::datum_iso;

/// Egy nap a hatsoros, hétfővel kezdődő rácsban.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RacsNap {
    pub iso: String,
    pub nap: i64,
    /// A szomszéd hónapok napjai látszanak, de nem választhatók.
    pub sajat_honap: bool,
}

/// A hónap első napja az 1970-01-01-től számolt napokban.
fn elso_nap(ev: i64, honap: i64) -> i64 {
    // márciussal kezdődő év: a szökőnap az év végére kerül
    let ev = if honap <= 2 { ev - 1 } else { ev };
    let honap_kezdet = if honap > 2 { honap - 3 } else { honap + 9 };
    let era = ev.div_euclid(400);
    let ev_era = ev - era * 400;
    let nap_era = ev_era * 365 + ev_era / 4 - ev_era / 100 + (153 * honap_kezdet + 2) / 5;
    era * 146_097 + nap_era - 719_468
}

/// A hónap 42 cellája.
pub fn racs(honap_szam: i32) -> Vec<RacsNap> {
    let (ev, honap) = (
        i64::from(honap_szam.div_euclid(12)),
        i64::from(honap_szam.rem_euclid(12)) + 1,
    );
    let elso = elso_nap(ev, honap);
    // 1970-01-01 csütörtök volt: a hétfő a 0. nap
    let kezdet = elso - (elso + 3).rem_euclid(7);
    (0..42)
        .filter_map(|eltolas| naptar_datum((kezdet + eltolas) * 86_400))
        .map(|(nap_eve, nap_honapja, nap)| RacsNap {
            iso: format!("{nap_eve:04}-{nap_honapja:02}-{nap:02}"),
            nap,
            sajat_honap: i64::try_from(nap_honapja).is_ok_and(|h| h == honap),
        })
        .collect()
}

/// A lapozó sáv felirata, ahogy a magyar Qt írja: „július 2024”.
pub fn cim(honap_szam: i32) -> String {
    let nev = usize::try_from(honap_szam.rem_euclid(12))
        .ok()
        .and_then(|hely| HONAPOK.get(hely))
        .map_or_else(String::new, |nev| nev.to_lowercase());
    format!("{nev} {}", honap_szam.div_euclid(12))
}

/// A nyitáskor látszó hónap: a mező napjáé, üres vagy hibás mezőnél a mai (`ma` ISO alakban).
pub fn mutatott_honap(mezo: &str, ma: &str) -> i32 {
    let honap_szam = |iso: &str| -> Option<i32> {
        let mut reszek = iso.split('-');
        let ev: i32 = reszek.next()?.parse().ok()?;
        let honap: i32 = reszek.next()?.parse().ok()?;
        Some(ev * 12 + honap - 1)
    };
    datum_iso(mezo)
        .and_then(|iso| honap_szam(&iso))
        .or_else(|| honap_szam(ma))
        .unwrap_or(0)
}

#[cfg(test)]
#[path = "athelyezes_naptar_tesztek.rs"]
mod tesztek;
