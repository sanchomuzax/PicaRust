//! Az „Exportált képek” nyilvántartása (PicasaPy `app/exported_folders.py`) és az oldalsáv
//! Projektek gyűjteménye (#738). A lemezhez itt csak háttérszál nyúl.

use std::path::{Path, PathBuf};
use std::rc::Rc;
use std::sync::mpsc::{self, Receiver, Sender};

use slint::{ComponentHandle, Model, ModelRc, VecModel};

use super::super::racs_felulet::FeluletiEsemeny;
use crate::beallitas_tar::{self, BeallitasIro};
use crate::duplikatum_felulet::FrissMappa;
use crate::felulet_generalt::{ExportaltMappa, ProjektAllapot};
use crate::mappakezelo_felulet::Valtozas;
use crate::mappalista_nezet::TaroltErtek;
use crate::munkasok::{figyelt_gyokerek, Mappa};
use crate::AppWindow;

/// A PicasaPy kulcsa és korlátja.
const KULCS: &str = "export/exportedfolders";
const LEGFELJEBB: usize = 20;

/// A két lista egymás után, ismétlés nélkül, legfeljebb húsz elemmel.
fn egyesitve(elol: &[PathBuf], hatul: &[PathBuf]) -> Vec<PathBuf> {
    let mut lista: Vec<PathBuf> = Vec::new();
    for ut in elol.iter().chain(hatul) {
        if !lista.contains(ut) {
            lista.push(ut.clone());
        }
    }
    lista.truncate(LEGFELJEBB);
    lista
}

/// A beállításfájl soralapú, és az érték széleit levágja: az elválasztó és a szóköz kódolt.
fn kodol(lista: &[PathBuf]) -> String {
    let kodolt = lista.iter().map(|ut| {
        ut.to_string_lossy()
            .replace('%', "%25")
            .replace('|', "%7C")
            .replace(' ', "%20")
            .replace('\n', "%0A")
            .replace('\r', "%0D")
    });
    kodolt.collect::<Vec<_>>().join("|")
}

fn dekodol(ertek: &str) -> Vec<PathBuf> {
    let elemek = ertek.split('|').filter(|elem| !elem.is_empty());
    let dekodolt = elemek.map(|elem| {
        let parok = [("%7C", "|"), ("%20", " "), ("%0A", "\n"), ("%0D", "\r")];
        let szoveg = parok
            .iter()
            .fold(elem.to_owned(), |s, (a, b)| s.replace(a, b));
        PathBuf::from(szoveg.replace("%25", "%"))
    });
    dekodolt.collect()
}

enum Uzenet {
    Tarolt(Vec<PathBuf>),
    /// A létező mappák a megadott és a feloldott útvonalukkal.
    Letezok(Vec<(PathBuf, PathBuf)>),
    /// A kattintott mappa beolvasva.
    Beolvasva(String, Vec<Mappa>),
}

pub(super) struct ExportaltMappak {
    lista: Vec<PathBuf>,
    ki: Sender<Uzenet>,
    be: Receiver<Uzenet>,
    kattintas_ki: Sender<String>,
    kattintas_be: Receiver<String>,
    bekotve: bool,
    betoltes_indult: bool,
}

impl Default for ExportaltMappak {
    fn default() -> Self {
        let (ki, be) = mpsc::channel();
        let (kattintas_ki, kattintas_be) = mpsc::channel();
        Self {
            lista: Vec::new(),
            ki,
            be,
            kattintas_ki,
            kattintas_be,
            bekotve: false,
            betoltes_indult: false,
        }
    }
}

impl ExportaltMappak {
    /// Az exportálás célmappája a lista elejére kerül, és tárolódik.
    pub(super) fn megjegyez(
        &mut self,
        cel: &Path,
        iro: Option<&Rc<BeallitasIro>>,
        gyorstar: Option<&Path>,
    ) {
        self.lista = egyesitve(&[cel.to_path_buf()], &self.lista);
        self.ment(iro, gyorstar);
    }

    fn ment(&self, iro: Option<&Rc<BeallitasIro>>, gyorstar: Option<&Path>) {
        let ertekek = vec![(KULCS, TaroltErtek::Szoveg(kodol(&self.lista)))];
        if let Some(iro) = iro {
            iro.ment(ertekek);
        } else if let Some(gyorstar) = gyorstar {
            let gyorstar = gyorstar.to_path_buf();
            std::thread::spawn(move || {
                let _ = beallitas_tar::kiir(&gyorstar, &ertekek);
            });
        }
    }

    /// Csak a létező mappák látszanak; a vizsgálat háttérszálon fut. A sor a feloldott útvonalat
    /// kapja, ahogy a képtár is azt ismeri: enélkül a megnyitott mappa sora nem lenne kijelölt.
    pub(super) fn frissit(&self) {
        let (lista, ki) = (self.lista.clone(), self.ki.clone());
        std::thread::spawn(move || {
            let mut letezok: Vec<(PathBuf, PathBuf)> = Vec::new();
            for ut in lista.into_iter().filter(|ut| ut.is_dir()) {
                let feloldott = figyelt_gyokerek::feloldott_gyoker(&ut);
                if letezok.iter().all(|(_, elozo)| *elozo != feloldott) {
                    letezok.push((ut, feloldott));
                }
            }
            let _ = ki.send(Uzenet::Letezok(letezok));
        });
    }

    fn indit(&mut self, app: &AppWindow, gyorstar: Option<&Path>) {
        if !self.bekotve {
            self.bekotve = true;
            let ki = self.kattintas_ki.clone();
            app.global::<ProjektAllapot>().on_valasztva(move |ut| {
                let _ = ki.send(ut.into());
            });
        }
        let Some(gyorstar) = gyorstar.filter(|_| !self.betoltes_indult) else {
            return;
        };
        self.betoltes_indult = true;
        let (gyorstar, ki) = (gyorstar.to_path_buf(), self.ki.clone());
        std::thread::spawn(move || {
            let tarolt = beallitas_tar::ertek(&gyorstar, KULCS).unwrap_or_default();
            let _ = ki.send(Uzenet::Tarolt(dekodol(&tarolt)));
        });
    }

    fn beolvas_mappa(&self, ut: String) {
        let ki = self.ki.clone();
        std::thread::spawn(move || {
            // a kijelölés a feloldott útvonalat keresi, ahogy a bejárás is azt adja
            let ut = figyelt_gyokerek::feloldott_gyoker(Path::new(&ut));
            let mappak = figyelt_gyokerek::fa_beolvas_figyelt_gyokerekkel(&ut, &[], &[]);
            let ut = ut.to_string_lossy().into_owned();
            let _ = ki.send(Uzenet::Beolvasva(ut, mappak));
        });
    }
}

fn modellbe(app: &AppWindow, mappak: &[(PathBuf, PathBuf)]) {
    let sorok: Vec<ExportaltMappa> = mappak
        .iter()
        .map(|(ut, feloldott)| ExportaltMappa {
            nev: ut
                .file_name()
                .unwrap_or(ut.as_os_str())
                .to_string_lossy()
                .as_ref()
                .into(),
            ut: feloldott.to_string_lossy().as_ref().into(),
        })
        .collect();
    let allapot = app.global::<ProjektAllapot>();
    if !allapot.get_mappak().iter().eq(sorok.iter().cloned()) {
        allapot.set_mappak(ModelRc::new(VecModel::from(sorok)));
    }
}

impl super::super::Kezelo {
    /// Az ismert mappa tartalma frissül, az ismeretlen a képtárba kerül.
    fn exportalt_mappat_atvesz(&mut self, app: &AppWindow, mappak: Vec<Mappa>) {
        let (ismert, uj): (Vec<Mappa>, Vec<Mappa>) = {
            let allapot = self.allapot.borrow();
            mappak.into_iter().partition(|mappa| {
                let ut = mappa.ut.to_string_lossy();
                allapot.mappa_index_ut(&ut).is_some()
            })
        };
        // az induló betöltés közben a csere eldobná a még sorban álló mappákat
        if self.mappa_sor.is_empty() {
            let frissek: Vec<FrissMappa> = ismert
                .into_iter()
                .map(|mappa| (mappa.ut.clone(), vec![mappa]))
                .collect();
            self.mappakat_csereli(app, &frissek);
        }
        if !uj.is_empty() {
            self.mappakezelo_valtozas(app, Valtozas::BeolvasottMappak(uj));
        }
    }

    /// Az áthelyezés és az export üteme, utána az „Exportált képek” sorai.
    pub(in crate::felulet) fn athelyezes_utem(
        &mut self,
        app: &AppWindow,
    ) -> Option<(String, Option<String>)> {
        let uj_album = self.athelyezes.utem(app);
        self.exportalt_mappak_utem(app);
        uj_album
    }

    fn exportalt_mappak_utem(&mut self, app: &AppWindow) {
        let gyorstar = self.gyorstar.clone();
        let iro = self.oldalsav_kezelo.borrow().iro.clone();
        let exportalt = &mut self.athelyezes.exportalt;
        exportalt.indit(app, gyorstar.as_deref());
        let mut beolvasottak = Vec::new();
        while let Ok(uzenet) = exportalt.be.try_recv() {
            match uzenet {
                Uzenet::Tarolt(tarolt) => {
                    let uj = egyesitve(&exportalt.lista, &tarolt);
                    // a betöltés alatt exportált mappa mellé a tároltak is visszakerülnek
                    let kell_menteni = !exportalt.lista.is_empty() && uj != tarolt;
                    exportalt.lista = uj;
                    if kell_menteni {
                        exportalt.ment(iro.as_ref(), gyorstar.as_deref());
                    }
                    exportalt.frissit();
                }
                Uzenet::Letezok(letezok) => modellbe(app, &letezok),
                Uzenet::Beolvasva(ut, mappak) => beolvasottak.push((ut, mappak)),
            }
        }
        let kattintottak: Vec<String> = exportalt.kattintas_be.try_iter().collect();
        // a könyvtáron kívüli célt a mappafigyelő nem követi: minden kattintás újraolvassa
        for ut in kattintottak {
            self.athelyezes.exportalt.beolvas_mappa(ut);
        }
        for (ut, mappak) in beolvasottak {
            self.exportalt_mappat_atvesz(app, mappak);
            let _ = self.felulet_ki.send(FeluletiEsemeny::MappaUtValasztva(ut));
        }
        // a kijelölés-kiemelés a mappalistáét követi; album-nézetben nincs kijelölt mappa
        let aktiv = if app.get_aktiv_album().is_empty() {
            let oldalsav = self.oldalsav_kezelo.borrow();
            oldalsav.modell.aktiv_ut().unwrap_or_default().to_owned()
        } else {
            String::new()
        };
        let allapot = app.global::<ProjektAllapot>();
        if allapot.get_aktiv_ut() != aktiv.as_str() {
            allapot.set_aktiv_ut(aktiv.into());
        }
    }
}

#[cfg(test)]
#[path = "exportalt_mappak_tesztek.rs"]
mod tesztek;
