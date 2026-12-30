//! A kétképes nézet kijelölt felének nagyítása és húzása (#1037), valódi egér- és
//! görgőeseményekkel. A várt értékek a futtatott PicasaPy-ról valók
//! (`tests/ketkep_nagyitas_1037_picasapy.py`, `viselkedes-1037.txt`): a húzás és a görgő az
//! egész képterületen a kijelölt felet mozgatja a határig, a másik kép nem mozdul.

use super::*;
use crate::felulet_generalt::{FigyelmeztetoAllapot, GyorsNezoAllapot, NezoNagyitasAllapot};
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
    keptar_mintaval(nev, "minta-1037.jpg", &["kep-0.jpg"])
}

fn keptar_mintaval(nev: &str, minta: &str, kepek: &[&str]) -> Result<Keptar, String> {
    let keptar = Keptar::uj(nev)?;
    let minta = picasapy_referencia_fajl(&format!("picasapy-ketkep/{minta}"))?;
    for kep in kepek {
        std::fs::copy(&minta, keptar.album.join(kep)).map_err(|hiba| hiba.to_string())?;
    }
    Ok(keptar)
}

impl Pad {
    fn nagyitas(&self) -> NezoNagyitasAllapot<'_> {
        self.proba.app.global::<NezoNagyitasAllapot>()
    }

    /// A teljes felbontású kép betöltése, ahogy a program indulásakor bekötődik.
    fn nagyito(&self) -> impl Sized {
        crate::gyorsnezo_932::bekot(
            &self.proba.app,
            &self.proba.kezelo.allapot,
            &self.proba.kezelo.modell,
        )
    }

    /// Két kattintás ütem nélkül egymás után; az első után a félváltás is lefut.
    fn dupla_kattint(&mut self, pont: Pont) {
        self.kattint(pont);
        self.kattint(pont);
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
        // a mérő is bezárt áttekintő ablakkal mér: az a másik fél fölé lóg (#1071)
        self.nagyitas().set_navigator_bezarva(true);
        self.proba.varj("a nagyított kép kirajzolva", |proba| {
            let nagyitas = proba.app.global::<NezoNagyitasAllapot>();
            let teljes = proba.app.global::<GyorsNezoAllapot>().get_teljes_kep();
            teljes.size().width > 0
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

    /// A jelvény sötétszürke képpontjai a jobb fél fölötti sávban (#1162).
    fn jelveny_pixelek(&mut self) -> usize {
        self.proba
            .rajzol()
            .enumerate_pixels()
            .filter(|(x, y, pixel)| {
                (600..1000).contains(x)
                    && (40..220).contains(y)
                    && **pixel == image::Rgb([102, 102, 102])
            })
            .count()
    }

    fn kivagas(&mut self, x: u32, y: u32) -> image::RgbImage {
        image::imageops::crop_imm(&self.proba.rajzol(), x, y, 120, 100).to_image()
    }
}

#[test]
fn a_kijelolt_fel_az_egesz_kepteruletrol_nagyithato_es_huzhato_1037() -> Result<(), String> {
    for (gomb, nezet, utana) in [(AB, 1, 1), (AA, 2, 0)] {
        mintas_keptar(&format!("1037-nagyitas-{nezet}"))?.futtat(move |mut pad| {
            let _nagyito = pad.nagyito();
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

            // illesztett képnél a másik félről indított húzás nem mozdít és nem vált félt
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

            // a résre kattintás nem vált, a másik kép üres sávjára kattintás igen; két egyforma
            // méretű képnél az eltolás is marad
            pad.kattint(RES);
            pad.proba.varj("egy ütem", |_| true)?;
            assert!(!pad.ketkep().get_jobb_fokusz(), "a rés nem vált félt");
            pad.kattint(JOBB_MARGO);
            pad.varj_allasra(nezet, true, utana)?;
            assert_eq!(pad.nagyitas().get_ertek(), 0.75, "a nagyítás marad");
            assert_eq!(pad.eltolas(), (139.0, 12.0), "az eltolás marad");
            Ok(())
        })?;
    }
    Ok(())
}

#[test]
fn a_tenyleges_meretu_es_a_huzott_ketkepes_nezet_a_picasapye_1037() -> Result<(), String> {
    mintas_keptar("1037-kep")?.futtat(|mut pad| {
        let _nagyito = pad.nagyito();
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

#[test]
fn allo_kepnel_a_jelveny_savja_nem_valt_es_a_huzas_hatara_a_teljes_fel_1037() -> Result<(), String>
{
    let kepek = ["kep-0.jpg", "kep-1.jpg"];
    for (gomb, nezet, utana) in [(AB, 1, 1), (AA, 2, 0)] {
        keptar_mintaval(&format!("1037-allo-{nezet}"), "minta-1037-allo.jpg", &kepek)?.futtat(
            move |mut pad| {
                let _nagyito = pad.nagyito();
                pad.kattint(gomb);
                pad.varj_allasra(nezet, false, 0)?;
                pad.nagyit(0.75, (480.0, 640.0))?;
                // a másik fél fölött a jelvénynek fenntartott sáv nem vált félt
                pad.kattint(JOBB_MARGO);
                pad.proba.varj("egy ütem", |_| true)?;
                assert!(!pad.ketkep().get_jobb_fokusz(), "a sáv nem vált félt");

                pad.huz_es_mer(JOBB_KEP, (40.0, 30.0), (40.0, 30.0), "álló kép");
                if nezet == 1 {
                    pad.hasonlit("allo-huzva", BAL_FEL)?;
                }
                // egyforma méretű képnél a váltás az eltolást is megtartja
                pad.kattint(JOBB_KEP);
                pad.varj_allasra(nezet, true, utana)?;
                assert_eq!(pad.eltolas(), (40.0, 30.0), "az eltolás marad");
                pad.kattint(BAL_KEP);
                pad.varj_allasra(nezet, false, 0)?;
                pad.huz_es_mer(JOBB_KEP, (170.0, 150.0), (69.0, 92.0), "a jobb alsó határ");
                pad.huz_es_mer(JOBB_KEP, (170.0, -150.0), (69.0, -58.0), "fölfelé");
                pad.huz_es_mer(JOBB_KEP, (170.0, -150.0), (69.0, -92.0), "a felső határ");
                Ok(())
            },
        )?;
    }
    Ok(())
}

#[test]
fn dupla_kattintas_a_resen_es_a_masik_kepen_is_illeszt_1037() -> Result<(), String> {
    mintas_keptar("1037-dupla")?.futtat(|mut pad| {
        let _nagyito = pad.nagyito();
        pad.kattint(AB);
        pad.varj_allasra(1, false, 0)?;
        pad.nagyit(0.75, (640.0, 480.0))?;
        pad.huz_es_mer(JOBB_KEP, (60.0, 30.0), (60.0, 12.0), "a másik képről");
        pad.dupla_kattint(RES);
        assert_eq!(
            pad.nagyitas().get_ertek(),
            0.0,
            "a rés dupla kattintása illeszt"
        );
        assert_eq!(pad.eltolas(), (0.0, 0.0));
        pad.varj_allasra(1, false, 0)?;

        pad.nagyit(0.75, (640.0, 480.0))?;
        pad.dupla_kattint(JOBB_KEP);
        pad.varj_allasra(1, true, 1)?;
        assert_eq!(
            pad.nagyitas().get_ertek(),
            0.0,
            "a másik kép dupla kattintása is"
        );
        Ok(())
    })
}

#[test]
fn a_masik_fel_folott_a_gorgo_lapoz_es_vagas_kozben_nincs_huzas_1037() -> Result<(), String> {
    mintas_keptar("1037-lapoz")?.futtat(|mut pad| {
        let _nagyito = pad.nagyito();
        pad.kattint(AB);
        pad.varj_allasra(1, false, 0)?;
        // a Vágás csempéje
        let menu = pad.proba.app.global::<crate::MenuAllapot>().get_magassag();
        pad.kattint((59.0, menu + 123.0));
        pad.proba.varj("a vágás eszköze", |proba| {
            proba.app.get_szerkeszto_allapot().aktiv_eszkoz == "crop"
        })?;
        pad.nagyitas().set_ertek(0.75);
        pad.huz_es_mer(JOBB_KEP, (60.0, 30.0), (0.0, 0.0), "vágás közben");
        pad.proba
            .app
            .invoke_szerkeszto_esemeny("crop-cancel".into(), 0.0);
        pad.proba.varj("a vágás vége", |proba| {
            proba.app.get_szerkeszto_allapot().aktiv_eszkoz.is_empty()
        })?;
        let (x, y) = JOBB_KEP;
        pad.proba
            .app
            .window()
            .dispatch_event(WindowEvent::PointerScrolled {
                position: LogicalPosition::new(x, y),
                delta_x: 0.0,
                delta_y: -60.0,
            });
        pad.proba.varj("a kijelölt fél lapoz", |proba| {
            proba.kezelo.allapot.borrow().nezett != Some(0)
        })
    })
}

#[test]
fn a_forgatott_kepek_tenyleges_merete_mindket_felen_a_fajle_1037() -> Result<(), String> {
    // a PicasaPy `test_1_az_1_forgatott_kepnel_3760.py` kettős nézetű esetei
    for (nev, elso, masodik) in [("a90-b270", 1, 3), ("a270-b90", 3, 1)] {
        let kepek = ["kep-0.jpg", "kep-1.jpg"];
        let keptar = keptar_mintaval(&format!("1037-{nev}"), "minta-1037.jpg", &kepek)?;
        let ini =
            format!("[kep-0.jpg]\nrotate=rotate({elso})\n[kep-1.jpg]\nrotate=rotate({masodik})\n");
        std::fs::write(keptar.album.join(".picasa.ini"), ini).map_err(|hiba| hiba.to_string())?;
        keptar.futtat(move |mut pad| {
            let _nagyito = pad.nagyito();
            pad.kattint(AB);
            pad.varj_allasra(1, false, 0)?;
            assert_eq!(
                pad.proba.app.get_nezo_forgatas(),
                elso,
                "a bal kép forgatása"
            );
            pad.nagyit(0.5, (240.0, 320.0))?;
            pad.kattint(FOKUSZ_GOMB);
            pad.varj_allasra(1, true, 1)?;
            assert_eq!(
                pad.proba.app.get_nezo_forgatas(),
                masodik,
                "a jobb kép forgatása"
            );
            pad.nagyit(0.5, (240.0, 320.0))
        })?;
    }
    Ok(())
}

#[test]
fn eltero_meretu_nagy_kepnel_a_valtas_az_eltolast_a_hatarra_vagja_1037() -> Result<(), String> {
    // a várt értékek: `viselkedes-1037-nagy.txt`
    let keptar = Keptar::uj("1037-nagy")?;
    for (nev, szel, mag) in [("kep-0.jpg", 1600, 1200), ("kep-1.jpg", 1000, 1400)] {
        image::RgbImage::from_pixel(szel, mag, image::Rgb([70, 110, 160]))
            .save(keptar.album.join(nev))
            .map_err(|hiba| hiba.to_string())?;
    }
    keptar.futtat(|mut pad| {
        let _nagyito = pad.nagyito();
        pad.kattint(AB);
        pad.varj_allasra(1, false, 0)?;
        pad.nagyit(0.5, (1600.0, 1200.0))?;
        for lepes in 1..=3_u8 {
            let lepes = f32::from(lepes);
            let vart = (160.0 * lepes, 100.0 * lepes);
            pad.huz_es_mer(JOBB_KEP, (160.0, 100.0), vart, "nagy kép");
        }
        for (pont, jobb, nezett, rajz) in [
            (JOBB_KEP, true, 1, (1000.0, 1400.0)),
            (BAL_KEP, false, 0, (1600.0, 1200.0)),
        ] {
            pad.kattint(pont);
            pad.varj_allasra(1, jobb, nezett)?;
            pad.nagyit(0.5, rajz)?;
            pad.proba.varj("egy ütem", |_| true)?;
            assert_eq!(pad.eltolas(), (329.0, 300.0), "váltás, jobb fél: {jobb}");
        }

        // egymás alatt a két fél: a jelvény sávja balra van, a határ itt is a teljes fél
        pad.kattint(ELRENDEZES_GOMB);
        pad.nagyit(0.5, (1600.0, 1200.0))?;
        let also: Pont = (700.0, 440.0);
        for _ in 0..6 {
            pad.proba.huz(also.0, also.1, also.0 + 160.0, also.1 + 90.0);
        }
        assert_eq!(
            pad.eltolas(),
            (454.0, 488.0),
            "függőleges elrendezés határa"
        );
        pad.kattint(also);
        pad.varj_allasra(1, true, 1)?;
        pad.nagyit(0.5, (1000.0, 1400.0))?;
        pad.proba.varj("egy ütem", |_| true)?;
        assert_eq!(pad.eltolas(), (154.0, 488.0), "függőleges váltás");
        Ok(())
    })
}

#[test]
fn a_jelveny_a_kep_hatarra_vagott_eltolasat_koveti_1162() -> Result<(), String> {
    // képváltáskor, amíg az új kép mérete ismeretlen, és olvashatatlan képnél is a
    // jelvény a kép határra vágott eltolásával kerül a helyére, nem a tárolt, nagyobb
    // eltolással: az utóbbi mellett a jelvény nem áll a jobb fél fölötti sávban (#1162)
    for olvashatatlan in [false, true] {
        let nev = if olvashatatlan {
            "1162-olvashatatlan"
        } else {
            "1162-ismeretlen-meret"
        };
        let keptar = Keptar::uj(nev)?;
        image::RgbImage::from_pixel(1600, 1200, image::Rgb([70, 110, 160]))
            .save(keptar.album.join("kep-0.jpg"))
            .map_err(|hiba| hiba.to_string())?;
        if olvashatatlan {
            std::fs::write(keptar.album.join("kep-1.jpg"), b"nem kep")
                .map_err(|hiba| hiba.to_string())?;
        } else {
            image::RgbImage::from_pixel(1000, 1400, image::Rgb([160, 110, 70]))
                .save(keptar.album.join("kep-1.jpg"))
                .map_err(|hiba| hiba.to_string())?;
        }
        keptar.futtat(move |mut pad| {
            let _nagyito = pad.nagyito();
            if olvashatatlan {
                // a sérült kép üzenete a nézőnél később is feljöhet, és elnyelné a kattintást
                pad.proba.varj("a sérült kép üzenete", |proba| {
                    proba.app.global::<FigyelmeztetoAllapot>().get_ablak() == 5
                })?;
                pad.proba.app.global::<FigyelmeztetoAllapot>().set_ablak(0);
            }
            pad.kattint(AB);
            if olvashatatlan {
                // a másik fél képe olvashatatlan, ezért üres marad
                pad.proba.varj("a bal kép kijelölve", |proba| {
                    proba.app.global::<KetkepAllapot>().get_nezet() == 1
                        && proba.kezelo.allapot.borrow().nezett == Some(0)
                        && proba.app.get_szerkeszto_allapot().szerkesztheto
                })?;
            } else {
                pad.varj_allasra(1, false, 0)?;
            }
            pad.nagyit(0.5, (1600.0, 1200.0))?;
            for lepes in 1..=3_u8 {
                let lepes = f32::from(lepes);
                pad.huz_es_mer(
                    JOBB_KEP,
                    (160.0, 100.0),
                    (160.0 * lepes, 100.0 * lepes),
                    "nagy kép",
                );
            }

            // valódi kattintással vált a jobb félre: az új kép mérete még ismeretlen,
            // a tárolt eltolás marad, a jelvény mégis a jobb fél fölött áll
            pad.kattint(JOBB_KEP);
            assert_eq!(
                pad.proba.app.global::<GyorsNezoAllapot>().get_fajl_szel(),
                0,
                "olvashatatlan: {olvashatatlan}, a méret még ismeretlen"
            );
            assert_eq!(pad.eltolas(), (480.0, 300.0), "a tárolt eltolás marad");
            assert!(
                pad.jelveny_pixelek() > 1000,
                "olvashatatlan: {olvashatatlan}, a jelvény a jobb fél fölött"
            );

            if olvashatatlan {
                // a sikertelen betöltés válasza is megérkezett: a jelvény és a tárolt eltolás
                // ezután is változatlan
                pad.proba.varj("az olvashatatlan kép hibája", |proba| {
                    proba.kezelo.allapot.borrow().nezett == Some(1)
                        && proba.app.global::<KetkepAllapot>().get_jobb_fokusz()
                        && crate::nezo_felirat::nagy_kep_elmaradt_e()
                })?;
                pad.proba.varj("egy ütem", |_| true)?;
                assert_eq!(pad.eltolas(), (480.0, 300.0));
                assert!(
                    pad.jelveny_pixelek() > 1000,
                    "olvashatatlan képnél is a helyén a jelvény"
                );
            } else {
                // betöltés után a tárolt eltolás is az új kép határára vágódik
                pad.varj_allasra(1, true, 1)?;
                pad.nagyit(0.5, (1000.0, 1400.0))?;
                pad.proba.varj("egy ütem", |_| true)?;
                assert_eq!(pad.eltolas(), (329.0, 300.0), "betöltés után");
            }
            Ok(())
        })?;
    }
    Ok(())
}
