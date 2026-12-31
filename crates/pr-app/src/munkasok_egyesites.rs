//! A bejárás eredményének egyesítése az előző képtárral: ami nem olvasható vagy leválasztott,
//! az nem vész el.

use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};

use pr_scan::{Bejaras, Foto, Mappa};

/// A megtalált mappákat kiegészíti az olvashatatlan adatú képeik előző rekordjával, mint a
/// PicasaPy fotótakarítása; az előzőleg nem látott hibás kép nem jelenik meg (#316).
pub(super) fn hibas_kepek_megtartasaval(
    mappak: Vec<Mappa>,
    elozo: &[Mappa],
    hibas_kepek: &[PathBuf],
) -> Vec<Mappa> {
    if hibas_kepek.is_empty() {
        return mappak;
    }
    let hibas: HashSet<&Path> = hibas_kepek.iter().map(PathBuf::as_path).collect();
    let mut potlando: HashMap<&Path, Vec<Foto>> = HashMap::new();
    for foto in elozo.iter().flat_map(|mappa| &mappa.fotok) {
        if let Some(szulo) = foto
            .ut
            .parent()
            .filter(|_| hibas.contains(foto.ut.as_path()))
        {
            potlando.entry(szulo).or_default().push(foto.clone());
        }
    }
    mappak
        .into_iter()
        .map(|mappa| {
            let Some(regiek) = potlando.remove(mappa.ut.as_path()) else {
                return mappa;
            };
            let mut fotok = mappa.fotok;
            fotok.extend(regiek);
            fotok.sort_by(|a, b| a.ut.cmp(&b.ut));
            // a pótlás után is a tárolt kézi sorrend áll (#935)
            pr_scan::kezi_sorrend(&mappa.ut, &mut fotok);
            Mappa { fotok, ..mappa }
        })
        .collect()
}

/// A bejárásból kimaradt korábbi mappák közül az előző képtár-részlettel egészíti ki azokat,
/// amelyek nem olvasható részfában vannak, vagy most leválasztottnak látszanak, mint a PicasaPy
/// takarítása; a megtalált mappák hibás képeit a [`hibas_kepek_megtartasaval`] pótolja (#316).
pub(super) fn mappak_egyesitese(elozo: &[Mappa], bejaras: Bejaras) -> Vec<Mappa> {
    let mut mappak = hibas_kepek_megtartasaval(bejaras.mappak, elozo, &bejaras.olvashatatlan_kepek);
    let megtartott = {
        let talalt: HashSet<&Path> = mappak.iter().map(|mappa| mappa.ut.as_path()).collect();
        elozo
            .iter()
            .filter(|regi| !talalt.contains(regi.ut.as_path()))
            .filter(|regi| {
                let ismeretlen_reszfa = bejaras
                    .olvashatatlan_mappak
                    .iter()
                    .any(|ismeretlen| regi.ut.starts_with(ismeretlen));
                ismeretlen_reszfa || pr_scan::levalasztottnak_latszik(&regi.ut)
            })
            .cloned()
            .collect::<Vec<_>>()
    };
    mappak.extend(megtartott);
    mappak.sort_by(|a, b| a.ut.cmp(&b.ut));
    mappak
}
