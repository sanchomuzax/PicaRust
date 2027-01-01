//! A képváltás körüli eszközlezárás és a késve érkező bélyegkép azonosítása.

use crate::felulet_generalt::KetkepAllapot;
use crate::munkasok::Foto;
use crate::szerkeszto::Szerkeszto;
use crate::{AppWindow, FinomAllapot, VagasAllapot};
use slint::{ComponentHandle, Image, SharedString};
use std::cell::RefCell;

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
///
/// A semleges pipetta is kikapcsol (PicasaPy `onCurrentIndexChanged`). Az A/B nézet jobb
/// fókuszánál nem: ott a lapozás a másik képet lépteti, a PicasaPy is bekapcsolva hagyja.
pub(crate) fn eszkoz_lapozas_elott(app: &AppWindow) {
    let ketkep = app.global::<KetkepAllapot>();
    if ketkep.get_nezet() != 1 || !ketkep.get_jobb_fokusz() {
        app.global::<FinomAllapot>().set_pipetta_aktiv(false);
    }
    eszkoz_kepvaltas_elott(app, false);
}

/// A nézett kép háttérbeli eltűnésekor a Retusálás, a döntés és a Szöveg
/// nyitva marad az új képen (#922): a félbehagyott állapot elvész, az
/// eszköz nem zárul le. A többi eszköz a lapozással azonos módon viselkedik.
pub(crate) fn eszkoz_hattervaltas_elott(app: &AppWindow) {
    eszkoz_kepvaltas_elott(app, true);
}

fn eszkoz_kepvaltas_elott(app: &AppWindow, hatter: bool) {
    match app.get_szerkeszto_allapot().aktiv_eszkoz.as_str() {
        "crop" => app.global::<VagasAllapot>().invoke_torol_kijelolest(),
        // Háttérből jövő váltáskor a döntés nyitva marad, a csúszka visszaáll
        // nullára, a félbehagyott döntés nem mentődik.
        "tilt" if hatter => app.global::<VagasAllapot>().set_tilt_ertek(0.0),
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

/// A törölt utolsó kép: a sorszámán nem áll másik, ezért a nagy kép és a nyitott Retusálás,
/// döntés vagy Szöveg is marad, ahogy a futó PicasaPy-ban (#718, #922). A félbehagyott művelet
/// elvész, és kép híján az eszköz nem is ír ki semmit.
pub(crate) struct MegtartottNezo {
    cim: SharedString,
    kep: Image,
    eszkoz: String,
}

impl MegtartottNezo {
    pub(crate) fn uj(app: &AppWindow) -> Self {
        let eszkoz = app.get_szerkeszto_allapot().aktiv_eszkoz;
        Self {
            cim: app.get_nezo_cim(),
            kep: app.get_nezo_kep(),
            eszkoz: match eszkoz.as_str() {
                "retouch" | "tilt" | "text" => eszkoz.into(),
                _ => String::new(),
            },
        }
    }

    pub(crate) fn visszaallit(self, app: &AppWindow, szerkeszto: &RefCell<Szerkeszto>) {
        app.set_nezo_cim(self.cim);
        app.set_nezo_kep(self.kep);
        if self.eszkoz.is_empty() {
            return;
        }
        let allapot = {
            let mut szerkeszto = szerkeszto.borrow_mut();
            szerkeszto.set_aktiv_eszkoz(&self.eszkoz);
            szerkeszto.feluleti_allapot()
        };
        app.set_szerkeszto_allapot(allapot);
        eszkoz_hattervaltas_elott(app);
    }
}

/// A diavetítésből másik képre kilépve a lapozással azonos lezárás után nyit képet.
pub(crate) fn diavetitesbol_kep_megnyitva(app: &AppWindow, id: usize) {
    eszkoz_lapozas_elott(app);
    app.invoke_kep_megnyitva(id as i32);
}
