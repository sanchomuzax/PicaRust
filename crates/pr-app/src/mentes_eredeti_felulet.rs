//! A "Mentés" felülete (#872): Fájl ▸ Mentés, Ctrl+S és a mappafejléc lemez gombja. Mérce a
//! PicasaPy `SaveDialogs.qml`, `app/save_rows.py` és `app/save_progress.py` modulja. Minden
//! lemezművelet egyetlen háttérszálon fut, a felület közben használható.

use std::cell::RefCell;
use std::path::PathBuf;
use std::rc::Rc;
use std::sync::mpsc::{self, Receiver, Sender};
use std::time::{Duration, Instant};

use slint::{ComponentHandle, Timer, TimerMode};

use crate::beallitas_tar::{ertek, BeallitasIro};
use crate::mappalista_nezet::TaroltErtek;
use crate::mentes_masolat::eredeti::{kep_mentese, kirajzolhatatlanok, mentendok, Hiba};
use crate::mentes_masolat::MentesOrzo;
use crate::racsmodell::Allapot;
use crate::szerkeszto_munkas::SzerkesztoMunkas;
use crate::{AppWindow, HibasavAllapot, MentesAllapot};

/// A PicasaPy `confirm/DoNotAskFileSave/remember` kulcsa.
pub(crate) const KULCS_MENTES_NEM_KERDEZ: &str = "confirm/DoNotAskFileSave/remember";

/// A két mentés (másolat és eredeti) időzítői; a program futásáig élnek.
pub(crate) type Orzok = (MentesOrzo, Timer);

const UZENET_LEMEZ: &str = "Lemezhiba miatt nem lehetséges az összes fájl mentése. Lehet, \
    hogy a lemez megtelt vagy írásvédett.";
const UZENET_FORMATUM: &str = "Fájlformázási hiba miatt a fájl nem menthető.";

enum Keres {
    /// Van-e a célok között mentendő (a menüpont engedélye).
    Proba(Vec<PathBuf>),
    /// A kérés előtti vizsgálat: melyik kép mentendő, és kell-e kérdezni.
    Vizsgalat(Vec<PathBuf>),
    Mentes(Vec<PathBuf>),
}

enum Valasz {
    Proba(bool),
    Vizsgalva {
        utak: Vec<PathBuf>,
        ismeretlen: Vec<String>,
        nem_kerdez: bool,
    },
    Kesz {
        mentett: Vec<PathBuf>,
        hibak: Vec<(PathBuf, Hiba)>,
    },
}

fn munkas_szal(
    be: Receiver<Keres>,
    ki: Sender<Valasz>,
    gyorstar: Option<PathBuf>,
    szerkeszto: Option<SzerkesztoMunkas>,
) {
    // a szerkesztő még sorban álló ini-írása előbb kerüljön lemezre
    let bevarva = || {
        szerkeszto
            .as_ref()
            .and_then(|sz| sz.varj_kilepeskor(Duration::from_secs(10)))
            != Some(false)
    };
    for keres in be {
        let valasz = match keres {
            Keres::Proba(utak) => Valasz::Proba(!mentendok(&utak).is_empty()),
            Keres::Vizsgalat(utak) => {
                bevarva();
                let utak = mentendok(&utak);
                let tarolt = gyorstar
                    .as_deref()
                    .and_then(|g| ertek(g, KULCS_MENTES_NEM_KERDEZ));
                Valasz::Vizsgalva {
                    ismeretlen: kirajzolhatatlanok(&utak),
                    nem_kerdez: tarolt.as_deref() == Some("true"),
                    utak,
                }
            }
            Keres::Mentes(utak) => {
                let friss_ini = bevarva();
                let (mut mentett, mut hibak) = (Vec::new(), Vec::new());
                for ut in utak {
                    let eredmeny = if friss_ini {
                        std::panic::catch_unwind(|| kep_mentese(&ut)).unwrap_or(Err(Hiba::Formatum))
                    } else {
                        Err(Hiba::Lemez(2))
                    };
                    match eredmeny {
                        Ok(()) => mentett.push(ut),
                        Err(hiba) => hibak.push((ut, hiba)),
                    }
                }
                Valasz::Kesz { mentett, hibak }
            }
        };
        if ki.send(valasz).is_err() {
            break;
        }
    }
}

/// A PicasaPy hibaüzenete; hibaáganként egy, a lemezhibánál az első fájl nevével.
fn hibauzenetek(hibak: &[(PathBuf, Hiba)]) -> Vec<String> {
    let lemez = hibak.iter().find_map(|(ut, hiba)| match hiba {
        Hiba::Lemez(kod) => {
            let nev = ut.file_name().unwrap_or_default().to_string_lossy();
            Some(format!("{UZENET_LEMEZ}\n\n{nev}\nhiba({kod})"))
        }
        Hiba::Formatum => None,
    });
    let formatum = hibak
        .iter()
        .any(|(_, hiba)| *hiba == Hiba::Formatum)
        .then(|| UZENET_FORMATUM.to_owned());
    lemez.into_iter().chain(formatum).collect()
}

/// A kérdés és a mentés állapota a felület szálán.
#[derive(Default)]
struct Sor {
    /// A kérdésre váró képek.
    varakozo: Vec<PathBuf>,
    /// A még meg nem mutatott hibaüzenetek.
    hibak: Vec<String>,
    /// Vizsgálat, kérdés vagy mentés fut: új kérés nem indul.
    foglalt: bool,
    nem_kerdez: bool,
    proba_fut: bool,
    probalt: Vec<PathBuf>,
}

fn kovetkezo_hiba(app: &AppWindow, sor: &mut Sor) {
    if sor.hibak.is_empty() {
        sor.foglalt = false;
        return;
    }
    let ablak = app.global::<MentesAllapot>();
    ablak.set_cim("Hiba".into());
    ablak.set_szoveg(sor.hibak.remove(0).into());
    ablak.set_parbeszed(3);
}

fn mentes_inditasa(app: &AppWindow, sor: &mut Sor, ki: &Sender<Keres>) {
    let utak = std::mem::take(&mut sor.varakozo);
    if ki.send(Keres::Mentes(utak)).is_ok() {
        app.global::<HibasavAllapot>().set_mentes_haladas(true);
    } else {
        sor.foglalt = false;
    }
}

/// Nézőben a látott kép, a rácsban a kijelölés.
fn celpontok(app: &AppWindow, allapot: &RefCell<Allapot>) -> Option<Vec<PathBuf>> {
    let allapot = allapot.try_borrow().ok()?;
    Some(if app.get_nezo_nyitva() {
        let nezett = allapot.nezett.and_then(|id| allapot.fotok.get(id));
        nezett.map(|foto| foto.ut.clone()).into_iter().collect()
    } else {
        allapot.kijelolt_utak()
    })
}

/// Mindkét mentés bekötése.
pub(crate) fn bekot(
    app: &AppWindow,
    allapot: &Rc<RefCell<Allapot>>,
    (iro, szerkeszto): (Option<Rc<BeallitasIro>>, Option<SzerkesztoMunkas>),
) -> Orzok {
    let masolat = crate::mentes_masolat::bekot(app, allapot);
    let (keres_ki, keres_be) = mpsc::channel();
    let (valasz_ki, valasz_be) = mpsc::channel();
    let gyorstar = iro.as_deref().map(|iro| iro.mappa().to_path_buf());
    let szal = std::thread::Builder::new()
        .name("mentes-eredeti".into())
        .spawn(move || munkas_szal(keres_be, valasz_ki, gyorstar, szerkeszto));
    if let Err(hiba) = szal {
        crate::naplo(&format!("a mentés szála nem indult el: {hiba}"));
    }
    let sor = Rc::new(RefCell::new(Sor::default()));
    let ablak = app.global::<MentesAllapot>();

    let vizsgal = {
        let (sor, ki) = (Rc::clone(&sor), keres_ki.clone());
        Rc::new(move |utak: Vec<PathBuf>| {
            let mut sor = sor.borrow_mut();
            if !sor.foglalt && !utak.is_empty() {
                sor.foglalt = ki.send(Keres::Vizsgalat(utak)).is_ok();
            }
        })
    };
    let (gyenge, a, v) = (app.as_weak(), Rc::clone(allapot), Rc::clone(&vizsgal));
    ablak.on_kerve(move || {
        let Some(app) = gyenge.upgrade() else { return };
        v(celpontok(&app, &a).unwrap_or_default());
    });
    let a = Rc::clone(allapot);
    ablak.on_mappa_mentese_kerve(move |mappa| {
        let utak = usize::try_from(mappa)
            .ok()
            .and_then(|mappa| Some(a.try_borrow().ok()?.csoport_utjai(mappa)));
        vizsgal(utak.unwrap_or_default());
    });
    let a = Rc::clone(allapot);
    ablak.on_mappa_mentendo(move |mappa, _valtozat| {
        usize::try_from(mappa).is_ok_and(|mappa| {
            a.try_borrow()
                .is_ok_and(|a| a.csoportban_van_szerkesztett(mappa))
        })
    });

    let (gyenge, s, ki) = (app.as_weak(), Rc::clone(&sor), keres_ki.clone());
    ablak.on_valasz(move |mentes, nem_kerdez| {
        let Some(app) = gyenge.upgrade() else { return };
        let ablak = app.global::<MentesAllapot>();
        let lap = ablak.get_parbeszed();
        ablak.set_parbeszed(0);
        let mut sor = s.borrow_mut();
        match lap {
            3 => kovetkezo_hiba(&app, &mut sor),
            1 | 2 if mentes => {
                // a PicasaPy csak a Mentéssel együtt jegyzi meg a jelölőt
                if lap == 1 && nem_kerdez {
                    sor.nem_kerdez = true;
                    if let Some(iro) = iro.as_deref() {
                        iro.ment(vec![(KULCS_MENTES_NEM_KERDEZ, TaroltErtek::Logikai(true))]);
                    }
                }
                mentes_inditasa(&app, &mut sor, &ki);
            }
            _ => {
                sor.varakozo.clear();
                sor.foglalt = false;
            }
        }
    });

    let (gyenge, allapot) = (app.as_weak(), Rc::clone(allapot));
    let mut probalva = Instant::now();
    let idozito = Timer::default();
    idozito.start(TimerMode::Repeated, Duration::from_millis(30), move || {
        let Some(app) = gyenge.upgrade() else { return };
        let ablak = app.global::<MentesAllapot>();
        let mut sor = sor.borrow_mut();
        while let Ok(valasz) = valasz_be.try_recv() {
            match valasz {
                Valasz::Proba(van) => {
                    sor.proba_fut = false;
                    ablak.set_van_mentendo(van && !sor.probalt.is_empty());
                }
                Valasz::Vizsgalva {
                    utak,
                    ismeretlen,
                    nem_kerdez,
                } => {
                    let tobb = utak.len() > 1;
                    sor.varakozo = utak;
                    if sor.varakozo.is_empty() {
                        sor.foglalt = false;
                    } else if !ismeretlen.is_empty() {
                        // ezt a kérdést a jelölő sem némítja el: itt vész el beállítás
                        ablak.set_cim("Mentés".into());
                        ablak.set_szoveg(kirajzolhatatlan_szoveg(&ismeretlen).into());
                        ablak.set_parbeszed(2);
                    } else if nem_kerdez || sor.nem_kerdez {
                        mentes_inditasa(&app, &mut sor, &keres_ki);
                    } else {
                        ablak.set_cim("Mentés".into());
                        ablak.set_szoveg("Lemezre menti a módosításokat?".into());
                        ablak.set_masodik_sor(
                            if tobb {
                                "A program biztonsági másolatot készít ezekről a fájlokról."
                            } else {
                                "A program biztonsági másolatot készít erről a fájlról."
                            }
                            .into(),
                        );
                        ablak.set_ne_kerdezzen(false);
                        ablak.set_parbeszed(1);
                    }
                }
                Valasz::Kesz { mentett, hibak } => {
                    app.global::<HibasavAllapot>().set_mentes_haladas(false);
                    ablak.set_valtozat(ablak.get_valtozat().wrapping_add(1));
                    nezett_ujratoltese(&app, &allapot, &mentett);
                    sor.hibak = hibauzenetek(&hibak);
                    kovetkezo_hiba(&app, &mut sor);
                }
            }
        }
        // a célképek ini-jét háttérszál olvassa; változó célnál hamarabb, különben ritkán
        if !sor.proba_fut && probalva.elapsed() >= Duration::from_millis(200) {
            if let Some(celok) = celpontok(&app, &allapot) {
                if celok != sor.probalt || probalva.elapsed() >= Duration::from_secs(1) {
                    probalva = Instant::now();
                    sor.probalt.clone_from(&celok);
                    if celok.is_empty() {
                        ablak.set_van_mentendo(false);
                    } else {
                        sor.proba_fut = keres_ki.send(Keres::Proba(celok)).is_ok();
                    }
                }
            }
        }
    });
    (masolat, idozito)
}

fn kirajzolhatatlan_szoveg(nevek: &[String]) -> String {
    format!(
        "Ezeken a képeken olyan szerkesztés van, amit a PicaRust még nem tud megjeleníteni: {}\n\n\
         A mentés ezek nélkül írja ki a képet, és a beállítások elvesznek. Ez nem vonható vissza.",
        nevek.join(", ")
    )
}

/// A nézőben látott, most mentett kép újratöltése: a szerkesztő a régi láncot tartaná.
fn nezett_ujratoltese(app: &AppWindow, allapot: &RefCell<Allapot>, mentett: &[PathBuf]) {
    if !app.get_nezo_nyitva() {
        return;
    }
    let id = allapot.try_borrow().ok().and_then(|a| {
        a.nezett
            .filter(|&id| a.fotok.get(id).is_some_and(|f| mentett.contains(&f.ut)))
    });
    if let Some(id) = id.and_then(|id| i32::try_from(id).ok()) {
        app.invoke_kep_megnyitva(id);
    }
}
