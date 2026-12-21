//! A menüsor-tesztek próbapadja: kijelző nélküli főablak három mappával, valódi egér- és
//! billentyűesemények, és a felület `megjelent` jelzéseinek naplója arról, mit és hova
//! rajzolt ki.

use std::cell::{Cell, RefCell};
use std::rc::Rc;

use slint::platform::software_renderer::MinimalSoftwareWindow;
use slint::platform::{Key, PointerEventButton, WindowEvent};
use slint::{
    ComponentHandle, LogicalPosition, Model, ModelRc, PhysicalSize, Rgb8Pixel, SharedString,
    VecModel,
};

use crate::mappalista_nezet::{RendszerMappak, TaroltBeallitas};
use crate::menusor_felulet::bekot_kilepessel;
use crate::oldalsav::OldalsavModell;
use crate::ures_allapot::tesztek::probaablak;
use crate::{AppWindow, MappaElem, MenuAllapot};

pub(super) const SZELES: usize = 1000;
pub(super) const MAGAS: usize = 680;

/// Egy kirajzolt sor (a menüsor címei a `-1` panel alatt jönnek).
#[derive(Debug, Clone)]
pub(super) struct Rajzolt {
    pub(super) panel: i32,
    pub(super) sor: i32,
    pub(super) felirat: String,
    pub(super) billentyu: String,
    pub(super) x: f32,
    pub(super) y: f32,
    pub(super) szelesseg: f32,
    pub(super) magassag: f32,
}

/// Minden, amit egy parancs megváltoztathat.
#[derive(Debug, PartialEq)]
pub(super) struct Lenyomat {
    kilepesek: usize,
    visszak: usize,
    mappa_valasztasok: Vec<i32>,
    konyvtar_szelek: Vec<bool>,
    nezet_valasztasok: Vec<String>,
    nezo_nyitva: bool,
    aktiv_mappa: i32,
    gorgetes: f32,
    mappakezelo_nyitva: bool,
}

impl Lenyomat {
    /// Ugyanez az állapot, miután a néző egyszer visszalépett a könyvtárba.
    pub(super) fn visszalepes_utan(self) -> Self {
        Self {
            visszak: self.visszak + 1,
            nezo_nyitva: false,
            ..self
        }
    }
}

pub(super) struct Proba {
    pub(super) ablak: Rc<MinimalSoftwareWindow>,
    /// Az ablak magassága: a rajzpuffer ehhez igazodik.
    magassag: usize,
    pub(super) app: AppWindow,
    pub(super) rajzoltak: Rc<RefCell<Vec<Rajzolt>>>,
    pub(super) cimek: Vec<Rajzolt>,
    pub(super) kilepesek: Rc<Cell<usize>>,
    pub(super) visszak: Rc<Cell<usize>>,
    pub(super) mappa_valasztasok: Rc<RefCell<Vec<i32>>>,
    /// A rács széléhez kért görgetések: igaz a vége.
    pub(super) konyvtar_szelek: Rc<RefCell<Vec<bool>>>,
    /// A bal oldalsáv nézetmenüjének kért műveletei.
    pub(super) nezet_valasztasok: Rc<RefCell<Vec<String>>>,
}

impl Proba {
    /// A főablak három mappával, a menüsor bekötve, a programfunkciók helyén jegyzők.
    pub(super) fn uj() -> Result<Self, String> {
        Self::uj_magassag(MAGAS as u32)
    }

    pub(super) fn uj_magassag(magassag: u32) -> Result<Self, String> {
        let (ablak, app) = probaablak()?;
        ablak.set_size(PhysicalSize::new(SZELES as u32, magassag));
        let mappak: Vec<MappaElem> = ["egy", "ketto", "harom"]
            .into_iter()
            .map(|nev| MappaElem {
                nev: nev.into(),
                db: 1,
                fajta: "folder".into(),
                ..MappaElem::default()
            })
            .collect();
        app.set_mappak(ModelRc::new(VecModel::from(mappak)));
        // a nézetmenü a modell alapállapotában: lapos nézet, dátum szerinti rendezés, képek
        // nélkül az Asztal és a Képek gyorsmappa tiltott
        let modell = OldalsavModell::uj(
            &TaroltBeallitas::default(),
            RendszerMappak::default(),
            Vec::new(),
        );
        app.set_nezet_menu(modell.menu_allapot());

        let kilepesek = Rc::new(Cell::new(0));
        let visszak = Rc::new(Cell::new(0));
        let mappa_valasztasok = Rc::new(RefCell::new(Vec::new()));
        let konyvtar_szelek = Rc::new(RefCell::new(Vec::new()));
        let nezet_valasztasok = Rc::new(RefCell::new(Vec::new()));
        let rajzoltak = Rc::new(RefCell::new(Vec::new()));

        let (gyenge, szam) = (app.as_weak(), Rc::clone(&visszak));
        app.on_vissza(move || {
            szam.set(szam.get() + 1);
            if let Some(app) = gyenge.upgrade() {
                app.set_nezo_nyitva(false);
            }
        });
        let gyenge = app.as_weak();
        app.on_mappakezelo_kerve(move || {
            if let Some(app) = gyenge.upgrade() {
                app.set_mappakezelo_nyitva(true);
            }
        });
        let jegyzet = Rc::clone(&mappa_valasztasok);
        app.on_mappa_valasztva(move |mappa| jegyzet.borrow_mut().push(mappa));
        let jegyzet = Rc::clone(&konyvtar_szelek);
        app.on_konyvtar_szele(move |vegere| jegyzet.borrow_mut().push(vegere));
        let jegyzet = Rc::clone(&nezet_valasztasok);
        app.on_nezet_menu_valasztva(move |azonosito| jegyzet.borrow_mut().push(azonosito.into()));
        let jegyzet = Rc::clone(&rajzoltak);
        app.global::<MenuAllapot>().on_megjelent(
            move |panel, sor, felirat: SharedString, billentyu: SharedString, x, y, sz, m| {
                jegyzet.borrow_mut().push(Rajzolt {
                    panel,
                    sor,
                    felirat: felirat.into(),
                    billentyu: billentyu.into(),
                    x,
                    y,
                    szelesseg: sz,
                    magassag: m,
                });
            },
        );
        app.global::<MenuAllapot>().set_jelentsen(true);
        let szam = Rc::clone(&kilepesek);
        bekot_kilepessel(&app, move || szam.set(szam.get() + 1));

        let mut proba = Self {
            ablak,
            magassag: magassag as usize,
            app,
            rajzoltak,
            cimek: Vec::new(),
            kilepesek,
            visszak,
            mappa_valasztasok,
            konyvtar_szelek,
            nezet_valasztasok,
        };
        proba.rajz();
        proba.cimek = proba.panel_sorai(-1);
        Ok(proba)
    }

    /// Egy rajzolás: ekkor jönnek létre a feltételes elemek, utána a sorok 1 ms-os
    /// időzítője elmondja, mit rajzoltak ki.
    pub(super) fn rajz(&self) -> Vec<Rgb8Pixel> {
        slint::platform::update_timers_and_animations();
        let meret = self.ablak.size();
        let szel = (meret.width as usize).max(SZELES);
        let mag = (meret.height as usize).max(self.magassag);
        let mut puffer = vec![Rgb8Pixel::default(); szel * mag];
        self.ablak.request_redraw();
        self.ablak.draw_if_needed(|rajzolo| {
            rajzolo.render(&mut puffer, szel);
        });
        std::thread::sleep(std::time::Duration::from_millis(3));
        slint::platform::update_timers_and_animations();
        puffer
    }

    pub(super) fn panel_sorai(&self, panel: i32) -> Vec<Rajzolt> {
        let mut sorok: Vec<Rajzolt> = self
            .rajzoltak
            .borrow()
            .iter()
            .filter(|r| r.panel == panel)
            .cloned()
            .collect();
        sorok.sort_by_key(|r| r.sor);
        sorok
    }

    pub(super) fn mutat(&self, x: f32, y: f32) {
        self.app.window().dispatch_event(WindowEvent::PointerMoved {
            position: LogicalPosition::new(x, y),
        });
    }

    pub(super) fn kattint(&self, x: f32, y: f32) {
        self.mutat(x, y);
        let position = LogicalPosition::new(x, y);
        let button = PointerEventButton::Left;
        self.app
            .window()
            .dispatch_event(WindowEvent::PointerPressed { position, button });
        self.app
            .window()
            .dispatch_event(WindowEvent::PointerReleased { position, button });
        self.rajz();
    }

    pub(super) fn sorra_kattint(&self, sor: &Rajzolt) {
        self.kattint(sor.x + 12.0, sor.y + sor.magassag / 2.0);
    }

    /// A balra kifordult harmadik szintű panel eltakarhatja az első szint sorait.
    pub(super) fn al_almenut_bezar(&self) {
        self.app.global::<MenuAllapot>().set_al2(-1);
        self.rajz();
    }

    pub(super) fn nyitott(&self) -> i32 {
        self.app.global::<MenuAllapot>().get_nyitott()
    }

    /// A főmenü megnyitása a címére kattintva; a visszaadott sorok a lenyíló paneléi.
    pub(super) fn menut_nyit(&self, sorszam: usize) -> Result<Vec<Rajzolt>, String> {
        if self.nyitott() >= 0 {
            self.app.global::<MenuAllapot>().invoke_zarj();
            self.rajz();
        }
        self.rajzoltak.borrow_mut().clear();
        let cim = self
            .cimek
            .get(sorszam)
            .ok_or_else(|| format!("nincs {sorszam}. menücím a sávon"))?;
        self.sorra_kattint(cim);
        if self.nyitott() != sorszam as i32 {
            return Err(format!(
                "a(z) {} menü nem nyílt meg kattintásra: {}",
                cim.felirat,
                self.nyitott()
            ));
        }
        let panel = self.panel_szama(sorszam)?;
        Ok(self.panel_sorai(panel))
    }

    pub(super) fn panel_szama(&self, cim: usize) -> Result<i32, String> {
        self.app
            .global::<MenuAllapot>()
            .get_cimek()
            .row_data(cim)
            .map(|c| c.panel)
            .ok_or_else(|| format!("nincs {cim}. menücím a modellben"))
    }

    pub(super) fn tetel(&self, panel: i32, sor: i32) -> Result<crate::MenuTetel, String> {
        self.app
            .global::<MenuAllapot>()
            .get_panelek()
            .row_data(panel as usize)
            .and_then(|p| p.tetelek.row_data(sor as usize))
            .ok_or_else(|| format!("nincs ilyen sor a modellben: {panel}/{sor}"))
    }

    /// A főmenün belül az azonosító szerinti sorra mutató kirajzolt sor.
    pub(super) fn keresd(&self, sorok: &[Rajzolt], azonosito: &str) -> Result<Rajzolt, String> {
        for sor in sorok {
            if self.tetel(sor.panel, sor.sor)?.azonosito == azonosito {
                return Ok(sor.clone());
            }
        }
        Err(format!(
            "a kirajzolt panelen nincs ilyen tétel: {azonosito}"
        ))
    }

    pub(super) fn leut(&self, szoveg: SharedString) {
        let window = self.app.window();
        window.dispatch_event(WindowEvent::KeyPressed {
            text: szoveg.clone(),
        });
        window.dispatch_event(WindowEvent::KeyReleased { text: szoveg });
    }

    /// A `Ctrl+Shift+O` alakú billentyűnév leütése valódi eseményekkel.
    pub(super) fn billentyuzik(&self, nev: &str) -> Result<(), String> {
        let (szoveg, ctrl, shift, alt) = esemeny(nev)?;
        let modositok: Vec<SharedString> =
            [(ctrl, Key::Control), (shift, Key::Shift), (alt, Key::Alt)]
                .into_iter()
                .filter(|(kell, _)| *kell)
                .map(|(_, key)| key.into())
                .collect();
        let window = self.app.window();
        for text in &modositok {
            window.dispatch_event(WindowEvent::KeyPressed { text: text.clone() });
        }
        self.leut(szoveg);
        for text in modositok {
            window.dispatch_event(WindowEvent::KeyReleased { text });
        }
        self.rajz();
        Ok(())
    }

    pub(super) fn lenyomat(&self) -> Lenyomat {
        Lenyomat {
            kilepesek: self.kilepesek.get(),
            visszak: self.visszak.get(),
            mappa_valasztasok: self.mappa_valasztasok.borrow().clone(),
            konyvtar_szelek: self.konyvtar_szelek.borrow().clone(),
            nezet_valasztasok: self.nezet_valasztasok.borrow().clone(),
            nezo_nyitva: self.app.get_nezo_nyitva(),
            aktiv_mappa: self.app.get_aktiv_mappa(),
            gorgetes: self.app.get_gorgetes(),
            mappakezelo_nyitva: self.app.get_mappakezelo_nyitva(),
        }
    }
}

/// A billentyűnévből a Slint eseménye: a szöveg és a módosítók.
pub(super) fn esemeny(nev: &str) -> Result<(SharedString, bool, bool, bool), String> {
    let mut reszek: Vec<&str> = nev.split('+').collect();
    let utolso = reszek.pop().ok_or("üres billentyűnév")?;
    let van = |m: &str| reszek.contains(&m);
    let kulonleges: &[(&str, Key)] = &[
        ("Esc", Key::Escape),
        ("Enter", Key::Return),
        ("Delete", Key::Delete),
        ("Home", Key::Home),
        ("End", Key::End),
        ("Left", Key::LeftArrow),
        ("Right", Key::RightArrow),
        ("Up", Key::UpArrow),
        ("Down", Key::DownArrow),
        ("Space", Key::Space),
        ("Tab", Key::Tab),
        ("F1", Key::F1),
        ("F2", Key::F2),
        ("F3", Key::F3),
        ("F4", Key::F4),
        ("F5", Key::F5),
        ("F6", Key::F6),
        ("F7", Key::F7),
        ("F8", Key::F8),
        ("F11", Key::F11),
    ];
    let szoveg: SharedString = match kulonleges.iter().find(|(n, _)| *n == utolso) {
        Some((_, Key::Tab)) if van("Shift") => Key::Backtab.into(),
        Some((_, key)) => (*key).into(),
        None if utolso.chars().count() == 1 && van("Shift") => utolso.into(),
        None if utolso.chars().count() == 1 => utolso.to_lowercase().into(),
        None => return Err(format!("ismeretlen billentyű a névben: {nev}")),
    };
    Ok((szoveg, van("Ctrl"), van("Shift"), van("Alt")))
}
