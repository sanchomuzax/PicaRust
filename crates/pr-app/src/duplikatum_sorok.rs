//! A nyitott Duplikátum-kereső helyben frissülő részei (#690): a hatókör felirata és az utólag
//! elkészült bélyegképek.

use std::collections::HashMap;
use std::path::PathBuf;

use slint::{ComponentHandle, Image, Model, ModelRc, VecModel};

use super::{kijelolt_fotok, DuplikatumKezelo};
use crate::felulet_generalt::{DuplikatumAllapot, DuplikatumCsoport, DuplikatumKep};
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

    pub(super) fn slint_csoportok_frissit(&mut self, app: &AppWindow) {
        let belyegek = &self.belyegek;
        let rovid_nevek = &mut self.rovid_nevek;
        let sorok: Vec<DuplikatumCsoport> = self
            .csoportok
            .iter()
            .map(|csoport| {
                let kepek: Vec<DuplikatumKep> = csoport
                    .utak
                    .iter()
                    .map(|ut| {
                        let nev = ut
                            .file_name()
                            .map(|n| n.to_string_lossy().into_owned())
                            .unwrap_or_default();
                        let belyegkep = belyegek.get(ut).cloned().unwrap_or_default();
                        DuplikatumKep {
                            ut: ut.to_string_lossy().into_owned().into(),
                            // a hosszú név középen rövidül, mint a PicasaPy `ElideMiddle`-je
                            nev: rovid_nevek.rovid(app, &nev).into(),
                            belyegkep,
                        }
                    })
                    .collect();
                DuplikatumCsoport {
                    cim: csoport.cim().into(),
                    kivalasztott: i32::try_from(csoport.kivalasztott).unwrap_or(0),
                    kepek: ModelRc::new(VecModel::from(kepek)),
                }
            })
            .collect();
        // helyben frissül: ugyanazok a képek ugyanabban a sorban maradnak, így a sor
        // görgetése és a kattintás helye sem ugrik vissza; más képeknél új sor készül
        // (a `set_row_data` a régi elemet frissítené, a görgetésével együtt)
        for (i, sor) in sorok.into_iter().enumerate() {
            let helye = (i..self.slint_csoportok.row_count()).find(|&j| {
                self.slint_csoportok
                    .row_data(j)
                    .is_some_and(|regi| ugyanazok_a_kepek(&regi, &sor))
            });
            let Some(helye) = helye else {
                self.slint_csoportok.insert(i, sor);
                continue;
            };
            for _ in i..helye {
                self.slint_csoportok.remove(i);
            }
            let Some(regi) = self.slint_csoportok.row_data(i) else {
                continue;
            };
            for j in 0..sor.kepek.row_count() {
                if let Some(kep) = sor.kepek.row_data(j) {
                    regi.kepek.set_row_data(j, kep);
                }
            }
            self.slint_csoportok.set_row_data(
                i,
                DuplikatumCsoport {
                    kepek: regi.kepek,
                    ..sor
                },
            );
        }
        while self.slint_csoportok.row_count() > self.csoportok.len() {
            self.slint_csoportok
                .remove(self.slint_csoportok.row_count() - 1);
        }
    }
}

/// Igaz, ha a két sor ugyanazokat a képeket mutatja, ugyanabban a sorrendben.
fn ugyanazok_a_kepek(egyik: &DuplikatumCsoport, masik: &DuplikatumCsoport) -> bool {
    egyik.kepek.row_count() == masik.kepek.row_count()
        && egyik
            .kepek
            .iter()
            .zip(masik.kepek.iter())
            .all(|(a, b)| a.ut == b.ut)
}

pub(super) fn kijeloles_felirata(darab: usize) -> String {
    if darab >= 2 {
        format!("Kijelölt képek ({darab})")
    } else {
        "Kijelölt képek (nincs)".to_owned()
    }
}
