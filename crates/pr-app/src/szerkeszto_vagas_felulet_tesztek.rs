//! A Vágás és Kiegyenesítés eszköz valódi egéreseményes, újranyitási és felülethűségi próbái (#552).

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
use slint::{ComponentHandle, LogicalPosition, Model, ModelRc, PhysicalSize, Rgb8Pixel, VecModel};

use crate::beallitas_tar::BeallitasIro;
use crate::feladat::Sorban;
use crate::felulet::kereses_felulet::KeresesKezelo;
use crate::felulet::oldalsav_felulet::OldalsavKezelo;
use crate::felulet::{racs_felulet, visszahivasok, InduloAllapot, Kezelo};
use crate::kepernyokep::{kepek_osszevetese, picasapy_referencia_fajl};
use crate::kijeloles::Kijeloles;
use crate::mappalista_nezet::{RendszerMappak, TaroltBeallitas};
use crate::munkasok::{self, Foto, Mappa};
use crate::racsmodell::{Allapot, RacsModell};
use crate::szerkeszto::Szerkeszto;
use crate::szerkeszto_munkas::SzerkesztoMunkas;
use crate::ures_allapot::tesztek::probaablak;
use crate::{AppWindow, MappaElem, VagasAllapot};

const VARAKOZAS: Duration = Duration::from_secs(5);

#[path = "szerkeszto_vagas_hu_tesztek.rs"]
mod hu_tesztek;

#[path = "szerkeszto_vagas_minimum_tesztek.rs"]
mod minimum_tesztek;

#[path = "szerkeszto_vagas_egyeni_tesztek.rs"]
mod egyeni_tesztek;

#[path = "szerkeszto_vagas_580_tesztek.rs"]
mod tdd580;

#[path = "szerkeszto_vagas_param_tesztek.rs"]
mod param_tesztek;

#[path = "nezo_enter_584_tesztek.rs"]
mod enter_584;

#[path = "kepalairas_felulet_tesztek.rs"]
mod kepalairas;

#[path = "nezo_felulet_676_tesztek.rs"]
mod meretvaltozas_676;

#[path = "nezo_nagyitas_965_tesztek.rs"]
mod nagyitas_965;

#[path = "nezo_gorgo_964_tesztek.rs"]
mod gorgo_964;

#[path = "nezo_felulet_1115_tesztek.rs"]
mod nezo_1115;

struct VagasProba {
    ablak: Rc<MinimalSoftwareWindow>,
    app: AppWindow,
    kezelo: Kezelo,
    _arc_be: mpsc::Receiver<Foto>,
    szel: u32,
    mag: u32,
}

impl VagasProba {
    fn uj_merettel(mappa_ut: &Path, kepek: &[Foto], szel: u32, mag: u32) -> Result<Self, String> {
        Self::uj_iroval(mappa_ut, kepek, szel, mag, None)
    }

    /// Mint az `uj_merettel`, de a beállításokat író háttérszállal: az egyéni arányok mentése is látszik.
    fn uj_iroval(
        mappa_ut: &Path,
        kepek: &[Foto],
        szel: u32,
        mag: u32,
        iro: Option<BeallitasIro>,
    ) -> Result<Self, String> {
        let (ablak, app) = probaablak()?;
        ablak.set_size(PhysicalSize::new(szel, mag));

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
        let importalas = super::super::importalas_felulet::ImportalasKezelo::ures(
            &allapot,
            &oldalsav_kezelo,
            &felulet_ki,
        );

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
            szel,
            mag,
        })
    }

    fn rajzol(&mut self) -> RgbImage {
        let sz = self.szel as usize;
        let mg = self.mag as usize;
        let mut puffer = vec![Rgb8Pixel::default(); sz * mg];
        self.ablak.request_redraw();
        self.ablak.draw_if_needed(|rajzolo| {
            rajzolo.render(&mut puffer, sz);
        });
        RgbImage::from_fn(self.szel, self.mag, |x, y| {
            let p = puffer[(y as usize) * sz + (x as usize)];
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
        let _ = self.rajzol();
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

    fn lenyom_mozgat(&mut self, x1: f32, y1: f32, x2: f32, y2: f32) {
        let w = self.app.window();
        let p1 = LogicalPosition::new(x1, y1);
        let p2 = LogicalPosition::new(x2, y2);
        w.dispatch_event(WindowEvent::PointerMoved { position: p1 });
        w.dispatch_event(WindowEvent::PointerPressed {
            position: p1,
            button: PointerEventButton::Left,
        });
        w.dispatch_event(WindowEvent::PointerMoved { position: p2 });
        let _ = self.rajzol();
    }

    fn felenged(&mut self, x: f32, y: f32) {
        let w = self.app.window();
        w.dispatch_event(WindowEvent::PointerReleased {
            position: LogicalPosition::new(x, y),
            button: PointerEventButton::Left,
        });
        let _ = self.rajzol();
    }

    fn huz(&mut self, x1: f32, y1: f32, x2: f32, y2: f32) {
        self.lenyom_mozgat(x1, y1, x2, y2);
        self.felenged(x2, y2);
    }

    fn billentyu(&mut self, kod: Key) {
        let szoveg: slint::SharedString = kod.into();
        let w = self.app.window();
        w.dispatch_event(WindowEvent::KeyPressed {
            text: szoveg.clone(),
        });
        w.dispatch_event(WindowEvent::KeyReleased { text: szoveg });
        let _ = self.rajzol();
    }

    /// A festett nagy kép tényleges ablakszintű téglalapja `(x, y, w, h)` az aktuális ablakméretből számolva.
    fn festett_kep_doboz(&self) -> (f32, f32, f32, f32) {
        let kep = self.app.get_nezo_kep();
        let sz = kep.size();
        let kw = (sz.width.max(1)) as f32;
        let kh = (sz.height.max(1)) as f32;
        // Margó (#608): 14 képpont minden oldalon, alul 30 képpont.
        let cw = (self.szel as f32 - 280.0 - 28.0).max(1.0);
        let ch = (self.mag as f32 - 29.0 - 105.0 - 46.0 - 44.0).max(1.0);
        let skala = (cw / kw).min(ch / kh);
        let fw = (kw * skala).round();
        let fh = (kh * skala).round();
        let fx = 294.0 + (cw - fw) / 2.0;
        let fy = 89.0 + (ch - fh) / 2.0;
        (fx, fy, fw, fh)
    }
}

fn foto_iras(ut: &Path, kep: &RgbImage, formatum: ImageFormat) -> Result<Foto, String> {
    if let Some(szulo) = ut.parent() {
        std::fs::create_dir_all(szulo).map_err(|h| h.to_string())?;
    }
    kep.save_with_format(ut, formatum)
        .map_err(|h| h.to_string())?;
    let meret = std::fs::metadata(ut).map_err(|h| h.to_string())?.len();
    Ok(Foto {
        ut: ut.to_path_buf(),
        meret,
        mtime_ns: 1,
    })
}

fn szines_minta(szel: u32, mag: u32) -> RgbImage {
    RgbImage::from_fn(szel, mag, |x, y| {
        if x < szel / 2 && y < mag / 2 {
            Rgb([220, 65, 55])
        } else if x >= szel / 2 && y < mag / 2 {
            Rgb([55, 165, 85])
        } else if x < szel / 2 {
            Rgb([55, 105, 200])
        } else {
            Rgb([225, 180, 45])
        }
    })
}

#[test]
fn valodi_egeresemenyes_vagas_panel_huzas_atmeretezes_alkalmaz_es_ujranyitas() -> Result<(), String>
{
    for magassag in [675_u32, 680_u32, 685_u32] {
        let alap =
            crate::kepernyokep::racs_tesztek::TesztMappa::uj(&format!("552-vagas-{magassag}"))?;
        let album = alap.0.join("album");
        let ini = album.join(".picasa.ini");
        let minta0 = szines_minta(320, 240);
        let minta1 = RgbImage::from_pixel(320, 240, Rgb([90, 140, 200]));
        let f0 = foto_iras(&album.join("kep-0.png"), &minta0, ImageFormat::Png)?;
        let f1 = foto_iras(&album.join("kep-1.png"), &minta1, ImageFormat::Png)?;
        let album_klon = album.clone();

        let eredmeny = std::thread::spawn(move || -> Result<(), String> {
            let mut p = VagasProba::uj_merettel(&album_klon, &[f0, f1], 1000, magassag)?;
            let _ = p.rajzol();

            let racs_szel = 1000.0 - 278.0;
            let cella_szel = crate::elrendezes::cella_kiosztott_szelesseg(racs_szel, 144.0);
            p.dupla_kattint(272.0 + cella_szel / 2.0, 90.0 + 135.0 + 9.0 + 72.0);
            p.varj("nagy kép", |p| {
                p.app.get_szerkeszto_allapot().szerkesztheto
            })?;

            // Vágás csempe (19..99, 120..184).
            p.kattint(59.0, 152.0);
            p.varj("vágás panel és 3 javaslat", |p| {
                p.app.get_szerkeszto_allapot().aktiv_eszkoz == "crop"
                    && p.app.global::<VagasAllapot>().get_javaslatok().row_count() == 3
            })?;

            // Festett képdoboz kiszámítása dinamikusan, húzás rajta, mozgatás, sarok átméretezés.
            let (fx, fy, fw, fh) = p.festett_kep_doboz();
            p.huz(fx + fw * 0.2, fy + fh * 0.2, fx + fw * 0.7, fy + fh * 0.7);
            assert!(p.app.global::<VagasAllapot>().get_sel_van());
            let bal_elotte = p.app.global::<VagasAllapot>().get_sel_bal();
            let szel_elotte = p.app.global::<VagasAllapot>().get_sel_szel();

            // Doboz elmozdítása közepéről jobbra-lefelé.
            p.huz(
                fx + fw * 0.45,
                fy + fh * 0.45,
                fx + fw * 0.55,
                fy + fh * 0.50,
            );
            assert!(p.app.global::<VagasAllapot>().get_sel_bal() > bal_elotte + 0.03);

            // Jobb alsó fogantyú (se) húzása kijelölés növelésére.
            let vagas = p.app.global::<VagasAllapot>();
            let se_x = fx + (vagas.get_sel_bal() + vagas.get_sel_szel()) * fw;
            let se_y = fy + (vagas.get_sel_felso() + vagas.get_sel_mag()) * fh;
            p.huz(se_x, se_y, se_x + fw * 0.1, se_y + fh * 0.1);
            assert!(p.app.global::<VagasAllapot>().get_sel_szel() > szel_elotte + 0.04);

            // Előnézet nyomva tartása elrejti a külső halványítást (#808080 nézőháttérre takar).
            p.lenyom_mozgat(192.0, 341.0, 192.0, 341.0);
            let elonezet_kep = p.rajzol();
            assert_eq!(
                *elonezet_kep.get_pixel((fx + 5.0) as u32, (fy + 5.0) as u32),
                Rgb([128, 128, 128]),
                "előnézet tartásakor a külső rész legyen #808080"
            );
            p.felenged(192.0, 341.0);

            // Mégse elveti mentés nélkül.
            p.kattint(192.0, 413.0);
            p.varj("mégse kilép", |p| {
                p.app.get_szerkeszto_allapot().aktiv_eszkoz.is_empty()
            })?;
            assert!(!ini.exists(), "Mégse után nem jöhet létre .picasa.ini");

            // Újranyitjuk a Vágást, legördülőből 4:3 (10. tétel, y=247 + 9*20 + 10), új húzás, Alkalmaz.
            p.kattint(59.0, 152.0);
            p.kattint(130.0, 227.0);
            p.kattint(130.0, 247.0 + 9.0 * 20.0 + 10.0);
            // Az eltérő húzási arány miatt a teszt arányzár nélkül nem adhat 4:3-at.
            p.huz(fx + fw * 0.2, fy + fh * 0.2, fx + fw * 0.8, fy + fh * 0.5);
            let kijeloles = p.app.global::<VagasAllapot>();
            assert!(
                (kijeloles.get_sel_szel() * 320.0 / (kijeloles.get_sel_mag() * 240.0) - 4.0 / 3.0)
                    .abs()
                    < 0.01,
                "a 4:3 kiválasztása utáni keret képaránya 4:3 legyen"
            );
            p.kattint(88.0, 413.0);
            p.varj("a vágás mentése a .picasa.ini fájlba", |p| {
                p.app.get_szerkeszto_allapot().aktiv_eszkoz.is_empty()
                    && p.kezelo.szerkeszto.borrow().render_kesz()
                    && std::fs::read_to_string(&ini).is_ok_and(|s| {
                        s.contains("filters=crop64=1,") && s.contains("crop=rect64(")
                    })
            })?;
            let lanc = p.kezelo.szerkeszto.borrow().lanc().to_owned();
            let crop64 = lanc
                .split("crop64=1,")
                .nth(1)
                .and_then(|maradek| maradek.split(';').next())
                .ok_or("az alkalmazott láncból hiányzik a crop64 keret")?;
            let keret = crate::szerkeszto_vagas::rect64_dekodol(crop64)
                .ok_or("az alkalmazott crop64 keret nem dekódolható")?;
            let alkalmazott_arany = keret.szelesseg() * 320.0 / (keret.magassag() * 240.0);
            assert!(
                (alkalmazott_arany - 4.0 / 3.0).abs() < 0.01,
                "az alkalmazott crop64 aránya {alkalmazott_arany}, nem 4:3"
            );

            let (cx, cy, cw, ch) = p.festett_kep_doboz();
            let elso_rajz = p.rajzol();
            let vagott_nezet = image::imageops::crop_imm(
                &elso_rajz,
                cx as u32 + 10,
                cy as u32 + 25,
                cw as u32 - 20,
                ch as u32 - 35,
            )
            .to_image();

            // Vissza a rácsba, majd újranyitás dupla kattintással: ugyanaz a lánc és ugyanaz a kép.
            p.billentyu(Key::Escape);
            assert!(!p.app.get_nezo_nyitva());
            p.dupla_kattint(272.0 + cella_szel / 2.0, 90.0 + 135.0 + 9.0 + 72.0);
            p.varj("újranyitott vágott kép", |p| {
                p.app.get_szerkeszto_allapot().szerkesztheto
                    && p.kezelo.szerkeszto.borrow().lanc().contains("crop64=1,")
                    && p.kezelo.szerkeszto.borrow().render_kesz()
            })?;
            let (ux, uy, uw, uh) = p.festett_kep_doboz();
            let masodik_rajz = p.rajzol();
            let ujranyitott_nezet = image::imageops::crop_imm(
                &masodik_rajz,
                ux as u32 + 10,
                uy as u32 + 25,
                uw as u32 - 20,
                uh as u32 - 35,
            )
            .to_image();
            assert!(
                vagott_nezet == ujranyitott_nezet,
                "újranyitott vágott kép eltér az alkalmazott nézettől ({}x{} vs {}x{})",
                vagott_nezet.width(),
                vagott_nezet.height(),
                ujranyitott_nezet.width(),
                ujranyitott_nezet.height()
            );

            // Alaphelyzet törli a vágást a láncból és a crop= kulcsból is.
            p.kattint(59.0, 152.0);
            p.varj("vágás újranyitva alaphelyzethez", |p| {
                p.app.get_szerkeszto_allapot().aktiv_eszkoz == "crop"
            })?;
            p.kattint(140.0, 377.0);
            p.varj("alaphelyzet törli a crop kulcsot", |_| {
                std::fs::read_to_string(&ini)
                    .is_ok_and(|s| !s.contains("crop64=") && !s.contains("crop="))
            })?;

            // A valódi Enter-esemény elfogadja a kijelölést és sorozatban a következő képre lép.
            p.huz(fx + fw * 0.2, fy + fh * 0.2, fx + fw * 0.7, fy + fh * 0.7);
            assert!(p.app.global::<VagasAllapot>().get_sel_van());
            p.billentyu(Key::Return);
            p.varj("Enter után a következő kép nyílik meg", |p| {
                p.app.get_nezo_nyitva()
                    && p.kezelo.allapot.borrow().nezett == Some(1)
                    && std::fs::read_to_string(&ini).is_ok_and(|s| s.contains("crop64="))
            })?;
            assert!(
                std::fs::read_to_string(&ini)
                    .is_ok_and(|s| s.contains("crop64=")),
                "A PicasaPy meres_1_crop_enter_kijeloles_nelkul.py szerint Enter elfogadja a kijelölést; a .picasa.ini-ben crop64= kell legyen"
            );
            Ok(())
        })
        .join()
        .map_err(|_| "a vágás tesztszál pánikolt".to_owned())?;
        eredmeny?;
    }
    Ok(())
}

#[test]
fn valodi_egeresemenyes_arva_crop_kulcs_torlodik_autocolor_es_teljes_visszavonas_utan(
) -> Result<(), String> {
    let alap = crate::kepernyokep::racs_tesztek::TesztMappa::uj("552-arva-crop-torles")?;
    let album = alap.0.join("album");
    let ini = album.join(".picasa.ini");
    let kep = szines_minta(320, 240);
    let f0 = foto_iras(&album.join("kep-0.png"), &kep, ImageFormat::Png)?;
    std::fs::write(&ini, b"[kep-0.png]\r\ncrop=rect64(1000200030004000)\r\n")
        .map_err(|h| h.to_string())?;
    let album_klon = album.clone();

    std::thread::spawn(move || -> Result<(), String> {
        let mut p = VagasProba::uj_merettel(&album_klon, &[f0], 1000, 680)?;
        let _ = p.rajzol();
        let racs_szel = 1000.0 - 278.0;
        let cella_szel = crate::elrendezes::cella_kiosztott_szelesseg(racs_szel, 144.0);
        p.dupla_kattint(272.0 + cella_szel / 2.0, 90.0 + 135.0 + 9.0 + 72.0);
        p.varj("kép betölt", |p| {
            p.app.get_szerkeszto_allapot().szerkesztheto
        })?;

        // Automatikus szín csempe kattintás -> crop= törlődik.
        p.kattint(221.0, 216.0);
        p.varj("autocolor törli az árva crop kulcsot", |_| {
            std::fs::read_to_string(&ini)
                .is_ok_and(|s| s.contains("filters=autocolor=1;") && !s.contains("crop="))
        })?;

        // Visszavonás gomb kattintás -> üres lánc, crop= nem térhet vissza.
        p.kattint(73.0, 385.0);
        p.varj("teljes visszavonás után sincs crop=", |p| {
            !p.app.get_szerkeszto_allapot().visszavonhato
                && std::fs::read_to_string(&ini)
                    .is_ok_and(|s| !s.contains("filters=") && !s.contains("crop="))
        })?;
        Ok(())
    })
    .join()
    .map_err(|_| "az árva crop tesztszál pánikolt".to_owned())?
}

#[test]
fn valodi_egeresemenyes_kiegyenesites_racs_huzas_elonezet_alkalmaz_es_megse() -> Result<(), String>
{
    let alap = crate::kepernyokep::racs_tesztek::TesztMappa::uj("552-kiegyenesites")?;
    let album = alap.0.join("album");
    let ini = album.join(".picasa.ini");
    let kep = szines_minta(320, 240);
    let f0 = foto_iras(&album.join("kep-0.png"), &kep, ImageFormat::Png)?;
    let album_klon = album.clone();

    std::thread::spawn(move || -> Result<(), String> {
        let mut p = VagasProba::uj_merettel(&album_klon, &[f0], 1000, 680)?;
        let _ = p.rajzol();
        let racs_szel = 1000.0 - 278.0;
        let cella_szel = crate::elrendezes::cella_kiosztott_szelesseg(racs_szel, 144.0);
        p.dupla_kattint(272.0 + cella_szel / 2.0, 90.0 + 135.0 + 9.0 + 72.0);
        p.varj("nagy kép betölt", |p| {
            p.app.get_szerkeszto_allapot().szerkesztheto
        })?;
        let (fx, fy, fw, fh) = p.festett_kep_doboz();
        let kezdo_nezet = image::imageops::crop_imm(
            &p.rajzol(),
            fx as u32 + 20,
            fy as u32 + 30,
            fw as u32 - 40,
            fh as u32 - 90,
        )
        .to_image();

        // Kiegyenesítés csempe (100..180, 120..184).
        p.kattint(140.0, 152.0);
        p.varj("kiegyenesítés nyitva", |p| {
            p.app.get_szerkeszto_allapot().aktiv_eszkoz == "tilt"
        })?;

        // A rács megjelenése előtti kép nem alkalmas a csúszka élő renderének mérésére.
        let racs_alatti_alap = image::imageops::crop_imm(
            &p.rajzol(),
            fx as u32 + 20,
            fy as u32 + 30,
            fw as u32 - 40,
            fh as u32 - 90,
        )
        .to_image();

        let sav_x = fx + (fw - 447.0) / 2.0;
        let sav_y = fy + fh - 38.0;
        let pozitiv_x = sav_x + 7.0 + 253.0 * 0.8;
        let negativ_x = sav_x + 7.0 + 253.0 * 0.2;
        // Csúszka elhúzása felengedés nélkül -> élő előnézet azonnal módosítja a képet!
        p.lenyom_mozgat(sav_x + 133.5, sav_y + 14.0, pozitiv_x, sav_y + 14.0);
        p.varj("élő előnézet tilt közben", |p| {
            let most = image::imageops::crop_imm(
                &p.rajzol(),
                fx as u32 + 20,
                fy as u32 + 30,
                fw as u32 - 40,
                fh as u32 - 90,
            )
            .to_image();
            most != racs_alatti_alap
        })?;
        let pozitiv = p.app.global::<VagasAllapot>().get_tilt_ertek();
        assert!(
            (pozitiv - 0.6).abs() < 0.005,
            "a 80%-os PicasaPy csúszkaállásnak 0.6 tilt érték felel meg, ténylegesen {pozitiv}"
        );
        p.felenged(pozitiv_x, sav_y + 14.0);
        assert!(!ini.exists(), "húzás alatt nem menthet a tilt");

        // MÉGSE gomb visszaállít mentés nélkül.
        p.kattint(sav_x + 365.0 + 41.0, sav_y + 14.0);
        p.varj("mégse visszaállítja a képet", |p| {
            p.app.get_szerkeszto_allapot().aktiv_eszkoz.is_empty()
                && image::imageops::crop_imm(
                    &p.rajzol(),
                    fx as u32 + 20,
                    fy as u32 + 30,
                    fw as u32 - 40,
                    fh as u32 - 90,
                )
                .to_image()
                    == kezdo_nezet
        })?;
        assert!(!ini.exists());

        // Újranyitjuk, elhúzzuk, ALKALMAZ-ra kattintunk -> menti a tilt=1,... láncot.
        p.kattint(140.0, 152.0);
        p.huz(sav_x + 133.5, sav_y + 14.0, negativ_x, sav_y + 14.0);
        let negativ = p.app.global::<VagasAllapot>().get_tilt_ertek();
        assert!(
            (negativ + 0.6).abs() < 0.005,
            "a 20%-os PicasaPy csúszkaállásnak -0.6 tilt érték felel meg, ténylegesen {negativ}"
        );
        p.kattint(sav_x + 278.0 + 41.0, sav_y + 14.0);
        p.varj("tilt mentve az inibe", |p| {
            p.app.get_szerkeszto_allapot().aktiv_eszkoz.is_empty()
                && p.kezelo.szerkeszto.borrow().render_kesz()
                && std::fs::read_to_string(&ini).is_ok_and(|s| s.contains("filters=tilt=1,"))
        })?;
        let mentett_ini = std::fs::read_to_string(&ini).map_err(|hiba| hiba.to_string())?;
        let mentett_tilt = mentett_ini
            .lines()
            .find(|sor| sor.starts_with("filters="))
            .and_then(|sor| sor.split_once("tilt=1,").map(|(_, maradek)| maradek))
            .and_then(|maradek| maradek.split(',').next())
            .and_then(|szam| szam.parse::<f64>().ok())
            .ok_or("a mentett filters sor tilt értéke nem olvasható")?;
        assert!(
            (mentett_tilt + 0.6).abs() < 0.005,
            "a mentett tilt értéke {mentett_tilt}, a húzott negatív szög -0.6 volt"
        );

        let mentett_rajz = image::imageops::crop_imm(
            &p.rajzol(),
            fx as u32 + 20,
            fy as u32 + 30,
            fw as u32 - 40,
            fh as u32 - 90,
        )
        .to_image();
        assert!(
            mentett_rajz != kezdo_nezet,
            "alkalmazott kiegyenesítés képe nem változott"
        );

        // Vissza és újranyitás: pontosan ugyanaz a kép és lánc nyílik meg.
        p.billentyu(Key::Escape);
        p.dupla_kattint(272.0 + cella_szel / 2.0, 90.0 + 135.0 + 9.0 + 72.0);
        p.varj("újranyitott kiegyenesített kép", |p| {
            p.app.get_szerkeszto_allapot().szerkesztheto
                && p.kezelo.szerkeszto.borrow().lanc().contains("tilt=1,")
                && p.kezelo.szerkeszto.borrow().render_kesz()
        })?;
        let ujra_rajz = image::imageops::crop_imm(
            &p.rajzol(),
            fx as u32 + 20,
            fy as u32 + 30,
            fw as u32 - 40,
            fh as u32 - 90,
        )
        .to_image();
        assert!(
            mentett_rajz == ujra_rajz,
            "újranyitott kiegyenesített kép eltér"
        );
        Ok(())
    })
    .join()
    .map_err(|_| "a kiegyenesítés tesztszál pánikolt".to_owned())?
}

#[test]
fn tdd552_exif6_nyitott_vagassal_hatterben_renderel_tajolt_merettel() -> Result<(), String> {
    use crate::munkasok::Eredmeny;

    let alap = crate::kepernyokep::racs_tesztek::TesztMappa::uj("552-exif6-vagas-hatterrender")?;
    let album = alap.0.join("album");
    std::fs::create_dir_all(&album).map_err(|hiba| hiba.to_string())?;
    let ut = album.join("tajolt.jpg");
    let kep = RgbImage::from_fn(120, 80, |x, y| {
        Rgb([((x * 3) % 255) as u8, ((y * 5) % 255) as u8, 70])
    });
    let mut nyers = Vec::new();
    image::codecs::jpeg::JpegEncoder::new_with_quality(&mut nyers, 95)
        .encode_image(&kep)
        .map_err(|hiba| hiba.to_string())?;
    let exif6: [u8; 36] = [
        0xff, 0xe1, 0x00, 0x22, 0x45, 0x78, 0x69, 0x66, 0x00, 0x00, 0x4d, 0x4d, 0x00, 0x2a, 0x00,
        0x00, 0x00, 0x08, 0x00, 0x01, 0x01, 0x12, 0x00, 0x03, 0x00, 0x00, 0x00, 0x01, 0x00, 0x06,
        0x00, 0x00, 0x00, 0x00, 0x00, 0x00,
    ];
    let mut jpg = Vec::with_capacity(nyers.len() + exif6.len());
    jpg.extend_from_slice(&nyers[..2]);
    jpg.extend_from_slice(&exif6);
    jpg.extend_from_slice(&nyers[2..]);
    std::fs::write(&ut, &jpg).map_err(|hiba| hiba.to_string())?;
    let foto = Foto {
        ut: ut.clone(),
        meret: jpg.len() as u64,
        mtime_ns: 1,
    };
    let p = VagasProba::uj_merettel(&album, std::slice::from_ref(&foto), 1000, 680)?;
    p.kezelo.allapot.borrow_mut().nezett = Some(0);
    let megnyitas_sorszam = p.kezelo.allapot.borrow_mut().nagy_kep_sorszam_novel();
    {
        let mut szerkeszto = p.kezelo.szerkeszto.borrow_mut();
        szerkeszto.betoltes_kezdese(0);
        szerkeszto.set_aktiv_eszkoz("crop");
    }
    let elonezet = crate::szerkeszto::Elonezet::uj(
        pr_thumbs::belyegkep::dekodol_tajolva(&ut, 960).map_err(|hiba| hiba.to_string())?,
        &ut,
    );
    assert_eq!(elonezet.kep.dimensions(), (80, 120));

    let munkas = p
        .kezelo
        .szerkeszto_munkas
        .as_ref()
        .ok_or("hiányzó szerkesztő munkás")?
        .clone();
    let (felold_ki, felold_be) = mpsc::channel();
    let (elert_ki, elert_be) = mpsc::channel();
    munkas.teszt_render_kaput_beallit(felold_be, elert_ki);
    let eredmeny = Eredmeny::Nagy {
        id: 0,
        megnyitas_sorszam,
        foto,
        kep: None,
        lanc: "crop64=1,40004000c000ffff;".to_owned(),
        crop: Some("rect64(40004000c000ffff)".to_owned()),
        filters_hiba: None,
        forgatas: 0,
        figyelmeztetes: None,
        eredeti: Some(elonezet),
    };
    let _ = super::feldolgoz_eredmenyt(
        &p.app,
        &p.kezelo.allapot,
        &p.kezelo.szerkeszto,
        p.kezelo.szerkeszto_munkas.as_ref(),
        eredmeny,
    );
    let hatterben_elindult = elert_be.recv_timeout(VARAKOZAS).is_ok();
    let _ = felold_ki.send(());
    assert!(
        hatterben_elindult,
        "nyitott Vágásnál a render a háttérmunkásba kerüljön"
    );
    assert_eq!(
        p.kezelo.szerkeszto.borrow().forras_meret(),
        (80, 120),
        "az EXIF 6 tájolt forrásméretet kell megtartani"
    );
    Ok(())
}
