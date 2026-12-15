//! A képernyőkép-mód Társítás nézetei (#332): a `--menu contextMenuOpenWithMenu` a kép helyi
//! menüjét a nyitott almenüvel, a `--menu openWithDialog` a választót, a `--menu
//! fileOpsErrorDialog` a sikertelen indítás hibaablakát rajzoltatja ki (#519). Az olvasó a valódi
//! lemez, az indító viszont mindent visszautasít: a képernyőkép készítése nem indíthat programot
//! (Windowson a héj párbeszédét sem).

use std::cell::{Cell, RefCell};
use std::io;
use std::path::Path;
use std::rc::Rc;
use std::time::Duration;

use slint::platform::{PointerEventButton, WindowEvent};
use slint::{ComponentHandle, LogicalPosition, Model};

use super::{bekot_adatokkal, Indito, Orzo, UTEM};
use crate::megnyitas_ezzel::{Parancs, INDITASI_HIBA};
use crate::{AppWindow, HelyiMenuAllapot, MenuAllapot, TarsitasAllapot};

/// A helyi menü a nyitott Társítás almenüvel.
const ALMENU_KEP: &str = "contextMenuOpenWithMenu";
/// A választó ablak.
const VALASZTO_KEP: &str = "openWithDialog";
/// A sikertelen indítás hibaablaka (a PicasaPy `fileOpsErrorDialog` neve).
const HIBA_KEP: &str = "fileOpsErrorDialog";
/// A kép helyi menüjének neve a `helyimenu_felulet::mintanyitas` számára.
const KEP_MENU: &str = "photoContextMenu";

/// A képernyőkép-mód indítója: semmit nem indít el.
struct TiltottIndito;

impl Indito for TiltottIndito {
    fn indit(&self, _parancs: &Parancs) -> io::Result<()> {
        Err(io::Error::new(
            io::ErrorKind::Unsupported,
            "képernyőkép-módban nem indul program",
        ))
    }
}

/// A bekötés a képernyőkép-módhoz.
pub fn bekot_kepernyokephez(
    app: &AppWindow,
    allapot: &Rc<RefCell<crate::racsmodell::Allapot>>,
    adatmappa: &Path,
) -> Orzo {
    bekot_adatokkal(app, allapot, adatmappa, Box::new(TiltottIndito))
}

/// A képernyőkép-mód `--menu` kapcsolója a Társítás nézeteire; hamis, ha a név nem ezek egyike.
/// A `rajzol` egyszer kirajzolja az ablakot: a menü sorai csak ettől kapnak helyet.
pub fn mintanyitas(
    app: &AppWindow,
    orzo: &Orzo,
    nev: &str,
    rajzol: impl Fn(),
) -> Result<bool, String> {
    if ![ALMENU_KEP, VALASZTO_KEP, HIBA_KEP].contains(&nev) {
        return Ok(false);
    }
    if app.global::<TarsitasAllapot>().get_nativ() {
        return Err(format!(
            "{nev}: Windowson a Társítás a héj regisztrált programjaira és párbeszédére épül, a képernyőkép nem nyitja meg"
        ));
    }
    match nev {
        ALMENU_KEP => nyisd_az_almenut(app, orzo, &rajzol)?,
        VALASZTO_KEP => nyisd_a_valasztot(app, orzo)?,
        _ => nyisd_a_hibaablakot(app),
    }
    Ok(true)
}

/// Megvárja a háttérszálat, és átveszi a válaszait.
fn vard_meg(orzo: &Orzo) -> Result<(), String> {
    if !orzo.szinkron() {
        return Err("a Társítás háttérszála nem válaszolt".to_string());
    }
    std::thread::sleep(UTEM + Duration::from_millis(5));
    slint::platform::update_timers_and_animations();
    Ok(())
}

fn nyisd_a_valasztot(app: &AppWindow, orzo: &Orzo) -> Result<(), String> {
    crate::helyimenu_felulet::mintanyitas(app, KEP_MENU);
    app.global::<TarsitasAllapot>().invoke_valaszto_kerve();
    vard_meg(orzo)?;
    if app.global::<TarsitasAllapot>().get_nyitva() {
        Ok(())
    } else {
        Err("a választó nem nyílt meg (nincs kép a rácsban?)".to_string())
    }
}

/// A sikertelen indítás hibaablaka a választó nélkül, ahogy a PicasaPy a Megnyitás gomb után
/// mutatja. A programlista a gép társításaitól függ, ezért az üzenetet közvetlenül állítja be.
fn nyisd_a_hibaablakot(app: &AppWindow) {
    app.global::<TarsitasAllapot>()
        .set_hiba(INDITASI_HIBA.magyar.into());
}

/// A Társítás sor helye (bal felső sarok és méret), ahogy a kirajzolt menü jelenti.
type Hely = (f32, f32, f32, f32);

fn nyisd_az_almenut(app: &AppWindow, orzo: &Orzo, rajzol: &impl Fn()) -> Result<(), String> {
    let menu = app.global::<MenuAllapot>();
    let keresett: Rc<Cell<(i32, i32)>> = Rc::new(Cell::new((-1, -1)));
    let hely: Rc<Cell<Option<Hely>>> = Rc::default();
    let (mit, hova) = (Rc::clone(&keresett), Rc::clone(&hely));
    menu.on_megjelent(move |panel, sor, _, _, x, y, szelesseg, magassag| {
        if (panel, sor) == mit.get() {
            hova.set(Some((x, y, szelesseg, magassag)));
        }
    });
    menu.set_jelentsen(true);
    crate::helyimenu_felulet::mintanyitas(app, KEP_MENU);
    // a programlista a menü paneljeit lecseréli, ezért a sorok helyét csak utána kérdezzük
    vard_meg(orzo)?;
    keresett.set(tarsitas_sora(app).ok_or("a helyi menüben nincs Társítás almenü")?);
    rajzol();
    std::thread::sleep(Duration::from_millis(3));
    slint::platform::update_timers_and_animations();
    menu.set_jelentsen(false);
    let (x, y, szelesseg, magassag) = hely.get().ok_or("a Társítás sor nem rajzolódott ki")?;
    kattints(app, x + szelesseg / 2.0, y + magassag / 2.0);
    rajzol();
    if menu.get_al1() >= 0 {
        Ok(())
    } else {
        Err("a Társítás almenü nem nyílt ki".to_string())
    }
}

/// A nyitott helyi menü Társítás sora: a gyökérpanel és a sor sorszáma.
fn tarsitas_sora(app: &AppWindow) -> Option<(i32, i32)> {
    let helyi = app.global::<HelyiMenuAllapot>();
    let gyoker = helyi.get_panel();
    let almenu = helyi.get_tarsitas_panel();
    let panel = app
        .global::<MenuAllapot>()
        .get_panelek()
        .row_data(usize::try_from(gyoker).ok()?)?;
    let sor = panel
        .tetelek
        .iter()
        .position(|tetel| almenu >= 0 && tetel.almenu == almenu)?;
    Some((gyoker, i32::try_from(sor).ok()?))
}

fn kattints(app: &AppWindow, x: f32, y: f32) {
    let position = LogicalPosition::new(x, y);
    let button = PointerEventButton::Left;
    let ablak = app.window();
    ablak.dispatch_event(WindowEvent::PointerMoved { position });
    ablak.dispatch_event(WindowEvent::PointerPressed { position, button });
    ablak.dispatch_event(WindowEvent::PointerReleased { position, button });
}
