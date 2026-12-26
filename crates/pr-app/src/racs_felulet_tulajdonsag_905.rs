//! #905: a Tulajdonságok panel képi próbájának segédje a képernyőkép-kezelőn.

use std::time::Instant;

use slint::{ComponentHandle, Model};

use super::Kezelo;
use crate::AppWindow;

impl Kezelo {
    /// A képi próbának megnyitja a Tulajdonságok panelt, és megvárja a háttérszál sorait.
    pub(crate) fn kepernyokep_tulajdonsagok(
        &mut self,
        app: &AppWindow,
        gyorstar: &std::path::Path,
        varakozas: std::time::Duration,
    ) -> Result<(), String> {
        // a képernyőkép-kezelőnek nincs saját gyorstára; az ütemek ezzel frissítenek
        self.gyorstar = Some(gyorstar.to_path_buf());
        {
            let allapot = self.allapot.borrow();
            self.tulajdonsag
                .allits(app, true, &allapot, self.kijeloles.kijelolt(), gyorstar);
        }
        let panel = app.global::<crate::TulajdonsagAllapot>();
        let hatarido = Instant::now() + varakozas;
        let mut nyugalom = 0;
        while nyugalom < 20 {
            if Instant::now() > hatarido {
                return Err("a Tulajdonságok sorai nem érkeztek meg".to_owned());
            }
            std::thread::sleep(std::time::Duration::from_millis(10));
            self.kepernyokep_utem(app);
            nyugalom = if panel.get_sorok().row_count() > 0 {
                nyugalom + 1
            } else {
                0
            };
        }
        Ok(())
    }
}
