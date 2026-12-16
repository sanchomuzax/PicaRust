//! A Nézet menü Kis és Normál indexképek tétele (#528), a PicasaPy `PicasaViewMenu.qml` szerint.
//! Nincs saját méretállapot: a méretváltás a csúszka útján megy, a pipa a tényleges méretből jön.

use crate::AppWindow;

/// A kis indexkép mérete képpontban (PicasaPy `thumbSizePreset(96)`).
const KIS: u16 = 96;
/// A normál indexkép mérete képpontban (PicasaPy `thumbSizePreset(144)`).
const NORMAL: u16 = 144;

/// A menütétel előre beállított mérete; más tételnél nincs.
pub fn menu_meret(azonosito: &str) -> Option<u16> {
    match azonosito {
        "menuViewSmallThumbnails" => Some(KIS),
        "menuViewNormalThumbnails" => Some(NORMAL),
        _ => None,
    }
}

/// A mérettétel pipája: a rács pontosan ekkora, és nincs nyitott néző. Más tételnél nincs.
pub fn pipalt(azonosito: &str, cella_meret: f32, nezo_nyitva: bool) -> Option<bool> {
    menu_meret(azonosito).map(|meret| !nezo_nyitva && cella_meret.round() == f32::from(meret))
}

/// A méretet a csúszka jelzésével állítja be, így nincs második átméretező út.
pub fn valt(app: &AppWindow, meret: u16) {
    app.invoke_cella_meret_valtozott(f32::from(meret));
}
