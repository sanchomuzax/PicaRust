//! A végleges törlés külön kérdésének sora (#722): a kérdés a hibaablak bezárására vár, amíg kép
//! vár rá, a törlés nem kérhető újra, és a kép jóváhagyás nélkül a helyén marad.

use super::{
    fs, ir, lomtarba, parbeszed_proba_lomtarral, proba_mappa, torles_vegrehajt_azonnalival,
    varj_a_parbeszedre, varj_amig, FeluletiEsemeny, LomtarFuggveny, TorlesHiba,
};
use crate::{AppWindow, AthelyezesAllapot, AthelyezesLap, TarsitasAllapot};
use slint::platform::software_renderer::MinimalSoftwareWindow;
use slint::platform::{Key, PointerEventButton, WindowEvent};
use slint::{ComponentHandle, LogicalPosition};
use std::path::{Path, PathBuf};
use std::rc::Rc;
use std::sync::{mpsc, Arc};
use std::time::Duration;

/// A külön kérdés Törlés és Mégse gombjának egy-egy pontja az 1000x680-as ablakban.
const TORLES_PONT: (f32, f32) = (567.0, 377.0);
const MEGSE_PONT: (f32, f32) = (631.0, 377.0);
/// Ennyi idő után a dupla kattintás elleni őr már nem nyeli el a jóváhagyást.
const DUPLA_KATTINTAS_UTAN: Duration = Duration::from_millis(450);

/// Minden törlendőre a shell 15-ös válasza.
fn mindig_tizenot() -> LomtarFuggveny {
    Arc::new(|_, _| Err(TorlesHiba::Azonnali))
}

fn ket_kep(nev: &str) -> Result<(PathBuf, [PathBuf; 2]), String> {
    let gyoker = proba_mappa(nev)?;
    let kepek = [gyoker.join("a.jpg"), gyoker.join("b.jpg")];
    for kep in &kepek {
        ir(kep, b"jpeg")?;
    }
    Ok((gyoker, kepek))
}

fn egy_kep(nev: &str) -> Result<(PathBuf, PathBuf), String> {
    let gyoker = proba_mappa(nev)?;
    let kep = gyoker.join("a.jpg");
    ir(&kep, b"jpeg")?;
    Ok((gyoker, kep))
}

fn pihen() {
    std::thread::sleep(Duration::from_millis(300));
    slint::platform::update_timers_and_animations();
}

fn billentyu(app: &AppWindow, gomb: Key) {
    app.window()
        .dispatch_event(WindowEvent::KeyPressed { text: gomb.into() });
    app.window()
        .dispatch_event(WindowEvent::KeyReleased { text: gomb.into() });
}

fn kattint(app: &AppWindow, (x, y): (f32, f32)) {
    let position = LogicalPosition::new(x, y);
    let button = PointerEventButton::Left;
    for esemeny in [
        WindowEvent::PointerMoved { position },
        WindowEvent::PointerPressed { position, button },
        WindowEvent::PointerReleased { position, button },
    ] {
        app.window().dispatch_event(esemeny);
    }
}

/// A sima kérdés elfogadása után megvárja a külön kérdést.
fn kulon_kerdesig(app: &AppWindow) {
    kulon_kerdesig_varakozassal(app, true);
}

fn kulon_kerdesig_varakozassal(app: &AppWindow, varakozas: bool) {
    let felulet = app.global::<AthelyezesAllapot>();
    felulet.invoke_torles_kert();
    varj_a_parbeszedre(app);
    felulet.invoke_torles_valasz(1);
    varj_amig(|| !felulet.get_torles_azonnali());
    assert!(
        felulet.get_torles_azonnali(),
        "a külön kérdés nem nyílt meg"
    );
    if varakozas {
        std::thread::sleep(DUPLA_KATTINTAS_UTAN);
    }
}

/// Valódi Shift+Tab: a Shift lenyomva marad, amíg a Tab leütése tart.
fn shift_tab(app: &AppWindow) {
    let ablak = app.window();
    ablak.dispatch_event(WindowEvent::KeyPressed {
        text: Key::Shift.into(),
    });
    billentyu(app, Key::Tab);
    ablak.dispatch_event(WindowEvent::KeyReleased {
        text: Key::Shift.into(),
    });
}

/// A kész törlések jelzésében érkezett utak; az első jelzésig vár.
fn toroltek(be: &mpsc::Receiver<FeluletiEsemeny>) -> Vec<PathBuf> {
    let mut utak = Vec::new();
    varj_amig(|| {
        while let Ok(jel) = be.try_recv() {
            if let FeluletiEsemeny::TorlesKesz(kesz) = jel {
                utak.extend(kesz);
            }
        }
        utak.is_empty()
    });
    utak
}

#[test]
fn vegyes_kotegnel_a_kulon_kerdes_a_hibaablak_bezarasa_utan_nyilik() -> Result<(), String> {
    let (gyoker, kepek) = ket_kep("vegyes")?;
    let lomtar: LomtarFuggveny = Arc::new(|ut, _| {
        Err(if ut.ends_with("a.jpg") {
            TorlesHiba::Uzenet("a.jpg: a próbahiba".into())
        } else {
            TorlesHiba::Azonnali
        })
    });
    let (_ablak, app, _orzo) =
        parbeszed_proba_lomtarral(&gyoker, &kepek, None, None, Some(lomtar), None)?;
    let felulet = app.global::<AthelyezesAllapot>();
    let tarsitas = app.global::<TarsitasAllapot>();
    felulet.invoke_torles_kert();
    varj_a_parbeszedre(&app);
    felulet.invoke_torles_valasz(1);
    varj_amig(|| tarsitas.get_hiba().is_empty());
    assert_eq!(tarsitas.get_hiba().as_str(), "a.jpg: a próbahiba");
    pihen();
    assert!(
        !felulet.get_torles_azonnali(),
        "a külön kérdés a hibaablakra nyílt"
    );
    // a várakozó kép mellett a törlés nem kérhető újra
    felulet.invoke_torles_kert();
    pihen();
    assert_eq!(felulet.get_lap(), AthelyezesLap::Nincs);
    assert!(!felulet.get_torles_azonnali());
    // a hibaablakot a Szóköz zárja
    billentyu(&app, Key::Space);
    assert!(tarsitas.get_hiba().is_empty(), "a hibaablak nem zárult be");
    varj_amig(|| !felulet.get_torles_azonnali());
    assert!(
        felulet.get_torles_azonnali(),
        "a hibaablak bezárása után sem nyílt meg"
    );
    assert!(kepek.iter().all(|kep| kep.exists()), "kép tűnt el");
    felulet.invoke_torles_valasz(0);
    let _ = fs::remove_dir_all(&gyoker);
    Ok(())
}

#[test]
fn a_nyitott_kulon_kerdes_az_ala_erkezo_hiba_bezarasa_utan_visszajon() -> Result<(), String> {
    let (gyoker, kepek) = ket_kep("hiba-alatta")?;
    let (_ablak, app, _orzo) =
        parbeszed_proba_lomtarral(&gyoker, &kepek, None, None, Some(mindig_tizenot()), None)?;
    let felulet = app.global::<AthelyezesAllapot>();
    let tarsitas = app.global::<TarsitasAllapot>();
    kulon_kerdesig(&app);
    // az első kép végleges törlése hibát ad, mert a kérdés alatt eltűnt a fájl
    fs::remove_file(&kepek[0]).map_err(|hiba| hiba.to_string())?;
    felulet.invoke_torles_valasz(1);
    varj_amig(|| tarsitas.get_hiba().is_empty());
    assert!(tarsitas.get_hiba().contains("a.jpg"));
    pihen();
    assert!(
        !felulet.get_torles_azonnali(),
        "a kérdés eltakarja a hibaablakot"
    );
    tarsitas.invoke_hiba_bezar();
    varj_amig(|| !felulet.get_torles_azonnali());
    assert!(
        felulet.get_torles_azonnali(),
        "a második kép kérdése elveszett"
    );
    assert!(kepek[1].exists(), "a második kép jóváhagyás nélkül eltűnt");
    felulet.invoke_torles_valasz(0);
    let _ = fs::remove_dir_all(&gyoker);
    Ok(())
}

#[test]
fn a_kerdesre_varo_kep_mellett_a_torles_nem_kerheto_ujra() -> Result<(), String> {
    let (gyoker, kepek) = ket_kep("varakozo")?;
    let (ki, be) = mpsc::channel();
    let (_ablak, app, _orzo) = parbeszed_proba_lomtarral(
        &gyoker,
        &kepek,
        None,
        None,
        Some(mindig_tizenot()),
        Some(ki),
    )?;
    let felulet = app.global::<AthelyezesAllapot>();
    kulon_kerdesig(&app);
    felulet.invoke_torles_valasz(1);
    assert_eq!(toroltek(&be), std::slice::from_ref(&kepek[0]));
    // a második kérdést másik párbeszéd szorítja ki, és a bezárásakor rögtön új törléskérés jön
    felulet.set_torles_jelolo(false);
    felulet.set_lap(AthelyezesLap::Osszegzes);
    pihen();
    felulet.set_lap(AthelyezesLap::Nincs);
    felulet.invoke_torles_kert();
    varj_amig(|| !felulet.get_torles_azonnali() && felulet.get_lap() == AthelyezesLap::Nincs);
    assert!(
        felulet.get_torles_azonnali(),
        "új törléskérés indult a várakozó kép mellett"
    );
    assert!(kepek[1].exists());
    felulet.invoke_torles_valasz(0);
    let _ = fs::remove_dir_all(&gyoker);
    Ok(())
}

#[test]
fn megse_az_elsore_es_torles_a_masodikra_csak_a_masodik_kepet_torli() -> Result<(), String> {
    let (gyoker, kepek) = ket_kep("megse-torles")?;
    let (ki, be) = mpsc::channel();
    let (_ablak, app, _orzo) = parbeszed_proba_lomtarral(
        &gyoker,
        &kepek,
        None,
        None,
        Some(mindig_tizenot()),
        Some(ki),
    )?;
    let felulet = app.global::<AthelyezesAllapot>();
    kulon_kerdesig(&app);
    kattint(&app, MEGSE_PONT);
    assert!(
        felulet.get_torles_azonnali(),
        "a második kérdés nem nyílt meg"
    );
    std::thread::sleep(DUPLA_KATTINTAS_UTAN);
    kattint(&app, TORLES_PONT);
    assert!(!felulet.get_torles_azonnali(), "a kérdés nyitva maradt");
    assert_eq!(toroltek(&be), std::slice::from_ref(&kepek[1]));
    assert!(kepek[0].exists(), "a Mégse ellenére eltűnt az első kép");
    assert!(!kepek[1].exists(), "a jóváhagyott kép megmaradt");
    let _ = fs::remove_dir_all(&gyoker);
    Ok(())
}

#[test]
fn a_megse_dupla_kattintasa_nem_zarja_be_a_masodik_kerdest() -> Result<(), String> {
    let (gyoker, kepek) = ket_kep("megse-dupla")?;
    let (_ablak, app, _orzo) =
        parbeszed_proba_lomtarral(&gyoker, &kepek, None, None, Some(mindig_tizenot()), None)?;
    let felulet = app.global::<AthelyezesAllapot>();
    kulon_kerdesig(&app);
    kattint(&app, MEGSE_PONT);
    kattint(&app, MEGSE_PONT);
    assert!(
        felulet.get_torles_azonnali(),
        "a dupla Mégse bezárta a második kérdést"
    );
    assert!(kepek.iter().all(|kep| kep.exists()), "a Mégse törölt képet");
    felulet.invoke_torles_valasz(0);
    let _ = fs::remove_dir_all(&gyoker);
    Ok(())
}

#[test]
fn elnyomott_megerosites_mellett_is_megnyilik_a_kulon_kerdes() -> Result<(), String> {
    let (gyoker, kep) = egy_kep("elnyomott")?;
    let gyorstar = gyoker.join("gyorstar");
    fs::create_dir_all(&gyorstar).map_err(|hiba| hiba.to_string())?;
    let iro = Rc::new(crate::beallitas_tar::BeallitasIro::indit(gyorstar.clone()));
    let kulcsok = [
        "confirm/delete/remember",
        "confirm/deletePermanently/remember",
    ];
    let igaz = crate::mappalista_nezet::TaroltErtek::Logikai(true);
    iro.ment(kulcsok.iter().map(|kulcs| (*kulcs, igaz.clone())).collect());
    let elnyomva =
        |kulcs: &&str| crate::beallitas_tar::ertek(&gyorstar, kulcs).as_deref() == Some("true");
    varj_amig(|| !kulcsok.iter().all(elnyomva));
    assert!(kulcsok.iter().all(elnyomva), "az elnyomás nem mentődött el");
    let (_ablak, app, _orzo) = parbeszed_proba_lomtarral(
        &gyoker,
        std::slice::from_ref(&kep),
        Some(gyorstar.clone()),
        Some(Rc::clone(&iro)),
        Some(mindig_tizenot()),
        None,
    )?;
    let felulet = app.global::<AthelyezesAllapot>();
    felulet.invoke_torles_kert();
    varj_amig(|| {
        assert!(
            felulet.get_lap() == AthelyezesLap::Nincs || felulet.get_torles_azonnali(),
            "az elnyomott sima kérdés megnyílt"
        );
        !felulet.get_torles_azonnali()
    });
    assert!(
        felulet.get_torles_azonnali(),
        "a külön kérdés nem nyílt meg"
    );
    assert!(kep.exists(), "a kép kérdés nélkül eltűnt");
    felulet.invoke_torles_valasz(0);
    assert!(!felulet.get_torles_azonnali());
    assert!(kep.exists());
    let _ = fs::remove_dir_all(&gyoker);
    Ok(())
}

#[test]
fn a_kep_sajat_15_os_valasza_kisero_nelkul_is_kulon_kerdest_ker() -> Result<(), String> {
    let (gyoker, kep) = egy_kep("sajat-tizenot")?;
    let (toroltek, hibak, azonnali) =
        torles_vegrehajt_azonnalival(vec![kep.clone()], true, None, &*mindig_tizenot());
    assert!(toroltek.is_empty() && hibak.is_empty(), "{hibak:?}");
    assert_eq!(azonnali, std::slice::from_ref(&kep));
    assert!(kep.exists(), "a kép a kérdés előtt eltűnt");
    // a kísérő elmegy, a kép maga felel 15-öst: a kísérő visszakerül a helyére
    let eredetiek = gyoker.join("Originals");
    fs::create_dir_all(&eredetiek).map_err(|hiba| hiba.to_string())?;
    ir(&eredetiek.join("a.jpg"), b"eredeti")?;
    let csak_a_kep: LomtarFuggveny = Arc::new(|ut: &Path, hova: Option<&Path>| {
        if ut
            .parent()
            .is_some_and(|mappa| mappa.ends_with("Originals"))
        {
            lomtarba(ut, hova)
        } else {
            Err(TorlesHiba::Azonnali)
        }
    });
    let lomtar = Some(gyoker.join("Trash"));
    let (toroltek, hibak, azonnali) =
        torles_vegrehajt_azonnalival(vec![kep.clone()], true, lomtar, &*csak_a_kep);
    assert!(toroltek.is_empty() && hibak.is_empty(), "{hibak:?}");
    assert_eq!(azonnali, std::slice::from_ref(&kep));
    assert!(kep.exists() && eredetiek.join("a.jpg").exists());
    let _ = fs::remove_dir_all(&gyoker);
    Ok(())
}

#[test]
fn a_kulon_kerdesen_a_szokoz_a_fokuszban_levo_megse_gombot_nyomja() -> Result<(), String> {
    let (gyoker, kep) = egy_kep("szokoz")?;
    let kepek = std::slice::from_ref(&kep);
    let (_ablak, app, _orzo) =
        parbeszed_proba_lomtarral(&gyoker, kepek, None, None, Some(mindig_tizenot()), None)?;
    let felulet = app.global::<AthelyezesAllapot>();
    kulon_kerdesig(&app);
    billentyu(&app, Key::Space);
    assert!(!felulet.get_torles_azonnali(), "a Szóköz nem zárt");
    pihen();
    assert!(kep.exists(), "a Szóköz törölt");
    let _ = fs::remove_dir_all(&gyoker);
    Ok(())
}

#[test]
fn a_kulon_kerdes_tabja_a_torlesre_viszi_a_fokuszt_es_enter_torol() -> Result<(), String> {
    let (gyoker, kep) = egy_kep("tab-torles")?;
    let kepek = std::slice::from_ref(&kep);
    let (_ablak, app, _orzo) =
        parbeszed_proba_lomtarral(&gyoker, kepek, None, None, Some(mindig_tizenot()), None)?;
    let felulet = app.global::<AthelyezesAllapot>();
    kulon_kerdesig(&app);

    billentyu(&app, Key::Tab);
    billentyu(&app, Key::Return);
    varj_amig(|| kep.exists());
    assert!(!kep.exists(), "a jóváhagyott kép megmaradt");
    assert!(
        !felulet.get_torles_azonnali(),
        "a Törlés után a kérdés nyitva maradt"
    );
    let _ = fs::remove_dir_all(&gyoker);
    Ok(())
}

/// A Tab utáni jóváhagyás csak az adott képre szól: a következő kérdésen megint a Mégse gomb van kijelölve.
#[test]
fn a_masodik_kep_kerdese_ujra_a_megsen_all() -> Result<(), String> {
    let (gyoker, kepek) = ket_kep("tab-masodik")?;
    let (_ablak, app, _orzo) =
        parbeszed_proba_lomtarral(&gyoker, &kepek, None, None, Some(mindig_tizenot()), None)?;
    let felulet = app.global::<AthelyezesAllapot>();
    kulon_kerdesig(&app);
    billentyu(&app, Key::Tab);
    billentyu(&app, Key::Return);
    varj_amig(|| kepek[0].exists());
    assert!(!kepek[0].exists(), "a jóváhagyott kép megmaradt");
    assert!(felulet.get_torles_azonnali(), "nincs második kérdés");
    std::thread::sleep(DUPLA_KATTINTAS_UTAN);
    billentyu(&app, Key::Return);
    assert!(!felulet.get_torles_azonnali(), "az Enter nem zárt");
    pihen();
    assert!(kepek[1].exists(), "az Enter a második képet is törölte");
    let _ = fs::remove_dir_all(&gyoker);
    Ok(())
}

/// A két gomb között a Tab és a Shift+Tab is oda-vissza lép.
fn visszalepve_az_enter_nem_torol(nev: &str, vissza: Key) -> Result<(), String> {
    let (gyoker, kep) = egy_kep(nev)?;
    let kepek = std::slice::from_ref(&kep);
    let (_ablak, app, _orzo) =
        parbeszed_proba_lomtarral(&gyoker, kepek, None, None, Some(mindig_tizenot()), None)?;
    kulon_kerdesig(&app);
    billentyu(&app, Key::Tab);
    billentyu(&app, vissza);
    billentyu(&app, Key::Return);
    pihen();
    assert!(kep.exists(), "a visszalépés után az Enter törölt");
    assert!(!app.global::<AthelyezesAllapot>().get_torles_azonnali());
    let _ = fs::remove_dir_all(&gyoker);
    Ok(())
}

#[test]
fn a_kulon_kerdesen_a_masodik_tab_visszalep_a_megsere() -> Result<(), String> {
    visszalepve_az_enter_nem_torol("tab-tab", Key::Tab)
}

#[test]
fn a_kulon_kerdesen_a_shift_tab_visszalep_a_megsere() -> Result<(), String> {
    visszalepve_az_enter_nem_torol("tab-backtab", Key::Backtab)
}

#[test]
fn a_kulon_kerdes_tabja_utan_a_szokoz_torol() -> Result<(), String> {
    let (gyoker, kep) = egy_kep("tab-szokoz-torles")?;
    let kepek = std::slice::from_ref(&kep);
    let (_ablak, app, _orzo) =
        parbeszed_proba_lomtarral(&gyoker, kepek, None, None, Some(mindig_tizenot()), None)?;
    let felulet = app.global::<AthelyezesAllapot>();
    kulon_kerdesig(&app);

    billentyu(&app, Key::Tab);
    billentyu(&app, Key::Space);
    varj_amig(|| kep.exists());
    assert!(!kep.exists(), "a jóváhagyott kép megmaradt");
    assert!(
        !felulet.get_torles_azonnali(),
        "a Törlés után a kérdés nyitva maradt"
    );
    let _ = fs::remove_dir_all(&gyoker);
    Ok(())
}

/// A Shift+Tab valódi leütéssel is a másik gombra viszi a fókuszt.
#[test]
fn a_kulon_kerdesen_a_valodi_shift_tab_a_torlesre_viszi_a_fokuszt() -> Result<(), String> {
    let (gyoker, kep) = egy_kep("valodi-shift-tab")?;
    let kepek = std::slice::from_ref(&kep);
    let (_ablak, app, _orzo) =
        parbeszed_proba_lomtarral(&gyoker, kepek, None, None, Some(mindig_tizenot()), None)?;
    kulon_kerdesig(&app);
    shift_tab(&app);
    billentyu(&app, Key::Return);
    varj_amig(|| kep.exists());
    assert!(!kep.exists(), "a Shift+Tab után az Enter nem törölt");
    let _ = fs::remove_dir_all(&gyoker);
    Ok(())
}

/// A megnyitás utáni 400 ezredmásodpercben a Tab és az Enter válaszát az őr elnyeli,
/// de a fókusz nem ugorhat vissza némán a Mégsére: az őr után az Enter töröl.
#[test]
fn a_gyors_tab_es_enter_utan_a_fokusz_a_torlesen_marad() -> Result<(), String> {
    let (gyoker, kep) = egy_kep("gyors-tab-enter")?;
    let kepek = std::slice::from_ref(&kep);
    let (_ablak, app, _orzo) =
        parbeszed_proba_lomtarral(&gyoker, kepek, None, None, Some(mindig_tizenot()), None)?;
    let felulet = app.global::<AthelyezesAllapot>();
    kulon_kerdesig_varakozassal(&app, false);
    billentyu(&app, Key::Tab);
    billentyu(&app, Key::Return);
    assert!(
        felulet.get_torles_azonnali() && kep.exists(),
        "az őr nem nyelte el a gyors jóváhagyást"
    );
    std::thread::sleep(DUPLA_KATTINTAS_UTAN);
    billentyu(&app, Key::Return);
    varj_amig(|| kep.exists());
    assert!(!kep.exists(), "a fókusz némán visszaugrott a Mégsére");
    let _ = fs::remove_dir_all(&gyoker);
    Ok(())
}

/// Két gyors jóváhagyás után az első elkészülte után sem kérhető újra a törlés,
/// amíg a második még fut. A második törlést a `b.varj` fájl tartja nyitva, ezért a
/// próba nem a gép sebességén múlik.
#[test]
fn az_elso_kesz_jelzese_utan_sem_kerheto_ujra_amig_a_masodik_fut() -> Result<(), String> {
    let (gyoker, kepek) = ket_kep("ket-jovahagyas")?;
    let kapu = gyoker.join("b.varj");
    ir(&kapu, b"")?;
    let (ki, be) = mpsc::channel();
    let (_ablak, app, _orzo) = parbeszed_proba_lomtarral(
        &gyoker,
        &kepek,
        None,
        None,
        Some(mindig_tizenot()),
        Some(ki),
    )?;
    let felulet = app.global::<AthelyezesAllapot>();
    kulon_kerdesig(&app);
    kattint(&app, TORLES_PONT);
    std::thread::sleep(DUPLA_KATTINTAS_UTAN);
    kattint(&app, TORLES_PONT);
    assert!(!felulet.get_torles_azonnali(), "a kérdés nyitva maradt");
    // az első kész jelzésének feldolgozása után a második még dolgozik
    assert_eq!(toroltek(&be), std::slice::from_ref(&kepek[0]));
    felulet.invoke_torles_kert();
    pihen();
    assert_eq!(
        felulet.get_lap(),
        AthelyezesLap::Nincs,
        "új törléskérés indult, amíg a második jóváhagyott törlés fut"
    );
    assert!(
        kepek[1].exists(),
        "a második törlés a kapu ellenére lefutott"
    );
    fs::remove_file(&kapu).map_err(|hiba| hiba.to_string())?;
    assert_eq!(toroltek(&be), std::slice::from_ref(&kepek[1]));
    assert!(kepek.iter().all(|kep| !kep.exists()), "kép maradt meg");
    let _ = fs::remove_dir_all(&gyoker);
    Ok(())
}

fn kirajzol(ablak: &Rc<MinimalSoftwareWindow>) -> Result<image::RgbImage, String> {
    slint::platform::update_timers_and_animations();
    ablak.request_redraw();
    let mut puffer = vec![slint::Rgb8Pixel::default(); 1000 * 680];
    ablak.draw_if_needed(|rajzolo| {
        rajzolo.render(&mut puffer, 1000);
    });
    let nyers: Vec<u8> = puffer.iter().flat_map(|p| [p.r, p.g, p.b]).collect();
    image::RgbImage::from_raw(1000, 680, nyers).ok_or_else(|| "rossz képméret".to_string())
}

#[test]
fn a_kulon_kerdes_felulethuseg_merese() -> Result<(), String> {
    let (gyoker, kep) = egy_kep("kulon-meres")?;
    let kepek = std::slice::from_ref(&kep);
    let (ablak, app, _orzo) =
        parbeszed_proba_lomtarral(&gyoker, kepek, None, None, Some(mindig_tizenot()), None)?;
    kulon_kerdesig(&app);
    let sajat = kirajzol(&ablak)?;
    let minta = image::open(crate::kepernyokep::picasapy_referencia_fajl(
        "picasapy-torles/picasapy-torles-azonnali.png",
    )?)
    .map_err(|hiba| hiba.to_string())?
    .into_rgb8();
    let mut tul_nagy = Vec::new();
    // az egész lap, majd a fókuszban lévő Mégse gomb a környezete nélkül
    for (allapot, (x, y, szel, mag)) in [
        ("torles-kulon-kerdes", (334, 282, 332, 116)),
        ("torles-kulon-kerdes-megse", (603, 363, 57, 29)),
    ] {
        let a = image::imageops::crop_imm(&sajat, x, y, szel, mag).to_image();
        let b = image::imageops::crop_imm(&minta, x, y, szel, mag).to_image();
        let e = crate::kepernyokep::kepek_osszevetese(&a, &b, 64)?;
        std::io::Write::write_all(
            &mut std::io::stdout(),
            format!(
                "FELULETHUSEG: {allapot} terulet={x},{y},{szel}x{mag} kuszob=64 eltero={}/{}\n",
                e.eltero_pixel, e.osszes_pixel
            )
            .as_bytes(),
        )
        .map_err(|hiba| hiba.to_string())?;
        if e.eltero_pixel * 100 > e.osszes_pixel * 5 {
            tul_nagy.push(format!("{allapot}: {}/{}", e.eltero_pixel, e.osszes_pixel));
        }
    }
    assert!(tul_nagy.is_empty(), "5% fölötti eltérés: {tul_nagy:?}");
    let _ = fs::remove_dir_all(&gyoker);
    Ok(())
}

/// A pillanatkép melletti mentés-állapotfájl a lemezről törléskor is a képpel megy (#873).
#[test]
fn a_mentes_allapotfajlja_a_lemezrol_torleskor_a_keppel_megy() -> Result<(), String> {
    let gyoker = proba_mappa("allapotfajl")?;
    let kep = gyoker.join("a.jpg");
    ir(&kep, b"jpeg")?;
    let pillanatok = gyoker.join(".picasaoriginals/.picasapy-snapshots");
    fs::create_dir_all(&pillanatok).map_err(|e| e.to_string())?;
    let allapot = pillanatok.join("a.1.jpg.picarust-state");
    ir(&pillanatok.join("a.1.jpg"), b"pillanat")?;
    ir(&allapot, b"allapot")?;
    let lomtar = gyoker.join("Trash");

    let (toroltek, hibak) = super::torles_vegrehajt(vec![kep.clone()], true, Some(lomtar.clone()));

    assert!(hibak.is_empty(), "{hibak:?}");
    assert_eq!(toroltek, [kep]);
    assert!(!allapot.exists(), "az állapotfájl ott maradt");
    assert!(lomtar.join("files/a.1.jpg.picarust-state").is_file());
    let _ = fs::remove_dir_all(&gyoker);
    Ok(())
}
