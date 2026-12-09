//! A keresés (#355) és a rács kijelölése (#346) együtt: rejtett kép nem lehet kijelölve, az Esc
//! sorrendje, és a keresőmező billentyűi nem a könyvtáréi. A próbapad a keresősávé.

use std::cell::RefCell;
use std::rc::Rc;

use slint::platform::{Key, WindowEvent};
use slint::{ComponentHandle, Model, SharedString};

use super::{Proba, MEZO, MIND};
use crate::felulet_generalt::MenuAllapot;

#[path = "kereses_helyimenu_tesztek.rs"]
mod helyi_menuvel;

impl Proba {
    fn masodik_belyegkep(&self) -> (f32, f32) {
        self.belyegkep_kattintasi_pont(1)
    }

    /// Kattintás és az utána következő időzítőütem, amely a kijelölést feldolgozza.
    fn valaszt(&mut self, hely: (f32, f32)) {
        self.kattint(hely);
        self.kezelo.utem(&self.app);
    }

    fn shift_valaszt(&mut self, hely: (f32, f32)) {
        let shift = SharedString::from(Key::Shift);
        let ablak = self.app.window();
        ablak.dispatch_event(WindowEvent::KeyPressed {
            text: shift.clone(),
        });
        self.valaszt(hely);
        let ablak = self.app.window();
        ablak.dispatch_event(WindowEvent::KeyReleased { text: shift });
    }

    fn ctrl_a(&mut self) {
        let ctrl = SharedString::from(Key::Control);
        let ablak = self.app.window();
        ablak.dispatch_event(WindowEvent::KeyPressed { text: ctrl.clone() });
        self.billentyu("a".into());
        let ablak = self.app.window();
        ablak.dispatch_event(WindowEvent::KeyReleased { text: ctrl });
        self.kezelo.utem(&self.app);
    }

    fn esc_utem(&mut self) {
        self.esc();
        self.kezelo.utem(&self.app);
    }

    fn kijelolt_nevek(&self) -> Vec<String> {
        let allapot = self.kezelo.allapot.borrow();
        self.kezelo
            .kijeloles
            .kijelolt()
            .iter()
            .filter_map(|&id| allapot.fotok.get(id))
            .filter_map(|foto| foto.ut.file_name())
            .map(|nev| nev.to_string_lossy().into_owned())
            .collect()
    }

    /// A rács modellje hány cellát mutat kijelöltnek.
    fn kijelolt_cellak(&self) -> usize {
        let sorok = self.app.get_sorok();
        (0..sorok.row_count())
            .filter_map(|i| sorok.row_data(i))
            .map(|sor| {
                (0..sor.cellak.row_count())
                    .filter_map(|c| sor.cellak.row_data(c))
                    .filter(|cella| cella.kijelolt)
                    .count()
            })
            .sum()
    }

    /// Keresés fókusz nélkül, hogy a billentyűk a könyvtáréi maradjanak.
    fn keress_es_var(&mut self, szoveg: &str, vart: &[&str]) -> Result<(), String> {
        self.kezelo.keress(&self.app, szoveg);
        self.var(vart)
    }
}

#[test]
fn szures_kozben_a_ctrl_a_csak_a_latszo_talalatokat_jeloli() -> Result<(), String> {
    let mut p = Proba::uj("ctrl-a-szurt")?;
    // az első mappában nincs találat: a rács első csoportja a második mappáé
    p.keress_es_var("hegy", &["hegy.png"])?;

    p.ctrl_a();

    assert_eq!(p.kijelolt_nevek(), ["hegy.png"]);
    assert_eq!(p.kijelolt_cellak(), 1);
    Ok(())
}

#[test]
fn szures_kozben_a_shift_tartomany_a_rejtett_kepet_kihagyja() -> Result<(), String> {
    let mut p = Proba::uj_tovabbi(
        "shift-szurt",
        &["zoo/1-lila.png", "zoo/2.png", "zoo/3-lila.png"],
    )?;
    p.keress_es_var("lila", &["1-lila.png", "3-lila.png"])?;

    let elso = p.belyegkep_kattintasi_pont(0);
    p.valaszt(elso);
    let masodik = p.masodik_belyegkep();
    p.shift_valaszt(masodik);

    assert_eq!(p.kijelolt_nevek(), ["1-lila.png", "3-lila.png"]);
    Ok(())
}

#[test]
fn a_szures_elengedi_az_elrejtett_kep_kijeloleset() -> Result<(), String> {
    let mut p = Proba::uj("rejtett")?;
    p.var(&MIND)?;
    p.valaszt(p.belyegkep_kattintasi_pont(0));
    assert_eq!(p.kijelolt_nevek(), ["kutya.png"]);

    p.keress_es_var("hegy", &["hegy.png"])?;

    assert!(p.kijelolt_nevek().is_empty());
    // nincs mit elengedni: az Esc rögtön a szűrést törli
    p.esc_utem();
    p.var(&MIND)?;
    assert_eq!(p.kijelolt_cellak(), 0);
    Ok(())
}

#[test]
fn a_racson_az_esc_elobb_a_kijelolest_masodszorra_a_szurest_torli() -> Result<(), String> {
    let mut p = Proba::uj("esc-sorrend")?;
    p.kattint(MEZO);
    p.gepel("tenger");
    p.var(&["tenger-este.png", "Tenger-reggel.png"])?;
    p.valaszt(p.belyegkep_kattintasi_pont(0));
    assert_eq!(p.kijelolt_nevek(), ["tenger-este.png"]);

    p.esc_utem();
    assert!(p.kijelolt_nevek().is_empty(), "az Esc a kijelölést törli");
    assert_eq!(p.kijelolt_cellak(), 0);
    assert_eq!(p.mezo(), "tenger");

    p.esc_utem();
    assert_eq!(p.mezo(), "");
    p.var(&MIND)?;
    Ok(())
}

#[test]
fn a_keresomezoben_az_esc_a_keresest_torli_a_kijeloles_marad() -> Result<(), String> {
    let mut p = Proba::uj("mezo-esc")?;
    p.keress_es_var("tenger", &["tenger-este.png", "Tenger-reggel.png"])?;
    p.valaszt(p.belyegkep_kattintasi_pont(0));

    p.kattint(MEZO);
    p.esc_utem();

    assert_eq!(p.mezo(), "");
    p.var(&MIND)?;
    assert_eq!(p.kijelolt_nevek(), ["tenger-este.png"]);
    Ok(())
}

#[test]
fn kereses_nelkul_az_esc_a_kijelolest_torli_a_nezoben_viszont_megtartja() -> Result<(), String> {
    let mut p = Proba::uj("esc-nezo")?;
    p.var(&MIND)?;
    p.valaszt(p.belyegkep_kattintasi_pont(0));

    assert!(p.kezelo.nyiss_nezot(&p.app, 0));
    slint::platform::update_timers_and_animations();
    p.esc_utem();
    assert!(!p.app.get_nezo_nyitva(), "az Esc a nézőt zárja be");
    assert_eq!(p.kijelolt_nevek(), ["kutya.png"]);

    p.esc_utem();
    assert!(p.kijelolt_nevek().is_empty());
    Ok(())
}

#[test]
fn a_keresomezo_billentyui_nem_jutnak_a_konyvtar_gyorsbillentyuihez() -> Result<(), String> {
    let mut p = Proba::uj("mezo-billentyuk")?;
    p.var(&MIND)?;
    let erkezett = Rc::new(RefCell::new(0));
    let szamlalo = Rc::clone(&erkezett);
    p.app
        .global::<MenuAllapot>()
        .on_billentyu(move |_, _, _, _, _| *szamlalo.borrow_mut() += 1);

    // az F-billentyűt a szövegmező nem kéri magának, de a könyvtáré sem lehet
    p.kattint(MEZO);
    p.billentyu(Key::F5.into());
    assert_eq!(*erkezett.borrow(), 0);

    p.valaszt(p.belyegkep_kattintasi_pont(0));
    p.billentyu(Key::F5.into());
    assert_eq!(*erkezett.borrow(), 1);
    Ok(())
}
