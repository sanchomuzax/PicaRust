//! A Poszter készítése felülete (#929): a párbeszéd nyitása, a papírméret
//! megjegyzése, a háttérmunka a PicasaPy kétperces korlátjával, siker után az
//! utolsó lap megnyitása, hiba esetén az eredmény ablaka. A felület szála nem
//! nyúl a lemezhez.

use crate::beallitas_tar::{self, BeallitasIro};
use crate::felulet::Kezelo;
use crate::mappalista_nezet::TaroltErtek;
use crate::munkasok::Eredmeny;
use crate::poszter::{self, IDOTULLEPES, NAGYITASOK};
use crate::poszter_papir;
use crate::racsmodell::Allapot;
use crate::{AppWindow, PoszterAllapot};
use slint::{ComponentHandle, ModelRc, SharedString, VecModel};
use std::cell::RefCell;
use std::path::{Path, PathBuf};
use std::rc::Rc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{self, Receiver, RecvTimeoutError, Sender, TryRecvError};
use std::sync::Arc;
use std::time::{Duration, Instant};

/// A papír mérete tárolt kulcsa, a PicasaPy `paper` beállítása.
const KULCS_PAPIR: &str = "paper";
const SIKER: &str = "A poszterlapok elkészültek.";
const SIKERTELEN: &str = "A poszterlapokat nem sikerült létrehozni.";
const FOGLALT: &str = "A poszterlapok készítése még folyamatban van.";
const MEGSZAKADT: &str = "A poszterlapok készítése váratlanul megszakadt.";
/// Bezáráskor a lejárt határidő után ennyit várunk a munkás visszaállítására.
const VISSZAALLITAS: Duration = Duration::from_secs(10);

/// A lapokat készítő függvény; a próbák lassúra cserélik.
pub(crate) type Munkas =
    fn(&Path, u32, bool, &AtomicBool, &mut dyn FnMut(usize, usize)) -> Result<Vec<PathBuf>, String>;

/// A PicasaPy határidői és a munkás.
#[derive(Clone, Copy)]
pub(crate) struct Korlatok {
    /// Ennyi ideig futhat a háttérmunka (PicasaPy két perc).
    pub(crate) munka: Duration,
    /// Ennyit várunk az utolsó lap rácsba kerülésére (PicasaPy 20 másodperc).
    pub(crate) nyitas: Duration,
    pub(crate) munkas: Munkas,
}

impl Default for Korlatok {
    fn default() -> Self {
        Self {
            munka: Duration::from_secs(120),
            nyitas: Duration::from_secs(20),
            munkas: poszter::poszter_keszit,
        }
    }
}

struct Futas {
    be: Receiver<Result<Vec<PathBuf>, String>>,
    megszakitas: Arc<AtomicBool>,
    hatarido: Instant,
    lejart: bool,
}

/// A háttérben kiderített papírpár és a megjegyzett méret.
type Papir = ([&'static str; 2], Option<String>);

#[derive(Default)]
struct Munkamenet {
    forras: Option<PathBuf>,
    keszlet: [&'static str; 2],
    papir: Option<Receiver<Papir>>,
    futas: Option<Futas>,
    /// A megnyitandó lapok és a várakozás határideje.
    nyitas: Option<(Vec<PathBuf>, Instant)>,
}

/// Ami a visszahívásoknak és az időzítőnek közös.
struct Kozos {
    allapot: Rc<RefCell<Allapot>>,
    munkamenet: RefCell<Munkamenet>,
    sorok: Rc<VecModel<SharedString>>,
    gyorstar: Option<PathBuf>,
    iro: Option<Rc<BeallitasIro>>,
    eredmeny_ki: Sender<Eredmeny>,
    korlatok: Korlatok,
}

/// Életben tartja a háttérválaszokat figyelő időzítőt. Bezáráskor bevárja a
/// még futó munkást (a PicasaPy-ban a készítő folyamat túléli a programot),
/// hogy ne maradjon félkész lap; a határidőn túl megállítja.
pub(crate) struct Orzo {
    _idozito: slint::Timer,
    kozos: Rc<Kozos>,
}

impl Drop for Orzo {
    fn drop(&mut self) {
        let futas = match self.kozos.munkamenet.try_borrow_mut() {
            Ok(mut m) => m.futas.take(),
            Err(_) => None,
        };
        let Some(futas) = futas else {
            return;
        };
        let hatra = futas.hatarido.saturating_duration_since(Instant::now());
        if matches!(futas.be.recv_timeout(hatra), Err(RecvTimeoutError::Timeout)) {
            futas.megszakitas.store(true, Ordering::SeqCst);
            // a válasz itt már nem érdekes, csak a visszaállítás vége
            let _ = futas.be.recv_timeout(VISSZAALLITAS);
        }
    }
}

/// A párbeszéd és a háttérmunka bekötése a kezelőhöz.
pub(crate) fn bekot_kezelo(app: &AppWindow, kezelo: &Kezelo) -> Orzo {
    bekot_korlatokkal(app, kezelo, Korlatok::default())
}

pub(crate) fn bekot_korlatokkal(app: &AppWindow, kezelo: &Kezelo, korlatok: Korlatok) -> Orzo {
    let kozos = Rc::new(Kozos {
        allapot: Rc::clone(&kezelo.allapot),
        munkamenet: RefCell::default(),
        sorok: Rc::new(VecModel::default()),
        gyorstar: kezelo.gyorstar.clone(),
        iro: kezelo.oldalsav_kezelo.borrow().iro.clone(),
        eredmeny_ki: kezelo.eredmeny_ki.clone(),
        korlatok,
    });
    let f = app.global::<PoszterAllapot>();
    f.set_eredmeny_sorok(ModelRc::from(Rc::clone(&kozos.sorok)));
    let (gyenge, k) = (app.as_weak(), Rc::clone(&kozos));
    f.on_nyitas_kerve(move || {
        if let Some(app) = gyenge.upgrade() {
            nyitas(&app, &k);
        }
    });
    let (gyenge, k) = (app.as_weak(), Rc::clone(&kozos));
    f.on_ok_kerve(move || {
        if let Some(app) = gyenge.upgrade() {
            inditas(&app, &k);
        }
    });
    let gyenge = app.as_weak();
    let idozito = slint::Timer::default();
    let orzott = Rc::clone(&kozos);
    idozito.start(
        slint::TimerMode::Repeated,
        Duration::from_millis(50),
        move || {
            if let Some(app) = gyenge.upgrade() {
                papir_utem(&app, &kozos);
                futas_utem(&app, &kozos);
                megnyitas_utem(&app, &kozos);
            }
        },
    );
    Orzo {
        _idozito: idozito,
        kozos: orzott,
    }
}

fn papir_feliratok(app: &AppWindow, keszlet: [&str; 2]) {
    let f = app.global::<PoszterAllapot>();
    // a magyar fordítás tizedesvesszőt ír
    f.set_papir_1(keszlet[0].replace('.', ",").into());
    f.set_papir_2(keszlet[1].replace('.', ",").into());
}

fn nyitas(app: &AppWindow, k: &Kozos) {
    // nézőben a menüpont szürke, mint a PicasaPy-ban
    if app.get_nezo_nyitva() {
        return;
    }
    let Some(forras) = k.allapot.borrow().kijelolt_utak().into_iter().next() else {
        return;
    };
    let keszlet = poszter_papir::gyors();
    papir_feliratok(app, keszlet);
    let f = app.global::<PoszterAllapot>();
    f.set_nagyitas_index(0);
    f.set_papir_index(0);
    f.set_atfedes(false);
    f.set_lista(0);
    f.set_eredmeny_nyitva(false);
    f.set_nyitva(true);
    let (ki, be) = mpsc::channel();
    let gyorstar = k.gyorstar.clone();
    std::thread::spawn(move || {
        let tarolt = gyorstar.and_then(|gy| beallitas_tar::ertek(&gy, KULCS_PAPIR));
        let _ = ki.send((poszter_papir::rendszer(), tarolt));
    });
    let mut m = k.munkamenet.borrow_mut();
    m.forras = Some(forras);
    m.keszlet = keszlet;
    m.papir = Some(be);
}

/// A megjegyzett papírméret kiválasztása, amint a háttérszálról megérkezett.
fn papir_utem(app: &AppWindow, k: &Kozos) {
    let valasz = k
        .munkamenet
        .borrow()
        .papir
        .as_ref()
        .and_then(|be| be.try_recv().ok());
    let Some((keszlet, tarolt)) = valasz else {
        return;
    };
    let mut m = k.munkamenet.borrow_mut();
    m.papir = None;
    m.keszlet = keszlet;
    drop(m);
    papir_feliratok(app, keszlet);
    let talalat = keszlet
        .iter()
        .position(|meret| Some(*meret) == tarolt.as_deref());
    if let Some(sorszam) = talalat.and_then(|i| i32::try_from(i).ok()) {
        app.global::<PoszterAllapot>().set_papir_index(sorszam);
    }
}

fn inditas(app: &AppWindow, k: &Kozos) {
    let f = app.global::<PoszterAllapot>();
    if !f.get_nyitva() {
        return;
    }
    let Some(forras) = k.munkamenet.borrow_mut().forras.take() else {
        return;
    };
    let nagyitas = usize::try_from(f.get_nagyitas_index())
        .ok()
        .and_then(|i| NAGYITASOK.get(i).copied())
        .unwrap_or(NAGYITASOK[0]);
    let atfedes = f.get_atfedes();
    let papir = k.munkamenet.borrow().keszlet[usize::from(f.get_papir_index() == 1)];
    f.invoke_bezar();
    // a választott papírméret megmarad a következő alkalomra
    if let Some(iro) = &k.iro {
        iro.ment(vec![(KULCS_PAPIR, TaroltErtek::Szoveg(papir.to_owned()))]);
    }
    if k.munkamenet.borrow().futas.is_some() {
        jelent(app, k, SIKERTELEN, [FOGLALT.to_owned()]);
        return;
    }
    let megszakitas = Arc::new(AtomicBool::new(false));
    let (ki, be) = mpsc::channel();
    let (jel, munkas) = (Arc::clone(&megszakitas), k.korlatok.munkas);
    std::thread::spawn(move || {
        let _ = ki.send(munkas(&forras, nagyitas, atfedes, &jel, &mut |_, _| {}));
    });
    k.munkamenet.borrow_mut().futas = Some(Futas {
        be,
        megszakitas,
        hatarido: Instant::now() + k.korlatok.munka,
        lejart: false,
    });
    f.set_keszul(true);
}

/// Az eredmény ablaka: a PicasaPy `CreateResultDialog` üzenete soronként.
fn jelent(app: &AppWindow, k: &Kozos, fej: &str, reszletek: impl IntoIterator<Item = String>) {
    let mut sorok = vec![SharedString::from(fej)];
    for reszlet in reszletek {
        sorok.extend(reszlet.lines().map(SharedString::from));
    }
    k.sorok.set_vec(sorok);
    app.global::<PoszterAllapot>().set_eredmeny_nyitva(true);
}

fn jelent_siker(app: &AppWindow, k: &Kozos, utak: &[PathBuf]) {
    let nevek = utak.iter().map(|ut| ut.display().to_string());
    jelent(app, k, SIKER, nevek);
}

/// A háttérmunka válasza, illetve a lejárt határidő.
fn futas_utem(app: &AppWindow, k: &Kozos) {
    let mut m = k.munkamenet.borrow_mut();
    let Some(futas) = m.futas.as_mut() else {
        return;
    };
    let most_jart_le = !futas.lejart && Instant::now() >= futas.hatarido;
    if most_jart_le {
        // a munkás a következő lap előtt megáll, és visszaállítja a mappát
        futas.lejart = true;
        futas.megszakitas.store(true, Ordering::SeqCst);
    }
    let valasz = futas.be.try_recv();
    let lejart = futas.lejart;
    // amíg a munkás fut, a futás megmarad, és új nem indulhat
    if !matches!(valasz, Err(TryRecvError::Empty)) {
        m.futas = None;
    }
    drop(m);
    if most_jart_le {
        jelent(app, k, SIKERTELEN, [IDOTULLEPES.to_owned()]);
    }
    let eredmeny = match valasz {
        Err(TryRecvError::Empty) => return,
        Err(TryRecvError::Disconnected) => Err(MEGSZAKADT.to_owned()),
        Ok(eredmeny) => eredmeny,
    };
    app.global::<PoszterAllapot>().set_keszul(false);
    match eredmeny {
        // a megállítás után érkezett teljes sorozat is elkészült: megmondjuk
        Ok(utak) if lejart => jelent_siker(app, k, &utak),
        Ok(utak) => {
            let hatarido = Instant::now() + k.korlatok.nyitas;
            k.munkamenet.borrow_mut().nyitas = Some((utak, hatarido));
        }
        // a lejárt idő üzenete már kint van; a visszaállítás hibáit még megmutatjuk
        Err(uzenet) if lejart && uzenet == IDOTULLEPES => {}
        Err(uzenet) => jelent(app, k, SIKERTELEN, [uzenet]),
    }
}

/// Az utolsó lap megnyitása, amint a rácsba került; ha 20 másodperc alatt nem,
/// az eredmény ablaka sorolja fel a lapokat.
fn megnyitas_utem(app: &AppWindow, k: &Kozos) {
    let Some((utak, hatarido)) = k.munkamenet.borrow_mut().nyitas.take() else {
        return;
    };
    let id = utak.last().and_then(|ut| k.allapot.borrow().foto_id_ut(ut));
    match id {
        Some(id) => {
            let nyilt =
                crate::felulet::racs_felulet::kep_megnyitasa(app, &k.allapot, id, &k.eredmeny_ki);
            if !nyilt {
                jelent_siker(app, k, &utak);
            }
        }
        None if Instant::now() >= hatarido => jelent_siker(app, k, &utak),
        None => k.munkamenet.borrow_mut().nyitas = Some((utak, hatarido)),
    }
}

#[cfg(test)]
#[path = "poszter_felulet_tesztek.rs"]
mod tesztek;
