//! A szerkesztő figyelmeztető ablakai (#931): a mentés hibái (PicasaPy `PhotoViewerEditWorkflow`)
//! és a külső felülírás (`edit_journal_controller.py`). A napló lemezműveletei saját
//! háttérszálon futnak; a felület szála csak üzenetet küld és választ olvas.

use std::cell::RefCell;
use std::collections::{HashSet, VecDeque};
use std::path::{Path, PathBuf};
use std::rc::Rc;
use std::sync::mpsc::{self, Receiver, Sender};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use pr_index::szerkesztes_naplo::{self as naplo_tar, Bejegyzes, NAPLO_FAJL};
use slint::{ComponentHandle, Model, ModelRc, SharedString, VecModel};

use crate::mentesi_ellenorzes::MentesHibaFaja;
use crate::racsmodell::Allapot;
use crate::{naplo, AppWindow, FigyelmeztetoAllapot, HibasavAllapot};

/// Az írásvédett mappa üzenete soronként, a PicasaPy-ban mért tördeléssel.
const IRASVEDETT: [&str; 7] = [
    "A fájl írásvédett; szerkesztéséhez a PicaRust-nak",
    "másolatot kell készítenie a fájl mappájáról. Szeretne",
    "most másolatot készíteni?",
    "",
    "Az automatikus másolás még nem érhető el. A kép",
    "szerkesztéséhez másold át egy írható mappába, vagy",
    "vedd le róla az írásvédelmet.",
];

const LEMEZHIBA: &str = "Lemezhiba történt. A lemez megtelt, vagy csak olvasható.";

/// A lista tartalmát a megmaradó modellben cseréli (rajzolás közbeni modellcsere pánikol);
/// új modellt csak az első feltöltéskor ad vissza.
fn feltolt(
    mostani: ModelRc<SharedString>,
    sorok: Vec<SharedString>,
) -> Option<ModelRc<SharedString>> {
    match mostani.as_any().downcast_ref::<VecModel<SharedString>>() {
        Some(modell) => {
            modell.set_vec(sorok);
            None
        }
        None => Some(ModelRc::new(VecModel::from(sorok))),
    }
}

/// A mentés hibája: a PicasaPy-ban ablakot nyitó hibák ablakban, a többi a hibasávon.
pub(crate) fn mentesi_hiba(app: &AppWindow, faja: MentesHibaFaja, ini: &Path, hiba: &str) {
    let (szam, sorok): (i32, Vec<SharedString>) = match faja {
        MentesHibaFaja::Irasvedett => (1, IRASVEDETT.iter().map(|&sor| sor.into()).collect()),
        MentesHibaFaja::Lemez => (2, vec![LEMEZHIBA.into(), hiba.into()]),
        MentesHibaFaja::Lanc => (3, hiba.lines().map(Into::into).collect()),
        MentesHibaFaja::Egyeb => {
            app.global::<HibasavAllapot>()
                .set_szoveg(format!("{}: {hiba}", ini.display()).into());
            return;
        }
    };
    let ablak = app.global::<FigyelmeztetoAllapot>();
    if let Some(modell) = feltolt(ablak.get_sorok(), sorok) {
        ablak.set_sorok(modell);
    }
    ablak.set_nyitas(ablak.get_nyitas().wrapping_add(1));
    ablak.set_ablak(szam);
}

/// Egy kép láncát a program kiírta: a napló is jegyezze.
pub(crate) fn mentve(app: &AppWindow, foto: &Path) {
    app.global::<FigyelmeztetoAllapot>()
        .invoke_mentve(foto.to_string_lossy().as_ref().into());
}

enum Keres {
    Mentve(PathBuf),
    Vizsgalat(HashSet<PathBuf>),
    Visszaallitas(Vec<Bejegyzes>),
}

enum Valasz {
    Elveszett(Vec<Bejegyzes>),
    Visszaallitva(Vec<PathBuf>),
}

/// A napló háttérszála: a kérések sorban futnak, ezért a napló írása nem versenyez.
struct NaploSzal {
    ut: PathBuf,
    ki: Sender<Valasz>,
    /// A már jelzett veszteségek: ugyanarra nem szólunk újra.
    jelzett: HashSet<(PathBuf, String)>,
}

/// A mentés ideje a napló ISO alakjában (UTC).
fn most() -> String {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .ok()
        .and_then(|d| i128::try_from(d.as_nanos()).ok())
        .and_then(crate::oldalsav::iso_datum_ns)
        .map(|ido| format!("{ido}+00:00"))
        .unwrap_or_default()
}

impl NaploSzal {
    fn rogzit(&self, foto: &Path) {
        if let Err(hiba) = naplo_tar::rogzit(&self.ut, foto, &most()) {
            naplo(&format!("a szerkesztés-napló nem írható: {hiba}"));
        }
    }

    fn uj_vesztesegek(&self, mappak: &HashSet<PathBuf>) -> Vec<Bejegyzes> {
        naplo_tar::elveszettek(&self.ut, mappak)
            .into_iter()
            .filter(|b| !self.jelzett.contains(&(b.foto.clone(), b.lanc.clone())))
            .collect()
    }

    /// Megkeresi a felülírt szerkesztéseket. A várakozás alatt érkezett, még el nem végzett
    /// kéréseket a hátralék végére teszi.
    fn vizsgal(
        &mut self,
        mappak: &HashSet<PathBuf>,
        be: &Receiver<Keres>,
        hatralek: &mut VecDeque<Keres>,
    ) {
        let mut talalt = self.uj_vesztesegek(mappak);
        if talalt.is_empty() {
            return;
        }
        // Éppen most befejeződő saját mentés nem veszteség: a jelzése még úton lehet.
        std::thread::sleep(Duration::from_millis(300));
        for keres in be.try_iter() {
            match keres {
                Keres::Mentve(foto) => self.rogzit(&foto),
                mas => hatralek.push_back(mas),
            }
        }
        talalt = self.uj_vesztesegek(mappak);
        self.jelzett
            .extend(talalt.iter().map(|b| (b.foto.clone(), b.lanc.clone())));
        if !talalt.is_empty() && self.ki.send(Valasz::Elveszett(talalt)).is_err() {
            naplo("a felülírás jelzése nem küldhető el");
        }
    }

    fn visszaallit(&mut self, bejegyzesek: Vec<Bejegyzes>) {
        let mut kesz = Vec::new();
        for b in bejegyzesek {
            match naplo_tar::visszaallit(&b) {
                Ok(()) => {
                    self.jelzett.remove(&(b.foto.clone(), b.lanc.clone()));
                    kesz.push(b.foto);
                }
                Err(hiba) => naplo(&format!("a szerkesztés nem állítható vissza: {hiba}")),
            }
        }
        if self.ki.send(Valasz::Visszaallitva(kesz)).is_err() {
            naplo("a visszaállítás eredménye nem küldhető el");
        }
    }

    fn fut(mut self, be: Receiver<Keres>) {
        crate::prioritas::sajat_szal(crate::prioritas::HATTER);
        let mut hatralek = VecDeque::new();
        while let Some(keres) = hatralek.pop_front().or_else(|| be.recv().ok()) {
            match keres {
                Keres::Mentve(foto) => self.rogzit(&foto),
                Keres::Vizsgalat(mappak) => self.vizsgal(&mappak, &be, &mut hatralek),
                Keres::Visszaallitas(lista) => self.visszaallit(lista),
            }
        }
    }
}

/// A felület oldala: a nézet változásakor vizsgálatot kér, a talált veszteséget megmutatja.
struct Figyelo {
    allapot: Rc<RefCell<Allapot>>,
    keres: Sender<Keres>,
    valasz: Receiver<Valasz>,
    /// A legutóbb vizsgált nézet: a könyvtár változata és az aktív mappa.
    latott: Option<(u64, i32)>,
    /// A még meg nem mutatott veszteségek (egyszerre egy ablak van nyitva).
    varakozik: Vec<Bejegyzes>,
    mutatott: Rc<RefCell<Vec<Bejegyzes>>>,
}

impl Figyelo {
    fn utem(&mut self, app: &AppWindow) {
        while let Ok(valasz) = self.valasz.try_recv() {
            match valasz {
                Valasz::Elveszett(mut uj) => self.varakozik.append(&mut uj),
                Valasz::Visszaallitva(kepek) => self.frissit(app, &kepek),
            }
        }
        self.mutat(app);
        self.nezet_figyelese(app);
    }

    fn mutat(&mut self, app: &AppWindow) {
        let ablak = app.global::<FigyelmeztetoAllapot>();
        if self.varakozik.is_empty() || ablak.get_ablak() != 0 {
            return;
        }
        let nevek = self
            .varakozik
            .iter()
            .filter_map(|b| b.foto.file_name())
            .map(|nev| format!("• {}", nev.to_string_lossy()).into())
            .collect();
        if let Some(modell) = feltolt(ablak.get_nevek(), nevek) {
            ablak.set_nevek(modell);
        }
        *self.mutatott.borrow_mut() = std::mem::take(&mut self.varakozik);
        ablak.set_ablak(4);
    }

    fn nezet_figyelese(&mut self, app: &AppWindow) {
        let Ok(allapot) = self.allapot.try_borrow() else {
            return;
        };
        let nezet = (allapot.szerkesztes_jele().0, app.get_aktiv_mappa());
        if self.latott == Some(nezet) {
            return;
        }
        self.latott = Some(nezet);
        let mappak: HashSet<&Path> = allapot.fotok.iter().filter_map(|f| f.ut.parent()).collect();
        let mappak = mappak.into_iter().map(Path::to_path_buf).collect();
        if self.keres.send(Keres::Vizsgalat(mappak)).is_err() {
            naplo("a szerkesztés-napló szála leállt");
        }
    }

    /// A visszaállított képek bélyegképe és a nézőben nyitott kép újratöltése.
    fn frissit(&self, app: &AppWindow, kepek: &[PathBuf]) {
        let mut nezett = None;
        if let Ok(mut allapot) = self.allapot.try_borrow_mut() {
            for foto in kepek {
                allapot.fuggoben_szerkesztes_elvetese(foto);
                let _ = allapot.kep_mentes_utan_frissit(foto, None);
            }
            nezett = allapot
                .nezett
                .filter(|&id| allapot.fotok.get(id).is_some_and(|f| kepek.contains(&f.ut)));
        }
        if let Some(id) = nezett.and_then(|id| i32::try_from(id).ok()) {
            if app.get_nezo_nyitva() {
                app.invoke_kep_megnyitva(id);
            }
        }
    }
}

/// A napló és a külső felülírás figyelése; a gyorstár a napló helye.
pub(crate) fn bekot(app: &AppWindow, allapot: &Rc<RefCell<Allapot>>, gyorstar: &Path) {
    let (keres, keres_be) = mpsc::channel();
    let (valasz_ki, valasz) = mpsc::channel();
    let szal = NaploSzal {
        ut: gyorstar.join(NAPLO_FAJL),
        ki: valasz_ki,
        jelzett: HashSet::new(),
    };
    std::thread::spawn(move || szal.fut(keres_be));

    let mutatott = Rc::new(RefCell::new(Vec::new()));
    let mut figyelo = Figyelo {
        allapot: Rc::clone(allapot),
        keres: keres.clone(),
        valasz,
        latott: None,
        varakozik: Vec::new(),
        mutatott: Rc::clone(&mutatott),
    };
    let gyenge = app.as_weak();
    let idozito = slint::Timer::default();
    idozito.start(
        slint::TimerMode::Repeated,
        Duration::from_millis(200),
        move || {
            if let Some(app) = gyenge.upgrade() {
                figyelo.utem(&app);
            }
        },
    );

    let ablak = app.global::<FigyelmeztetoAllapot>();
    let mentes = keres.clone();
    ablak.on_mentve(move |foto| {
        if mentes
            .send(Keres::Mentve(PathBuf::from(foto.as_str())))
            .is_err()
        {
            naplo("a szerkesztés-napló szála leállt");
        }
    });
    ablak.on_visszaallit(move || {
        // az időzítő a felülettel együtt él
        let _ = &idozito;
        let lista = mutatott.borrow_mut().drain(..).collect();
        if keres.send(Keres::Visszaallitas(lista)).is_err() {
            naplo("a szerkesztés-napló szála leállt");
        }
    });
}

#[cfg(test)]
#[path = "figyelmezteto_naplo_tesztek.rs"]
mod naplo_tesztek;
