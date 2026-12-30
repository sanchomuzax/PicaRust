//! A főablak ikonja (#1147). Windowson a futtatható fájl ikonjából kerül az ablakra, a két
//! használt méretben külön: így a 16 képpontos, kézzel igazított kép is éles marad. A Slint saját
//! `icon` tulajdonsága egyetlen 64 képpontos képet kicsinyítene. Linuxon X11 alatt a kép az
//! ablaké, Wayland alatt az ablakkezelő a program azonosítójához tartozó `.desktop` fájlból veszi
//! (`packaging/linux/picarust.desktop`).

use std::rc::Rc;

use slint::winit_030::{winit, WinitWindowAccessor};
use slint::ComponentHandle;

use crate::AppWindow;

/// Az ablak azonosítója Waylanden és X11-en; a `.desktop` fájl neve is ez.
#[cfg(target_os = "linux")]
const AZONOSITO: &str = "picarust";

/// Az ablak azonosítójának beállítása; hiba csak naplóba kerül.
#[cfg(target_os = "linux")]
fn azonosito_beallit() {
    if let Err(hiba) = slint::set_xdg_app_id(AZONOSITO) {
        crate::naplo(&format!("az ablak azonosítója nem állítható be: {hiba}"));
    }
}

/// A kész asztali fájl jelzése után az ablak azonosítója újra beáll, ha az
/// ablak előbb jött létre, mint ahogy a fájl elkészült. A felület szála nem vár a lemezre, csak a
/// jelzést nézi időnként; a jelzés vége után az időzítő leáll. A visszaadott
/// időzítőt a hívónak életben kell tartania.
#[cfg(target_os = "linux")]
fn kesz_jelre_ujra() -> Option<Rc<slint::Timer>> {
    let vevo = crate::linux_asztali::kesz_jel_vevo()?;
    let idozito = Rc::new(slint::Timer::default());
    let sajat = Rc::downgrade(&idozito);
    idozito.start(
        slint::TimerMode::Repeated,
        std::time::Duration::from_millis(50),
        move || match vevo.try_recv() {
            Ok(()) => azonosito_beallit(),
            Err(std::sync::mpsc::TryRecvError::Empty) => {}
            Err(std::sync::mpsc::TryRecvError::Disconnected) => {
                if let Some(idozito) = sajat.upgrade() {
                    idozito.stop();
                }
            }
        },
    );
    Some(idozito)
}

/// Az ikon az ablak létrejöttekor kerül fel; ha nem sikerül, a program a rendszer alap ikonjával
/// megy tovább. Linuxon a visszaadott időzítő a kész asztali fájl jelzése után újra
/// beállítja az ablak azonosítóját; a hívónak életben kell tartania.
pub(crate) fn bekot(app: &AppWindow) -> Option<Rc<slint::Timer>> {
    #[cfg(target_os = "linux")]
    azonosito_beallit();
    let gyenge = app.as_weak();
    let indult = slint::spawn_local(async move {
        let Some(app) = gyenge.upgrade() else { return };
        let ablak = app.window().winit_window().await;
        let eredmeny = ablak
            .map_err(|hiba| hiba.to_string())
            .and_then(|ablak| feltesz(&ablak));
        if let Err(hiba) = eredmeny {
            crate::naplo(&format!("az ablak ikonja nem állítható be: {hiba}"));
        }
    });
    if let Err(hiba) = indult {
        crate::naplo(&format!("az ablak ikonja nem állítható be: {hiba}"));
    }
    #[cfg(target_os = "linux")]
    {
        kesz_jelre_ujra()
    }
    #[cfg(not(target_os = "linux"))]
    {
        None
    }
}

/// A címsor és a tálca ikonja a kijelző méretarányában, a futtatható fájl megfelelő képéből.
#[cfg(windows)]
fn feltesz(ablak: &winit::window::Window) -> Result<(), String> {
    use winit::platform::windows::{IconExtWindows, WindowExtWindows};
    use winit::window::Icon;

    let arany = ablak.scale_factor();
    let ikon = |logikai: u32| {
        let oldal = ikonmeret(logikai, arany);
        let meret = winit::dpi::PhysicalSize::new(oldal, oldal);
        Icon::from_resource(IKONCSOPORT, Some(meret)).map_err(|hiba| hiba.to_string())
    };
    ablak.set_window_icon(Some(ikon(CIMSOR_IKON)?));
    ablak.set_taskbar_icon(Some(ikon(TALCA_IKON)?));
    Ok(())
}

/// X11 alatt az ablak képe; Waylanden a hívás hatástalan.
#[cfg(not(windows))]
fn feltesz(ablak: &winit::window::Window) -> Result<(), String> {
    let (rgba, szel, mag) = ikonkep()?;
    let ikon = winit::window::Icon::from_rgba(rgba, szel, mag).map_err(|hiba| hiba.to_string())?;
    ablak.set_window_icon(Some(ikon));
    Ok(())
}

#[cfg(not(windows))]
fn ikonkep() -> Result<(Vec<u8>, u32, u32), String> {
    let png = include_bytes!("../../../assets/logo/picarust-ikon-48.png");
    let kep = image::load_from_memory_with_format(png, image::ImageFormat::Png)
        .map_err(|hiba| hiba.to_string())?
        .into_rgba8();
    let (szel, mag) = kep.dimensions();
    Ok((kep.into_raw(), szel, mag))
}

/// Az `ikon_eroforras.rs` ikoncsoportjának azonosítója.
#[cfg(windows)]
const IKONCSOPORT: u16 = 1;
/// A Windows kis és nagy ikonjának oldala 100%-os méretaránynál.
#[cfg(any(windows, test))]
const CIMSOR_IKON: u32 = 16;
#[cfg(any(windows, test))]
const TALCA_IKON: u32 = 32;

#[cfg(any(windows, test))]
fn ikonmeret(logikai: u32, arany: f64) -> u32 {
    (f64::from(logikai) * arany).round().max(1.0) as u32
}

#[cfg(test)]
#[path = "ablak_ikon_tesztek.rs"]
mod tesztek;
