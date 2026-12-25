//! A "Mentés" felülete (#872): Fájl ▸ Mentés, Ctrl+S és a mappafejléc lemez gombja. Mérce a
//! PicasaPy `SaveDialogs.qml`, `LightboxHeaderButtons.qml`, `app/save_rows.py` és
//! `app/save_progress.py` modulja. Minden lemezművelet egyetlen háttérszálon fut, a felület
//! közben használható; a célok ini-jét csak változás után olvassa újra.

use std::cell::RefCell;
use std::collections::{HashMap, VecDeque};
use std::path::{Path, PathBuf};
use std::rc::Rc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{self, Receiver, Sender};
use std::sync::Arc;
use std::thread::JoinHandle;
use std::time::{Duration, Instant};

use slint::{ComponentHandle, Timer, TimerMode};

use crate::beallitas_tar::{ertek, BeallitasIro};
use crate::mappalista_nezet::TaroltErtek;
use crate::mentes_masolat::eredeti::{
    eredeti_elerheto, eredeti_visszaallitasa, kep_mentese, kirajzolhatatlanok,
    kulso_valtozas, mentendok, utolso_mentes_visszavonasa, utolso_mentes_visszavonhato, Hiba,
};
use crate::mentes_masolat::MentesOrzo;
use crate::racsmodell::Allapot;
use crate::szerkeszto_munkas::SzerkesztoMunkas;
use crate::{AppWindow, HibasavAllapot, MentesAllapot};

/// A PicasaPy `confirm/DoNotAskFileSave/remember` kulcsa.
pub(crate) const KULCS_MENTES_NEM_KERDEZ: &str = "confirm/DoNotAskFileSave/remember";

/// A két mentés (másolat és eredeti) őrzői; a program futásáig élnek.
pub(crate) type Orzok = (MentesOrzo, Timer, Lezaro);

const UZENET_LEMEZ: &str = "Lemezhiba miatt nem lehetséges az összes fájl mentése. Lehet, \
    hogy a lemez megtelt vagy írásvédett.";
const UZENET_FORMATUM: &str = "Fájlformázási hiba miatt a fájl nem menthető.";

/// Ennyi legutóbb megjelent mappafejléc gombját tartjuk frissen; egyszerre ennél jóval kevesebb
/// látszik.
const FEJLEC_KERT_MAX: usize = 64;

enum Keres {
    /// Van-e a célok között, illetve a fejlécben látott mappákban mentendő.
    Proba {
        celok: Vec<PathBuf>,
        mappak: Vec<(usize, Vec<PathBuf>)>,
    },
    /// A kérés előtti vizsgálat: melyik kép mentendő, és kell-e kérdezni.
    Vizsgalat(Vec<PathBuf>),
    VisszaVizsgalat(Vec<PathBuf>),
    Mentes(Vec<PathBuf>),
    Vissza(VisszaMuvelet, Vec<PathBuf>),
    Leallas,
}

#[derive(Clone, Copy)]
enum VisszaMuvelet {
    Eredeti,
    UtolsoMentes,
}

enum Valasz {
    Proba {
        van: bool,
        van_eredeti: bool,
        mappak: Vec<(usize, bool)>,
    },
    Vizsgalva {
        utak: Vec<PathBuf>,
        ismeretlen: Vec<String>,
        nem_kerdez: bool,
    },
    VisszaVizsgalva {
        kijelolt_db: usize,
        eredeti: Vec<PathBuf>,
        visszavonhato: Vec<PathBuf>,
        kulso_valtozott: Vec<PathBuf>,
    },
    /// Egy kép mentése lezárult, sikerrel vagy hibával.
    Kep(PathBuf),
    Kesz(Vec<(PathBuf, Hiba)>),
}

/// Kilépéskor megvárja a futó mentést: az éppen írt kép és az ini-je kész lesz, a köteg többi
/// képe érintetlen marad.
pub(crate) struct Lezaro {
    leallas: Arc<AtomicBool>,
    keres: Sender<Keres>,
    szal: Option<JoinHandle<()>>,
}

impl Drop for Lezaro {
    fn drop(&mut self) {
        self.leallas.store(true, Ordering::SeqCst);
        drop(self.keres.send(Keres::Leallas));
        let Some(szal) = self.szal.take() else { return };
        // egy kép írása másodpercek dolga; beakadt lemeznél nem tartjuk vissza örökké a
        // kilépést, a csere úgyis egyetlen átnevezés
        let veg = Instant::now() + Duration::from_secs(30);
        while !szal.is_finished() {
            if Instant::now() > veg {
                crate::naplo("a mentés szála kilépéskor nem fejeződött be");
                return;
            }
            std::thread::sleep(Duration::from_millis(10));
        }
        if szal.join().is_err() {
            crate::naplo("a mentés szála váratlanul leállt");
        }
    }
}

/// A köteg mentése képenként; kilépéskor az éppen írt kép után megáll.
fn koteg_mentese(
    utak: Vec<PathBuf>,
    friss_ini: bool,
    leallas: &AtomicBool,
    ki: &Sender<Valasz>,
) -> Vec<(PathBuf, Hiba)> {
    let mut hibak = Vec::new();
    for ut in utak {
        if leallas.load(Ordering::SeqCst) {
            break;
        }
        let eredmeny = if friss_ini {
            std::panic::catch_unwind(|| kep_mentese(&ut)).unwrap_or(Err(Hiba::Formatum))
        } else {
            Err(Hiba::Lemez(2))
        };
        if let Err(hiba) = eredmeny {
            hibak.push((ut.clone(), hiba));
        }
        if ki.send(Valasz::Kep(ut)).is_err() {
            break;
        }
    }
    hibak
}

fn munkas_szal(
    be: Receiver<Keres>,
    ki: Sender<Valasz>,
    gyorstar: Option<PathBuf>,
    szerkeszto: Option<SzerkesztoMunkas>,
    leallas: Arc<AtomicBool>,
) {
    // a szerkesztő még sorban álló ini-írása előbb kerüljön lemezre
    let bevarva = || {
        szerkeszto
            .as_ref()
            .and_then(|sz| sz.varj_kilepeskor(Duration::from_secs(10)))
            != Some(false)
    };
    let van_mentendo = |utak: &[PathBuf]| !mentendok(utak).is_empty();
    for keres in be {
        let valasz = match keres {
            Keres::Leallas => break,
            Keres::Proba { celok, mappak } => {
                bevarva();
                Valasz::Proba {
                    van: van_mentendo(&celok),
                van_eredeti: celok.iter().any(|ut| eredeti_elerheto(ut)),
                    mappak: mappak
                        .into_iter()
                        .map(|(mappa, utak)| (mappa, van_mentendo(&utak)))
                        .collect(),
                }
            }
            Keres::Vizsgalat(utak) => {
                bevarva();
                let utak = mentendok(&utak);
                let tarolt = gyorstar
                    .as_deref()
                    .and_then(|g| ertek(g, KULCS_MENTES_NEM_KERDEZ));
                Valasz::Vizsgalva {
                    ismeretlen: kirajzolhatatlanok(&utak),
                    nem_kerdez: tarolt.as_deref() == Some("true"),
                    utak,
                }
            }
            Keres::VisszaVizsgalat(utak) => {
                bevarva();
                let kijelolt_db = utak.len();
                let eredeti: Vec<PathBuf> = utak
                    .iter()
                    .filter(|ut| eredeti_elerheto(ut))
                    .cloned()
                    .collect();
                let visszavonhato: Vec<PathBuf> = utak
                    .iter()
                    .filter(|ut| utolso_mentes_visszavonhato(ut))
                    .cloned()
                    .collect();
                let kulso_valtozott = eredeti
                    .iter()
                    .filter(|ut| kulso_valtozas(ut))
                    .cloned()
                    .collect();
                Valasz::VisszaVizsgalva {
                    kijelolt_db,
                    eredeti,
                    visszavonhato,
                    kulso_valtozott,
                }
            }
            Keres::Mentes(utak) => {
                let friss_ini = bevarva();
                Valasz::Kesz(koteg_mentese(utak, friss_ini, &leallas, &ki))
            }
            Keres::Vissza(muvelet, utak) => {
                let friss_ini = bevarva();
                let mut hibak = Vec::new();
                for ut in utak {
                    if leallas.load(Ordering::SeqCst) {
                        break;
                    }
                    let eredmeny = if friss_ini {
                        std::panic::catch_unwind(|| match muvelet {
                            VisszaMuvelet::Eredeti => eredeti_visszaallitasa(&ut),
                            VisszaMuvelet::UtolsoMentes => utolso_mentes_visszavonasa(&ut),
                        })
                        .unwrap_or(Err(Hiba::Lemez(2)))
                    } else {
                        Err(Hiba::Lemez(2))
                    };
                    if let Err(hiba) = eredmeny {
                        hibak.push((ut.clone(), hiba));
                    }
                    if ki.send(Valasz::Kep(ut)).is_err() {
                        break;
                    }
                }
                Valasz::Kesz(hibak)
            }
        };
        if ki.send(valasz).is_err() {
            break;
        }
    }
}

/// A PicasaPy hibaüzenete; hibaáganként egy, a lemezhibánál az első fájl nevével.
fn hibauzenetek(hibak: &[(PathBuf, Hiba)]) -> Vec<String> {
    let lemez = hibak.iter().find_map(|(ut, hiba)| match hiba {
        Hiba::Lemez(kod) => {
            let nev = ut.file_name().unwrap_or_default().to_string_lossy();
            Some(format!("{UZENET_LEMEZ}\n\n{nev}\nhiba({kod})"))
        }
        Hiba::Formatum => None,
    });
    let formatum = hibak
        .iter()
        .any(|(_, hiba)| *hiba == Hiba::Formatum)
        .then(|| UZENET_FORMATUM.to_owned());
    lemez.into_iter().chain(formatum).collect()
}

/// A kérdés, a mentés és az engedélyvizsgálat állapota a felület szálán.
#[derive(Default)]
struct Sor {
    /// A kérdésre váró képek.
    varakozo: Vec<PathBuf>,
    /// A futó köteg képei: hány kész, és hány van összesen.
    haladas: (usize, usize),
    /// A még meg nem mutatott hibaüzenetek.
    hibak: Vec<String>,
    /// Vizsgálat, kérdés vagy mentés fut: új kérés nem indul.
    foglalt: bool,
    nem_kerdez: bool,
    proba_fut: bool,
    /// Változott valami a legutóbbi engedélyvizsgálat óta.
    elavult: bool,
    probalt: Vec<PathBuf>,
    /// A megerősítésre váró eredeti-visszaállítási és mentés-visszavonási célok.
    visszaallithato: Vec<PathBuf>,
    visszavonhato: Vec<PathBuf>,
    kulso_valtozott: Vec<PathBuf>,
    /// A változásjelek legutóbb látott értéke: a rácsé és a megérkezett bélyegképeké.
    jel: ((u64, u64, usize), i32),
}

/// A mappafejlécek gombjainak engedélye: a kért mappák és a háttérszál válaszai.
#[derive(Default)]
struct Fejlecek {
    kert: VecDeque<usize>,
    mentendo: HashMap<usize, bool>,
    /// Új mappát kértek a legutóbbi vizsgálat óta.
    uj: bool,
}

impl Fejlecek {
    fn kerdez(&mut self, mappa: usize) -> bool {
        if !self.kert.contains(&mappa) {
            if self.kert.len() >= FEJLEC_KERT_MAX {
                if let Some(regi) = self.kert.pop_front() {
                    self.mentendo.remove(&regi);
                }
            }
            self.kert.push_back(mappa);
            self.uj = true;
        }
        self.mentendo.get(&mappa).copied().unwrap_or(false)
    }

    /// Igaz, ha a válaszoktól valamelyik gomb állapota változik.
    fn rogzit(&mut self, valaszok: Vec<(usize, bool)>) -> bool {
        let mut valtozott = false;
        for (mappa, van) in valaszok {
            valtozott |= self.mentendo.insert(mappa, van).unwrap_or(false) != van;
        }
        valtozott
    }
}

/// A folyamatjelző a PicasaPy szerint: a képek száma és a kész képek aránya; 0 képnél eltűnik.
fn haladas_mutatasa(app: &AppWindow, (kesz, osszes): (usize, usize)) {
    let hibasav = app.global::<HibasavAllapot>();
    hibasav.set_mentes_szazalek(if osszes == 0 {
        0.0
    } else {
        (100.0 * kesz as f64 / osszes as f64) as f32
    });
    hibasav.set_mentes_db(i32::try_from(osszes).unwrap_or(i32::MAX));
}

/// A felület szálán élő kapcsolatok.
struct Felulet {
    allapot: Rc<RefCell<Allapot>>,
    szerkeszto: Option<SzerkesztoMunkas>,
    iro: Option<Rc<BeallitasIro>>,
    keres: Sender<Keres>,
    sor: RefCell<Sor>,
    fejlecek: RefCell<Fejlecek>,
}

impl Felulet {
    fn vizsgal(&self, utak: Vec<PathBuf>) {
        let mut sor = self.sor.borrow_mut();
        if !sor.foglalt && !utak.is_empty() {
            sor.foglalt = self.keres.send(Keres::Vizsgalat(utak)).is_ok();
        }
    }

    fn vissza_vizsgal(&self, utak: Vec<PathBuf>) {
        let mut sor = self.sor.borrow_mut();
        if !sor.foglalt && !utak.is_empty() {
            sor.foglalt = self.keres.send(Keres::VisszaVizsgalat(utak)).is_ok();
        }
    }

    /// A fejléc gombja: kijelöléssel a kijelöltek ("Mentés (N)"), anélkül a mappa képei.
    fn fejlec_celjai(&self, mappa: i32) -> Vec<PathBuf> {
        let Ok(allapot) = self.allapot.try_borrow() else {
            return Vec::new();
        };
        let kijelolt = allapot.kijelolt_utak();
        if !kijelolt.is_empty() {
            return kijelolt;
        }
        usize::try_from(mappa).map_or_else(|_| Vec::new(), |mappa| allapot.csoport_utjai(mappa))
    }

    fn mentes_inditasa(&self, app: &AppWindow, sor: &mut Sor) {
        let utak = std::mem::take(&mut sor.varakozo);
        // amíg a kép a sorban van, a szerkesztő nem írhatja vissza a régi láncot
        if let Some(szerkeszto) = &self.szerkeszto {
            szerkeszto.zarol(&utak);
        }
        sor.haladas = (0, utak.len());
        if self.keres.send(Keres::Mentes(utak)).is_ok() {
            haladas_mutatasa(app, sor.haladas);
        } else {
            sor.foglalt = false;
            self.mindet_feloldja();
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

    fn vissza_valasz(&self, app: &AppWindow, valasz: i32) {
        let ablak = app.global::<MentesAllapot>();
        match valasz {
            1 => {
                if self.sor.borrow().kulso_valtozott.is_empty() {
                    self.vissza_inditasa(app, VisszaMuvelet::Eredeti);
                } else {
                    let kulso_db = self.sor.borrow().kulso_valtozott.len();
                    let tobb = kulso_db > 1;
                    ablak.set_szoveg(
                        if tobb {
                            "Ezek a fájlok a PicasaPy programon kívül módosultak. Ha a visszaállítást választja, a módosítások elvesznek."
                        } else {
                            "Ez a fájl a PicasaPy programon kívül módosult. Ha a visszaállítást választja, a módosítások elvesznek."
                        }
                        .into(),
                    );
                    ablak.set_masodik_sor("Vissza szeretne térni?".into());
                    ablak.set_parbeszed(5);
                }
            }
            2 => self.vissza_inditasa(app, VisszaMuvelet::UtolsoMentes),
            3 => self.vissza_inditasa(app, VisszaMuvelet::Eredeti),
            _ => {
                ablak.set_parbeszed(0);
                let mut sor = self.sor.borrow_mut();
                sor.visszaallithato.clear();
                sor.visszavonhato.clear();
                sor.kulso_valtozott.clear();
                sor.foglalt = false;
            }
        }
    }

    fn mindet_feloldja(&self) {
        if let Some(szerkeszto) = &self.szerkeszto {
            szerkeszto.mindet_feloldja();
        }
    }

    /// A kérdés, a figyelmeztetés vagy a hibaablak gombja.
    fn gomb(&self, app: &AppWindow, mentes: bool, nem_kerdez: bool) {
        let ablak = app.global::<MentesAllapot>();
        let lap = ablak.get_parbeszed();
        ablak.set_parbeszed(0);
        let mut sor = self.sor.borrow_mut();
        match lap {
            3 => kovetkezo_hiba(app, &mut sor),
            1 | 2 if mentes => {
                // a PicasaPy csak a Mentéssel együtt jegyzi meg a jelölőt
                if lap == 1 && nem_kerdez {
                    sor.nem_kerdez = true;
                    if let Some(iro) = self.iro.as_deref() {
                        iro.ment(vec![(KULCS_MENTES_NEM_KERDEZ, TaroltErtek::Logikai(true))]);
                    }
                }
                self.mentes_inditasa(app, &mut sor);
            }
            _ => {
                sor.varakozo.clear();
                sor.foglalt = false;
            }
        }
    }

    fn vizsgalva(
        &self,
        app: &AppWindow,
        utak: Vec<PathBuf>,
        ismeretlen: &[String],
        nem_kerdez: bool,
    ) {
        let ablak = app.global::<MentesAllapot>();
        let mut sor = self.sor.borrow_mut();
        let tobb = utak.len() > 1;
        sor.varakozo = utak;
        if sor.varakozo.is_empty() {
            sor.foglalt = false;
        } else if !ismeretlen.is_empty() {
            // ezt a kérdést a jelölő sem némítja el: itt vész el beállítás
            ablak.set_cim("Mentés".into());
            ablak.set_szoveg(kirajzolhatatlan_szoveg(ismeretlen).into());
            ablak.set_parbeszed(2);
        } else if nem_kerdez || sor.nem_kerdez {
            self.mentes_inditasa(app, &mut sor);
        } else {
            ablak.set_cim("Mentés".into());
            ablak.set_szoveg("Lemezre menti a módosításokat?".into());
            ablak.set_masodik_sor(
                if tobb {
                    "A program biztonsági másolatot készít ezekről a fájlokról."
                } else {
                    "A program biztonsági másolatot készít erről a fájlról."
                }
                .into(),
            );
            ablak.set_ne_kerdezzen(false);
            ablak.set_parbeszed(1);
        }
    }

    fn vissza_vizsgalva(
        &self,
        app: &AppWindow,
        kijelolt_db: usize,
        eredeti: Vec<PathBuf>,
        visszavonhato: Vec<PathBuf>,
        kulso_valtozott: Vec<PathBuf>,
    ) {
        let ablak = app.global::<MentesAllapot>();
        let mut sor = self.sor.borrow_mut();
        sor.visszaallithato = eredeti;
        sor.visszavonhato = visszavonhato;
        sor.kulso_valtozott = kulso_valtozott;
        ablak.set_van_visszaallithato(!sor.visszaallithato.is_empty());
        if sor.visszaallithato.is_empty() && sor.visszavonhato.is_empty() {
            sor.foglalt = false;
            return;
        }
        let tobb = kijelolt_db > 1;
        ablak.set_cim("Visszaállítás".into());
        ablak.set_szoveg(
            if tobb {
                "Visszatér a fájlok eredeti változatához?"
            } else {
                "Visszatér a fájl eredeti változatához?"
            }
            .into(),
        );
        ablak.set_masodik_sor(
            "Ez a művelet nem vonható vissza, és az összes módosítás elvész.".into(),
        );
        ablak.set_vissza_magyarazo(
            "Az utolsó mentés visszavonásához és a szerkesztések megtartásához kattintson a \"Mentés visszavonása\" gombra."
                .into(),
        );
        ablak.set_visszaallithato_db(i32::try_from(sor.visszaallithato.len()).unwrap_or(i32::MAX));
        ablak.set_visszavonhato_db(i32::try_from(sor.visszavonhato.len()).unwrap_or(i32::MAX));
        ablak.set_vissza_kijelolt_db(i32::try_from(kijelolt_db).unwrap_or(i32::MAX));
        ablak.set_kulso_valtozott_db(i32::try_from(sor.kulso_valtozott.len()).unwrap_or(i32::MAX));
        ablak.set_parbeszed(4);
    }

    /// Egy kép mentése lezárult: a függő szerkesztés elavult, a nézett kép újratöltődik, és a
    /// szerkesztő megint írhatja.
    fn kep_lezarva(&self, app: &AppWindow, ut: &Path) {
        if let Ok(mut allapot) = self.allapot.try_borrow_mut() {
            allapot.fuggoben_szerkesztes_elvetese(ut);
        }
        nezett_ujratoltese(app, &self.allapot, ut);
        if let Some(szerkeszto) = &self.szerkeszto {
            szerkeszto.felold(ut);
        }
        let mut sor = self.sor.borrow_mut();
        sor.haladas.0 += 1;
        haladas_mutatasa(app, sor.haladas);
        sor.elavult = true;
    }

    fn valasz(&self, app: &AppWindow, valasz: Valasz) {
        match valasz {
            Valasz::Proba {
                van,
                van_eredeti,
                mappak,
            } => {
                let ablak = app.global::<MentesAllapot>();
                let mut sor = self.sor.borrow_mut();
                sor.proba_fut = false;
                // újabb változásnál ez a válasz elavult, a következő vizsgálat dönt
                if !sor.elavult {
                    ablak.set_van_mentendo(van && !sor.probalt.is_empty());
                    ablak.set_van_visszaallithato(van_eredeti && !sor.probalt.is_empty());
                }
                if self.fejlecek.borrow_mut().rogzit(mappak) {
                    ablak.set_valtozat(ablak.get_valtozat().wrapping_add(1));
                }
            }
            Valasz::Vizsgalva {
                utak,
                ismeretlen,
                nem_kerdez,
            } => self.vizsgalva(app, utak, &ismeretlen, nem_kerdez),
            Valasz::VisszaVizsgalva {
                kijelolt_db,
                eredeti,
                visszavonhato,
                kulso_valtozott,
            } => self.vissza_vizsgalva(
                app,
                kijelolt_db,
                eredeti,
                visszavonhato,
                kulso_valtozott,
            ),
            Valasz::Kep(ut) => self.kep_lezarva(app, &ut),
            Valasz::Kesz(hibak) => {
                haladas_mutatasa(app, (0, 0));
                self.mindet_feloldja();
                let mut sor = self.sor.borrow_mut();
                sor.hibak = hibauzenetek(&hibak);
                sor.elavult = true;
                kovetkezo_hiba(app, &mut sor);
            }
        }
    }

    /// Változott-e a cél, a szerkesztés vagy a rács tartalma; lemezt csak ilyenkor olvasunk.
    fn valtozas_figyelese(&self, app: &AppWindow) {
        let ablak = app.global::<MentesAllapot>();
        let Some(celok) = celpontok(app, &self.allapot) else {
            return;
        };
        let Ok(racs_jel) = self.allapot.try_borrow().map(|a| a.szerkesztes_jele()) else {
            return;
        };
        let jel = (racs_jel, ablak.get_tartalom());
        let mut sor = self.sor.borrow_mut();
        if jel != sor.jel {
            // a szerkesztő most írt: a Ctrl+S ne várja meg a vizsgálatot
            if jel.0 .1 != sor.jel.0 .1 && !celok.is_empty() {
                ablak.set_van_mentendo(true);
            }
            sor.jel = jel;
            sor.elavult = true;
        }
        if celok != sor.probalt {
            if celok.is_empty() {
                ablak.set_van_mentendo(false);
                ablak.set_van_visszaallithato(false);
            }
            sor.probalt = celok;
            sor.elavult = true;
        }
    }

    fn probat_kuld(&self) {
        let mut sor = self.sor.borrow_mut();
        let mut fejlecek = self.fejlecek.borrow_mut();
        if sor.proba_fut || !(sor.elavult || fejlecek.uj) {
            return;
        }
        let Ok(allapot) = self.allapot.try_borrow() else {
            return;
        };
        let mappak = fejlecek
            .kert
            .iter()
            .map(|&mappa| (mappa, allapot.csoport_utjai(mappa)))
            .collect();
        let celok = sor.probalt.clone();
        sor.proba_fut = self.keres.send(Keres::Proba { celok, mappak }).is_ok();
        sor.elavult = false;
        fejlecek.uj = false;
    }
}

fn kovetkezo_hiba(app: &AppWindow, sor: &mut Sor) {
    if sor.hibak.is_empty() {
        sor.foglalt = false;
        return;
    }
    let ablak = app.global::<MentesAllapot>();
    ablak.set_cim("Hiba".into());
    ablak.set_szoveg(sor.hibak.remove(0).into());
    ablak.set_parbeszed(3);
}

/// Nézőben a látott kép, a rácsban a kijelölés.
fn celpontok(app: &AppWindow, allapot: &RefCell<Allapot>) -> Option<Vec<PathBuf>> {
    let allapot = allapot.try_borrow().ok()?;
    Some(if app.get_nezo_nyitva() {
        let nezett = allapot.nezett.and_then(|id| allapot.fotok.get(id));
        nezett.map(|foto| foto.ut.clone()).into_iter().collect()
    } else {
        allapot.kijelolt_utak()
    })
}

fn visszahivasok_bekotese(app: &AppWindow, felulet: &Rc<Felulet>) {
    let ablak = app.global::<MentesAllapot>();
    let (gyenge, f) = (app.as_weak(), Rc::clone(felulet));
    ablak.on_kerve(move || {
        let Some(app) = gyenge.upgrade() else { return };
        f.vizsgal(celpontok(&app, &f.allapot).unwrap_or_default());
    });
    let (gyenge, f) = (app.as_weak(), Rc::clone(felulet));
    ablak.on_vissza_kerve(move || {
        let Some(app) = gyenge.upgrade() else { return };
        f.vissza_vizsgal(celpontok(&app, &f.allapot).unwrap_or_default());
    });
    let f = Rc::clone(felulet);
    ablak.on_mappa_mentese_kerve(move |mappa| f.vizsgal(f.fejlec_celjai(mappa)));
    let f = Rc::clone(felulet);
    ablak.on_mappa_mentendo(move |mappa, _valtozat| {
        usize::try_from(mappa).is_ok_and(|mappa| {
            f.fejlecek
                .try_borrow_mut()
                .is_ok_and(|mut fejlecek| fejlecek.kerdez(mappa))
        })
    });
    let (gyenge, f) = (app.as_weak(), Rc::clone(felulet));
    ablak.on_valasz(move |mentes, nem_kerdez| {
        let Some(app) = gyenge.upgrade() else { return };
        f.gomb(&app, mentes, nem_kerdez);
    });
    let (gyenge, f) = (app.as_weak(), Rc::clone(felulet));
    ablak.on_vissza_valasz(move |valasz| {
        let Some(app) = gyenge.upgrade() else { return };
        f.vissza_valasz(&app, valasz);
    });
}

/// Mindkét mentés bekötése.
pub(crate) fn bekot(
    app: &AppWindow,
    allapot: &Rc<RefCell<Allapot>>,
    (iro, szerkeszto): (Option<Rc<BeallitasIro>>, Option<SzerkesztoMunkas>),
) -> Orzok {
    let masolat = crate::mentes_masolat::bekot(app, allapot);
    let (keres_ki, keres_be) = mpsc::channel();
    let (valasz_ki, valasz_be) = mpsc::channel();
    let gyorstar = iro.as_deref().map(|iro| iro.mappa().to_path_buf());
    let leallas = Arc::new(AtomicBool::new(false));
    let (szalon, jelzo) = (szerkeszto.clone(), Arc::clone(&leallas));
    let szal = std::thread::Builder::new()
        .name("mentes-eredeti".into())
        .spawn(move || munkas_szal(keres_be, valasz_ki, gyorstar, szalon, jelzo))
        .map_err(|hiba| crate::naplo(&format!("a mentés szála nem indult el: {hiba}")))
        .ok();
    let lezaro = Lezaro {
        leallas,
        keres: keres_ki.clone(),
        szal,
    };
    let felulet = Rc::new(Felulet {
        allapot: Rc::clone(allapot),
        szerkeszto,
        iro,
        keres: keres_ki,
        sor: RefCell::default(),
        fejlecek: RefCell::default(),
    });
    visszahivasok_bekotese(app, &felulet);

    let gyenge = app.as_weak();
    let idozito = Timer::default();
    idozito.start(TimerMode::Repeated, Duration::from_millis(30), move || {
        let Some(app) = gyenge.upgrade() else { return };
        felulet.valtozas_figyelese(&app);
        while let Ok(valasz) = valasz_be.try_recv() {
            felulet.valasz(&app, valasz);
        }
        felulet.probat_kuld();
    });
    (masolat, idozito, lezaro)
}

fn kirajzolhatatlan_szoveg(nevek: &[String]) -> String {
    format!(
        "Ezeken a képeken olyan szerkesztés van, amit a PicaRust még nem tud megjeleníteni: {}\n\n\
         A mentés ezek nélkül írja ki a képet, és a beállítások elvesznek. Ez nem vonható vissza.",
        nevek.join(", ")
    )
}

/// A nézőben látott, most mentett kép újratöltése: a szerkesztő a régi láncot tartaná.
fn nezett_ujratoltese(app: &AppWindow, allapot: &RefCell<Allapot>, ut: &Path) {
    if !app.get_nezo_nyitva() {
        return;
    }
    let id = allapot.try_borrow().ok().and_then(|a| {
        a.nezett
            .filter(|&id| a.fotok.get(id).is_some_and(|f| f.ut == ut))
    });
    if let Some(id) = id.and_then(|id| i32::try_from(id).ok()) {
        app.invoke_kep_megnyitva(id);
    }
}
