//! A PicasaPyból átvett figyelt mappák újraolvasása.

use std::path::PathBuf;
use std::sync::mpsc::Sender;

use super::{figyelt_gyokerek, prioritas, Eredmeny, Mappa};
use pr_scan::kulonbseg;

/// A mentés után frissíti a bal oldalsáv gyökereit és a teljes képtárat.
pub fn indit_mappak_ujratoltes(gyoker: PathBuf, gyorstar: PathBuf, ki: Sender<Eredmeny>) {
    let inditas = std::thread::Builder::new()
        .name("picarust-mappak-ujratoltese".to_owned())
        .spawn(move || {
            prioritas::sajat_szal(prioritas::HATTER);
            let beallitas = figyelt_gyokerek::indulo_beallitas(&gyorstar, &gyoker);
            let figyelt = beallitas.figyelt_gyokerek.clone();
            let kizart = figyelt_gyokerek::kizart_a_sajat_adatmappaval(
                &beallitas.kizart_gyokerek,
                &gyorstar,
            );
            let _ = ki.send(Eredmeny::InduloBeallitas(beallitas));
            let mappak =
                figyelt_gyokerek::fa_beolvas_figyelt_gyokerekkel(&gyoker, &figyelt, &kizart);
            let _ = ki.send(Eredmeny::MappakUjratoltes(mappak));
        });
    if let Err(hiba) = inditas {
        crate::naplo(&format!(
            "a figyelt mappák újraolvasása nem indult el: {hiba}"
        ));
    }
}

/// A felületnek szánt új mappafa összevetése a jelenlegi pillanatképpel háttérszálon.
pub fn indit_mappak_osszevetese(regiek: Vec<Mappa>, mappak: Vec<Mappa>, ki: Sender<Eredmeny>) {
    let inditas = std::thread::Builder::new()
        .name("picarust-mappak-osszevetese".to_owned())
        .spawn(move || {
            prioritas::sajat_szal(prioritas::HATTER);
            let valtozasok = kulonbseg(&regiek, &mappak);
            let _ = ki.send(Eredmeny::Valtozasok { valtozasok, mappak });
        });
    if let Err(hiba) = inditas {
        crate::naplo(&format!("a mappafa összevetése nem indult el: {hiba}"));
    }
}

/// A mentett kizárások a jelenleg látható képtárból és az indexből is eltávolítják az érintett
/// mappákat. A fájlrendszer-útvonalak feloldása ezen a háttérszálon történik. Ha a kizárás után
/// egyetlen kép sem maradna, a PicasaPy védelme szerint a korábbi állapot marad, és nem megy
/// frissítés.
pub fn indit_kizaras_utani_frissites(
    mappak: Vec<Mappa>,
    kizart: Vec<String>,
    ki: Sender<Eredmeny>,
) {
    let inditas = std::thread::Builder::new()
        .name("picarust-kizaras-frissitese".to_owned())
        .spawn(move || {
            prioritas::sajat_szal(prioritas::HATTER);
            let kizart = kizart
                .into_iter()
                .map(PathBuf::from)
                .map(|ut| figyelt_gyokerek::feloldott_utvonal(&ut))
                .collect::<Vec<_>>();
            let maradt = mappak
                .iter()
                .filter(|mappa| {
                    let ut = figyelt_gyokerek::feloldott_utvonal(&mappa.ut);
                    !kizart.iter().any(|gyoker| ut.starts_with(gyoker))
                })
                .cloned()
                .collect::<Vec<_>>();
            if figyelt_gyokerek::kizaras_kiuritene(&mappak, &maradt, &kizart) {
                return;
            }
            let _ = ki.send(Eredmeny::MappakUjratoltes(maradt));
        });
    if let Err(hiba) = inditas {
        crate::naplo(&format!("a kizárás utáni frissítés nem indult el: {hiba}"));
    }
}

#[cfg(test)]
#[path = "munkasok_picasa_tesztek.rs"]
mod tesztek;
