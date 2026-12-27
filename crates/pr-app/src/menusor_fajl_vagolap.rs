//! A fájlművelet-menüpontok vágólap-parancsai.

use slint::{ComponentHandle, Model, SharedString};

use super::{allapot::ProgramAllapot, Parancs};
use crate::{AppWindow, AthelyezesAllapot, HelyiMenuAllapot};

pub(super) fn tetel_parancsa(azonosito: &str) -> Option<Parancs> {
    let azonosito = match azonosito {
        "menuEditCopy" => "menuEditCopy",
        "menuEditCut" => "menuEditCut",
        "menuEditPaste" => "menuEditPaste",
        "menuEditCopyText" => "menuEditCopyText",
        "menuEditPasteText" => "menuEditPasteText",
        "contextMenuCopyFullPath" => "contextMenuCopyFullPath",
        "viewerMenuCopyFullPath" => "viewerMenuCopyFullPath",
        _ => return None,
    };
    Some(Parancs::FajlVagolap(azonosito))
}

pub(super) fn engedelyezett(azonosito: &str, allapot: &ProgramAllapot) -> bool {
    match azonosito {
        // a videók fájljai is másolhatók és kivághatók
        "menuEditCopy" => allapot.nezo_van_celkep || allapot.van_kijeloles,
        "menuEditCut" => !allapot.nezo_nyitva && allapot.van_kijeloles,
        "menuEditPaste" => allapot.fajl_vagolap_beillesztheto,
        "menuEditCopyText" => {
            allapot.kijelolt_szoveg_van && (allapot.nezo_van_celkep || allapot.van_foto_kijeloles)
        }
        "menuEditPasteText" => {
            (allapot.nezo_van_celkep || allapot.van_foto_kijeloles)
                && (allapot.kijelolt_szoveg_van || allapot.szoveg_vagolap_van)
        }
        // a jobb kattintás kijelölése a menü építésekor még nem érvényes
        "contextMenuCopyFullPath" => true,
        "viewerMenuCopyFullPath" => allapot.nezo_van_celkep,
        _ => false,
    }
}

pub(super) fn uzen_a_billentyu(parancs: &Parancs, allapot: &ProgramAllapot) -> bool {
    matches!(parancs, Parancs::FajlVagolap("menuEditPaste")) && allapot.beillesztes_billentyu
}

fn ut(felso: &AthelyezesAllapot<'_>, id: i32) -> Option<SharedString> {
    usize::try_from(id)
        .ok()
        .and_then(|index| felso.get_foto_utak().row_data(index))
}

fn nezo_ut(app: &AppWindow) -> Option<SharedString> {
    let felso = app.global::<AthelyezesAllapot>();
    let filmszalag = app.get_nezo_filmszalag();
    (0..filmszalag.row_count())
        .filter_map(|index| filmszalag.row_data(index))
        .find(|cella| cella.aktualis)
        .and_then(|cella| ut(&felso, cella.id))
}

fn kijeloltek(felso: &AthelyezesAllapot<'_>) -> Vec<SharedString> {
    let model = felso.get_kijelolt_utak();
    (0..model.row_count())
        .filter_map(|index| model.row_data(index))
        .collect()
}

pub(crate) fn parancs(app: &AppWindow, azonosito: &str) {
    let felso = app.global::<AthelyezesAllapot>();
    match azonosito {
        "menuEditCopy" | "menuEditCut" => {
            let utak = if app.get_nezo_nyitva() {
                nezo_ut(app).into_iter().collect()
            } else {
                kijeloltek(&felso)
            };
            if !utak.is_empty() {
                felso.set_fajl_vagolap_utak(slint::ModelRc::new(slint::VecModel::from(utak)));
                felso.set_fajl_vagolap_vagas(azonosito == "menuEditCut");
                // a nézőben a Másolás a képet teszi fel, egyébként a fájlok mennek
                felso.invoke_fajlmuvelet_kert(if app.get_nezo_nyitva() { 4 } else { 5 });
            }
        }
        "menuEditPaste" => felso.invoke_fajlmuvelet_kert(0),
        "menuEditCopyText" => felso.invoke_fajlmuvelet_kert(1),
        "menuEditPasteText" => felso.invoke_fajlmuvelet_kert(2),
        "contextMenuCopyFullPath" => {
            let id = app.global::<HelyiMenuAllapot>().get_kep();
            if let Some(ut) = ut(&felso, id) {
                felso.invoke_fajlmuvelet_kert(3);
                felso.set_utvonal_vagolap_szoveg(ut);
            }
        }
        "viewerMenuCopyFullPath" => {
            if let Some(ut) = nezo_ut(app) {
                felso.invoke_fajlmuvelet_kert(3);
                felso.set_utvonal_vagolap_szoveg(ut);
            }
        }
        _ => {}
    }
}
