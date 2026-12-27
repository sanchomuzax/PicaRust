//! A képtálca felületi kötése: a rács kijelölésének tükre és a megtartott
//! képek együtt látszanak az alsó dobozban, ahogy a PicasaPy
//! `TrayScratchPanel.qml` mutatja. A tálca tartalma csak memóriában él,
//! fájlba és `.picasa.ini`-be nem íródik, kivéve az albumhoz adást, amely a
//! képek szakaszának `albums=` mezőjét bővül háttérszálon.

use std::cell::RefCell;
use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};
use std::rc::Rc;
use std::sync::mpsc::Sender;

use slint::{ComponentHandle, Image, ModelRc, SharedString, VecModel};

use super::{KepTalca, TalcaFoto};
use crate::felulet::racs_felulet::FeluletiEsemeny;
use crate::felulet_generalt::{KeptalcaAllapot, TalcaKep};
use crate::racsmodell::Allapot;
use crate::AppWindow;

thread_local! {
    static TALCA: RefCell<KepTalca> = RefCell::new(KepTalca::uj());
    /// A megtartott képek bélyegképe útvonal szerint, hogy mappaváltás után
    /// is a valódi bélyegkép látsszon, ne üres kép.
    static BELYEGKEPEK: RefCell<HashMap<PathBuf, Image>> = RefCell::new(HashMap::new());
    /// A rács legutóbbi kijelölése, a rácsból a tálcára ejtéséhez.
    static UTOLSO_KIJELOLES: RefCell<Vec<TalcaFoto>> = const { RefCell::new(Vec::new()) };
    /// Az album menü albumai: token és név párok.
    static ALBUMOK: RefCell<Vec<(String, String)>> = const { RefCell::new(Vec::new()) };
    /// A rács állapota a tálcára ejtés frissítéséhez.
    static ALLAPOT: RefCell<Option<Rc<RefCell<Allapot>>>> = const { RefCell::new(None) };
}

fn fotok(allapot: &Allapot, kijelolt: &[usize]) -> Vec<TalcaFoto> {
    kijelolt
        .iter()
        .filter_map(|&id| allapot.fotok.get(id))
        .map(|foto| {
            TalcaFoto::uj(
                foto.ut.clone(),
                matches!(foto.fajta(), Some(pr_scan::fajltipusok::Fajta::Video)),
            )
        })
        .collect()
}

fn frissit(app: &AppWindow, allapot: &Rc<RefCell<Allapot>>) {
    let mut allapot = allapot.borrow_mut();
    let modell: Vec<TalcaKep> = TALCA.with(|talca| {
        let talca = talca.borrow();
        let kijelolt: Vec<usize> = talca.talca_kijeloles().to_vec();
        talca
            .elemek()
            .iter()
            .enumerate()
            .map(|(index, elem)| {
                let kep = allapot
                    .fotok
                    .iter()
                    .position(|foto| foto.ut == elem.ut)
                    .map(|id| allapot.cella(id).kep)
                    .filter(|kep| kep.size().width > 0);
                let kep = match kep {
                    Some(kep) => {
                        BELYEGKEPEK.with(|tar| {
                            tar.borrow_mut().insert(elem.ut.clone(), kep.clone());
                        });
                        kep
                    }
                    None => BELYEGKEPEK
                        .with(|tar| tar.borrow().get(&elem.ut).cloned().unwrap_or_default()),
                };
                TalcaKep {
                    kep,
                    ut: elem.ut.to_string_lossy().into_owned().into(),
                    megtartott: elem.megtartott,
                    kijelolt: kijelolt.contains(&index),
                }
            })
            .collect()
    });
    let global = app.global::<KeptalcaAllapot>();
    global.set_kepek(ModelRc::new(VecModel::from(modell)));
    let nevek: Vec<SharedString> = ALBUMOK.with(|albumok| {
        albumok
            .borrow()
            .iter()
            .map(|(_, nev)| SharedString::from(nev.as_str()))
            .collect()
    });
    global.set_albumok(ModelRc::new(VecModel::from(nevek)));
}

/// A tálca tartalmának útvonalai, a műveletsor gombjaihoz.
pub(crate) fn talca_utak() -> Vec<PathBuf> {
    TALCA.with(|talca| talca.borrow().utak())
}

/// Igaz, ha a tálcán van kép.
pub(crate) fn van_talca_tartalom() -> bool {
    TALCA.with(|talca| !talca.borrow().ures())
}

/// Igaz, ha a pont a tálca dobozában van: alsó sáv, balra, az osztópontig tart.
pub(crate) fn talca_pontban(app: &AppWindow, x: f32, y: f32) -> bool {
    let ablak = app.window().size().to_logical(app.window().scale_factor());
    let osztopont = (ablak.width * 0.365).round();
    x >= 5.0 && x < osztopont - 15.0 && y >= ablak.height - 85.0 && y < ablak.height - 4.0
}

/// A rácsból a tálcára ejtett kijelölés megtartása.
pub(crate) fn ejtes_talcara(app: &AppWindow) {
    let kijelolt = UTOLSO_KIJELOLES.with(|lista| lista.borrow().clone());
    if kijelolt.is_empty() {
        return;
    }
    TALCA.with(|talca| talca.borrow_mut().megtart(&kijelolt));
    if let Some(allapot) = ALLAPOT.with(|tar| tar.borrow().clone()) {
        frissit(app, &allapot);
    }
}

/// Az albumhoz adás ini-írása: minden kép mappájának `.picasa.ini`
/// fájljában a kép szakasza `albums=` mezőjébe kerül a token, ha még nincs
/// benne. A csillagozott képek különleges tokenje a `star=yes` mezőt írja,
/// ahogy a program többi csillagozás útja. A hiba nem vész el: a hívó
/// megkapja és a hibasávon mutatja.
fn albumhoz_ad_szinkron(utak: &[PathBuf], token: &str) -> Result<(), String> {
    let mut mappak: HashMap<PathBuf, Vec<PathBuf>> = HashMap::new();
    for ut in utak {
        let mappa = ut
            .parent()
            .ok_or_else(|| format!("a kép mappája ismeretlen: {}", ut.display()))?;
        mappak
            .entry(mappa.to_path_buf())
            .or_default()
            .push(ut.clone());
    }
    for (mappa, kepek) in mappak {
        let ini = mappa.join(".picasa.ini");
        let _sajat = crate::sajat_iras::SajatIras::kezd(&ini);
        pr_ini::iras::dokumentum_frissit(&ini, true, |regi| {
            let mut dokumentum = regi.clone();
            for kep in &kepek {
                let Some(nev) = kep.file_name().map(|nev| nev.to_string_lossy()) else {
                    continue;
                };
                if token == "]star" {
                    dokumentum = dokumentum.ertek_beallitva(&nev, "star", "yes")?;
                    continue;
                }
                let meglevo: Vec<String> = dokumentum
                    .section(&nev)
                    .and_then(|szakasz| szakasz.get("albums"))
                    .unwrap_or("")
                    .split(',')
                    .filter(|elem| !elem.is_empty())
                    .map(str::to_owned)
                    .collect();
                if meglevo.iter().any(|elem| elem == token) {
                    continue;
                }
                let mut uj = meglevo;
                uj.push(token.to_owned());
                dokumentum = dokumentum.ertek_beallitva(&nev, "albums", &uj.join(","))?;
            }
            Ok(dokumentum)
        })
        .map_err(|hiba| format!("{}: {hiba}", ini.display()))?;
    }
    Ok(())
}

/// Az albumhoz adás háttérszálon; kész állapotban az albumlista és a tálca
/// frissül, hibánál a hibasáv mutatja az okot.
fn albumhoz_ad(
    app: &AppWindow,
    allapot: &Rc<RefCell<Allapot>>,
    oldalsav: &Rc<RefCell<crate::felulet::oldalsav_felulet::OldalsavKezelo>>,
    utak: Vec<PathBuf>,
    token: String,
) {
    let gyenge = app.as_weak();
    let allapot = Rc::clone(allapot);
    let oldalsav = Rc::clone(oldalsav);
    std::thread::spawn(move || {
        let eredmeny = albumhoz_ad_szinkron(&utak, &token);
        let _ = slint::invoke_from_event_loop(move || {
            let Some(app) = gyenge.upgrade() else { return };
            match eredmeny {
                Ok(()) => {
                    oldalsav.borrow().szinkronizal(&app);
                    frissit(&app, &allapot);
                }
                Err(hiba) => {
                    app.global::<crate::HibasavAllapot>()
                        .set_szoveg(format!("Albumhoz adás sikertelen: {hiba}").into());
                }
            }
        });
    });
}

/// A rács kijelölésének változásakor frissíti a tálca modelljét és kötéseit is.
pub(crate) fn szinkron(
    app: &AppWindow,
    allapot: &Rc<RefCell<Allapot>>,
    kijelolt: &[usize],
    oldalsav: &Rc<RefCell<crate::felulet::oldalsav_felulet::OldalsavKezelo>>,
    felulet_ki: &Sender<FeluletiEsemeny>,
) {
    // A menü sorrendje a PicasaPy szerint: Csillagozott képek, a saját
    // albumok, végül Új album.
    let mut albumok: Vec<(String, String)> =
        vec![("]star".to_owned(), "Csillagozott képek".to_owned())];
    albumok.extend(
        oldalsav
            .borrow()
            .albumok
            .albumlista
            .albumok()
            .iter()
            .filter(|sor| sor.tipus() == crate::albumlista::AlbumSorTipus::Felhasznaloi)
            .filter_map(|sor| {
                sor.nev()
                    .map(|nev| (sor.token().to_owned(), nev.to_owned()))
            }),
    );
    albumok.push(("]uj".to_owned(), "Új album...".to_owned()));
    let kijelolt_fotok = fotok(&allapot.borrow(), kijelolt);
    UTOLSO_KIJELOLES.with(|lista| *lista.borrow_mut() = kijelolt_fotok.clone());
    ALBUMOK.with(|lista| *lista.borrow_mut() = albumok);
    ALLAPOT.with(|tar| *tar.borrow_mut() = Some(Rc::clone(allapot)));
    TALCA.with(|talca| talca.borrow_mut().kijeloles_valtozik(&kijelolt_fotok));
    let global = app.global::<KeptalcaAllapot>();
    global.set_van_kijeloles(!kijelolt.is_empty());

    let gyenge = app.as_weak();
    let allapot2 = Rc::clone(allapot);
    global.on_kattintas(move |index, ctrl, shift| {
        if let Ok(index) = usize::try_from(index) {
            TALCA.with(|talca| talca.borrow_mut().talca_kattintas(index, ctrl, shift));
        }
        if let Some(app) = gyenge.upgrade() {
            frissit(&app, &allapot2);
        }
    });
    let gyenge = app.as_weak();
    let allapot2 = Rc::clone(allapot);
    let kijelolt = kijelolt.to_vec();
    global.on_megtartas(move || {
        let fotok = fotok(&allapot2.borrow(), &kijelolt);
        TALCA.with(|talca| talca.borrow_mut().megtart(&fotok));
        if let Some(app) = gyenge.upgrade() {
            frissit(&app, &allapot2);
        }
    });
    let gyenge = app.as_weak();
    global.on_urites_kerve(move || {
        if let Some(app) = gyenge.upgrade() {
            app.global::<KeptalcaAllapot>().set_urites_kerdes(true);
        }
    });
    let gyenge = app.as_weak();
    let allapot2 = Rc::clone(allapot);
    global.on_urites_valasz(move |igen| {
        if igen {
            TALCA.with(|talca| talca.borrow_mut().urites());
        }
        if let Some(app) = gyenge.upgrade() {
            app.global::<KeptalcaAllapot>().set_urites_kerdes(false);
            frissit(&app, &allapot2);
        }
    });
    let gyenge = app.as_weak();
    let allapot2 = Rc::clone(allapot);
    let oldalsav2 = Rc::clone(oldalsav);
    let ki2 = felulet_ki.clone();
    global.on_album_valasztva(move |index| {
        let token = usize::try_from(index).ok().and_then(|index| {
            ALBUMOK.with(|albumok| albumok.borrow().get(index).map(|(token, _)| token.clone()))
        });
        if let Some(token) = token {
            let utak = talca_utak();
            if token == "]uj" {
                // Az Új album a meglévő albumablakot nyitja, a tálca
                // képeivel kijelölve, hogy a célmappa helyes legyen.
                let _ = ki2.send(FeluletiEsemeny::TalcaParancs(8, utak));
            } else if !utak.is_empty() {
                if let Some(app) = gyenge.upgrade() {
                    albumhoz_ad(&app, &allapot2, &oldalsav2, utak, token);
                }
            }
        }
        if let Some(app) = gyenge.upgrade() {
            frissit(&app, &allapot2);
        }
    });
    let gyenge = app.as_weak();
    let allapot2 = Rc::clone(allapot);
    let ki2 = felulet_ki.clone();
    global.on_helyi_parancs(move |parancs| {
        // A menü sorrendje: megjelenítés, megtartás, eltávolítás,
        // forgatás jobbra és balra, megkeresés, tulajdonságok.
        match parancs {
            // Kijelölés megtartása: a rács kijelölését tartja meg, mint a
            // PicasaPy, nem az összes tálca elemet.
            1 => {
                let racs = UTOLSO_KIJELOLES.with(|lista| lista.borrow().clone());
                TALCA.with(|talca| talca.borrow_mut().megtart(&racs));
            }
            // Kijelölés eltávolítása: a tálca saját kijelölése dönt, ennek
            // hiányában a rács kijelöléséből is vesz ki.
            2 => {
                let racs = UTOLSO_KIJELOLES.with(|lista| lista.borrow().clone());
                TALCA.with(|talca| talca.borrow_mut().kijeloles_eltavolitasa(&racs));
            }
            // A többi pont a meglévő parancsokon megy, a tálca kijelölt
            // képeivel, kijelölés nélkül az egész tálca képeivel.
            0 | 3 | 4 | 5 | 7 => {
                let utak: Vec<PathBuf> = TALCA.with(|talca| {
                    let talca = talca.borrow();
                    let kijelolt: Vec<usize> = talca.talca_kijeloles().to_vec();
                    talca
                        .elemek()
                        .iter()
                        .enumerate()
                        .filter(|(hely, _)| kijelolt.is_empty() || kijelolt.contains(hely))
                        .map(|(_, elem)| elem.ut.clone())
                        .collect()
                });
                if !utak.is_empty() {
                    let _ = ki2.send(FeluletiEsemeny::TalcaParancs(parancs, utak));
                }
            }
            _ => {}
        }
        if let Some(app) = gyenge.upgrade() {
            frissit(&app, &allapot2);
        }
    });
    let ki = felulet_ki.clone();
    global.on_huzas_vege(move |index, x, y| {
        let utak: Vec<PathBuf> = TALCA.with(|talca| {
            let talca = talca.borrow();
            let kijelolt: Vec<usize> = talca.talca_kijeloles().to_vec();
            let _ = index;
            talca
                .elemek()
                .iter()
                .enumerate()
                .filter(|(hely, _)| kijelolt.contains(hely))
                .map(|(_, elem)| elem.ut.clone())
                .collect()
        });
        if !utak.is_empty() {
            let _ = ki.send(FeluletiEsemeny::TalcaHuzasVege(utak, x, y));
        }
    });
    frissit(app, allapot);
}

#[cfg(test)]
mod tesztek {
    use slint::platform::{PointerEventButton, WindowEvent};
    use slint::{ComponentHandle, LogicalPosition, Model};

    use super::*;
    use crate::felulet::racs_tesztek::Proba;

    fn esemeny(proba: &Proba, x: f32, y: f32, gomb: PointerEventButton, nyomva: bool) {
        let position = LogicalPosition::new(x, y);
        proba.app.window().dispatch_event(if nyomva {
            WindowEvent::PointerPressed {
                position,
                button: gomb,
            }
        } else {
            WindowEvent::PointerReleased {
                position,
                button: gomb,
            }
        });
    }

    fn kattint(proba: &Proba, x: f32, y: f32) {
        proba
            .app
            .window()
            .dispatch_event(WindowEvent::PointerMoved {
                position: LogicalPosition::new(x, y),
            });
        esemeny(proba, x, y, PointerEventButton::Left, true);
        esemeny(proba, x, y, PointerEventButton::Left, false);
    }

    fn szinkron_proba(proba: &Proba, kijelolt: &[usize]) {
        szinkron(
            &proba.app,
            &proba.kezelo.allapot,
            kijelolt,
            &proba.kezelo.oldalsav_kezelo,
            &proba.kezelo.felulet_ki,
        );
    }

    #[test]
    fn talca_mutatja_a_kijeloltet_es_egerrel_kijelolheto() -> Result<(), String> {
        let proba = Proba::uj(680)?;
        let global = proba.app.global::<KeptalcaAllapot>();
        szinkron_proba(&proba, &[0, 1]);
        assert_eq!(global.get_kepek().row_count(), 2);
        // Kattintás az első bélyegképre: a tálca saját kijelölése.
        kattint(&proba, 37.0, 627.0);
        let kepek: Vec<TalcaKep> = global.get_kepek().iter().collect();
        assert!(kepek[0].kijelolt, "a kattintás nem jelölte ki a tálcán");
        // A megtartás gomb után a rács kijelölése eltűnhet, a képek maradnak.
        kattint(&proba, 1000.0 * 0.365 - 24.0, 611.0);
        szinkron_proba(&proba, &[]);
        assert_eq!(global.get_kepek().row_count(), 2);
        let kepek: Vec<TalcaKep> = global.get_kepek().iter().collect();
        assert!(kepek.iter().all(|kep| kep.megtartott));
        Ok(())
    }

    #[test]
    fn talca_urites_kerdessel_es_albummenu() -> Result<(), String> {
        let proba = Proba::uj(680)?;
        proba
            .kezelo
            .oldalsav_kezelo
            .borrow_mut()
            .albumok
            .albumlista
            .uj_ures_album("proba-token".to_owned(), Some("Próba album".to_owned()));
        let global = proba.app.global::<KeptalcaAllapot>();
        szinkron_proba(&proba, &[0, 1]);
        // A + gomb album menüt nyit az album nevével.
        kattint(&proba, 1000.0 * 0.365 - 24.0, 660.0);
        assert!(global.get_album_menu_nyitva(), "az album menü nem nyílt meg");
        assert_eq!(global.get_albumok().row_count(), 3);
        // A menün kívüli kattintás zár.
        kattint(&proba, 500.0, 200.0);
        assert!(!global.get_album_menu_nyitva());
        // Az ürítés gomb kérdést nyit, a Mégse nem ürít.
        kattint(&proba, 1000.0 * 0.365 - 24.0, 633.0);
        assert!(
            global.get_urites_kerdes(),
            "az ürítés kérdése nem nyílt meg"
        );
        kattint(&proba, 500.0 + 60.0, 340.0 + 13.0);
        assert!(!global.get_urites_kerdes());
        assert_eq!(global.get_kepek().row_count(), 2);
        // Újra kérve az igen válasz az egész tálcát üríti.
        kattint(&proba, 1000.0 * 0.365 - 24.0, 633.0);
        assert!(global.get_urites_kerdes());
        kattint(&proba, 500.0 - 84.0, 340.0 + 13.0);
        assert!(!global.get_urites_kerdes());
        assert_eq!(global.get_kepek().row_count(), 0);
        Ok(())
    }

    #[test]
    fn talca_jobb_gombos_menu_es_huzas() -> Result<(), String> {
        let proba = Proba::uj(680)?;
        let global = proba.app.global::<KeptalcaAllapot>();
        szinkron_proba(&proba, &[0, 1]);
        // Jobb gomb a bélyegképen helyi menüt nyit.
        esemeny(&proba, 37.0, 627.0, PointerEventButton::Right, true);
        esemeny(&proba, 37.0, 627.0, PointerEventButton::Right, false);
        assert!(global.get_helyi_menu_nyitva(), "a helyi menü nem nyílt meg");
        // A menü második pontja a rács kijelölését tartja meg.
        kattint(&proba, 60.0, 627.0 - 192.0 + 24.0 + 12.0);
        assert!(!global.get_helyi_menu_nyitva());
        szinkron_proba(&proba, &[]);
        assert_eq!(global.get_kepek().row_count(), 2);
        // Húzás a kijelölt bélyegképről: felengedéskor nem kattintás történik.
        kattint(&proba, 37.0, 627.0);
        esemeny(&proba, 37.0, 627.0, PointerEventButton::Left, true);
        proba
            .app
            .window()
            .dispatch_event(WindowEvent::PointerMoved {
                position: LogicalPosition::new(200.0, 300.0),
            });
        esemeny(&proba, 200.0, 300.0, PointerEventButton::Left, false);
        assert_eq!(global.get_kepek().row_count(), 2);
        Ok(())
    }
    #[test]
    fn talca_albumhoz_adas_init_ir_es_hibat_jelez() -> Result<(), String> {
        let alap = std::env::temp_dir().join(format!("talca-967-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&alap);
        std::fs::create_dir_all(&alap).map_err(|h| h.to_string())?;
        let kep = alap.join("a.jpg");
        std::fs::write(&kep, b"x").map_err(|h| h.to_string())?;
        albumhoz_ad_szinkron(std::slice::from_ref(&kep), "proba-token")?;
        albumhoz_ad_szinkron(std::slice::from_ref(&kep), "]star")?;
        let ini = std::fs::read_to_string(alap.join(".picasa.ini")).map_err(|h| h.to_string())?;
        assert!(
            ini.contains("albums=proba-token"),
            "hiányzó albums mező: {ini}"
        );
        assert!(ini.contains("star=yes"), "hiányzó star mező: {ini}");
        // Hiba íráskor: a mappa helyén fájl áll, a hiba nem vész el.
        let rossz = alap.join("fajl").join("b.jpg");
        std::fs::write(alap.join("fajl"), b"x").map_err(|h| h.to_string())?;
        assert!(albumhoz_ad_szinkron(&[rossz], "proba-token").is_err());
        let _ = std::fs::remove_dir_all(&alap);
        Ok(())
    }

    #[test]
    fn talca_ctrl_shift_es_mappavaltas_kattintassal() -> Result<(), String> {
        let mut proba = Proba::ket_mappas()?;
        let global = proba.app.global::<KeptalcaAllapot>();
        szinkron_proba(&proba, &[0, 1, 2]);
        // Ctrl kattintás a második bélyegképre hozzáad, Shift a harmadikra
        // tartományt jelöl a tálcán.
        let ablak = proba.app.window();
        ablak.dispatch_event(WindowEvent::KeyPressed {
            text: slint::platform::Key::Control.into(),
        });
        kattint(&proba, 37.0 + 56.0, 627.0);
        ablak.dispatch_event(WindowEvent::KeyReleased {
            text: slint::platform::Key::Control.into(),
        });
        ablak.dispatch_event(WindowEvent::KeyPressed {
            text: slint::platform::Key::Shift.into(),
        });
        kattint(&proba, 37.0 + 112.0, 627.0);
        ablak.dispatch_event(WindowEvent::KeyReleased {
            text: slint::platform::Key::Shift.into(),
        });
        let kepek: Vec<TalcaKep> = global.get_kepek().iter().collect();
        assert!(
            kepek[1].kijelolt && kepek[2].kijelolt,
            "a Ctrl és Shift nem jelölt"
        );
        // A megtartás után valódi kattintás a második mappa sorára: a
        // megtartott képek a tálcán maradnak, bélyegképpel.
        kattint(&proba, 1000.0 * 0.365 - 24.0, 611.0);
        let sor = proba
            .app
            .get_mappak()
            .iter()
            .position(|elem| elem.ut.as_str() == "masodik")
            .ok_or("nincs masodik mappa sor")?;
        let y = proba.app.get_mappafejlec_y() + 22.0 + sor as f32 * 22.0 + 11.0;
        kattint(&proba, 100.0, y);
        proba.kezelo.utem(&proba.app);
        assert_eq!(global.get_kepek().row_count(), 3);
        Ok(())
    }

    #[test]
    fn talca_huzas_mappafele_kerest_kuld() -> Result<(), String> {
        let proba = Proba::uj(680)?;
        let (ki, be) = std::sync::mpsc::channel();
        szinkron(
            &proba.app,
            &proba.kezelo.allapot,
            &[0, 1],
            &proba.kezelo.oldalsav_kezelo,
            &ki,
        );
        // Kijelölés nélkül a bélyegkép nem húzható.
        esemeny(&proba, 37.0, 627.0, PointerEventButton::Left, true);
        proba
            .app
            .window()
            .dispatch_event(WindowEvent::PointerMoved {
                position: LogicalPosition::new(100.0, 200.0),
            });
        esemeny(&proba, 100.0, 200.0, PointerEventButton::Left, false);
        assert!(
            be.try_recv().is_err(),
            "kijelöletlen kép húzása kérést küldött"
        );
        // Kijelölt képpel a mappasor fölé ejtve áthelyezési kérés születik.
        kattint(&proba, 37.0, 627.0);
        esemeny(&proba, 37.0, 627.0, PointerEventButton::Left, true);
        proba
            .app
            .window()
            .dispatch_event(WindowEvent::PointerMoved {
                position: LogicalPosition::new(100.0, 200.0),
            });
        esemeny(&proba, 100.0, 200.0, PointerEventButton::Left, false);
        match be.try_recv() {
            Ok(FeluletiEsemeny::TalcaHuzasVege(utak, _, _)) => {
                assert_eq!(utak.len(), 1);
            }
            _ => return Err("nem született áthelyezési kérés".to_owned()),
        }
        Ok(())
    }
}
