//! A kép helyi menüjének albumtagsága (#990): felvétel meglévő albumba és kivétel a
//! nyitott albumból, a PicasaPy útja szerint. Az írást a képtálca közös, sorrendtartó írója
//! végzi (`racs_felulet_talca`).

use std::cell::RefCell;
use std::path::PathBuf;
use std::rc::Rc;
use std::sync::mpsc::Sender;

use slint::{ComponentHandle, Model};

use super::racs_felulet::FeluletiEsemeny;
use crate::beallitas_tar::{BeallitasIro, KULCS_ALBUM_KIVETEL_KIHAGYASA};
use crate::felulet_generalt::BeallitasokAllapot;
use crate::keptalca::felulet::TalcaEsemeny;
use crate::mappalista_nezet::TaroltErtek;
use crate::racsmodell::Allapot;
use crate::{AppWindow, HelyiMenuAllapot};

#[path = "albummenu_felulet.rs"]
pub(crate) mod menu;

struct Bekotes {
    allapot: Rc<RefCell<Allapot>>,
    ki: Sender<FeluletiEsemeny>,
    iro: Option<Rc<BeallitasIro>>,
    varo: RefCell<Option<(Vec<PathBuf>, String, bool)>>,
}

thread_local! {
    static BEKOTES: RefCell<Option<Bekotes>> = const { RefCell::new(None) };
}

pub(crate) fn bekot(
    app: &AppWindow,
    allapot: Rc<RefCell<Allapot>>,
    ki: Sender<FeluletiEsemeny>,
    iro: Option<Rc<BeallitasIro>>,
) {
    BEKOTES.with(|bekotes| {
        *bekotes.borrow_mut() = Some(Bekotes {
            allapot,
            ki,
            iro,
            varo: RefCell::new(None),
        })
    });
    menu::bekot(app);
    let gyenge = app.as_weak();
    app.global::<HelyiMenuAllapot>()
        .on_album_kivetel_valasz(move |igen, kihagy| {
            let Some(app) = gyenge.upgrade() else { return };
            app.global::<HelyiMenuAllapot>()
                .set_album_kivetel_kerdes(false);
            let varo =
                BEKOTES.with(|b| b.borrow().as_ref().and_then(|b| b.varo.borrow_mut().take()));
            if let Some((utak, token, sorbol)) = varo {
                if igen {
                    if kihagy {
                        ne_kerdezzen_tobbet(&app);
                    }
                    if sorbol {
                        kuld_esemenyt(FeluletiEsemeny::SorbanAlltAlbumbolKivesz(token, utak));
                    } else {
                        kuld(TalcaEsemeny::AlbumbolKivesz(token, utak));
                    }
                } else if sorbol {
                    kuld_esemenyt(FeluletiEsemeny::SorbanAlltIrasKesz);
                }
            }
        });
}

/// A „Ne kérdezze meg újra” jelölő (PicasaPy `removeFromAlbum`): a beállítás azonnal él, és
/// a háttérben a beállításfájlba is bekerül.
fn ne_kerdezzen_tobbet(app: &AppWindow) {
    let beallitasok = app.global::<BeallitasokAllapot>();
    beallitasok.set_album_kivetel_kerdes_nelkul(true);
    beallitasok.set_p_album_kivetel_kerdes_nelkul(true);
    BEKOTES.with(|bekotes| {
        if let Some(iro) = bekotes.borrow().as_ref().and_then(|b| b.iro.as_ref()) {
            iro.ment(vec![(
                KULCS_ALBUM_KIVETEL_KIHAGYASA,
                TaroltErtek::Logikai(true),
            )]);
        }
    });
}

fn kijelolt_utak() -> Vec<PathBuf> {
    BEKOTES.with(|b| {
        b.borrow()
            .as_ref()
            .and_then(|b| b.allapot.try_borrow().ok().map(|a| a.kijelolt_utak()))
            .unwrap_or_default()
    })
}

/// A hozzáadás célképei: nézőben a látott kép, rácsban a kijelölés (PicasaPy `photoActionRows`).
fn celkepek(app: &AppWindow) -> Vec<PathBuf> {
    if !app.get_nezo_nyitva() {
        return kijelolt_utak();
    }
    BEKOTES.with(|b| {
        b.borrow()
            .as_ref()
            .and_then(|b| b.allapot.try_borrow().ok().map(|a| a.nezo_celkep_ut()))
            .flatten()
            .into_iter()
            .collect()
    })
}

/// Felvétel meglévő albumba a tálca „Albumhoz adás” útján: az index függő rekordja, a más
/// mappákban ismert mezők és a kilépéskor bevárt írás ott már megvan.
pub(crate) fn hozzaad(app: &AppWindow, token: &str) {
    if app.get_albumok().iter().any(|album| album.token == token) {
        kuld(TalcaEsemeny::AlbumhozAd(token.to_owned(), celkepek(app)));
    }
}

fn kuld_esemenyt(esemeny: FeluletiEsemeny) {
    BEKOTES.with(|b| {
        if let Some(bekotes) = &*b.borrow() {
            let _ = bekotes.ki.send(esemeny);
        }
    });
}

fn kuld(esemeny: TalcaEsemeny) {
    kuld_esemenyt(FeluletiEsemeny::Talca(esemeny));
}

pub(crate) fn kivesz(app: &AppWindow) {
    let token = app.get_aktiv_album().to_string();
    let utak = celkepek(app);
    if token.is_empty() || utak.is_empty() {
        return;
    }
    if app
        .global::<BeallitasokAllapot>()
        .get_album_kivetel_kerdes_nelkul()
    {
        kuld(TalcaEsemeny::AlbumbolKivesz(token, utak));
        return;
    }
    if app.global::<crate::AthelyezesAllapot>().get_mappa_mozog() {
        kuld_esemenyt(FeluletiEsemeny::AlbumbolKivetelKerelem(token, utak));
        return;
    }
    kivetel_kerdes_megnyit(app, token, utak, false);
}

/// A sorból indított albumból kivétel: kérdés nélkül azonnal visszaadja a kérést, különben
/// megnyitja a megerősítő ablakot a sorbeli jelzéssel (#1090).
pub(in crate::felulet) fn kivesz_sorbol(
    app: &AppWindow,
    token: String,
    utak: Vec<PathBuf>,
) -> Option<(String, Vec<PathBuf>)> {
    if token.is_empty() || utak.is_empty() {
        return None;
    }
    if app
        .global::<BeallitasokAllapot>()
        .get_album_kivetel_kerdes_nelkul()
    {
        return Some((token, utak));
    }
    kivetel_kerdes_megnyit(app, token, utak, true);
    None
}

fn kivetel_kerdes_megnyit(app: &AppWindow, token: String, utak: Vec<PathBuf>, sorbol: bool) {
    let (szoveg, gomb) = if utak.len() == 1 {
        (
            "Biztosan eltávolítja a kijelölt képet a jelenlegi albumból?".to_owned(),
            "Kép eltávolítása",
        )
    } else {
        (
            format!(
                "Biztosan eltávolítja a kijelölt {} képet a jelenlegi albumból?",
                utak.len()
            ),
            "Képek eltávolítása",
        )
    };
    BEKOTES.with(|bekotes| {
        if let Some(bekotes) = &*bekotes.borrow() {
            *bekotes.varo.borrow_mut() = Some((utak, token, sorbol));
        }
    });
    let helyi = app.global::<HelyiMenuAllapot>();
    helyi.set_album_kivetel_szoveg(szoveg.into());
    helyi.set_album_kivetel_gomb(gomb.into());
    helyi.set_album_kivetel_kerdes(true);
}

/// A kattintásos próba környezete: két kijelölt kép, egy meglévő album, bekötött kezelő; a
/// kérések a visszaadott csatornára érkeznek.
#[cfg(test)]
pub(crate) fn proba_kornyezet(app: &AppWindow) -> std::sync::mpsc::Receiver<FeluletiEsemeny> {
    let mut allapot = Allapot::uj(4, std::sync::Arc::new(crate::feladat::Sorban::uj()));
    allapot.fotok = ["a.jpg", "b.jpg"]
        .into_iter()
        .map(|nev| crate::tipusok::Foto {
            ut: PathBuf::from("proba").join(nev),
            meret: 1,
            mtime_ns: 0,
        })
        .collect();
    allapot.kijeloles_frissit(&[0, 1]);
    let (ki, be) = std::sync::mpsc::channel();
    bekot(app, Rc::new(RefCell::new(allapot)), ki, None);
    app.set_albumok(slint::ModelRc::new(slint::VecModel::from(vec![
        crate::AlbumElem {
            token: "alb-nyar".into(),
            nev: "Nyár".into(),
            db: 0,
            kulonleges: false,
            mutat_darab: true,
        },
    ])));
    be
}
