//! A szerkesztő figyelmeztető ablakai (#931): a mentés hibái (PicasaPy `PhotoViewerEditWorkflow`)
//! és a külső felülírás (`edit_journal_controller.py`). A napló lemezműveletei saját
//! háttérszálon futnak; a felület szála csak üzenetet küld és választ olvas.

use std::cell::RefCell;
use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};
use std::rc::Rc;
use std::sync::mpsc::{self, Receiver, RecvTimeoutError, Sender};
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

/// A külső felülírás ablakának száma.
const FELULIRVA: i32 = 4;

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

/// Egy kép láncát a program kiírta: a mentő háttérszál jegyzi a naplóba. A lánc nélküli hívás
/// a mappa ini-jéből olvassa ki.
pub(crate) fn naplozas(gyorstar: &Path, foto: &Path, lanc: Option<&str>) {
    let ut = gyorstar.join(NAPLO_FAJL);
    let eredmeny = match lanc {
        Some(lanc) => naplo_tar::rogzit(&ut, foto, lanc, &most()),
        None => naplo_tar::rogzit_lemezrol(&ut, foto, &most()),
    };
    if let Err(hiba) = eredmeny {
        naplo(&format!("a szerkesztés-napló nem írható: {hiba}"));
    }
}

enum Keres {
    Vizsgalat(HashSet<PathBuf>),
    Visszaallitas(Vec<Bejegyzes>),
}

enum Valasz {
    Elveszett(Vec<Bejegyzes>),
    Visszaallitva(Vec<PathBuf>),
}

/// Ennyi időnként nézi meg a naplószál, változott-e egy figyelt mappa ini-je.
const FIGYELES: Duration = Duration::from_secs(2);

/// Egy fájl állapota (módosítási idő, méret); hiányzó fájlnál `None`.
type Belyeg = Option<(SystemTime, u64)>;

fn belyeg(ut: &Path) -> Belyeg {
    let adat = std::fs::metadata(ut).ok()?;
    Some((adat.modified().ok()?, adat.len()))
}

/// A napló háttérszála: a nézet mappáit kérésre és az ini változásakor is megvizsgálja.
struct NaploSzal {
    ut: PathBuf,
    ki: Sender<Valasz>,
    /// A már jelzett veszteségek: ugyanarra nem szólunk újra.
    jelzett: HashSet<(PathBuf, String)>,
    /// A nézet mappái a legutóbbi vizsgálatból.
    nezet: HashSet<PathBuf>,
    /// A naplózott mappák a naplófájl adott állapotában.
    naplozott: (Belyeg, HashSet<PathBuf>),
    /// Mappánként a legutóbb látott, illetve a már megvizsgált ini állapota.
    latott: HashMap<PathBuf, Belyeg>,
    vizsgalt: HashMap<PathBuf, Belyeg>,
}

impl NaploSzal {
    fn uj(ut: PathBuf, ki: Sender<Valasz>) -> Self {
        Self {
            ut,
            ki,
            jelzett: HashSet::new(),
            nezet: HashSet::new(),
            naplozott: (None, HashSet::new()),
            latott: HashMap::new(),
            vizsgalt: HashMap::new(),
        }
    }

    fn uj_vesztesegek(&self, mappak: &HashSet<PathBuf>) -> Vec<Bejegyzes> {
        naplo_tar::elveszettek(&self.ut, mappak)
            .into_iter()
            .filter(|b| !self.jelzett.contains(&(b.foto.clone(), b.lanc.clone())))
            .collect()
    }

    fn vizsgal(&mut self, mappak: &HashSet<PathBuf>) {
        if self.uj_vesztesegek(mappak).is_empty() {
            return;
        }
        // Egy szomszédos művelet (átnevezés, áthelyezés) vagy a másik program is lehet az írás
        // közepén; a folyamatban lévő saját mentésnek pedig a naplózása van még hátra.
        std::thread::sleep(Duration::from_millis(300));
        let talalt = crate::sajat_iras::nyugalomban(mappak, || self.uj_vesztesegek(mappak));
        self.jelzett
            .extend(talalt.iter().map(|b| (b.foto.clone(), b.lanc.clone())));
        if !talalt.is_empty() && self.ki.send(Valasz::Elveszett(talalt)).is_err() {
            naplo("a felülírás jelzése nem küldhető el");
        }
    }

    /// Azok a naplózott mappák, amelyeknek az ini-je megváltozott, és két nézés óta nyugalomban
    /// van (a félig kész írást nem vizsgáljuk).
    fn valtozott_mappak(&mut self) -> HashSet<PathBuf> {
        let naplo_belyeg = belyeg(&self.ut);
        if self.naplozott.0 != naplo_belyeg {
            self.naplozott = (naplo_belyeg, naplo_tar::naplozott_mappak(&self.ut));
        }
        let mut valtozott = HashSet::new();
        for mappa in self.naplozott.1.intersection(&self.nezet) {
            let mostani = belyeg(&mappa.join(".picasa.ini"));
            if self.vizsgalt.get(mappa) == Some(&mostani) {
                continue;
            }
            if self.latott.insert(mappa.clone(), mostani) == Some(mostani) {
                self.vizsgalt.insert(mappa.clone(), mostani);
                valtozott.insert(mappa.clone());
            }
        }
        valtozott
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
        loop {
            match be.recv_timeout(FIGYELES) {
                Ok(Keres::Vizsgalat(mappak)) => {
                    self.nezet = mappak;
                    self.vizsgal(&self.nezet.clone());
                }
                Ok(Keres::Visszaallitas(lista)) => self.visszaallit(lista),
                Err(RecvTimeoutError::Timeout) => {
                    let mappak = self.valtozott_mappak();
                    if !mappak.is_empty() {
                        self.vizsgal(&mappak);
                    }
                }
                Err(RecvTimeoutError::Disconnected) => break,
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
    /// Az előző ütemben nyitott ablak száma.
    elozo_ablak: i32,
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
        let mostani = ablak.get_ablak();
        if self.elozo_ablak == FELULIRVA && (1..FELULIRVA).contains(&mostani) {
            // egy mentési hiba az olvasatlan felülírás helyére nyílt: utána újra megmutatjuk
            self.varakozik.append(&mut self.mutatott.borrow_mut());
        }
        self.elozo_ablak = mostani;
        if self.varakozik.is_empty() || mostani != 0 {
            return;
        }
        // más párbeszéd vagy a diavetítés fölé nem nyílik: megvárja, amíg az bezárul
        let foglalt = app.get_modalis_allapot() != 2
            || app.global::<crate::DiavetitesAllapot>().get_nyitva();
        if foglalt {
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
        ablak.set_ablak(FELULIRVA);
        self.elozo_ablak = FELULIRVA;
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
    let szal = NaploSzal::uj(gyorstar.join(NAPLO_FAJL), valasz_ki);
    std::thread::spawn(move || szal.fut(keres_be));

    let mutatott = Rc::new(RefCell::new(Vec::new()));
    let mut figyelo = Figyelo {
        allapot: Rc::clone(allapot),
        keres: keres.clone(),
        valasz,
        latott: None,
        varakozik: Vec::new(),
        mutatott: Rc::clone(&mutatott),
        elozo_ablak: 0,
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
