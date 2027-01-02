//! A "Mentés" felülete (#872): Fájl ▸ Mentés, Ctrl+S és a mappafejléc lemez gombja. Mérce a
//! PicasaPy `SaveDialogs.qml`, `LightboxHeaderButtons.qml`, `app/save_rows.py` és
//! `app/save_progress.py` modulja. Minden lemezművelet egyetlen háttérszálon fut, a felület
//! közben használható; a célok ini-jét csak változás után olvassa újra.

use std::cell::RefCell;
use std::collections::{HashMap, VecDeque};
use std::fs;
use std::path::{Path, PathBuf};
use std::rc::Rc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{self, Receiver, Sender};
use std::sync::Arc;
use std::thread::JoinHandle;
use std::time::{Duration, Instant};

use slint::{ComponentHandle, Timer, TimerMode};

use crate::beallitas_tar::{ertek, BeallitasIro};
use crate::felulet::racs_felulet::FeluletiEsemeny;
use crate::mappalista_nezet::TaroltErtek;
use crate::mentes_masolat::eredeti::{
    kep_mentese, kirajzolhatatlanok, mentendok, menu_mentendok, tartalek_elfelejtese,
    tartalek_rogzitese, van_mentett_masolat, Hiba, VisszaHiba,
};
use crate::mentes_masolat::MentesOrzo;
use crate::racsmodell::Allapot;
use crate::sajat_iras::SajatIras;
use crate::szerkeszto_munkas::SzerkesztoMunkas;
use crate::{AppWindow, HelyiMenuAllapot, HibasavAllapot, MentesAllapot};

#[path = "mentes_eredeti_felulet_vissza.rs"]
mod vissza;
pub(crate) use vissza::os_reszlet;
use vissza::VisszaMuvelet;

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
        helyi: Option<PathBuf>,
        mappak: Vec<(usize, Vec<PathBuf>)>,
    },
    /// A kérés előtti vizsgálat: melyik kép mentendő, és kell-e kérdezni.
    Vizsgalat(Vec<PathBuf>),
    /// A Visszaállítás gomb után: módosult-e valamelyik cél a mentés óta.
    KulsoVizsgalat(Vec<PathBuf>),
    Mentes(Vec<PathBuf>),
    Vissza(VisszaMuvelet, Vec<PathBuf>),
    #[cfg(test)]
    TesztKapu(Sender<()>, Receiver<()>),
    Leallas,
}

enum Valasz {
    Proba {
        van: bool,
        van_eredeti: bool,
        menu_van: bool,
        helyi_van: bool,
        mappak: Vec<(usize, bool)>,
    },
    Vizsgalva {
        utak: Vec<PathBuf>,
        ismeretlen: Vec<String>,
        nem_kerdez: bool,
    },
    KulsoVizsgalva(usize),
    VisszaKesz(VisszaMuvelet, Vec<(PathBuf, VisszaHiba)>),
    /// Egy kép mentése lezárult, sikerrel (új fájladattal) vagy hibával.
    Kep {
        ut: PathBuf,
        uj_adat: Option<(u64, i128)>,
    },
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

/// A köteg képenként; kilépéskor az éppen írt kép után megáll. A pánik a `panik` hiba.
/// A lemezadat frissítését igénylő ágat (`adat_kell`) a hívó adja meg, így a részleges
/// (`Hiba::Elter`) hibánál is újrakészül a bélyegkép.
fn koteg<E>(
    utak: Vec<PathBuf>,
    friss_ini: bool,
    leallas: &AtomicBool,
    ki: &Sender<Valasz>,
    panik: E,
    adat_kell: impl Fn(&Result<(), E>) -> bool,
    muvelet: impl Fn(&Path) -> Result<(), E> + std::panic::RefUnwindSafe,
) -> Vec<(PathBuf, E)>
where
    E: Clone + From<Hiba>,
{
    let mut hibak = Vec::new();
    for ut in utak {
        if leallas.load(Ordering::SeqCst) {
            break;
        }
        let eredmeny = if friss_ini {
            std::panic::catch_unwind(|| muvelet(&ut)).unwrap_or_else(|_| Err(panik.clone()))
        } else {
            Err(E::from(Hiba::Lemez(2)))
        };
        let uj_adat = adat_kell(&eredmeny)
            .then(|| {
                fs::metadata(&ut)
                    .ok()
                    .map(|meta| (meta.len(), pr_scan::modositasi_ido_ns(&meta)))
            })
            .flatten();
        if let Err(hiba) = eredmeny {
            hibak.push((ut.clone(), hiba));
        }
        if ki.send(Valasz::Kep { ut, uj_adat }).is_err() {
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
    #[cfg(test)]
    let mut teszt_kapu: Option<(Sender<()>, Receiver<()>)> = None;
    for keres in be {
        let valasz = match keres {
            Keres::Leallas => break,
            #[cfg(test)]
            Keres::TesztKapu(indult, enged) => {
                teszt_kapu = Some((indult, enged));
                continue;
            }
            Keres::Proba {
                celok,
                helyi,
                mappak,
            } => {
                bevarva();
                Valasz::Proba {
                    van: van_mentendo(&celok),
                    van_eredeti: van_mentett_masolat(&celok),
                    menu_van: menu_mentendok(&celok),
                    helyi_van: helyi.is_some_and(|ut| menu_mentendok(&[ut])),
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
            Keres::KulsoVizsgalat(utak) => {
                bevarva();
                Valasz::KulsoVizsgalva(vissza::kulso_db(&utak, gyorstar.as_deref()))
            }
            Keres::Mentes(utak) => {
                #[cfg(test)]
                vissza::teszt_kapun_var(&mut teszt_kapu);
                let friss_ini = bevarva();
                let panik = Hiba::Formatum;
                let vegrehajt = |ut: &Path| {
                    let _iras = SajatIras::kezd(ut);
                    let eredmeny = kep_mentese(ut);
                    if let (Ok(()), Some(gyorstar)) = (&eredmeny, gyorstar.as_deref()) {
                        crate::figyelmezteto_felulet::naplozas(gyorstar, ut, None);
                        tartalek_rogzitese(gyorstar, ut);
                    }
                    eredmeny
                };
                Valasz::Kesz(koteg(
                    utak,
                    friss_ini,
                    &leallas,
                    &ki,
                    panik,
                    Result::is_ok,
                    vegrehajt,
                ))
            }
            Keres::Vissza(muvelet, utak) => {
                #[cfg(test)]
                vissza::teszt_kapun_var(&mut teszt_kapu);
                let friss_ini = bevarva();
                let panik = VisszaHiba::from(Hiba::Lemez(2));
                let vegrehajt = |ut: &Path| {
                    let _iras = SajatIras::kezd(ut);
                    let eredmeny = muvelet.vegrehajt(ut);
                    let frissit = matches!(
                        &eredmeny,
                        Ok(())
                            | Err(VisszaHiba {
                                hiba: Hiba::Elter(_),
                                ..
                            })
                    );
                    if let (true, Some(gyorstar)) = (frissit, gyorstar.as_deref()) {
                        crate::belyeg_szerkesztes::elavult_belyegek_torlese(ut, gyorstar);
                        crate::figyelmezteto_felulet::naplozas(gyorstar, ut, None);
                        tartalek_elfelejtese(gyorstar, ut);
                    }
                    eredmeny
                };
                Valasz::VisszaKesz(
                    muvelet,
                    koteg(
                        utak,
                        friss_ini,
                        &leallas,
                        &ki,
                        panik,
                        |e| {
                            matches!(
                                e,
                                Ok(())
                                    | Err(VisszaHiba {
                                        hiba: Hiba::Elter(_),
                                        ..
                                    })
                            )
                        },
                        vegrehajt,
                    ),
                )
            }
        };
        if ki.send(valasz).is_err() {
            break;
        }
    }
}

/// A PicasaPy hibaüzenete; hibaáganként egy, a lemezhibánál az első fájl nevével.
fn hibauzenetek(hibak: &[(PathBuf, Hiba)]) -> Vec<(&'static str, String)> {
    let lemez = hibak.iter().find_map(|(ut, hiba)| match hiba {
        Hiba::Lemez(kod) => {
            let nev = ut.file_name().unwrap_or_default().to_string_lossy();
            Some(format!("{UZENET_LEMEZ}\n\n{nev}\nhiba({kod})"))
        }
        Hiba::Formatum
        | Hiba::NincsEredeti
        | Hiba::NincsMentes
        | Hiba::Ketertelmu(_)
        | Hiba::Elter(_) => None,
    });
    let formatum = hibak
        .iter()
        .any(|(_, hiba)| *hiba == Hiba::Formatum)
        .then(|| UZENET_FORMATUM.to_owned());
    let uzenetek = lemez.into_iter().chain(formatum);
    uzenetek.map(|uzenet| ("Hiba", uzenet)).collect()
}

/// A kérdés, a mentés és az engedélyvizsgálat állapota a felület szálán.
#[derive(Default)]
struct Sor {
    /// A kérdésre váró képek.
    varakozo: Vec<PathBuf>,
    /// A futó köteg képei: hány kész, és hány van összesen.
    haladas: (usize, usize),
    /// A még meg nem mutatott hibaablakok: cím és szöveg.
    hibak: Vec<(&'static str, String)>,
    /// Vizsgálat, kérdés vagy mentés fut: új kérés nem indul.
    foglalt: bool,
    nem_kerdez: bool,
    proba_fut: bool,
    /// Változott valami a legutóbbi engedélyvizsgálat óta.
    elavult: bool,
    probalt: Vec<PathBuf>,
    probalt_helyi: Option<PathBuf>,
    /// A megerősítésre váró visszaállítás vagy visszavonás céljai.
    vissza_celok: Vec<PathBuf>,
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
    felulet_ki: Sender<FeluletiEsemeny>,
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
        app.global::<HibasavAllapot>()
            .set_mentes_visszaallitas(false);
        if self.keres.send(Keres::Mentes(utak)).is_ok() {
            app.global::<HibasavAllapot>().set_mentes_eredeti_fut(true);
            haladas_mutatasa(app, sor.haladas);
        } else {
            sor.foglalt = false;
            self.mindet_feloldja();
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

    /// Egy kép mentése lezárult: a függő szerkesztés elavult, a rács bélyegképe azonnal
    /// frissül az új fájladattal, a nézett kép újratöltődik, és a szerkesztő megint írhatja.
    fn kep_lezarva(&self, app: &AppWindow, ut: &Path, uj_adat: Option<(u64, i128)>) {
        if let Ok(mut allapot) = self.allapot.try_borrow_mut() {
            allapot.fuggoben_szerkesztes_elvetese(ut);
            if uj_adat.is_some() {
                if let Some(sor) = allapot.kep_mentes_utan_frissit(ut, uj_adat) {
                    let _ = self
                        .felulet_ki
                        .send(FeluletiEsemeny::SorokValtoztak(vec![sor]));
                }
            }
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
                menu_van,
                helyi_van,
                mappak,
            } => {
                let ablak = app.global::<MentesAllapot>();
                let mut sor = self.sor.borrow_mut();
                sor.proba_fut = false;
                // újabb változásnál ez a válasz elavult, a következő vizsgálat dönt
                if !sor.elavult {
                    ablak.set_van_mentendo(van && !sor.probalt.is_empty());
                    ablak.set_van_visszaallithato(van_eredeti && !sor.probalt.is_empty());
                    ablak.set_van_menu_mentendo(menu_van && !sor.probalt.is_empty());
                    ablak.set_van_helyi_mentendo(helyi_van);
                    let probalt = sor
                        .probalt_helyi
                        .as_deref()
                        .map_or_else(String::new, |ut| ut.to_string_lossy().into_owned());
                    ablak.set_helyi_probalt(probalt.into());
                    crate::helyimenu_felulet::visszaallitas_engedelye(app);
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
            Valasz::KulsoVizsgalva(db) => self.kulso_vizsgalva(app, db),
            Valasz::Kep { ut, uj_adat } => self.kep_lezarva(app, &ut, uj_adat),
            Valasz::Kesz(hibak) => self.koteg_lezarva(app, hibauzenetek(&hibak)),
            Valasz::VisszaKesz(muvelet, hibak) => {
                self.koteg_lezarva(app, muvelet.hibauzenetek(&hibak));
            }
        }
    }

    /// A köteg végén a haladás eltűnik, a szerkesztő feloldódik, a hibaablakok sorra jönnek.
    fn koteg_lezarva(&self, app: &AppWindow, hibak: Vec<(&'static str, String)>) {
        haladas_mutatasa(app, (0, 0));
        app.global::<HibasavAllapot>().set_mentes_eredeti_fut(false);
        self.mindet_feloldja();
        let mut sor = self.sor.borrow_mut();
        sor.hibak = hibak;
        sor.elavult = true;
        kovetkezo_hiba(app, &mut sor);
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
                ablak.set_van_menu_mentendo(true);
            }
            sor.jel = jel;
            sor.elavult = true;
        }
        let helyi = helyi_cel(app, &self.allapot);
        // a jobb kattintás nullára állítja az engedélyt (#1000): ugyanarra a célra is új próba kell
        let helyi_valtott = helyi != sor.probalt_helyi
            || (helyi.is_some() && ablak.get_helyi_probalt().is_empty() && !sor.proba_fut);
        if helyi_valtott {
            // cél váltásakor a nyitott menü sora azonnal szürke, nem az előző képé (#1000)
            ablak.set_van_helyi_mentendo(false);
            ablak.set_helyi_probalt(Default::default());
            sor.probalt_helyi = helyi;
            sor.elavult = true;
        }
        if celok != sor.probalt {
            if celok.is_empty() {
                ablak.set_van_mentendo(false);
                ablak.set_van_visszaallithato(false);
                ablak.set_van_menu_mentendo(false);
            }
            sor.probalt = celok;
            sor.elavult = true;
        }
        drop(sor);
        if helyi_valtott {
            crate::helyimenu_felulet::visszaallitas_engedelye(app);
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
        let helyi = sor.probalt_helyi.clone();
        sor.proba_fut = self
            .keres
            .send(Keres::Proba {
                celok,
                helyi,
                mappak,
            })
            .is_ok();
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
    let (cim, szoveg) = sor.hibak.remove(0);
    ablak.set_cim(cim.into());
    ablak.set_szoveg(szoveg.into());
    ablak.set_parbeszed(3);
}

/// Nézőben a parancsok célképe, a rácsban a kijelölés.
fn celpontok(app: &AppWindow, allapot: &RefCell<Allapot>) -> Option<Vec<PathBuf>> {
    let allapot = allapot.try_borrow().ok()?;
    Some(if app.get_nezo_nyitva() {
        allapot.nezo_celkep_ut().into_iter().collect()
    } else {
        allapot.kijelolt_utak()
    })
}

/// A helyi Mentés célképe: nézőben a látott kép, rácsban a jobb kattintott kép (#1000).
fn helyi_cel(app: &AppWindow, allapot: &RefCell<Allapot>) -> Option<PathBuf> {
    let allapot = allapot.try_borrow().ok()?;
    if app.get_nezo_nyitva() {
        return allapot.nezo_celkep_ut();
    }
    usize::try_from(app.global::<HelyiMenuAllapot>().get_kattintott())
        .ok()
        .and_then(|id| allapot.fotok.get(id).map(|foto| foto.ut.clone()))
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
        f.vissza_kerdes(&app, celpontok(&app, &f.allapot).unwrap_or_default());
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
    (iro, szerkeszto, felulet_ki): (
        Option<Rc<BeallitasIro>>,
        Option<SzerkesztoMunkas>,
        Sender<FeluletiEsemeny>,
    ),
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
        felulet_ki,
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
