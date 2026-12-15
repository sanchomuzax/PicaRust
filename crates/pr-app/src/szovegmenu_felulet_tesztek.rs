//! A szövegmezők jobb gombos menüjének tesztjei (#516): a keresőmező és a Picasa-adatátvétel
//! mappamezője. Valódi egér- és billentyűesemények, a kirajzolt sorok összevetése a PicasaPy
//! `TextFieldContextMenu.qml` tételsorával, a hat tétel hatása a mezőre és a vágólapra, a
//! bezárás Esc-re és kívülre kattintásra. A próbapad a menüsoré.

use std::cell::RefCell;
use std::rc::Rc;

use slint::platform::{PointerEventButton, WindowEvent};
use slint::{ComponentHandle, LogicalPosition};

use super::probapad::{Proba, Rajzolt};
use crate::felulet_generalt::KeresoAllapot;
use crate::ures_allapot::tesztek::{vagolap_ir, vagolap_olvas};
use crate::HelyiMenuAllapot;

// a menü képmérése a PicasaPy-val szemben (#516)
#[path = "szovegmenu_kep_tesztek.rs"]
mod kep;

/// A keresőmező belseje (a 29 px magas menüsor alatt a 35 px-es eszköztár, benne a 24 px-es mező,
/// bal széle az 1000 px-es ablakon 638 px): sem a nagyító, sem a gombok nincsenek rajta.
const KERESO_MEZO: (f32, f32) = (800.0, 48.0);

/// Az adatablak mappamezője: a 620x410 px-es panel bal teteje az 1000x680 px-es ablakon
/// (190;135), a mező ettől (167;66), 351x30 px.
const ATVETEL_MEZO: (f32, f32) = (500.0, 216.0);

/// A menün és a mezőn kívüli pont a rács területén.
const KIVUL: (f32, f32) = (120.0, 450.0);

/// A PicasaPy `TextFieldContextMenu.qml` látszó sorai; az üres sor elválasztó. Az Automatikus
/// kitöltés a címzett mezőhöz kötött, ezen a két mezőn nem látszik.
const MENU_SPEC: [&str; 8] = [
    "Visszavonás",
    "",
    "Kivágás",
    "Másolás",
    "Beillesztés",
    "Törlés",
    "",
    "Az összes kijelölése",
];

struct Szoveg {
    proba: Proba,
    /// A keresőmező minden `szoveg-valtozott` jelzése, sorrendben.
    kereses: Rc<RefCell<Vec<String>>>,
}

impl Szoveg {
    fn uj() -> Result<Self, String> {
        vagolap_ir(None);
        let proba = Proba::uj()?;
        let kereses = Rc::new(RefCell::new(Vec::new()));
        let jegyzet = Rc::clone(&kereses);
        proba
            .app
            .global::<KeresoAllapot>()
            .on_szoveg_valtozott(move |szoveg| jegyzet.borrow_mut().push(szoveg.into()));
        Ok(Self { proba, kereses })
    }

    /// A Picasa-adatátvétel adatablaka nyitva, a mappamező tartalma `forras`.
    fn atvetel_nyitva(forras: &str) -> Result<Self, String> {
        let szoveg = Self::uj()?;
        szoveg.proba.app.set_picasa_dialog_mode("adat".into());
        szoveg.proba.app.set_picasa_source_folder(forras.into());
        szoveg.proba.app.set_picasa_dialog_open(true);
        szoveg.proba.rajz();
        Ok(szoveg)
    }

    fn jobb_kattint(&self, (x, y): (f32, f32)) {
        self.proba.rajzoltak.borrow_mut().clear();
        self.proba.mutat(x, y);
        let position = LogicalPosition::new(x, y);
        let button = PointerEventButton::Right;
        let ablak = self.proba.app.window();
        ablak.dispatch_event(WindowEvent::PointerPressed { position, button });
        ablak.dispatch_event(WindowEvent::PointerReleased { position, button });
        self.proba.rajz();
    }

    fn bal_kattint(&self, pont: (f32, f32)) {
        self.proba.kattint(pont.0, pont.1);
    }

    fn ir(&self, szoveg: &str) {
        for karakter in szoveg.chars() {
            self.proba.leut(karakter.to_string().into());
        }
        self.proba.rajz();
    }

    fn billentyu(&self, nev: &str) -> Result<(), String> {
        self.proba.billentyuzik(nev)
    }

    fn nyitva(&self) -> bool {
        self.proba.nyitott() == self.proba.app.global::<HelyiMenuAllapot>().get_jel()
    }

    fn menu_sorai(&self) -> Vec<Rajzolt> {
        let panel = self.proba.app.global::<HelyiMenuAllapot>().get_panel();
        self.proba.panel_sorai(panel)
    }

    /// Jobb kattintás a ponton; a menünek meg kell nyílnia, és a sorai a kirajzoltak.
    fn menut_nyit(&self, pont: (f32, f32)) -> Result<Vec<Rajzolt>, String> {
        self.jobb_kattint(pont);
        if !self.nyitva() {
            return Err(format!("a jobb kattintás nem nyitott menüt: {pont:?}"));
        }
        let sorok = self.menu_sorai();
        if sorok.is_empty() {
            return Err("a nyitott menü egy sort sem rajzolt ki".to_string());
        }
        Ok(sorok)
    }

    fn sor(&self, felirat: &str) -> Result<Rajzolt, String> {
        self.menu_sorai()
            .into_iter()
            .find(|sor| sor.felirat == felirat)
            .ok_or_else(|| format!("a menüben nincs ilyen sor: {felirat}"))
    }

    fn tiltott(&self, felirat: &str) -> Result<bool, String> {
        let sor = self.sor(felirat)?;
        Ok(self.proba.tetel(sor.panel, sor.sor)?.tiltott)
    }

    /// A menü megnyitása a ponton, egy tétel kiválasztása valódi kattintással.
    fn valaszt(&self, pont: (f32, f32), felirat: &str) -> Result<(), String> {
        self.menut_nyit(pont)?;
        let sor = self.sor(felirat)?;
        self.proba.sorra_kattint(&sor);
        Ok(())
    }

    fn kereso_szoveg(&self) -> String {
        self.proba.app.global::<KeresoAllapot>().get_szoveg().into()
    }

    fn kereses_jelzesei(&self) -> Vec<String> {
        self.kereses.borrow().clone()
    }

    /// A keresőmezőbe kattintással és gépeléssel kerül a szöveg, mint a felhasználónál.
    fn kereso_kitoltese(&self, szoveg: &str) {
        self.bal_kattint(KERESO_MEZO);
        self.ir(szoveg);
        self.kereses.borrow_mut().clear();
    }

    /// A szöveg első `db` karaktere kijelölve (Home, majd Shift+Jobbra).
    fn elejet_kijelol(&self, db: usize) -> Result<(), String> {
        self.billentyu("Home")?;
        for _ in 0..db {
            self.billentyu("Shift+Right")?;
        }
        Ok(())
    }
}

fn felirat_sor(sorok: &[Rajzolt]) -> Vec<&str> {
    sorok.iter().map(|sor| sor.felirat.as_str()).collect()
}

// ---------------------------------------------------------------- megnyitás, feliratok, sorrend

#[test]
fn a_keresomezon_jobb_kattintasra_nyilik_a_menu_a_picasapy_sorrendjeben() -> Result<(), String> {
    let szoveg = Szoveg::uj()?;
    let sorok = szoveg.menut_nyit(KERESO_MEZO)?;

    assert_eq!(felirat_sor(&sorok), MENU_SPEC);
    assert!(
        sorok.windows(2).all(|par| par[0].y < par[1].y),
        "a sorok nem egymás alatt állnak: {sorok:?}"
    );
    let kozel = |sor: &Rajzolt| (sor.x - KERESO_MEZO.0).abs() < 300.0;
    assert!(
        sorok.iter().all(kozel),
        "a menü nem a mutatónál nyílt: {sorok:?}"
    );
    Ok(())
}

#[test]
fn a_picasa_atvetel_mappamezojen_is_nyilik_a_menu_a_parbeszed_folott() -> Result<(), String> {
    let szoveg = Szoveg::atvetel_nyitva("/minta/mappa")?;
    let sorok = szoveg.menut_nyit(ATVETEL_MEZO)?;

    assert_eq!(felirat_sor(&sorok), MENU_SPEC);
    // a párbeszéd fölött rajzolódik: a sorra kattintás a menüt éri, nem a párbeszédet
    szoveg
        .proba
        .sorra_kattint(&szoveg.sor("Az összes kijelölése")?);
    assert!(!szoveg.nyitva(), "a választás nem zárta a menüt");
    assert!(
        szoveg.proba.app.get_picasa_dialog_open(),
        "a párbeszéd bezárult"
    );
    Ok(())
}

// ---------------------------------------------------------------- szürke tételek

#[test]
fn kijeloles_nelkul_a_vagolap_es_torles_tetelek_szurkek_a_tobbi_nem() -> Result<(), String> {
    let szoveg = Szoveg::uj()?;
    szoveg.kereso_kitoltese("alma");
    szoveg.billentyu("End")?;
    szoveg.menut_nyit(KERESO_MEZO)?;

    for felirat in ["Kivágás", "Másolás", "Törlés"] {
        assert!(
            szoveg.tiltott(felirat)?,
            "{felirat} kijelölés nélkül nem szürke"
        );
    }
    for felirat in ["Visszavonás", "Beillesztés", "Az összes kijelölése"] {
        assert!(!szoveg.tiltott(felirat)?, "{felirat} szürke");
    }
    Ok(())
}

#[test]
fn kijelolessel_a_kivagas_masolas_es_torles_elerheto() -> Result<(), String> {
    let szoveg = Szoveg::uj()?;
    szoveg.kereso_kitoltese("alma");
    szoveg.elejet_kijelol(2)?;
    szoveg.menut_nyit(KERESO_MEZO)?;

    for felirat in ["Kivágás", "Másolás", "Törlés", "Az összes kijelölése"] {
        assert!(!szoveg.tiltott(felirat)?, "{felirat} kijelöléssel szürke");
    }
    Ok(())
}

#[test]
fn ures_mezoben_az_osszes_kijelolese_is_szurke() -> Result<(), String> {
    let szoveg = Szoveg::uj()?;
    szoveg.menut_nyit(KERESO_MEZO)?;

    for felirat in ["Kivágás", "Másolás", "Törlés", "Az összes kijelölése"] {
        assert!(
            szoveg.tiltott(felirat)?,
            "{felirat} üres mezőben nem szürke"
        );
    }
    Ok(())
}

// ---------------------------------------------------------------- a hat tétel hatása

#[test]
fn a_kivagas_a_kijelolest_a_vagolapra_teszi_es_frissiti_a_keresest() -> Result<(), String> {
    let szoveg = Szoveg::uj()?;
    szoveg.kereso_kitoltese("almafa");
    szoveg.elejet_kijelol(4)?;

    szoveg.valaszt(KERESO_MEZO, "Kivágás")?;

    assert_eq!(szoveg.kereso_szoveg(), "fa");
    assert_eq!(vagolap_olvas().as_deref(), Some("alma"));
    assert_eq!(
        szoveg.kereses_jelzesei().last().map(String::as_str),
        Some("fa")
    );
    assert!(!szoveg.nyitva(), "a választás nem zárta a menüt");
    Ok(())
}

#[test]
fn a_masolas_a_vagolapra_teszi_a_kijelolest_a_mezo_es_a_kereses_valtozatlan() -> Result<(), String>
{
    let szoveg = Szoveg::uj()?;
    szoveg.kereso_kitoltese("almafa");
    szoveg.elejet_kijelol(4)?;

    szoveg.valaszt(KERESO_MEZO, "Másolás")?;

    assert_eq!(vagolap_olvas().as_deref(), Some("alma"));
    assert_eq!(szoveg.kereso_szoveg(), "almafa");
    assert!(
        szoveg.kereses_jelzesei().is_empty(),
        "a másolás keresést indított: {:?}",
        szoveg.kereses_jelzesei()
    );
    Ok(())
}

#[test]
fn a_beillesztes_a_vagolap_szoveget_a_kurzorhoz_teszi_es_frissiti_a_keresest() -> Result<(), String>
{
    let szoveg = Szoveg::uj()?;
    szoveg.kereso_kitoltese("hó");
    vagolap_ir(Some("virág"));

    szoveg.valaszt(KERESO_MEZO, "Beillesztés")?;

    assert_eq!(szoveg.kereso_szoveg(), "hóvirág");
    assert_eq!(
        szoveg.kereses_jelzesei().last().map(String::as_str),
        Some("hóvirág")
    );
    Ok(())
}

#[test]
fn a_torles_csak_a_kijelolest_torli_a_vagolap_erintetlen_es_frissiti_a_keresest(
) -> Result<(), String> {
    let szoveg = Szoveg::uj()?;
    szoveg.kereso_kitoltese("almafa");
    vagolap_ir(Some("korabbi"));
    szoveg.elejet_kijelol(4)?;

    szoveg.valaszt(KERESO_MEZO, "Törlés")?;

    assert_eq!(szoveg.kereso_szoveg(), "fa");
    assert_eq!(vagolap_olvas().as_deref(), Some("korabbi"));
    assert_eq!(
        szoveg.kereses_jelzesei().last().map(String::as_str),
        Some("fa")
    );
    Ok(())
}

#[test]
fn az_osszes_kijelolese_az_egesz_szoveget_kijeloli() -> Result<(), String> {
    let szoveg = Szoveg::uj()?;
    szoveg.kereso_kitoltese("alma");
    szoveg.billentyu("Home")?;

    szoveg.valaszt(KERESO_MEZO, "Az összes kijelölése")?;
    // a kijelölt szöveget a következő karakter váltja le: a mező megtartotta a fókuszt is
    szoveg.ir("x");

    assert_eq!(szoveg.kereso_szoveg(), "x");
    Ok(())
}

#[test]
fn a_visszavonas_a_utolso_gepelest_vonja_vissza_es_frissiti_a_keresest() -> Result<(), String> {
    let szoveg = Szoveg::uj()?;
    szoveg.bal_kattint(KERESO_MEZO);
    szoveg.ir("alma");
    szoveg.kereses.borrow_mut().clear();

    szoveg.valaszt(KERESO_MEZO, "Visszavonás")?;

    assert_eq!(szoveg.kereso_szoveg(), "");
    assert_eq!(
        szoveg.kereses_jelzesei().last().map(String::as_str),
        Some("")
    );
    Ok(())
}

#[test]
fn az_atvetel_mappamezojenek_masolasa_es_beillesztese_a_mappa_utvonalat_viszi() -> Result<(), String>
{
    let szoveg = Szoveg::atvetel_nyitva("/minta/mappa")?;
    szoveg.valaszt(ATVETEL_MEZO, "Az összes kijelölése")?;
    szoveg.valaszt(ATVETEL_MEZO, "Másolás")?;
    assert_eq!(vagolap_olvas().as_deref(), Some("/minta/mappa"));

    vagolap_ir(Some("/masik/utvonal"));
    szoveg.valaszt(ATVETEL_MEZO, "Beillesztés")?;
    // a kijelölt útvonalat a beillesztett váltja le
    assert_eq!(
        szoveg.proba.app.get_picasa_source_folder(),
        "/masik/utvonal"
    );
    Ok(())
}

#[test]
fn az_atvetel_mappamezojenek_torlese_a_kijelolest_torli() -> Result<(), String> {
    let szoveg = Szoveg::atvetel_nyitva("/minta/mappa")?;
    szoveg.bal_kattint(ATVETEL_MEZO);
    szoveg.billentyu("Home")?;
    for _ in 0..7 {
        szoveg.billentyu("Shift+Right")?;
    }

    szoveg.valaszt(ATVETEL_MEZO, "Törlés")?;

    assert_eq!(szoveg.proba.app.get_picasa_source_folder(), "mappa");
    Ok(())
}

// ---------------------------------------------------------------- bezárás

#[test]
fn az_esc_csak_a_menut_zarja_a_kereses_es_a_mezo_valtozatlan() -> Result<(), String> {
    let szoveg = Szoveg::uj()?;
    szoveg.kereso_kitoltese("alma");
    szoveg.menut_nyit(KERESO_MEZO)?;

    szoveg.billentyu("Esc")?;

    assert!(!szoveg.nyitva(), "az Esc nem zárta a menüt");
    assert_eq!(szoveg.kereso_szoveg(), "alma", "az Esc törölte a keresést");
    assert!(
        szoveg.kereses_jelzesei().is_empty(),
        "az Esc keresést indított"
    );
    // a mező megtartja a fókuszt: a gépelés utána is a mezőbe megy
    szoveg.ir("x");
    assert_eq!(szoveg.kereso_szoveg(), "almax");
    Ok(())
}

#[test]
fn nyitott_menunel_a_gepeles_nem_jut_a_mezobe() -> Result<(), String> {
    let szoveg = Szoveg::uj()?;
    szoveg.kereso_kitoltese("alma");
    szoveg.menut_nyit(KERESO_MEZO)?;

    szoveg.ir("zzz");

    assert_eq!(szoveg.kereso_szoveg(), "alma");
    assert!(szoveg.kereses_jelzesei().is_empty());
    Ok(())
}

#[test]
fn a_menun_kivuli_kattintas_zarja_a_menut_es_nem_valtoztat_a_szovegen() -> Result<(), String> {
    let szoveg = Szoveg::uj()?;
    szoveg.kereso_kitoltese("alma");
    szoveg.menut_nyit(KERESO_MEZO)?;

    szoveg.bal_kattint(KIVUL);

    assert!(!szoveg.nyitva(), "a kívülre kattintás nem zárta a menüt");
    assert_eq!(szoveg.kereso_szoveg(), "alma");
    assert!(szoveg.kereses_jelzesei().is_empty());
    Ok(())
}

#[test]
fn az_atvetel_menujenek_esc_je_nem_zarja_be_a_parbeszedet() -> Result<(), String> {
    let szoveg = Szoveg::atvetel_nyitva("/minta/mappa")?;
    szoveg.menut_nyit(ATVETEL_MEZO)?;

    szoveg.billentyu("Esc")?;

    assert!(!szoveg.nyitva(), "az Esc nem zárta a menüt");
    assert!(
        szoveg.proba.app.get_picasa_dialog_open(),
        "az Esc bezárta a párbeszédet"
    );
    assert_eq!(szoveg.proba.app.get_picasa_source_folder(), "/minta/mappa");
    Ok(())
}

// ---------------------------------------------------------------- ami változatlan

#[test]
fn a_bal_kattintas_nem_nyit_menut_es_a_gepeles_a_mezobe_megy() -> Result<(), String> {
    let szoveg = Szoveg::uj()?;
    szoveg.bal_kattint(KERESO_MEZO);

    assert!(!szoveg.nyitva(), "a bal kattintás menüt nyitott");
    assert!(!szoveg.proba.app.get_nezo_nyitva());
    szoveg.ir("alma");
    assert_eq!(szoveg.kereso_szoveg(), "alma");
    assert_eq!(
        szoveg.kereses_jelzesei().last().map(String::as_str),
        Some("alma")
    );
    Ok(())
}

#[test]
fn a_jobb_kattintas_a_mezore_fokuszal_igy_az_esc_utan_a_gepeles_a_mezobe_megy() -> Result<(), String>
{
    let szoveg = Szoveg::uj()?;
    // a mező fókusz nélkül is megnyitja a menüt, és a menü bezárása után a gépelés a mezőbe megy
    szoveg.menut_nyit(KERESO_MEZO)?;
    szoveg.billentyu("Esc")?;
    szoveg.ir("kiwi");
    assert_eq!(szoveg.kereso_szoveg(), "kiwi");
    Ok(())
}
