//! A Nézet menü Kis és Normál indexképek tétele, a Ctrl+1 és a Ctrl+2 (#528).
//!
//! A mérce a PicasaPy `PicasaViewMenu.qml` (86-115. sor) és `PicasaMenuBar.qml` (616-629. sor): a
//! kis méret 96, a normál 144 képpont, a pipa a tényleges méretből jön, nézőben nincs pipa, a
//! billentyű nem él, a menüpont viszont átállítja a rácsot.

use std::path::{Path, PathBuf};
use std::sync::{mpsc, Arc};
use std::time::Duration;

use slint::platform::{Key, PointerEventButton, WindowEvent};
use slint::LogicalPosition;
use slint::{ComponentHandle, Model, Rgb8Pixel};

use super::super::Kezelo;
use super::Proba;
use crate::feladat::Sorban;
use crate::felulet_generalt::KeresoAllapot;
use crate::ures_allapot::tesztek::probaablak;
use crate::MenuAllapot;

const NEZET_MENU: i32 = 2;
const KIS: &str = "menuViewSmallThumbnails";
const NORMAL: &str = "menuViewNormalThumbnails";
/// A csúszka vájatának függőleges közepe a 680 px magas ablakon.
const VAJAT_Y: f32 = 606.0;
/// A vájat ezen x pontjain (a `talca_csuszka_tesztek.rs` képlete szerint) a csúszka pontosan 96,
/// illetve 144, a 620-as pontban pedig 95 képpontot ad.
const CSUSZKA_96: f32 = 620.8;
const CSUSZKA_144: f32 = 649.7;
const CSUSZKA_95: f32 = 620.0;
/// A kereső beviteli mezőjének egy pontja 1000 px széles ablakon.
const KERESO_MEZO: (f32, f32) = (700.0, 46.5);
const FOGANTYU_KERET: Rgb8Pixel = Rgb8Pixel::new(0xb5, 0xb5, 0xb5);

/// A próbapad és a Nézet menü címének helye (a címek csak egyszer jelentenek helyet).
struct Nezet {
    proba: Proba,
    cim: (f32, f32),
}

impl Nezet {
    fn uj() -> Result<Self, String> {
        Self::beallitassal(None)
    }

    fn beallitassal(iro: Option<crate::beallitas_tar::BeallitasIro>) -> Result<Self, String> {
        let proba = Proba::uj_beallitassal(680, iro)?;
        proba.menut_rajzol();
        let cim = proba
            .menupontok
            .borrow()
            .iter()
            .find(|(panel, sor, ..)| *panel == -1 && *sor == NEZET_MENU)
            .map(|(_, _, x, y, szel, mag)| (x + szel / 2.0, y + mag / 2.0))
            .ok_or("nem rajzolódott ki a Nézet menü címe")?;
        Ok(Self { proba, cim })
    }

    /// Valódi kattintás a Nézet menü címére.
    fn menut_nyit(&mut self) -> Result<(), String> {
        self.proba.menupontok.borrow_mut().clear();
        self.proba.kattint(self.cim.0, self.cim.1, &[]);
        self.proba.menut_rajzol();
        let nyitott = self.proba.app.global::<MenuAllapot>().get_nyitott();
        if nyitott != NEZET_MENU {
            return Err(format!("a Nézet menü nem nyílt meg: {nyitott}"));
        }
        Ok(())
    }

    /// A nyitott menü tételének modellsora és kirajzolt közepe.
    fn tetel(&self, azonosito: &str) -> Result<(crate::MenuTetel, (f32, f32)), String> {
        let menu = self.proba.app.global::<MenuAllapot>();
        let panel = menu
            .get_cimek()
            .row_data(NEZET_MENU as usize)
            .ok_or("nincs Nézet menücím")?
            .panel;
        let tetelek = menu
            .get_panelek()
            .row_data(panel as usize)
            .ok_or("nincs Nézet panel")?
            .tetelek;
        let (sor, tetel) = tetelek
            .iter()
            .enumerate()
            .find(|(_, tetel)| tetel.azonosito == azonosito)
            .ok_or_else(|| format!("nincs {azonosito} tétel"))?;
        let hely = self
            .proba
            .menupontok
            .borrow()
            .iter()
            .find(|(p, s, ..)| *p == panel && *s == sor as i32)
            .map(|(_, _, x, y, szel, mag)| (x + szel / 2.0, y + mag / 2.0))
            .ok_or_else(|| format!("nem rajzolódott ki a(z) {azonosito} tétel"))?;
        Ok((tetel, hely))
    }

    /// Valódi kattintás a menü címére, majd a tételre.
    fn menupontra_kattint(&mut self, azonosito: &str) -> Result<(), String> {
        self.menut_nyit()?;
        let (tetel, (x, y)) = self.tetel(azonosito)?;
        if tetel.tiltott {
            return Err(format!("a(z) {azonosito} tétel szürke"));
        }
        self.proba.kattint(x, y, &[]);
        Ok(())
    }

    /// A két tétel pipája a menü újranyitása után (Kis, Normál).
    fn pipak(&mut self) -> Result<(bool, bool), String> {
        self.menut_nyit()?;
        let eredmeny = (self.tetel(KIS)?.0.pipalt, self.tetel(NORMAL)?.0.pipalt);
        self.proba.app.global::<MenuAllapot>().invoke_zarj();
        self.proba.menut_rajzol();
        Ok(eredmeny)
    }

    /// Valódi Ctrl+szám, majd egy időzítőütem.
    fn ctrl_szam(&mut self, szam: &str) {
        let ablak = self.proba.app.window();
        ablak.dispatch_event(WindowEvent::KeyPressed {
            text: Key::Control.into(),
        });
        ablak.dispatch_event(WindowEvent::KeyPressed { text: szam.into() });
        ablak.dispatch_event(WindowEvent::KeyReleased { text: szam.into() });
        ablak.dispatch_event(WindowEvent::KeyReleased {
            text: Key::Control.into(),
        });
        self.proba.kezelo.utem(&self.proba.app);
    }

    fn csuszkara_kattint(&mut self, x: f32) {
        self.proba.kattint(x, VAJAT_Y, &[]);
    }

    /// Valódi húzás a fogantyúról a megadott x pontra.
    fn csuszkat_huz(&mut self, x: f32) {
        let ablak = self.proba.app.window();
        let kezdet = LogicalPosition::new(CSUSZKA_144, VAJAT_Y);
        let cel = LogicalPosition::new(x, VAJAT_Y);
        ablak.dispatch_event(WindowEvent::PointerMoved { position: kezdet });
        ablak.dispatch_event(WindowEvent::PointerPressed {
            position: kezdet,
            button: PointerEventButton::Left,
        });
        ablak.dispatch_event(WindowEvent::PointerMoved { position: cel });
        ablak.dispatch_event(WindowEvent::PointerReleased {
            position: cel,
            button: PointerEventButton::Left,
        });
        self.proba.kezelo.utem(&self.proba.app);
    }

    fn rajz(&self) -> Vec<Rgb8Pixel> {
        slint::platform::update_timers_and_animations();
        let mut puffer = vec![Rgb8Pixel::default(); 1000 * 680];
        for _ in 0..2 {
            self.proba.ablak.request_redraw();
            self.proba.ablak.draw_if_needed(|rajzolo| {
                rajzolo.render(&mut puffer, 1000);
            });
        }
        puffer
    }

    /// A rács a kért méretben áll: a felület, a modell oszlopszáma és sormagassága is.
    #[track_caller]
    fn racs_merete(&self, vart: f32) {
        assert_eq!(self.proba.app.get_cella_meret(), vart, "a felület mérete");
        let allapot = self.proba.kezelo.allapot.borrow();
        assert_eq!(f32::from(allapot.cella_meret()), vart, "a modell mérete");
        let oszlop =
            crate::elrendezes::oszlopok_merettel(self.proba.app.get_racs_szelesseg(), vart);
        assert_eq!(allapot.oszlop, oszlop, "a rács oszlopszáma");
        assert_eq!(
            self.proba.app.get_racs_sor_magassag(),
            allapot.sor_magassag_merettel(vart),
            "a sormagasság"
        );
    }

    /// A csúszka fogantyújának bal és jobb keretoszlopa a kirajzolt képen.
    #[track_caller]
    fn fogantyu_all(&self, bal: usize, jobb: usize) {
        let puffer = self.rajz();
        for x in [bal, jobb] {
            assert_eq!(puffer[605 * 1000 + x], FOGANTYU_KERET, "a fogantyú x={x}");
        }
    }
}

#[test]
fn a_menupontra_kattintva_a_racs_a_csuszka_es_a_pipa_egyutt_valt() -> Result<(), String> {
    let mut nezet = Nezet::uj()?;
    nezet.racs_merete(144.0);
    assert_eq!(nezet.pipak()?, (false, true), "induláskor a Normál pipált");

    nezet.menupontra_kattint(KIS)?;
    nezet.racs_merete(96.0);
    // 96 px-nél a fogantyú a foglalat 14. oszlopán kezdődik (598 + 14)
    nezet.fogantyu_all(612, 625);
    assert_eq!(nezet.pipak()?, (true, false));

    // a már pipált tételre kattintva a pipa megmarad
    nezet.menupontra_kattint(KIS)?;
    nezet.racs_merete(96.0);
    assert_eq!(nezet.pipak()?, (true, false));

    nezet.menupontra_kattint(NORMAL)?;
    nezet.racs_merete(144.0);
    nezet.fogantyu_all(641, 654);
    assert_eq!(nezet.pipak()?, (false, true));

    nezet.menupontra_kattint(NORMAL)?;
    assert_eq!(nezet.pipak()?, (false, true));
    Ok(())
}

#[test]
fn a_ctrl_1_es_ctrl_2_valodi_billentyuvel_valtja_a_meretet() -> Result<(), String> {
    let mut nezet = Nezet::uj()?;
    nezet.ctrl_szam("1");
    nezet.racs_merete(96.0);
    nezet.fogantyu_all(612, 625);
    assert_eq!(nezet.pipak()?, (true, false));

    nezet.ctrl_szam("2");
    nezet.racs_merete(144.0);
    nezet.fogantyu_all(641, 654);
    assert_eq!(nezet.pipak()?, (false, true));
    Ok(())
}

#[test]
fn a_pipa_a_csuszkaval_beallitott_tenyleges_meretet_koveti() -> Result<(), String> {
    let mut nezet = Nezet::uj()?;
    for (x, meret, pipak) in [
        (CSUSZKA_95, 95.0, (false, false)),
        (CSUSZKA_96, 96.0, (true, false)),
        (700.0, 227.0, (false, false)),
        (CSUSZKA_144, 144.0, (false, true)),
    ] {
        nezet.csuszkara_kattint(x);
        nezet.racs_merete(meret);
        assert_eq!(nezet.pipak()?, pipak, "a csúszka {meret} px-nél");
    }
    Ok(())
}

#[test]
fn a_keresomezoben_a_ket_billentyu_nem_valt_meretet() -> Result<(), String> {
    let mut nezet = Nezet::uj()?;
    nezet.csuszkara_kattint(CSUSZKA_96);
    nezet.racs_merete(96.0);
    nezet.proba.kattint(KERESO_MEZO.0, KERESO_MEZO.1, &[]);
    nezet.proba.menut_rajzol();
    for jel in ["a", "a"] {
        let ablak = nezet.proba.app.window();
        ablak.dispatch_event(WindowEvent::KeyPressed { text: jel.into() });
        ablak.dispatch_event(WindowEvent::KeyReleased { text: jel.into() });
    }
    assert_eq!(
        nezet.proba.app.global::<KeresoAllapot>().get_szoveg(),
        "aa",
        "a keresőmező fókuszban van"
    );

    nezet.ctrl_szam("2");
    assert_eq!(nezet.proba.app.get_cella_meret(), 96.0, "Ctrl+2 a mezőben");
    nezet.csuszkara_kattint(CSUSZKA_144);
    nezet.proba.kattint(KERESO_MEZO.0, KERESO_MEZO.1, &[]);
    nezet.proba.menut_rajzol();
    nezet.ctrl_szam("1");
    assert_eq!(nezet.proba.app.get_cella_meret(), 144.0, "Ctrl+1 a mezőben");
    Ok(())
}

#[test]
fn nyitott_nezoben_nincs_billentyu_es_pipa_a_menupont_viszont_atallit() -> Result<(), String> {
    let mut nezet = Nezet::uj()?;
    nezet.proba.app.set_nezo_nyitva(true);
    nezet.proba.menut_rajzol();

    nezet.ctrl_szam("1");
    assert_eq!(nezet.proba.app.get_cella_meret(), 144.0, "Ctrl+1 a nézőben");
    assert_eq!(nezet.pipak()?, (false, false), "nézőben nincs pipa");

    nezet.menupontra_kattint(KIS)?;
    assert_eq!(
        nezet.proba.app.get_cella_meret(),
        96.0,
        "a menüpont átállít"
    );
    assert!(nezet.proba.app.get_nezo_nyitva(), "a néző nyitva marad");
    assert_eq!(nezet.pipak()?, (false, false));

    nezet.ctrl_szam("2");
    assert_eq!(nezet.proba.app.get_cella_meret(), 96.0, "Ctrl+2 a nézőben");

    nezet.proba.app.set_nezo_nyitva(false);
    nezet.proba.menut_rajzol();
    nezet.racs_merete(96.0);
    assert_eq!(nezet.pipak()?, (true, false), "a néző bezárása után");
    Ok(())
}

/// A méret beállításának módja az újraindítás-próbában.
#[derive(Clone, Copy)]
enum Mod {
    Menu,
    Csuszka,
}

/// Egy ideiglenes beállításmappa a munkafa `.tmp` alatt; a végén törlődik.
struct Beallitasmappa(PathBuf);

impl Beallitasmappa {
    fn uj(nev: &str) -> Result<Self, String> {
        let ut = Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../.tmp")
            .join(format!("indexkep-{nev}-{}", std::process::id()));
        std::fs::create_dir_all(ut.join("kepek")).map_err(|h| h.to_string())?;
        Ok(Self(ut))
    }
}

impl Drop for Beallitasmappa {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

/// A méretet beállítja a programban, megvárja a beállításmentést, és a mentett fájlt adja.
fn beallit_es_ment(gyorstar: &Path, modja: Mod) -> Result<String, String> {
    let gyorstar = gyorstar.to_path_buf();
    std::thread::spawn(move || {
        let iro = crate::beallitas_tar::BeallitasIro::indit(gyorstar.clone());
        let mut nezet = Nezet::beallitassal(Some(iro))?;
        match modja {
            Mod::Menu => nezet.menupontra_kattint(KIS)?,
            Mod::Csuszka => nezet.csuszkat_huz(CSUSZKA_96),
        }
        nezet.racs_merete(96.0);
        let iro = nezet.proba.kezelo.oldalsav_kezelo.borrow().iro.clone();
        iro.ok_or("hiányzik a beállításíró")?.kivar();
        Ok(
            std::fs::read_to_string(gyorstar.join(crate::beallitas_tar::BEALLITAS_FAJL))
                .unwrap_or_default(),
        )
    })
    .join()
    .map_err(|_| "a beállító szál pánikolt".to_string())?
}

/// Új folyamat helyett új szálon új ablak, a program saját indulási útján a `gyorstar` mappából.
fn meret_ujrainditas_utan(gyorstar: &Path) -> Result<f32, String> {
    let gyorstar = gyorstar.to_path_buf();
    std::thread::spawn(move || {
        let (_ablak, app) = probaablak()?;
        let kepek = gyorstar.join("kepek");
        let (eredmeny_ki, be) = mpsc::channel();
        let (arc_ki, _arc_be) = mpsc::channel();
        let mut kezelo = Kezelo::uj(
            &app,
            kepek.clone(),
            Arc::new(Sorban::uj()),
            (eredmeny_ki, be),
            arc_ki,
            (Some(gyorstar.clone()), None),
            "none",
        );
        kezelo.olvasd_be(&gyorstar, &[kepek], true);
        kezelo.varj_indulora(&app, Duration::from_secs(20))?;
        kezelo.utem(&app);
        Ok(app.get_cella_meret())
    })
    .join()
    .map_err(|_| "az induló szál pánikolt".to_string())?
}

/// A menüből és a csúszka húzásával beállított méret ugyanazt menti, és újraindítás
/// után a rács és a csúszka is ott áll (#542).
#[test]
fn a_menubol_beallitott_meret_ujrainditas_utan_a_csuszkaeval_egyezik() -> Result<(), String> {
    let menu = Beallitasmappa::uj("menu")?;
    let csuszka = Beallitasmappa::uj("csuszka")?;
    let menu_fajl = beallit_es_ment(&menu.0, Mod::Menu)?;
    let csuszka_fajl = beallit_es_ment(&csuszka.0, Mod::Csuszka)?;
    assert_eq!(menu_fajl, csuszka_fajl, "a mentett beállítások");
    assert!(
        menu_fajl.contains("view/thumbScale=96"),
        "a mentett méret kulcsa: {menu_fajl}"
    );

    let menu_utan = meret_ujrainditas_utan(&menu.0)?;
    assert_eq!(menu_utan, meret_ujrainditas_utan(&csuszka.0)?);
    assert_eq!(menu_utan, 96.0, "a beállított méret újraindítás után");
    Ok(())
}

/// Hiányzó vagy hibás tárolt méretnél 144, tartományon kívülinél a csúszka határa
/// áll be, hiba nélkül (#542).
#[test]
fn a_hibas_tarolt_meret_144_a_tartomanyon_kivuli_hatar() -> Result<(), String> {
    for (nev, tartalom, vart) in [
        ("hianyzo", "", 144.0),
        ("hibas", "view/thumbScale=nem-szam\n", 144.0),
        ("kicsi", "view/thumbScale=10\n", 72.0),
        ("nagy", "view/thumbScale=999\n", 256.0),
    ] {
        let mappa = Beallitasmappa::uj(nev)?;
        std::fs::write(mappa.0.join(crate::beallitas_tar::BEALLITAS_FAJL), tartalom)
            .map_err(|h| h.to_string())?;
        assert_eq!(meret_ujrainditas_utan(&mappa.0)?, vart, "{nev}");
    }
    Ok(())
}
