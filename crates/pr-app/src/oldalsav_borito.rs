//! A mappaborítók kiválasztása és sérült fájl utáni következő képre esése (legfeljebb 4 jelölt,
//! a PicasaPy `FolderCoverProvider` viselkedése szerint).

use std::cell::RefCell;
use std::path::{Path, PathBuf};

use pr_thumbs::belyegkep::Pixelek;

use super::OldalsavKezelo;
use crate::munkasok::{Foto, Munka};
use crate::racsmodell::{kep_slintbe, Allapot};

impl OldalsavKezelo {
    /// Az adott mappa legfeljebb négy jelöltje közül az első még el nem bukott kép.
    pub(super) fn borito_jelolt(&self, mappa: &Path, jeloltek: &[Foto]) -> Option<Foto> {
        let sikertelen = self.borito_sikertelenek.get(mappa);
        jeloltek
            .iter()
            .take(4)
            .find(|foto| !sikertelen.is_some_and(|s| s.contains(*foto)))
            .cloned()
    }

    pub(super) fn borito_sikertelen_jelol(&mut self, mappa: PathBuf, foto: Foto) {
        let lista = self.borito_sikertelenek.entry(mappa).or_default();
        if !lista.contains(&foto) {
            lista.push(foto);
        }
    }
}

pub(super) fn borito_munkak(
    allapot: &RefCell<Allapot>,
    oldalsav_kezelo: &RefCell<OldalsavKezelo>,
) -> Vec<Munka> {
    let ok = oldalsav_kezelo.borrow();
    if !ok.modell.belyegkepek_latszanak() {
        return Vec::new();
    }
    match ok.albumok.felretett() {
        Some(konyvtar) => konyvtar
            .osszes_borito_jelolt()
            .into_iter()
            .filter_map(|(ut, jeloltek)| ok.borito_jelolt(ut, &jeloltek))
            .map(|foto| Munka {
                id: 0,
                foto,
                mutat: true,
            })
            .collect(),
        None => allapot
            .borrow()
            .osszes_borito_jelolt()
            .into_iter()
            .filter_map(|(ut, jeloltek)| ok.borito_jelolt(ut, &jeloltek))
            .map(|foto| Munka {
                id: 0,
                foto,
                mutat: true,
            })
            .collect(),
    }
}

pub(super) fn borito_feldolgoz(
    allapot: &RefCell<Allapot>,
    oldalsav_kezelo: &RefCell<OldalsavKezelo>,
    id: usize,
    foto: &Foto,
    kep: Option<Pixelek>,
) -> (Option<usize>, bool) {
    let mut tartalek_munka: Option<Munka> = None;
    let (sor, borito_valtozott) = {
        let mut ok = oldalsav_kezelo.borrow_mut();
        let mappa = foto.ut.parent().map(Path::to_path_buf).unwrap_or_default();
        let jeloltek = match ok.albumok.felretett() {
            Some(konyvtar) => konyvtar.borito_jeloltek(&mappa),
            None => allapot.borrow().borito_jeloltek(&mappa),
        };
        let aktiv = ok.borito_jelolt(&mappa, &jeloltek);
        let borito_valtozott = if aktiv.as_ref() == Some(foto) {
            if let Some(pix) = kep.as_ref() {
                ok.borito_erkezett(mappa.to_string_lossy().into_owned(), kep_slintbe(pix))
            } else {
                ok.borito_sikertelen_jelol(mappa.clone(), foto.clone());
                let eltavolitva = ok.borito_eltavolit(&mappa.to_string_lossy());
                let latszanak = ok.modell.belyegkepek_latszanak();
                // rejtett indexképeknél nincs mihez borítót kérni: a hibát megjegyezzük, a
                // következő jelöltet a bekapcsoláskori borítókör kéri
                tartalek_munka = latszanak
                    .then(|| ok.borito_jelolt(&mappa, &jeloltek))
                    .flatten()
                    .filter(|kov| ok.borito_kerese_uj(kov))
                    .map(|foto| Munka {
                        id: 0,
                        foto,
                        mutat: true,
                    });
                eltavolitva && latszanak
            }
        } else {
            false
        };
        let mut allapot = allapot.borrow_mut();
        let sor = allapot.kep_erkezett(id, foto, kep);
        (sor, borito_valtozott)
    };
    if let Some(munka) = tartalek_munka {
        allapot.borrow().munkak().hatter_elore(vec![munka]);
    }
    (sor, borito_valtozott)
}
