//! A menütétel nélküli, ablakszintű gyorsbillentyűk végrehajtása (#1001): ugrás a keresőbe
//! (Ctrl+F, F3), teljes képernyő (F11), jobb oldali fiók (Ctrl+0), a megnyitott mappa
//! újraolvasása (F5). A kötések hatókörét és tiltását a `gyorsbill` tábla adja.

use std::cell::RefCell;
use std::time::Duration;

use slint::{ComponentHandle, Timer, TimerMode};

use crate::felulet::kereses_felulet::kereses_aktiv;
use crate::felulet_generalt::{BalFiokAllapot, KeresoAllapot, MappaMuveletAllapot};
use crate::gyorsbill::{Allapot, ParancsAzonosito};
use crate::{AppWindow, MenuAllapot};

/// Az ablakszintű billentyűparancs.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AblakParancs {
    KeresobeUgras,
    TeljesKepernyo,
    JobbFiok,
    BalFiok,
    MappaFrissites,
}

/// A kötés ablakszintű parancsa; a többi azonosítónak nincs.
pub(super) fn parancs(azonosito: ParancsAzonosito) -> Option<AblakParancs> {
    match azonosito {
        ParancsAzonosito::Keresogomb => Some(AblakParancs::KeresobeUgras),
        ParancsAzonosito::TeljesKepernyoValtas => Some(AblakParancs::TeljesKepernyo),
        ParancsAzonosito::JobbFiokValtas => Some(AblakParancs::JobbFiok),
        ParancsAzonosito::BalFiokValtas => Some(AblakParancs::BalFiok),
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
        // Ctrl+9 a nézőben (PicasaPy `toggleEditorDrawer`): a bal fiók kapcsol
        AblakParancs::BalFiok => {
            let fiok = app.global::<BalFiokAllapot>();
            fiok.set_nyitva(!fiok.get_nyitva());
            fiok.invoke_kapcsolva(fiok.get_nyitva());
        }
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

/// A menüből indított keresés (PicasaPy `SearchGridKeys.beir`): a kurzor a szöveg végére áll,
/// így a rácson utána gépelt betű a szöveg mögé kerül.
pub(super) fn keresobe_ir(app: &AppWindow, szoveg: &str) {
    let kereso = app.global::<KeresoAllapot>();
    let veg = i32::try_from(szoveg.len()).unwrap_or(i32::MAX);
    kereso.set_szoveg(szoveg.into());
    kereso.set_kijeloles_horgony(veg);
    kereso.set_kijeloles_kurzor(veg);
    kereso.invoke_szoveg_valtozott(szoveg.into());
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

/// A könyvtárban gépelt karakter és a néző Ctrl+F9-je (#1001), igaz, ha elnyelte.
pub(super) fn gepeles_vagy_leptetes(
    app: &AppWindow,
    szoveg: &str,
    ctrl: bool,
    shift: bool,
    alt: bool,
) -> bool {
    if app.global::<MenuAllapot>().get_nyitott() >= 0 {
        return false;
    }
    let mut karakterek = szoveg.chars();
    let (Some(karakter), None) = (karakterek.next(), karakterek.next()) else {
        return false;
    };
    // kézi lapozás a nézőben mindig megállítja a léptetés futását, akkor is, ha a cím nem
    // változik, például az első képen nyomott Bal nyíl esetén (PicasaPy `previous()`);
    // magát a lapozást a felület végzi
    if !ctrl
        && !shift
        && !alt
        && app.get_nezo_nyitva()
        && (karakter == char::from(slint::platform::Key::LeftArrow)
            || karakter == char::from(slint::platform::Key::RightArrow))
    {
        leptetes_leall();
        return true;
    }
    if ctrl && !shift && !alt && karakter == char::from(slint::platform::Key::F9) {
        if app.get_nezo_nyitva() {
            leptetest_indit(app);
        }
        return true;
    }
    // PicasaPy `SearchGridKeys._gepeles`: ott a 0x21 és 0x7f közötti karakter a keresőbe
    // kerül; a Delete (0x7f) kihagyása saját döntés, az a rács törlése marad
    if ctrl || shift || alt || app.get_nezo_nyitva() || !('\u{21}'..='\u{7e}').contains(&karakter) {
        return false;
    }
    let kereso = app.global::<KeresoAllapot>();
    // csak a mappalistán és a rácson indul: nyitott beállításoknál ott a fókusz
    if kereso.get_opciok_nyitva() {
        return false;
    }
    // a kijelölt rész cserélődik, utána a kurzor a szöveg végére áll
    let regi = kereso.get_szoveg().to_string();
    let hatar = |ertek: i32| {
        let mut hely = usize::try_from(ertek).unwrap_or(0).min(regi.len());
        while !regi.is_char_boundary(hely) {
            hely -= 1;
        }
        hely
    };
    let horgony = hatar(kereso.get_kijeloles_horgony());
    let kurzor = hatar(kereso.get_kijeloles_kurzor());
    let (kezd, veg) = (horgony.min(kurzor), horgony.max(kurzor));
    let uj = format!("{}{karakter}{}", &regi[..kezd], &regi[veg..]);
    kereso.set_mezo_elhagyva(false);
    // a gépelt betű a mező saját szerkesztése: a Ctrl+Z előzménye megmarad, mint a
    // PicasaPy `searchField.insert` után
    if uj != regi {
        kereso.set_gepeles_visszavonhato(true);
    }
    kereso.set_szoveg(uj.clone().into());
    let veghely = i32::try_from(uj.len()).unwrap_or(i32::MAX);
    kereso.set_kijeloles_horgony(veghely);
    kereso.set_kijeloles_kurzor(veghely);
    kereso.set_kurzor_keres(kereso.get_kurzor_keres().wrapping_add(1));
    kereso.invoke_szoveg_valtozott(uj.into());
    true
}

thread_local! {
    /// A léptető időzítője és a legutóbbi cím: kézi lapozásnál eltér, a léptetés megáll.
    static LEPTO: RefCell<Option<(Timer, String)>> = const { RefCell::new(None) };
}

/// A néző bezárása azonnal leállítja a léptetést: a rögtön újranyitott kép nem lép tovább.
pub(crate) fn leptetes_leall() {
    LEPTO.with(|lepto| *lepto.borrow_mut() = None);
}

/// Ctrl+F9 a nézőben (PicasaPy `startCtrlF9AutoAdvance`): a következő képre lép, amíg van
/// következő, két lépés között csak a kép vagy a videó betöltését várja meg.
fn leptetest_indit(app: &AppWindow) {
    let mar_fut = LEPTO.with(|lepto| lepto.borrow().is_some());
    if mar_fut {
        return;
    }
    let idozito = Timer::default();
    let gyenge = app.as_weak();
    idozito.start(TimerMode::Repeated, Duration::from_millis(1), move || {
        let Some(app) = gyenge.upgrade() else {
            return;
        };
        let vart = LEPTO.with(|lepto| {
            lepto
                .borrow()
                .as_ref()
                .map(|(_, cim)| cim.clone())
                .unwrap_or_default()
        });
        if !app.get_nezo_nyitva() || app.get_nezo_cim().as_str() != vart {
            LEPTO.with(|lepto| *lepto.borrow_mut() = None);
            return;
        }
        // csak a betöltés alatt várunk, mint a PicasaPy `Image.Loading` és
        // `Loader.Loading` feltétele: az előnézet a betöltés jele, a hibás nagy kép
        // és a nem szerkeszthető kép vagy videó után tovább lépünk
        if crate::nezo_felirat::elonezet_e() && !crate::nezo_felirat::nagy_kep_elmaradt_e() {
            return;
        }
        app.invoke_nezo_lapozas(1);
        let cim = app.get_nezo_cim().to_string();
        if cim == vart {
            LEPTO.with(|lepto| *lepto.borrow_mut() = None);
        } else {
            LEPTO.with(|lepto| {
                if let Some((_, tarolt)) = lepto.borrow_mut().as_mut() {
                    *tarolt = cim;
                }
            });
        }
    });
    LEPTO.with(|lepto| *lepto.borrow_mut() = Some((idozito, app.get_nezo_cim().to_string())));
}
