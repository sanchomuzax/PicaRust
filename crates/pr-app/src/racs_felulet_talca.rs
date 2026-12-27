//! A képtálca parancsainak rács oldali kezelése (#967).

use std::path::PathBuf;

use slint::ComponentHandle;

use super::{kep_megnyitasa, Kezelo};
use crate::AppWindow;

impl Kezelo {
    /// A képtálca parancsa a meglévő parancsutakon: a tálca képei előbb a
    /// rács kijelölésébe kerülnek, így a forgatás, a megkeresés, a
    /// tulajdonságok és az új album ugyanazt kapja, mint a rács menüjéből.
    fn talca_parancs(&mut self, app: &AppWindow, parancs: i32, utak: &[PathBuf]) {
        let idk: Vec<usize> = {
            let allapot = self.allapot.borrow();
            utak.iter()
                .filter_map(|ut| allapot.fotok.iter().position(|foto| &foto.ut == ut))
                .collect()
        };
        if idk.is_empty() {
            return;
        }
        for (hely, id) in idk.iter().enumerate() {
            self.kijeloles.kattintas(*id, hely > 0, false, None);
        }
        self.kijeloles_frissites(app);
        match parancs {
            0 => {
                kep_megnyitasa(app, &self.allapot, idk[0], &self.eredmeny_ki);
            }
            3 => app
                .global::<crate::MenuAllapot>()
                .invoke_csoportos_kerve("menuBatchRotateRight".into()),
            4 => app
                .global::<crate::MenuAllapot>()
                .invoke_csoportos_kerve("menuBatchRotateLeft".into()),
            5 => app
                .global::<crate::MenuAllapot>()
                .invoke_lemezen_kerve("helyi-kepek".into()),
            7 => crate::tulajdonsag_felulet::parancs(app, false),
            8 => self.uj_mappaba(app, true),
            _ => {}
        }
    }
}
