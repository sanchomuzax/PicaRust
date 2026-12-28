//! A szerkesztő figyelmeztető ablakai (#931): a mentés hibái (PicasaPy `PhotoViewerEditWorkflow`)
//! és a külső felülírás (`edit_journal_controller.py`). A napló lemezműveletei saját
//! háttérszálon futnak; a felület szála csak üzenetet küld és választ olvas.

use std::cell::RefCell;
use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};
use std::rc::Rc;
use std::sync::mpsc::{self, Receiver, RecvTimeoutError, Sender};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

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

/// A párbeszéd betűmérete és üzenetének szélessége (PicasaPy `ConfirmDialog`).
const BETUMERET: f32 = 12.0;
const UZENET_SZELES: f32 = 320.0;

/// Az üzenet sorai a PicasaPy tördelése szerint: a felület soronként 17 képpontra rajzolja.
fn tordeles(uzenet: &str) -> Vec<SharedString> {
    uzenet
        .lines()
        .flat_map(|bekezdes| {
            pr_render::szoveg_tordeles::sorokra(bekezdes, BETUMERET, UZENET_SZELES)
        })
        .map(Into::into)
        .collect()
}

/// A sorok tört szélessége: ebből adja a felület a sor képpont alatti eltolását.
fn szelessegek(sorok: &[SharedString]) -> Vec<f32> {
    sorok
        .iter()
        .map(|sor| pr_render::szoveg_tordeles::sor_szelessege(sor, BETUMERET))
        .collect()
}

/// A lista tartalmát a megmaradó modellben cseréli (rajzolás közbeni modellcsere pánikol);
/// új modellt csak az első feltöltéskor ad vissza.
pub(crate) fn feltolt<T: Clone + 'static>(
    mostani: ModelRc<T>,
    sorok: Vec<T>,
) -> Option<ModelRc<T>> {
    match mostani.as_any().downcast_ref::<VecModel<T>>() {
        Some(modell) => {
            modell.set_vec(sorok);
            None
        }
        None => Some(ModelRc::new(VecModel::from(sorok))),
    }
}

/// A rendszerhiba (`ok (os error N)`) szövege a PicasaPy `str(OSError)` alakjában:
/// `[Errno N] ok: 'út'`; más hiba szövege változatlan.
fn rendszerhiba_alakja(hiba: &str, ut: &Path) -> String {
    let cimke = if cfg!(windows) { "WinError" } else { "Errno" };
    let reszek = hiba
        .strip_suffix(')')
        .and_then(|eleje| eleje.rsplit_once(" (os error "))
        .filter(|(_, kod)| kod.parse::<i32>().is_ok());
    match reszek {
        Some((ok, kod)) => format!("[{cimke} {kod}] {ok}: '{}'", ut.display()),
        None => hiba.to_owned(),
    }
}

/// A mentés hibája: a PicasaPy-ban ablakot nyitó hibák ablakban, a többi a hibasávon.
pub(crate) fn mentesi_hiba(app: &AppWindow, faja: MentesHibaFaja, ini: &Path, hiba: &str) {
    let (szam, sorok): (i32, Vec<SharedString>) = match faja {
        MentesHibaFaja::Irasvedett => (1, IRASVEDETT.iter().map(|&sor| sor.into()).collect()),
        MentesHibaFaja::Lemez => {
            let hiba = rendszerhiba_alakja(hiba, ini);
            (2, tordeles(&format!("{LEMEZHIBA}\n{hiba}")))
        }
        MentesHibaFaja::Lanc => (3, tordeles(hiba)),
        MentesHibaFaja::Egyeb => {
            app.global::<HibasavAllapot>()
                .set_szoveg(format!("{}: {hiba}", ini.display()).into());
            return;
        }
    };
    let ablak = app.global::<FigyelmeztetoAllapot>();
    if let Some(modell) = feltolt(ablak.get_szelessegek(), szelessegek(&sorok)) {
        ablak.set_szelessegek(modell);
    }
    if let Some(modell) = feltolt(ablak.get_sorok(), sorok) {
        ablak.set_sorok(modell);
    }
    // az új hiba elölről indul
    ablak.set_fokusz(0);
    ablak.set_kihagy(false);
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
    naplohiba(eredmeny);
}

/// Mint a `naplozas`, egy köteg egy mappájának képeire, egyetlen naplóírással.
pub(crate) fn koteg_naplozasa(gyorstar: &Path, fotok: &[PathBuf]) {
    let ut = gyorstar.join(NAPLO_FAJL);
    naplohiba(naplo_tar::rogzit_sok_lemezrol(&ut, fotok, &most()));
}

fn naplohiba(eredmeny: std::io::Result<()>) {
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

/// Ennyi időnként nézi meg a naplószál, változott-e egy figyelt mappa ini-je (#931).
const FIGYELES: Duration = Duration::from_millis(200);
/// A megváltozott ini-t csak ennyi mozdulatlanság után vizsgáljuk, hogy a másik program félkész
/// írása ne látsszék veszteségnek (PicasaPy `watcher.py`, `debounce_seconds`).
const MOZDULATLAN: Duration = Duration::from_secs(1);
/// A folyamatosan írt ini is legkésőbb ennyi várakozás után sorra kerül (PicasaPy `watcher.py`,
/// `max_debounce_seconds`).
const LEGKESOBB: Duration = Duration::from_secs(30);
/// Lassú (hálózati) meghajtón a figyelés ritkul, de ennél ritkább nem lesz.
const FIGYELES_LASSU: Duration = Duration::from_secs(2);
/// A veszteség észlelése után ennyit várunk a még futó írásra.
const NYUGALOM: Duration = Duration::from_millis(250);
/// A saját írás befejezésére legfeljebb ennyit várunk egy ütemben.
const NYUGALMI_KORLAT: Duration = Duration::from_millis(100);
/// A felület ennyi időnként veszi át a naplószál válaszát.
const FELULETI_UTEM: Duration = Duration::from_millis(200);

/// A következő nézésig hátralévő idő: a nézés idejének hússzorosa, a két határ között.
fn figyeles_uteme(nezes: Duration) -> Duration {
    nezes.saturating_mul(20).clamp(FIGYELES, FIGYELES_LASSU)
}

/// Egy fájl állapota (módosítási idő, méret); hiányzó fájlnál `None`.
type Belyeg = Option<(SystemTime, u64)>;

fn belyeg(ut: &Path) -> Belyeg {
    let adat = std::fs::metadata(ut).ok()?;
    Some((adat.modified().ok()?, adat.len()))
}

/// A mappa figyelt ini-jének állapota; a régi mappában a `Picasa.ini` a figyelt fájl.
fn ini_belyeg(mappa: &Path) -> Belyeg {
    pr_ini::iras::forras_utvonal(&mappa.join(".picasa.ini")).and_then(|ut| belyeg(&ut))
}

/// A napló háttérszála: a nézet mappáit kérésre és az ini változásakor is megvizsgálja.
struct NaploSzal {
    ut: PathBuf,
    ki: Sender<Valasz>,
    /// A már jelzett veszteségek: ugyanarra nem szólunk újra.
    jelzett: HashSet<(PathBuf, String)>,
    /// A nézet (a rács látszó) képei a legutóbbi vizsgálatból.
    kepek: HashSet<PathBuf>,
    /// A nézet mappái: ezek ini-jét figyeljük.
    nezet: HashSet<PathBuf>,
    /// A naplózott mappák a naplófájl adott állapotában.
    naplozott: (Belyeg, HashSet<PathBuf>),
    /// Mappánként a legutóbb látott (és mióta változatlan), illetve a már megvizsgált ini állapota.
    latott: HashMap<PathBuf, (Belyeg, Instant)>,
    vizsgalt: HashMap<PathBuf, Belyeg>,
    /// Mióta vár vizsgálatra a mappa megváltozott ini-je.
    var_ota: HashMap<PathBuf, Instant>,
    /// Saját írás miatt elhalasztott vizsgálat mappái: a korlát lejárta után sem szólunk
    /// hamisan, a következő ütemben újra nézzük (#931).
    fuggoben: HashSet<PathBuf>,
}

impl NaploSzal {
    fn uj(ut: PathBuf, ki: Sender<Valasz>) -> Self {
        Self {
            ut,
            ki,
            jelzett: HashSet::new(),
            kepek: HashSet::new(),
            nezet: HashSet::new(),
            naplozott: (None, HashSet::new()),
            latott: HashMap::new(),
            vizsgalt: HashMap::new(),
            var_ota: HashMap::new(),
            fuggoben: HashSet::new(),
        }
    }

    fn uj_vesztesegek(&self, mappak: &HashSet<PathBuf>) -> Vec<Bejegyzes> {
        naplo_tar::elveszettek(&self.ut, mappak)
            .into_iter()
            .filter(|b| self.kepek.contains(&b.foto))
            .filter(|b| !self.jelzett.contains(&(b.foto.clone(), b.lanc.clone())))
            .collect()
    }

    fn vizsgal(&mut self, mappak: &HashSet<PathBuf>) {
        if self.uj_vesztesegek(mappak).is_empty() {
            self.fuggoben.retain(|mappa| !mappak.contains(mappa));
            return;
        }
        // Egy szomszédos művelet (átnevezés, áthelyezés) vagy a másik program is lehet az írás
        // közepén; a folyamatban lévő saját mentésnek pedig a naplózása van még hátra. A
        // várakozás korlátos, hogy a jelzés ne késsen (#931).
        std::thread::sleep(NYUGALOM);
        let Some(talalt) =
            crate::sajat_iras::nyugalomban(mappak, NYUGALMI_KORLAT, || self.uj_vesztesegek(mappak))
        else {
            // a saját írás még fut: a következő ütemben újra nézzük
            self.fuggoben.extend(mappak.iter().cloned());
            return;
        };
        self.fuggoben.retain(|mappa| !mappak.contains(mappa));
        self.jelzett
            .extend(talalt.iter().map(|b| (b.foto.clone(), b.lanc.clone())));
        if !talalt.is_empty() && self.ki.send(Valasz::Elveszett(talalt)).is_err() {
            naplo("a felülírás jelzése nem küldhető el");
        }
    }

    /// Azok a naplózott mappák, amelyeknek az ini-je megváltozott, és a `most` időpontban már
    /// `MOZDULATLAN` ideje nem módosult (a félig kész írást nem vizsgáljuk), vagy `LEGKESOBB`
    /// ideje vár.
    fn valtozott_mappak(&mut self, most: Instant) -> HashSet<PathBuf> {
        let naplo_belyeg = belyeg(&self.ut);
        if self.naplozott.0 != naplo_belyeg {
            self.naplozott = (naplo_belyeg, naplo_tar::naplozott_mappak(&self.ut));
        }
        let mut valtozott = HashSet::new();
        for mappa in self.naplozott.1.intersection(&self.nezet) {
            let mostani = ini_belyeg(mappa);
            // az elhalasztott mappa is csak mozdulatlanul kerül újra sorra
            if self.vizsgalt.get(mappa) == Some(&mostani) && !self.fuggoben.contains(mappa) {
                self.var_ota.remove(mappa);
                continue;
            }
            let ota = *self.var_ota.entry(mappa.clone()).or_insert(most);
            let mozdulatlan = match self.latott.get(mappa) {
                Some((ismert, mikor)) if *ismert == mostani => *mikor,
                _ => {
                    self.latott.insert(mappa.clone(), (mostani, most));
                    most
                }
            };
            if most.saturating_duration_since(mozdulatlan) >= MOZDULATLAN
                || most.saturating_duration_since(ota) >= LEGKESOBB
            {
                self.var_ota.remove(mappa);
                self.vizsgalt.insert(mappa.clone(), mostani);
                valtozott.insert(mappa.clone());
            }
        }
        valtozott
    }

    /// Nézetváltáskor csak a már mozdulatlan ini mappáit vizsgálja azonnal; a frissen írtat és
    /// a hiányzót a figyelés várja ki, hogy a másik program félkész írása ne nyisson ablakot.
    fn uj_nezet(&mut self, kepek: HashSet<PathBuf>, most: SystemTime) {
        let mappak = kepek.iter().filter_map(|kep| kep.parent());
        self.nezet = mappak.map(Path::to_path_buf).collect();
        self.kepek = kepek;
        self.var_ota.retain(|mappa, _| self.nezet.contains(mappa));
        let regi = |mappa: &PathBuf| {
            ini_belyeg(mappa).is_some_and(|(irva, _)| {
                most.duration_since(irva)
                    .is_ok_and(|kora| kora >= MOZDULATLAN)
            })
        };
        let (mozdulatlan, irt): (HashSet<_>, HashSet<_>) =
            self.nezet.iter().cloned().partition(regi);
        self.vizsgalt.retain(|mappa, _| !irt.contains(mappa));
        self.vizsgal(&mozdulatlan);
    }

    fn visszaallit(&mut self, bejegyzesek: Vec<Bejegyzes>) {
        let mut kesz = Vec::new();
        for b in bejegyzesek {
            // a gombnyomáskor a napló friss állapota számít (PicasaPy `restoreOverwrittenEdit`)
            let Some(friss) = naplo_tar::bejegyzes(&self.ut, &b.foto) else {
                continue;
            };
            match naplo_tar::visszaallit(&friss) {
                Ok(()) => {
                    self.jelzett.remove(&(b.foto.clone(), b.lanc));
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
        // határidő, nem csend: a sűrűn érkező kérések sem halaszthatják el a figyelést
        let mut kovetkezo = Instant::now() + FIGYELES;
        loop {
            match be.recv_timeout(kovetkezo.saturating_duration_since(Instant::now())) {
                Ok(Keres::Vizsgalat(kepek)) => self.uj_nezet(kepek, SystemTime::now()),
                Ok(Keres::Visszaallitas(lista)) => self.visszaallit(lista),
                Err(RecvTimeoutError::Timeout) => {}
                Err(RecvTimeoutError::Disconnected) => break,
            }
            let kezdes = Instant::now();
            if kezdes < kovetkezo {
                continue;
            }
            let mappak = self.valtozott_mappak(kezdes);
            let utem = figyeles_uteme(kezdes.elapsed());
            if !mappak.is_empty() {
                self.vizsgal(&mappak);
            }
            kovetkezo = Instant::now() + utem;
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
        if app.get_masik_parbeszed_nyitva() {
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
        ablak.set_fokusz(0);
        ablak.set_billentyus(false);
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
        // a nézet a rács látszó képei (PicasaPy `_show`): a kiszűrt és a rejtett kép nem
        let kepek = (0..allapot.lathato_db())
            .filter_map(|hely| allapot.foto_a_helyen(hely))
            .filter_map(|id| allapot.fotok.get(id))
            .map(|foto| foto.ut.clone())
            .collect();
        if self.keres.send(Keres::Vizsgalat(kepek)).is_err() {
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
    idozito.start(slint::TimerMode::Repeated, FELULETI_UTEM, move || {
        if let Some(app) = gyenge.upgrade() {
            figyelo.utem(&app);
        }
    });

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
