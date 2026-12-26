//! A Poszter készítése felülete (#929): nyitás rácsból és nézőből, a papír
//! mérete megjegyzése, haladás és hiba, siker után az utolsó lap megnyitása.
//! A felület szála nem nyúl a lemezhez, a vágás háttérszálon fut.
use crate::beallitas_tar;
use crate::felulet::Kezelo;
use crate::mappalista_nezet::TaroltErtek;
use crate::poszter::{self, NAGYITASOK};
use crate::racsmodell::Allapot;
use crate::{AppWindow, PoszterAllapot};
use slint::ComponentHandle;
use std::cell::RefCell;
use std::path::PathBuf;
use std::rc::Rc;
use std::sync::mpsc::{self, Receiver, TryRecvError};
use std::time::{Duration, Instant};
/// A papír mérete tárolt kulcsa, a PicasaPy `paper` beállítása.
const KULCS_PAPIR: &str = "paper";
/// Ennyi ideig várunk az utolsó lap rácsba kerülésére (PicasaPy 20 másodperc).
const NYITAS_VARAKOZAS: Duration = Duration::from_secs(20);
/// A terület papír méretei: metrikus területen 10x15 és 20x25,
/// egyébként 4x6 és 8.5x11, ahogy a PicasaPy választ.
fn papir_keszlet(meres: &str) -> [&'static str; 2] {
    let huvelykes = ["en_US", "en-US", "en_LR", "my_MM"];
    if huvelykes.iter().any(|elotag| meres.starts_with(elotag)) {
        ["4x6", "8.5x11"]
    } else {
        ["10x15", "20x25"]
    }
}
enum Uzenet {
    Halad(usize, usize),
    Kesz(Result<Vec<PathBuf>, String>),
    Papir(Option<String>),
}
#[derive(Default)]
struct Munkamenet {
    forras: Option<PathBuf>,
    be: Option<Receiver<Uzenet>>,
    /// A megnyitandó utolsó lap, minden lap neve és a várakozás határideje.
    nyitas: Option<(PathBuf, String, Instant)>,
    /// A háttérmunka határideje, ahogy a PicasaPy két percet vár.
    hatarido: Option<Instant>,
}
/// Életben tartja a háttérválaszokat figyelő időzítőt.
pub(crate) struct Orzo {
    _idozito: slint::Timer,
}
fn hiba(app: &AppWindow, uzenet: String) {
    let f = app.global::<PoszterAllapot>();
    f.set_hiba_szoveg(format!("A lapokat nem sikerült létrehozni: {uzenet}").into());
    f.set_lap(2);
    f.set_nyitva(true);
}
/// A párbeszéd és a háttérmunka bekötése a kezelőhöz.
pub(crate) fn bekot_kezelo(app: &AppWindow, kezelo: &Kezelo) -> Orzo {
    let allapot = Rc::clone(&kezelo.allapot);
    let gyorstar = kezelo.gyorstar.clone();
    let iro = kezelo.oldalsav_kezelo.borrow().iro.clone();
    let munkamenet = Rc::new(RefCell::new(Munkamenet::default()));
    let f = app.global::<PoszterAllapot>();
    let gyenge = app.as_weak();
    let (allapot2, munkamenet2, gyorstar2) =
        (allapot.clone(), munkamenet.clone(), gyorstar.clone());
    f.on_nyitas_kerve(move || {
        let Some(app) = gyenge.upgrade() else { return };
        // nézőben a látott kép, rácsban az első kijelölt a forrás
        let forras = if app.get_nezo_nyitva() {
            allapot2.borrow().nezo_celkep_ut()
        } else {
            allapot2.borrow().kijelolt_utak().into_iter().next()
        };
        let Some(forras) = forras else { return };
        // a mértékegység a területi mérés beállítása, nem a felület nyelve
        let meres = ["LC_MEASUREMENT", "LC_ALL", "LANG"]
            .iter()
            .find_map(|kulcs| std::env::var(kulcs).ok().filter(|v| !v.is_empty()))
            .unwrap_or_default();
        let keszlet = papir_keszlet(&meres);
        let f = app.global::<PoszterAllapot>();
        f.set_papir_1(keszlet[0].into());
        f.set_papir_2(keszlet[1].into());
        f.set_nagyitas_index(0);
        f.set_papir_index(0);
        f.set_atfedes(false);
        f.set_lap(0);
        f.set_nyitva(true);
        munkamenet2.borrow_mut().forras = Some(forras);
        // a megjegyzett papír mérete háttérszálról érkezik
        if let Some(gyorstar) = gyorstar2.clone() {
            let (ki, be) = mpsc::channel();
            std::thread::spawn(move || {
                let _ = ki.send(Uzenet::Papir(beallitas_tar::ertek(&gyorstar, KULCS_PAPIR)));
            });
            munkamenet2.borrow_mut().be = Some(be);
        }
    });
    let gyenge = app.as_weak();
    let (munkamenet2, iro2) = (munkamenet.clone(), iro.clone());
    f.on_ok_kerve(move || {
        let Some(app) = gyenge.upgrade() else { return };
        let f = app.global::<PoszterAllapot>();
        if f.get_lap() != 0 {
            return;
        }
        let Some(forras) = munkamenet2.borrow().forras.clone() else {
            return;
        };
        let nagyitas = NAGYITASOK
            .get(usize::try_from(f.get_nagyitas_index()).unwrap_or(0))
            .copied()
            .unwrap_or(200);
        let papir = if f.get_papir_index() == 0 {
            f.get_papir_1().to_string()
        } else {
            f.get_papir_2().to_string()
        };
        let atfedes = f.get_atfedes();
        // a választott papír mérete megmarad a következő alkalomra
        if let Some(iro) = &iro2 {
            iro.ment(vec![(KULCS_PAPIR, TaroltErtek::Szoveg(papir))]);
        }
        f.set_haladas_szoveg("A poszterlapok készítése…".into());
        f.set_arany(0.0);
        f.set_lap(1);
        let (ki, be) = mpsc::channel();
        std::thread::spawn(move || {
            let ki2 = ki.clone();
            let mut haladas = move |kesz, osszes| {
                let _ = ki2.send(Uzenet::Halad(kesz, osszes));
            };
            let eredmeny = poszter::poszter_keszit(&forras, nagyitas, atfedes, &mut haladas);
            let _ = ki.send(Uzenet::Kesz(eredmeny));
        });
        let mut m = munkamenet2.borrow_mut();
        m.be = Some(be);
        m.hatarido = Some(Instant::now() + Duration::from_secs(120));
    });
    let gyenge = app.as_weak();
    f.on_bezaras_kerve(move || {
        let Some(app) = gyenge.upgrade() else { return };
        let f = app.global::<PoszterAllapot>();
        // haladás közben a bezárás nem szakítja meg a háttérmunkát
        if f.get_lap() != 1 {
            f.set_nyitva(false);
            f.set_lap(0);
        }
    });
    let gyenge = app.as_weak();
    let eredmeny_ki = kezelo.eredmeny_ki.clone();
    let idozito = slint::Timer::default();
    idozito.start(
        slint::TimerMode::Repeated,
        Duration::from_millis(50),
        move || {
            let Some(app) = gyenge.upgrade() else { return };
            utem(&app, &allapot, &munkamenet, &eredmeny_ki);
        },
    );
    Orzo { _idozito: idozito }
}
fn utem(
    app: &AppWindow,
    allapot: &Rc<RefCell<Allapot>>,
    munkamenet: &Rc<RefCell<Munkamenet>>,
    eredmeny_ki: &std::sync::mpsc::Sender<crate::munkasok::Eredmeny>,
) {
    // az utolsó lap megnyitása, amint a rácsba került
    let nyitas = munkamenet.borrow().nyitas.clone();
    if let Some((ut, nevek, hatarido)) = nyitas {
        let id = allapot.borrow().foto_id_ut(&ut);
        if let Some(id) = id {
            munkamenet.borrow_mut().nyitas = None;
            crate::felulet::racs_felulet::kep_megnyitasa(app, allapot, id, eredmeny_ki);
        } else if Instant::now() >= hatarido {
            munkamenet.borrow_mut().nyitas = None;
            // a lap nem került a rácsba: a kész lapok neve a hibasávban
            app.global::<crate::HibasavAllapot>()
                .set_szoveg(format!("A lapok elkészültek: {nevek}").into());
        }
    }
    if munkamenet
        .borrow()
        .hatarido
        .is_some_and(|h| Instant::now() >= h)
    {
        // a késő válasz eldobódik, a szál eredménye már nem számít
        let mut m = munkamenet.borrow_mut();
        (m.hatarido, m.be) = (None, None);
        drop(m);
        hiba(app, "a munka két perc alatt nem készült el".to_owned());
        return;
    }
    let be = munkamenet.borrow_mut().be.take();
    let Some(be) = be else { return };
    let mut folytat = true;
    loop {
        match be.try_recv() {
            Ok(Uzenet::Papir(ertek)) => {
                let f = app.global::<PoszterAllapot>();
                if f.get_lap() == 0 {
                    if let Some(ertek) = ertek {
                        if ertek == f.get_papir_2().as_str() {
                            f.set_papir_index(1);
                        } else if ertek == f.get_papir_1().as_str() {
                            f.set_papir_index(0);
                        }
                    }
                }
            }
            Ok(Uzenet::Halad(kesz, osszes)) => {
                let f = app.global::<PoszterAllapot>();
                f.set_haladas_szoveg(format!("{kesz} / {osszes} poszterlap elkészült").into());
                f.set_arany(kesz as f32 / osszes.max(1) as f32);
            }
            Ok(Uzenet::Kesz(Ok(utak))) => {
                let f = app.global::<PoszterAllapot>();
                f.set_nyitva(false);
                f.set_lap(0);
                if let Some(utolso) = utak.last() {
                    let nevek: Vec<_> = utak.iter().map(|ut| ut.display().to_string()).collect();
                    let nevek = nevek.join(", ");
                    munkamenet.borrow_mut().nyitas =
                        Some((utolso.clone(), nevek, Instant::now() + NYITAS_VARAKOZAS));
                }
                munkamenet.borrow_mut().hatarido = None;
                folytat = false;
                break;
            }
            Ok(Uzenet::Kesz(Err(uzenet))) => {
                munkamenet.borrow_mut().hatarido = None;
                hiba(app, uzenet);
                folytat = false;
                break;
            }
            Err(TryRecvError::Empty) => break,
            Err(TryRecvError::Disconnected) => {
                folytat = false;
                break;
            }
        }
    }
    if folytat {
        munkamenet.borrow_mut().be = Some(be);
    }
}
#[cfg(test)]
#[path = "poszter_felulet_tesztek.rs"]
mod tesztek;
