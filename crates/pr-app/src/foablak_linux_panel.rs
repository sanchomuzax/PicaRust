//! Linuxos panel: X11-en a panel nélküli terület lekérdezése (#1014).
//!
//! A `_NET_WORKAREA` adja a panel nélküli területet, az xrandr a monitorok
//! helyét; a kettő közös része minden kijelzőn a használható terület. Waylanden
//! egyik sem érhető el, ott a teljes kijelző marad az igazítás határa. Csak
//! háttérszálon futhat.

#[cfg(any(target_os = "linux", test))]
use super::Teruletek;

/// A használható területek lekérdezése; hiba vagy Wayland esetén üres.
#[cfg(target_os = "linux")]
pub(super) fn hasznalhato_teruletek() -> Teruletek {
    let munka = std::process::Command::new("xprop")
        .args(["-root", "_NET_WORKAREA"])
        .output()
        .ok()
        .and_then(|kimenet| munkaterulet_a_kimenetbol(&kimenet.stdout));
    let monitorok = std::process::Command::new("xrandr")
        .arg("--listmonitors")
        .output()
        .ok()
        .map(|kimenet| monitorok_a_kimenetbol(&kimenet.stdout))
        .unwrap_or_default();
    match munka {
        Some(munka) => linux_hasznalhato_teruletek(&monitorok, munka),
        None => Vec::new(),
    }
}

/// Az xprop `_NET_WORKAREA` sorából az első asztal panel nélküli területe.
#[cfg(any(target_os = "linux", test))]
pub(super) fn munkaterulet_a_kimenetbol(kimenet: &[u8]) -> Option<(i32, i32, i32, i32)> {
    let sor = String::from_utf8_lossy(kimenet);
    let szamok: Vec<i32> = sor
        .split('=')
        .nth(1)?
        .split(',')
        .filter_map(|m| m.trim().parse::<i32>().ok())
        .collect();
    let [x, y, szel, mag, ..] = szamok.as_slice() else {
        return None;
    };
    (*szel > 0 && *mag > 0).then_some((*x, *y, *szel, *mag))
}

/// Az xrandr `--listmonitors` soraiból a monitorok helye és mérete.
#[cfg(any(target_os = "linux", test))]
pub(super) fn monitorok_a_kimenetbol(kimenet: &[u8]) -> Vec<(i32, i32, i32, i32)> {
    String::from_utf8_lossy(kimenet)
        .lines()
        .filter_map(|sor| {
            sor.split_whitespace().find_map(|m| {
                let (szel, maradek) = m.split_once('/')?;
                let (_, maradek) = maradek.split_once('x')?;
                let (mag, maradek) = maradek.split_once('/')?;
                let (_, maradek) = maradek.split_once('+')?;
                let (x, y) = maradek.split_once('+')?;
                let ertek = |e: &str| e.parse::<i32>().ok();
                let (szel, mag, x, y) = (ertek(szel)?, ertek(mag)?, ertek(x)?, ertek(y)?);
                (szel > 0 && mag > 0).then_some((x, y, szel, mag))
            })
        })
        .collect()
}

/// Minden kijelzőn a munkaterülettel vett közös rész a használható terület.
#[cfg(any(target_os = "linux", test))]
pub(super) fn linux_hasznalhato_teruletek(
    monitorok: &[(i32, i32, i32, i32)],
    munka: (i32, i32, i32, i32),
) -> Teruletek {
    monitorok
        .iter()
        .filter_map(|&(x, y, szel, mag)| {
            let bal = x.max(munka.0);
            let felso = y.max(munka.1);
            let jobb = x.saturating_add(szel).min(munka.0.saturating_add(munka.2));
            let also = y.saturating_add(mag).min(munka.1.saturating_add(munka.3));
            (jobb > bal && also > felso)
                .then_some(((x, y, szel, mag), (bal, felso, jobb - bal, also - felso)))
        })
        .collect()
}
