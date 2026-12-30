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
    let allapot = allapot.borrow();
    let mut mappak = std::collections::HashSet::new();
    for sor in (0..sorok.row_count()).filter_map(|i| sorok.row_data(i)) {
        for cella in (0..sor.cellak.row_count()).filter_map(|i| sor.cellak.row_data(i)) {
            let Some(mappa) = usize::try_from(cella.id)
                .ok()
                .and_then(|i| allapot.fotok.get(i))
                .and_then(|foto| foto.ut.parent())
            else {
                continue;
            };
            mappak.insert(mappa.to_path_buf());
        }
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
