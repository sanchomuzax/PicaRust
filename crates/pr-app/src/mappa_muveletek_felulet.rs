//! A mappa menüpontjainak bekötése a főablakba (#942, #986): a két kérdés, a lomtárba helyezés
//! szála, a bélyegképfrissítés és a névcímke-keresés indítása.

use std::path::{Path, PathBuf};
use std::sync::mpsc::Sender;

use slint::{ComponentHandle, Model};

use crate::felulet::kereses_felulet::kereses_aktiv;
use crate::felulet::racs_felulet::FeluletiEsemeny;
use crate::felulet_generalt::{MappaMuveletAllapot, MappaParbeszedFajta};
use crate::lemezen_megkeres_felulet::megnyitott_mappa;
use crate::mappa_muveletek::{
    eltavolitas_kerdese, menu_muvelet, torles_kerdese, MappaCel, MappaEsemeny, MappaMuvelet,
    MenuAllapot,
};
use crate::{gyujtemeny_lista, AppWindow, GyujtemenyAllapot, HelyiMenuAllapot};

pub(crate) fn bekot(app: &AppWindow, felulet_ki: &Sender<FeluletiEsemeny>) {
    bekot_kukaval(app, felulet_ki, None);
}

/// `teszt_kuka`: a próbák saját kukája; a program a rendszer Lomtárát használja (`None`).
pub(crate) fn bekot_kukaval(
    app: &AppWindow,
    felulet_ki: &Sender<FeluletiEsemeny>,
    teszt_kuka: Option<PathBuf>,
) {
    let allapot = app.global::<MappaMuveletAllapot>();
    let (gyenge, ki) = (app.as_weak(), felulet_ki.clone());
    allapot.on_menu(move |azonosito| {
        if let Some(app) = gyenge.upgrade() {
            menu(&app, &ki, &azonosito);
        }
    });
    let (gyenge, ki) = (app.as_weak(), felulet_ki.clone());
    allapot.on_ujraolvasas(move || {
        // az F5 a PicasaPy `currentFolder` értékét nézi: becsukott ágnál
        // is a megőrzött mappa olvasódik újra (#1001)
        let cel = gyenge
            .upgrade()
            .and_then(|app| crate::felulet::mappa_rendezes_felulet::cel_mappa(&app, false));
        if let Some(ut) = cel {
            // a fogadó csak a program bezárásakor hiányzik
            drop(ki.send(FeluletiEsemeny::Mappa(MappaEsemeny::Ujraolvasas(ut))));
        }
    });
    let (gyenge, ki) = (app.as_weak(), felulet_ki.clone());
    allapot.on_elfogad(move || {
        if let Some(app) = gyenge.upgrade() {
            elfogad(&app, &ki, teszt_kuka.clone());
        }
    });
}

/// A mappamenü tételeihez szükséges programállapot.
pub(crate) fn menu_allapot(app: &AppWindow) -> MenuAllapot {
    let megnyitott = usize::try_from(app.get_aktiv_mappa())
        .ok()
        .and_then(|sor| app.get_mappak().row_data(sor))
        .filter(|elem| elem.fajta == "folder");
    let helyi = app.global::<HelyiMenuAllapot>();
    MenuAllapot {
        mappa_nyitva: megnyitott.is_some(),
        album: !app.get_aktiv_album().is_empty(),
        kereses: kereses_aktiv(app),
        rejtett: megnyitott
            .is_some_and(|elem| gyujtemeny_lista::rejtett_besorolas(&elem.kategoria)),
        helyi_mappa: !helyi.get_mappa_ut().is_empty() && !helyi.get_mappa_gyujtemeny_fejlec(),
    }
}

fn menu(app: &AppWindow, ki: &Sender<FeluletiEsemeny>, azonosito: &str) {
    let Some((muvelet, cel)) = menu_muvelet(azonosito) else {
        return;
    };
    if !menu_allapot(app).engedelyezett(muvelet, cel) {
        return;
    }
    if muvelet == MappaMuvelet::Frissites && cel == MappaCel::Megnyitott {
        drop(ki.send(FeluletiEsemeny::Mappa(MappaEsemeny::TeljesFrissites)));
        return;
    }
    let ut = match cel {
        MappaCel::HelyiMenu => {
            PathBuf::from(app.global::<HelyiMenuAllapot>().get_mappa_ut().as_str())
        }
        MappaCel::Megnyitott => match megnyitott_mappa(app) {
            Some(ut) => ut,
            None => return,
        },
    };
    match muvelet {
        MappaMuvelet::Torles => kerdez(app, &ut, MappaParbeszedFajta::Torles, torles_kerdese(&ut)),
        MappaMuvelet::Eltavolitas => kerdez(
            app,
            &ut,
            MappaParbeszedFajta::Eltavolitas,
            eltavolitas_kerdese(&ut),
        ),
        MappaMuvelet::Elrejtes | MappaMuvelet::Megjelenites => {
            app.global::<GyujtemenyAllapot>().invoke_rejtes(
                ut.to_string_lossy().as_ref().into(),
                muvelet == MappaMuvelet::Elrejtes,
            )
        }
        MappaMuvelet::Frissites => {
            // a fogadó csak a program bezárásakor hiányzik
            drop(ki.send(FeluletiEsemeny::Mappa(MappaEsemeny::BelyegFrissites(ut))));
        }
        MappaMuvelet::Nevcimkek => {
            drop(ki.send(FeluletiEsemeny::Mappa(MappaEsemeny::Nevcimkek(ut))));
        }
    }
}

fn kerdez(app: &AppWindow, ut: &Path, fajta: MappaParbeszedFajta, kerdes: String) {
    let allapot = app.global::<MappaMuveletAllapot>();
    allapot.set_ut(ut.to_string_lossy().as_ref().into());
    allapot.set_kerdes(kerdes.into());
    allapot.set_parbeszed(fajta);
}

fn elfogad(app: &AppWindow, ki: &Sender<FeluletiEsemeny>, teszt_kuka: Option<PathBuf>) {
    let allapot = app.global::<MappaMuveletAllapot>();
    let fajta = allapot.get_parbeszed();
    let ut = PathBuf::from(allapot.get_ut().as_str());
    allapot.set_parbeszed(MappaParbeszedFajta::Nincs);
    match fajta {
        MappaParbeszedFajta::Torles => {
            drop(ki.send(FeluletiEsemeny::Mappa(MappaEsemeny::Torles(ut, teszt_kuka))));
        }
        MappaParbeszedFajta::Eltavolitas => {
            drop(ki.send(FeluletiEsemeny::Mappa(MappaEsemeny::Eltavolitas(ut))));
        }
        MappaParbeszedFajta::Nincs => {}
    }
}
