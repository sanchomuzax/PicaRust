//! A Címkék panel eseményei és a háttérmunkás eredményei (#973).

use std::collections::HashMap;
use std::ffi::OsString;
use std::path::PathBuf;
use std::rc::Rc;

use pr_index::AllapotAdat;
use slint::{ComponentHandle, ModelRc, VecModel};

use crate::cimkepanel::{self, BeviteliMuvelet};
use crate::cimkepanel_munkas::{CimkeForras, CimkeKeres, CimkeMuvelet, CimkeMunkas, CimkeValasz};
use crate::felulet_generalt::{CimkePanelAllapot, TulajdonsagAllapot};
use crate::racsmodell::Allapot;
use crate::felulet_generalt::CimkeSor;
use crate::AppWindow;

/// A Címkék jobb oldali fiókjának állapota a felület szálán.
pub(crate) struct CimkePanelFelulet {
    munkas: CimkeMunkas,
    sorok: Rc<VecModel<CimkeSor>>,
    keres_id: u64,
    forrasok: Vec<CimkeForras>,
    adatok: Vec<cimkepanel::KepCimkeAdat>,
}

impl CimkePanelFelulet {
    pub(crate) fn indit(eredmeny_ki: std::sync::mpsc::Sender<crate::munkasok::Eredmeny>) -> Self {
        Self {
            munkas: CimkeMunkas::indit(eredmeny_ki),
            sorok: Rc::default(),
            keres_id: 0,
            forrasok: Vec::new(),
            adatok: Vec::new(),
        }
    }

    /// A nyitott Címkék fiók a rács kijelölésére és a friss indexadatra igazodik.
    pub(crate) fn frissit(&mut self, app: &AppWindow, allapot: &Allapot, kijelolt: &[usize]) {
        let fiok = app.global::<TulajdonsagAllapot>();
        if !fiok.get_nyitva() || fiok.get_lap() != "tags" {
            return;
        }
        let kijelolt = if app.get_nezo_nyitva() {
            allapot.nezo_horgony().into_iter().collect::<Vec<_>>()
        } else {
            kijelolt.to_vec()
        };
        let index = allapot.felirat_adatok();
        let uj_forrasok: Vec<CimkeForras> = kijelolt
            .iter()
            .filter_map(|&sor| {
                let foto = allapot.fotok.get(sor)?;
                let adat = index.get(foto.ut.as_os_str());
                let cimkek = adat
                    .and_then(|adat| adat.kulcsszavak.clone())
                    .or_else(|| adat.filter(|adat| !adat.cimkek.is_empty()).map(|adat| adat.cimkek.join(",")));
                Some(CimkeForras {
                    sor,
                    ut: foto.ut.clone(),
                    cimkek,
                })
            })
            .collect();
        if self.forrasok == uj_forrasok {
            return;
        }
        self.keres_id = self.keres_id.wrapping_add(1);
        self.forrasok.clone_from(&uj_forrasok);
        self.adatok.clear();
        self.sorok.set_vec(Vec::new());
        let glob = app.global::<CimkePanelAllapot>();
        glob.set_cimkek(ModelRc::from(self.sorok.clone()));
        glob.set_van_kijeloles(!uj_forrasok.is_empty());
        glob.set_csak_olvashato(false);
        glob.set_adat_betoltve(false);
        glob.set_fejlec(fejlec(&uj_forrasok).into());
        self.munkas.kuld(CimkeKeres::Frissites {
            azonosito: self.keres_id,
            kepek: uj_forrasok,
        });
    }

    pub(crate) fn panel_kapcsol(&mut self, app: &AppWindow) {
        let fiok = app.global::<TulajdonsagAllapot>();
        if fiok.get_nyitva() && fiok.get_lap() == "tags" {
            fiok.set_nyitva(false);
            app.global::<CimkePanelAllapot>().set_ures_ablak(false);
            app.global::<CimkePanelAllapot>().set_adat_betoltve(false);
            self.keres_id = self.keres_id.wrapping_add(1);
            self.forrasok.clear();
            self.adatok.clear();
            return;
        }
        fiok.set_lap("tags".into());
        fiok.set_nyitva(true);
        self.forrasok.clear();
    }

    pub(crate) fn bekuldes(&mut self, app: &AppWindow) {
        let glob = app.global::<CimkePanelAllapot>();
        if !glob.get_adat_betoltve() {
            return;
        }
        let beirt = glob.get_beirt().to_string();
        match cimkepanel::beviteli_muvelet(&self.adatok, &beirt) {
            BeviteliMuvelet::SzovegNelkuliParbeszed => glob.set_ures_ablak(true),
            BeviteliMuvelet::Hozzaadas { .. } => {
                self.mentest_kuld(app, CimkeMuvelet::Hozzaadas(beirt));
                glob.set_beirt("".into());
            }
            BeviteliMuvelet::NincsKijeloles | BeviteliMuvelet::Irasvedett => {}
        }
    }

    pub(crate) fn hozzaadas(&mut self, app: &AppWindow, cimke: String) {
        self.mentest_kuld(app, CimkeMuvelet::Hozzaadas(cimke));
    }

    pub(crate) fn eltavolitas(&mut self, app: &AppWindow, cimke: String) {
        self.mentest_kuld(app, CimkeMuvelet::Eltavolitas(cimke));
    }

    pub(crate) fn ures_bezar(&self, app: &AppWindow) {
        app.global::<CimkePanelAllapot>().set_ures_ablak(false);
    }

    pub(crate) fn gyorscimke(&mut self, _index: usize) {
        // Az üres gyorscímkék beállítóablaka a következő szelet része (#973).
    }

    fn mentest_kuld(&mut self, app: &AppWindow, muvelet: CimkeMuvelet) {
        if self.adatok.is_empty() {
            return;
        }
        self.keres_id = self.keres_id.wrapping_add(1);
        // A második kattintás ne ugyanabból az elavult címkelistából írjon felül.
        app.global::<CimkePanelAllapot>().set_adat_betoltve(false);
        self.munkas.kuld(CimkeKeres::Mentes {
            azonosito: self.keres_id,
            kepek: self.forrasok.clone(),
            muvelet,
        });
    }

    /// A friss indexérték és a kirajzolandó lista felületi alkalmazása.
    pub(crate) fn eredmeny(
        &mut self,
        app: &AppWindow,
        allapot: &mut Allapot,
        valasz: CimkeValasz,
    ) -> (Vec<usize>, Vec<PathBuf>) {
        match valasz {
            CimkeValasz::Frissites { azonosito, kepek } if azonosito == self.keres_id => {
                self.adatok = kepek;
                let panel = cimkepanel::panel_allapota(&self.adatok, "", false);
                let glob = app.global::<CimkePanelAllapot>();
                glob.set_adat_betoltve(true);
                glob.set_van_kijeloles(panel.van_kijeloles);
                glob.set_csak_olvashato(panel.csak_olvashato);
                glob.set_fejlec(fejlec(&self.forrasok).into());
                self.sorok.set_vec(
                    panel
                        .lathato_cimkek
                        .into_iter()
                        .map(|cimke| CimkeSor {
                            szoveg: cimke.szoveg.into(),
                            darab: i32::try_from(cimke.darab).unwrap_or(i32::MAX),
                        })
                        .collect::<Vec<_>>(),
                );
                glob.set_cimkek(ModelRc::from(self.sorok.clone()));
                (Vec::new(), Vec::new())
            }
            CimkeValasz::Mentes {
                azonosito,
                mentettek,
                hiba,
            } if azonosito == self.keres_id => {
                if let Some(hiba) = hiba {
                    app.global::<crate::HibasavAllapot>()
                        .set_szoveg(hiba.into());
                }
                let mut adatok: HashMap<OsString, AllapotAdat> =
                    allapot.felirat_adatok().clone();
                let mut utak = Vec::new();
                for (ut, cimkek) in mentettek {
                    let adat = adatok.entry(ut.as_os_str().to_owned()).or_default();
                    adat.cimkek.clone_from(&cimkek);
                    adat.kulcsszavak = (!cimkek.is_empty()).then(|| cimkek.join(","));
                    utak.push(ut);
                }
                let sorok = allapot.felirat_adatok_beallit(adatok);
                self.forrasok.clear();
                (sorok, utak)
            }
            _ => (Vec::new(), Vec::new()),
        }
    }
}

fn fejlec(kepek: &[CimkeForras]) -> String {
    match kepek {
        [] => String::new(),
        [kep] => format!(
            "{} címkéi:",
            kep.ut
                .file_name()
                .map_or_else(String::new, |nev| nev.to_string_lossy().into_owned())
        ),
        _ => "Címkék az aktuális kijelölésben:".to_owned(),
    }
}
