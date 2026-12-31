//! Az „Exportált képek” nyilvántartása (PicasaPy `app/exported_folders.py`) és az oldalsáv
//! Projektek gyűjteménye (#738). A lemezhez itt csak háttérszál nyúl.

use std::cell::Cell;
use std::path::{Path, PathBuf};
use std::rc::Rc;
use std::sync::mpsc::{self, Receiver, Sender};
use std::time::{Duration, Instant};

use slint::{ComponentHandle, ModelRc, VecModel};

use super::super::racs_felulet::FeluletiEsemeny;
use crate::beallitas_tar::{self, BeallitasIro};
use crate::duplikatum_felulet::FrissMappa;
use crate::felulet_generalt::{ExportaltMappa, ProjektAllapot};
use crate::mappakezelo_felulet::Valtozas;
use crate::mappalista_nezet::TaroltErtek;
use crate::munkasok::{figyelt_gyokerek, Mappa};
use crate::{AppWindow, HibasavAllapot};

/// A PicasaPy kulcsa és korlátja.
const KULCS: &str = "export/exportedfolders";
const LEGFELJEBB: usize = 20;
/// A Projektek gyűjtemény csukott állapotának PicasaPy-kulcsa.
const KULCS_CSUKOTT: &str = "view/collection/projects/collapsed";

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

/// Egy exportált sor adatai: a megadott út, a feloldott út, a besorolás, és igaz, ha a
/// mappa vizsgálata a végső határidőig sem válaszolt.
type Sor = (PathBuf, PathBuf, String, bool);

/// Ennyi ideig várunk egy külső mappa válaszára; a nem válaszoló nem tartja fel a többit.
const VALASZ_HATARIDO: Duration = Duration::from_secs(3);
/// Ennyi idő után számít egy mappa nem elérhetőnek: az alvó hálózati meghajtó is felébred addig.
const ELERHETETLEN_HATARIDO: Duration = Duration::from_secs(30);

enum Uzenet {
    Tarolt(Vec<PathBuf>),
    /// A tárolt csukott állapot.
    Csukott(bool),
    /// A létező mappák a megadott és a feloldott útvonalukkal, a besorolásukkal és azzal,
    /// hogy a vizsgálat nem válaszolt időben (#904); a szám a frissítés sorszáma.
    Letezok(u64, Vec<Sor>),
    /// A kattintott mappa beolvasva.
    Beolvasva(String, Vec<Mappa>),
}

pub(super) struct ExportaltMappak {
    lista: Vec<PathBuf>,
    ki: Sender<Uzenet>,
    be: Receiver<Uzenet>,
    kattintas_ki: Sender<String>,
    kattintas_be: Receiver<String>,
    csukas_ki: Sender<bool>,
    csukas_be: Receiver<bool>,
    /// A felhasználó már kattintott a fejlécre: a később beolvasott érték nem írja felül.
    csukas_valtott: bool,
    /// A kép nélküli, kattintott mappa: a mappalistában nincs, a sora itt kap kijelölést.
    ures_valasztott: Option<String>,
    /// A legutóbbi frissítés sorszáma: a lassú mappára váró régebbi válasza már nem számít.
    frissites: Cell<u64>,
    bekotve: bool,
    betoltes_indult: bool,
}

impl Default for ExportaltMappak {
    fn default() -> Self {
        let (ki, be) = mpsc::channel();
        let (kattintas_ki, kattintas_be) = mpsc::channel();
        let (csukas_ki, csukas_be) = mpsc::channel();
        Self {
            lista: Vec::new(),
            ki,
            be,
            kattintas_ki,
            kattintas_be,
            csukas_ki,
            csukas_be,
            csukas_valtott: false,
            ures_valasztott: None,
            frissites: Cell::new(0),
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
        Self::tarol(ertekek, iro, gyorstar);
    }

    fn tarol(
        ertekek: Vec<(&'static str, TaroltErtek)>,
        iro: Option<&Rc<BeallitasIro>>,
        gyorstar: Option<&Path>,
    ) {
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
        let sorszam = self.frissites.get().wrapping_add(1);
        self.frissites.set(sorszam);
        std::thread::spawn(move || {
            sorok_osszegyujtese(
                lista,
                [VALASZ_HATARIDO, ELERHETETLEN_HATARIDO],
                mappa_sora,
                |sorok| {
                    let _ = ki.send(Uzenet::Letezok(sorszam, sorok));
                },
            );
        });
    }

    fn indit(&mut self, app: &AppWindow, gyorstar: Option<&Path>) {
        if !self.bekotve {
            self.bekotve = true;
            let ki = self.kattintas_ki.clone();
            app.global::<ProjektAllapot>().on_valasztva(move |ut| {
                let _ = ki.send(ut.into());
            });
            let ki = self.csukas_ki.clone();
            app.global::<ProjektAllapot>()
                .on_csukva_valtott(move |csukott| {
                    let _ = ki.send(csukott);
                });
        }
        let Some(gyorstar) = gyorstar.filter(|_| !self.betoltes_indult) else {
            return;
        };
        self.betoltes_indult = true;
        let (gyorstar, ki) = (gyorstar.to_path_buf(), self.ki.clone());
        std::thread::spawn(move || {
            if let Some(csukott) = beallitas_tar::ertek(&gyorstar, KULCS_CSUKOTT) {
                let _ = ki.send(Uzenet::Csukott(matches!(csukott.trim(), "true" | "1")));
            }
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

/// Egy külső mappa sora a lemezről: a besorolását az ini-je adja, hogy a menüje a tényleges
/// gyűjteményét pipálja, a rejtett külső mappa nem helyezhető át, és a
/// gyűjtemény átnevezése, illetve törlése rá is hasson (#904). `None`, ha nincs ilyen mappa.
fn mappa_sora(ut: PathBuf) -> Option<Sor> {
    if !ut.is_dir() {
        return None;
    }
    let feloldott = figyelt_gyokerek::feloldott_gyoker(&ut);
    let kategoria = std::fs::read(ut.join(".picasa.ini"))
        .ok()
        .and_then(|bajtok| pr_ini::IniDocument::parse(&bajtok).ok())
        .and_then(|dokumentum| pr_ini::folder_category::read_folder_category(&dokumentum))
        .unwrap_or_default();
    Some((ut, feloldott, kategoria, false))
}

/// A sorok párhuzamos gyűjtése: a nem válaszoló hálózati mappa nem akasztja meg a többi
/// külső mappa sorát és menüjét (#904). Az első határidőnél a hiányzók sora besorolás nélkül
/// jelenik meg, a másodiknál a még mindig hallgató mappa lassú jelölést kap.
fn sorok_osszegyujtese(
    lista: Vec<PathBuf>,
    [elso, vegso]: [Duration; 2],
    proba: fn(PathBuf) -> Option<Sor>,
    mut kuld: impl FnMut(Vec<Sor>),
) {
    let (ki, be) = mpsc::channel::<(usize, Option<Sor>)>();
    for (sorszam, ut) in lista.iter().cloned().enumerate() {
        let ki = ki.clone();
        std::thread::spawn(move || {
            let _ = ki.send((sorszam, proba(ut)));
        });
    }
    drop(ki);
    let kezdet = Instant::now();
    let mut keszek: Vec<Option<Option<Sor>>> = vec![None; lista.len()];
    for (hatarido, utolso) in [(elso, false), (vegso, true)] {
        while keszek.iter().any(Option::is_none) {
            let Some(maradek) = hatarido.checked_sub(kezdet.elapsed()) else {
                break;
            };
            match be.recv_timeout(maradek) {
                Ok((sorszam, sor)) => keszek[sorszam] = Some(sor),
                Err(_) => break,
            }
        }
        kuld(sorok(&lista, &keszek, utolso));
        if keszek.iter().all(Option::is_some) {
            return;
        }
    }
}

/// A válaszokból a sorok, azonos feloldott út csak egyszer; a hiányzó válasz mappájának sora
/// megmarad, hogy a menüje ne maradjon el szó nélkül.
fn sorok(lista: &[PathBuf], keszek: &[Option<Option<Sor>>], lassu: bool) -> Vec<Sor> {
    let mut sorok: Vec<Sor> = Vec::new();
    for (ut, kesz) in lista.iter().zip(keszek) {
        let sor = match kesz {
            Some(sor) => sor.clone(),
            None => Some((ut.clone(), ut.clone(), String::new(), lassu)),
        };
        if let Some(sor) = sor {
            if sorok.iter().all(|(_, elozo, ..)| *elozo != sor.1) {
                sorok.push(sor);
            }
        }
    }
    sorok
}

fn modellbe(app: &AppWindow, mappak: &[Sor]) {
    if mappak.iter().any(|(.., lassu)| *lassu) {
        // a PicasaPy mondata a nem elérhető mappára: a lassú sor nem marad szó nélkül
        app.global::<HibasavAllapot>().set_szoveg(
            "Ez a mappa jelenleg nem elérhető (például lecsatolt meghajtó vagy hálózati megosztás). A képei az adatbázisban maradnak, a bélyegképek a gyorsítótárból látszanak, de az eredeti fájlok most nem nyithatók meg és nem szerkeszthetők."
                .into(),
        );
    }
    let sorok: Vec<ExportaltMappa> = mappak
        .iter()
        .map(|(ut, feloldott, kategoria, _)| ExportaltMappa {
            nev: ut
                .file_name()
                .unwrap_or(ut.as_os_str())
                .to_string_lossy()
                .as_ref()
                .into(),
            ut: feloldott.to_string_lossy().as_ref().into(),
            kategoria: kategoria.as_str().into(),
            ..ExportaltMappa::default()
        })
        .collect();
    app.global::<ProjektAllapot>()
        .set_nyilvantartott(ModelRc::new(VecModel::from(sorok)));
    crate::felulet::oldalsav_felulet::gyujtemenyek::exportaltakat_egyesit(app);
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
        self.mappa_athelyezes_utem(app);
        self.mappa_tulajdonsag_utem(app);
        self.exportalt_mappak_utem(app);
        uj_album
    }

    fn exportalt_mappak_utem(&mut self, app: &AppWindow) {
        let gyorstar = self.gyorstar.clone();
        let iro = self.oldalsav_kezelo.borrow().iro.clone();
        let exportalt = &mut self.athelyezes.exportalt;
        exportalt.indit(app, gyorstar.as_deref());
        let csukasok: Vec<bool> = exportalt.csukas_be.try_iter().collect();
        for csukott in csukasok {
            exportalt.csukas_valtott = true;
            let ertek = vec![(KULCS_CSUKOTT, TaroltErtek::Logikai(csukott))];
            ExportaltMappak::tarol(ertek, iro.as_ref(), gyorstar.as_deref());
        }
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
                Uzenet::Csukott(csukott) => {
                    if !exportalt.csukas_valtott {
                        app.global::<ProjektAllapot>().set_csukva(csukott);
                    }
                }
                Uzenet::Letezok(sorszam, letezok) => {
                    if sorszam == exportalt.frissites.get() {
                        modellbe(app, &letezok);
                    }
                }
                Uzenet::Beolvasva(ut, mappak) => beolvasottak.push((ut, mappak)),
            }
        }
        let kattintottak: Vec<String> = exportalt.kattintas_be.try_iter().collect();
        // a könyvtáron kívüli célt a mappafigyelő nem követi: minden kattintás újraolvassa
        for ut in kattintottak {
            self.athelyezes.exportalt.beolvas_mappa(ut);
        }
        for (ut, mappak) in beolvasottak {
            let ures = !mappak
                .iter()
                .any(|mappa| mappa.ut == Path::new(&ut) && !mappa.fotok.is_empty());
            self.exportalt_mappat_atvesz(app, mappak);
            if ures {
                // a kép nélküli mappa nem kerül a mappalistába: a sora jelöli ki magát,
                // mint a PicasaPy-ban a `currentFolder`
                let mut oldalsav = self.oldalsav_kezelo.borrow_mut();
                oldalsav.modell.aktivat_elenged();
                oldalsav.szinkronizal(app);
            }
            self.athelyezes.exportalt.ures_valasztott = ures.then(|| ut.clone());
            let _ = self.felulet_ki.send(FeluletiEsemeny::MappaUtValasztva(ut));
        }
        // a kijelölés-kiemelés a mappalistáét követi; album-nézetben nincs kijelölt mappa
        let aktiv = if app.get_aktiv_album().is_empty() {
            let oldalsav = self.oldalsav_kezelo.borrow();
            match oldalsav.modell.aktiv_ut() {
                Some(ut) => {
                    self.athelyezes.exportalt.ures_valasztott = None;
                    ut.to_owned()
                }
                None => self
                    .athelyezes
                    .exportalt
                    .ures_valasztott
                    .clone()
                    .unwrap_or_default(),
            }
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
