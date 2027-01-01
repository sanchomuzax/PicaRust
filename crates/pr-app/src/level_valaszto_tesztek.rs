//! A levelező-választó (#983), a küldés előtti várakozás, a piszkozat kollázs és a „További
//! lehetőségek” menü felületi próbái valódi egér- és billentyűeseményekkel.

use std::sync::mpsc;

use super::*;
use crate::beallitas_tar::{self, BeallitasIro};
use crate::felulet::csoportos_szerkesztes_felulet as csoportos;
use crate::felulet_generalt::LevelAllapot;
use crate::level::PISZKOZAT;

/// A választó elemei 1000x680-as ablakban (620x463-as lap a 190,109 ponttól).
const ALAPERTELMEZETT: (f32, f32) = (400.0, 235.0);
const MEGJEGYZES: (f32, f32) = (221.0, 374.0);
const SUGO: (f32, f32) = (232.0, 539.0);
const MEGSE: (f32, f32) = (763.0, 539.0);
const REGISZTRACIO: (f32, f32) = (300.0, 332.0);
const KIVUL: (f32, f32) = (50.0, 300.0);
/// A „További lehetőségek” gomb és a menü E-mail sora 500 képpont széles ablakban.
const TOVABBIAK: (f32, f32) = (460.0, 653.0);
const TOVABBI_EMAIL: (f32, f32) = (461.0, 507.0);

/// Az összevetett állapot neve, a PicasaPy képe és az előtte szükséges kattintás.
type Kepallapot = (&'static str, &'static str, Option<(f32, f32)>);
const KEPALLAPOTOK: [Kepallapot; 3] = [
    ("email_valaszto", "valaszto", None),
    (
        "email_valaszto_megjegyzes",
        "valaszto-megjegyzes",
        Some(MEGJEGYZES),
    ),
    ("email_valaszto_sugo", "valaszto-sugo", Some(SUGO)),
];

fn valaszto(proba: &Proba) -> LevelAllapot<'_> {
    proba.app.global::<LevelAllapot>()
}

fn nyitva(proba: &Proba) -> bool {
    valaszto(proba).get_valaszto_nyitva()
}

fn valasztot_nyit(proba: &mut Proba) -> Result<(), String> {
    bal(proba, LEVEL_GOMB);
    var(proba, "a választó megnyílása", nyitva)
}

fn bezarodik(proba: &mut Proba) -> Result<(), String> {
    lep(proba);
    var(proba, "a választó bezárása", |proba| !nyitva(proba))
}

#[test]
fn friss_profilon_a_valaszto_nyilik_enter_nem_kuld_esc_megse_es_kulso_katt_zar(
) -> Result<(), String> {
    let mut proba = Proba::uj(680)?;
    let hamis = rogzito("983-valaszto")?;
    let _tar = harom_kep(&mut proba)?;
    proba.kep_kattintas(6, &[])?;

    valasztot_nyit(&mut proba)?;
    assert_eq!(hiba(&proba), "", "a jelzés a választó alatt is látszik");
    semmi_sem_indult(&proba, &hamis);
    proba.billentyu(Key::Return);
    let ablak = proba.app.window();
    ablak.dispatch_event(WindowEvent::KeyPressed { text: " ".into() });
    ablak.dispatch_event(WindowEvent::KeyReleased { text: " ".into() });
    lep(&mut proba);
    assert!(nyitva(&proba), "az Enter vagy a szóköz bezárta");
    semmi_sem_indult(&proba, &hamis);
    // nyitott választó alatt az E-mail parancs nem indít második előkészítést
    ctrl_e(&mut proba);
    assert_ne!(jelzes(&proba), ELKESZITES);

    proba.billentyu(Key::Escape);
    bezarodik(&mut proba)?;
    semmi_sem_indult(&proba, &hamis);

    valasztot_nyit(&mut proba)?;
    bal(&mut proba, KIVUL);
    bezarodik(&mut proba)?;
    semmi_sem_indult(&proba, &hamis);

    valasztot_nyit(&mut proba)?;
    bal(&mut proba, MEGSE);
    bezarodik(&mut proba)?;
    semmi_sem_indult(&proba, &hamis);
    Ok(())
}

#[test]
fn a_rendszer_levelezoje_kuld_es_megjegyzes_utan_nincs_tobb_kerdes() -> Result<(), String> {
    let beallitasok = Probamappa::uj("983-megjegyzes")?;
    let gyorstar = beallitasok.ut().to_path_buf();
    let iro = BeallitasIro::indit(gyorstar.clone());
    let mut proba = Proba::uj_beallitassal(680, Some(iro))?;
    let mut indito = ProbaIndito::uj("983-nev", XdgEredmeny::Elindult)?;
    indito.nev = Some("Posta".to_owned());
    let hamis = allitsd_be(indito);
    let _tar = harom_kep(&mut proba)?;
    proba.kep_kattintas(6, &[])?;

    valasztot_nyit(&mut proba)?;
    assert_eq!(valaszto(&proba).get_kliens_nev(), "Posta");
    bal(&mut proba, ALAPERTELMEZETT);
    bezarodik(&mut proba)?;
    assert_eq!(elkuldve(&mut proba, &hamis, 1)?, [["a"]]);
    // jelölő nélkül a következő küldés újra kérdez
    assert!(!valaszto(&proba).get_alap_kliens());

    valasztot_nyit(&mut proba)?;
    bal(&mut proba, MEGJEGYZES);
    assert!(valaszto(&proba).get_megjegyzes());
    bal(&mut proba, ALAPERTELMEZETT);
    bezarodik(&mut proba)?;
    elkuldve(&mut proba, &hamis, 2)?;
    assert!(valaszto(&proba).get_alap_kliens());
    var(&mut proba, "a megjegyzés mentése", |_| {
        beallitas_tar::ertek(&gyorstar, "mail/useDefaultClient").as_deref() == Some("true")
    })?;

    bal(&mut proba, LEVEL_GOMB);
    assert_eq!(elkuldve(&mut proba, &hamis, 3)?[2], ["a"]);
    assert!(!nyitva(&proba), "a megjegyzett levelező mellett is kérdez");
    Ok(())
}

#[test]
fn a_sugo_valt_a_regisztracio_a_gmail_cimet_nyitja_a_megse_nem_jegyez_meg() -> Result<(), String> {
    let mut proba = Proba::uj(680)?;
    let hamis = rogzito("983-sugo")?;
    let _tar = harom_kep(&mut proba)?;
    proba.kep_kattintas(6, &[])?;
    valasztot_nyit(&mut proba)?;

    bal(&mut proba, SUGO);
    assert!(valaszto(&proba).get_sugo());
    bal(&mut proba, SUGO);
    assert!(!valaszto(&proba).get_sugo());

    bal(&mut proba, REGISZTRACIO);
    var(&mut proba, "a regisztrációs cím megnyitása", |_| {
        hamis.cimek.lock().is_ok_and(|cimek| !cimek.is_empty())
    })?;
    assert_eq!(
        *hamis.cimek.lock().map_err(|h| h.to_string())?,
        ["https://mail.google.com"]
    );
    assert!(nyitva(&proba));

    bal(&mut proba, MEGJEGYZES);
    bal(&mut proba, MEGSE);
    bezarodik(&mut proba)?;
    assert!(!valaszto(&proba).get_alap_kliens());
    semmi_sem_indult(&proba, &hamis);
    // az újra megnyíló választó tiszta
    valasztot_nyit(&mut proba)?;
    assert!(!valaszto(&proba).get_megjegyzes());
    Ok(())
}

#[test]
fn a_befejezetlen_kollazsrol_uzenet_jon_es_semmi_nem_indul() -> Result<(), String> {
    let mut proba = Proba::uj(680)?;
    let hamis = rogzito("983-kollazs")?;
    let tar = harom_kep(&mut proba)?;
    std::fs::write(tar.ut().join("kepek").join("autosave.cxf"), b"x").map_err(|h| h.to_string())?;
    proba.kep_kattintas(6, &[])?;
    bal(&mut proba, LEVEL_GOMB);
    var(&mut proba, "az üzenet megjelenése", |proba| {
        hiba(proba) == PISZKOZAT
    })?;
    assert!(!nyitva(&proba));
    semmi_sem_indult(&proba, &hamis);
    Ok(())
}

#[test]
fn a_tovabbi_lehetosegek_email_tetele_is_kuld() -> Result<(), String> {
    let mut proba = Proba::uj(680)?;
    let hamis = rogzito("983-tovabbi")?;
    megjegyzett(&proba);
    let _tar = harom_kep(&mut proba)?;
    proba.kep_kattintas(6, &[])?;
    proba.ablak.set_size(slint::PhysicalSize::new(500, 680));
    lep(&mut proba);
    bal(&mut proba, TOVABBIAK);
    semmi_sem_indult(&proba, &hamis);
    bal(&mut proba, TOVABBI_EMAIL);
    assert_eq!(elkuldve(&mut proba, &hamis, 1)?, [["a"]]);
    Ok(())
}

#[test]
fn a_meg_ki_nem_irt_forgatast_a_level_megvarja() -> Result<(), String> {
    let mut proba = Proba::uj(680)?;
    let hamis = rogzito("983-forgat")?;
    megjegyzett(&proba);
    let tar = harom_kep(&mut proba)?;
    let gyorstar = tar.ut().join("gyorstar");
    std::fs::create_dir_all(&gyorstar).map_err(|h| h.to_string())?;
    let _orzo = csoportos::bekot_kezelo(&proba.app, &proba.kezelo, &gyorstar);
    proba.kep_kattintas(6, &[])?;
    let (indult_ki, indult_be) = mpsc::channel();
    let (enged_ki, enged_be) = mpsc::channel();
    csoportos::teszt_kovetkezo_munkat_lassit(indult_ki, enged_be);
    proba.menupont_kattintas("menuPicture", "menuBatchRotateRight")?;
    indult_be
        .recv_timeout(Duration::from_secs(10))
        .map_err(|h| h.to_string())?;

    ctrl_e(&mut proba);
    std::thread::sleep(Duration::from_millis(300));
    lep(&mut proba);
    assert!(hamis.mellekletek().is_empty(), "a forgatás előtt indult");
    assert_eq!(jelzes(&proba), ELKESZITES);

    enged_ki.send(()).map_err(|h| h.to_string())?;
    // a csoportos sor kész jele Slint-időzítőn jön, a `var` egymaga azt nem lépteti
    var(&mut proba, "a forgatás vége", |_| {
        slint::platform::update_timers_and_animations();
        !hamis.mellekletek().is_empty()
    })?;
    elkuldve(&mut proba, &hamis, 1)?;
    let kuldott = hamis.mellekletek().concat();
    let csatolt = kuldott.first().ok_or("nincs melléklet")?;
    // a 32x24-es kép negyedfordulata 24x32
    assert_eq!(image::image_dimensions(csatolt).ok(), Some((24, 32)));
    Ok(())
}

#[test]
fn a_fuggo_szerkesztomentes_alatt_a_level_var() -> Result<(), String> {
    let mut proba = Proba::uj_szerkesztovel(680, None)?;
    let hamis = rogzito("983-mentes")?;
    megjegyzett(&proba);
    let _tar = harom_kep(&mut proba)?;
    proba.kep_kattintas(6, &[])?;
    let munkas = proba
        .kezelo
        .szerkeszto_munkas
        .clone()
        .ok_or("nincs szerkesztő")?;
    let (enged_ki, enged_be) = mpsc::channel::<()>();
    assert!(munkas.iras_a_sorban(Box::new(move || {
        // korlátos várakozás: hibás próba ne akassza meg a futást
        let _ = enged_be.recv_timeout(Duration::from_secs(10));
        Vec::new()
    })));

    ctrl_e(&mut proba);
    std::thread::sleep(Duration::from_millis(300));
    lep(&mut proba);
    assert!(hamis.mellekletek().is_empty(), "a mentés előtt indult");

    enged_ki.send(()).map_err(|h| h.to_string())?;
    assert_eq!(elkuldve(&mut proba, &hamis, 1)?, [["a"]]);
    Ok(())
}

#[test]
fn a_levelezo_valaszto_a_picasapy_kepet_koveti() -> Result<(), String> {
    let mut proba = Proba::uj(680)?;
    let _hamis = rogzito("983-valaszto-kep")?;
    let _tar = harom_kep(&mut proba)?;
    belyegkepekkel(&mut proba);
    proba.kezelo.modell.ujraepit();
    proba.kep_kattintas(6, &[])?;
    valasztot_nyit(&mut proba)?;

    let terulet = (191, 110, 618, 461);
    let mut jo = true;
    for (allapot, referencia, katt) in KEPALLAPOTOK {
        if let Some(pont) = katt {
            bal(&mut proba, pont);
        }
        proba
            .app
            .window()
            .dispatch_event(WindowEvent::PointerMoved {
                position: LogicalPosition::new(5.0, 100.0),
            });
        let kep = ablakkep(&proba, 1000)?;
        jo &= hasonlit(
            allapot,
            &format!("picasapy-email-983/{referencia}.png"),
            &kep,
            terulet,
            0,
        )?;
    }
    assert!(jo, "5% fölötti eltérés, lásd a FELULETHUSEG sorokat");
    Ok(())
}
