//! A képtáron kívüli mappák helyi menüje (#904): a besorolást háttérszál olvassa a mappa
//! `.picasa.ini` fájljából, a menü a válasz után nyílik.

use std::cell::{Cell, RefCell};
use std::path::PathBuf;
#[cfg(test)]
use std::sync::atomic::AtomicUsize;
use std::sync::{mpsc, OnceLock};

use slint::ComponentHandle;

use super::mappa_menut_nyit;
use crate::{AppWindow, HelyiMenuAllapot, MenuAllapot};

const KATEGORIA_OLVASASI_HIBA: &str = "\0";
#[cfg(test)]
static KATEGORIA_MUNKAS_SZALAK: AtomicUsize = AtomicUsize::new(0);

#[derive(Clone, Debug, PartialEq)]
struct KategoriaMenuPillanat {
    ut: String,
    fejlec: bool,
    aktiv_album: String,
    fa_nezet: bool,
    racs_gorgetes: f32,
    oldalsav_gorgetes: f32,
    albumlista_gorgetes: f32,
}

impl KategoriaMenuPillanat {
    fn mostani(app: &AppWindow) -> Self {
        let helyi = app.global::<HelyiMenuAllapot>();
        Self {
            ut: helyi.get_mappa_ut().to_string(),
            fejlec: helyi.get_mappa_gyujtemeny_fejlec(),
            aktiv_album: app.get_aktiv_album().to_string(),
            fa_nezet: app.get_fa_nezet(),
            racs_gorgetes: app.get_gorgetes(),
            oldalsav_gorgetes: app.get_oldalsav_gorgetes(),
            albumlista_gorgetes: app.get_albumlista_gorgetes(),
        }
    }
}

struct KategoriaKeres {
    sorszam: u64,
    ut: String,
    x: f32,
    y: f32,
    pillanat: KategoriaMenuPillanat,
    valasz_ki: mpsc::Sender<KategoriaValasz>,
}

pub(super) struct KategoriaValasz {
    sorszam: u64,
    ut: String,
    x: f32,
    y: f32,
    pillanat: KategoriaMenuPillanat,
    kategoria: Result<Option<String>, String>,
}

type KategoriaCsatorna = mpsc::Sender<KategoriaKeres>;

thread_local! {
    static KULSO_MAPPA_MENU_SORSZAM: Cell<u64> = const { Cell::new(0) };
    static KATEGORIA_VALASZ_BE: RefCell<Option<mpsc::Receiver<KategoriaValasz>>> = const { RefCell::new(None) };
}

fn kategoria_valaszok() -> &'static KategoriaCsatorna {
    static VALASZOK: OnceLock<KategoriaCsatorna> = OnceLock::new();
    VALASZOK.get_or_init(|| {
        #[cfg(test)]
        KATEGORIA_MUNKAS_SZALAK.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
        let (keres_ki, keres_be) = mpsc::channel::<KategoriaKeres>();
        std::thread::spawn(move || {
            while let Ok(keres) = keres_be.recv() {
                let ini = PathBuf::from(&keres.ut).join(".picasa.ini");
                let kategoria = pr_ini::iras::betolt_vagy_ures(&ini)
                    .map(|dokumentum| pr_ini::folder_category::read_folder_category(&dokumentum))
                    .map_err(|hiba| hiba.to_string());
                // ha a kérő ablak közben bezárult, a szál a többi kérést még kiszolgálja
                let _ = keres.valasz_ki.send(KategoriaValasz {
                    sorszam: keres.sorszam,
                    ut: keres.ut,
                    x: keres.x,
                    y: keres.y,
                    pillanat: keres.pillanat,
                    kategoria,
                });
            }
        });
        keres_ki
    })
}

fn kategoria_valasz_ervenyes(
    app: &AppWindow,
    valasz: &KategoriaValasz,
    jelenlegi_sorszam: u64,
) -> bool {
    jelenlegi_sorszam == valasz.sorszam
        && KategoriaMenuPillanat::mostani(app) == valasz.pillanat
        && app.global::<MenuAllapot>().get_nyitott() == -1
}

fn kategoria_olvasas_utan(kategoria: Result<Option<String>, String>) -> String {
    match kategoria {
        Ok(kategoria) => kategoria.unwrap_or_default(),
        Err(hiba) => {
            crate::naplo(&format!(
                "külső mappa besorolásának olvasása nem sikerült: {hiba}"
            ));
            KATEGORIA_OLVASASI_HIBA.to_owned()
        }
    }
}

fn kulso_menu_sorszam() -> u64 {
    KULSO_MAPPA_MENU_SORSZAM.with(Cell::get)
}

pub(crate) fn kulso_menu_kattintas_tortent() -> u64 {
    KULSO_MAPPA_MENU_SORSZAM.with(|sorszam| {
        let uj = sorszam.get().wrapping_add(1);
        sorszam.set(uj);
        uj
    })
}

/// A válaszok csatornája a felület szálára; a küldő végét a menükérés viszi tovább.
pub(super) fn bekot() -> mpsc::Sender<KategoriaValasz> {
    let (valasz_ki, valasz_be) = mpsc::channel();
    KATEGORIA_VALASZ_BE.with(|valaszok| *valaszok.borrow_mut() = Some(valasz_be));
    valasz_ki
}

/// A mappa besorolásának olvasását kéri; a menü a válasz után nyílik.
pub(super) fn olvasast_ker(
    app: &AppWindow,
    sorszam: u64,
    ut: String,
    (x, y): (f32, f32),
    valasz_ki: &mpsc::Sender<KategoriaValasz>,
) {
    let keres = KategoriaKeres {
        sorszam,
        ut,
        x,
        y,
        pillanat: KategoriaMenuPillanat::mostani(app),
        valasz_ki: valasz_ki.clone(),
    };
    let _ = kategoria_valaszok().send(keres);
}

pub(crate) fn utem(app: &AppWindow) {
    let valaszok = KATEGORIA_VALASZ_BE.with(|be| {
        be.borrow()
            .as_ref()
            .map(|be| be.try_iter().collect::<Vec<_>>())
            .unwrap_or_default()
    });
    for valasz in valaszok {
        if !kategoria_valasz_ervenyes(app, &valasz, kulso_menu_sorszam()) {
            continue;
        }
        let helyi = app.global::<HelyiMenuAllapot>();
        if helyi.get_mappa_ut() != valasz.ut {
            continue;
        }
        // olvasási hibánál a sor korábban megismert besorolása marad
        let ismert = !helyi.get_mappa_kategoria().is_empty();
        if valasz.kategoria.is_ok() || !ismert {
            let kategoria = kategoria_olvasas_utan(valasz.kategoria);
            helyi.set_mappa_kategoria(kategoria.into());
        }
        mappa_menut_nyit(app, valasz.x, valasz.y);
    }
}

#[cfg(test)]
#[path = "helyimenu_felulet_kulso_mappa_tesztek.rs"]
mod kulso_mappa_tesztek;
