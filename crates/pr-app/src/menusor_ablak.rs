//! A menütétel nélküli, ablakszintű gyorsbillentyűk végrehajtása (#1001): ugrás a keresőbe
//! (Ctrl+F, F3), teljes képernyő (F11), jobb oldali fiók (Ctrl+0), a megnyitott mappa
//! újraolvasása (F5). A kötések hatókörét és tiltását a `gyorsbill` tábla adja.

use slint::ComponentHandle;

use crate::felulet::kereses_felulet::kereses_aktiv;
use crate::felulet_generalt::{KeresoAllapot, MappaMuveletAllapot};
use crate::gyorsbill::{Allapot, ParancsAzonosito};
use crate::{AppWindow, MenuAllapot};

/// Az ablakszintű billentyűparancs.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AblakParancs {
    KeresobeUgras,
    TeljesKepernyo,
    JobbFiok,
    MappaFrissites,
}

/// A kötés ablakszintű parancsa; a többi azonosítónak nincs.
pub(super) fn parancs(azonosito: ParancsAzonosito) -> Option<AblakParancs> {
    match azonosito {
        ParancsAzonosito::Keresogomb => Some(AblakParancs::KeresobeUgras),
        ParancsAzonosito::TeljesKepernyoValtas => Some(AblakParancs::TeljesKepernyo),
        ParancsAzonosito::JobbFiokValtas => Some(AblakParancs::JobbFiok),
        ParancsAzonosito::MappaFrissites => Some(AblakParancs::MappaFrissites),
        _ => None,
    }
}

/// A feloldás állapota a keresés felől: a keresőmező fókuszából jövő billentyűt (Ctrl+F) a
/// kötéstábla csak aktív keresésnél engedi.
pub(super) fn feloldasi_allapot(app: &AppWindow, alap: Allapot) -> Allapot {
    let mezobol = app.global::<KeresoAllapot>().get_billentyu_a_mezobol();
    Allapot {
        szovegmezo_fokuszban: mezobol,
        keresomezo_fokuszban: mezobol,
        kereses_aktiv: kereses_aktiv(app),
        ..alap
    }
}

pub(super) fn vegrehajt(app: &AppWindow, parancs: AblakParancs) {
    match parancs {
        AblakParancs::KeresobeUgras => keresobe_ugras(app),
        AblakParancs::TeljesKepernyo => teljes_kepernyot_valt(app),
        AblakParancs::JobbFiok => crate::tulajdonsag_felulet::parancs(app, true),
        // a megnyitott mappát a mappaműveletek kötése olvassa újra háttérszálon
        AblakParancs::MappaFrissites => app.global::<MappaMuveletAllapot>().invoke_ujraolvasas(),
    }
}

/// Ctrl+F és F3 (PicasaPy `SearchGridKeys.fokusz`): aktív keresésnél törli a mezőt és kilép a
/// keresésből, különben a mezőbe ugrik, kijelöli a szövegét és megnyitja a keresési
/// beállításokat. Nyitott beállítások mellett egyik sem történik meg: a PicasaPy a billentyűt a
/// mezőből és a rácsról is elnyeli (`referencia/picasapy-kereso-billentyu/meres.txt`).
/// Javaslatlista még nincs, ezért a PicasaPy arra vonatkozó kivétele sincs.
fn keresobe_ugras(app: &AppWindow) {
    let kereso = app.global::<KeresoAllapot>();
    if kereso.get_opciok_nyitva() {
        return;
    }
    if kereses_aktiv(app) {
        kereso.invoke_torles();
        return;
    }
    // a nyíló legördülő ne vegye el a fókuszt a mezőtől
    kereso.set_mezo_tartja_a_fokuszt(true);
    kereso.set_opciok_nyitva(true);
    kereso.set_fokusz_keres(kereso.get_fokusz_keres().wrapping_add(1));
}

/// F11 oda-vissza. A nagyra nyitott ablak nagyra nyitva jön vissza (PicasaPy
/// `viewerFullscreenShortcut`): a teljes képernyő alatt az ablakkezelő a nagyra nyitott jelzőt
/// törölheti, ezért belépéskor feljegyezzük.
fn teljes_kepernyot_valt(app: &AppWindow) {
    let ablak = app.window();
    let menu = app.global::<MenuAllapot>();
    if ablak.is_fullscreen() {
        ablak.set_fullscreen(false);
        if menu.get_teljes_elott_nagyra() {
            ablak.set_maximized(true);
        }
    } else {
        menu.set_teljes_elott_nagyra(ablak.is_maximized());
        ablak.set_fullscreen(true);
    }
}
