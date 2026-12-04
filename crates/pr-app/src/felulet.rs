//! A Slint-ablak összekötése a könyvtárral és a háttérszálakkal.

use std::cell::RefCell;
use std::collections::{BTreeSet, HashSet, VecDeque};
use std::path::{Path, PathBuf};
use std::rc::Rc;
use std::sync::atomic::Ordering;
use std::sync::mpsc::{self, Receiver, Sender};
use std::sync::Arc;
use std::time::{Duration, Instant};

use slint::{ComponentHandle, Image, ModelRc, Timer, TimerMode, VecModel};

use crate::beallitas::Beallitas;
use crate::feladat::Sorban;
use crate::kijeloles::Kijeloles;
use crate::munkasok::{self, ArcSzamlalo, Eredmeny, Foto, InduloAdat, Mappa, Munka};
use crate::racsmodell::{kep_slintbe, Allapot, RacsModell};
use crate::valtozas_alkalmaz;
use crate::{elrendezes, naplo, AppWindow, MappaElem};

/// Az indításkori 1000-230 képpontos rácshoz; az első ütem a valódi szélességre igazít.
const KEZDO_OSZLOP: usize = 4;
const MAX_MAPPANKENTI_UTEM: usize = 32;
const MAX_KEPENKENTI_UTEM: usize = 256;

#[derive(Default)]
struct InduloAllapot {
    kesz: bool,
    hiba: Option<String>,
    arc_kesz_kulcsok: HashSet<String>,
}

struct InduloMuvelet {
    mappak: Vec<Mappa>,
    ismert_almappak: HashSet<PathBuf>,
    figyelot_indit: bool,
}

impl InduloAllapot {
    /// A háttérből kapott induló üzenetből kiszámítja a felület teendőit.
    fn kezeld(&mut self, gyoker: &Path, eredmeny: Result<InduloAdat, String>) -> InduloMuvelet {
        let (mappak, arc_kesz_kulcsok, hiba) = match eredmeny {
            Ok(adat) => (adat.mappak, adat.arc_kesz_kulcsok, None),
            Err(hiba) => (Vec::new(), HashSet::new(), Some(hiba)),
        };
        self.kesz = true;
        self.hiba = hiba;
        self.arc_kesz_kulcsok = arc_kesz_kulcsok;
        let ismert_almappak = ismert_almappak(gyoker, &mappak);
        InduloMuvelet {
            mappak,
            ismert_almappak,
            figyelot_indit: true,
        }
    }

    fn allapotszoveg(&self) -> Option<String> {
        self.hiba
            .as_ref()
            .map(|hiba| format!("A képtár betöltése nem sikerült: {hiba}"))
    }

    fn sikeres_mappabetoltes(&mut self) {
        self.hiba = None;
    }

    fn darabszamos_allapotszoveg(
        &self,
        kepek: usize,
        mappak: usize,
        varakozo: usize,
        arc_kesz: usize,
        arc_osszes: usize,
    ) -> String {
        format!(
            "{kepek} kép, {mappak} mappa   várakozó bélyegkép: {varakozo}   arckeresés: {arc_kesz}/{arc_osszes}"
        )
    }
}

struct UtemezettMappa {
    mappa: Mappa,
    teljes_kep_db: usize,
}

impl UtemezettMappa {
    fn uj(mappa: Mappa) -> Self {
        let teljes_kep_db = mappa.fotok.len();
        Self {
            mappa,
            teljes_kep_db,
        }
    }
}

#[derive(Default)]
struct NyilvantartasEredmeny {
    uj_fejlecek: Vec<(String, usize)>,
    uj_munkak: Vec<(usize, Foto)>,
    arcra_kuldo: Vec<Foto>,
    regi_sor_db: usize,
    uj_sorok: Option<(usize, usize)>,
}

impl InduloAllapot {
    fn regisztral_mappakat(
        &mut self,
        allapot: &mut Allapot,
        mappak: Vec<UtemezettMappa>,
    ) -> NyilvantartasEredmeny {
        let regi_sorok = allapot.sorok.len();
        let regi_utolso_sor = allapot.sorok.last().cloned();
        let volt_mappa = !mappak.is_empty();
        let mut eredmeny = NyilvantartasEredmeny {
            regi_sor_db: regi_sorok,
            ..NyilvantartasEredmeny::default()
        };
        for utemezett in mappak {
            let UtemezettMappa {
                mappa,
                teljes_kep_db,
            } = utemezett;
            let nev = mappa.nev.clone();
            let (uj_mappa, ujak) = allapot.hozzaad(mappa, teljes_kep_db);
            if uj_mappa {
                eredmeny.uj_fejlecek.push((nev, teljes_kep_db));
            }
            eredmeny.arcra_kuldo.extend(
                ujak.iter()
                    .filter(|(_, foto)| {
                        !munkasok::arckeresesbol_kimarad(foto, &self.arc_kesz_kulcsok)
                    })
                    .map(|(_, foto)| foto.clone()),
            );
            eredmeny.uj_munkak.extend(ujak);
        }
        if volt_mappa {
            self.sikeres_mappabetoltes();
        }
        let megvaltozott_regi_sor = regi_sorok
            .checked_sub(1)
            .filter(|sor| allapot.sorok.get(*sor) != regi_utolso_sor.as_ref());
        let elso_erintett_sor = megvaltozott_regi_sor.unwrap_or(regi_sorok);
        let sor_db = allapot.sorok.len();
        if sor_db > elso_erintett_sor {
            eredmeny.uj_sorok = Some((elso_erintett_sor, sor_db - elso_erintett_sor));
        }
        eredmeny
    }
}

/// Amit az ablak időzítője tart a kezében.
struct Kezelo {
    allapot: Rc<RefCell<Allapot>>,
    modell: Rc<RacsModell>,
    oldalsav: Rc<VecModel<MappaElem>>,
    be: Receiver<Eredmeny>,
    eredmeny_ki: Sender<Eredmeny>,
    munkak: Arc<Sorban<Munka>>,
    gyoker: PathBuf,
    indulo: InduloAllapot,
    mappa_sor: VecDeque<UtemezettMappa>,
    arc_ki: Sender<Foto>,
    arc_szamlalo: Arc<ArcSzamlalo>,
    utolso_allapotsor: Instant,
    kijeloles: Kijeloles,
    figyelot_indito_mappak: Option<Vec<Mappa>>,
    figyelo_ismert_almappak: HashSet<PathBuf>,
    figyelo_olvasas: Arc<crate::ures_allapot::OlvasasJelzo>,
}

impl Kezelo {
    /// Felveszi a mappákat, és sorba teszi a bélyegkép- és arckereső munkát.
    fn felvesz(&mut self, mappak: Vec<UtemezettMappa>) {
        let felvetel = self
            .indulo
            .regisztral_mappakat(&mut self.allapot.borrow_mut(), mappak);
        for (nev, teljes_kep_db) in felvetel.uj_fejlecek {
            self.oldalsav.push(MappaElem {
                nev: nev.into(),
                db: teljes_kep_db as i32,
            });
        }
        for foto in felvetel.arcra_kuldo {
            self.arc_szamlalo.osszes.fetch_add(1, Ordering::SeqCst);
            // az arckereső szál a program végéig él
            if self.arc_ki.send(foto).is_err() {
                naplo("az arckereso szal leallt");
            }
        }
        self.munkak
            .hatter(felvetel.uj_munkak.into_iter().map(|(id, foto)| Munka {
                id,
                foto,
                mutat: false,
            }));
        if let Some((elso_erintett_sor, erintett_sor_db)) = felvetel.uj_sorok {
            let vegso_erintett_sor = elso_erintett_sor + erintett_sor_db;
            let regi_sor_vege = vegso_erintett_sor.min(felvetel.regi_sor_db);
            for sor in elso_erintett_sor..regi_sor_vege {
                self.modell.sor_valtozott(sor);
            }
            if vegso_erintett_sor > felvetel.regi_sor_db {
                self.modell.sorok_hozzaadva(
                    felvetel.regi_sor_db,
                    vegso_erintett_sor - felvetel.regi_sor_db,
                );
            }
        }
    }

    fn utem(&mut self, app: &AppWindow) {
        self.eredmenyek(app);
        let ut_mappak = kovetkezo_mappa_utem(&mut self.mappa_sor);
        if !ut_mappak.is_empty() {
            self.felvesz(ut_mappak);
        }
        self.figyelot_indit();
        app.set_ures_racs_uzenet(crate::ures_allapot::uzenet_latszik(
            self.indulo.kesz,
            self.mappa_sor.len(),
            self.figyelo_olvasas.olvas(Instant::now()),
            self.allapot.borrow().fotok.len(),
        ));
        self.atmeretezes(app);
        if self.utolso_allapotsor.elapsed() >= Duration::from_millis(500) {
            self.utolso_allapotsor = Instant::now();
            self.allapotsor(app);
        }
    }

    fn eredmenyek(&mut self, app: &AppWindow) {
        let mut erintett = BTreeSet::new();
        let mut uj_mappak = Vec::new();
        while let Ok(eredmeny) = self.be.try_recv() {
            match eredmeny {
                Eredmeny::Belyegkep { id, foto, kep } => {
                    erintett.extend(self.allapot.borrow_mut().kep_erkezett(id, &foto, kep));
                }
                Eredmeny::Nagy { id, foto, kep } => {
                    let allapot = self.allapot.borrow();
                    if allapot.nezett == Some(id) && allapot.fotok.get(id) == Some(&foto) {
                        if let Some(kep) = kep {
                            app.set_nezo_kep(kep_slintbe(&kep));
                        }
                    }
                }
                Eredmeny::Indulo(eredmeny) => {
                    let teendok = self.indulo.kezeld(&self.gyoker, eredmeny);
                    if teendok.figyelot_indit {
                        self.figyelot_indito_mappak = Some(teendok.mappak.clone());
                        self.figyelo_ismert_almappak = teendok.ismert_almappak;
                    }
                    uj_mappak.extend(teendok.mappak);
                }
                Eredmeny::Valtozasok { valtozasok, mappak } => {
                    self.mappa_sor.clear();
                    if !mappak.is_empty() {
                        self.indulo.sikeres_mappabetoltes();
                    }
                    let alkalmazas = {
                        let mut allapot = self.allapot.borrow_mut();
                        valtozas_alkalmaz::alkalmaz(
                            &mut allapot,
                            &mut self.kijeloles,
                            &valtozasok,
                            &mappak,
                        )
                    };
                    self.oldalsav
                        .set_vec(valtozas_alkalmaz::oldalsav_adatok(&mappak));
                    if alkalmazas.racs_frissult {
                        self.modell.ujraepit();
                    }
                    match valtozas_alkalmaz::feluleti_nezo_dontes(
                        &alkalmazas.nezo,
                        app.get_nezo_nyitva(),
                    ) {
                        valtozas_alkalmaz::NezoTeendo::NemTeendo => {}
                        valtozas_alkalmaz::NezoTeendo::Ujratoltes => {
                            if let valtozas_alkalmaz::NezoEredmeny::Ujratoltendo { id, foto } =
                                &alkalmazas.nezo
                            {
                                app.set_nezo_cim(foto.ut.display().to_string().into());
                                app.set_nezo_kep(Image::default());
                                munkasok::nagy_kep(*id, foto.clone(), self.eredmeny_ki.clone());
                            }
                        }
                        valtozas_alkalmaz::NezoTeendo::Kiurites => {
                            app.set_nezo_cim(String::new().into());
                            app.set_nezo_kep(Image::default());
                        }
                    }
                    for munka in &alkalmazas.munkak {
                        let foto = &munka.foto;
                        if !munkasok::arckeresesbol_kimarad(foto, &self.indulo.arc_kesz_kulcsok) {
                            self.arc_szamlalo.osszes.fetch_add(1, Ordering::SeqCst);
                            let _ = self.arc_ki.send(foto.clone());
                        }
                    }
                    self.munkak.hatter(alkalmazas.munkak);
                }
            }
        }
        for sor in erintett {
            self.modell.sor_valtozott(sor);
        }
        self.mappa_sor
            .extend(uj_mappak.into_iter().map(UtemezettMappa::uj));
    }

    fn figyelot_indit(&mut self) {
        if !self.mappa_sor.is_empty() {
            return;
        }
        let Some(mappak) = self.figyelot_indito_mappak.take() else {
            return;
        };
        self.figyelo_olvasas = munkasok::indit_mappafigyelo(
            self.gyoker.clone(),
            std::mem::take(&mut self.figyelo_ismert_almappak),
            mappak,
            self.eredmeny_ki.clone(),
        );
    }

    /// Más ablakszélességnél új oszlopszám, a felül látott tartalom marad felül.
    fn atmeretezes(&mut self, app: &AppWindow) {
        let szelesseg = app.get_racs_szelesseg();
        let oszlop = elrendezes::oszlopok(szelesseg);
        let eddigi = self.allapot.borrow().oszlop;
        if szelesseg <= 0.0 || oszlop == eddigi {
            return;
        }
        let felso = elrendezes::felso_sor(app.get_gorgetes());
        let (cel, sor_db) = {
            let mut allapot = self.allapot.borrow_mut();
            let cel = allapot.atrendez(oszlop, felso);
            (cel, allapot.sorok.len())
        };
        self.modell.ujraepit();
        app.set_gorgetes(elrendezes::gorgetes_sorhoz(
            cel,
            sor_db,
            app.get_racs_magassag(),
        ));
    }

    fn allapotsor(&self, app: &AppWindow) {
        if let Some(szoveg) = self.indulo.allapotszoveg() {
            app.set_allapot(szoveg.into());
            return;
        }
        if !self.indulo.kesz {
            app.set_allapot("Képtár betöltése...".into());
            return;
        }
        let (kepek, mappak) = {
            let a = self.allapot.borrow();
            (a.fotok.len(), a.mappak.len())
        };
        let szoveg = self.indulo.darabszamos_allapotszoveg(
            kepek,
            mappak,
            self.munkak.hossz(),
            self.arc_szamlalo.kesz.load(Ordering::SeqCst),
            self.arc_szamlalo.osszes.load(Ordering::SeqCst),
        );
        // változatlan érték nem rajzoltat újra
        app.set_allapot(szoveg.into());
    }
}

/// A gyökér közvetlen almappái, amelyek alatt a mappák már ismertek.
fn ismert_almappak(gyoker: &Path, mappak: &[Mappa]) -> HashSet<PathBuf> {
    mappak
        .iter()
        .filter_map(|m| m.ut.strip_prefix(gyoker).ok())
        .filter_map(|r| r.components().next())
        .map(|c| gyoker.join(c))
        .collect()
}

fn kovetkezo_mappa_utem(mappak: &mut VecDeque<UtemezettMappa>) -> Vec<UtemezettMappa> {
    let mut utem = Vec::new();
    let mut kep_db = 0;
    while utem.len() < MAX_MAPPANKENTI_UTEM {
        let Some(mut kovetkezo) = mappak.pop_front() else {
            break;
        };
        let hatralevo = kovetkezo.mappa.fotok.len();
        let szabad = MAX_KEPENKENTI_UTEM.saturating_sub(kep_db);
        if hatralevo > szabad && szabad > 0 {
            let folytatas = kovetkezo.mappa.fotok.split_off(szabad);
            mappak.push_front(UtemezettMappa {
                mappa: Mappa {
                    ut: kovetkezo.mappa.ut.clone(),
                    nev: kovetkezo.mappa.nev.clone(),
                    fotok: folytatas,
                },
                teljes_kep_db: kovetkezo.teljes_kep_db,
            });
            utem.push(kovetkezo);
            break;
        }
        kep_db += hatralevo;
        utem.push(kovetkezo);
        if kep_db >= MAX_KEPENKENTI_UTEM {
            break;
        }
    }
    utem
}

pub fn futtat(beallitas: &Beallitas) -> Result<(), slint::PlatformError> {
    let app = AppWindow::new()?;

    let munkak = Arc::new(Sorban::uj());
    let (eredmeny_ki, eredmeny_be) = mpsc::channel();
    let magok = std::thread::available_parallelism()
        .map(|n| n.get())
        .unwrap_or(2);
    naplo(&format!("belyegkep-szalak: {magok}"));
    munkasok::indit_belyegkep_szalak(magok, &munkak, &eredmeny_ki, &beallitas.gyorstar);

    let arc_szamlalo = Arc::new(ArcSzamlalo::default());
    let arcnaplo_ut = beallitas.gyorstar.join("arcok.tsv");
    let arc_ki = munkasok::indit_arckereso(
        beallitas.modell.clone(),
        arcnaplo_ut.clone(),
        Arc::clone(&arc_szamlalo),
    );

    let allapot = Rc::new(RefCell::new(Allapot::uj(KEZDO_OSZLOP, Arc::clone(&munkak))));
    let modell = Rc::new(RacsModell::uj(Rc::clone(&allapot)));
    let oldalsav = Rc::new(VecModel::<MappaElem>::default());
    app.set_sorok(ModelRc::from(Rc::clone(&modell)));
    app.set_mappak(ModelRc::from(Rc::clone(&oldalsav)));

    let mut kezelo = Kezelo {
        allapot: Rc::clone(&allapot),
        modell,
        oldalsav,
        be: eredmeny_be,
        eredmeny_ki: eredmeny_ki.clone(),
        munkak,
        gyoker: beallitas.gyoker.clone(),
        indulo: InduloAllapot::default(),
        mappa_sor: VecDeque::new(),
        arc_ki,
        arc_szamlalo,
        utolso_allapotsor: Instant::now(),
        kijeloles: Kijeloles::uj(),
        figyelot_indito_mappak: None,
        figyelo_ismert_almappak: HashSet::new(),
        figyelo_olvasas: Arc::default(),
    };
    kezelo.allapotsor(&app);
    munkasok::indit_indulo_beolvasas(beallitas.gyoker.clone(), arcnaplo_ut, eredmeny_ki.clone());

    visszahivasok(&app, &allapot, &eredmeny_ki);

    let idozito = Timer::default();
    let gyenge = app.as_weak();
    idozito.start(TimerMode::Repeated, Duration::from_millis(15), move || {
        if let Some(app) = gyenge.upgrade() {
            kezelo.utem(&app);
        }
    });
    naplo("ablak indul");
    app.run()?;
    naplo("ablak bezarva");
    Ok(())
}

fn visszahivasok(app: &AppWindow, allapot: &Rc<RefCell<Allapot>>, ki: &Sender<Eredmeny>) {
    let (gyenge, a) = (app.as_weak(), Rc::clone(allapot));
    app.on_mappa_valasztva(move |mappa| {
        let Some(app) = gyenge.upgrade() else { return };
        let magassag = app.get_racs_magassag();
        let cel = {
            let a = a.borrow();
            elrendezes::mappa_sora(&a.sorok, mappa as usize)
                .map(|sor| elrendezes::gorgetes_sorhoz(sor, a.sorok.len(), magassag))
        };
        if let Some(y) = cel {
            app.set_aktiv_mappa(mappa);
            app.set_gorgetes(y);
        }
    });

    let (gyenge, a, ki) = (app.as_weak(), Rc::clone(allapot), ki.clone());
    app.on_kep_megnyitva(move |id| {
        let Some(app) = gyenge.upgrade() else { return };
        let id = id as usize;
        let Some((foto, elonezet)) = a.borrow_mut().megnyit(id) else {
            return;
        };
        // a bélyegkép azonnal látszik, a nagy kép a dekódolás után váltja le
        app.set_nezo_cim(foto.ut.display().to_string().into());
        app.set_nezo_kep(elonezet.unwrap_or_default());
        app.set_nezo_nyitva(true);
        munkasok::nagy_kep(id, foto, ki.clone());
    });

    let (gyenge, a) = (app.as_weak(), Rc::clone(allapot));
    app.on_vissza(move || {
        let Some(app) = gyenge.upgrade() else { return };
        a.borrow_mut().nezett = None;
        app.set_nezo_nyitva(false);
        app.set_nezo_kep(Image::default());
    });
}

#[cfg(test)]
#[path = "felulet_ures_racs_tesztek.rs"]
mod ures_racs_tesztek;

#[cfg(test)]
mod tesztek {
    use super::*;
    use crate::feladat::Sorban;
    use crate::munkasok::{Foto, InduloAdat, Mappa};
    use crate::racsmodell::Allapot;

    #[test]
    fn felulet_nem_hivja_a_lemezolvasokat_a_felepitesben() {
        let vege = include_str!("felulet.rs");
        let forras = vege
            .split_once("#[cfg(test)]")
            .map(|(forras, _)| forras)
            .unwrap_or(vege);

        assert!(
            !forras.contains("fa_beolvas"),
            "a felulet fajaban ne legyen mappafa-beolvasas"
        );
        assert!(
            !forras.contains("pr_scan"),
            "a felület ne érje el a pr-scan csomagot, átnevezett importtal sem"
        );
        assert!(
            !forras.contains("arcnaplo::beolvas"),
            "a felulet fajaban ne legyen arcnaplo-beolvasas"
        );
        assert!(
            forras.contains("munkasok::indit_indulo_beolvasas"),
            "az indulo lemezbeolvasast a munkasok modul inditsa"
        );
    }

    #[test]
    fn indulo_kezeles_arcnaplo_kulccsal_es_figyelovel_slint_nelkul() {
        let gyoker = Path::new("keptar");
        let foto = Foto {
            ut: gyoker.join("album/foto.jpg"),
            meret: 123,
            mtime_ns: 456,
        };
        let mappa = Mappa {
            ut: gyoker.join("album"),
            nev: "album".to_string(),
            fotok: vec![foto.clone()],
        };
        let kulcs = pr_faces::arcnaplo::kulcs(&foto.ut, foto.meret, foto.mtime_ns);
        let mut allapot = InduloAllapot::default();

        let muvelet = allapot.kezeld(
            gyoker,
            Ok(InduloAdat {
                mappak: vec![mappa.clone()],
                arc_kesz_kulcsok: HashSet::from([kulcs.clone()]),
            }),
        );

        assert!(muvelet.figyelot_indit);
        assert_eq!(
            muvelet.ismert_almappak,
            HashSet::from([gyoker.join("album")])
        );
        assert_eq!(muvelet.mappak, vec![mappa]);
        assert!(allapot.arc_kesz_kulcsok.contains(&kulcs));
        assert_eq!(allapot.allapotszoveg(), None);
    }

    #[test]
    fn indulo_hibanal_magyar_allapotot_es_figyelot_ad() {
        let gyoker = Path::new("keptar");
        let mut allapot = InduloAllapot::default();
        let muvelet = allapot.kezeld(gyoker, Err("teszt hiba".to_string()));

        assert!(muvelet.figyelot_indit);
        assert!(muvelet.mappak.is_empty());
        assert_eq!(
            allapot.allapotszoveg().as_deref(),
            Some("A képtár betöltése nem sikerült: teszt hiba")
        );
    }

    #[test]
    fn sikertelen_indulas_utan_a_sikeres_mappa_betoltes_darabszamot_mutat() {
        let gyoker = Path::new("keptar");
        let mut allapot = InduloAllapot::default();
        allapot.kezeld(gyoker, Err("teszt hiba".to_string()));
        let munkak = Arc::new(Sorban::uj());
        let mut racs = Allapot::uj(4, munkak);

        let ures = allapot.regisztral_mappakat(&mut racs, Vec::new());
        assert!(ures.arcra_kuldo.is_empty());
        assert_eq!(
            allapot.allapotszoveg().as_deref(),
            Some("A képtár betöltése nem sikerült: teszt hiba")
        );

        let feldolgozott = Foto {
            ut: PathBuf::from("keptar/album/elkeszult.jpg"),
            meret: 1,
            mtime_ns: 2,
        };
        let uj = Foto {
            ut: PathBuf::from("keptar/album/uj.jpg"),
            meret: 3,
            mtime_ns: 4,
        };
        allapot.arc_kesz_kulcsok.insert(pr_faces::arcnaplo::kulcs(
            &feldolgozott.ut,
            feldolgozott.meret,
            feldolgozott.mtime_ns,
        ));
        let eredmeny = allapot.regisztral_mappakat(
            &mut racs,
            vec![UtemezettMappa::uj(Mappa {
                ut: PathBuf::from("keptar/album"),
                nev: "album".to_string(),
                fotok: vec![feldolgozott, uj.clone()],
            })],
        );

        assert_eq!(allapot.allapotszoveg(), None);
        assert_eq!(eredmeny.arcra_kuldo, vec![uj]);
        assert_eq!((racs.fotok.len(), racs.mappak.len()), (2, 1));
        assert_eq!(
            allapot.darabszamos_allapotszoveg(racs.fotok.len(), racs.mappak.len(), 0, 0, 1),
            "2 kép, 1 mappa   várakozó bélyegkép: 0   arckeresés: 0/1"
        );
    }

    #[test]
    fn ket_utem_ertesit_a_bovulo_regi_sorrol_es_csak_az_elso_fejlecerol() {
        fn utem(kezdo: usize, db: usize) -> UtemezettMappa {
            UtemezettMappa {
                mappa: Mappa {
                    ut: PathBuf::from("keptar/album"),
                    nev: "album".to_string(),
                    fotok: (kezdo..kezdo + db)
                        .map(|index| Foto {
                            ut: PathBuf::from(format!("keptar/album/{index}.jpg")),
                            meret: index as u64,
                            mtime_ns: 0,
                        })
                        .collect(),
                },
                teljes_kep_db: 5,
            }
        }

        let mut indulo = InduloAllapot::default();
        let mut racs = Allapot::uj(4, Arc::new(Sorban::uj()));

        let elso = indulo.regisztral_mappakat(&mut racs, vec![utem(0, 3)]);
        assert_eq!(elso.uj_sorok, Some((0, 2)));
        assert_eq!(elso.uj_fejlecek.len(), 1);

        let masodik = indulo.regisztral_mappakat(&mut racs, vec![utem(3, 2)]);
        assert_eq!(masodik.uj_sorok, Some((1, 2)));
        assert!(masodik.uj_fejlecek.is_empty());
        assert_eq!(
            racs.sorok,
            vec![
                crate::elrendezes::SorTipus::Fejlec { mappa: 0 },
                crate::elrendezes::SorTipus::Kepek { elso: 0, db: 4 },
                crate::elrendezes::SorTipus::Kepek { elso: 4, db: 1 },
            ]
        );
    }

    #[test]
    fn egy_idozito_utem_legfeljebb_a_nevezett_mennyisegu_mappat_veszi_fel() {
        let mut mappak = (0..MAX_MAPPANKENTI_UTEM + 2)
            .map(|index| Mappa {
                ut: PathBuf::from(format!("album-{index}")),
                nev: format!("album-{index}"),
                fotok: Vec::new(),
            })
            .map(UtemezettMappa::uj)
            .collect::<std::collections::VecDeque<_>>();

        let elso_utem = kovetkezo_mappa_utem(&mut mappak);

        assert_eq!(elso_utem.len(), MAX_MAPPANKENTI_UTEM);
        assert_eq!(mappak.len(), 2);
    }

    #[test]
    fn egy_idozito_utem_kepszam_alapjan_felosztja_a_nagy_mappat() {
        fn mappa(nev: &str, kezdo: usize, db: usize) -> Mappa {
            Mappa {
                ut: PathBuf::from(nev),
                nev: nev.to_string(),
                fotok: (kezdo..kezdo + db)
                    .map(|index| Foto {
                        ut: PathBuf::from(format!("{nev}/{index}.jpg")),
                        meret: index as u64,
                        mtime_ns: 0,
                    })
                    .collect(),
            }
        }
        let mut mappak = std::collections::VecDeque::from([
            UtemezettMappa::uj(mappa("elso", 0, 200)),
            UtemezettMappa::uj(mappa("masodik", 200, 100)),
        ]);

        let elso_utem = kovetkezo_mappa_utem(&mut mappak);
        let masodik_utem = kovetkezo_mappa_utem(&mut mappak);

        assert_eq!(
            elso_utem
                .iter()
                .map(|m| m.mappa.fotok.len())
                .collect::<Vec<_>>(),
            vec![200, 56]
        );
        assert_eq!(elso_utem[0].mappa.ut, PathBuf::from("elso"));
        assert_eq!(elso_utem[1].mappa.ut, PathBuf::from("masodik"));
        assert_eq!(elso_utem[1].teljes_kep_db, 100);
        assert_eq!(masodik_utem.len(), 1);
        assert_eq!(masodik_utem[0].mappa.ut, PathBuf::from("masodik"));
        assert_eq!(masodik_utem[0].teljes_kep_db, 100);
        assert_eq!(masodik_utem[0].mappa.fotok.len(), 44);
        assert!(mappak.is_empty());

        let mut kapott = elso_utem
            .iter()
            .chain(masodik_utem.iter())
            .flat_map(|m| m.mappa.fotok.iter().map(|foto| foto.ut.clone()))
            .collect::<Vec<_>>();
        let vart = (0..300)
            .map(|index| {
                let nev = if index < 200 { "elso" } else { "masodik" };
                PathBuf::from(format!("{nev}/{index}.jpg"))
            })
            .collect::<Vec<_>>();
        assert_eq!(kapott, vart);
        kapott.sort();
        kapott.dedup();
        assert_eq!(kapott.len(), 300);
    }
}
