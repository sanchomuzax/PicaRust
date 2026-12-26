//! A Visszaállítás és a Mentés visszavonása a felületen (#873). Mérce a PicasaPy
//! `SaveDialogs.qml` (`revertConfirmDialog`, `revertChangedDialog`, `saveErrorDialog`) és
//! `app/save_restore.py` modulja.

use std::path::{Path, PathBuf};

use slint::ComponentHandle;

use super::{haladas_mutatasa, hibauzenetek, Felulet, Keres};
use crate::mentes_masolat::eredeti::{
    eredeti_elerheto, eredeti_visszaallitasa, kulso_valtozas, utolso_mentes_visszavonasa,
    utolso_mentes_visszavonhato, Hiba,
};
use crate::{AppWindow, MentesAllapot};

const CIM: &str = "Visszaállítás";
const UZENET_LEMEZ: &str = "Lemezhiba miatt nem lehetséges az összes fájl visszaállítása. Lehet, \
    hogy a lemez megtelt vagy írásvédett.";

// A sorokra tört szövegek törése a PicasaPy képe szerinti; a programnév a PicaRusté.
const MAGYARAZO: [&str; 2] = [
    "Az utolsó mentés visszavonásához és a szerkesztések",
    "megtartásához kattintson a \"Mentés visszavonása\" gombra.",
];
const KULSO: [&str; 2] = [
    "Ez a fájl a PicaRust programon kívül módosult. Ha a visszaállítást",
    "választja, a módosítások elvesznek.",
];
const KULSO_TOBB: [&str; 2] = [
    "Ezek a fájlok a PicaRust programon kívül módosultak. Ha a",
    "visszaállítást választja, a módosítások elvesznek.",
];

#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum VisszaMuvelet {
    Eredeti,
    UtolsoMentes,
}

impl VisszaMuvelet {
    pub(super) fn vegrehajt(self, ut: &Path) -> Result<(), Hiba> {
        match self {
            Self::Eredeti => eredeti_visszaallitasa(ut),
            Self::UtolsoMentes => utolso_mentes_visszavonasa(ut),
        }
    }

    /// A PicasaPy hibaablakai: a Visszaállításnak saját címe és mondata van.
    pub(super) fn hibauzenetek(self, hibak: &[(PathBuf, Hiba)]) -> Vec<(&'static str, String)> {
        match self {
            Self::Eredeti if !hibak.is_empty() => vec![(CIM, UZENET_LEMEZ.to_owned())],
            _ => hibauzenetek(hibak),
        }
    }
}

/// A kijelölés vizsgálata a kérdés előtt.
pub(super) struct Lelet {
    kijelolt_db: usize,
    eredeti: Vec<PathBuf>,
    visszavonhato: Vec<PathBuf>,
    kulso_valtozott: Vec<PathBuf>,
}

/// A háttérszálon fut: a lemezről dönti el, mit lehet visszaállítani.
pub(super) fn vizsgalat(utak: &[PathBuf]) -> Lelet {
    let szurt = |feltetel: fn(&Path) -> bool| -> Vec<PathBuf> {
        utak.iter().filter(|ut| feltetel(ut)).cloned().collect()
    };
    let eredeti = szurt(eredeti_elerheto);
    let kulso_valtozott = eredeti
        .iter()
        .filter(|ut| kulso_valtozas(ut))
        .cloned()
        .collect();
    Lelet {
        kijelolt_db: utak.len(),
        visszavonhato: szurt(utolso_mentes_visszavonhato),
        eredeti,
        kulso_valtozott,
    }
}

impl Felulet {
    pub(super) fn vissza_vizsgal(&self, utak: Vec<PathBuf>) {
        let mut sor = self.sor.borrow_mut();
        if !sor.foglalt && !utak.is_empty() {
            sor.foglalt = self.keres.send(Keres::VisszaVizsgalat(utak)).is_ok();
        }
    }

    fn vissza_inditasa(&self, app: &AppWindow, muvelet: VisszaMuvelet) {
        let ablak = app.global::<MentesAllapot>();
        let mut sor = self.sor.borrow_mut();
        let utak = match muvelet {
            VisszaMuvelet::Eredeti => std::mem::take(&mut sor.visszaallithato),
            VisszaMuvelet::UtolsoMentes => std::mem::take(&mut sor.visszavonhato),
        };
        sor.kulso_valtozott.clear();
        sor.foglalt = !utak.is_empty();
        ablak.set_parbeszed(0);
        if utak.is_empty() {
            return;
        }
        if let Some(szerkeszto) = &self.szerkeszto {
            szerkeszto.zarol(&utak);
        }
        sor.haladas = (0, utak.len());
        if self.keres.send(Keres::Vissza(muvelet, utak)).is_ok() {
            haladas_mutatasa(app, sor.haladas);
        } else {
            sor.foglalt = false;
            self.mindet_feloldja();
        }
    }

    /// A két kérdés gombjai: 1 Visszaállítás, 2 Mentés visszavonása, 3 visszaállítás a külső
    /// módosítás ellenére, bármi más Mégse.
    pub(super) fn vissza_valasz(&self, app: &AppWindow, valasz: i32) {
        match valasz {
            1 => {
                let kulso_db = self.sor.borrow().kulso_valtozott.len();
                if kulso_db == 0 {
                    self.vissza_inditasa(app, VisszaMuvelet::Eredeti);
                } else {
                    kulso_kerdes(app, kulso_db);
                }
            }
            2 => self.vissza_inditasa(app, VisszaMuvelet::UtolsoMentes),
            3 => self.vissza_inditasa(app, VisszaMuvelet::Eredeti),
            _ => {
                app.global::<MentesAllapot>().set_parbeszed(0);
                let mut sor = self.sor.borrow_mut();
                sor.visszaallithato.clear();
                sor.visszavonhato.clear();
                sor.kulso_valtozott.clear();
                sor.foglalt = false;
            }
        }
    }

    pub(super) fn vissza_vizsgalva(&self, app: &AppWindow, lelet: Lelet) {
        let ablak = app.global::<MentesAllapot>();
        let mut sor = self.sor.borrow_mut();
        ablak.set_van_visszaallithato(!lelet.eredeti.is_empty());
        if lelet.eredeti.is_empty() && lelet.visszavonhato.is_empty() {
            sor.foglalt = false;
            return;
        }
        ablak.set_cim(CIM.into());
        ablak.set_szoveg(
            if lelet.kijelolt_db > 1 {
                "Visszatér a fájlok eredeti változatához?"
            } else {
                "Visszatér a fájl eredeti változatához?"
            }
            .into(),
        );
        ablak.set_masodik_sor(
            "Ez a művelet nem vonható vissza, és az összes módosítás elvész.".into(),
        );
        ket_sor(&ablak, MAGYARAZO);
        let darab = |n: usize| i32::try_from(n).unwrap_or(i32::MAX);
        ablak.set_visszaallithato_db(darab(lelet.eredeti.len()));
        ablak.set_visszavonhato_db(darab(lelet.visszavonhato.len()));
        ablak.set_vissza_kijelolt_db(darab(lelet.kijelolt_db));
        sor.visszaallithato = lelet.eredeti;
        sor.visszavonhato = lelet.visszavonhato;
        sor.kulso_valtozott = lelet.kulso_valtozott;
        ablak.set_parbeszed(4);
    }
}

fn ket_sor(ablak: &MentesAllapot, [elso, masodik]: [&str; 2]) {
    ablak.set_ket_sor_elso(elso.into());
    ablak.set_ket_sor_masodik(masodik.into());
}

/// A mentés óta a programon kívül módosult kép: a PicasaPy második kérdése.
fn kulso_kerdes(app: &AppWindow, db: usize) {
    let ablak = app.global::<MentesAllapot>();
    let sorok = if db > 1 { KULSO_TOBB } else { KULSO };
    ablak.set_szoveg(sorok.join(" ").into());
    ket_sor(&ablak, sorok);
    ablak.set_masodik_sor("Vissza szeretne térni?".into());
    ablak.set_parbeszed(5);
}
