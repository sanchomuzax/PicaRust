//! A Visszaállítás és a Mentés visszavonása a felületen (#873). Mérce a PicasaPy
//! `SaveDialogs.qml` (`revertConfirmDialog`, `revertChangedDialog`, `saveErrorDialog`,
//! `saveResultDialog`) és `app/save_restore.py` modulja.

use std::path::{Path, PathBuf};

use slint::ComponentHandle;

use super::{haladas_mutatasa, Felulet, Keres, UZENET_FORMATUM};
use crate::mentes_masolat::eredeti::{
    eredeti_visszaallitasa_reszlettel, kulso_valtozas_tartalekkal,
    utolso_mentes_visszavonasa_reszlettel, Hiba, VisszaHiba,
};
use crate::{AppWindow, HibasavAllapot, MentesAllapot};

const CIM: &str = "Visszaállítás";
const CIM_RESZLETEK: &str = "A fájlművelet nem sikerült";
const UZENET_LEMEZ: &str = "Lemezhiba miatt nem lehetséges az összes fájl visszaállítása. Lehet, \
    hogy a lemez megtelt vagy írásvédett.";
/// A PicasaPy `_FAILED_DETAILS_LIMIT` értéke.
const RESZLET_MAX: usize = 5;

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

/// Egy hibás fájl sora: a neve és az oka (PicasaPy `f"{path.name}: {error}"`).
fn reszlet(ut: &Path, hiba: &VisszaHiba) -> String {
    let nev = ut.file_name().unwrap_or_default().to_string_lossy();
    match &hiba.hiba {
        Hiba::Ketertelmu(uzenet) | Hiba::Elter(uzenet) => format!("{nev}: {uzenet}"),
        Hiba::NincsEredeti => format!(
            "{nev}: Ehhez a képhez nincs megőrzött eredeti: {nev}. A kép melletti „Originals” és \
             „.picasaoriginals” nevű almappák egyikében sem találtuk meg a mentés előtti \
             változatát. A Visszaállítás csak olyan képnél működik, amelyről készült ilyen \
             másolat - a PicaRust és a Picasa is az első mentéskor készíti el. (Keresett hely: \
             {})",
            ut.parent().unwrap_or(ut).display()
        ),
        Hiba::NincsMentes => format!(
            "{nev}: Nincs visszavonható mentés: {nev} (.picasaoriginals üres vagy hiányzik)"
        ),
        Hiba::Lemez(_) => {
            let ok = hiba.lemez_szoveg.as_deref().unwrap_or(UZENET_LEMEZ);
            match hiba.lemez_kod {
                Some(kod) => {
                    let hibas = hiba.lemez_ut.as_deref().unwrap_or(ut);
                    format!("{nev}: {}", os_reszlet(kod, ok, hibas, cfg!(windows)))
                }
                None => format!("{nev}: {ok}"),
            }
        }
        Hiba::Formatum => format!("{nev}: {UZENET_FORMATUM}"),
    }
}

/// A PicasaPy `OSError` alakja: `[Errno N] szöveg: 'út'`. Windowson a kód Win32-kód, nem errno,
/// ezért ott a rendszer szövege elég.
pub(crate) fn os_reszlet(kod: i32, szoveg: &str, ut: &Path, windows: bool) -> String {
    let vege = format!(" (os error {kod})");
    let szoveg = szoveg.strip_suffix(&vege).unwrap_or(szoveg);
    let errno = if windows {
        String::new()
    } else {
        format!("[Errno {kod}] ")
    };
    format!("{errno}{szoveg}: '{}'", ut.display())
}

impl VisszaMuvelet {
    pub(super) fn vegrehajt(self, ut: &Path) -> Result<(), VisszaHiba> {
        match self {
            Self::Eredeti => eredeti_visszaallitasa_reszlettel(ut),
            Self::UtolsoMentes => utolso_mentes_visszavonasa_reszlettel(ut),
        }
    }

    /// A PicasaPy hibaablakai: a Visszaállítás lemezhibájának saját címe és mondata van,
    /// minden más a fájlonkénti részletező.
    pub(super) fn hibauzenetek(
        self,
        hibak: &[(PathBuf, VisszaHiba)],
    ) -> Vec<(&'static str, String)> {
        if hibak.is_empty() {
            return Vec::new();
        }
        let lemez = hibak
            .iter()
            .any(|(_, hiba)| matches!(hiba.hiba, Hiba::Lemez(_)));
        let altalanos = self == Self::Eredeti && lemez;
        // az eltérő állapotról akkor is szólni kell, ha az általános lemezhiba-mondat jár
        let reszletek: Vec<String> = hibak
            .iter()
            .filter(|(_, hiba)| !altalanos || matches!(hiba.hiba, Hiba::Elter(_)))
            .take(RESZLET_MAX)
            .map(|(ut, hiba)| reszlet(ut, hiba))
            .collect();
        let reszletezo = (!reszletek.is_empty()).then(|| (CIM_RESZLETEK, reszletek.join("\n")));
        let altalanos = altalanos.then(|| (CIM, UZENET_LEMEZ.to_owned()));
        altalanos.into_iter().chain(reszletezo).collect()
    }
}

/// A háttérszálon fut: hány kép módosult a mentés óta a programon kívül.
pub(super) fn kulso_db(utak: &[PathBuf], gyorstar: Option<&Path>) -> usize {
    utak.iter()
        .filter(|ut| kulso_valtozas_tartalekkal(ut, gyorstar))
        .count()
}

#[cfg(test)]
impl super::Lezaro {
    pub(crate) fn teszt_kaput_beallit(
        &self,
        indult: std::sync::mpsc::Sender<()>,
        enged: std::sync::mpsc::Receiver<()>,
    ) {
        let _ = self.keres.send(super::Keres::TesztKapu(indult, enged));
    }
}

#[cfg(test)]
pub(super) fn teszt_kapun_var(
    kapu: &mut Option<(std::sync::mpsc::Sender<()>, std::sync::mpsc::Receiver<()>)>,
) {
    if let Some((indult, enged)) = kapu.take() {
        let _ = indult.send(());
        let _ = enged.recv();
    }
}

impl Felulet {
    /// A Visszaállítás kérdése a kijelölt képekre; a lemezt csak a gombja után vizsgáljuk.
    pub(super) fn vissza_kerdes(&self, app: &AppWindow, utak: Vec<PathBuf>) {
        let mut sor = self.sor.borrow_mut();
        if sor.foglalt || utak.is_empty() {
            return;
        }
        sor.foglalt = true;
        let ablak = app.global::<MentesAllapot>();
        ablak.set_cim(CIM.into());
        ablak.set_szoveg(
            if utak.len() > 1 {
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
        ablak.set_vissza_kijelolt_db(i32::try_from(utak.len()).unwrap_or(i32::MAX));
        sor.vissza_celok = utak;
        ablak.set_fokusz(-1);
        ablak.set_parbeszed(4);
    }

    fn vissza_inditasa(&self, app: &AppWindow, muvelet: VisszaMuvelet) {
        app.global::<MentesAllapot>().set_parbeszed(0);
        let mut sor = self.sor.borrow_mut();
        let utak = std::mem::take(&mut sor.vissza_celok);
        sor.foglalt = !utak.is_empty();
        if utak.is_empty() {
            return;
        }
        if let Some(szerkeszto) = &self.szerkeszto {
            szerkeszto.zarol(&utak);
        }
        // a PicasaPy csak a Visszaállításhoz mutat haladásjelzőt
        let visszaallitas = muvelet == VisszaMuvelet::Eredeti;
        app.global::<HibasavAllapot>()
            .set_mentes_visszaallitas(visszaallitas);
        sor.haladas = (0, if visszaallitas { utak.len() } else { 0 });
        if self.keres.send(Keres::Vissza(muvelet, utak)).is_ok() {
            app.global::<HibasavAllapot>().set_mentes_eredeti_fut(true);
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
                app.global::<MentesAllapot>().set_parbeszed(0);
                let mut sor = self.sor.borrow_mut();
                let utak = sor.vissza_celok.clone();
                sor.foglalt = self.keres.send(Keres::KulsoVizsgalat(utak)).is_ok();
            }
            2 => self.vissza_inditasa(app, VisszaMuvelet::UtolsoMentes),
            3 => self.vissza_inditasa(app, VisszaMuvelet::Eredeti),
            _ => {
                app.global::<MentesAllapot>().set_parbeszed(0);
                let mut sor = self.sor.borrow_mut();
                sor.vissza_celok.clear();
                sor.foglalt = false;
            }
        }
    }

    /// A Visszaállítás gomb utáni vizsgálat eredménye: változásnál a második kérdés jön.
    pub(super) fn kulso_vizsgalva(&self, app: &AppWindow, db: usize) {
        if db == 0 {
            self.vissza_inditasa(app, VisszaMuvelet::Eredeti);
        } else {
            kulso_kerdes(app, db);
        }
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
    ablak.set_fokusz(-1);
    ablak.set_parbeszed(5);
}

#[cfg(test)]
mod hibareszlet_tesztek {
    use std::path::{Path, PathBuf};

    use super::{os_reszlet, reszlet};
    use crate::mentes_masolat::eredeti::{Hiba, VisszaHiba};

    fn lemezhiba(kod: i32, szoveg: &str, ut: &str) -> VisszaHiba {
        VisszaHiba {
            hiba: Hiba::Lemez(11),
            lemez_szoveg: Some(szoveg.to_owned()),
            lemez_kod: Some(kod),
            lemez_ut: Some(PathBuf::from(ut)),
        }
    }

    #[test]
    fn a_hibareszlet_a_kep_nevet_es_a_hibazo_fajl_utjat_irja() {
        let hiba = lemezhiba(13, "Permission denied (os error 13)", "/meres/.picasa.ini");
        let vart = if cfg!(windows) {
            "kep.jpg: Permission denied: '/meres/.picasa.ini'"
        } else {
            "kep.jpg: [Errno 13] Permission denied: '/meres/.picasa.ini'"
        };
        assert_eq!(reszlet(Path::new("/meres/kep.jpg"), &hiba), vart);
    }

    #[test]
    fn a_windows_hibakodot_nem_nevezzuk_errnonak() {
        let szoveg = os_reszlet(5, "Access is denied. (os error 5)", Path::new("x"), true);
        assert_eq!(szoveg, "Access is denied.: 'x'");
        let unix = os_reszlet(13, "Permission denied (os error 13)", Path::new("x"), false);
        assert_eq!(unix, "[Errno 13] Permission denied: 'x'");
    }
}
