//! A bejárási változások rács- és kijelölésmodellre alkalmazása.

use crate::kijeloles::Kijeloles;
use crate::munkasok::{Foto, Mappa, Munka};
use crate::racsmodell::Allapot;
#[cfg(test)]
use crate::MappaElem;
use pr_scan::Valtozasok;
use std::path::PathBuf;

pub(crate) struct Alkalmazas {
    pub racs_frissult: bool,
    pub munkak: Vec<Munka>,
    pub nezo: NezoEredmeny,
}

#[derive(Debug, Clone, PartialEq)]
pub(crate) enum NezoEredmeny {
    Valtozatlan,
    Ujratoltendo {
        id: usize,
        foto: Foto,
    },
    Kiuritendo {
        id: usize,
    },
    /// A nézett fájlt átnevezték: ugyanaz a fotó, más útvonalon.
    Atnevezve {
        id: usize,
        foto: Foto,
        regi_ut: PathBuf,
    },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum NezoTeendo {
    NemTeendo,
    Ujratoltes,
    Kiurites,
    Atnevezes,
}

/// A néző eredményéből és nyitott állapotából felületi műveletet választ.
pub(crate) fn feluleti_nezo_dontes(eredmeny: &NezoEredmeny, nyitva: bool) -> NezoTeendo {
    if !nyitva {
        return NezoTeendo::NemTeendo;
    }
    match eredmeny {
        NezoEredmeny::Valtozatlan => NezoTeendo::NemTeendo,
        NezoEredmeny::Ujratoltendo { .. } => NezoTeendo::Ujratoltes,
        NezoEredmeny::Kiuritendo { .. } => NezoTeendo::Kiurites,
        NezoEredmeny::Atnevezve { .. } => NezoTeendo::Atnevezes,
    }
}

/// A PicasaPy lista-frissítési szabályával cseréli a teljes modellállapotot.
pub(crate) fn alkalmaz(
    allapot: &mut Allapot,
    kijeloles: &mut Kijeloles,
    valtozasok: &Valtozasok,
    mappak: &[Mappa],
) -> Alkalmazas {
    let regi_nezett = allapot
        .nezett
        .and_then(|id| allapot.fotok.get(id).cloned().map(|foto| (id, foto)));
    let regi_azonositok: Vec<_> = allapot.fotok.iter().map(|foto| foto.ut.clone()).collect();
    let uj_azonositok: Vec<_> = mappak
        .iter()
        .flat_map(|mappa| mappa.fotok.iter().map(|foto| foto.ut.clone()))
        .collect();
    kijeloles.valtozas_utan(&regi_azonositok, &uj_azonositok);
    let atnevezesek = allapot.atnevezesek_szama();
    let munkak = allapot.alkalmaz_valtozasok(mappak, valtozasok);
    let uj_nezett = allapot
        .nezett
        .and_then(|id| allapot.fotok.get(id).cloned().map(|foto| (id, foto)));
    let nezo = match (regi_nezett, uj_nezett) {
        (Some((id, _)), None) => NezoEredmeny::Kiuritendo { id },
        (None, Some((id, uj))) => NezoEredmeny::Ujratoltendo { id, foto: uj },
        (Some((_, regi)), Some((id, uj))) if regi != uj => {
            let atnevezve =
                regi.ut != uj.ut && allapot.mai_ut(regi.ut.clone(), atnevezesek) == uj.ut;
            if atnevezve {
                NezoEredmeny::Atnevezve {
                    id,
                    foto: uj,
                    regi_ut: regi.ut,
                }
            } else {
                NezoEredmeny::Ujratoltendo { id, foto: uj }
            }
        }
        _ => NezoEredmeny::Valtozatlan,
    };
    Alkalmazas {
        racs_frissult: !valtozasok.ures(),
        munkak,
        nezo,
    }
}

/// A bal oldali mappasáv a változás után érvényes bejárási képszámokat kapja.
#[cfg(test)]
pub(crate) fn oldalsav_adatok(mappak: &[Mappa]) -> Vec<MappaElem> {
    mappak
        .iter()
        .map(|mappa| MappaElem {
            nev: mappa.nev.clone().into(),
            db: mappa.fotok.len() as i32,
            fajta: "folder".into(),
            kategoria: String::new().into(),
            gyujtemenyben: false,
            bezart: false,
            olvasatlan: false,
            elerhetetlen: false,
            ut: mappa.ut.to_string_lossy().into_owned().into(),
            melyseg: 0,
            van_gyerek: false,
            kibontva: false,
            van_borito: false,
            borito: slint::Image::default(),
            koztes: false,
            kijelolt: false,
        })
        .collect()
}
