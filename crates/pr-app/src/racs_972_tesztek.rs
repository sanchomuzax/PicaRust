//! A #972 próbái: a mappafejléc jobb gombos menüje, a rács üres területe és a
//! Lejátszás gomb a valódi `Kezelo`-n, valódi egérkattintással.

use super::super::*;
use super::lecsendesit;
use crate::{DiavetitesAllapot, HelyiMenuAllapot, MenuAllapot};
use slint::platform::{Key, PointerEventButton, WindowEvent};
use slint::{ComponentHandle, LogicalPosition};
use std::time::Duration;

/// A mappa menüjének minden tétele sorrendben; az üres sor elválasztó.
const MAPPA_MENU_972: [&str; 22] = [
    "Mappaleírás szerkesztése...",
    "",
    "Az összes kép kijelölése",
    "Kijelölés törlése",
    "Kiválasztás megfordítása",
    "Áthelyezés gyűjteménybe",
    "",
    "Indexképek frissítése",
    "Mappa rendezésének alapja",
    "",
    "Mappa elrejtése",
    "",
    "Keresés a lemezen",
    "Eltávolítás a PicaRustból...",
    "",
    "Mappa áthelyezése...",
    "Mappa törlése...",
    "",
    "Feltöltés a Google Fotókba...",
    "",
    "Exportálás HTML-oldalként...",
    "Névcímkék hozzáadása",
];

fn helyi(p: &Proba) -> HelyiMenuAllapot<'_> {
    p.app.global()
}

fn menu_nyitva(p: &Proba) -> bool {
    p.app.global::<MenuAllapot>().get_nyitott() == p.app.global::<HelyiMenuAllapot>().get_jel()
}

/// A menü sorai fentről lefelé; a jegyzet a létrejöttük sorrendjét őrzi, nem a helyüket.
fn kirajzolt_menusorok(p: &Proba) -> Vec<String> {
    let mut sorok = p.menusorok.borrow().clone();
    sorok.sort_by(|a, b| a.2.total_cmp(&b.2));
    sorok.into_iter().map(|(felirat, _, _)| felirat).collect()
}

/// A mappafejléc jobb gombja annak a mappának a menüjét nyitja, a rács üres
/// területe a kiválasztott mappa menüjét nyitja (PicasaPy `LightboxHeader.qml`,
/// `LightboxFeed.qml`). A menü minden tétele és a sorrendje is ellenőrzött, a
/// cél útvonala teljes egyezéssel.
#[test]
fn racs_972_fejlec_es_ures_terulet_jobb_gombja_mappa_menut_nyit() -> Eredmeny904 {
    let gyoker = keptar("972-fejlec-menu", [None, None])?;
    let gyorstar = TesztGyorstar::uj("972-fejlec-menu-adat")?;
    let mut proba = Proba::indit(&gyoker.0, &gyorstar.0)?;
    proba.var("a két kép", |p| p.lathato() == 2)?;
    lecsendesit(&mut proba);
    let masodik_ut = gyoker.0.join("2026-nyar").to_string_lossy().into_owned();
    // a második mappa fejléce (a rács 272;90 ponttól indul, az első csoport 311 px magas):
    // a menü célja ez a mappa, nem a kiválasztott, és a régi besorolás nem ragad be
    helyi(&proba).set_mappa_kategoria("Utazás".into());
    helyi(&proba).set_mappa_koztes(true);
    proba.menusorok.borrow_mut().clear();
    proba.kattint((700.0, 430.0), PointerEventButton::Right);
    assert!(
        menu_nyitva(&proba),
        "a fejléc jobb gombja nem nyitott menüt"
    );
    assert_eq!(helyi(&proba).get_mappa_ut().as_str(), masodik_ut.as_str());
    assert_eq!(helyi(&proba).get_mappa_kategoria(), "");
    assert!(!helyi(&proba).get_mappa_koztes());
    assert_eq!(kirajzolt_menusorok(&proba), MAPPA_MENU_972);
    proba.billentyu(Key::Escape.into());
    assert!(!menu_nyitva(&proba), "az Esc nem zárta a menüt");

    // a fejléc és a képsor közti 4 képpontos sávban is nyílik menü (a fejlécsor 401-től 536-ig)
    proba.kattint((700.0, 534.0), PointerEventButton::Right);
    assert!(menu_nyitva(&proba), "a fejléc alatti sávban nincs menü");
    proba.billentyu(Key::Escape.into());

    // üres terület az első képek sorában, a kép mellett: a kiválasztott mappa menüje
    let aktiv_ut = usize::try_from(proba.app.get_aktiv_mappa())
        .ok()
        .and_then(|index| proba.mappak().get(index).map(|sor| sor.ut.to_string()))
        .ok_or("nincs kiválasztott mappa")?;
    proba.menusorok.borrow_mut().clear();
    proba.kattint((872.0, 305.0), PointerEventButton::Right);
    assert!(
        menu_nyitva(&proba),
        "az üres terület jobb gombja nem nyitott menüt"
    );
    assert_eq!(helyi(&proba).get_mappa_ut().as_str(), aktiv_ut.as_str());
    assert_eq!(kirajzolt_menusorok(&proba), MAPPA_MENU_972);
    proba.billentyu(Key::Escape.into());
    assert!(!menu_nyitva(&proba), "az Esc nem zárta a menüt");

    // a fejléc nem üres útja nincs a modellben: a korábbi mappa állapotával
    // nem nyílhat menü
    helyi(&proba).set_mappa_ut(
        gyoker
            .0
            .join("nincs-ilyen")
            .to_string_lossy()
            .into_owned()
            .into(),
    );
    helyi(&proba).set_mappa_kategoria("Utazás".into());
    helyi(&proba).set_mappa_koztes(true);
    helyi(&proba).set_mappa_rejtett(false);
    helyi(&proba).set_mappa_gyujtemeny_fejlec(false);
    proba.menusorok.borrow_mut().clear();
    helyi(&proba).invoke_racs_mappa_kerve(700.0, 430.0);
    proba.rajzol();
    assert!(
        !menu_nyitva(&proba),
        "a modellben nem szereplő útra menü nyílt"
    );
    assert!(kirajzolt_menusorok(&proba).is_empty());
    Ok(())
}

/// A csukott Mappák szakasznak nincs sora a listán, a rács viszont mutatja a mappáit: a
/// fejléc és az üres terület menüje ilyenkor is a saját mappájára nyílik.
#[test]
fn racs_972_csukott_mappalistanal_is_nyilik_a_mappa_menu() -> Eredmeny904 {
    let gyoker = keptar("972-csukott", [None, None])?;
    let gyorstar = TesztGyorstar::uj("972-csukott-adat")?;
    let mut proba = Proba::indit(&gyoker.0, &gyorstar.0)?;
    proba.var("a két kép", |p| p.lathato() == 2)?;
    lecsendesit(&mut proba);
    let aktiv = usize::try_from(proba.app.get_aktiv_mappa())
        .ok()
        .and_then(|index| proba.mappak().get(index).map(|sor| sor.ut.to_string()))
        .ok_or("nincs kiválasztott mappa")?;
    let fejlec_y = proba.app.get_mappafejlec_y() + 11.0;
    proba.kattint((60.0, fejlec_y), PointerEventButton::Left);
    lecsendesit(&mut proba);
    assert!(proba.app.get_mappak_csukva());
    assert!(proba.mappak().iter().all(|sor| sor.fajta != "folder"));

    let masodik = gyoker.0.join("2026-nyar").to_string_lossy().into_owned();
    for (hely, vart) in [((700.0, 430.0), masodik), ((872.0, 305.0), aktiv)] {
        proba.menusorok.borrow_mut().clear();
        proba.kattint(hely, PointerEventButton::Right);
        // a listán nem szereplő mappa besorolását háttérszál olvassa, a menü utána nyílik (#904)
        proba.var("a mappa menüje", menu_nyitva)?;
        assert_eq!(helyi(&proba).get_mappa_ut().as_str(), vart.as_str());
        assert_eq!(kirajzolt_menusorok(&proba), MAPPA_MENU_972);
        proba.billentyu(Key::Escape.into());
    }
    Ok(())
}

/// A fejléc Lejátszás gombja aktív: súgója van, és valódi kattintásra a mappa
/// diavetítése indul az első képtől, játszó állapotban (PicasaPy
/// `LightboxHeaderButtons.qml`, `LightboxFeedGroup.qml`).
#[test]
fn racs_972_lejatszas_gomb_a_mappa_vetiteset_inditja() -> Eredmeny904 {
    let gyoker = keptar("972-lejatszas", [None, None])?;
    let gyorstar = TesztGyorstar::uj("972-lejatszas-adat")?;
    let mut proba = Proba::indit(&gyoker.0, &gyorstar.0)?;
    proba.var("a két kép", |p| p.lathato() == 2)?;
    lecsendesit(&mut proba);
    // rámutatás az első fejléc Lejátszás gombjára: a súgó krém színű buborék
    // a gomb alatt jelenik meg
    proba
        .app
        .window()
        .dispatch_event(WindowEvent::PointerMoved {
            position: LogicalPosition::new(313.0, 181.0),
        });
    std::thread::sleep(Duration::from_millis(700));
    proba.rajzol();
    let kep_kep = proba.kep();
    let kep = &kep_kep;
    let krem = (196..216)
        .flat_map(|y| (300..470).map(move |x| kep.get_pixel(x, y).0))
        .filter(|szin| *szin == [244, 241, 229])
        .count();
    assert!(krem > 500, "a Lejátszás gomb súgója nem jelent meg: {krem}");
    // kattintás a második fejléc Lejátszás gombjára: a rács mindkét képe vetíthető, és a
    // második mappa első képétől indul, játszó állapotban
    proba.kattint((313.0, 492.0), PointerEventButton::Left);
    let dia = proba.app.global::<DiavetitesAllapot>();
    assert!(dia.get_nyitva(), "a Lejátszás gomb nem indított vetítést");
    assert!(
        dia.get_lejatszik(),
        "a vetítés nem játszó állapotban indult"
    );
    assert_eq!(dia.get_darab(), 2);
    assert_eq!(dia.get_aktualis_index(), 1);
    Ok(())
}
