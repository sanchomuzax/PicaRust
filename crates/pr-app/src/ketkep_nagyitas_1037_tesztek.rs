//! A kétképes nézet kijelölt felének nagyítása és húzása (#1037), valódi egér- és
//! görgőeseményekkel. A várt értékek a futtatott PicasaPy-ról valók
//! (`tests/ketkep_nagyitas_1037_picasapy.py`, `viselkedes-1037.txt`): a húzás és a görgő az
//! egész képterületen a kijelölt felet mozgatja a határig, a másik kép nem mozdul.

use super::*;
use crate::felulet_generalt::{GyorsNezoAllapot, NezoNagyitasAllapot};
use slint::platform::{Key, PointerEventButton, WindowEvent};
use slint::{ComponentHandle, LogicalPosition, SharedString};

/// A két fél közti 8 képpontos rés közepe.
const RES: Pont = (640.0, 317.0);
/// Az üres sáv a bal és a jobb kép fölött.
const BAL_MARGO: Pont = (465.0, 95.0);
const JOBB_MARGO: Pont = (815.0, 95.0);

/// A kijelölt, bal fél kerete.
const BAL_FEL: Terulet = (294, 89, 342, 456);

/// A próbák közös képtára, amelyben az első kép a mérő kockás mintája.
fn mintas_keptar(nev: &str) -> Result<Keptar, String> {
    let keptar = Keptar::uj(nev)?;
    let minta = picasapy_referencia_fajl("picasapy-ketkep/minta-1037.jpg")?;
    std::fs::copy(minta, keptar.album.join("kep-0.jpg")).map_err(|hiba| hiba.to_string())?;
    Ok(keptar)
}

impl Pad {
    fn nagyitas(&self) -> NezoNagyitasAllapot<'_> {
        self.proba.app.global::<NezoNagyitasAllapot>()
    }

    fn eltolas(&self) -> (f32, f32) {
        (self.nagyitas().get_pan_x(), self.nagyitas().get_pan_y())
    }

    /// Ctrl+görgő egy fogással a megadott pont fölött.
    fn ctrl_gorget(&mut self, (x, y): Pont) {
        let ablak = self.proba.app.window();
        let ctrl: SharedString = Key::Control.into();
        ablak.dispatch_event(WindowEvent::KeyPressed { text: ctrl.clone() });
        ablak.dispatch_event(WindowEvent::PointerScrolled {
            position: LogicalPosition::new(x, y),
            delta_x: 0.0,
            delta_y: 60.0,
        });
        ablak.dispatch_event(WindowEvent::KeyReleased { text: ctrl });
    }

    /// A megadott értékre nagyít, és megvárja a teljes felbontású kép kirajzolását.
    fn nagyit(&mut self, ertek: f32, (szel, mag): Pont) -> Result<(), String> {
        self.nagyitas().set_ertek(ertek);
        self.proba.varj("a nagyított kép kirajzolva", |proba| {
            let nagyitas = proba.app.global::<NezoNagyitasAllapot>();
            let teljes = proba.app.global::<GyorsNezoAllapot>().get_teljes_kep();
            teljes.size().width == 320
                && (nagyitas.get_rajz_szel() - szel).abs() < 0.1
                && (nagyitas.get_rajz_mag() - mag).abs() < 0.1
        })
    }

    /// Húzás, amely után az eltolás a várt, a kijelölés pedig marad.
    fn huz_es_mer(&mut self, honnan: Pont, d: Pont, vart: Pont, eset: &str) {
        self.proba
            .huz(honnan.0, honnan.1, honnan.0 + d.0, honnan.1 + d.1);
        let (x, y) = self.eltolas();
        assert!(
            (x - vart.0).abs() <= 0.6 && (y - vart.1).abs() <= 0.6,
            "{eset}: az eltolás {x}, {y}, a PicasaPy-ban {vart:?}"
        );
        assert!(!self.ketkep().get_jobb_fokusz(), "{eset}: nem vált félt");
    }

    fn kivagas(&mut self, x: u32, y: u32) -> image::RgbImage {
        image::imageops::crop_imm(&self.proba.rajzol(), x, y, 120, 100).to_image()
    }
}

#[test]
fn a_kijelolt_fel_az_egesz_kepteruletrol_nagyithato_es_huzhato_1037() -> Result<(), String> {
    for (gomb, nezet, utana) in [(AB, 1, 1), (AA, 2, 0)] {
        mintas_keptar(&format!("1037-nagyitas-{nezet}"))?.futtat(move |mut pad| {
            let _nagyito = crate::gyorsnezo_932::bekot(
                &pad.proba.app,
                &pad.proba.kezelo.allapot,
                &pad.proba.kezelo.modell,
            );
            pad.kattint(gomb);
            pad.varj_allasra(nezet, false, 0)?;

            // Ctrl+görgő a másik félen, a résen és a képterület szélén: mind a kijelöltet nagyítja
            for (lepes, pont) in [(1.0, JOBB_KEP), (2.0, RES), (3.0, (288.0, 317.0))] {
                pad.ctrl_gorget(pont);
                assert!(
                    (pad.nagyitas().get_ertek() - 0.05 * lepes).abs() < 0.001,
                    "mód {nezet}: Ctrl+görgő itt: {pont:?}"
                );
            }

            // 1,01-szeres nagyítás alatt nincs mit húzni
            pad.nagyitas().set_ertek(0.0);
            pad.huz_es_mer(JOBB_KEP, (60.0, 0.0), (0.0, 0.0), "illesztve");

            pad.nagyit(0.75, (640.0, 480.0))?;
            let (masik, kijelolt) = (pad.kivagas(755, 260), pad.kivagas(350, 260));
            pad.huz_es_mer(JOBB_KEP, (60.0, 30.0), (60.0, 12.0), "a másik képről");
            assert_eq!(pad.kivagas(755, 260), masik, "a másik kép áll");
            assert_eq!(
                pad.kivagas(410, 272),
                kijelolt,
                "a kijelölt kép 60, 12 képponttal mozdult"
            );
            pad.huz_es_mer(RES, (20.0, 0.0), (80.0, 12.0), "a résről");
            pad.huz_es_mer(BAL_MARGO, (10.0, 0.0), (90.0, 12.0), "a kép fölötti sávról");
            pad.huz_es_mer(BAL_KEP, (10.0, 0.0), (100.0, 12.0), "a kijelölt félről");

            // a határon túl húzva megáll, és visszafelé az első képponttól mozdul
            let (x, y) = JOBB_KEP;
            let ablak = pad.proba.app.window();
            let mozgat = |x: f32| {
                let position = LogicalPosition::new(x, y);
                ablak.dispatch_event(WindowEvent::PointerMoved { position });
            };
            mozgat(x);
            let button = PointerEventButton::Left;
            let position = LogicalPosition::new(x, y);
            ablak.dispatch_event(WindowEvent::PointerPressed { position, button });
            mozgat(x + 150.0);
            assert_eq!(pad.eltolas(), (149.0, 12.0), "a PicasaPy határa");
            mozgat(x + 140.0);
            assert_eq!(pad.eltolas(), (139.0, 12.0), "visszafelé azonnal mozdul");
            let position = LogicalPosition::new(x + 140.0, y);
            ablak.dispatch_event(WindowEvent::PointerReleased { position, button });
            pad.proba.varj("egy ütem", |_| true)?;
            assert!(!pad.ketkep().get_jobb_fokusz(), "a húzás nem vált félt");

            // a résre kattintás nem vált, a másik fél üres sávjára kattintás igen
            pad.kattint(RES);
            pad.proba.varj("egy ütem", |_| true)?;
            assert!(!pad.ketkep().get_jobb_fokusz(), "a rés nem vált félt");
            pad.kattint(JOBB_MARGO);
            pad.varj_allasra(nezet, true, utana)?;
            assert_eq!(pad.nagyitas().get_ertek(), 0.75, "a nagyítás marad");
            assert_eq!(pad.eltolas(), (0.0, 0.0), "az eltolás nullázódik");
            Ok(())
        })?;
    }
    Ok(())
}

#[test]
fn a_tenyleges_meretu_es_a_huzott_ketkepes_nezet_a_picasapye_1037() -> Result<(), String> {
    mintas_keptar("1037-kep")?.futtat(|mut pad| {
        let _nagyito = crate::gyorsnezo_932::bekot(
            &pad.proba.app,
            &pad.proba.kezelo.allapot,
            &pad.proba.kezelo.modell,
        );
        pad.kattint(AB);
        pad.varj_allasra(1, false, 0)?;
        pad.nagyit(0.5, (320.0, 240.0))?;
        pad.hasonlit("ab-tenyleges", BAL_FEL)?;
        pad.nagyit(0.75, (640.0, 480.0))?;
        pad.hasonlit("ab-nagyitva", BAL_FEL)?;
        pad.huz_es_mer(JOBB_KEP, (60.0, 30.0), (60.0, 12.0), "a másik képről");
        pad.hasonlit("ab-nagyitva-huzva", BAL_FEL)?;
        // a jelvény a húzást követi, a másik kép áll
        pad.hasonlit("ab-nagyitva-huzva", (549, 148, 86, 26))?;
        pad.hasonlit("ab-nagyitva-huzva", (644, 89, 342, 340))
    })
}

#[test]
fn a_masik_felen_a_jobb_gomb_a_nezo_helyi_menujet_nyitja_1037() -> Result<(), String> {
    Keptar::uj("1037-helyi-menu")?.futtat(|mut pad| {
        pad.kattint(AB);
        pad.varj_allasra(1, false, 0)?;
        for (x, y) in [JOBB_KEP, JOBB_MARGO] {
            let nyitasok = std::rc::Rc::new(std::cell::Cell::new(0));
            let szamlalo = std::rc::Rc::clone(&nyitasok);
            let helyi = pad
                .proba
                .app
                .global::<crate::felulet_generalt::HelyiMenuAllapot>();
            helyi.on_nezo_kerve(move |_, _| szamlalo.set(szamlalo.get() + 1));
            let position = LogicalPosition::new(x, y);
            let button = PointerEventButton::Right;
            let ablak = pad.proba.app.window();
            ablak.dispatch_event(WindowEvent::PointerMoved { position });
            ablak.dispatch_event(WindowEvent::PointerPressed { position, button });
            ablak.dispatch_event(WindowEvent::PointerReleased { position, button });
            assert_eq!(nyitasok.get(), 1, "a menü kérése itt: {x}, {y}");
        }
        assert!(!pad.ketkep().get_jobb_fokusz(), "a jobb gomb nem vált félt");
        Ok(())
    })
}
