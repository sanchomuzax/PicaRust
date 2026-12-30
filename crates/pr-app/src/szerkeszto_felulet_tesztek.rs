//! A képnéző és a szerkesztőpanel valódi egéreseményes, hibaági és felülethűségi próbái (#546).

use std::cell::RefCell;
use std::collections::{HashSet, VecDeque};
use std::io::Write;
use std::path::Path;
use std::rc::Rc;
use std::sync::{mpsc, Arc};
use std::time::{Duration, Instant};

use image::{ImageFormat, Rgb, RgbImage};
use slint::platform::software_renderer::MinimalSoftwareWindow;
use slint::platform::{Key, PointerEventButton, WindowEvent};
use slint::{ComponentHandle, LogicalPosition, ModelRc, PhysicalSize, Rgb8Pixel, VecModel};

use crate::feladat::Sorban;
use crate::felulet::oldalsav_felulet::OldalsavKezelo;
use crate::felulet::{importalas_felulet::ImportalasKezelo, kereses_felulet::KeresesKezelo};
use crate::felulet::{racs_felulet, visszahivasok, InduloAllapot, Kezelo};
use crate::kepernyokep::{kepek_osszevetese, keszit, picasapy_referencia_fajl, KepernyokepCel};
use crate::kijeloles::Kijeloles;
use crate::mappalista_nezet::{RendszerMappak, TaroltBeallitas};
use crate::munkasok::{self, Eredmeny, Foto, Mappa};
use crate::racsmodell::{Allapot, RacsModell};
use crate::szerkeszto::Szerkeszto;
use crate::szerkeszto_munkas::SzerkesztoMunkas;
use crate::ures_allapot::tesztek::probaablak;
use crate::{AppWindow, HibasavAllapot, MappaElem, VagasAllapot};

#[path = "szerkeszto_csempe_814_tesztek.rs"]
mod csempe_814;
#[path = "effektfulek_felulet_tesztek.rs"]
mod effektfulek;
#[path = "felirat_betu_815_tesztek.rs"]
mod felirat_betu_815;
#[path = "figyelmezteto_tesztek.rs"]
mod figyelmezteto;
#[path = "finomhangolas_felulet_tesztek.rs"]
mod finomhangolas;
#[path = "szerkeszto_hatter_tesztek.rs"]
mod hatter;
#[path = "hisztogram_felulet_tesztek.rs"]
mod hisztogram;
#[path = "nezo_felsosav_609_tesztek.rs"]
mod nezo_felsosav_609;
#[path = "nezo_forgatas_tesztek.rs"]
mod nezo_forgatas;
#[path = "szerkeszto_param_felulet_tesztek.rs"]
mod param_panel;
#[path = "szerkeszto_param_idozites_tesztek.rs"]
mod param_panel_idozites;
#[path = "szerkeszto_param_677_tesztek.rs"]
mod param_panel_kepterulet;
#[path = "szerkeszto_param_6000_tesztek.rs"]
mod param_panel_nagy_kep;
#[path = "szerkeszto_param_zaro_tesztek.rs"]
mod param_panel_zaro;
#[path = "szerkeszto_retouch_felulet_tesztek.rs"]
mod retouch;
#[path = "szerkeszto_szoveg_felulet_tesztek.rs"]
mod szoveg;
#[path = "szerkeszto_szoveg_725_tesztek.rs"]
mod szoveg_725;
#[path = "szerkeszto_szoveg_751_tesztek.rs"]
mod szoveg_751;
#[path = "szerkeszto_szoveg_751_eger_tesztek.rs"]
mod szoveg_751_eger;
#[path = "szerkeszto_szoveg_751_javitas_tesztek.rs"]
mod szoveg_751_javitas;
#[path = "szerkeszto_szoveg_751_reszlet_tesztek.rs"]
mod szoveg_751_reszlet;
#[path = "szerkeszto_szoveg_751_zaro_tesztek.rs"]
mod szoveg_751_zaro;
#[path = "szerkeszto_szoveg_815_tesztek.rs"]
mod szoveg_815;
#[path = "szerkeszto_szoveg_815_eger_tesztek.rs"]
mod szoveg_815_eger;
#[path = "szerkeszto_szoveg_843_tesztek.rs"]
mod szoveg_843;
#[path = "szerkeszto_vorosszem_felulet_tesztek.rs"]
mod vorosszem;

const VARAKOZAS: Duration = Duration::from_secs(20);

struct Proba {
    ablak: Rc<MinimalSoftwareWindow>,
    app: AppWindow,
    kezelo: Kezelo,
    _arc_be: mpsc::Receiver<Foto>,
}

/// A következő, a feltételnek megfelelő háttéreredmény; a többit eldobja.
fn kovetkezo(p: &Proba, nev: &str, jo: impl Fn(&Eredmeny) -> bool) -> Result<Eredmeny, String> {
    loop {
        let eredmeny = p.kezelo.be.recv_timeout(Duration::from_secs(5));
        let eredmeny = eredmeny.map_err(|h| format!("{nev} nem érkezett meg: {h}"))?;
        if jo(&eredmeny) {
            return Ok(eredmeny);
        }
    }
}

impl Proba {
    fn uj(mappa_ut: &Path, kepek: &[Foto]) -> Result<Self, String> {
        Self::uj_iroval(mappa_ut, kepek, None)
    }

    /// Ugyanaz, beállításíróval: a tartós jelölőket próbáló tesztekhez.
    fn uj_iroval(
        mappa_ut: &Path,
        kepek: &[Foto],
        iro: Option<crate::beallitas_tar::BeallitasIro>,
    ) -> Result<Self, String> {
        let (ablak, app) = probaablak()?;
        ablak.set_size(PhysicalSize::new(1000, 680));

        let munkak = Arc::new(Sorban::uj());
        let (eredmeny_ki, be) = mpsc::channel();
        let (arc_ki, arc_be) = mpsc::channel();
        let allapot = Rc::new(RefCell::new(Allapot::uj(4, Arc::clone(&munkak))));
        let mappa = Mappa {
            ut: mappa_ut.to_path_buf(),
            nev: "album".to_owned(),
            fotok: kepek.to_vec(),
        };
        allapot.borrow_mut().hozzaad(mappa.clone(), kepek.len());
        let modell = Rc::new(RacsModell::uj(Rc::clone(&allapot)));
        racs_felulet::modellt_beallit(&app, &allapot, &modell);
        let mappalista = Rc::new(VecModel::<MappaElem>::default());
        app.set_mappak(ModelRc::from(Rc::clone(&mappalista)));
        let mut oldalsav_kezelo = OldalsavKezelo::uj(
            &TaroltBeallitas::default(),
            mappalista,
            RendszerMappak::default(),
            Vec::new(),
            iro,
        );
        oldalsav_kezelo.alkalmaz_mappak(&app, &[mappa]);
        let oldalsav_kezelo = Rc::new(RefCell::new(oldalsav_kezelo));
        let (felulet_ki, felulet_be) = mpsc::channel();
        let kereses = KeresesKezelo::uj(&app, Rc::clone(&allapot), Rc::clone(&modell));
        let diavetites =
            crate::diavetites_felulet::bekot(&app, &allapot, Some(&oldalsav_kezelo), &eredmeny_ki);
        let szerkeszto = Rc::new(RefCell::new(Szerkeszto::default()));
        app.set_szerkeszto_allapot(szerkeszto.borrow().feluleti_allapot());
        let szerkeszto_munkas = Some(SzerkesztoMunkas::indit(eredmeny_ki.clone()));
        let importalas = ImportalasKezelo::ures(&allapot, &oldalsav_kezelo, &felulet_ki);

        let kezelo = Kezelo {
            rejtett_jelszo: Rc::default(),
            rejtett_parbeszed: None,
            jelszoajanlat_beallitas: None,
            rejtett_beallitas_betoltve: true,
            allapot,
            modell,
            oldalsav_kezelo,
            be,
            tulajdonsag: crate::tulajdonsag_felulet::TulajdonsagFelulet::uj(
                crate::tulajdonsag_munkas::TulajdonsagMunkas::indit(eredmeny_ki.clone()),
            ),
            eredmeny_ki: eredmeny_ki.clone(),
            munkak,
            gyoker: mappa_ut.to_path_buf(),
            gyorsinditas: Default::default(),
            gyorstar: None,
            elso_inditas: None,
            csak_gyoker: false,
            indulo: InduloAllapot {
                kesz: true,
                ..InduloAllapot::default()
            },
            mappa_sor: VecDeque::new(),
            racs_sorrend: Default::default(),
            arc_ki,
            arc_szamlalo: Arc::default(),
            sav: Default::default(),
            kijeloles: Kijeloles::uj(),
            szerkeszto,
            szerkeszto_munkas,
            meretfigyelo: Default::default(),
            felulet_ki: felulet_ki.clone(),
            felulet_be,
            figyelot_indito_mappak: None,
            figyelo_ismert_almappak: HashSet::new(),
            figyelo_olvasas: Arc::default(),
            kizaras: None,
            kereses: Rc::new(RefCell::new(kereses)),
            diavetites,
            leiras_iro: munkasok::LeirasIro::indit(eredmeny_ki.clone()),
            athelyezes: Default::default(),
            importalas,
            duplikatum: crate::duplikatum_felulet::DuplikatumKezelo::uj(&app),
            idobelyeg: crate::felulet::idobelyeg_felulet::IdobelyegKezelo::uj(&app, None),
            serult: Default::default(),
        };
        visszahivasok(
            &app,
            &kezelo.allapot,
            &kezelo.oldalsav_kezelo,
            &eredmeny_ki,
            &felulet_ki,
            kezelo.sav.prioritas(),
            (&kezelo.szerkeszto, kezelo.szerkeszto_munkas.clone()),
        );
        crate::menusor_felulet::bekot_kilepessel(&app, || {});
        Ok(Self {
            ablak,
            app,
            kezelo,
            _arc_be: arc_be,
        })
    }

    fn rajzol(&mut self) -> RgbImage {
        let meret = self.ablak.size();
        let szel = meret.width as usize;
        let mag = meret.height as usize;
        let mut puffer = vec![Rgb8Pixel::default(); szel * mag];
        self.ablak.request_redraw();
        self.ablak.draw_if_needed(|rajzolo| {
            rajzolo.render(&mut puffer, szel);
        });
        RgbImage::from_fn(meret.width, meret.height, |x, y| {
            let p = puffer[(y as usize) * szel + (x as usize)];
            Rgb([p.r, p.g, p.b])
        })
    }

    fn varj(&mut self, hiba: &str, feltetel: impl Fn(&mut Self) -> bool) -> Result<(), String> {
        let hatarido = Instant::now() + VARAKOZAS;
        while Instant::now() < hatarido {
            slint::platform::update_timers_and_animations();
            self.kezelo.utem(&self.app);
            let _ = self.rajzol();
            if feltetel(self) {
                return Ok(());
            }
            std::thread::sleep(Duration::from_millis(10));
        }
        Err(format!("időtúllépés: {hiba}"))
    }

    fn kattint(&mut self, x: f32, y: f32) {
        let pos = LogicalPosition::new(x, y);
        let w = self.app.window();
        w.dispatch_event(WindowEvent::PointerMoved { position: pos });
        w.dispatch_event(WindowEvent::PointerPressed {
            position: pos,
            button: PointerEventButton::Left,
        });
        w.dispatch_event(WindowEvent::PointerReleased {
            position: pos,
            button: PointerEventButton::Left,
        });
        self.kezelo.utem(&self.app);
    }

    fn dupla_kattint(&mut self, x: f32, y: f32) {
        let pos = LogicalPosition::new(x, y);
        let w = self.app.window();
        w.dispatch_event(WindowEvent::PointerMoved { position: pos });
        for _ in 0..2 {
            w.dispatch_event(WindowEvent::PointerPressed {
                position: pos,
                button: PointerEventButton::Left,
            });
            w.dispatch_event(WindowEvent::PointerReleased {
                position: pos,
                button: PointerEventButton::Left,
            });
        }
        self.kezelo.utem(&self.app);
    }

    fn huz(&mut self, x0: f32, y0: f32, x1: f32, y1: f32) {
        let w = self.app.window();
        let p0 = LogicalPosition::new(x0, y0);
        let p1 = LogicalPosition::new(x1, y1);
        w.dispatch_event(WindowEvent::PointerMoved { position: p0 });
        w.dispatch_event(WindowEvent::PointerPressed {
            position: p0,
            button: PointerEventButton::Left,
        });
        w.dispatch_event(WindowEvent::PointerMoved { position: p1 });
        w.dispatch_event(WindowEvent::PointerReleased {
            position: p1,
            button: PointerEventButton::Left,
        });
        self.kezelo.utem(&self.app);
    }

    fn jobb_nyil(&mut self) {
        self.billentyu(Key::RightArrow);
    }

    fn billentyu(&mut self, billentyu: Key) {
        let w = self.app.window();
        let text = slint::SharedString::from(billentyu);
        w.dispatch_event(WindowEvent::KeyPressed { text: text.clone() });
        w.dispatch_event(WindowEvent::KeyReleased { text });
        self.kezelo.utem(&self.app);
    }
}

fn foto_iras(ut: &Path, kep: &RgbImage, fmt: ImageFormat) -> Result<Foto, String> {
    if let Some(szulo) = ut.parent() {
        std::fs::create_dir_all(szulo).map_err(|h| h.to_string())?;
    }
    kep.save_with_format(ut, fmt).map_err(|h| h.to_string())?;
    let meret = std::fs::metadata(ut).map_err(|h| h.to_string())?.len();
    Ok(Foto {
        ut: ut.to_path_buf(),
        meret,
        mtime_ns: 1,
    })
}

#[test]
fn valodi_egeresemenyes_szerkeszto_munkafolyamat_es_kattintaselnyeles() -> Result<(), String> {
    let alap = crate::kepernyokep::racs_tesztek::TesztMappa::uj("546-eger")?;
    let album = alap.0.join("album");
    let ini = album.join(".picasa.ini");
    // 692x456 pontosan akkora, mint a margós képterület 1000x680-as ablaknál (#608), így 1:1-ben rajzolódik.
    let minta0 = RgbImage::from_fn(692, 456, |x, y| {
        Rgb([
            ((x * 3 + 40) % 210 + 25) as u8,
            ((y * 2 + 60) % 180 + 30) as u8,
            ((x + y + 90) % 200 + 20) as u8,
        ])
    });
    let minta1 = RgbImage::from_pixel(320, 240, Rgb([40, 170, 70]));
    let f0 = foto_iras(&album.join("kep-0.png"), &minta0, ImageFormat::Png)?;
    let f1 = foto_iras(&album.join("kep-1.png"), &minta1, ImageFormat::Png)?;
    let kep0_eredeti_bajtok = std::fs::read(&f0.ut).map_err(|h| h.to_string())?;
    std::fs::write(
        &ini,
        b"[kep-0.png]\r\ncaption=megmarad\r\ncrop=rect64(1000200030004000)\r\nismeretlen=valtozatlan\r\n",
    )
    .map_err(|h| h.to_string())?;

    let album_klon = album.clone();
    let f0_ut = f0.ut.clone();
    let kepek = vec![f0, f1];
    std::thread::spawn(move || -> Result<(), String> {
        let mut p = Proba::uj(&album_klon, &kepek)?;
        let _ = p.rajzol();

        // 1. Dupla kattintás az első rácscellára (x=272+cella/2, y=90+135+9+144/2, a 135 px-es fejléc alatt).
        let racs_szel = 1000.0 - 278.0;
        let cella_szel = crate::elrendezes::cella_kiosztott_szelesseg(racs_szel, 144.0);
        p.dupla_kattint(272.0 + cella_szel / 2.0, 90.0 + 135.0 + 9.0 + 72.0);
        assert!(p.app.get_nezo_nyitva(), "dupla kattintásra nyíljon a néző");
        p.varj("nagy kép betöltés", |p| {
            p.app.get_szerkeszto_allapot().szerkesztheto
        })?;

        // 2. Kattintáselnyelés: a néző üres sávjai ne engedjék át az eseményt a könyvtárra.
        let kijeloles_elotte = p.kezelo.kijeloles.kijelolt().to_vec();
        // a panel üres bal margója; a korábbi (150, 310) pont a Szöveg csempe, ami már él (#814)
        p.kattint(10.0, 310.0);
        p.kattint(320.0, 50.0);
        p.kattint(272.0 + cella_szel * 1.5, 306.0);
        p.kattint(600.0, 320.0);
        assert!(p.app.get_nezo_nyitva(), "a kattintás ne zárja be a nézőt");
        assert_eq!(p.kezelo.kijeloles.kijelolt(), kijeloles_elotte.as_slice());

        // 3. Automatikus szín csempe valódi egérkattintással (181..261, 184..248).
        p.kattint(221.0, 216.0);
        p.varj("autocolor mentés", |p| {
            p.app.get_szerkeszto_allapot().utolso_gyorsjavitas == "autocolor"
                && std::fs::read_to_string(&ini)
                    .map(|s| s.contains("filters=autocolor=1;"))
                    .unwrap_or(false)
        })?;
        assert_eq!(
            p.app.get_szerkeszto_allapot().visszavonas,
            "Visszavonás: Automatikus szín"
        );
        // A kirajzolt nagy kép pixelei egyeznek a pr_render::alkalmaz kimenetével (a címsor alatt).
        let renderelt = p.rajzol();
        let vart = pr_render::alkalmaz("autocolor=1;", &minta0).map_err(|h| h.to_string())?;
        for y in 30..456_u32 {
            for x in 0..692_u32 {
                assert_eq!(
                    *renderelt.get_pixel(294 + x, 89 + y),
                    *vart.get_pixel(x, y),
                    "eltérés a nagy kép ({x}, {y}) pontján"
                );
            }
        }
        assert_eq!(
            std::fs::read(&f0_ut).map_err(|h| h.to_string())?,
            kep0_eredeti_bajtok,
            "a képfájlhoz nem nyúlhat a szerkesztő"
        );
        assert!(ini.with_file_name(".picasa.ini.bak").is_file());

        // 4. Derítőfény csúszka húzása, a csúszkán ÉS a panelen kívüli felengedéssel.
        // x=165 => (165 - 101 - 8)/111 = 56/111 = 0.504505; y=450 kívül esik a csúszkán és fülön.
        p.huz(109.0, 350.0, 165.0, 450.0);
        p.varj("derítőfény mentése", |_p| {
            std::fs::read_to_string(&ini)
                .map(|s| s.contains("filters=autocolor=1;fill=1,0.504505;"))
                .unwrap_or(false)
        })?;
        assert_eq!(
            p.app.get_szerkeszto_allapot().visszavonas,
            "Visszavonás: Derítőfény"
        );

        // 5. Visszavonás és Újra valódi kattintással (7..139 és 144..276, y=372..398).
        p.kattint(73.0, 385.0);
        p.varj("visszavonas frissites", |p| {
            p.app.get_szerkeszto_allapot().deritofeny < 0.001
        })?;
        assert_eq!(
            p.app.get_szerkeszto_allapot().visszavonas,
            "Visszavonás: Automatikus szín"
        );
        assert_eq!(p.app.get_szerkeszto_allapot().ujra, "Újra: Derítőfény");
        p.varj("visszavonás az ini-be is megérkezik", |_| {
            std::fs::read_to_string(&ini)
                .is_ok_and(|s| s.contains("filters=autocolor=1;") && !s.contains("fill="))
        })?;

        p.kattint(210.0, 385.0);
        p.varj("ujra frissites", |p| {
            !p.app.get_szerkeszto_allapot().ujranezheto
                && std::fs::read_to_string(&ini)
                    .map(|s| s.contains("filters=autocolor=1;fill=1,0.504505;"))
                    .unwrap_or(false)
        })?;
        assert!(p.app.get_szerkeszto_allapot().deritofeny < 0.001);

        // 6. Lapozás: a panel nyitva marad, a második kép saját állapotával jelenik meg.
        p.jobb_nyil();
        assert!(p.app.get_nezo_nyitva());
        p.varj("lapozott kép betöltve", |p| {
            p.app.get_szerkeszto_allapot().szerkesztheto
                && p.kezelo.allapot.borrow().nezett == Some(1)
        })?;
        assert!(!p.app.get_szerkeszto_allapot().visszavonhato);
        assert!(p.app.get_szerkeszto_allapot().deritofeny < 0.001);

        // 7. Vissza a könyvtárhoz gomb kattintással (x=8..126, y=35..69).
        p.kattint(67.0, 52.0);
        assert!(!p.app.get_nezo_nyitva());
        Ok(())
    })
    .join()
    .map_err(|_| "a tesztszál pánikolt".to_owned())?
}

#[test]
fn tdd546_fulvaltas_lezarja_a_fill_latogatast_es_cancel_visszaallitja_a_kepet() -> Result<(), String>
{
    let alap = crate::kepernyokep::racs_tesztek::TesztMappa::uj("546-fill-ful-cancel")?;
    let album = alap.0.join("album");
    let ini = album.join(".picasa.ini");
    let kep = RgbImage::from_fn(160, 120, |x, y| {
        Rgb([((x * 7) % 220 + 20) as u8, ((y * 9) % 210 + 25) as u8, 90])
    });
    let foto = foto_iras(&album.join("kep.png"), &kep, ImageFormat::Png)?;

    std::thread::spawn(move || -> Result<(), String> {
        let mut p = Proba::uj(&album, &[foto])?;
        p.kezelo.nyiss_nezot(&p.app, 0);
        p.varj("nagy kép", |p| {
            p.app.get_szerkeszto_allapot().szerkesztheto
        })?;
        p.huz(109.0, 350.0, 165.0, 350.0);
        p.varj("első fill mentése", |_| {
            std::fs::read_to_string(&ini)
                .is_ok_and(|szoveg| szoveg.contains("filters=fill=1,0.504505;"))
        })?;
        p.kattint(500.0, 350.0);
        let alap_kep = image::imageops::crop_imm(&p.rajzol(), 280, 75, 720, 500).to_image();

        let ablak = p.app.window();
        let kezdo = LogicalPosition::new(109.0, 350.0);
        ablak.dispatch_event(WindowEvent::PointerMoved { position: kezdo });
        ablak.dispatch_event(WindowEvent::PointerPressed {
            position: kezdo,
            button: PointerEventButton::Left,
        });
        ablak.dispatch_event(WindowEvent::PointerMoved {
            position: LogicalPosition::new(205.0, 350.0),
        });
        ablak.dispatch_event(WindowEvent::PointerExited);
        p.varj("megszakítás után visszaálló kép", |p| {
            image::imageops::crop_imm(&p.rajzol(), 280, 75, 720, 500).to_image() == alap_kep
        })?;

        // a Hangolás fülre és vissza: mindkét fülváltás lezárja a Derítőfény látogatását
        p.kattint(72.0, 97.0);
        p.kattint(26.0, 97.0);
        p.huz(109.0, 350.0, 131.0, 350.0);
        p.varj("új fül után új fill réteg", |_| {
            std::fs::read_to_string(&ini)
                .is_ok_and(|szoveg| szoveg.contains("filters=fill=1,0.504505;fill=1,0.198198;"))
        })?;
        Ok(())
    })
    .join()
    .map_err(|_| "a tesztszál pánikolt".to_owned())?
}

#[test]
fn tdd546_ujranyitas_visszatolti_a_mentett_lancot_es_megorzi_az_init() -> Result<(), String> {
    let alap = crate::kepernyokep::racs_tesztek::TesztMappa::uj("546-ujranyit")?;
    let album = alap.0.join("album");
    let ini = album.join(".picasa.ini");
    let minta = RgbImage::from_fn(120, 90, |x, y| {
        Rgb([((x * 7) % 240) as u8, ((y * 5) % 230) as u8, 120])
    });
    let f0 = foto_iras(&album.join("kep.png"), &minta, ImageFormat::Png)?;
    std::fs::write(&ini, b"[kep.png]\r\ncaption=marad\r\nismeretlen=bajtra\r\n")
        .map_err(|h| h.to_string())?;

    let (album1, ini1, kepek1) = (album.clone(), ini.clone(), vec![f0.clone()]);
    std::thread::spawn(move || -> Result<(), String> {
        let mut p = Proba::uj(&album1, &kepek1)?;
        p.kezelo.nyiss_nezot(&p.app, 0);
        p.varj("első nyitás", |p| {
            p.app.get_szerkeszto_allapot().szerkesztheto
        })?;
        p.kattint(59.0, 216.0); // Jó napom van
        p.kattint(221.0, 216.0); // Automatikus szín
        p.varj("lánc mentve", |_p| {
            std::fs::read_to_string(&ini1)
                .map(|s| s.contains("filters=enhance=1;autocolor=1;"))
                .unwrap_or(false)
        })?;
        p.kattint(67.0, 52.0); // Vissza
        Ok(())
    })
    .join()
    .map_err(|_| "az első ablak szála pánikolt".to_owned())??;

    let (album2, ini2, kepek2) = (album, ini, vec![f0]);
    std::thread::spawn(move || -> Result<(), String> {
        let mut p = Proba::uj(&album2, &kepek2)?;
        p.kezelo.nyiss_nezot(&p.app, 0);
        p.varj("újranyitás", |p| {
            p.app.get_szerkeszto_allapot().szerkesztheto
        })?;
        assert_eq!(
            p.app.get_szerkeszto_allapot().utolso_gyorsjavitas,
            "autocolor"
        );
        assert_eq!(
            p.app.get_szerkeszto_allapot().visszavonas,
            "Visszavonás: Automatikus szín"
        );
        assert_eq!(
            p.kezelo.szerkeszto.borrow().lanc(),
            "enhance=1;autocolor=1;"
        );
        let mentett = std::fs::read_to_string(&ini2).map_err(|h| h.to_string())?;
        assert!(mentett.contains("caption=marad"));
        assert!(mentett.contains("ismeretlen=bajtra"));
        Ok(())
    })
    .join()
    .map_err(|_| "a második ablak szála pánikolt".to_owned())?
}

#[test]
fn tdd546_irasi_hibanal_latszik_a_hiba_es_megmarad_a_szerkesztes_931() -> Result<(), String> {
    let alap = crate::kepernyokep::racs_tesztek::TesztMappa::uj("546-irashiba")?;
    let album = alap.0.join("album");
    let ini = album.join(".picasa.ini");
    let f0 = foto_iras(
        &album.join("kep.png"),
        &RgbImage::from_pixel(64, 48, Rgb([100, 120, 160])),
        ImageFormat::Png,
    )?;

    std::thread::spawn(move || -> Result<(), String> {
        let mut p = Proba::uj(&album, &[f0])?;
        p.kezelo.nyiss_nezot(&p.app, 0);
        p.varj("betöltve", |p| {
            p.app.get_szerkeszto_allapot().szerkesztheto
        })?;
        // A megnyitás után az ini könyvtárként jön létre, így az írás garantáltan elbukik.
        std::fs::create_dir_all(&ini).map_err(|h| h.to_string())?;
        p.kattint(221.0, 216.0); // Automatikus szín
                                 // a PicasaPy a mentés lemezhibáját ablakban jelzi (`editSaveFailed`, #931)
        p.varj("lemezhiba ablaka", |p| {
            p.app.global::<crate::FigyelmeztetoAllapot>().get_ablak() == 2
        })?;
        assert_eq!(
            p.app.get_szerkeszto_allapot().utolso_gyorsjavitas,
            "autocolor"
        );
        assert!(p.app.get_szerkeszto_allapot().visszavonhato);
        assert_eq!(p.kezelo.szerkeszto.borrow().lanc(), "autocolor=1;");
        Ok(())
    })
    .join()
    .map_err(|_| "a tesztszál pánikolt".to_owned())?
}

#[test]
fn tdd546_elavult_hattereredmeny_eldobodik() -> Result<(), String> {
    let alap = crate::kepernyokep::racs_tesztek::TesztMappa::uj("546-elavult")?;
    let album = alap.0.join("album");
    let f0 = foto_iras(
        &album.join("kep.png"),
        &RgbImage::from_pixel(40, 30, Rgb([180, 60, 40])),
        ImageFormat::Png,
    )?;

    std::thread::spawn(move || -> Result<(), String> {
        let p = Proba::uj(&album, &[f0])?;
        let eredeti = Arc::new(RgbImage::from_pixel(40, 30, Rgb([180, 60, 40])));
        p.kezelo.allapot.borrow_mut().nezett = Some(0);
        p.kezelo.szerkeszto.borrow_mut().betoltes_kezdese(0);
        p.kezelo
            .szerkeszto
            .borrow_mut()
            .kep_betoltve(0, String::new(), eredeti);
        let verzio_regi = p.kezelo.szerkeszto.borrow().verzio();
        let _ = p.kezelo.szerkeszto.borrow_mut().deritofeny_elonezet(0.75);
        assert!(!p
            .kezelo
            .szerkeszto
            .borrow()
            .eredmeny_ervenyes(0, verzio_regi));

        // A már beállított kép nem íródhat felül a régi verziójú háttérválasszal.
        let jelolt = RgbImage::from_pixel(40, 30, Rgb([10, 200, 10]));
        p.app
            .set_nezo_kep(crate::racsmodell::kep_slintbe(&jelolt.into()));
        let elavult = Eredmeny::SzerkesztoKep {
            id: 0,
            verzio: verzio_regi,
            kep: Ok(RgbImage::from_pixel(40, 30, Rgb([250, 250, 250])).into()),
            figyelmeztetes: None,
            hisztogram: None,
        };
        assert!(crate::felulet::nezo_felulet::feldolgoz_eredmenyt(
            &p.app,
            &p.kezelo.allapot,
            &p.kezelo.szerkeszto,
            p.kezelo.szerkeszto_munkas.as_ref(),
            elavult,
        )
        .is_none());
        let buffer = p.app.get_nezo_kep().to_rgb8().ok_or("hiányzó puffer")?;
        let px = buffer.as_slice()[0];
        assert_eq!([px.r, px.g, px.b], [10, 200, 10]);
        Ok(())
    })
    .join()
    .map_err(|_| "a tesztszál pánikolt".to_owned())?
}

#[path = "szerkeszto_vegso_tesztek.rs"]
mod vegso_tesztek;

#[test]
fn a_szerkeszto_panel_felulethusege_egyezik_a_picasapyvel() -> Result<(), String> {
    let py_kep_ut = picasapy_referencia_fajl("picasapy-szerkeszto/picasapy-szerkeszto-alap.png")?;
    let py_kep = image::open(&py_kep_ut)
        .map_err(|h| h.to_string())?
        .into_rgb8();

    let alap = crate::kepernyokep::racs_tesztek::TesztMappa::uj("546-felulethuseg")?;
    let keptar = alap.0.join("keptar");
    let gyorstar = alap.0.join("gyorstar");
    crate::kepernyokep::racs_tesztek::keptar_ir(&keptar, &gyorstar)?;
    let pr_ut = alap.0.join("pr-szerkeszto.png");

    let cel = KepernyokepCel {
        gyoker: keptar,
        gyorstar,
        kimenet: pr_ut.clone(),
        szelesseg: 1000,
        magassag: 680,
        aktiv_mappa: None,
        allapot: None,
        nezo_id: Some(0),
        kereses: None,
        kijelolt: None,
        cella_meret: 144,
        felirat_mod: "none".to_owned(),
    };
    std::thread::spawn(move || keszit(&cel))
        .join()
        .map_err(|_| "a képernyőkép-készítő szál pánikolt".to_owned())??;

    let pr_kep = image::open(&pr_ut).map_err(|h| h.to_string())?.into_rgb8();
    let teruletek = [
        ("felsosav", 0_u32, 29_u32, 134_u32, 46_u32),
        ("fulsav", 3, 85, 276, 25),
        ("csempek", 19, 120, 242, 192),
        ("deritofeny", 37, 320, 191, 44),
        ("visszavonas-sor", 7, 372, 269, 26),
    ];

    let mut kimenet = std::io::stdout();
    let mut hibak = Vec::new();
    for (nev, x, y, szel, mag) in teruletek {
        let pr_resz = image::imageops::crop_imm(&pr_kep, x, y, szel, mag).to_image();
        let py_resz = image::imageops::crop_imm(&py_kep, x, y, szel, mag).to_image();
        let e = kepek_osszevetese(&pr_resz, &py_resz, 64)?;
        let sor = format!(
            "FELULETHUSEG: {nev} terulet={x},{y},{szel}x{mag} kuszob=64 eltero={}/{}\n",
            e.eltero_pixel, e.osszes_pixel
        );
        kimenet
            .write_all(sor.as_bytes())
            .map_err(|h| h.to_string())?;
        if e.eltero_arany() >= 0.05 {
            hibak.push(format!(
                "{nev}: {}/{} ({:.2}%)",
                e.eltero_pixel,
                e.osszes_pixel,
                e.eltero_arany() * 100.0
            ));
        }
    }
    if !hibak.is_empty() {
        return Err(format!(
            "a felülethűség 5% fölött van: {}",
            hibak.join(", ")
        ));
    }
    Ok(())
}
