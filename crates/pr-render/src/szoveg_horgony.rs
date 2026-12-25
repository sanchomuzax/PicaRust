//! A felirat helyének közös szabálya (#843), az eredeti Picasa 3.9 mérése szerint: a mentett
//! `x`, `y` mindig a szövegdoboz bal felső sarka, a forgatás e pont körül történik, az igazítás
//! csak a sorokat rendezi a dobozon belül, a sorok egymástól betűméretnyire vannak. A mentett
//! és a szerkesztett felirat rajzolója és a szerkesztő helyszámítása is ezt követi.

/// A sorok távolsága: a betűméret (em), a mért kétsoros feliratok szerint.
pub fn sortavolsag(betu_px: f64) -> f64 {
    betu_px
}

/// A doboz magassága: az első sor a betű teljes magassága, a többi sor a sorközzel növeli.
pub fn doboz_magassag(elso_sor: f64, betu_px: f64, sorok: usize) -> f64 {
    elso_sor + sortavolsag(betu_px) * sorok.saturating_sub(1) as f64
}

/// Egy `sor_szel` széles sor eleje a `doboz_szel` széles dobozban (0 bal, 1 közép, 2 jobb).
pub fn sor_bal(igazitas: u32, doboz_szel: f64, sor_szel: f64) -> f64 {
    match igazitas {
        1 => (doboz_szel - sor_szel) / 2.0,
        2 => doboz_szel - sor_szel,
        _ => 0.0,
    }
}

/// A doboz saját `(u, v)` pontja a bal felső sarkához képest, `forgatas` radiánnal elfordítva.
pub fn elforgatva((u, v): (f64, f64), forgatas: f64) -> (f64, f64) {
    let (sin, cos) = forgatas.sin_cos();
    (u * cos - v * sin, u * sin + v * cos)
}

/// A `(bal, felső, jobb, alsó)` téglalap elfordítva: a befoglalója a bal felső sarokhoz képest.
pub fn befoglalo(
    (bal, fent, jobb, lent): (f64, f64, f64, f64),
    forgatas: f64,
) -> (f64, f64, f64, f64) {
    [(bal, fent), (jobb, fent), (jobb, lent), (bal, lent)]
        .map(|pont| elforgatva(pont, forgatas))
        .into_iter()
        .fold((f64::MAX, f64::MAX, f64::MIN, f64::MIN), |a, (x, y)| {
            (a.0.min(x), a.1.min(y), a.2.max(x), a.3.max(y))
        })
}

/// A `rotate=` képre a szerkesztőben írt új felirat mentett szöge: a kép negyedfordulataival
/// ellentétes, hogy a képernyőn állva látsszon (mérve: `rotate(1)` mellett -1.570796).
pub fn uj_felirat_szoge(lepes: u8) -> f64 {
    use std::f64::consts::{FRAC_PI_2, PI};
    match lepes % 4 {
        1 => -FRAC_PI_2,
        2 => -PI,
        3 => FRAC_PI_2,
        _ => 0.0,
    }
}

#[cfg(test)]
#[path = "szoveg_horgony_tesztek.rs"]
mod tesztek;
