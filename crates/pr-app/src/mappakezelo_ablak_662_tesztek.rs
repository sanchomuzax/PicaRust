//! A Mappakezelő ablaka, fája és figyelt listája az eredeti Picasa szerint (#662): a párbeszéd
//! mozgatható és átméretezhető, a fa és a lista vele nő, a gyökerek saját ikont kapnak, a figyelt
//! mappa megkülönböztető vége mindig látszik, a nem elérhető mappa jelet kap.

use std::cell::Cell;
use std::rc::Rc;
use std::thread;

use slint::platform::software_renderer::MinimalSoftwareWindow;
use slint::platform::{PointerEventButton, WindowEvent};
use slint::{LogicalPosition, ModelRc, PhysicalSize, Rgb8Pixel, VecModel};

use crate::{AppWindow, MappakezeloFigyelt, MappakezeloSor};

const SZEL: u32 = 1000;
const MAG: u32 = 680;
/// A középre állított, 550 x 478-as párbeszéd bal felső sarka; a tartalom a 28 képpontos címsor
/// alatt kezdődik.
const PANEL_X: u32 = 225;
const PANEL_Y: u32 = 101;
const TARTALOM_Y: u32 = PANEL_Y + 28;
/// A figyelt lista belseje induló méretnél: a jobb oszlop 280-nál kezdődik, a lista 332-nél.
const LISTA_X: u32 = PANEL_X + 281;
const LISTA_Y: u32 = TARTALOM_Y + 333;
const LISTA_SZEL: u32 = 264;
const SORMAGASSAG: u32 = 22;
const KERET: [u8; 3] = [0xcd, 0xcd, 0xcd];

struct Ablak {
    ablak: Rc<MinimalSoftwareWindow>,
    app: AppWindow,
}

impl Ablak {
    fn nyit(sorok: Vec<MappakezeloSor>, figyelt: Vec<MappakezeloFigyelt>) -> Result<Self, String> {
        let (ablak, app) = crate::ures_allapot::tesztek::probaablak()?;
        ablak.set_size(PhysicalSize::new(SZEL, MAG));
        app.set_mappakezelo_sorok(ModelRc::new(VecModel::from(sorok)));
        app.set_mappakezelo_figyelt(ModelRc::new(VecModel::from(figyelt)));
        app.set_mappakezelo_kijelolt_allapot("once".into());
        app.set_mappakezelo_arc_bekapcsolva(true);
        app.set_mappakezelo_nyitva(true);
        let proba = Self { ablak, app };
        let _ = proba.rajz();
        Ok(proba)
    }

    /// Két rajz: a listák sorai az elsőnél jönnek létre, és a `changed` kezelők is lefutnak.
    fn rajz(&self) -> image::RgbImage {
        let szel = SZEL as usize;
        let mut puffer = vec![Rgb8Pixel::default(); szel * MAG as usize];
        for _ in 0..2 {
            slint::platform::update_timers_and_animations();
            self.ablak.request_redraw();
            self.ablak.draw_if_needed(|rajzolo| {
                rajzolo.render(&mut puffer, szel);
            });
        }
        image::RgbImage::from_fn(SZEL, MAG, |x, y| {
            let pont = puffer[y as usize * szel + x as usize];
            image::Rgb([pont.r, pont.g, pont.b])
        })
    }

    fn mozdit(&self, x: f32, y: f32) {
        self.ablak.dispatch_event(WindowEvent::PointerMoved {
            position: LogicalPosition::new(x, y),
        });
    }

    fn huz(&self, honnan: (f32, f32), hova: (f32, f32)) {
        let gomb = PointerEventButton::Left;
        self.mozdit(honnan.0, honnan.1);
        self.ablak.dispatch_event(WindowEvent::PointerPressed {
            position: LogicalPosition::new(honnan.0, honnan.1),
            button: gomb,
        });
        self.mozdit(hova.0, hova.1);
        self.ablak.dispatch_event(WindowEvent::PointerReleased {
            position: LogicalPosition::new(hova.0, hova.1),
            button: gomb,
        });
        let _ = self.rajz();
    }

    fn tartalom(&self) -> (f32, f32) {
        (
            self.app.get_mappakezelo_tartalom_x(),
            self.app.get_mappakezelo_tartalom_y(),
        )
    }
}

/// A Slint-platform szálanként egyszer állítható be: minden próba saját szálon fut.
fn szalon(proba: fn() -> Result<(), String>) -> Result<(), String> {
    thread::spawn(proba)
        .join()
        .map_err(|_| "a Slint-próbaszál pánikolt".to_owned())?
}

fn sor(nev: &str, ikon: &str, allapot: &str) -> MappakezeloSor {
    MappakezeloSor {
        nev: nev.into(),
        ut: format!("/meres/{nev}").into(),
        ikon: ikon.into(),
        allapot: allapot.into(),
        ..MappakezeloSor::default()
    }
}

fn figyelt(eleje: &str, vege: &str, hianyzik: bool) -> MappakezeloFigyelt {
    MappakezeloFigyelt {
        ut: format!("{eleje}{vege}").into(),
        eleje: eleje.into(),
        vege: vege.into(),
        hianyzik,
    }
}

#[test]
fn a_parbeszed_a_cimsoranal_fogva_mozgathato_662() -> Result<(), String> {
    szalon(|| {
        let proba = Ablak::nyit(vec![sor("keptar", "", "once")], Vec::new())?;
        assert_eq!(proba.tartalom(), (225.0, 129.0), "középen, 550 x 450");

        proba.huz((285.0, 115.0), (345.0, 155.0));
        assert_eq!(proba.tartalom(), (285.0, 169.0), "a húzás útját követi");

        // a főablakból nem húzható ki: a jobb alsó saroknál megáll
        proba.huz((405.0, 155.0), (990.0, 670.0));
        assert_eq!(proba.tartalom(), (450.0, 230.0));
        // és a bal felső saroknál is
        proba.huz((500.0, 215.0), (5.0, 5.0));
        assert_eq!(proba.tartalom(), (0.0, 28.0));
        Ok(())
    })
}

#[test]
fn a_fogantyuval_a_fa_es_a_figyelt_lista_az_ablakkal_egyutt_no_662() -> Result<(), String> {
    szalon(|| {
        let proba = Ablak::nyit(vec![sor("keptar", "", "once")], Vec::new())?;
        let (fa_szel, ok_y) = (
            proba.app.get_mappakezelo_fa_szel(),
            proba.app.get_mappakezelo_ok_y(),
        );
        assert_eq!(fa_szel, 264.0, "induló méret: a fa a tartalom fele");
        let elotte = proba.rajz();
        // a figyelt lista kerete: a jobb széle 770-nél, az alja 542-nél áll
        assert_eq!(elotte.get_pixel(770, 500).0, KERET);
        assert_eq!(elotte.get_pixel(700, 542).0, KERET);

        // a jobb alsó sarok fogantyúja 100 képponttal jobbra, 60-nal lejjebb
        proba.huz((770.0, 574.0), (870.0, 634.0));
        assert_eq!(proba.tartalom(), (225.0, 129.0), "a bal felső sarok marad");
        assert_eq!(
            proba.app.get_mappakezelo_fa_szel(),
            314.0,
            "a fa szélesedik"
        );
        assert_eq!(
            proba.app.get_mappakezelo_ok_y(),
            ok_y + 60.0,
            "a gombsor lejjebb"
        );
        let utana = proba.rajz();
        // a fa és a figyelt lista alja 60-nal lejjebb, a lista jobb széle 100-zal jobbra
        assert_eq!(utana.get_pixel(300, 602).0, KERET, "a fa alja");
        assert_eq!(utana.get_pixel(700, 602).0, KERET, "a figyelt lista alja");
        assert_eq!(
            utana.get_pixel(870, 500).0,
            KERET,
            "a figyelt lista jobb széle"
        );
        assert_eq!(utana.get_pixel(770, 500).0, [0xff; 3], "a lista belseje");
        // a csoportkeret nem nyúlik: 231 képpont széles marad (555-től 785-ig)
        assert_eq!(utana.get_pixel(785, 350).0, KERET);
        assert_eq!(utana.get_pixel(800, 350).0, [0xea; 3]);

        // a legkisebb méretnél megáll: a csoportkeret és a lista egy sora még elfér
        proba.huz((870.0, 634.0), (230.0, 110.0));
        assert_eq!(proba.app.get_mappakezelo_fa_szel(), 234.0);
        assert_eq!(proba.tartalom(), (225.0, 129.0));
        Ok(())
    })
}

#[test]
fn a_fa_gyokerei_sajat_ikont_kapnak_662() -> Result<(), String> {
    szalon(|| {
        let proba = Ablak::nyit(
            vec![
                sor("Asztal", "asztal", "none"),
                sor("Képek", "kepek", "always"),
                sor("Dokumentumok", "dokumentumok", "once"),
                sor("C:", "meghajto", "none"),
                sor("P:", "halozat", "none"),
                sor("mappa", "", "once"),
            ],
            Vec::new(),
        )?;
        let kep = proba.rajz();
        // az ikon 16 x 16-os doboza a sorban: a fa belseje 5-nél, az ikon 38-nál kezdődik
        let ikon = |sorszam: u32, x: u32, y: u32| {
            kep.get_pixel(
                PANEL_X + 43 + x,
                TARTALOM_Y + 28 + sorszam * SORMAGASSAG + y,
            )
            .0
        };
        assert_eq!(ikon(0, 7, 6), [0x39, 0xa7, 0xe8], "Asztal: képernyő");
        assert_eq!(ikon(1, 3, 4), [0xcf, 0xe9, 0xfb], "Képek: kép");
        assert_eq!(ikon(2, 3, 5), [0x7a, 0x87, 0x94], "Dokumentumok: lap");
        assert_eq!(ikon(3, 5, 7), [0xd5, 0xd9, 0xdd], "meghajtó");
        assert_eq!(
            ikon(4, 8, 8),
            [0x2b, 0x5b, 0x7d],
            "hálózati meghajtó saját rajza"
        );
        assert_eq!(ikon(5, 7, 9), [0xfb, 0xdb, 0x6a], "közönséges mappa");
        Ok(())
    })
}

#[test]
fn a_minimalis_meretnel_a_gombsor_picasapy_helyen_all_es_a_sugo_elerheto() -> Result<(), String> {
    szalon(|| {
        let proba = Ablak::nyit(vec![sor("keptar", "", "once")], Vec::new())?;
        let sugo_kattintva = Rc::new(Cell::new(false));
        let jelzo = Rc::clone(&sugo_kattintva);
        proba.app.on_mappakezelo_sugo(move || jelzo.set(true));

        // A kiinduló panel 550 x 478; a jobb alsó fogantyúval 490 x 420-ra húzzuk.
        proba.huz((770.0, 574.0), (710.0, 516.0));
        assert_eq!(proba.app.get_mappakezelo_fa_szel(), 234.0);
        assert_eq!(
            proba.app.get_mappakezelo_ok_x(),
            444.0,
            "OK: 12 px jobb margó"
        );
        assert_eq!(proba.app.get_mappakezelo_megse_x(), 549.0, "7 px gombköz");

        let kep = proba.rajz();
        // A Súgó gomb eredeti jobb széle a fogantyú kezdete; a fölötte levő sorban már csak a
        // párbeszéd háttere állhat.
        let jobb_res = 225 + 490 - 5;
        let gomb_feletti_sor = 129 + 392 - 30;
        assert_eq!(
            kep.get_pixel(jobb_res, gomb_feletti_sor).0,
            [0xea; 3],
            "a Súgó nem nyúlik a jobb alsó fogantyú alá"
        );

        proba.ablak.dispatch_event(WindowEvent::PointerMoved {
            position: LogicalPosition::new(225.0 + 490.0 - 61.0, 129.0 + 392.0 - 18.0),
        });
        let hely = LogicalPosition::new(225.0 + 490.0 - 61.0, 129.0 + 392.0 - 18.0);
        for esemeny in [
            WindowEvent::PointerPressed {
                position: hely,
                button: PointerEventButton::Left,
            },
            WindowEvent::PointerReleased {
                position: hely,
                button: PointerEventButton::Left,
            },
        ] {
            proba.ablak.dispatch_event(esemeny);
        }
        assert!(
            sugo_kattintva.get(),
            "a Súgó gomb valódi kattintással elérhető"
        );
        Ok(())
    })
}

/// A sor sötét (szöveg-) képpontjai a figyelt listában: az első és az utolsó oszlop, valamint
/// oszloponként a darabszám.
fn szoveg_oszlopai(kep: &image::RgbImage, sorszam: u32) -> Vec<(u32, usize)> {
    let teteje = LISTA_Y + sorszam * SORMAGASSAG;
    (LISTA_X..LISTA_X + LISTA_SZEL)
        .filter_map(|x| {
            let darab = (teteje..teteje + SORMAGASSAG)
                .filter(|y| kep.get_pixel(x, *y).0[0] < 0x70)
                .count();
            (darab > 0).then_some((x, darab))
        })
        .collect()
}

#[test]
fn a_figyelt_mappa_megkulonbozteto_vege_mindig_latszik_662() -> Result<(), String> {
    szalon(|| {
        let hosszu = "/egy/nagyon/hosszu/utvonal/amely/biztosan/nem/fer/ki/a/listaban/";
        let proba = Ablak::nyit(
            vec![sor("keptar", "", "once")],
            vec![
                figyelt(hosszu, "utolso/", false),
                figyelt("", "utolso/", false),
            ],
        )?;
        let kep = proba.rajz();
        let (hosszu_sor, rovid_sor) = (szoveg_oszlopai(&kep, 0), szoveg_oszlopai(&kep, 1));
        let vege_darab: usize = rovid_sor.iter().map(|(_, darab)| darab).sum();
        let (Some(&(rovid_eleje, _)), Some(&(rovid_vege, _))) =
            (rovid_sor.first(), rovid_sor.last())
        else {
            return Err("a rövid sor üres".to_owned());
        };
        let (Some(&(hosszu_eleje, _)), Some(&(hosszu_vege, _))) =
            (hosszu_sor.first(), hosszu_sor.last())
        else {
            return Err("a hosszú sor üres".to_owned());
        };
        assert!(
            vege_darab > 40,
            "a rövid sor felirata látszik: {vege_darab}"
        );
        // a rövid sor balra zárt, a hosszú sor kitölti a sort: az eleje balról indul...
        assert!(rovid_eleje <= LISTA_X + 9, "{rovid_eleje}");
        assert!(hosszu_eleje <= LISTA_X + 9, "{hosszu_eleje}");
        // ...a vége pedig a sor jobb szélénél (6 képpont margó) ér véget
        let jobb_szel = LISTA_X + LISTA_SZEL - 6;
        assert!(
            (jobb_szel - 8..=jobb_szel).contains(&hosszu_vege),
            "a hosszú sor vége: {hosszu_vege}, a jobb szél: {jobb_szel}"
        );
        // a jobb szélen ugyanaz a felirat áll, mint a rövid sorban: az utolsó mappanév
        let vege_szel = rovid_vege - rovid_eleje;
        let hosszu_vege_darab: usize = hosszu_sor
            .iter()
            .filter(|(x, _)| *x >= hosszu_vege - vege_szel)
            .map(|(_, darab)| darab)
            .sum();
        assert!(
            hosszu_vege_darab.abs_diff(vege_darab) <= vege_darab / 5,
            "a hosszú sor végén {hosszu_vege_darab}, a rövid sorban {vege_darab} képpont a szövegből"
        );
        // és előtte a rövidített eleje is látszik
        let teljes: usize = hosszu_sor.iter().map(|(_, darab)| darab).sum();
        assert!(teljes > 2 * vege_darab, "{teljes} <= 2 x {vege_darab}");
        Ok(())
    })
}

#[test]
fn a_nem_elerheto_figyelt_mappa_jelet_es_buborekot_kap_662() -> Result<(), String> {
    szalon(|| {
        let proba = Ablak::nyit(
            vec![sor("keptar", "", "once")],
            vec![
                figyelt("Képek/", "eltunt/", true),
                figyelt("Képek/", "megvan/", false),
            ],
        )?;
        let kep = proba.rajz();
        // a jel 12 x 12-es piros korongja a sor elején áll, a meglévő mappánál nincs ott
        let jel = |sorszam: u32| {
            let teteje = LISTA_Y + sorszam * SORMAGASSAG;
            image::imageops::crop_imm(&kep, LISTA_X, teteje, LISTA_SZEL, SORMAGASSAG)
                .to_image()
                .pixels()
                .filter(|pont| pont.0 == [0xd9, 0x30, 0x25])
                .count()
        };
        assert!(jel(0) > 70, "a hiányzó mappa jele: {}", jel(0));
        assert_eq!(jel(1), 0, "a meglévő mappa sora");
        // a hiányzó mappa felirata halványabb, és a jel után kezdődik
        let (hianyzo, megvan) = (szoveg_oszlopai(&kep, 0), szoveg_oszlopai(&kep, 1));
        assert!(hianyzo.is_empty(), "a hiányzó sor felirata szürke");
        assert!(!megvan.is_empty(), "a meglévő sor felirata sötét");

        // a buborék (a program közös, krémszínű buborékja) a mutató alatti sor teljes útját
        // mutatja: rövid várakozás után jelenik meg,
        // a sor elhagyásakor és kattintásra eltűnik
        let buborek = |kep: &image::RgbImage| {
            kep.pixels()
                .filter(|pont| pont.0 == [0xf4, 0xf1, 0xe5])
                .count()
        };
        let varakozas = std::time::Duration::from_millis(900);
        let sor_fole = || {
            proba.mozdit((LISTA_X + 100) as f32, (LISTA_Y + SORMAGASSAG + 11) as f32);
        };
        assert_eq!(buborek(&kep), 0, "mutató nélkül nincs buborék");
        sor_fole();
        assert_eq!(buborek(&proba.rajz()), 0, "azonnal még nem látszik");
        thread::sleep(varakozas);
        assert!(buborek(&proba.rajz()) > 400, "a sor fölött megjelenik");
        proba.mozdit(300.0, 300.0);
        assert_eq!(buborek(&proba.rajz()), 0, "a sor elhagyása után eltűnik");

        sor_fole();
        let _ = proba.rajz();
        thread::sleep(varakozas);
        assert!(buborek(&proba.rajz()) > 400, "újra megjelenik");
        let hely =
            LogicalPosition::new((LISTA_X + 100) as f32, (LISTA_Y + SORMAGASSAG + 11) as f32);
        for esemeny in [
            WindowEvent::PointerPressed {
                position: hely,
                button: PointerEventButton::Left,
            },
            WindowEvent::PointerReleased {
                position: hely,
                button: PointerEventButton::Left,
            },
        ] {
            proba.ablak.dispatch_event(esemeny);
        }
        assert_eq!(buborek(&proba.rajz()), 0, "kattintásra eltűnik");
        thread::sleep(varakozas);
        assert_eq!(buborek(&proba.rajz()), 0, "és a soron állva sem jön vissza");
        Ok(())
    })
}
