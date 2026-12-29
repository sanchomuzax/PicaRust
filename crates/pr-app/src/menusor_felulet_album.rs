use slint::{ComponentHandle, Model, ModelRc, VecModel};

use super::allapot::ProgramAllapot;
use super::panelek::menuk;
use crate::{AppWindow, MenuAllapot, MenuTetel};

/// Albumnézetben a főmenü címe Album és a leírás tétele az albumé (#1038).
pub(super) fn menuk_frissen(app: &AppWindow) -> (Vec<crate::MenuCim>, Vec<crate::MenuPanel>) {
    let allapot = ProgramAllapot::olvas(app);
    let (mut cimek, panelek) = menuk(&allapot);
    for cim in cimek
        .iter_mut()
        .filter(|cim| allapot.album_nezet && cim.azonosito == "menuFolder")
    {
        cim.felirat = "Album".into();
    }
    for panel in panelek.iter().filter(|_| allapot.album_nezet) {
        for (index, tetel) in panel.tetelek.iter().enumerate() {
            if tetel.azonosito == "menuFolderEditDescription" {
                let felirat = crate::programnev::felirat("Albumleírás szerkesztése...").into();
                panel
                    .tetelek
                    .set_row_data(index, MenuTetel { felirat, ..tetel });
            }
        }
    }
    (cimek, panelek)
}

/// Lenyitás előtt a menüsor a saját paneljeit kapja: a helyi menü a sajátjaival cserélte le őket.
pub(super) fn lenyitas_elott(app: &AppWindow) {
    let (cimek, panelek) = menuk_frissen(app);
    cimeket_frissit(app, cimek);
    app.global::<MenuAllapot>()
        .set_panelek(ModelRc::new(VecModel::from(panelek)));
}

fn cimeket_frissit(app: &AppWindow, cimek: Vec<crate::MenuCim>) {
    let regiek = app.global::<MenuAllapot>().get_cimek();
    for (index, cim) in cimek.into_iter().enumerate() {
        if regiek.row_data(index).as_ref() != Some(&cim) {
            regiek.set_row_data(index, cim);
        }
    }
}

/// A háttérszál után helyben frissíti a nyitott menü sorait; modellcsere rajzolás közben leállna (#988).
pub(crate) fn frissits(app: &AppWindow) {
    let (cimek, ujak) = menuk_frissen(app);
    cimeket_frissit(app, cimek);
    let regiek = app.global::<MenuAllapot>().get_panelek();
    for (regi, uj) in regiek.iter().zip(ujak) {
        sorokat_frissit(&regi.tetelek, &uj.tetelek);
        sorokat_frissit(&regi.meres_tetelek, &uj.meres_tetelek);
    }
}

fn sorokat_frissit(regiek: &ModelRc<crate::MenuTetel>, ujak: &ModelRc<crate::MenuTetel>) {
    for (index, (regi, uj)) in regiek.iter().zip(ujak.iter()).enumerate() {
        if regi.azonosito == uj.azonosito && regi != uj {
            regiek.set_row_data(index, uj);
        }
    }
}
