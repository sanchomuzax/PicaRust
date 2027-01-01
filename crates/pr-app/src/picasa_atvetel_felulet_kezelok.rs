//! A Picasa-párbeszéd Slint-visszahívásainak kezelői: a felület szálán futnak, lemezt nem érintenek.

use std::cell::RefCell;
use std::path::PathBuf;
use std::rc::Rc;
use std::sync::mpsc::Sender;
use std::sync::Arc;

use slint::{ComponentHandle, SharedString};

use crate::picasa_atvetel::{Muvelet, PicasaAtvetel};
use crate::AppWindow;

use super::megjelenites::{
    adatimport_feluletet_frissit, frissit_felderitesi_felulet, javaslatokat_frissit,
};
use super::szalak::{
    inditsd_adatmappa_felismerest, inditsd_figyelt_mappak_menteset, inditsd_interaktiv_felderitest,
    inditsd_picasa_adatimportot, inditsd_tallozast,
};
use super::uzenetek::{indulasi_ajanlatot_megnyit, indulasi_jelzot_ment};
use super::{mappavalaszto_cime, Allapot, TallozasiCel, Uzenet};

/// A kezelők közös bemenete.
pub(super) struct Kozos {
    pub(super) allapot: Rc<RefCell<Allapot>>,
    pub(super) ki: Sender<Uzenet>,
    pub(super) fo_gyoker: PathBuf,
    pub(super) gyorstar: PathBuf,
}

/// Minden Picasa-visszahívást az ablakhoz köt.
pub(super) fn kezeloket_bekot(app: &AppWindow, kozos: &Kozos) {
    ajanlat_ujranyitasa(app, kozos);
    adatablak_megnyitasa(app, kozos);
    tallozas(app, kozos);
    adat_import(app, kozos);
    bezaras(app, kozos);
    halasztas(app, kozos);
    atvetel(app, kozos);
    kijeloles(app, kozos);
}

/// A PicasaPy `InitialScanDialog.importRequested` ágának megfelelője: az ajánlat újranyílik,
/// és a `discoveryController.openImportDialog()` szerint újra keres.
fn ajanlat_ujranyitasa(app: &AppWindow, kozos: &Kozos) {
    let gyenge = app.as_weak();
    let allapot = Rc::clone(&kozos.allapot);
    let ki = kozos.ki.clone();
    app.on_picasa_offer_requested(move || {
        let Some(app) = gyenge.upgrade() else { return };
        let (kornyezet, lekepzes, keres_indul) = {
            let mut allapot = allapot.borrow_mut();
            allapot.javaslatok.clear();
            allapot.kereses_befejezodott = false;
            allapot.keresesi_hiba = None;
            allapot.fuggoben_levo_indulasi_ajanlat = false;
            indulasi_jelzot_ment(&mut allapot);
            let indul = !allapot.keres_fut;
            if indul {
                allapot.keres_fut = true;
            } else {
                // a futó keresés eredménye ugyanaz, amit az újranyitás keresése adna
                allapot.interaktiv_kereses_kell = true;
            }
            (allapot.kornyezet.clone(), allapot.lekepzes, indul)
        };
        javaslatokat_frissit(&app, &[]);
        app.set_picasa_dialog_mode("ajanlat".into());
        app.set_picasa_feedback(SharedString::default());
        frissit_felderitesi_felulet(&app, &allapot.borrow());
        app.set_picasa_dialog_open(true);
        if keres_indul {
            inditsd_interaktiv_felderitest(ki.clone(), kornyezet, lekepzes);
        }
    });
}

/// Az adatablak megnyitása csak a `detectedDataFolder()` megfelelőjét kérdezi, keresést nem indít.
fn adatablak_megnyitasa(app: &AppWindow, kozos: &Kozos) {
    let gyenge = app.as_weak();
    let allapot = Rc::clone(&kozos.allapot);
    let ki = kozos.ki.clone();
    app.on_picasa_import_requested(move || {
        let Some(app) = gyenge.upgrade() else { return };
        let (forras, felismeres_kell, kornyezet) = {
            let mut allapot = allapot.borrow_mut();
            allapot.adat.forras_mezo = app.get_picasa_source_folder().to_string();
            let ismert = PicasaAtvetel::elso_picasa2_adatmappa(&allapot.telepitesek);
            allapot.adat.megnyitas(ismert.as_deref());
            (
                allapot.adat.forras_mezo.clone(),
                allapot.adat.forras_mezo.trim().is_empty(),
                allapot.kornyezet.clone(),
            )
        };
        app.set_picasa_dialog_mode("adat".into());
        app.set_picasa_source_folder(forras.into());
        app.set_picasa_feedback(SharedString::default());
        adatimport_feluletet_frissit(&app, &allapot.borrow().adat);
        app.set_picasa_import_mappak(SharedString::default());
        app.set_picasa_import_kepek(SharedString::default());
        app.set_picasa_dialog_open(true);
        if felismeres_kell {
            inditsd_adatmappa_felismerest(ki.clone(), kornyezet);
        }
    });
}

fn tallozas(app: &AppWindow, kozos: &Kozos) {
    let gyenge = app.as_weak();
    let allapot = Rc::clone(&kozos.allapot);
    let ki = kozos.ki.clone();
    app.on_picasa_tallozas_kerve(move || {
        let Some(app) = gyenge.upgrade() else { return };
        let cel = if app.get_picasa_dialog_mode() == "ajanlat" {
            TallozasiCel::Ajanlat
        } else {
            TallozasiCel::Adat
        };
        // az ajánlat kézi tallózása nem az adatablak mezőjéből indul
        let kiindulo = match cel {
            TallozasiCel::Ajanlat => String::new(),
            TallozasiCel::Adat => app.get_picasa_source_folder().to_string(),
        };
        let valaszto = Arc::clone(&allapot.borrow().szolgaltatasok.mappavalaszto);
        inditsd_tallozast(ki.clone(), cel, kiindulo, mappavalaszto_cime(cel), valaszto);
    });
}

fn adat_import(app: &AppWindow, kozos: &Kozos) {
    let gyenge = app.as_weak();
    let allapot = Rc::clone(&kozos.allapot);
    let ki = kozos.ki.clone();
    app.on_picasa_adat_import_kerve(move |utvonal| {
        let Some(app) = gyenge.upgrade() else { return };
        let forras = utvonal.to_string();
        let (valasz, import_allapot, telepitesek, varakoztat, kornyezet, importalo) = {
            let mut allapot = allapot.borrow_mut();
            allapot.adat.forras_mezo.clone_from(&forras);
            let valasz = allapot.adat.import_inditas_elokeszites();
            let varakoztat = valasz.muvelet == Muvelet::AutomatikusAdatAtvetel && allapot.keres_fut;
            allapot.varakozo_automatikus_import = varakoztat;
            (
                valasz,
                allapot.adat.clone(),
                allapot.telepitesek.clone(),
                varakoztat,
                allapot.kornyezet.clone(),
                Arc::clone(&allapot.szolgaltatasok.adatimport),
            )
        };
        if valasz.muvelet != Muvelet::Nincs {
            // az új futás elindult: a korábbi tallózási hiba nem maradhat a címsor helyén
            app.set_picasa_feedback(SharedString::default());
            app.set_picasa_import_mappak(SharedString::default());
            app.set_picasa_import_kepek(SharedString::default());
        }
        adatimport_feluletet_frissit(&app, &import_allapot);
        if valasz.muvelet != Muvelet::Nincs && !varakoztat {
            inditsd_picasa_adatimportot(
                ki.clone(),
                valasz.muvelet,
                telepitesek,
                kornyezet,
                importalo,
            );
        }
    });
}

/// A futó import alatt a `Close` nem zárja be az ablakot (a PicasaPy `Close` gombja sem).
fn bezaras(app: &AppWindow, kozos: &Kozos) {
    let gyenge = app.as_weak();
    let allapot = Rc::clone(&kozos.allapot);
    app.on_picasa_bezaras_kerve(move || {
        let Some(app) = gyenge.upgrade() else { return };
        if allapot.borrow().adat.bezaras_valasz().dialogus_lezarul {
            let mut allapot_mut = allapot.borrow_mut();
            let fuggoben = std::mem::take(&mut allapot_mut.fuggoben_levo_indulasi_ajanlat)
                && !allapot_mut.indulasi_ajanlat_halasztva;
            if fuggoben {
                javaslatokat_frissit(&app, &allapot_mut.javaslatok);
                frissit_felderitesi_felulet(&app, &allapot_mut);
                indulasi_ajanlatot_megnyit(&app, &mut allapot_mut);
            } else {
                app.set_picasa_dialog_open(false);
            }
        }
    });
}

fn halasztas(app: &AppWindow, kozos: &Kozos) {
    let gyenge = app.as_weak();
    let allapot = Rc::clone(&kozos.allapot);
    app.on_picasa_halasztas_kerve(move || {
        let Some(app) = gyenge.upgrade() else { return };
        let valasz = PicasaAtvetel::halasztas();
        app.set_picasa_feedback(SharedString::default());
        if valasz.dialogus_lezarul {
            app.set_picasa_dialog_open(false);
        }
        let mut allapot = allapot.borrow_mut();
        allapot.javaslatok.clear();
        allapot.indulasi_ajanlat_halasztva = true;
        allapot.fuggoben_levo_indulasi_ajanlat = false;
        indulasi_jelzot_ment(&mut allapot);
    });
}

fn atvetel(app: &AppWindow, kozos: &Kozos) {
    let gyenge = app.as_weak();
    let allapot = Rc::clone(&kozos.allapot);
    let ki = kozos.ki.clone();
    let fo_gyoker = kozos.fo_gyoker.clone();
    let gyorstar = kozos.gyorstar.clone();
    app.on_picasa_atvetel_kerve(move || {
        let Some(app) = gyenge.upgrade() else { return };
        let valasz = PicasaAtvetel::adopt(&allapot.borrow().javaslatok);
        if let Muvelet::FigyeltMappakatAtvesz(utak) = valasz.muvelet {
            inditsd_figyelt_mappak_menteset(ki.clone(), fo_gyoker.clone(), gyorstar.clone(), utak);
        }
        if valasz.dialogus_lezarul {
            app.set_picasa_dialog_open(false);
        }
    });
}

fn kijeloles(app: &AppWindow, kozos: &Kozos) {
    let gyenge = app.as_weak();
    let allapot = Rc::clone(&kozos.allapot);
    app.on_picasa_mappa_kijeloles_valtozott(move |index| {
        let Some(app) = gyenge.upgrade() else { return };
        if let Ok(index) = usize::try_from(index) {
            if let Some(mappa) = allapot.borrow_mut().javaslatok.get_mut(index) {
                mappa.kijelolve = !mappa.kijelolve;
            }
            javaslatokat_frissit(&app, &allapot.borrow().javaslatok);
        }
    });
}
