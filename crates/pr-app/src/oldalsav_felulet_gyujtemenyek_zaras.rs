//! A gyűjtemény bezárásakor a kérdés csak a rácsban látható képeket veszi figyelembe (#904).

use super::*;
use std::cell::RefCell;
use std::path::PathBuf;

/// A rácsban látható képek mappái, az állapotból: a rács sorainak kiolvasása minden képhez
/// sürgős bélyegképet kérne.
pub(super) fn lathato_mappak(allapot: &RefCell<crate::racsmodell::Allapot>) -> Vec<PathBuf> {
    let allapot = allapot.borrow();
    let mut mappak: Vec<PathBuf> = Vec::new();
    for hely in 0..allapot.lathato_db() {
        let mappa = allapot
            .foto_a_helyen(hely)
            .and_then(|id| allapot.fotok.get(id))
            .and_then(|foto| foto.ut.parent());
        // a rács mappánként csoportosít, ezért az ismétlődések egymás mellett állnak
        if let Some(mappa) = mappa.filter(|ut| mappak.last().is_none_or(|utolso| utolso != ut)) {
            mappak.push(mappa.to_path_buf());
        }
    }
    mappak
}

impl OldalsavKezelo {
    /// A név melletti jelző: a bezártat megnyitja; a nyitottat bezárja, ha a rács üres lenne,
    /// előbb kérdez.
    pub(super) fn gyujtemeny_zarasa(
        &mut self,
        app: &AppWindow,
        nev: String,
        lathato_mappak: &[PathBuf],
    ) {
        let kulcs = gyujtemeny_lista::kulcs(&nev);
        if !self
            .modell
            .gyujtemenyek()
            .iter()
            .any(|gyujtemeny| gyujtemeny_lista::kulcs(&gyujtemeny.nev) == kulcs)
        {
            return;
        }
        if self.modell.gyujtemeny_bezart(&nev) {
            return self.zarast_valt(app, &nev);
        }
        let utolso = self
            .modell
            .zaras_mindent_elrejt_lathato(&nev, lathato_mappak);
        let elhallgatott: &[&str] = match self.elhallgatott(KULCS_GYUJTEMENY_ZARAS) {
            true => &[KULCS_GYUJTEMENY_ZARAS],
            false => &[],
        };
        let kerdes = (String::new(), GyujtemenyParbeszedFajta::Bezaras);
        let muvelet = Muvelet::GyujtemenyBezarasa { utolso };
        if self.kerdest_feltesz(app, &nev, muvelet, elhallgatott, kerdes) {
            self.zarast_valt(app, &nev);
        }
    }

    pub(super) fn zarast_valt(&mut self, app: &AppWindow, nev: &str) {
        let bezart = !self.modell.gyujtemeny_bezart(nev);
        self.modell
            .gyujtemeny_valtas(Valtas::Bezart(nev.to_owned(), bezart));
        self.szinkronizal(app);
    }
}

#[cfg(test)]
mod tesztek {
    use super::*;

    #[test]
    fn gyujtemeny_904z_ismeretlen_es_mar_zart_nev_nem_kerdez_bezaraskor() -> Result<(), String> {
        let (_ablak, app) = crate::ures_allapot::tesztek::probaablak()?;
        let mut kezelo = OldalsavKezelo::uj(
            &TaroltBeallitas::default(),
            Rc::new(VecModel::default()),
            RendszerMappak::default(),
            Vec::new(),
            None,
        );
        kezelo.modell.gyujtemenyek_betoltese("00Egy|01Kettő");
        let ut = "/keptar/kettő";
        kezelo
            .modell
            .frissit_adatok(vec![pr_index::mappa_rendezes::MappaRendezesiSor {
                nev: "kettő".to_owned(),
                ut: ut.to_owned(),
                kategoria: Some("Kettő".to_owned()),
                kep_db: 1,
                datum: None,
                osszmeret: 1,
                utolso_valtozas: 1,
            }]);

        kezelo.gyujtemeny_zarasa(&app, "Nincs ilyen".to_owned(), &[PathBuf::from(ut)]);
        assert_eq!(
            app.global::<GyujtemenyAllapot>().get_parbeszed(),
            GyujtemenyParbeszedFajta::Nincs,
            "ismeretlen gyűjteményre ne nyíljon bezárási kérdés"
        );

        kezelo.gyujtemeny_zarasa(&app, "Kettő".to_owned(), &[PathBuf::from(ut)]);
        assert_eq!(
            app.global::<GyujtemenyAllapot>().get_parbeszed(),
            GyujtemenyParbeszedFajta::Nincs,
            "már zárt gyűjtemény megnyitásakor ne nyíljon kérdés"
        );
        assert!(!kezelo.modell.gyujtemeny_bezart("Kettő"));
        Ok(())
    }
}
