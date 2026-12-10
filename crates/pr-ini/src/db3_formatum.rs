//! A db3-átvétel szövegformái a PicasaPy szerint: `geotag=`, `priority=`, `albumorder=`, `faces=`.

use crate::is_python_whitespace;

/// A Python `format(szam, ".<pontossag>g")` megfelelője (felesleges nullák nélkül).
pub(crate) fn g_formatum(ertek: f64, pontossag: usize) -> String {
    if ertek.is_nan() {
        return "nan".to_owned();
    }
    if ertek.is_infinite() {
        return if ertek > 0.0 { "inf" } else { "-inf" }.to_owned();
    }
    if ertek == 0.0 {
        return if ertek.is_sign_negative() { "-0" } else { "0" }.to_owned();
    }
    let kitevos = format!("{:.*e}", pontossag.saturating_sub(1), ertek);
    let Some((mantissza, kitevo)) = kitevos.split_once('e') else {
        return kitevos;
    };
    let kitevo: i32 = kitevo.parse().unwrap_or(0);
    let hatar = i32::try_from(pontossag).unwrap_or(i32::MAX);
    if kitevo < -4 || kitevo >= hatar {
        let elojel = if kitevo < 0 { '-' } else { '+' };
        return format!("{}e{elojel}{:02}", nullak_levagva(mantissza), kitevo.abs());
    }
    let tizedes = usize::try_from(hatar - 1 - kitevo).unwrap_or(0);
    nullak_levagva(&format!("{ertek:.tizedes$}"))
}

fn nullak_levagva(szam: &str) -> String {
    if !szam.contains('.') {
        return szam.to_owned();
    }
    szam.trim_end_matches('0').trim_end_matches('.').to_owned()
}

/// A `priority=` értéke: mindig tizedes alakú (`3.0`, nem `3`).
pub(crate) fn prioritas_szoveg(ertek: f64) -> String {
    let mut szoveg = g_formatum(ertek, 6);
    if !szoveg.contains('.') && !szoveg.contains('e') {
        szoveg.push_str(".0");
    }
    szoveg
}

/// Az `albumorder=` egy helyének szövege: mindig tizedes alakú.
pub(crate) fn hely_szoveg(ertek: f64) -> String {
    let mut szoveg = g_formatum(ertek, 10);
    if !szoveg.contains('.') && !szoveg.contains('e') && !szoveg.contains('n') {
        szoveg.push_str(".0");
    }
    szoveg
}

/// A `geotag=` értéke: `szélesség,hosszúság`, mindig hat tizedessel; érvénytelen értékre `None`.
pub(crate) fn geotag_szoveg(szelesseg: f64, hosszusag: f64) -> Option<String> {
    if !(-90.0..=90.0).contains(&szelesseg) || !(-180.0..=180.0).contains(&hosszusag) {
        return None;
    }
    Some(format!("{szelesseg:.6},{hosszusag:.6}"))
}

/// A `rect64(<hex>)` belső értéke 16 jegyű kisbetűs alakban; érvénytelen szövegre `None`.
pub(crate) fn rect_kanonikus(nyers: &str) -> Option<String> {
    let nyers = nyers.trim_matches(is_python_whitespace);
    let belso = nyers.strip_prefix("rect64(")?.strip_suffix(')')?;
    if belso.is_empty() || belso.len() > 16 || !belso.chars().all(|c| c.is_ascii_hexdigit()) {
        return None;
    }
    Some(format!("{:0>16}", belso.to_ascii_lowercase()))
}

/// A `faces=` sorban álló érvényes régiók kanonikus téglalapjai, a hibás elemek nélkül.
pub(crate) fn meglevo_rectek(faces: &str) -> Vec<String> {
    let mut rectek = Vec::new();
    for elem in faces.split(';').filter(|elem| !elem.is_empty()) {
        let Some((rect, azonosito)) = elem.split_once(',') else {
            continue;
        };
        let azonosito_jo =
            (1..=16).contains(&azonosito.len()) && azonosito.chars().all(|c| c.is_ascii_hexdigit());
        if !azonosito_jo {
            continue;
        }
        if let Some(rect) = rect_kanonikus(rect) {
            rectek.push(rect);
        }
    }
    rectek
}

#[cfg(test)]
#[path = "db3_formatum_tesztek.rs"]
mod tesztek;
