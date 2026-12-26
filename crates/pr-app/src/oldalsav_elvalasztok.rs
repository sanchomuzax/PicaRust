//! A lapos mappalista év- és frissítési hónap-elválasztói, és a mappalista sorépítői.

use pr_index::mappa_rendezes::MappaRendezesiSor;

use crate::mappalista_nezet::RendezesMod;

use super::{naptar_datum, OldalsavSor, HONAPOK};

pub(super) fn lapos(mod_nev: RendezesMod, sorok: &[MappaRendezesiSor]) -> Vec<OldalsavSor> {
    match mod_nev {
        RendezesMod::Date => evszam_elvalasztokkal(sorok),
        RendezesMod::Changed => honap_elvalasztokkal(sorok),
        RendezesMod::Size | RendezesMod::Name => sorok.iter().map(lapos_mappa_sor).collect(),
    }
}

fn evszam_elvalasztokkal(sorok: &[MappaRendezesiSor]) -> Vec<OldalsavSor> {
    let evek: Vec<Option<String>> = sorok.iter().map(mappa_eve).collect();
    let mut kimenet = Vec::with_capacity(sorok.len());
    let mut elozo_ev = evek.first().cloned().flatten();
    for (index, (sor, ev)) in sorok.iter().zip(evek).enumerate() {
        if index > 0 {
            if let Some(aktualis) = &ev {
                if Some(aktualis.as_str()) != elozo_ev.as_deref() {
                    kimenet.push(elvalaszto_sor(aktualis.clone()));
                }
            }
        }
        elozo_ev = ev;
        kimenet.push(lapos_mappa_sor(sor));
    }
    kimenet
}

fn mappa_eve(sor: &MappaRendezesiSor) -> Option<String> {
    if let Some(datum) = &sor.datum {
        if datum.len() >= 4 && datum.as_bytes()[0..4].iter().all(u8::is_ascii_digit) {
            return Some(datum[0..4].to_owned());
        }
    }
    let bajtok = sor.nev.as_bytes();
    if bajtok.len() >= 4 && bajtok[0..4].iter().all(u8::is_ascii_digit) {
        return Some(sor.nev[0..4].to_owned());
    }
    None
}

fn honap_elvalasztokkal(sorok: &[MappaRendezesiSor]) -> Vec<OldalsavSor> {
    let mut kimenet = Vec::with_capacity(sorok.len());
    let mut elozo_honap: Option<(i64, usize)> = None;
    for sor in sorok {
        let Some((ev, honap)) = valtozas_ev_honap(sor.utolso_valtozas) else {
            kimenet.push(lapos_mappa_sor(sor));
            continue;
        };
        let kulcs = (ev, honap);
        if !kimenet.is_empty() && Some(kulcs) != elozo_honap && ev > 1900 {
            kimenet.push(elvalaszto_sor(format!(
                "Frissítve {} {ev}",
                HONAPOK[honap - 1]
            )));
        }
        elozo_honap = Some(kulcs);
        kimenet.push(lapos_mappa_sor(sor));
    }
    kimenet
}

fn valtozas_ev_honap(mtime_ns: i128) -> Option<(i64, usize)> {
    if mtime_ns <= 0 {
        return None;
    }
    let mp = i64::try_from(mtime_ns.div_euclid(1_000_000_000)).ok()?;
    let (ev, honap, _) = naptar_datum(mp)?;
    Some((ev, honap))
}

pub(super) fn lapos_mappa_sor(sor: &MappaRendezesiSor) -> OldalsavSor {
    OldalsavSor {
        fajta: "folder",
        nev: sor.nev.clone(),
        ut: sor.ut.clone(),
        db: sor.kep_db.min(i32::MAX as u64) as i32,
        melyseg: 0,
        van_gyerek: false,
        kibontva: false,
        koztes: false,
    }
}

fn elvalaszto_sor(nev: String) -> OldalsavSor {
    OldalsavSor {
        fajta: "year",
        nev,
        ut: String::new(),
        db: 0,
        melyseg: 0,
        van_gyerek: false,
        kibontva: false,
        koztes: false,
    }
}

pub(super) fn rejtett_csoport_sor(nev: String) -> OldalsavSor {
    OldalsavSor {
        fajta: "hidden",
        nev,
        ut: String::new(),
        db: 0,
        melyseg: 0,
        van_gyerek: false,
        kibontva: false,
        koztes: false,
    }
}
