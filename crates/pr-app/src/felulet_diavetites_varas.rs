//! A képernyőkép-készítő várakozása a diavetítés első képére (a `felulet.rs` 800 soros határa miatt külön).

use std::time::{Duration, Instant};

use crate::AppWindow;

impl super::Kezelo {
    pub(crate) fn varj_diavetites_kepre(
        &mut self,
        app: &AppWindow,
        hatarido: Duration,
    ) -> Result<(), String> {
        let veg = Instant::now() + hatarido;
        // az előtöltött következő kép előbb is megjöhet, a dia addig üres (#724)
        while !self.diavetites.borrow().aktualis_dia_keszen() {
            let maradek = veg.saturating_duration_since(Instant::now());
            if maradek.is_zero() {
                return Err("a diavetítés első képének betöltése időtúllépéssel leállt".to_string());
            }
            let eredmeny = self
                .be
                .recv_timeout(maradek)
                .map_err(|h| format!("a diavetítés képe nem érkezett meg: {h}"))?;
            self.egy_eredmeny(app, eredmeny);
            self.kepernyokep_utem(app);
        }
        Ok(())
    }
}
