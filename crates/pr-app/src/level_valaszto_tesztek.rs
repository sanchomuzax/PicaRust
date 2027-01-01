//! A levelező-választó (#983), a küldés előtti várakozás, a piszkozat kollázs és a „További
//! lehetőségek” menü felületi próbái valódi egér- és billentyűeseményekkel.

use std::sync::mpsc;

use super::*;
use crate::beallitas_tar::{self, BeallitasIro};
use crate::felulet::csoportos_szerkesztes_felulet as csoportos;
use crate::felulet_generalt::{BeallitasokAllapot, DiavetitesAllapot, LevelAllapot};
use crate::level::elemek::{hianyzo_elemek, Elem};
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
/// A „Fájl” főmenü a menüsoron.
const FAJL_MENU: (f32, f32) = (15.0, 14.0);

/// A választó feliratai és gombjai 1000x680-as ablakban, a PicasaPy helyein.
const ELEMEK: [Elem; 14] = [
    ("fejlec", 196, 115, 178, 17),
    ("cim", 208, 156, 206, 20),
    ("magyarazat", 208, 190, 309, 17),
    ("alap_radio", 214, 228, 14, 14),
    ("alap_nev", 244, 227, 160, 17),
    ("alap_leiras", 414, 227, 265, 17),
    ("google_radio", 214, 275, 14, 14),
    ("google_jel", 244, 272, 11, 20),
    ("google_nev", 265, 264, 70, 17),
    ("google_leiras", 265, 283, 237, 17),
    ("regisztracio", 212, 324, 254, 17),
    ("jelolo_felirat", 234, 365, 391, 17),
    ("sugo_gomb", 219, 531, 26, 17),
    ("megse_gomb", 746, 531, 36, 17),
];
const SUGO_ELEM: Elem = ("sugo_szoveg", 208, 402, 470, 17);
/// A jelölőnégyzet csak kipipálva mérhető: az üres négyzet kerete 64 fokozatnál halványabb.
const PIPA_ELEM: Elem = ("jelolo_pipa", 213, 366, 16, 16);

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
    let mut hibas = Vec::new();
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
        let referencia = format!("picasapy-email-983/{referencia}.png");
        jo &= hasonlit(allapot, &referencia, &kep, terulet, 0)?;
        let py = image::open(crate::kepernyokep::picasapy_referencia_fajl(&referencia)?)
            .map_err(|h| h.to_string())?
            .into_rgb8();
        let mut elemek = ELEMEK.to_vec();
        if valaszto(&proba).get_sugo() {
            elemek.push(SUGO_ELEM);
        }
        if allapot == "email_valaszto_megjegyzes" {
            elemek.push(PIPA_ELEM);
        }
        hibas.extend(
            hianyzo_elemek(allapot, &py, &kep, &elemek)?
                .into_iter()
                .map(|nev| format!("{allapot}: {nev}")),
        );
    }
    assert!(jo, "5% fölötti eltérés, lásd a FELULETHUSEG sorokat");
    assert!(hibas.is_empty(), "hiányzó vagy elcsúszott elem: {hibas:?}");
    Ok(())
}

/// Az előkészítést a szerkesztő írósora tartja vissza, amíg a próba nem enged tovább: közben más
/// modális ablak nyílhat.
fn visszatartott_elokeszites(proba: &Proba) -> Result<mpsc::Sender<()>, String> {
    let munkas = proba
        .kezelo
        .szerkeszto_munkas
        .clone()
        .ok_or("nincs szerkesztő")?;
    let (enged_ki, enged_be) = mpsc::channel::<()>();
    let sorban = munkas.iras_a_sorban(Box::new(move || {
        // korlátos várakozás: hibás próba ne akassza meg a futást
        let _ = enged_be.recv_timeout(Duration::from_secs(20));
        Vec::new()
    }));
    if sorban {
        Ok(enged_ki)
    } else {
        Err("az írósor nem fogadta a munkát".to_owned())
    }
}

/// Küldés, közben a menüből másik modális ablak, majd megérkezik a kész jel: az Esc a látott
/// ablakot zárja, és a választó utána jön.
fn a_valaszto_megvarja(
    fomenu: &str,
    menupont: &str,
    nyitva_van: fn(&Proba) -> bool,
) -> Result<(), String> {
    let mut proba = Proba::uj_szerkesztovel(680, None)?;
    let hamis = rogzito("983-megvar")?;
    let _tar = harom_kep(&mut proba)?;
    proba.kep_kattintas(6, &[])?;
    let enged = visszatartott_elokeszites(&proba)?;
    bal(&mut proba, LEVEL_GOMB);
    proba.menupont_kattintas(fomenu, menupont)?;
    lep(&mut proba);
    assert!(nyitva_van(&proba), "a másik ablak nem nyílt meg");

    enged.send(()).map_err(|h| h.to_string())?;
    var(&mut proba, "a kész jel", nyitva)?;
    lep(&mut proba);
    proba.billentyu(Key::Escape);
    lep(&mut proba);
    assert!(!nyitva_van(&proba), "az Esc nem a másik ablakot zárta be");
    assert!(nyitva(&proba), "az Esc a takart választót zárta be");
    semmi_sem_indult(&proba, &hamis);

    // a választó most látszik: a levelező sora kattintható
    bal(&mut proba, ALAPERTELMEZETT);
    bezarodik(&mut proba)?;
    assert_eq!(elkuldve(&mut proba, &hamis, 1)?, [["a"]]);
    Ok(())
}

#[test]
fn a_valaszto_megvarja_a_beallitasok_bezarasat() -> Result<(), String> {
    a_valaszto_megvarja("menuTools", "menuToolsOptions", |proba| {
        proba.app.global::<BeallitasokAllapot>().get_nyitva()
    })
}

#[test]
fn a_valaszto_megvarja_a_diavetites_veget() -> Result<(), String> {
    a_valaszto_megvarja("menuView", "menuViewSlideshow", |proba| {
        proba.app.global::<DiavetitesAllapot>().get_nyitva()
    })
}

#[test]
fn a_valaszto_a_menusor_folott_van_a_kulso_kattintas_csak_bezarja() -> Result<(), String> {
    let mut proba = Proba::uj(680)?;
    let hamis = rogzito("983-felso")?;
    let _tar = harom_kep(&mut proba)?;
    proba.kep_kattintas(6, &[])?;
    valasztot_nyit(&mut proba)?;
    bal(&mut proba, FAJL_MENU);
    bezarodik(&mut proba)?;
    let nyitott = proba.app.global::<MenuAllapot>().get_nyitott();
    assert_eq!(nyitott, -1, "a menüsor a választó fölött volt");
    semmi_sem_indult(&proba, &hamis);
    Ok(())
}

#[test]
fn a_nyitott_valaszto_alatt_a_menu_e_mail_parancsa_sem_indit_masik_levelet() -> Result<(), String> {
    let mut proba = Proba::uj(680)?;
    let hamis = rogzito("983-menubol")?;
    let _tar = harom_kep(&mut proba)?;
    proba.kep_kattintas(6, &[])?;
    valasztot_nyit(&mut proba)?;
    bal(&mut proba, MEGJEGYZES);
    assert!(valaszto(&proba).get_megjegyzes());

    // a menüpont parancsa (egérrel a választó alól nem érhető el)
    let menu = proba.app.global::<MenuAllapot>();
    menu.invoke_valaszt("menuFileEmail".into());
    lep(&mut proba);
    // egy tévesen elindított második előkészítés ennyi idő alatt újranyitná a választót
    std::thread::sleep(Duration::from_millis(500));
    lep(&mut proba);
    assert!(
        valaszto(&proba).get_megjegyzes(),
        "második előkészítés indult, és újranyitotta a választót"
    );
    assert_ne!(jelzes(&proba), ELKESZITES);
    semmi_sem_indult(&proba, &hamis);
    Ok(())
}

#[test]
fn a_tarolt_rendszerlevelezo_inditas_utan_a_beallitasok_nelkul_is_hat() -> Result<(), String> {
    let gyoker = Probamappa::uj("983-indulas")?;
    let gyorstar = gyoker.ut().join("gyorstar");
    std::fs::create_dir_all(&gyorstar).map_err(|h| h.to_string())?;
    let sor = "mail/useDefaultClient=true\n";
    std::fs::write(gyorstar.join("beallitasok.ini"), sor).map_err(|h| h.to_string())?;

    let mut proba = Proba::uj(680)?;
    let hamis = rogzito("983-indulas-indito")?;
    // az indulás útja: a háttérben beolvasott ini eredménye érkezik a felületre
    let indulo = crate::munkasok::figyelt_gyokerek::indulo_beallitas(&gyorstar, gyoker.ut());
    proba
        .kezelo
        .egy_eredmeny(&proba.app, Eredmeny::InduloBeallitas(indulo));
    let _tar = harom_kep(&mut proba)?;
    proba.kep_kattintas(6, &[])?;
    bal(&mut proba, LEVEL_GOMB);
    assert_eq!(elkuldve(&mut proba, &hamis, 1)?, [["a"]]);
    assert!(!nyitva(&proba), "a tárolt beállítás ellenére kérdez");
    Ok(())
}
