//! A főablak helyének, méretének és nagyra nyitott állapotának mentése (#1014).
//!
//! A PicasaPy (`window_geometry.py`) záráskor a beállításokba írja a geometriát,
//! induláskor pedig visszaállítja. Nagyra nyitott vagy teljes képernyős zárásnál csak
//! a jelző íródik, a korábbi normál geometria megmarad.
//!
//! A mentett méret a virtuális asztal méretére vágódik (de a bejelentett minimum alá
//! nem eshet), a mentett hely pedig a winit által adott monitorok közös virtuális
//! asztalához igazodik, így lecsatolt, bal oldali és felső kijelzőnél is látható
//! helyre kerül az ablak. Ha a kijelzőlista még nem érhető el (például a próbaablakon
//! vagy az eseményhurok előtt), a méret és a nagyra nyitott állapot akkor is visszaáll,
//! a hely és az asztalra vágás pedig az ablak felépülésekor fut le.
//!
//! A beállításfájlt háttérszál olvassa, az eredmény az ablak megjelenése előtt kerül
//! az ablakra.

use std::path::Path;
use std::rc::Rc;
use std::sync::mpsc;
use std::time::Duration;

use slint::winit_030::WinitWindowAccessor;
use slint::{ComponentHandle, LogicalPosition, LogicalSize, WindowPosition};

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
/// Ennyi logikai képpontnyi ablaknak kell az asztalon belül maradnia, hogy a címsor
/// egérrel megfogható legyen (PicasaPy `_VISIBLE_MARGIN`).
const LATHATO_MARGO: i32 = 48;
/// A PicasaPy rácsbeli legkisebb ablakmérete (mért, `referencia/picasapy-foablak-1014`);
/// a visszaállított méret sem lehet kisebb.
const LEGKISEBB_ABLAK: (i32, i32) = (1013, 29);
/// Windowson a kis méretre tett ablak helye -32000 körül van (fizikai képpontban).
const LEBONTOTT_HELY: i32 = -30000;
/// Ennyit vár a felület a háttérolvasásra, hogy a méret a megjelenés előtt beálljon.
const OLVASAS_HATARIDO: Duration = Duration::from_millis(500);
/// Teljes képernyőn (gyorsnéző) ennyi időnként nézzük, kilépett-e már belőle az ablak.
const TELJES_KEPERNYOS_VARAS: Duration = Duration::from_millis(250);
/// Legfeljebb ennyi 10 ms-os lépésben várjuk a winit ablak létrejöttét az eseményhurokban.
const ASZTAL_VARAS_LEPES: u32 = 50;

/// Az ablak, amelyről a geometria származik, és amelyre visszaáll. Élesben a Slint
/// ablaka; a próbák hamisítottat adnak, mert a próbaablak helyet nem tárol.
pub(crate) trait Ablakfelulet {
    /// A hely fizikai képpontban; `None`, ha az ablakkezelő nem adja meg (Wayland).
    fn fizikai_hely(&self) -> Option<(i32, i32)>;
    /// A fizikai és a logikai képpont aránya.
    fn aranyszam(&self) -> f32;
    /// A méret logikai képpontban.
    fn meret(&self) -> (i32, i32);
    /// Az összes kijelzőt befoglaló virtuális asztal logikai képpontban (`x, y, szel, mag`).
    fn virtualis_asztal(&self) -> Option<(i32, i32, i32, i32)>;
    /// Nagyra nyitott vagy teljes képernyős.
    fn nagyra_nyitott(&self) -> bool;
    fn minimalizalt(&self) -> bool;
    fn meretez(&self, szelesseg: i32, magassag: i32);
    fn helyez(&self, x: i32, y: i32);
    fn nagyra_nyit(&self);
}

impl Ablakfelulet for slint::Window {
    fn fizikai_hely(&self) -> Option<(i32, i32)> {
        match self.with_winit_window(|ablak| ablak.outer_position()) {
            Some(Ok(hely)) => Some((hely.x, hely.y)),
            Some(Err(_)) => None,
            // Winit-ablak nélkül (próbaablakon) a (0, 0) nem különböztethető meg az ismeretlentől.
            None => {
                let hely = self.position();
                ((hely.x, hely.y) != (0, 0)).then_some((hely.x, hely.y))
            }
        }
    }

    fn aranyszam(&self) -> f32 {
        self.scale_factor()
    }

    fn meret(&self) -> (i32, i32) {
        let meret = self.size().to_logical(self.scale_factor());
        (meret.width.round() as i32, meret.height.round() as i32)
    }

    fn virtualis_asztal(&self) -> Option<(i32, i32, i32, i32)> {
        self.with_winit_window(|ablak| {
            let monitorok = ablak.available_monitors().map(|monitor| {
                let hely = monitor.position();
                let meret = monitor.size();
                (
                    hely.x,
                    hely.y,
                    meret.width,
                    meret.height,
                    monitor.scale_factor(),
                )
            });
            virtualis_asztal_monitorokbol(monitorok)
        })
        .flatten()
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

    fn helyez(&self, x: i32, y: i32) {
        self.set_position(WindowPosition::Logical(LogicalPosition::new(
            x as f32, y as f32,
        )));
    }

    fn nagyra_nyit(&self) {
        self.set_maximized(true);
    }
}

/// A monitorok fizikai téglalapjaiból és saját nagyításából (`x, y, szel, mag, arany`)
/// kiszámolja a virtuális asztalt logikai képpontban.
fn virtualis_asztal_monitorokbol(
    monitorok: impl IntoIterator<Item = (i32, i32, u32, u32, f64)>,
) -> Option<(i32, i32, i32, i32)> {
    let mut hatarok: Option<(i32, i32, i32, i32)> = None;
    for (x, y, szel, mag, aranyszam) in monitorok {
        let (Ok(szel), Ok(mag)) = (i32::try_from(szel), i32::try_from(mag)) else {
            continue;
        };
        if szel <= 0 || mag <= 0 {
            continue;
        }
        let arany = if aranyszam.is_finite() && aranyszam > 0.0 {
            aranyszam
        } else {
            1.0
        };
        let logikai = |ertek: i32| (f64::from(ertek) / arany).round() as i32;
        let bal = logikai(x);
        let felso = logikai(y);
        let jobb = logikai(x.saturating_add(szel));
        let also = logikai(y.saturating_add(mag));
        hatarok = Some(match hatarok {
            None => (bal, felso, jobb, also),
            Some((bx, fy, jx, ay)) => (bx.min(bal), fy.min(felso), jx.max(jobb), ay.max(also)),
        });
    }
    let (bal, felso, jobb, also) = hatarok?;
    let vw = jobb.saturating_sub(bal);
    let vh = also.saturating_sub(felso);
    (vw > 0 && vh > 0).then_some((bal, felso, vw, vh))
}

/// A visszaállítandó állapot: a hely, a méret és a nagyra nyitott jelző.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct Mentett {
    hely: Option<(i32, i32)>,
    meret: Option<(i32, i32)>,
    maximalizalt: bool,
}

fn ertelmes_meret((szelesseg, magassag): (i32, i32)) -> bool {
    szelesseg >= LEGKISEBB_MERET && magassag >= LEGKISEBB_MERET
}

fn ertelmez(
    x: Option<&str>,
    y: Option<&str>,
    szelesseg: Option<&str>,
    magassag: Option<&str>,
    maximalizalt: Option<&str>,
) -> Mentett {
    let szam = |ertek: Option<&str>| ertek.and_then(|ertek| ertek.trim().parse::<i32>().ok());
    Mentett {
        hely: szam(x).zip(szam(y)),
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
        ertek(KULCS_X).as_deref(),
        ertek(KULCS_Y).as_deref(),
        ertek(KULCS_SZELESSEG).as_deref(),
        ertek(KULCS_MAGASSAG).as_deref(),
        ertek(KULCS_MAXIMALIZALT).as_deref(),
    )
}

fn igazit_meret(
    (szelesseg, magassag): (i32, i32),
    asztal: Option<(i32, i32, i32, i32)>,
    (min_szel, min_mag): (i32, i32),
) -> Option<(i32, i32)> {
    if !ertelmes_meret((szelesseg, magassag)) {
        return None;
    }
    match asztal {
        Some((_, _, vw, vh)) if vw <= 0 || vh <= 0 => None,
        Some((_, _, vw, vh)) => Some((
            szelesseg.min(vw).max(min_szel),
            magassag.min(vh).max(min_mag),
        )),
        None => Some((szelesseg.max(min_szel), magassag.max(min_mag))),
    }
}

fn igazit_hely(
    (x, y): (i32, i32),
    szelesseg: i32,
    (vx, vy, vw, vh): (i32, i32, i32, i32),
) -> (i32, i32) {
    let x = x
        .min(vx.saturating_add(vw).saturating_sub(LATHATO_MARGO))
        .max(vx.saturating_add(LATHATO_MARGO).saturating_sub(szelesseg));
    let y = y
        .min(vy.saturating_add(vh).saturating_sub(LATHATO_MARGO))
        .max(vy);
    (x, y)
}

fn alkalmaz_asztallal(
    ablak: &impl Ablakfelulet,
    mentett: Mentett,
    min_meret: (i32, i32),
    asztal: Option<(i32, i32, i32, i32)>,
) {
    if let Some((szel, mag)) = mentett
        .meret
        .and_then(|meret| igazit_meret(meret, asztal, min_meret))
    {
        ablak.meretez(szel, mag);
        if let (Some(hely), Some(asztal_rect)) = (mentett.hely, asztal) {
            let (hx, hy) = igazit_hely(hely, szel, asztal_rect);
            ablak.helyez(hx, hy);
        }
    }
    if mentett.maximalizalt {
        ablak.nagyra_nyit();
    }
}

/// Az első alkalmazás; a winit ablak előtt a kijelzők ismeretlenek, ilyenkor csak a méret áll be,
/// és a visszaadott mentés vár. A nagyra nyitás is vár: a mentett hely dönti el, melyik kijelzőn
/// lesz nagy, és hova ugrik vissza az ablak (PicasaPy: `setGeometry`, utána `showMaximized`).
fn elso_alkalmazas(
    ablak: &impl Ablakfelulet,
    mentett: Mentett,
    min_meret: (i32, i32),
    asztal: Option<(i32, i32, i32, i32)>,
) -> Option<Mentett> {
    let asztalra_var = asztal.is_none()
        && mentett.meret.is_some()
        && (mentett.hely.is_some() || !mentett.maximalizalt);
    let most = Mentett {
        maximalizalt: mentett.maximalizalt && !asztalra_var,
        ..mentett
    };
    alkalmaz_asztallal(ablak, most, min_meret, asztal);
    asztalra_var.then_some(mentett)
}

#[cfg(test)]
fn alkalmaz(ablak: &impl Ablakfelulet, mentett: Mentett) {
    alkalmaz_asztallal(ablak, mentett, LEGKISEBB_ABLAK, ablak.virtualis_asztal());
}

fn app_min_meret(app: &AppWindow) -> (i32, i32) {
    (
        (app.get_ablak_min_szelesseg().round() as i32).max(LEGKISEBB_ABLAK.0),
        (app.get_ablak_min_magassag().round() as i32).max(LEGKISEBB_ABLAK.1),
    )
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

/// Az ablak megjelenése előtt visszaállítja a mentett helyet, méretet és nagyra nyitott
/// állapotot. Ha az olvasás vagy a winit ablak felépülése a határidőn belül nem zárult le,
/// az igazítás az eseményhurok időzítőjéből fut le; az időzítőt a hívó tartja életben.
pub(crate) fn visszaallit(app: &AppWindow, olvasas: Olvasas) -> Option<Rc<slint::Timer>> {
    let be = olvasas.0;
    let mut mentett_adat: Option<Mentett> = match be.recv_timeout(OLVASAS_HATARIDO) {
        Ok(mentett) => {
            let asztal = app.window().virtualis_asztal();
            Some(elso_alkalmazas(
                app.window(),
                mentett,
                app_min_meret(app),
                asztal,
            )?)
        }
        Err(mpsc::RecvTimeoutError::Disconnected) => return None,
        Err(mpsc::RecvTimeoutError::Timeout) => None,
    };
    let gyenge = app.as_weak();
    let idozito = Rc::new(slint::Timer::default());
    let sajat = Rc::downgrade(&idozito);
    let mut varas_lepes = 0_u32;
    idozito.start(
        slint::TimerMode::Repeated,
        Duration::from_millis(10),
        move || {
            let Some(app) = gyenge.upgrade() else {
                if let Some(idozito) = sajat.upgrade() {
                    idozito.stop();
                }
                return;
            };
            if mentett_adat.is_none() {
                match be.try_recv() {
                    Ok(m) => {
                        let asztal = app.window().virtualis_asztal();
                        mentett_adat =
                            elso_alkalmazas(app.window(), m, app_min_meret(&app), asztal);
                        if mentett_adat.is_none() {
                            if let Some(idozito) = sajat.upgrade() {
                                idozito.stop();
                            }
                            return;
                        }
                    }
                    Err(mpsc::TryRecvError::Empty) => return,
                    Err(mpsc::TryRecvError::Disconnected) => {
                        if let Some(idozito) = sajat.upgrade() {
                            idozito.stop();
                        }
                        return;
                    }
                }
            }
            if let Some(m) = mentett_adat {
                // a gyorsnéző teljes képernyőjéből kilépve kerül az ablak a mentett helyre
                if app.window().is_fullscreen() {
                    if let Some(idozito) = sajat.upgrade() {
                        idozito.set_interval(TELJES_KEPERNYOS_VARAS);
                    }
                    return;
                }
                if let Some(asztal) = app.window().virtualis_asztal() {
                    if !app.window().nagyra_nyitott() {
                        alkalmaz_asztallal(app.window(), m, app_min_meret(&app), Some(asztal));
                    }
                    if let Some(idozito) = sajat.upgrade() {
                        idozito.stop();
                    }
                    return;
                }
                varas_lepes += 1;
                if varas_lepes >= ASZTAL_VARAS_LEPES {
                    if m.maximalizalt {
                        app.window().nagyra_nyit();
                    }
                    if let Some(idozito) = sajat.upgrade() {
                        idozito.stop();
                    }
                }
            }
        },
    );
    Some(idozito)
}

/// A mentendő hely logikai képpontban; `None`, ha nem ismert (Waylanden a winit nem ad
/// pozíciót), ekkor a korábban mentett hely marad. Windowson és X11-en a (0, 0) is érvényes.
fn ismert_hely(ablak: &impl Ablakfelulet) -> Option<(i32, i32)> {
    if ablak.minimalizalt() {
        return None;
    }
    let (x, y) = ablak.fizikai_hely()?;
    if x <= LEBONTOTT_HELY || y <= LEBONTOTT_HELY {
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

/// Beköti a főablak bezárási kérését: elrejtés előtt sorba teszi a geometria mentését,
/// hogy az X / tálcáról zárás utáni elrejtés ne írja felül az állapotot.
pub(crate) fn bekot_bezaras(
    app: &AppWindow,
    oldalsav_kezelo: &Rc<std::cell::RefCell<crate::felulet::oldalsav_felulet::OldalsavKezelo>>,
    szerkeszto_munkas: Option<crate::szerkeszto_munkas::SzerkesztoMunkas>,
) {
    let ok = oldalsav_kezelo.borrow();
    let (iro, geometria_mentve) = (ok.iro.clone(), Rc::clone(&ok.geometria_mentve));
    let (olvasatlan_varakozas, import_varakozas) = (
        ok.olvasatlan_torles_varakozas(),
        ok.import_varakozas.clone(),
    );
    drop(ok);
    let app_gyenge = app.as_weak();
    app.window().on_close_requested(move || {
        crate::felulet::importalas_felulet::bezarasi_keres(&app_gyenge, || {
            if let (Some(app), Some(iro)) = (app_gyenge.upgrade(), iro.as_deref()) {
                iro.ment(mentendo(app.window()));
                geometria_mentve.set(true);
            }
            crate::felulet::oldalsav_felulet::kilepesi_kor(
                iro.as_deref(),
                olvasatlan_varakozas.as_ref(),
                szerkeszto_munkas.as_ref(),
                import_varakozas.as_ref(),
                true,
            );
        })
    });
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
