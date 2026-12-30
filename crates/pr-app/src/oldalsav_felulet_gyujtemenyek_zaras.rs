//! A gyűjtemény bezárásakor a kérdés csak a rácsban látható képeket veszi figyelembe (#904).

use std::cell::RefCell;
use std::path::PathBuf;
use std::rc::Rc;

use slint::Model;

use super::*;

pub(super) fn lathato_mappak(
    app: &AppWindow,
    allapot: &Rc<RefCell<crate::racsmodell::Allapot>>,
) -> Vec<PathBuf> {
    let sorok = app.get_sorok();
    let foto_azonositok: Vec<i32> = (0..sorok.row_count())
        .filter_map(|i| sorok.row_data(i))
        .flat_map(|sor| {
            (0..sor.cellak.row_count())
                .filter_map(|i| sor.cellak.row_data(i))
                .map(|cella| cella.id)
                .collect::<Vec<_>>()
        })
        .collect();
    let allapot = allapot.borrow();
    let mut mappak = std::collections::HashSet::new();
    for mappa in foto_azonositok
        .into_iter()
        .filter_map(|id| usize::try_from(id).ok())
        .filter_map(|id| allapot.fotok.get(id))
        .filter_map(|foto| foto.ut.parent())
    {
        mappak.insert(mappa.to_path_buf());
    }
    mappak.into_iter().collect()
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
