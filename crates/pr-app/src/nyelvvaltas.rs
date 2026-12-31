//! Az Eszközök, Nyelv almenü (#997): a PicasaPy `requestLanguageChange` és megerősítő ablaka.
//! A választás a következő indításig várakozó nyelvként mentődik, ahogy a Beállításokban (#874).

use std::rc::Rc;

use slint::{ComponentHandle, SharedString};

use crate::beallitas_tar::{BeallitasIro, KULCS_NYELV_VARAKOZO};
use crate::felulet_generalt::BeallitasokAllapot;
use crate::figyelmezteto_felulet::feltolt;
use crate::mappalista_nezet::TaroltErtek;
use crate::{AppWindow, FigyelmeztetoAllapot};

const NYELV_KERDES: i32 = 7;
/// A PicasaPy kérdése a 320 képpontos oszlopban mért sortöréssel.
const KERDES: [&str; 4] = [
    "Módosítja a PicaRust kezelőfelületének nyelvét?",
    "",
    "A változás a program következő megnyitásakor lép",
    "érvénybe.",
];

/// A menü tételének nyelvkódja.
pub(crate) fn menu_kodja(azonosito: &str) -> Option<&'static str> {
    match azonosito {
        "menuLanguageSystem" => Some("system"),
        "menuLanguageEnglish" => Some("en"),
        "menuLanguageHungarian" => Some("hu"),
        _ => None,
    }
}

/// A megerősítő kérdés; a már kért nyelvre kattintva nincs kérdés (PicasaPy).
pub(crate) fn kerdez(app: &AppWindow, kod: &str) {
    if app.global::<BeallitasokAllapot>().get_nyelv() == kod {
        return;
    }
    let ablak = app.global::<FigyelmeztetoAllapot>();
    let sorok = KERDES.iter().map(|&sor| SharedString::from(sor)).collect();
    if let Some(modell) = feltolt(ablak.get_sorok(), sorok) {
        ablak.set_sorok(modell);
    }
    ablak.set_nyelv_jelolt(kod.into());
    ablak.set_fokusz(0);
    ablak.set_kihagy(false);
    ablak.set_ablak(NYELV_KERDES);
}

/// Beköti a kérdés Igen gombját és beolvassa a rendszer-tétel utótagját.
pub(crate) fn bekot(app: &AppWindow, iro: Option<Rc<BeallitasIro>>) {
    let gyenge = app.as_weak();
    app.global::<FigyelmeztetoAllapot>().on_nyelv_igen(move || {
        let Some(app) = gyenge.upgrade() else {
            return;
        };
        let kod = app.global::<FigyelmeztetoAllapot>().get_nyelv_jelolt();
        let beallitasok = app.global::<BeallitasokAllapot>();
        beallitasok.set_nyelv(kod.clone());
        beallitasok.set_p_nyelv(kod.clone());
        if let Some(iro) = &iro {
            let ertek = TaroltErtek::Szoveg(kod.to_string());
            iro.ment(vec![(KULCS_NYELV_VARAKOZO, ertek)]);
        }
    });
    utotag_beolvasasa(app);
}

/// A rendszer-tétel utótagja a menünek; a Windows-lekérdezés miatt háttérszálon.
fn utotag_beolvasasa(app: &AppWindow) {
    let gyenge = app.as_weak();
    std::thread::spawn(move || {
        let utotag = crate::beallitas_nyelv::rendszer_utotag();
        // bezárt programnál nincs, akinek küldeni
        drop(gyenge.upgrade_in_event_loop(move |app| {
            app.global::<BeallitasokAllapot>()
                .set_rendszer_utotag(utotag.into());
        }));
    });
}
