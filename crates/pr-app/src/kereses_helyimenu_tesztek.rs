//! A keresés (#355) és a kép helyi menüje (#357) együtt: a menü a látható kijelöléssel számol,
//! a rejtett kép sem a darabszámban, sem a megnyitandó képben nem szerepelhet.

use std::cell::RefCell;
use std::rc::Rc;
use std::time::Duration;

use slint::platform::{PointerEventButton, WindowEvent};
use slint::{ComponentHandle, LogicalPosition, SharedString};

use super::super::rajz;
use super::{Proba, MEZO, MIND};
use crate::felulet_generalt::MenuAllapot;
use crate::HelyiMenuAllapot;

/// Csak egyetlen kijelölt képnél látszó tétel.
const EGY_KEPES_TETEL: &str = "Teljes elérési út másolása";
const MEGNYITAS: &str = "Megjelenítés és szerkesztés";

/// A kirajzolt menüsorok: felirat és a sor egy kattintható pontja.
type Sorok = Rc<RefCell<Vec<(String, f32, f32)>>>;

fn sor(sorok: &Sorok, felirat: &str) -> Option<(f32, f32)> {
    sorok
        .borrow()
        .iter()
        .find(|(f, ..)| f == felirat)
        .map(|(_, x, y)| (*x, *y))
}

impl Proba {
    pub(in super::super) fn menusorokat_figyel(&self) -> Sorok {
        let sorok = Sorok::default();
        let jegyzet = Rc::clone(&sorok);
        self.app.global::<MenuAllapot>().on_megjelent(
            move |_, _, felirat: SharedString, _, x, y, _, magassag| {
                jegyzet
                    .borrow_mut()
                    .push((felirat.into(), x + 12.0, y + magassag / 2.0));
            },
        );
        self.app.global::<MenuAllapot>().set_jelentsen(true);
        sorok
    }

    /// Jobb kattintás, a menü kirajzolása és a kijelölést feldolgozó időzítőütem.
    pub(in super::super) fn jobb_kattint(&mut self, (x, y): (f32, f32)) {
        rajz(&self.ablak);
        let position = LogicalPosition::new(x, y);
        let button = PointerEventButton::Right;
        let ablak = self.app.window();
        ablak.dispatch_event(WindowEvent::PointerMoved { position });
        ablak.dispatch_event(WindowEvent::PointerPressed { position, button });
        ablak.dispatch_event(WindowEvent::PointerReleased { position, button });
        slint::platform::update_timers_and_animations();
        rajz(&self.ablak);
        std::thread::sleep(Duration::from_millis(3));
        slint::platform::update_timers_and_animations();
        self.kezelo.utem(&self.app);
    }

    fn helyi_nyitva(&self) -> bool {
        self.nyitott_fomenu() == self.app.global::<HelyiMenuAllapot>().get_jel()
    }

    /// A helyi menünek közzétett kijelölt képek száma.
    fn menu_db(&self) -> i32 {
        self.app.global::<HelyiMenuAllapot>().get_kijelolt_db()
    }
}

#[test]
fn kereses_kozben_a_talalat_helyi_menuje_a_lathato_kijelolest_mutatja() -> Result<(), String> {
    let mut p = Proba::uj("menu-talalat")?;
    p.var(&MIND)?;
    let elso = p.belyegkep_kattintasi_pont(0);
    p.valaszt(elso);
    let masodik = p.masodik_belyegkep();
    p.shift_valaszt(masodik);
    assert_eq!(p.kijelolt_nevek(), ["kutya.png", "tenger-este.png"]);

    // a keresés elrejti a rács szerinti első kijelöltet
    p.kattint(MEZO);
    p.gepel("tenger");
    p.var(&["tenger-este.png", "Tenger-reggel.png"])?;

    let sorok = p.menusorokat_figyel();
    p.jobb_kattint(p.belyegkep_kattintasi_pont(0));

    assert!(p.helyi_nyitva(), "a találaton nem nyílt menü");
    assert_eq!(p.kijelolt_nevek(), ["tenger-este.png"]);
    assert_eq!(p.menu_db(), 1);
    assert!(sor(&sorok, EGY_KEPES_TETEL).is_some());
    p.kattint(sor(&sorok, MEGNYITAS).ok_or("nincs megnyitó tétel")?);
    assert!(
        p.app.get_nezo_cim().ends_with("tenger-este.png"),
        "nem a látható kijelölt nyílt: {}",
        p.app.get_nezo_cim()
    );
    Ok(())
}

#[test]
fn kereses_kozben_a_shift_tartomany_rejtett_kepe_nem_szamit_a_menuben() -> Result<(), String> {
    let mut p = Proba::uj_tovabbi(
        "menu-shift",
        &["zoo/1-lila.png", "zoo/2.png", "zoo/3-lila.png"],
    )?;
    p.keress_es_var("lila", &["1-lila.png", "3-lila.png"])?;
    p.valaszt(p.belyegkep_kattintasi_pont(0));
    let masodik = p.masodik_belyegkep();
    p.shift_valaszt(masodik);

    let sorok = p.menusorokat_figyel();
    p.jobb_kattint(masodik);

    assert!(p.helyi_nyitva());
    assert_eq!(p.menu_db(), 2, "a rejtett 2.png nem számít");
    assert!(sor(&sorok, MEGNYITAS).is_some());
    assert!(sor(&sorok, EGY_KEPES_TETEL).is_none());
    Ok(())
}

#[test]
fn kereses_kozben_az_esc_csak_a_helyi_menut_zarja() -> Result<(), String> {
    let mut p = Proba::uj("menu-esc")?;
    p.kattint(MEZO);
    p.gepel("tenger");
    p.var(&["tenger-este.png", "Tenger-reggel.png"])?;
    // a billentyűk a keresőmezőéi, amíg a menü meg nem nyílik
    p.jobb_kattint(p.belyegkep_kattintasi_pont(0));
    assert!(p.helyi_nyitva());

    p.esc_utem();

    assert!(!p.helyi_nyitva());
    assert_eq!(p.mezo(), "tenger");
    assert_eq!(p.kijelolt_nevek(), ["tenger-este.png"]);
    Ok(())
}

#[test]
fn a_kijelolt_kepet_elrejto_talalat_bezarja_a_nyitott_helyi_menut() -> Result<(), String> {
    let mut p = Proba::uj("menu-keso-valasz")?;
    p.keress_es_var("tenger", &["tenger-este.png", "Tenger-reggel.png"])?;
    let elso = p.belyegkep_kattintasi_pont(0);
    p.valaszt(elso);
    p.jobb_kattint(elso);
    assert!(p.helyi_nyitva());

    p.kezelo.keress(&p.app, "tenge");
    p.kivar()?;
    assert!(p.helyi_nyitva(), "a kijelölést nem érintő válasz nem zár");

    p.kezelo.keress(&p.app, "reggel");
    p.kivar()?;
    assert!(
        !p.helyi_nyitva(),
        "a menü rejtett képre mutatva nyitva maradt"
    );
    assert_eq!(p.menu_db(), 0);
    Ok(())
}
