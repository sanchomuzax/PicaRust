//! A Mappakezelő fája (#360): a sorok bejárása, a lusta kinyitás, és a figyelt mappák
//! listájából választott mappa követése (picasa-mappakezelo.md 14.3).

use std::cell::RefCell;
use std::path::Path;
use std::rc::Rc;
use std::thread;

use slint::ComponentHandle;

use super::tar::{self, SorAdat};
use super::{Kezelo, Uzenet};
use crate::AppWindow;

/// A ListView a távoli ugrást sorhatárra kerekíti, a friss sorokat pedig csak a következő
/// rajznál méri fel: a görgetést ezért néhány egymás utáni ütemben kérjük. Ha a sor már
/// látszik, a kérés nem mozdít semmit.
const GORGETESI_UTEMEK: u8 = 4;

/// A figyelt listából választott mappa követése a fában.
#[derive(Default)]
pub(super) struct Ugras {
    /// Eddig a mappáig kell még kinyitni a fát.
    cel: Option<String>,
    /// A látótérbe hozandó sor útja és a hátralévő ütemek száma.
    gorgetes: Option<(String, u8)>,
}

enum Lepes {
    /// A cél sora elérhető, az ősei nyitva vannak.
    Megvan,
    /// Ennek a sornak a gyerekei még nincsenek beolvasva.
    Beolvasando(String),
    /// A fa nem vezet el a célig.
    Nincs,
}

/// A cél felé vezető ágat nyitja ki, amíg a beolvasott sorok tartanak.
fn kinyit_a_celig(sorok: &mut [SorAdat], cel: &Path) -> Lepes {
    let Some(sor) = sorok.iter_mut().find(|sor| cel.starts_with(&sor.ut)) else {
        return Lepes::Nincs;
    };
    if Path::new(&sor.ut) == cel {
        Lepes::Megvan
    } else if sor.gyerekek_betoltve {
        sor.nyitva = true;
        kinyit_a_celig(&mut sor.gyerekek, cel)
    } else if sor.van_gyerek {
        Lepes::Beolvasando(sor.ut.clone())
    } else {
        Lepes::Nincs
    }
}

pub(super) fn bekot(app: &AppWindow, kezelo: &Rc<RefCell<Kezelo>>) {
    let gyenge = app.as_weak();
    let ok = Rc::clone(kezelo);
    app.on_mappakezelo_figyelt_valasztva(move |ut| {
        if let Some(app) = gyenge.upgrade() {
            ok.borrow_mut().figyelt_valasztva(&app, ut.as_str());
        }
    });
}

impl Kezelo {
    fn figyelt_valasztva(&mut self, app: &AppWindow, ut: &str) {
        if self.mentes_folyamatban || !self.nyitva || ut.is_empty() {
            return;
        }
        self.kijelolt = ut.to_owned();
        // amíg a fa a sorhoz nem ér, a kiemelés a listában marad; a fa átveszi, ha a sor megvan
        self.kijelolt_a_listaban = true;
        self.ugras = Ugras {
            cel: Some(ut.to_owned()),
            gorgetes: None,
        };
        self.ugras_lep();
        self.frissit_felulet(app);
    }

    /// A kinyitás egy lépése; a beolvasás háttérszálon fut, az eredménye újra ide vezet.
    fn ugras_lep(&mut self) {
        let Some(cel) = self.ugras.cel.clone() else {
            return;
        };
        match kinyit_a_celig(&mut self.sorok, Path::new(&cel)) {
            Lepes::Megvan => {
                // a fa a sort kijelöli, a figyelt lista kijelölése törlődik (14.4)
                self.kijelolt_a_listaban = false;
                self.ugras = Ugras {
                    cel: None,
                    gorgetes: Some((cel, GORGETESI_UTEMEK)),
                };
            }
            Lepes::Beolvasando(ut) => self.gyerekeket_beolvas(&ut),
            Lepes::Nincs => self.ugras = Ugras::default(),
        }
    }

    fn gyerekeket_beolvas(&mut self, ut: &str) {
        let Some(sor) = sor_keres_mut(&mut self.sorok, ut) else {
            return;
        };
        if sor.betoltes {
            return;
        }
        sor.betoltes = true;
        let melyseg = sor.melyseg;
        let ut = sor.ut.clone();
        let kuldo = self.kuldo.clone();
        thread::spawn(move || {
            let gyerekek = tar::gyerek_sorok(Path::new(&ut), melyseg);
            let _ = kuldo.send(Uzenet::GyerekekBetoltve(ut, gyerekek));
        });
    }

    pub(super) fn gyerekek_erkeztek(&mut self, ut: &str, gyerekek: Vec<SorAdat>) {
        if let Some(sor) = sor_keres_mut(&mut self.sorok, ut) {
            sor.gyerekek = gyerekek;
            sor.gyerekek_betoltve = true;
            sor.betoltes = false;
            sor.nyitva = true;
        }
        self.ugras_lep();
    }

    /// A nyílra kattintás: a felhasználó átveszi a fát, a folyamatban lévő követés megáll.
    pub(super) fn mappa_nyitas(&mut self, app: &AppWindow, ut: &str) {
        if self.mentes_folyamatban || !self.nyitva {
            return;
        }
        self.ugras = Ugras::default();
        let Some(sor) = sor_keres_mut(&mut self.sorok, ut) else {
            return;
        };
        if !sor.van_gyerek || sor.betoltes {
            return;
        }
        if sor.gyerekek_betoltve {
            sor.nyitva = !sor.nyitva;
        } else {
            self.gyerekeket_beolvas(ut);
        }
        self.frissit_felulet(app);
    }

    /// Az ütem végén: a megtalált sor látótérbe hozása (a PicasaPy `ListView.Contain` módja).
    pub(super) fn gorgetes_lep(&mut self, app: &AppWindow) {
        let Some((ut, hatra)) = self.ugras.gorgetes.take() else {
            return;
        };
        if !self.nyitva {
            return;
        }
        let index = lathato_sorok(&self.sorok)
            .iter()
            .position(|sor| sor.ut == ut);
        if let Some(index) = index.and_then(|index| i32::try_from(index).ok()) {
            app.invoke_mappakezelo_fa_latoterbe(index);
            if hatra > 1 {
                self.ugras.gorgetes = Some((ut, hatra - 1));
            }
        }
    }
}

fn sor_keres_mut<'a>(sorok: &'a mut [SorAdat], ut: &str) -> Option<&'a mut SorAdat> {
    for sor in sorok {
        if sor.ut == ut {
            return Some(sor);
        }
        if let Some(talalt) = sor_keres_mut(&mut sor.gyerekek, ut) {
            return Some(talalt);
        }
    }
    None
}

/// A friss gyökerek, de a már ismert gyökér a kinyitott ágaival marad.
pub(super) fn fat_megorizve(regi: &[SorAdat], uj: Vec<SorAdat>) -> Vec<SorAdat> {
    uj.into_iter()
        .map(|sor| {
            regi.iter()
                .find(|eddigi| eddigi.ut == sor.ut)
                .cloned()
                .unwrap_or(sor)
        })
        .collect()
}

pub(super) fn lathato_sorok(sorok: &[SorAdat]) -> Vec<&SorAdat> {
    fn hozzafuz<'a>(sorok: &'a [SorAdat], lathato: &mut Vec<&'a SorAdat>) {
        for sor in sorok {
            lathato.push(sor);
            if sor.nyitva {
                hozzafuz(&sor.gyerekek, lathato);
            }
        }
    }
    let mut lathato = Vec::new();
    hozzafuz(sorok, &mut lathato);
    lathato
}
