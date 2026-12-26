//! A saját gyűjtemények sorainak előállítása az oldalsávhoz.

use std::collections::HashSet;
use std::path::{Path, PathBuf};

use pr_index::mappa_rendezes::MappaRendezesiSor;

use super::{lapos_mappa_sor, OldalsavSor};
use crate::gyujtemeny_lista::{self, kulcs, Gyujtemeny};

impl super::OldalsavModell {
    /// A tárolt gyűjtemény-definíciók átvétele; a mappákban talált újak a végükre kerülnek.
    pub(crate) fn gyujtemenyek_betoltese(&mut self, adat: &str) {
        let taroltak = gyujtemeny_lista::dekodol(adat);
        self.gyujtemenyek_beallit(taroltak);
    }

    /// A gyűjtemények mostani listája, a fejlécek sorrendjében.
    pub(crate) fn gyujtemenyek(&self) -> &[Gyujtemeny] {
        &self.gyujtemenyek
    }

    pub(crate) fn gyujtemenyek_beallit(&mut self, lista: Vec<Gyujtemeny>) {
        self.gyujtemenyek = talaltakkal(&lista, &self.lapos_sorok);
        self.ujraepit();
    }

    pub(crate) fn gyujtemeny_bezart(&self, nev: &str) -> bool {
        self.gyujtemenyek
            .iter()
            .any(|gy| gy.bezart && kulcs(&gy.nev) == kulcs(nev))
    }

    /// A bezárt gyűjtemények mappái: a képeik nem látszanak a rácsban.
    pub(crate) fn zart_mappak(&self) -> HashSet<PathBuf> {
        zartak(&self.gyujtemenyek, &self.lapos_sorok)
    }

    /// Igaz, ha a gyűjtemény bezárása után egyetlen képes mappa sem maradna.
    pub(crate) fn zaras_mindent_elrejt(&self, nev: &str) -> bool {
        let utana = zartak(
            &gyujtemeny_lista::zaras_valt(&self.gyujtemenyek, nev),
            &self.lapos_sorok,
        );
        let mut kepesek = self
            .lapos_sorok
            .iter()
            .filter(|sor| sor.kep_db > 0)
            .peekable();
        kepesek.peek().is_some() && kepesek.all(|sor| utana.contains(Path::new(&sor.ut)))
    }
}

fn zartak(lista: &[Gyujtemeny], sorok: &[MappaRendezesiSor]) -> HashSet<PathBuf> {
    let zart: HashSet<String> = lista
        .iter()
        .filter(|gy| gy.bezart)
        .map(|gy| kulcs(&gy.nev))
        .collect();
    sorok
        .iter()
        .filter(|sor| {
            sor.kategoria
                .as_deref()
                .is_some_and(|k| zart.contains(&kulcs(k)))
        })
        .map(|sor| PathBuf::from(&sor.ut))
        .collect()
}

/// A lista a mappasorokban talált gyűjteményekkel kiegészítve.
pub(super) fn talaltakkal(lista: &[Gyujtemeny], sorok: &[MappaRendezesiSor]) -> Vec<Gyujtemeny> {
    gyujtemeny_lista::egyesit(
        lista,
        sorok.iter().filter_map(|sor| sor.kategoria.as_deref()),
    )
}

pub(super) fn sajat_besorolas(kategoria: Option<&str>) -> bool {
    pr_ini::folder_category::is_custom_collection_category(kategoria)
}

/// Gyűjteményenként a fejléc a mappák számával, alatta (ha nincs becsukva) a mappasorok az
/// útvonaluk szerint (PicasaPy `merge_custom_collections`). Az üres gyűjtemény fejléce is látszik.
pub(super) fn sorok(lista: &[Gyujtemeny], mappak: &[MappaRendezesiSor]) -> Vec<OldalsavSor> {
    let mut kimenet = Vec::new();
    for gyujtemeny in lista {
        let nev_kulcs = kulcs(&gyujtemeny.nev);
        let mut sajat: Vec<_> = mappak
            .iter()
            .filter(|sor| {
                sor.kategoria
                    .as_deref()
                    .is_some_and(|k| kulcs(k) == nev_kulcs)
            })
            .collect();
        sajat.sort_by_key(|sor| kulcs(&sor.ut));
        kimenet.push(OldalsavSor {
            fajta: "collection",
            nev: gyujtemeny.nev.clone(),
            ut: format!("collection:{}", gyujtemeny.nev),
            db: i32::try_from(sajat.len()).unwrap_or(i32::MAX),
            melyseg: 0,
            van_gyerek: true,
            kibontva: !gyujtemeny.csukott,
            koztes: false,
        });
        if !gyujtemeny.csukott {
            kimenet.extend(sajat.into_iter().map(lapos_mappa_sor));
        }
    }
    kimenet
}
