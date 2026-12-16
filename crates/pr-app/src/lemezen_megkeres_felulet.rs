//! A lemezen keresés bekötése: a menüpontok és a Ctrl+Enter célpontjai, a fájlkezelő
//! indítása háttérszálon, és a hiba a Társítás hibaablakában.

use crate::lemezen_megkeres::{
    futtat, mappankent_az_elso, Argumentumok, Celpont, Indito, Parancssor, Platform, Varakozas,
};
use crate::megnyitas_ezzel::HIBAABLAK_CIM;
use crate::racsmodell::Allapot;
use crate::{AppWindow, HelyiMenuAllapot, MenuAllapot, TarsitasAllapot};
use slint::{ComponentHandle, Model, SharedString, Timer, TimerMode};
use std::cell::RefCell;
use std::ffi::OsStr;
use std::io;
use std::path::PathBuf;
use std::process::{Command, ExitStatus, Stdio};
use std::rc::Rc;
use std::sync::{mpsc, Arc};
use std::time::Duration;

/// Milyen sűrűn nézzük meg, jött-e hiba a háttérszálról.
const UTEM: Duration = Duration::from_millis(30);

/// Amire a menüpont vagy a billentyű vonatkozik.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Cel {
    /// A kijelölt képek (a nézőben a mutatott kép).
    Kepek,
    /// Ugyanaz a kép helyi menüjéből: kijelölés híján a jobb kattintott kép.
    HelyiKepek,
    /// A megnyitott mappa.
    Mappa,
    /// A jobb kattintott mappa.
    HelyiMappa,
}

impl Cel {
    const MIND: [Self; 4] = [Self::Kepek, Self::HelyiKepek, Self::Mappa, Self::HelyiMappa];

    /// A `MenuAllapot.lemezen-kerve` visszahívás paramétere.
    pub fn azonosito(self) -> &'static str {
        match self {
            Self::Kepek => "kepek",
            Self::HelyiKepek => "helyi-kepek",
            Self::Mappa => "mappa",
            Self::HelyiMappa => "helyi-mappa",
        }
    }
}

/// A rendszer fájlkezelőjét elindító indító.
struct ValodiIndito;

impl Indito for ValodiIndito {
    fn indit(&self, parancs: &Parancssor) -> io::Result<Varakozas> {
        let mut folyamat = Command::new(parancs.program);
        match &parancs.argumentumok {
            Argumentumok::Nyers(sor) => nyersen(&mut folyamat, sor),
            Argumentumok::Lista(lista) => {
                folyamat.args(lista);
            }
        }
        let mut gyerek = folyamat
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .spawn()?;
        Ok(Box::new(move || gyerek.wait().map(kilepesi_kod)))
    }
}

/// Idézés nélkül adja át a sort: a szabványos idézéssel az Intéző rossz mappát nyit.
#[cfg(windows)]
fn nyersen(folyamat: &mut Command, sor: &OsStr) {
    use std::os::windows::process::CommandExt;
    folyamat.raw_arg(sor);
}

#[cfg(not(windows))]
fn nyersen(folyamat: &mut Command, sor: &OsStr) {
    folyamat.arg(sor);
}

/// Jelzéssel megölt folyamatnál a jelzés ellentettje, mint a PicasaPy-ban.
#[cfg(unix)]
fn kilepesi_kod(allapot: ExitStatus) -> i32 {
    use std::os::unix::process::ExitStatusExt;
    allapot
        .code()
        .or_else(|| allapot.signal().map(|jelzes| -jelzes))
        .unwrap_or(-1)
}

#[cfg(not(unix))]
fn kilepesi_kod(allapot: ExitStatus) -> i32 {
    allapot.code().unwrap_or(-1)
}

/// A bekötés élettartamát tartó érték: a hibákat átvevő időzítő.
pub struct Orzo {
    _idozito: Timer,
}

pub fn bekot(app: &AppWindow, allapot: &Rc<RefCell<Allapot>>) -> Orzo {
    bekot_inditoval(app, allapot, Platform::futo(), Arc::new(ValodiIndito))
}

pub fn bekot_inditoval(
    app: &AppWindow,
    allapot: &Rc<RefCell<Allapot>>,
    platform: Platform,
    indito: Arc<dyn Indito>,
) -> Orzo {
    let (hiba_ki, hiba_be) = mpsc::channel::<String>();
    let gyenge = app.as_weak();
    let allapot = Rc::clone(allapot);
    app.global::<MenuAllapot>()
        .on_lemezen_kerve(move |azonosito| {
            let Some(app) = gyenge.upgrade() else { return };
            let Some(cel) = Cel::MIND
                .into_iter()
                .find(|cel| cel.azonosito() == azonosito.as_str())
            else {
                return;
            };
            let celok = celpontok(&app, &allapot, cel);
            if celok.is_empty() {
                return;
            }
            let indito = Arc::clone(&indito);
            let hiba_ki = hiba_ki.clone();
            let szal = std::thread::Builder::new()
                .name("lemezen-megkeres".to_string())
                .spawn(move || {
                    futtat(platform, &celok, indito.as_ref(), &|uzenet| {
                        // bezárt programnál nincs, akinek jelenteni
                        drop(hiba_ki.send(uzenet));
                    });
                });
            if let Err(hiba) = szal {
                mutasd_a_hibat(&app, &hiba.to_string());
            }
        });

    // az ablak gombja; az éles programban a Társítás ugyanezt köti be
    let gyenge = app.as_weak();
    app.global::<TarsitasAllapot>().on_hiba_bezar(move || {
        if let Some(app) = gyenge.upgrade() {
            app.global::<TarsitasAllapot>()
                .set_hiba(SharedString::default());
        }
    });

    let gyenge = app.as_weak();
    let idozito = Timer::default();
    idozito.start(TimerMode::Repeated, UTEM, move || {
        let Some(app) = gyenge.upgrade() else { return };
        while let Ok(uzenet) = hiba_be.try_recv() {
            mutasd_a_hibat(&app, &uzenet);
        }
    });
    Orzo { _idozito: idozito }
}

fn mutasd_a_hibat(app: &AppWindow, uzenet: &str) {
    let ablak = app.global::<TarsitasAllapot>();
    ablak.set_hiba_cim(HIBAABLAK_CIM.magyar.into());
    ablak.set_hiba(uzenet.into());
}

fn celpontok(app: &AppWindow, allapot: &Rc<RefCell<Allapot>>, cel: Cel) -> Vec<Celpont> {
    let Ok(allapot) = allapot.try_borrow() else {
        return Vec::new();
    };
    let mappa = match cel {
        Cel::Kepek => return kepek(app, &allapot, None),
        Cel::HelyiKepek => {
            let kattintott = app.global::<HelyiMenuAllapot>().get_kattintott();
            return kepek(app, &allapot, usize::try_from(kattintott).ok());
        }
        Cel::Mappa => megnyitott_mappa(app).or_else(|| allapot.mappa_ut(0)),
        Cel::HelyiMappa => Some(app.global::<HelyiMenuAllapot>().get_mappa_ut())
            .filter(|ut| !ut.is_empty())
            .map(|ut| PathBuf::from(ut.as_str())),
    };
    mappa.into_iter().map(Celpont::Mappa).collect()
}

/// A nézőben a mutatott kép, különben a kijelöltek; mappánként az első.
fn kepek(app: &AppWindow, allapot: &Allapot, kattintott: Option<usize>) -> Vec<Celpont> {
    let ut = |id: usize| allapot.fotok.get(id).map(|foto| foto.ut.clone());
    let mut utak: Vec<PathBuf> = if app.get_nezo_nyitva() {
        allapot.nezett.and_then(ut).into_iter().collect()
    } else {
        allapot.kijelolt_utak()
    };
    if utak.is_empty() {
        utak.extend(kattintott.and_then(ut));
    }
    mappankent_az_elso(&utak)
        .into_iter()
        .map(Celpont::Kep)
        .collect()
}

/// Az oldalsáv aktív mappasora.
fn megnyitott_mappa(app: &AppWindow) -> Option<PathBuf> {
    let sor = usize::try_from(app.get_aktiv_mappa()).ok()?;
    app.get_mappak()
        .row_data(sor)
        .filter(|elem| elem.fajta == "folder")
        .map(|elem| PathBuf::from(elem.ut.as_str()))
}
