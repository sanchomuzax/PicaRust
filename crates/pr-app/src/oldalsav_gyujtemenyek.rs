//! A saját gyűjtemények sorainak előállítása az oldalsávhoz.

use std::collections::{BTreeMap, HashSet};

use pr_index::mappa_rendezes::MappaRendezesiSor;

use super::{lapos_mappa_sor, OldalsavSor};

impl super::OldalsavModell {
    /// A PicasaPy szerinti sajátgyűjtemény-sorrendet tölti be.
    pub(crate) fn gyujtemeny_sorrend_betoltese(&mut self, adat: &str) {
        self.gyujtemeny_sorrend = adat
            .lines()
            .filter(|nev| !nev.is_empty())
            .map(str::to_owned)
            .collect();
        self.ujraepit();
    }

    /// Stabil beállításértéket ad vissza a saját gyűjtemények sorrendjéről.
    pub(crate) fn gyujtemeny_sorrend_mentese(&self) -> String {
        self.gyujtemeny_sorrend.join("\n")
    }

    /// A tartós beállításban felsorolt összecsukott saját gyűjteményeket tölti be.
    pub(crate) fn osszecsukott_gyujtemenyek_betoltese(&mut self, adat: &str) {
        self.csukott_gyujtemenyek = adat
            .lines()
            .filter(|nev| !nev.is_empty())
            .map(kulcs)
            .collect();
        self.ujraepit();
    }

    /// Stabil, a látható gyűjteménysorrend szerinti beállításértéket ad vissza.
    pub(crate) fn osszecsukott_gyujtemenyek_mentese(&self) -> String {
        self.gyujtemeny_sorrend
            .iter()
            .filter(|nev| self.csukott_gyujtemenyek.contains(&kulcs(nev)))
            .cloned()
            .collect::<Vec<_>>()
            .join("\n")
    }
}

pub(super) fn sajat_besorolas(kategoria: Option<&str>) -> bool {
    pr_ini::folder_category::is_custom_collection_category(kategoria)
}

pub(super) fn kulcs(nev: &str) -> String {
    crate::gyorscimke_beallitas::casefold(nev)
}

pub(super) fn sorrend_frissit(
    elozo: &[String],
    sorok: &[MappaRendezesiSor],
) -> Vec<String> {
    let mut talalt = BTreeMap::new();
    for sor in sorok {
        let Some(nev) = sor.kategoria.as_deref().filter(|_| sajat_besorolas(sor.kategoria.as_deref())) else {
            continue;
        };
        talalt.entry(kulcs(nev)).or_insert_with(|| nev.to_owned());
    }
    let mut sorrend = Vec::new();
    for nev in elozo {
        if let Some(aktualis) = talalt.remove(&kulcs(nev)) {
            sorrend.push(aktualis);
        }
    }
    sorrend.extend(talalt.into_values());
    sorrend
}

pub(super) fn sorok(
    sorrend: &[String],
    mappak: &[MappaRendezesiSor],
    csukottak: &HashSet<String>,
) -> Vec<OldalsavSor> {
    let mut kimenet = Vec::new();
    for nev in sorrend {
        let mut sajat: Vec<_> = mappak
            .iter()
            .filter(|sor| sor.kategoria.as_deref().is_some_and(|k| kulcs(k) == kulcs(nev)))
            .collect();
        if sajat.is_empty() {
            continue;
        }
        sajat.sort_by_key(|sor| kulcs(&sor.nev));
        let csukott = csukottak.contains(&kulcs(nev));
        kimenet.push(OldalsavSor {
            fajta: "collection",
            nev: nev.clone(),
            ut: format!("collection:{nev}"),
            db: i32::try_from(sajat.len()).unwrap_or(i32::MAX),
            melyseg: 0,
            van_gyerek: true,
            kibontva: !csukott,
            koztes: false,
        });
        if !csukott {
            kimenet.extend(sajat.into_iter().map(lapos_mappa_sor));
        }
    }
    kimenet
}
