//! A `Kezelo` nézőhöz tartozó belépési pontjai: megnyitás, képaláírás, a nagy kép kivárása.

use std::time::{Duration, Instant};

use super::{kepalairas, megnyitas_frissitessel};
use crate::felulet::Kezelo;
use crate::munkasok::Eredmeny;
use crate::AppWindow;

impl Kezelo {
    pub(crate) fn nyiss_nezot(&self, app: &AppWindow, id: usize) -> bool {
        megnyitas_frissitessel(
            app,
            &self.allapot,
            id,
            &self.eredmeny_ki,
            &self.sav.prioritas(),
            &self.szerkeszto,
        )
    }

    /// A képernyőkép útja nem köti be a néző visszahívásait, a képaláírás sávja e nélkül üres
    /// maradna (#610).
    pub(crate) fn bekot_kepalairast(&self, app: &AppWindow) {
        let kapu = self.szerkeszto_munkas.as_ref().map(|munkas| munkas.kapu());
        kepalairas::bekot(app, &self.allapot, &self.eredmeny_ki, None, kapu);
    }

    pub(crate) fn varj_nagy_kepre(
        &mut self,
        app: &AppWindow,
        hatarido: Duration,
    ) -> Result<(), String> {
        let veg = Instant::now() + hatarido;
        loop {
            let maradek = veg.saturating_duration_since(Instant::now());
            if maradek.is_zero() {
                return Err("a megnyitott nagy kép betöltése időtúllépéssel leállt".to_string());
            }
            let eredmeny = self
                .be
                .recv_timeout(maradek)
                .map_err(|h| format!("a megnyitott nagy kép nem érkezett meg: {h}"))?;
            let nagy_erkezett = matches!(eredmeny, Eredmeny::Nagy { .. });
            self.egy_eredmeny(app, eredmeny);
            if nagy_erkezett {
                // az ütem a teljes sort kiüríti: előbb hívva a várt képet is elvinné
                self.kepernyokep_utem(app);
                return Ok(());
            }
        }
    }
}
