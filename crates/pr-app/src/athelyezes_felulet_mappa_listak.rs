//! A figyelt és a kizárt mappák listafájljainak átírása mappaáthelyezéskor (#937).

use crate::athelyezes::mappa::atirt_ut;
use crate::naplo;
use std::fs;
use std::path::Path;

/// Az útvonallista átírása; `None`, ha egyik eleme sem az áthelyezett mappa alatti.
pub(super) fn listat_atir(lista: &[String], regi: &Path, uj: &Path) -> Option<Vec<String>> {
    let atirt: Vec<String> = lista
        .iter()
        .map(|elem| match atirt_ut(Path::new(elem), regi, uj) {
            Some(cel) => cel.to_string_lossy().into_owned(),
            None => elem.clone(),
        })
        .collect();
    (atirt != lista).then_some(atirt)
}

/// Átmeneti fájlon át cseréli a listát, hogy félbeszakadva se vesszen el.
pub(super) fn listat_ir(fajl: &Path, bajtok: &[u8]) {
    let ideiglenes = fajl.with_extension("athelyezes-tmp");
    if let Err(hiba) = fs::write(&ideiglenes, bajtok).and_then(|()| fs::rename(&ideiglenes, fajl)) {
        naplo(&format!(
            "a figyelt mappák listája az áthelyezés után nem írható: {hiba}"
        ));
    }
}
