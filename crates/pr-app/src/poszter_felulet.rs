//! A Poszter készítése felülete (#929): a párbeszéd nyitása, a papírméret
//! megjegyzése, a háttérmunka a PicasaPy kétperces korlátjával, siker után a
//! lapok mappájának újraolvasása és az utolsó lap megnyitása, hiba esetén az
//! eredmény ablaka. Minden indítás saját szálon fut, ahogy a PicasaPy-ban. A
//! felület szála nem nyúl a lemezhez.

use crate::beallitas_tar::{self, BeallitasIro};
use crate::felulet::racs_felulet::{FeluletiEsemeny, Ujraolvasas};
use crate::felulet::Kezelo;
use crate::mappalista_nezet::TaroltErtek;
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
const MEGSZAKADT: &str = "A poszterlapok készítése váratlanul megszakadt.";
/// Bezáráskor a lejárt határidő után ennyit várunk a munkás visszaállítására.
const VISSZAALLITAS: Duration = Duration::from_secs(10);

/// A lapokat készítő függvény; a próbák lassúra cserélik.
pub(crate) type Munkas =
    fn(&Path, u32, bool, &AtomicBool, &mut dyn FnMut(usize, usize)) -> Result<Vec<PathBuf>, String>;

/// A megjegyzett papírméret és a mértékegység szerinti pár beolvasója; a próbák
/// késleltetik.
pub(crate) type PapirOlvaso = fn(Option<PathBuf>) -> Papir;

/// A PicasaPy határidői, a munkás és a papírméret beolvasója.
#[derive(Clone, Copy)]
pub(crate) struct Korlatok {
    /// Ennyi ideig futhat a háttérmunka (PicasaPy két perc).
    pub(crate) munka: Duration,
    /// Ennyit várunk az utolsó lap rácsba kerülésére (PicasaPy 20 másodperc).
    pub(crate) nyitas: Duration,
    pub(crate) munkas: Munkas,
    pub(crate) papir: PapirOlvaso,
}

impl Default for Korlatok {
    fn default() -> Self {
        Self {
            munka: Duration::from_secs(120),
            nyitas: Duration::from_secs(20),
            munkas: poszter::poszter_keszit,
            papir: papir_olvas,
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
pub(crate) type Papir = ([&'static str; 2], Option<String>);

/// A rendszer mértékegysége és a megjegyzett méret, csak háttérszálról.
fn papir_olvas(gyorstar: Option<PathBuf>) -> Papir {
    let tarolt = gyorstar.and_then(|gy| beallitas_tar::ertek(&gy, KULCS_PAPIR));
    (poszter_papir::rendszer(), tarolt)
}

#[derive(Default)]
struct Munkamenet {
    forras: Option<PathBuf>,
    keszlet: [&'static str; 2],
    /// Még meg nem érkezett papírméret-beolvasás.
    papir: Option<Receiver<Papir>>,
    futasok: Vec<Futas>,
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
    felulet_ki: Sender<FeluletiEsemeny>,
    korlatok: Korlatok,
}

/// Életben tartja a háttérválaszokat figyelő időzítőt. Bezáráskor bevárja a
/// még futó összes munkást (a PicasaPy-ban a készítő folyamat túléli a
/// programot), hogy ne maradjon félkész lap; a határidőn túl megállítja.
pub(crate) struct Orzo {
    _idozito: slint::Timer,
    kozos: Rc<Kozos>,
}

#[cfg(test)]
impl Orzo {
    /// Igaz, ha a tárolt papírméret a háttérszálról megérkezett (vagy nem is kérte senki).
    pub(crate) fn papir_megjott(&self) -> bool {
        self.kozos.munkamenet.borrow().papir.is_none()
    }
}

impl Drop for Orzo {
    fn drop(&mut self) {
        let futasok = match self.kozos.munkamenet.try_borrow_mut() {
            Ok(mut m) => std::mem::take(&mut m.futasok),
            Err(_) => return,
        };
        for futas in &futasok {
            let hatra = futas.hatarido.saturating_duration_since(Instant::now());
            if matches!(futas.be.recv_timeout(hatra), Err(RecvTimeoutError::Timeout)) {
                futas.megszakitas.store(true, Ordering::SeqCst);
                // a válasz itt már nem érdekes, csak a visszaállítás vége
                let _ = futas.be.recv_timeout(VISSZAALLITAS);
            }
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
        felulet_ki: kezelo.felulet_ki.clone(),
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
    // a kijelölés sorrendje szerinti első kép, a PicasaPy `photoActionPaths()[0]`
    let elso = k.allapot.borrow().kijelolt_utak_valasztas_szerint();
    let Some(forras) = elso.into_iter().next() else {
        return;
    };
    let keszlet = poszter_papir::gyors();
    papir_feliratok(app, keszlet);
    let f = app.global::<PoszterAllapot>();
    f.set_nagyitas_index(0);
    f.set_papir_index(0);
    f.set_papir_erintve(false);
    f.set_atfedes(false);
    f.set_lista(0);
    f.set_eredmeny_nyitva(false);
    f.set_nyitva(true);
    let (ki, be) = mpsc::channel();
    let (gyorstar, olvaso) = (k.gyorstar.clone(), k.korlatok.papir);
    std::thread::spawn(move || {
        let _ = ki.send(olvaso(gyorstar));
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
    let f = app.global::<PoszterAllapot>();
    // a késve érkező tárolt érték nem írja felül a felhasználó választását
    if f.get_papir_erintve() {
        return;
    }
    let talalat = keszlet
        .iter()
        .position(|meret| Some(*meret) == tarolt.as_deref());
    if let Some(sorszam) = talalat.and_then(|i| i32::try_from(i).ok()) {
        f.set_papir_index(sorszam);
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
    f.invoke_bezar();
    papir_megjegyzes(app, k);
    let megszakitas = Arc::new(AtomicBool::new(false));
    let (ki, be) = mpsc::channel();
    let (jel, munkas) = (Arc::clone(&megszakitas), k.korlatok.munkas);
    std::thread::spawn(move || {
        let _ = ki.send(munkas(&forras, nagyitas, atfedes, &jel, &mut |_, _| {}));
    });
    k.munkamenet.borrow_mut().futasok.push(Futas {
        be,
        megszakitas,
        hatarido: Instant::now() + k.korlatok.munka,
        lejart: false,
    });
    f.set_keszul(true);
}

/// A választott papírméret megmarad a következő alkalomra. Amíg a tárolt érték
/// meg nem érkezett, és a felhasználó sem választott, az alapértéket nem mentjük
/// a helyére.
fn papir_megjegyzes(app: &AppWindow, k: &Kozos) {
    let f = app.global::<PoszterAllapot>();
    let m = k.munkamenet.borrow();
    if m.papir.is_some() && !f.get_papir_erintve() {
        return;
    }
    let papir = m.keszlet[usize::from(f.get_papir_index() == 1)];
    if let Some(iro) = &k.iro {
        iro.ment(vec![(KULCS_PAPIR, TaroltErtek::Szoveg(papir.to_owned()))]);
    }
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

/// Egy futás válasza, illetve `None`, ha még fut.
type Valasz = Option<Result<Vec<PathBuf>, String>>;

/// A lejárt határidőnél megállítást kér, és elveszi a futás válaszát.
fn futas_valasza(futas: &mut Futas) -> (bool, Valasz) {
    let most_jart_le = !futas.lejart && Instant::now() >= futas.hatarido;
    if most_jart_le {
        // a munkás a következő lap előtt megáll, és visszaállítja a mappát
        futas.lejart = true;
        futas.megszakitas.store(true, Ordering::SeqCst);
    }
    let valasz = match futas.be.try_recv() {
        Err(TryRecvError::Empty) => None,
        Err(TryRecvError::Disconnected) => Some(Err(MEGSZAKADT.to_owned())),
        Ok(eredmeny) => Some(eredmeny),
    };
    (most_jart_le, valasz)
}

/// A háttérmunkák válasza, illetve a lejárt határidejük. A futások egymástól
/// függetlenek: mindegyik a saját válaszát és a saját határidejét kapja.
fn futas_utem(app: &AppWindow, k: &Kozos) {
    let futasok = std::mem::take(&mut k.munkamenet.borrow_mut().futasok);
    if futasok.is_empty() {
        return;
    }
    let mut maradok = Vec::with_capacity(futasok.len());
    for mut futas in futasok {
        let (most_jart_le, valasz) = futas_valasza(&mut futas);
        if most_jart_le {
            jelent(app, k, SIKERTELEN, [IDOTULLEPES.to_owned()]);
        }
        match valasz {
            None => maradok.push(futas),
            Some(eredmeny) => futas_vege(app, k, futas.lejart, eredmeny),
        }
    }
    app.global::<PoszterAllapot>()
        .set_keszul(!maradok.is_empty());
    k.munkamenet.borrow_mut().futasok = maradok;
}

fn futas_vege(app: &AppWindow, k: &Kozos, lejart: bool, eredmeny: Result<Vec<PathBuf>, String>) {
    if let Ok(utak) = &eredmeny {
        ujraolvasast_ker(k, utak);
    }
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

/// A lapok mappájának célzott újraolvasása (PicasaPy `noteOutputWritten`): a
/// csak egyszer beolvasott mappát a figyelő magától nem olvasná újra.
fn ujraolvasast_ker(k: &Kozos, utak: &[PathBuf]) {
    if let Some(mappa) = utak.first().and_then(|ut| ut.parent()) {
        // a fogadó a kezelő; ha már nincs, a kérés sem érdekes
        let _ = k.felulet_ki.send(FeluletiEsemeny::MappaUjraolvasas(
            mappa.to_path_buf(),
            Ujraolvasas::Figyelo,
        ));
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
            // a rács megnyitási útja: a szerkesztő, a filmszalag és a képaláírás is vált
            if app.get_nezo_nyitva() {
                crate::nezo_eszkuz::eszkoz_lapozas_elott(app);
            }
            app.invoke_kep_megnyitva(i32::try_from(id).unwrap_or(-1));
            if !app.get_nezo_nyitva() || k.allapot.borrow().nezett != Some(id) {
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
