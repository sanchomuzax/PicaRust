//! A nyitott Duplikátum-kereső helyben frissülő részei (#690): a hatókör felirata és az utólag
//! elkészült bélyegképek.

use std::collections::HashMap;
use std::path::PathBuf;

use slint::{ComponentHandle, Image, Model};

use super::{kijelolt_fotok, DuplikatumKezelo};
use crate::felulet_generalt::{DuplikatumAllapot, DuplikatumKep};
use crate::kijeloles::Kijeloles;
use crate::racsmodell::Allapot;
use crate::AppWindow;

impl DuplikatumKezelo {
    /// A nyitott párbeszéd felirata követi a rács kijelölését (`DedupDialog.qml`).
    pub(crate) fn kijeloles_kovetese(
        &self,
        app: &AppWindow,
        allapot: &Allapot,
        kijeloles: &Kijeloles,
    ) {
        let g = app.global::<DuplikatumAllapot>();
        if g.get_nyitva() {
            let darab = kijelolt_fotok(allapot, kijeloles).count();
            g.set_kijeloles_felirat(kijeloles_felirata(darab).into());
        }
    }

    /// Az utólag elkészült bélyegképek a meglévő sorokba kerülnek: a görgetés helye és a lenyomott
    /// gomb így megmarad.
    pub(super) fn belyegek_beirasa(&self, app: &AppWindow, ujak: &HashMap<PathBuf, Image>) {
        let sorok = app.global::<DuplikatumAllapot>().get_csoportok();
        for (i, csoport) in self.csoportok.iter().enumerate() {
            let Some(sor) = sorok.row_data(i) else {
                continue;
            };
            for (j, ut) in csoport.utak.iter().enumerate() {
                if let (Some(belyegkep), Some(kep)) = (ujak.get(ut), sor.kepek.row_data(j)) {
                    let uj = DuplikatumKep {
                        belyegkep: belyegkep.clone(),
                        ..kep
                    };
                    sor.kepek.set_row_data(j, uj);
                }
            }
        }
    }
}

pub(super) fn kijeloles_felirata(darab: usize) -> String {
    if darab >= 2 {
        format!("Kijelölt képek ({darab})")
    } else {
        "Kijelölt képek (nincs)".to_owned()
    }
}
