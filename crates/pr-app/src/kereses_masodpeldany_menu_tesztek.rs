//! A másodpéldány-keresés belépési pontjai (#995) a keresés valódi háttérszálával: a Ctrl+F6 és
//! az Eszközök, Kísérleti almenü tétele, valódi billentyű- és egéreseménnyel. A tiltás a PicasaPy
//! `_konyvtariGyorsbillentyuEngedelyezve` szabálya: szövegmező fókuszában és a nézőben a
//! billentyű nem hat. Minden tiltáspróba végén ellenpróba igazolja, hogy a billentyű máskor hat.

use std::cell::RefCell;
use std::rc::Rc;

use super::*;

/// A menüsor kirajzolt sorai a `megjelent` jelzésből: panel, sor, bal, felső, magasság.
type Rajzoltak = Rc<RefCell<Vec<(i32, i32, f32, f32, f32)>>>;

/// Az Eszközök a menüsor hetedik címe.
const ESZKOZOK: usize = 6;
/// Az első mappafejléc leírásmezője: a rács bal széle 272, teteje 90 képpont.
const LEIRAS_MEZO: (f32, f32) = (332.0, 212.0);

fn masodpeldany_aktiv(p: &Proba) -> bool {
    p.app.global::<KeresoAllapot>().get_dupe_aktiv()
}

/// Egy rajzolás, a menü 1 ms-os jelző időzítőinek lejárásával.
fn pihen(p: &Proba) {
    rajz(&p.ablak);
    std::thread::sleep(Duration::from_millis(3));
    slint::platform::update_timers_and_animations();
}

fn menu_figyeles(p: &Proba) -> Rajzoltak {
    let rajzoltak = Rajzoltak::default();
    let jegyzet = Rc::clone(&rajzoltak);
    let menu = p.app.global::<MenuAllapot>();
    menu.on_megjelent(move |panel, sor, _, _, x, y, _, magassag| {
        jegyzet.borrow_mut().push((panel, sor, x, y, magassag));
    });
    menu.set_jelentsen(true);
    rajzoltak
}

/// A sor egy pontja, ahol kattintani lehet. A jelző időzítő a rajzolás utáni ütemben jár
/// le, ezért néhány ütemet vár rá.
fn sor_helye(p: &Proba, rajzoltak: &Rajzoltak, panel: i32, sor: i32) -> Result<(f32, f32), String> {
    for _ in 0..100 {
        let hely = rajzoltak
            .borrow()
            .iter()
            .rev()
            .find(|r| r.0 == panel && r.1 == sor)
            .map(|&(_, _, x, y, magassag)| (x + 12.0, y + magassag / 2.0));
        if let Some(hely) = hely {
            return Ok(hely);
        }
        pihen(p);
    }
    Err(format!("nincs kirajzolt sor: {panel}/{sor}"))
}

/// Valódi kattintás a panel adott sorára (a -1 panel a menüsor címei).
fn sorra_kattint(p: &mut Proba, rajzoltak: &Rajzoltak, panel: i32, sor: i32) -> Result<(), String> {
    let hely = sor_helye(p, rajzoltak, panel, sor)?;
    p.kattint(hely);
    pihen(p);
    Ok(())
}

/// A panel azonosító szerinti tétele: a sorszáma és a modellbeli adata.
fn tetel(p: &Proba, panel: i32, azonosito: &str) -> Result<(i32, crate::MenuTetel), String> {
    let panelek = p.app.global::<MenuAllapot>().get_panelek();
    let tetelek = usize::try_from(panel)
        .ok()
        .and_then(|i| panelek.row_data(i))
        .ok_or_else(|| format!("nincs ilyen panel: {panel}"))?
        .tetelek;
    (0..tetelek.row_count())
        .filter_map(|i| Some((i32::try_from(i).ok()?, tetelek.row_data(i)?)))
        .find(|(_, tetel)| tetel.azonosito == azonosito)
        .ok_or_else(|| format!("nincs ilyen tétel: {azonosito}"))
}

/// Az Eszközök, Kísérleti almenü másodpéldány-tétele egérrel.
fn menubol_masodpeldany(p: &mut Proba, rajzoltak: &Rajzoltak) -> Result<(), String> {
    pihen(p);
    sorra_kattint(p, rajzoltak, -1, ESZKOZOK as i32)?;
    let panel = p
        .app
        .global::<MenuAllapot>()
        .get_cimek()
        .row_data(ESZKOZOK)
        .ok_or("nincs Eszközök cím")?
        .panel;
    let (sor, nyito) = tetel(p, panel, "menuToolsExperimental")?;
    sorra_kattint(p, rajzoltak, panel, sor)?;
    let (sor, adat) = tetel(p, nyito.almenu, "menuToolsDedup")?;
    if adat.tiltott {
        return Err("a másodpéldány-tétel szürke".to_owned());
    }
    sorra_kattint(p, rajzoltak, nyito.almenu, sor)
}

#[test]
fn a_ctrl_f6_a_racsot_szukiti_es_ismetelve_is_ott_marad() -> Result<(), String> {
    let mut p = Proba::uj("masodpeldany-ctrl-f6")?;
    p.var(&MIND)?;

    p.ctrl(Key::F6);
    p.var(&MASODPELDANYOK)?;
    assert!(masodpeldany_aktiv(&p), "a Ctrl+F6 nem kapcsolta be a módot");

    p.ctrl(Key::F6);
    pihen(&p);
    p.var(&MASODPELDANYOK)?;
    assert!(
        masodpeldany_aktiv(&p),
        "a második Ctrl+F6 kilépett a módból"
    );
    Ok(())
}

#[test]
fn a_menu_tetele_a_racsot_szukiti_es_ismetelve_is_ott_marad() -> Result<(), String> {
    let mut p = Proba::uj("masodpeldany-menu")?;
    let rajzoltak = menu_figyeles(&p);
    p.var(&MIND)?;

    menubol_masodpeldany(&mut p, &rajzoltak)?;
    p.var(&MASODPELDANYOK)?;
    assert!(
        masodpeldany_aktiv(&p),
        "a menütétel nem kapcsolta be a módot"
    );

    menubol_masodpeldany(&mut p, &rajzoltak)?;
    pihen(&p);
    p.var(&MASODPELDANYOK)?;
    assert!(
        masodpeldany_aktiv(&p),
        "a második kattintás kilépett a módból"
    );
    Ok(())
}

#[test]
fn a_keresomezo_fokuszaban_a_ctrl_f6_hatastalan() -> Result<(), String> {
    let mut p = Proba::uj("masodpeldany-keresomezo")?;
    p.var(&MIND)?;
    p.kattint(MEZO);
    p.ctrl(Key::F6);
    assert!(!masodpeldany_aktiv(&p), "a keresőmezőben bekapcsolt a mód");
    p.var(&MIND)?;

    p.kattint(p.belyegkep_kattintasi_pont(0));
    p.ctrl(Key::F6);
    p.var(&MASODPELDANYOK)
}

#[test]
fn a_mappaleiras_mezojenek_fokuszaban_a_ctrl_f6_hatastalan() -> Result<(), String> {
    let mut p = Proba::uj("masodpeldany-leiras")?;
    p.var(&MIND)?;
    p.kattint(LEIRAS_MEZO);
    p.ctrl(Key::F6);
    assert!(!masodpeldany_aktiv(&p), "a leírásmezőben bekapcsolt a mód");
    p.var(&MIND)?;

    // az Esc a mezőből lép ki
    p.esc();
    p.ctrl(Key::F6);
    p.var(&MASODPELDANYOK)
}

#[test]
fn a_nezoben_a_ctrl_f6_hatastalan() -> Result<(), String> {
    let mut p = Proba::uj("masodpeldany-nezo")?;
    p.var(&MIND)?;
    assert!(p.kezelo.nyiss_nezot(&p.app, 0));
    pihen(&p);
    p.ctrl(Key::F6);
    assert!(!masodpeldany_aktiv(&p), "a nézőben bekapcsolt a mód");
    assert!(p.app.get_nezo_nyitva(), "a billentyű bezárta a nézőt");

    p.esc();
    assert!(!p.app.get_nezo_nyitva(), "az Esc a nézőt zárja be");
    p.ctrl(Key::F6);
    p.var(&MASODPELDANYOK)
}
