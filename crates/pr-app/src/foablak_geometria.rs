//! A főablak méretének, nagyra nyitott állapotának és helyének mentése (#1014).
//!
//! A PicasaPy (`window_geometry.py`) záráskor a beállításokba írja a geometriát,
//! induláskor pedig visszaállítja. Nagyra nyitott vagy teljes képernyős zárásnál csak
//! a jelző íródik, a korábbi normál geometria megmarad.
//!
//! A hely nem áll vissza, csak a méret és a nagyra nyitott állapot. A PicasaPy a
//! mentett helyet a virtuális asztalhoz igazítja, a monitorok helye és mérete viszont
//! a meglévő függőségekkel nem érhető el: a winit ablakot és monitorlistát adó
//! `slint::winit_030` modul az `unstable-winit-030` kapcsoló mögött van, amely a
//! munkaterület `slint` függőségén nincs bekapcsolva, a `slint::Window` pedig nem ad
//! monitorokat. Igazítás nélkül egy lecsatolt kijelzőre mentett hely láthatatlan
//! ablakot adna, ezért a helyet az ablakkezelő adja, a mentett érték a beállításban
//! marad.
//!
//! A beállításfájlt háttérszál olvassa, az eredmény az ablak megjelenése előtt kerül
//! az ablakra.

use std::path::Path;
use std::rc::Rc;
use std::sync::mpsc;
use std::time::Duration;

use slint::{ComponentHandle, LogicalSize};

use crate::beallitas_tar::{self, BeallitasIro, KILEPESI_MENTES_HATARIDO};
use crate::mappalista_nezet::TaroltErtek;
use crate::AppWindow;

const KULCS_X: &str = "window/x";
const KULCS_Y: &str = "window/y";
const KULCS_SZELESSEG: &str = "window/width";
const KULCS_MAGASSAG: &str = "window/height";
const KULCS_MAXIMALIZALT: &str = "window/maximized";
/// Ez alatt a mentett méret hibás adatnak számít, ahogy a PicasaPyban is.
const LEGKISEBB_MERET: i32 = 200;
/// Ennél nagyobb mentett érték kézzel átírt vagy hibás beállítás.
const LEGNAGYOBB_MERET: i32 = 16384;
/// A PicasaPy rácsbeli legkisebb ablakmérete (mért, `referencia/picasapy-foablak-1014`);
/// a visszaállított méret sem lehet kisebb.
const LEGKISEBB_ABLAK: (i32, i32) = (1013, 29);
/// Windowson a kis méretre tett ablak helye -32000 körül van (fizikai képpontban).
const LEBONTOTT_HELY: i32 = -30000;
/// Ennyit vár a felület a háttérolvasásra, hogy a méret a megjelenés előtt beálljon.
const OLVASAS_HATARIDO: Duration = Duration::from_millis(500);

/// Az ablak, amelyről a geometria származik, és amelyre visszaáll. Élesben a Slint
/// ablaka; a próbák hamisítottat adnak, mert a próbaablak helyet nem tárol.
pub(crate) trait Ablakfelulet {
    /// A hely fizikai képpontban; (0, 0), ha az ablakkezelő nem adja meg (Wayland).
    fn fizikai_hely(&self) -> (i32, i32);
    /// A fizikai és a logikai képpont aránya.
    fn aranyszam(&self) -> f32;
    /// A méret logikai képpontban.
    fn meret(&self) -> (i32, i32);
    /// Nagyra nyitott vagy teljes képernyős.
    fn nagyra_nyitott(&self) -> bool;
    fn minimalizalt(&self) -> bool;
    fn meretez(&self, szelesseg: i32, magassag: i32);
    fn nagyra_nyit(&self);
}

impl Ablakfelulet for slint::Window {
    fn fizikai_hely(&self) -> (i32, i32) {
        let hely = self.position();
        (hely.x, hely.y)
    }

    fn aranyszam(&self) -> f32 {
        self.scale_factor()
    }

    fn meret(&self) -> (i32, i32) {
        let meret = self.size().to_logical(self.scale_factor());
        (meret.width.round() as i32, meret.height.round() as i32)
    }

    fn nagyra_nyitott(&self) -> bool {
        self.is_maximized() || self.is_fullscreen()
    }

    fn minimalizalt(&self) -> bool {
        self.is_minimized()
    }

    fn meretez(&self, szelesseg: i32, magassag: i32) {
        self.set_size(LogicalSize::new(szelesseg as f32, magassag as f32));
    }

    fn nagyra_nyit(&self) {
        self.set_maximized(true);
    }
}

/// A visszaállítandó állapot: a méret és a nagyra nyitott jelző egymástól függetlenül
/// áll vissza, ahogy a PicasaPyban is.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct Mentett {
    meret: Option<(i32, i32)>,
    maximalizalt: bool,
}

fn ertelmes_meret((szelesseg, magassag): (i32, i32)) -> bool {
    let tartomany = LEGKISEBB_MERET..=LEGNAGYOBB_MERET;
    tartomany.contains(&szelesseg) && tartomany.contains(&magassag)
}

fn ertelmez(
    szelesseg: Option<&str>,
    magassag: Option<&str>,
    maximalizalt: Option<&str>,
) -> Mentett {
    let szam = |ertek: Option<&str>| ertek.and_then(|ertek| ertek.parse::<i32>().ok());
    Mentett {
        meret: szam(szelesseg)
            .zip(szam(magassag))
            .filter(|meret| ertelmes_meret(*meret)),
        maximalizalt: maximalizalt == Some("true"),
    }
}

/// A beállításfájl olvasása. Csak háttérszálon futhat.
fn olvas(gyorstar: &Path) -> Mentett {
    let ertek = |kulcs| beallitas_tar::ertek(gyorstar, kulcs);
    ertelmez(
        ertek(KULCS_SZELESSEG).as_deref(),
        ertek(KULCS_MAGASSAG).as_deref(),
        ertek(KULCS_MAXIMALIZALT).as_deref(),
    )
}

fn alkalmaz(ablak: &impl Ablakfelulet, mentett: Mentett) {
    if let Some((szelesseg, magassag)) = mentett.meret {
        ablak.meretez(
            szelesseg.max(LEGKISEBB_ABLAK.0),
            magassag.max(LEGKISEBB_ABLAK.1),
        );
    }
    if mentett.maximalizalt {
        ablak.nagyra_nyit();
    }
}

/// A háttérben folyó beolvasás eredménye.
pub(crate) struct Olvasas(mpsc::Receiver<Mentett>);

/// Háttérszálon elkezdi a mentett állapot beolvasását.
pub(crate) fn olvasas_indit(gyorstar: &Path) -> Olvasas {
    let (ki, be) = mpsc::channel();
    let gyorstar = gyorstar.to_path_buf();
    std::thread::spawn(move || {
        let _ = ki.send(olvas(&gyorstar));
    });
    Olvasas(be)
}

/// Az ablak megjelenése előtt visszaállítja a mentett méretet és nagyra nyitott
/// állapotot. Ha az olvasás a határidőig nem ér véget (lassú meghajtó), az eredmény
/// később, időzítőből áll be; az időzítőt a hívó tartja életben.
pub(crate) fn visszaallit(app: &AppWindow, olvasas: Olvasas) -> Option<Rc<slint::Timer>> {
    let be = olvasas.0;
    match be.recv_timeout(OLVASAS_HATARIDO) {
        Ok(mentett) => {
            alkalmaz(app.window(), mentett);
            return None;
        }
        Err(mpsc::RecvTimeoutError::Disconnected) => return None,
        Err(mpsc::RecvTimeoutError::Timeout) => {}
    }
    let gyenge = app.as_weak();
    let idozito = Rc::new(slint::Timer::default());
    let sajat = Rc::downgrade(&idozito);
    idozito.start(
        slint::TimerMode::Repeated,
        Duration::from_millis(10),
        move || {
            let eredmeny = be.try_recv();
            if matches!(eredmeny, Err(mpsc::TryRecvError::Empty)) {
                return;
            }
            if let Some(idozito) = sajat.upgrade() {
                idozito.stop();
            }
            if let (Ok(mentett), Some(app)) = (eredmeny, gyenge.upgrade()) {
                alkalmaz(app.window(), mentett);
            }
        },
    );
    Some(idozito)
}

/// A mentendő hely logikai képpontban; `None`, ha nem ismert, ekkor a korábban
/// mentett hely marad. A (0, 0) az ismeretlen hely jele a Slintnél.
fn ismert_hely(ablak: &impl Ablakfelulet) -> Option<(i32, i32)> {
    let (x, y) = ablak.fizikai_hely();
    if ablak.minimalizalt() || (x, y) == (0, 0) || x <= LEBONTOTT_HELY || y <= LEBONTOTT_HELY {
        return None;
    }
    let logikai = |ertek: i32| (ertek as f32 / ablak.aranyszam()).round() as i32;
    Some((logikai(x), logikai(y)))
}

fn mentendo(ablak: &impl Ablakfelulet) -> Vec<(&'static str, TaroltErtek)> {
    let maximalizalt = ablak.nagyra_nyitott();
    let jelzo = (KULCS_MAXIMALIZALT, TaroltErtek::Logikai(maximalizalt));
    if maximalizalt {
        return vec![jelzo];
    }
    let szam = |kulcs, ertek: i32| (kulcs, TaroltErtek::Szoveg(ertek.to_string()));
    let meret = Some(ablak.meret())
        .filter(|meret| ertelmes_meret(*meret))
        .map(|(szelesseg, magassag)| {
            [
                szam(KULCS_SZELESSEG, szelesseg),
                szam(KULCS_MAGASSAG, magassag),
            ]
        });
    let hely = ismert_hely(ablak).map(|(x, y)| [szam(KULCS_X, x), szam(KULCS_Y, y)]);
    std::iter::once(jelzo)
        .chain(meret.into_iter().flatten())
        .chain(hely.into_iter().flatten())
        .collect()
}

/// Kilépéskor a beállításíró háttérszálán menti a geometriát, és megvárja az írást.
pub(crate) fn ment(ablak: &impl Ablakfelulet, iro: Option<&BeallitasIro>) {
    let Some(iro) = iro else {
        return;
    };
    iro.ment(mentendo(ablak));
    let _ = iro.varj_kilepeskor(KILEPESI_MENTES_HATARIDO);
}

#[cfg(test)]
#[path = "foablak_geometria_tesztek.rs"]
mod tesztek;
