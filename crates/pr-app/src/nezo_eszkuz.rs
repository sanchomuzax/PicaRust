//! A képváltás körüli eszközlezárás és a késve érkező bélyegkép azonosítása.

use crate::munkasok::Foto;
use crate::szerkeszto::Szerkeszto;
use crate::{AppWindow, VagasAllapot};
use slint::ComponentHandle;

/// A későn érkező bélyegkép sorszámát az aktuális könyvtárban keresi meg.
pub(crate) fn aktualis_foto_id(fotok: &[Foto], id: usize, foto: &Foto) -> Option<usize> {
    if fotok.get(id) == Some(foto) {
        Some(id)
    } else {
        fotok.iter().position(|aktualis| aktualis == foto)
    }
}

/// Képváltás után újraszámolja a nyitva maradt Retusálás nagyítását.
pub(crate) fn retouch_ablak_merete(app: &AppWindow, szerkeszto: &mut Szerkeszto, forgatas: i32) {
    if szerkeszto.aktiv_eszkoz() == "retouch" {
        let ablak = app.window().size().to_logical(app.window().scale_factor());
        szerkeszto.retouch_ablak_merete(f64::from(ablak.width), f64::from(ablak.height), forgatas);
    }
}

/// Tényleges képváltás előtt a lapozás eszközlezárását végzi el.
pub(crate) fn eszkoz_lapozas_elott(app: &AppWindow) {
    match app.get_szerkeszto_allapot().aktiv_eszkoz.as_str() {
        "crop" => app.global::<VagasAllapot>().invoke_torol_kijelolest(),
        "tilt" => app.invoke_szerkeszto_esemeny("tilt-cancel".into(), 0.0),
        "retouch" if app.get_szerkeszto_allapot().retouch_cel_van => {
            app.invoke_szerkeszto_esemeny("retouch-cancel".into(), 0.0)
        }
        "retouch" => {}
        // A Vörösszem lapozás után is nyitva marad, ahogy a PicasaPy
        // (PhotoViewerEditWorkflow.qml onCurrentIndexChanged): a nem
        // alkalmazott kijelölést a képbetöltés dobja el, az új képen az
        // eszköz kijelölés nélküli kezdőállapotból indul újra.
        "redeye" => {}
        "text" => app.invoke_szerkeszto_esemeny("text-lapozas".into(), 0.0),
        _ => {}
    }
}

/// A diavetítésből másik képre kilépve a lapozással azonos lezárás után nyit képet.
pub(crate) fn diavetitesbol_kep_megnyitva(app: &AppWindow, id: usize) {
    eszkoz_lapozas_elott(app);
    app.invoke_kep_megnyitva(id as i32);
}
