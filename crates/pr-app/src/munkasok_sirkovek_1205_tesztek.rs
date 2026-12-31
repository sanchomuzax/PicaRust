//! A régi eltávolítások nem rejthetnek el élő mappát (#1205): a 0.141-ig az újra felvett mappa
//! sírköve megmaradt, és csak a 0.142 kezdte olvasni.

use super::*;
use crate::munkasok::egyszeri::FigyeloEmlek;
use crate::munkasok::figyelt_gyokerek::{indulo_beallitas, rejto_sirkovek};

fn sirkoveket_ir(e: &Elrendezes, utak: &[&Path]) -> Result<(), String> {
    let utak: Vec<String> = utak.iter().map(|ut| szoveg(ut)).collect();
    iras(
        &e.gyorstar.join("mappakezelo_sirkovek.txt"),
        &pr_scan::watched::write_watched_folders(&utak),
    )
}

fn figyeltek(e: &Elrendezes, utak: &[&Path]) -> Result<(), String> {
    let utak: Vec<String> = utak.iter().map(|ut| szoveg(ut)).collect();
    iras(
        &e.gyorstar.join("watchedfolders.txt"),
        &pr_scan::watched::write_watched_folders(&utak),
    )
}

/// Az indulás, majd a háttérfigyelő szerint látszik-e a mappa.
fn latszik(e: &Elrendezes, ut: &Path) -> (bool, bool) {
    let beallitas = indulo_beallitas(&e.gyorstar, &e.gyoker);
    let indulo = fa_beolvas_figyelt_gyokerekkel(
        &e.gyoker,
        &beallitas.befoglalo_gyokerek,
        &beallitas.kizart_gyokerek,
    );
    let (ki, _be) = mpsc::channel();
    let mut elozo = Vec::new();
    let mut emlek = FigyeloEmlek::default();
    mappafigyelo_lepes(&e.gyoker, &e.gyorstar, &mut elozo, &mut emlek, &ki);
    let van = |mappak: &[Mappa]| {
        mappak
            .iter()
            .any(|mappa| mappa.ut == ut && !mappa.fotok.is_empty())
    };
    (van(&indulo), van(&elozo))
}

/// A frissítés után a felhasználónak nincs teendője: a listán álló mappa a régi sírköve
/// mellett is látszik, az almappáival együtt.
#[test]
fn a_regi_sirko_nem_rejti_el_a_figyelt_mappat_1205() -> Result<(), String> {
    let temp = TesztMappa::uj()?;
    let e = elrendezes(&temp)?;
    let belso = e.kulso.join("belso");
    iras(&e.kulso.join("a.jpg"), b"a")?;
    iras(&belso.join("b.jpg"), b"b")?;
    figyeltek(&e, &[&e.gyoker, &e.kulso])?;
    scanlista_allapot(&e, &[], &[], &[])?;
    sirkoveket_ir(&e, &[&e.kulso])?;

    assert_eq!(latszik(&e, &e.kulso), (true, true), "a figyelt mappa");
    assert_eq!(latszik(&e, &belso), (true, true), "az almappája");
    assert!(rejto_sirkovek(&e.gyorstar).is_empty());
    // a listáról levett mappát a sírköve továbbra is rejti
    figyeltek(&e, &[&e.gyoker])?;
    assert_eq!(latszik(&e, &e.kulso), (false, false), "az eltávolított");
    Ok(())
}

/// Az eltávolított szülő alá külön felvett mappa látszik, a szülő többi almappája nem.
#[test]
fn az_eltavolitott_szulo_ala_felvett_mappa_latszik_1205() -> Result<(), String> {
    let temp = TesztMappa::uj()?;
    let e = elrendezes(&temp)?;
    let (kert, masik) = (e.kulso.join("kert"), e.kulso.join("masik"));
    iras(&kert.join("a.jpg"), b"a")?;
    iras(&masik.join("b.jpg"), b"b")?;
    figyeltek(&e, &[&e.gyoker, &e.kulso])?;
    scanlista_allapot(&e, &[], &[], &[])?;
    crate::mappa_muveletek::eltavolitas_mentese(&e.gyorstar, &e.gyoker, &e.kulso)?;
    assert_eq!(latszik(&e, &kert), (false, false), "eltávolítás után");

    let mentett = crate::picasa_atvetel_felulet::figyelt_mappak_mentese(
        &e.gyoker,
        &e.gyorstar,
        &[szoveg(&kert)],
    )?;

    assert!(mentett.valtozott(), "a felvétel nem kér újraolvasást");
    assert_eq!(latszik(&e, &kert), (true, true), "a felvett mappa");
    assert_eq!(latszik(&e, &masik), (false, false), "a testvére");
    Ok(())
}

/// A már figyelt, de kizárt mappát az átvétel láthatóvá teszi, és újraolvasást kér.
#[test]
fn a_mar_figyelt_rejtett_mappa_atvetele_visszahozza_1205() -> Result<(), String> {
    let temp = TesztMappa::uj()?;
    let e = elrendezes(&temp)?;
    let kizart_belso = e.kulso.join("titkos");
    iras(&e.kulso.join("a.jpg"), b"a")?;
    iras(&kizart_belso.join("b.jpg"), b"b")?;
    figyeltek(&e, &[&e.gyoker, &e.kulso])?;
    scanlista_allapot(&e, &[], &[e.kulso.clone(), kizart_belso.clone()], &[])?;
    assert_eq!(latszik(&e, &e.kulso), (false, false), "előfeltétel");

    let atvetel = || {
        crate::picasa_atvetel_felulet::figyelt_mappak_mentese(
            &e.gyoker,
            &e.gyorstar,
            &[szoveg(&e.kulso)],
        )
    };
    assert!(atvetel()?.valtozott(), "nem kér újraolvasást");
    assert_eq!(latszik(&e, &e.kulso), (true, true), "az átvett mappa");
    assert_eq!(
        latszik(&e, &kizart_belso),
        (false, false),
        "a kizárt almappa"
    );
    assert!(!atvetel()?.valtozott(), "változás nélkül is újraolvas");
    Ok(())
}
