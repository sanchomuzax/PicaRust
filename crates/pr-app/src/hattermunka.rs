//! Az állapotsor háttérmunka-felirata (#377): mi fut éppen a háttérben, és mikor írjuk ki.
//! A nevek a PicasaPy `app/busy_activity.py`, a küszöbök az `app/busy_registry.py`, a bevitel
//! utáni csend a `face_scan_activity.FaceScanActivityMonitor` szerint.

use std::time::{Duration, Instant};

/// Ennél rövidebb munka fel sem villan (`SHOW_DELAY_MS`).
const MEGJELENESI_KUSZOB: Duration = Duration::from_millis(300);
/// A megjelent jelző ennyi ideig él: addig az újrainduló munka küszöb nélkül látszik
/// (`MIN_VISIBLE_MS`).
const MIN_LATHATOSAG: Duration = Duration::from_millis(500);
/// Felhasználói bevitel után ennyi ideig hallgat a csendben végezhető munka (`IDLE_SECONDS`).
const TETLENSEG: Duration = Duration::from_secs(30);

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Hattermunka {
    MappakBetoltese,
    ModositottMappak,
    Belyegkepek,
    Arckereses,
    Szinindexeles,
    SzerkesztesiElonezet,
    PoszterKeszites,
}

impl Hattermunka {
    pub(super) fn nev(self) -> &'static str {
        match self {
            Self::MappakBetoltese => "Mappák betöltése",
            Self::ModositottMappak => "Módosult mappák szinkronizálása",
            Self::Belyegkepek => "Bélyegképek készítése",
            Self::Arckereses => "Arcok keresése",
            // a PicasaPy-nak a színindex szálára nincs saját neve: az alap munkanév
            Self::Szinindexeles => "Háttérmunka folyamatban",
            // a PicasaPy `picasapy-editpreview` szálának neve (`Rendering edit preview`)
            Self::SzerkesztesiElonezet => "Szerkesztési előnézet készítése",
            // a PicasaPy `picasapy-poster` szálának neve (`Creating poster`)
            Self::PoszterKeszites => "Poszter készítése",
        }
    }
}

/// A program háttérmunkáinak pillanatfelvétele.
#[derive(Clone, Copy, Default)]
pub(super) struct MunkaHelyzet {
    /// A beolvasott mappák még a rácsba töltődnek.
    pub(super) mappak_toltese: bool,
    /// A kereső szála a módosult mappák indexét frissíti.
    pub(super) modositott_mappak: bool,
    /// A látszó cellák kértek bélyegképet, amely még nem érkezett meg.
    pub(super) lathato_belyegkepek: bool,
    /// A háttérsorban még van bélyegkép.
    pub(super) hatter_belyegkepek: bool,
    pub(super) arckereses: bool,
    /// A színbesorolás munkása fut.
    pub(super) szinindexeles: bool,
    /// A szerkesztő előnézetének számolása vár vagy fut (#658).
    pub(super) szerkesztesi_elonezet: bool,
    /// A Poszter készítése háttérszála fut (#929).
    pub(super) poszter_keszul: bool,
    pub(super) nezo_nyitva: bool,
}

#[derive(Default)]
pub(super) struct Hatterjelzo {
    /// A futó munkák indulási sorrendben.
    futok: Vec<Hattermunka>,
    /// Mióta fut legalább egy munka.
    foglalt_ota: Option<Instant>,
    /// Mikor jelent meg a jelző.
    lathato_ota: Option<Instant>,
    utolso_bevitel: Option<Instant>,
}

impl Hatterjelzo {
    pub(super) fn bevitel(&mut self, most: Instant) {
        self.utolso_bevitel = Some(most);
    }

    pub(super) fn frissit(&mut self, helyzet: MunkaHelyzet, most: Instant) {
        self.futokat_egyeztet(helyzet, most);
        if self.futok.is_empty() {
            self.foglalt_ota = None;
            if self
                .lathato_ota
                .is_some_and(|ido| most.saturating_duration_since(ido) >= MIN_LATHATOSAG)
            {
                self.lathato_ota = None;
            }
        } else if self.lathato_ota.is_none() {
            let ota = *self.foglalt_ota.get_or_insert(most);
            if most.saturating_duration_since(ota) >= MEGJELENESI_KUSZOB {
                self.lathato_ota = Some(most);
            }
        }
    }

    /// A kiírandó szöveg; `None`, ha nincs mit mutatni.
    pub(super) fn felirat(&self) -> Option<String> {
        self.felirat_szurovel(|_| true)
    }

    /// A nézőben nem látható arckeresést kihagyó állapot.
    pub(super) fn nezo_felirat(&self) -> Option<String> {
        self.felirat_szurovel(|munka| munka != Hattermunka::Arckereses)
    }

    fn felirat_szurovel(&self, marad: impl Fn(Hattermunka) -> bool) -> Option<String> {
        let lathato: Vec<_> = self
            .futok
            .iter()
            .copied()
            .filter(|&munka| marad(munka))
            .collect();
        self.lathato_ota.and_then(|_| kiirt(&lathato))
    }

    /// A megszűnt munkák kiesnek, az újak a sor végére kerülnek.
    fn futokat_egyeztet(&mut self, helyzet: MunkaHelyzet, most: Instant) {
        let tetlen = self
            .utolso_bevitel
            .is_none_or(|ido| most.saturating_duration_since(ido) >= TETLENSEG);
        // az arckeresés a PicasaPy-ban is hallgat bevitel közben és nyitott nézőnél
        let csendben = tetlen && !helyzet.nezo_nyitva;
        let belyegkepek = helyzet.lathato_belyegkepek || (helyzet.hatter_belyegkepek && csendben);
        for (munka, fut) in [
            (Hattermunka::MappakBetoltese, helyzet.mappak_toltese),
            (Hattermunka::ModositottMappak, helyzet.modositott_mappak),
            (Hattermunka::Belyegkepek, belyegkepek),
            (Hattermunka::Arckereses, helyzet.arckereses && csendben),
            // a besorolást a felhasználó kérte, bevitel közben is látszik
            (Hattermunka::Szinindexeles, helyzet.szinindexeles),
            // a felhasználó a képre vár: a nézőben és bevitel közben is látszik
            (
                Hattermunka::SzerkesztesiElonezet,
                helyzet.szerkesztesi_elonezet,
            ),
            (Hattermunka::PoszterKeszites, helyzet.poszter_keszul),
        ] {
            if !fut {
                self.futok.retain(|&futo| futo != munka);
            } else if !self.futok.contains(&munka) {
                self.futok.push(munka);
            }
        }
    }
}

/// A legfrissebb munka neve, több munkánál a többi darabszámával (`aktivitas_szoveg`).
fn kiirt(munkak: &[Hattermunka]) -> Option<String> {
    let legfrissebb = munkak.last()?.nev();
    Some(match munkak.len() - 1 {
        0 => legfrissebb.to_string(),
        tovabbi => format!("{legfrissebb} (+{tovabbi} további)"),
    })
}

#[cfg(test)]
#[path = "hattermunka_tesztek.rs"]
mod tesztek;
