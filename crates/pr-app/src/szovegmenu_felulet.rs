//! A szövegmezők jobb gombos menüje (#516): a keresőmezőé és a Picasa-adatátvétel mappamezőjéé
//! (a PicasaPy `TextFieldContextMenu.qml` és `TextFieldContextArea.qml` fájlja). A tételeket a
//! `helyimenu.rs` `textFieldContextMenu` modellje adja; a rajz és a választás a kép és a mappa
//! helyi menüjének útján megy (`helyimenu_felulet`, `ui/menusor.slint`). Itt a megnyitás és a hat
//! tétel hatása van. Az Automatikus kitöltés a címzett mezőhöz kötött, ezen a két mezőn nem látszik.
//!
//! A hatás a mezőnek küldött billentyűesemény, ugyanaz, amit a felhasználó nyomna (Ctrl+X, Ctrl+C,
//! Ctrl+V, Ctrl+A, Ctrl+Z, Delete). A Slint `TextInput`-jának `cut()`, `copy()`, `paste()` és
//! `select-all()` függvénye csak az elemen belülről hívható, Rustból nem; a visszavonásnak és a
//! kijelölés törlésének nincs nyilvános hívása. A mező a jobb kattintáskor fókuszt kap, és a menü
//! nyitva tartása alatt is megtartja, ezért az esemény hozzá érkezik.
//!
//! A Visszavonás az utolsó program általi beállítás óta történt felhasználói szerkesztést
//! követi, a Beillesztés pedig a rejtett próba-TextInput `paste()` hívásával ellenőrzi a vágólapot.

use slint::platform::{Key, WindowEvent};
use slint::{ComponentHandle, SharedString};

use crate::{AppWindow, SzovegMenuAllapot};

/// A modell menüjének azonosítója.
pub(crate) const MENU: &str = "textFieldContextMenu";

/// A menü hat parancsa; az Automatikus kitöltésnek ezen a két mezőn nincs parancsa.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SzovegParancs {
    Visszavonas,
    Kivagas,
    Masolas,
    Beillesztes,
    Torles,
    OsszesKijelolese,
}

/// A tétel parancsa az azonosítója szerint.
pub fn tetel_parancsa(azonosito: &str) -> Option<SzovegParancs> {
    match azonosito {
        "textMenuUndo" => Some(SzovegParancs::Visszavonas),
        "textMenuCut" => Some(SzovegParancs::Kivagas),
        "textMenuCopy" => Some(SzovegParancs::Masolas),
        "textMenuPaste" => Some(SzovegParancs::Beillesztes),
        "textMenuDelete" => Some(SzovegParancs::Torles),
        "textMenuSelectAll" => Some(SzovegParancs::OsszesKijelolese),
        _ => None,
    }
}

/// Elérhető-e a parancs a megnyitáskor rögzített mezőállapotban. Mindkét mező szerkeszthető.
pub fn engedelyezett(
    parancs: SzovegParancs,
    kijelolt: bool,
    nem_ures: bool,
    beillesztheto: bool,
    visszavonhato: bool,
) -> bool {
    match parancs {
        SzovegParancs::Visszavonas => visszavonhato,
        SzovegParancs::Kivagas | SzovegParancs::Masolas | SzovegParancs::Torles => kijelolt,
        SzovegParancs::Beillesztes => beillesztheto,
        SzovegParancs::OsszesKijelolese => nem_ures,
    }
}

/// A mezőnek küldött billentyű: a Ctrl-lal nyomott betű, illetve a Delete.
enum Billentyu {
    CtrlBetu(&'static str),
    Torles,
}

fn billentyuje(parancs: SzovegParancs) -> Billentyu {
    match parancs {
        SzovegParancs::Visszavonas => Billentyu::CtrlBetu("z"),
        SzovegParancs::Kivagas => Billentyu::CtrlBetu("x"),
        SzovegParancs::Masolas => Billentyu::CtrlBetu("c"),
        SzovegParancs::Beillesztes => Billentyu::CtrlBetu("v"),
        SzovegParancs::OsszesKijelolese => Billentyu::CtrlBetu("a"),
        SzovegParancs::Torles => Billentyu::Torles,
    }
}

fn leut(app: &AppWindow, szoveg: SharedString) {
    let ablak = app.window();
    ablak.dispatch_event(WindowEvent::KeyPressed {
        text: szoveg.clone(),
    });
    ablak.dispatch_event(WindowEvent::KeyReleased { text: szoveg });
}

/// A parancs végrehajtása a fókuszban lévő mezőn.
pub fn vegrehajt(app: &AppWindow, parancs: SzovegParancs) {
    match billentyuje(parancs) {
        Billentyu::Torles => leut(app, Key::Delete.into()),
        Billentyu::CtrlBetu(betu) => {
            let ctrl: SharedString = Key::Control.into();
            app.window()
                .dispatch_event(WindowEvent::KeyPressed { text: ctrl.clone() });
            leut(app, betu.into());
            app.window()
                .dispatch_event(WindowEvent::KeyReleased { text: ctrl });
        }
    }
}

/// A mezők jobb kattintásának bekötése; a menüsor bekötése hívja.
pub fn bekot(app: &AppWindow) {
    let gyenge = app.as_weak();
    app.global::<SzovegMenuAllapot>().on_kerve(
        move |parbeszed, kijelolt, nem_ures, beillesztheto, visszavonhato, x, y| {
            let Some(app) = gyenge.upgrade() else { return };
            let allapot = app.global::<SzovegMenuAllapot>();
            allapot.set_kijelolt(kijelolt);
            allapot.set_nem_ures(nem_ures);
            allapot.set_beillesztheto(beillesztheto);
            allapot.set_visszavonhato(visszavonhato);
            crate::helyimenu_felulet::szoveg_menut_nyit(&app, parbeszed, (x, y));
        },
    );
}
