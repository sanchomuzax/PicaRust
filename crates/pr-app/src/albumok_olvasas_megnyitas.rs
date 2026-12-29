//! Az index megnyitása az albumlista háttérolvasásához (#772), és a friss index mappasorai.
//! Csak háttérszálról hívható.

use std::path::Path;
use std::time::{Duration, Instant};

use pr_index::mappa_rendezes::MappaRendezesiSor;
use pr_index::{Hiba, Index};

use crate::{index_sor, naplo};

impl super::AlbumForras {
    /// A mappák sorai a friss indexből, a dátumukkal (#1112); `None`, ha az index nem
    /// olvasható.
    pub(crate) fn mappa_rendezesi_sorok(&self) -> Option<Vec<MappaRendezesiSor>> {
        let _sor = index_sor::sorra_var(&self.index_ut);
        megnyit(&self.index_ut)
            .and_then(|index| index.mappa_rendezesi_sorok(true))
            .map_err(|hiba| naplo(&format!("a mappadatumok nem olvashatok: {hiba}")))
            .ok()
    }
}

/// A próbák közti várakozások: a gyorsan jövő, átmeneti hiba (például egy `disk I/O error`)
/// ennyi idő alatt elmúlik.
const VARAKOZASOK: [Duration; 3] = [
    Duration::from_millis(20),
    Duration::from_millis(80),
    Duration::from_millis(200),
];
/// Ennyi idő után nincs több próba: a zárra váró megnyitás maga is 3 másodpercig vár, azt
/// nem sokszorozzuk meg, a pótlás a figyelő ritkuló próbáira marad.
const HATARIDO: Duration = Duration::from_secs(1);

#[cfg(test)]
std::thread_local! {
    static TESZT_MEGNYITASI_HIBAK: std::cell::Cell<u32> = const { std::cell::Cell::new(0) };
}

/// A próba a következő ennyi megnyitást hibáztatja el a hívó szálon.
#[cfg(test)]
pub(crate) fn teszt_megnyitasi_hibak(db: u32) {
    TESZT_MEGNYITASI_HIBAK.with(|hibak| hibak.set(db));
}

/// A még el nem használt szimulált megnyitási hibák száma.
#[cfg(test)]
pub(crate) fn teszt_megnyitasi_hibak_maradek() -> u32 {
    TESZT_MEGNYITASI_HIBAK.with(std::cell::Cell::get)
}

/// Megnyitja az indexet, átmeneti hibánál rövid, korlátos újrapróbálással. Várakozik, ezért a
/// felület szála nem hívhatja.
pub(super) fn megnyit(index_ut: &Path) -> Result<Index, Hiba> {
    let kezdet = Instant::now();
    let mut eredmeny = megnyit_egyszer(index_ut);
    for varakozas in VARAKOZASOK {
        if eredmeny.is_ok() || kezdet.elapsed() >= HATARIDO {
            break;
        }
        std::thread::sleep(varakozas);
        eredmeny = megnyit_egyszer(index_ut);
    }
    eredmeny
}

fn megnyit_egyszer(index_ut: &Path) -> Result<Index, Hiba> {
    #[cfg(test)]
    if TESZT_MEGNYITASI_HIBAK.with(|hibak| {
        let maradek = hibak.get();
        hibak.set(maradek.saturating_sub(1));
        maradek > 0
    }) {
        return Err(Hiba::Megnyitas("szimulált megnyitási hiba".to_owned()));
    }
    Index::megnyit(index_ut)
}
