//! A keresés (#355) és a rács kijelölése (#346) együtt: rejtett kép nem lehet kijelölve, az Esc
//! sorrendje, és a keresőmező billentyűi nem a könyvtáréi. A próbapad a keresősávé.

use std::cell::RefCell;
use std::rc::Rc;

use slint::platform::{Key, WindowEvent};
use slint::{ComponentHandle, Model, SharedString};

use super::{Proba, CSILLAG, MEZO, MIND};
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

    fn ctrl_valaszt(&mut self, hely: (f32, f32)) {
        let ctrl = SharedString::from(Key::Control);
        let ablak = self.app.window();
        ablak.dispatch_event(WindowEvent::KeyPressed { text: ctrl.clone() });
        self.valaszt(hely);
        let ablak = self.app.window();
        ablak.dispatch_event(WindowEvent::KeyReleased { text: ctrl });
    }

    fn kurzor_neve(&self) -> Option<String> {
        let allapot = self.kezelo.allapot.borrow();
        let foto = allapot.fotok.get(self.kezelo.kijeloles.kurzor()?)?;
        foto.ut
            .file_name()
            .map(|nev| nev.to_string_lossy().into_owned())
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

    fn aktiv_mappa_vege(&self) -> Option<String> {
        let sor = usize::try_from(self.app.get_aktiv_mappa()).ok()?;
        let lista = &self.kezelo.oldalsav_kezelo.borrow().lista;
        let ut = lista.row_data(sor)?.ut.to_string();
        std::path::Path::new(&ut)
            .file_name()
            .map(|nev| nev.to_string_lossy().into_owned())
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
    // az Esc a keresésből lép ki, és a keresés előtti kijelölés áll vissza
    p.esc_utem();
    p.var(&MIND)?;
    assert_eq!(p.kijelolt_nevek(), ["kutya.png"]);
    assert_eq!(p.kijelolt_cellak(), 1);
    Ok(())
}

#[test]
fn a_racson_az_esc_kijelolt_kepnel_is_rogton_a_szurest_torli() -> Result<(), String> {
    let mut p = Proba::uj("esc-sorrend")?;
    p.kattint(MEZO);
    p.gepel("tenger");
    p.var(&["tenger-este.png", "Tenger-reggel.png"])?;
    p.valaszt(p.belyegkep_kattintasi_pont(0));
    assert_eq!(p.kijelolt_nevek(), ["tenger-este.png"]);

    p.esc_utem();
    assert_eq!(p.mezo(), "");
    p.var(&MIND)?;
    Ok(())
}

#[test]
fn a_keresomezoben_az_esc_a_keresest_torli_a_kijeloles_marad() -> Result<(), String> {
    let mut p = Proba::uj("mezo-esc")?;
    p.var(&MIND)?;
    p.valaszt(p.belyegkep_kattintasi_pont(0));
    assert_eq!(p.kijelolt_nevek(), ["kutya.png"]);
    p.keress_es_var("tenger", &["tenger-este.png", "Tenger-reggel.png"])?;
    p.valaszt(p.belyegkep_kattintasi_pont(0));
    assert_eq!(p.kijelolt_nevek(), ["tenger-este.png"]);

    p.kattint(MEZO);
    p.esc_utem();

    assert_eq!(p.mezo(), "");
    p.var(&MIND)?;
    // a keresés előtti kijelölés marad, ahogy a PicasaPy (#7216)
    assert_eq!(p.kijelolt_nevek(), ["kutya.png"]);
    Ok(())
}

/// Escape után a keresés előtti mappa és kijelölés áll vissza (#7216).
#[test]
fn a_keresesbol_az_esc_a_kereses_elotti_mappat_es_kijelolest_adja_vissza() -> Result<(), String> {
    let mut p = Proba::uj("esc-vissza")?;
    p.var(&MIND)?;
    p.valaszt(p.belyegkep_kattintasi_pont(0));
    assert_eq!(p.kijelolt_nevek(), ["kutya.png"]);
    let elotti_mappa = p.aktiv_mappa_vege();
    assert_eq!(elotti_mappa.as_deref(), Some("csalad"));

    p.keress_es_var("hegy", &["hegy.png"])?;
    p.valaszt(p.belyegkep_kattintasi_pont(0));
    assert_eq!(p.kijelolt_nevek(), ["hegy.png"]);

    p.esc_utem();
    p.var(&MIND)?;
    assert_eq!(p.mezo(), "");
    assert_eq!(p.kijelolt_nevek(), ["kutya.png"]);
    assert_eq!(p.aktiv_mappa_vege().as_deref(), Some("csalad"));
    Ok(())
}

#[test]
fn kereses_nelkul_az_esc_a_kijelolest_a_racson_es_a_nezoben_is_megtartja() -> Result<(), String> {
    let mut p = Proba::uj("esc-nezo")?;
    p.var(&MIND)?;
    p.valaszt(p.belyegkep_kattintasi_pont(0));

    assert!(p.kezelo.nyiss_nezot(&p.app, 0));
    slint::platform::update_timers_and_animations();
    p.esc_utem();
    assert!(!p.app.get_nezo_nyitva(), "az Esc a nézőt zárja be");
    assert_eq!(p.kijelolt_nevek(), ["kutya.png"]);

    p.esc_utem();
    assert_eq!(p.kijelolt_nevek(), ["kutya.png"], "PicasaPy, mérve (#1039)");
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

/// Ugyanarra a képre a rendszer kattintási idején belül adott második kattintás a nézőt nyitná.
fn dupla_kattintast_kerul() {
    std::thread::sleep(std::time::Duration::from_millis(600));
}

/// Három kijelölt kép középső kurzorral áll vissza keresés után.
#[test]
fn a_visszaallitott_kijeloles_kurzora_a_kozepso_kep_marad() -> Result<(), String> {
    let mut p = Proba::uj("esc-kozepso")?;
    p.var(&MIND)?;
    p.valaszt(p.belyegkep_kattintasi_pont(0));
    let harmadik = p.belyegkep_kattintasi_pont(2);
    p.shift_valaszt(harmadik);
    // a középső kép levétele és visszavétele teszi rá a kurzort
    let kozepso = p.belyegkep_kattintasi_pont(1);
    p.ctrl_valaszt(kozepso);
    dupla_kattintast_kerul();
    p.ctrl_valaszt(kozepso);
    assert_eq!(p.kijelolt_nevek().len(), 3);
    assert_eq!(p.kurzor_neve().as_deref(), Some("tenger-este.png"));

    p.keress_es_var("hegy", &["hegy.png"])?;
    p.esc_utem();
    p.var(&MIND)?;

    assert_eq!(
        p.kijelolt_nevek(),
        ["kutya.png", "tenger-este.png", "Árvíz.png"]
    );
    assert_eq!(p.kurzor_neve().as_deref(), Some("tenger-este.png"));
    assert_eq!(p.kijelolt_cellak(), 3);
    Ok(())
}

/// A levett kurzor képe visszaállítás után sincs kijelölve.
#[test]
fn a_levett_kurzorkep_visszaallitas_utan_sincs_kijelolve() -> Result<(), String> {
    let mut p = Proba::uj("esc-levett")?;
    p.var(&MIND)?;
    p.valaszt(p.belyegkep_kattintasi_pont(0));
    let masodik = p.masodik_belyegkep();
    p.ctrl_valaszt(masodik);
    dupla_kattintast_kerul();
    p.ctrl_valaszt(masodik);
    assert_eq!(p.kijelolt_nevek(), ["kutya.png"]);
    assert_eq!(p.kurzor_neve().as_deref(), Some("tenger-este.png"));

    p.keress_es_var("hegy", &["hegy.png"])?;
    p.esc_utem();
    p.var(&MIND)?;

    assert_eq!(p.kijelolt_nevek(), ["kutya.png"]);
    assert_eq!(p.kurzor_neve().as_deref(), Some("tenger-este.png"));
    assert_eq!(p.kijelolt_cellak(), 1);
    Ok(())
}

/// A visszaállított kép a látható területre görget hosszú listában.
#[test]
fn a_visszaallitott_kep_a_lathato_teruletre_gorget() -> Result<(), String> {
    let tovabbi: Vec<String> = (0..60)
        .map(|sor| format!("csalad/kep-{sor:02}.png"))
        .collect();
    let utak: Vec<&str> = tovabbi.iter().map(String::as_str).collect();
    let mut p = Proba::uj_tovabbi("esc-hosszu", &utak)?;
    p.alacsony_ablak();
    p.valaszt(p.belyegkep_kattintasi_pont(0));
    p.billentyu(Key::End.into());
    p.kezelo.utem(&p.app);
    let utolso = p.kurzor_neve().ok_or("az End nem tett kurzort")?;
    assert!(p.app.get_gorgetes() < 0.0, "az End nem görgetett le");
    // a keresés a rács tetejéről indul, a pillanatkép kijelölése megmarad
    p.app.set_gorgetes(0.0);
    p.kezelo.utem(&p.app);

    p.keress_es_var("hegy", &["hegy.png"])?;
    p.esc_utem();
    p.kezelo.utem(&p.app);

    assert_eq!(p.kijelolt_nevek(), [utolso.as_str()]);
    let allapot = p.kezelo.allapot.borrow();
    let kurzor = p
        .kezelo
        .kijeloles
        .kurzor()
        .ok_or("nincs kurzor a visszaállítás után")?;
    let hely = allapot
        .foto_helye(kurzor)
        .ok_or("a kurzor képe nincs a rácsban")?;
    let sor =
        crate::elrendezes::foto_sora(&allapot.sorok, hely).ok_or("a kurzor képének nincs sora")?;
    let teteje = crate::elrendezes::sor_teteje(&allapot.sorok, sor, allapot.sor_magassag());
    let alja = teteje + allapot.sor_magassag();
    drop(allapot);
    let felso = -p.app.get_gorgetes();
    assert!(p.app.get_gorgetes() < 0.0, "a rács nem görgetett le");
    assert!(
        teteje >= felso && alja <= felso + p.app.get_racs_magassag(),
        "a visszaállított kép sora nem látszik"
    );
    Ok(())
}

#[test]
fn a_kezzel_kiuritett_mezo_eldobja_a_pillanatkepet() -> Result<(), String> {
    let mut p = Proba::uj("kezi-urites")?;
    p.var(&MIND)?;
    p.valaszt(p.belyegkep_kattintasi_pont(0));
    p.kattint(MEZO);
    p.gepel("hegy");
    p.var(&["hegy.png"])?;
    for _ in 0..4 {
        p.billentyu(Key::Backspace.into());
    }
    p.var(&MIND)?;
    p.valaszt(p.masodik_belyegkep());
    p.keress_es_var("hegy", &["hegy.png"])?;
    p.esc_utem();
    p.var(&MIND)?;
    assert_eq!(p.kijelolt_nevek(), ["tenger-este.png"]);
    Ok(())
}

#[test]
fn album_utan_nincs_visszaallitas() -> Result<(), String> {
    let mut p = Proba::uj("album-szuro")?;
    p.var(&MIND)?;
    p.valaszt(p.belyegkep_kattintasi_pont(0));
    p.keress_es_var("hegy", &["hegy.png"])?;
    p.valaszt(p.belyegkep_kattintasi_pont(0));
    // az album a bal hasáb eseményével nyílik, ahogy kattintásra
    p.kezelo
        .oldalsav_kezelo
        .borrow_mut()
        .albumok
        .albumlista
        .uj_ures_album("proba".into(), Some("Próba".into()));
    use crate::felulet::racs_felulet::FeluletiEsemeny;
    p.kezelo
        .felulet_ki
        .send(FeluletiEsemeny::AlbumValasztva("proba".into()))
        .map_err(|hiba| hiba.to_string())?;
    p.kezelo.utem(&p.app);
    assert_eq!(p.mezo(), "");
    assert!(p.kijelolt_nevek().is_empty());
    Ok(())
}

#[test]
fn szurogombbal_kilepve_a_kijeloles_torlodik() -> Result<(), String> {
    let mut p = Proba::uj("szurogomb-kilepes")?;
    p.var(&MIND)?;
    p.valaszt(p.belyegkep_kattintasi_pont(0));
    p.kattint(CSILLAG);
    p.var(&["Tenger-reggel.png", "hegy.png"])?;
    p.valaszt(p.belyegkep_kattintasi_pont(0));
    p.esc_utem();
    p.var(&MIND)?;
    // csak szűrőgombbal kilépve a kijelölés törlődik, ahogy a PicasaPy
    assert!(p.kijelolt_nevek().is_empty());
    Ok(())
}

#[test]
fn ketezer_kijelolt_kep_visszaallitasa_nem_negyzetes() {
    use std::path::PathBuf;
    let utak: Vec<PathBuf> = (0..2000)
        .map(|i| PathBuf::from(format!("kep-{i}.png")))
        .collect();
    let elotti = crate::felulet::kereses_felulet::KeresesElotti {
        mappa: None,
        kepek: utak.iter().rev().cloned().collect(),
        kurzor: utak.first().cloned(),
    };
    let (sorok, kurzor) = crate::felulet::kereses_felulet::visszaallitas_azonositoi(
        utak.iter().map(PathBuf::as_path),
        &elotti,
    );
    assert_eq!(sorok, (0..2000).rev().collect::<Vec<_>>());
    assert_eq!(kurzor, Some(0));
}
