//! A saját mappagyűjtemények a valódi `Kezelo`-n (#904): valódi képtár a lemezen, valódi
//! egérkattintás és billentyű, a `.picasa.ini` ellenőrzése és újraindítás.

use std::cell::RefCell;
use std::path::{Path, PathBuf};
use std::rc::Rc;
use std::time::{Duration, Instant};

use image::{Rgb, RgbImage};
use slint::platform::software_renderer::MinimalSoftwareWindow;
use slint::platform::{Key, PointerEventButton, WindowEvent};
use slint::{ComponentHandle, LogicalPosition, Model, SharedString};

use super::super::super::mappalista_felulet_tesztek::{rajz, TesztGyorstar};
use super::super::super::*;
use crate::felulet_generalt::ProjektAllapot;
use crate::kepernyokep::{picasapy_referencia_fajl, png_osszevetese};
use crate::mappalista_nezet::RendszerMappak;
use crate::ures_allapot::tesztek::probaablak;
use crate::{GyujtemenyAllapot, GyujtemenyParbeszedFajta, HibasavAllapot, MappaElem, MenuAllapot};

type Eredmeny904 = Result<(), String>;

/// A kirajzolt menüsorok: felirat és a sor közepe.
type Sorok = Rc<RefCell<Vec<(String, f32, f32)>>>;

struct Proba {
    ablak: Rc<MinimalSoftwareWindow>,
    app: AppWindow,
    kezelo: Kezelo,
    menusorok: Sorok,
}

impl Proba {
    /// A program indulása a megadott kétmappás képtárral és adatmappával.
    fn indit(gyoker: &Path, gyorstar: &Path) -> Result<Self, String> {
        Self::indit_mappakkal(gyoker, gyorstar, 2)
    }

    /// Indulás a háttérbeolvasással; `mappa_db` a rejtetlen mappák száma.
    fn indit_mappakkal(gyoker: &Path, gyorstar: &Path, mappa_db: usize) -> Result<Self, String> {
        let (ablak, app) = probaablak()?;
        let kezelo = Kezelo::teszt_uj(
            &app,
            gyoker.to_path_buf(),
            gyorstar.to_path_buf(),
            RendszerMappak::default(),
            Vec::new(),
        );
        crate::menusor_felulet::bekot_kilepessel(&app, || {});
        let menusorok = Sorok::default();
        let jegyzet = Rc::clone(&menusorok);
        app.global::<MenuAllapot>().on_megjelent(
            move |_, _, felirat: SharedString, _, x, y, _, magassag| {
                jegyzet
                    .borrow_mut()
                    .push((felirat.into(), x + 12.0, y + magassag / 2.0));
            },
        );
        app.global::<MenuAllapot>().set_jelentsen(true);
        crate::munkasok::indit_indulo_beolvasas_csak_gyokerrel(
            gyoker.to_path_buf(),
            gyorstar.to_path_buf(),
            gyorstar.join("arcnaplo.txt"),
            kezelo.eredmeny_ki.clone(),
            true,
        );
        let mut proba = Self {
            ablak,
            app,
            kezelo,
            menusorok,
        };
        // minden mappa vagy a Mappák listáján, vagy a Projektek, illetve az Egyebek alatt áll
        proba.var("a mappalista betöltése", |p| {
            let allapot = p.app.global::<ProjektAllapot>();
            p.lista().len()
                + allapot.get_projekt_mappak().row_count()
                + allapot.get_egyeb_mappak().row_count()
                == mappa_db
        })?;
        Ok(proba)
    }

    fn rajzol(&self) {
        slint::platform::update_timers_and_animations();
        rajz(&self.ablak);
        std::thread::sleep(Duration::from_millis(3));
        slint::platform::update_timers_and_animations();
    }

    /// A háttérszálak eredményeit addig dolgozza fel, amíg a feltétel igaz nem lesz.
    fn var(&mut self, mire: &str, feltetel: impl Fn(&Self) -> bool) -> Eredmeny904 {
        let hatarido = Instant::now() + Duration::from_secs(20);
        loop {
            self.kezelo.utem(&self.app);
            self.rajzol();
            if feltetel(self) {
                return Ok(());
            }
            if Instant::now() > hatarido {
                return Err(format!(
                    "nem történt meg: {mire}; sorok: {:?}",
                    self.sorok()
                ));
            }
        }
    }

    fn kattint(&mut self, (x, y): (f32, f32), button: PointerEventButton) {
        let position = LogicalPosition::new(x, y);
        let ablak = self.app.window();
        ablak.dispatch_event(WindowEvent::PointerMoved { position });
        ablak.dispatch_event(WindowEvent::PointerPressed { position, button });
        ablak.dispatch_event(WindowEvent::PointerReleased { position, button });
        self.kezelo.utem(&self.app);
        self.rajzol();
    }

    fn billentyu(&mut self, text: SharedString) {
        let ablak = self.app.window();
        ablak.dispatch_event(WindowEvent::KeyPressed { text: text.clone() });
        ablak.dispatch_event(WindowEvent::KeyReleased { text });
        self.kezelo.utem(&self.app);
        self.rajzol();
    }

    fn gepel(&mut self, szoveg: &str) {
        for jel in szoveg.chars() {
            self.billentyu(jel.to_string().into());
        }
    }

    fn mindent_kijelol(&mut self) {
        let ctrl: SharedString = Key::Control.into();
        self.app
            .window()
            .dispatch_event(WindowEvent::KeyPressed { text: ctrl.clone() });
        self.billentyu("a".into());
        self.app
            .window()
            .dispatch_event(WindowEvent::KeyReleased { text: ctrl });
    }

    fn mappak(&self) -> Vec<MappaElem> {
        self.app.get_mappak().iter().collect()
    }

    /// A mappalista sorai rövid alakban: a gyűjtemény fejléce `#név (db)`, a gyűjtemény
    /// mappája `  név`, a többi mappa a neve.
    fn sorok(&self) -> Vec<String> {
        self.mappak()
            .iter()
            .filter(|sor| sor.fajta == "collection" || sor.fajta == "folder")
            .map(|sor| match (sor.fajta.as_str(), sor.gyujtemenyben) {
                ("collection", _) => format!("#{} ({})", sor.nev, sor.db),
                (_, true) => format!("  {}", sor.nev),
                _ => sor.nev.to_string(),
            })
            .collect()
    }

    /// A Mappák listájának sorai név szerint (a dátum szerinti sorrend közömbös).
    fn lista(&self) -> Vec<String> {
        let mut sorok: Vec<String> = self
            .mappak()
            .iter()
            .filter(|sor| sor.fajta == "folder" && !sor.gyujtemenyben)
            .map(|sor| sor.nev.to_string())
            .collect();
        sorok.sort();
        sorok
    }

    /// A saját gyűjtemények fejlécei és sorai, a megjelenés sorrendjében.
    fn gyujtemenyek(&self) -> Vec<String> {
        let sorok = self.sorok();
        let eleje = sorok
            .iter()
            .position(|sor| sor.starts_with('#'))
            .unwrap_or(sorok.len());
        sorok[eleje..].to_vec()
    }

    /// A saját gyűjtemény mappasorának sorszáma.
    fn tag_sora(&self, nev: &str) -> Result<usize, String> {
        self.mappak()
            .iter()
            .position(|sor| sor.gyujtemenyben && sor.nev == nev)
            .ok_or_else(|| format!("nincs gyűjtemény-sor: {nev}; sorok: {:?}", self.sorok()))
    }

    /// Rendezve, ahol a Mappák sorrendje (dátum szerint) közömbös.
    fn rendezve(&self) -> Vec<String> {
        let mut sorok = self.sorok();
        sorok.sort();
        sorok
    }

    fn sor_teteje(&self, index: usize) -> f32 {
        let index = u16::try_from(index).map_or(0.0, f32::from);
        self.app.get_mappafejlec_y() + 22.0 + 22.0 * index
    }

    fn sor_kozepe(&self, fajta: &str, nev: &str) -> Result<(f32, f32), String> {
        let index = self
            .mappak()
            .iter()
            .position(|sor| sor.fajta == fajta && sor.nev == nev)
            .ok_or_else(|| format!("nincs {fajta} sor: {nev}; sorok: {:?}", self.sorok()))?;
        Ok((60.0, self.sor_teteje(index) + 11.0))
    }

    fn menusor(&self, felirat: &str) -> Result<(f32, f32), String> {
        self.menusorok
            .borrow()
            .iter()
            .rev()
            .find(|(f, ..)| f == felirat)
            .map(|(_, x, y)| (*x, *y))
            .ok_or_else(|| {
                let latott: Vec<_> = self.menusorok.borrow().iter().cloned().collect();
                format!("nincs kirajzolt menüsor: {felirat}; látott: {latott:?}")
            })
    }

    /// Jobb kattintás a soron, majd a menüútvonal tételein bal kattintás.
    fn menubol(&mut self, fajta: &str, nev: &str, utvonal: &[&str]) -> Eredmeny904 {
        let pont = self.sor_kozepe(fajta, nev)?;
        self.menusorok.borrow_mut().clear();
        self.kattint(pont, PointerEventButton::Right);
        for felirat in utvonal {
            self.var("a helyi menüsor kirajzolása", |p| {
                p.menusor(felirat).is_ok()
            })?;
            let tetel = self.menusor(felirat)?;
            self.kattint(tetel, PointerEventButton::Left);
        }
        Ok(())
    }

    fn uj_gyujtemeny(&mut self, mappa: &str) -> Eredmeny904 {
        self.menubol(
            "folder",
            mappa,
            &["Áthelyezés gyűjteménybe", "Új gyűjtemény…"],
        )?;
        assert_eq!(self.parbeszed(), GyujtemenyParbeszedFajta::Uj);
        Ok(())
    }

    fn parbeszed(&self) -> GyujtemenyParbeszedFajta {
        self.app.global::<GyujtemenyAllapot>().get_parbeszed()
    }

    fn hiba(&self) -> String {
        self.app.global::<GyujtemenyAllapot>().get_hiba().into()
    }

    /// A párbeszéd bal felső sarka az ablak közepén.
    fn parbeszed_sarka(&self, szeles: f32, magas: f32) -> (f32, f32) {
        ((1000.0 - szeles) / 2.0, ((680.0 - magas) / 2.0).floor())
    }

    /// Az OK, illetve a Mégse közepe a névkérőn.
    fn nevkero_gomb(&self, ok: bool) -> (f32, f32) {
        let magas = if self.hiba().is_empty() { 128.0 } else { 151.0 };
        let (x, y) = self.parbeszed_sarka(272.0, magas);
        (x + if ok { 140.0 } else { 226.0 }, y + magas - 18.0)
    }

    /// A törlés kérdésének pontja a párbeszéd sarkához képest.
    fn torles_pontja(&self, dx: f32, dy: f32) -> (f32, f32) {
        let (x, y) = self.parbeszed_sarka(332.0, 145.0);
        (x + dx, y + dy)
    }

    /// A rácsban látszó képek száma.
    fn lathato(&self) -> usize {
        self.kezelo.allapot.borrow().lathato_db()
    }

    fn bezart(&self, nev: &str) -> bool {
        self.mappak()
            .iter()
            .any(|sor| sor.fajta == "collection" && sor.nev == nev && sor.bezart)
    }

    /// A név melletti jelző közepe: a fejléc sorának jobb szélső sötét képpontjai.
    fn jelzo(&self, nev: &str) -> Result<(f32, f32), String> {
        let teteje = self.sor_kozepe("collection", nev)?.1 - 11.0;
        let kep = self.kep();
        let elso = teteje.round() as u32 + 6;
        let jobb = (15..230_u16)
            .rev()
            .find(|x| (elso..elso + 7).any(|y| kep.get_pixel(u32::from(*x), y).0[0] < 0x80))
            .ok_or_else(|| format!("nincs jelző a fejlécen: {nev}"))?;
        Ok((f32::from(jobb) - 2.5, teteje + 9.5))
    }

    fn jelzore_kattint(&mut self, nev: &str) -> Eredmeny904 {
        let pont = self.jelzo(nev)?;
        self.kattint(pont, PointerEventButton::Left);
        Ok(())
    }

    /// Két kattintás kirajzolás nélkül: a lassú próbagépen a rajzolás túllépné a dupla kattintás
    /// idejét. A kettő között a kezelő lép egyet, ahogy a programban: a sorok újraépülnek.
    fn dupla_kattint(&mut self, (x, y): (f32, f32)) {
        let position = LogicalPosition::new(x, y);
        let button = PointerEventButton::Left;
        let ablak = self.app.window();
        ablak.dispatch_event(WindowEvent::PointerMoved { position });
        for _ in 0..2 {
            ablak.dispatch_event(WindowEvent::PointerPressed { position, button });
            ablak.dispatch_event(WindowEvent::PointerReleased { position, button });
            self.kezelo.utem(&self.app);
        }
        self.rajzol();
    }

    /// A bezárás kérdésének pontja a párbeszéd sarkához képest.
    fn bezaras_pontja(&self, (dx, dy): (f32, f32)) -> (f32, f32) {
        let (x, y) = self.parbeszed_sarka(332.0, 225.0);
        (x + dx, y + dy)
    }

    fn kep(&self) -> RgbImage {
        let puffer = rajz(&self.ablak);
        RgbImage::from_fn(1000, 680, |x, y| {
            let p = puffer[y as usize * 1000 + x as usize];
            Rgb([p.r, p.g, p.b])
        })
    }

    /// A beállításfájl írásának bevárása (a háttérszál ír).
    fn mentes_bevarasa(&self) {
        if let Some(iro) = &self.kezelo.oldalsav_kezelo.borrow().iro {
            iro.kivar();
        }
    }
}

const IGEN: (f32, f32) = (184.0, 124.0);
const NEM: (f32, f32) = (237.0, 124.0);
const JELOLO: (f32, f32) = (19.0, 83.0);
const ZARAS_IGEN: (f32, f32) = (135.0, 204.0);
const ZARAS_NEM: (f32, f32) = (237.0, 204.0);
const ZARAS_JELOLO: (f32, f32) = (19.0, 163.0);

/// Két mappa egy-egy valódi képpel; az `ini` mappánként a `.picasa.ini` tartalma.
fn keptar(nev: &str, ini: [Option<&str>; 2]) -> Result<TesztGyorstar, String> {
    let gyoker = TesztGyorstar::uj(nev)?;
    for (mappa, tartalom, szin) in [
        ("2025-tel", ini[0], [120_u8, 160, 210]),
        ("2026-nyar", ini[1], [200, 150, 80]),
    ] {
        let ut = gyoker.0.join(mappa);
        std::fs::create_dir_all(&ut).map_err(|h| h.to_string())?;
        RgbImage::from_fn(320, 240, |x, y| {
            Rgb([
                szin[0],
                szin[1].saturating_add((y / 4) as u8),
                (x / 2) as u8,
            ])
        })
        .save(ut.join("kep.jpg"))
        .map_err(|h| h.to_string())?;
        if let Some(tartalom) = tartalom {
            std::fs::write(ut.join(".picasa.ini"), tartalom).map_err(|h| h.to_string())?;
        }
    }
    crate::athelyezes::tesztek::datumozas_utvonal_szerint(&gyoker.0)?;
    Ok(gyoker)
}

fn ini(gyoker: &Path, mappa: &str) -> String {
    std::fs::read_to_string(gyoker.join(mappa).join(".picasa.ini")).unwrap_or_default()
}

fn kepfajlok(gyoker: &Path) -> Result<Vec<Vec<u8>>, String> {
    ["2025-tel", "2026-nyar"]
        .iter()
        .map(|mappa| std::fs::read(gyoker.join(mappa).join("kep.jpg")).map_err(|h| h.to_string()))
        .collect()
}

/// Az újraindítás külön szálon fut: a Slint platformja szálanként egyszer állítható be.
fn uj_munkamenetben(
    gyoker: PathBuf,
    gyorstar: PathBuf,
    proba: impl FnOnce(Proba) -> Eredmeny904 + Send + 'static,
) -> Eredmeny904 {
    std::thread::Builder::new()
        .stack_size(8 * 1024 * 1024)
        .spawn(move || proba(Proba::indit(&gyoker, &gyorstar)?))
        .map_err(|h| h.to_string())?
        .join()
        .map_err(|_| "az újraindított munkamenet elszállt".to_string())?
}

#[test]
fn gyujtemeny_904_letrehozas_athelyezes_atnevezes_torles_es_ujrainditas() -> Eredmeny904 {
    // a többi sor byte-ra megmarad
    let gyoker = keptar("904-kattintas", [Some("[Picasa]\r\nP2name=Tél\r\n"), None])?;
    let gyorstar = TesztGyorstar::uj("904-kattintas-adat")?;
    let kepek = kepfajlok(&gyoker.0)?;
    let mut proba = Proba::indit(&gyoker.0, &gyorstar.0)?;

    // létrehozás a mappa menüjéből, az OK gombbal
    proba.uj_gyujtemeny("2025-tel")?;
    // üres névnél az OK nem él
    proba.gepel("  ");
    proba.kattint(proba.nevkero_gomb(true), PointerEventButton::Left);
    assert_eq!(proba.parbeszed(), GyujtemenyParbeszedFajta::Uj);
    proba.mindent_kijelol();
    proba.gepel("Utazás");
    proba.kattint(proba.nevkero_gomb(true), PointerEventButton::Left);
    assert_eq!(proba.parbeszed(), GyujtemenyParbeszedFajta::Nincs);
    proba.var("a mappa az új gyűjteményben", |p| {
        p.sorok().contains(&"#Utazás (1)".to_owned())
    })?;
    // a mappa a Mappák alatt marad, a saját gyűjtemény utána áll, ahogy a PicasaPy-ban
    assert_eq!(proba.lista(), ["2025-tel", "2026-nyar"]);
    assert_eq!(proba.gyujtemenyek(), ["#Utazás (1)", "  2025-tel"]);
    let tel = ini(&gyoker.0, "2025-tel");
    assert!(tel.contains("P2category=Utazás"), "{tel:?}");
    assert!(tel.contains("P2name=Tél\r\n"), "{tel:?}");

    // áthelyezés a saját gyűjtemény tételével
    proba.menubol(
        "folder",
        "2026-nyar",
        &["Áthelyezés gyűjteménybe", "Utazás"],
    )?;
    proba.var("két mappa a gyűjteményben", |p| {
        p.sorok().contains(&"#Utazás (2)".to_owned())
    })?;
    assert_eq!(
        proba.gyujtemenyek(),
        ["#Utazás (2)", "  2025-tel", "  2026-nyar"]
    );
    assert!(ini(&gyoker.0, "2026-nyar").contains("P2category=Utazás"));

    // foglalt név: a párbeszéd nyitva marad a hibával, az Esc bezárja
    proba.uj_gyujtemeny("2026-nyar")?;
    proba.gepel("utazás");
    proba.billentyu(Key::Return.into());
    assert_eq!(proba.parbeszed(), GyujtemenyParbeszedFajta::Uj);
    assert_eq!(proba.hiba(), "Már van „utazás” nevű gyűjteményed.");
    proba.billentyu(Key::Escape.into());
    assert_eq!(proba.parbeszed(), GyujtemenyParbeszedFajta::Nincs);

    // átnevezés a fejléc menüjéből, az Enterrel
    proba.menubol("collection", "Utazás", &["Gyűjtemény átnevezése..."])?;
    assert_eq!(proba.parbeszed(), GyujtemenyParbeszedFajta::Atnevezes);
    proba.gepel("ok");
    let allapot = proba.app.global::<GyujtemenyAllapot>();
    assert_eq!(allapot.get_nev(), "Utazások", "a kurzor a név végén áll");
    proba.billentyu(Key::Return.into());
    proba.var("az átnevezett gyűjtemény", |p| {
        p.sorok().contains(&"#Utazások (2)".to_owned())
    })?;
    assert!(!proba.sorok().iter().any(|sor| sor == "#Utazás (0)"));
    for mappa in ["2025-tel", "2026-nyar"] {
        assert!(ini(&gyoker.0, mappa).contains("P2category=Utazások"));
    }

    // a becsukás a fejlécre kattintva, és újraindítás után is megmarad
    let fejlec = proba.sor_kozepe("collection", "Utazások")?;
    proba.kattint(fejlec, PointerEventButton::Left);
    assert_eq!(proba.gyujtemenyek(), ["#Utazások (2)"]);
    assert_eq!(proba.lista(), ["2025-tel", "2026-nyar"]);
    proba.mentes_bevarasa();
    drop(proba);

    let (kepek_gyoker, adat) = (gyoker.0.clone(), gyorstar.0.clone());
    uj_munkamenetben(kepek_gyoker.clone(), adat, move |mut proba| {
        proba.var("a becsukott gyűjtemény", |p| {
            p.gyujtemenyek() == ["#Utazások (2)"]
        })?;
        let fejlec = proba.sor_kozepe("collection", "Utazások")?;
        proba.kattint(fejlec, PointerEventButton::Left);
        assert_eq!(
            proba.gyujtemenyek(),
            ["#Utazások (2)", "  2025-tel", "  2026-nyar"]
        );

        // a törlés kérdése: a Nem nem töröl, az Igen a Mappákba tesz
        proba.menubol("collection", "Utazások", &["Gyűjtemény eltávolítása"])?;
        assert_eq!(proba.parbeszed(), GyujtemenyParbeszedFajta::Torles);
        proba.kattint(proba.torles_pontja(NEM.0, NEM.1), PointerEventButton::Left);
        assert_eq!(proba.parbeszed(), GyujtemenyParbeszedFajta::Nincs);
        assert!(ini(&kepek_gyoker, "2025-tel").contains("P2category=Utazások"));

        proba.menubol("collection", "Utazások", &["Gyűjtemény eltávolítása"])?;
        proba.kattint(
            proba.torles_pontja(IGEN.0, IGEN.1),
            PointerEventButton::Left,
        );
        proba.var("a gyűjtemény eltűnése", |p| {
            p.rendezve() == ["2025-tel", "2026-nyar"]
        })?;
        for mappa in ["2025-tel", "2026-nyar"] {
            assert!(ini(&kepek_gyoker, mappa).contains("P2category=Folders on Disk"));
        }
        assert!(ini(&kepek_gyoker, "2025-tel").contains("P2name=Tél\r\n"));
        assert_eq!(kepfajlok(&kepek_gyoker)?, kepek, "a képfájlok érintetlenek");
        Ok(())
    })
}

#[test]
fn gyujtemeny_904_a_torles_kerdese_elhallgattathato() -> Eredmeny904 {
    // a PicasaPy, illetve a Picasa által írt besorolás induláskor beolvasódik
    let gyoker = keptar(
        "904-elhallgat",
        [
            Some("[Picasa]\r\nP2category=Egy\r\n"),
            Some("[Picasa]\r\ncategory=Kettő\r\n"),
        ],
    )?;
    let gyorstar = TesztGyorstar::uj("904-elhallgat-adat")?;
    let mut proba = Proba::indit(&gyoker.0, &gyorstar.0)?;
    proba.var("a két gyűjtemény", |p| {
        p.gyujtemenyek() == ["#Egy (1)", "  2025-tel", "#Kettő (1)", "  2026-nyar"]
    })?;

    proba.menubol("collection", "Egy", &["Gyűjtemény eltávolítása"])?;
    proba.kattint(
        proba.torles_pontja(JELOLO.0, JELOLO.1),
        PointerEventButton::Left,
    );
    proba.kattint(
        proba.torles_pontja(IGEN.0, IGEN.1),
        PointerEventButton::Left,
    );
    proba.var("az első gyűjtemény törlése", |p| {
        !p.sorok().iter().any(|sor| sor.starts_with("#Egy"))
    })?;

    proba.menubol("collection", "Kettő", &["Gyűjtemény eltávolítása"])?;
    assert_eq!(proba.parbeszed(), GyujtemenyParbeszedFajta::Nincs);
    proba.var("a második törlés kérdés nélkül", |p| {
        p.rendezve() == ["2025-tel", "2026-nyar"]
    })?;
    proba.mentes_bevarasa();
    let beallitas = crate::beallitas_tar::beolvas(&gyorstar.0);
    assert_eq!(
        beallitas.opciok.gyujtemenyek.elhallgatva,
        [crate::beallitas_tar::gyujtemenyek::KULCS_GYUJTEMENY_TORLES]
    );
    Ok(())
}

#[test]
fn gyujtemeny_904_irhatatlan_mappa_besorolasa_nem_latszik() -> Eredmeny904 {
    let gyoker = keptar("904-irhatatlan", [None, None])?;
    let gyorstar = TesztGyorstar::uj("904-irhatatlan-adat")?;
    let mut proba = Proba::indit(&gyoker.0, &gyorstar.0)?;
    // a `.picasa.ini` helyén mappa áll: a besorolás nem írható le
    std::fs::create_dir(gyoker.0.join("2026-nyar").join(".picasa.ini"))
        .map_err(|h| h.to_string())?;

    proba.uj_gyujtemeny("2026-nyar")?;
    proba.gepel("Utazás");
    proba.billentyu(Key::Return.into());
    proba.var("a hibaüzenet", |p| {
        !p.app.global::<HibasavAllapot>().get_szoveg().is_empty()
    })?;
    assert_eq!(proba.rendezve(), ["#Utazás (0)", "2025-tel", "2026-nyar"]);

    // az üres gyűjtemény törlése nem ír mappát
    proba.menubol("collection", "Utazás", &["Gyűjtemény eltávolítása"])?;
    proba.kattint(
        proba.torles_pontja(IGEN.0, IGEN.1),
        PointerEventButton::Left,
    );
    assert_eq!(proba.rendezve(), ["2025-tel", "2026-nyar"]);
    Ok(())
}

#[test]
fn gyujtemeny_904_a_bezaras_elrejti_a_kepeket_es_ujrainditas_utan_is_ervenyes() -> Eredmeny904 {
    let gyoker = keptar(
        "904-bezaras",
        [
            Some("[Picasa]\r\nP2category=Egy\r\n"),
            Some("[Picasa]\r\nP2category=Kettő\r\n"),
        ],
    )?;
    let gyorstar = TesztGyorstar::uj("904-bezaras-adat")?;
    let mut proba = Proba::indit(&gyoker.0, &gyorstar.0)?;
    proba.var("a két kép a rácsban", |p| p.lathato() == 2)?;

    // a jelzőn a jobb kattintás is a fejléc menüje, nem zár be
    let jelzo = proba.jelzo("Egy")?;
    proba.menusorok.borrow_mut().clear();
    proba.kattint(jelzo, PointerEventButton::Right);
    proba.menusor("Gyűjtemény eltávolítása")?;
    proba.billentyu(Key::Escape.into());
    assert!(!proba.bezart("Egy"));

    // marad nyitott gyűjtemény: kérdés nélkül zár be, a mappák a listában maradnak
    proba.jelzore_kattint("Egy")?;
    assert_eq!(proba.parbeszed(), GyujtemenyParbeszedFajta::Nincs);
    assert!(proba.bezart("Egy"));
    proba.var("az első gyűjtemény képe eltűnik", |p| p.lathato() == 1)?;
    // a mappa a Mappák alatt marad, a bezárt gyűjtemény alatt nincs sora
    assert_eq!(proba.lista(), ["2025-tel", "2026-nyar"]);
    assert_eq!(
        proba.gyujtemenyek(),
        ["#Egy (1)", "#Kettő (1)", "  2026-nyar"]
    );

    // az utolsó előtt kérdés: a Nem nem zár be, az Igen igen
    proba.jelzore_kattint("Kettő")?;
    assert_eq!(proba.parbeszed(), GyujtemenyParbeszedFajta::Bezaras);
    proba.kattint(proba.bezaras_pontja(ZARAS_NEM), PointerEventButton::Left);
    assert_eq!(proba.parbeszed(), GyujtemenyParbeszedFajta::Nincs);
    assert!(!proba.bezart("Kettő"));
    proba.jelzore_kattint("Kettő")?;
    proba.kattint(proba.bezaras_pontja(ZARAS_IGEN), PointerEventButton::Left);
    proba.var("egy kép sem látszik", |p| p.lathato() == 0)?;
    proba.mentes_bevarasa();
    drop(proba);

    uj_munkamenetben(gyoker.0.clone(), gyorstar.0.clone(), move |mut proba| {
        proba.var("a bezárt állapot megmarad", |p| {
            p.bezart("Egy") && p.bezart("Kettő") && p.lathato() == 0
        })?;
        // a bezárt gyűjtemény a nevére duplán kattintva nyílik
        let (_, y) = proba.sor_kozepe("collection", "Kettő")?;
        proba.dupla_kattint((30.0, y));
        proba.var("a második újra látszik", |p| p.lathato() == 1)?;
        assert!(!proba.bezart("Kettő"));
        // a jelző is nyit
        proba.jelzore_kattint("Egy")?;
        proba.var("mindkét kép látszik", |p| p.lathato() == 2)?;

        // az elhallgatott kérdés többé nem jön elő
        proba.jelzore_kattint("Egy")?;
        proba.jelzore_kattint("Kettő")?;
        assert_eq!(proba.parbeszed(), GyujtemenyParbeszedFajta::Bezaras);
        proba.kattint(proba.bezaras_pontja(ZARAS_JELOLO), PointerEventButton::Left);
        proba.kattint(proba.bezaras_pontja(ZARAS_IGEN), PointerEventButton::Left);
        proba.jelzore_kattint("Kettő")?;
        proba.jelzore_kattint("Kettő")?;
        assert_eq!(proba.parbeszed(), GyujtemenyParbeszedFajta::Nincs);
        proba.var("kérdés nélkül bezárva", |p| p.lathato() == 0)?;
        Ok(())
    })
}

#[test]
fn gyujtemeny_904_kepe_egyezik_a_picasapy_kepevel() -> Eredmeny904 {
    let gyoker = keptar("904-kep", [Some("[Picasa]\r\nP2category=Utazás\r\n"), None])?;
    let gyorstar = TesztGyorstar::uj("904-kep-adat")?;
    let kimenet = TesztGyorstar::uj("904-kep-kimenet")?;
    let mut proba = Proba::indit(&gyoker.0, &gyorstar.0)?;
    // a másik mappa legyen az aktív (kijelölt sor), a mutató pedig kerüljön a rácsra
    let masik = proba.sor_kozepe("folder", "2026-nyar")?;
    proba.kattint(masik, PointerEventButton::Left);
    let position = LogicalPosition::new(600.0, 600.0);
    proba
        .app
        .window()
        .dispatch_event(WindowEvent::PointerMoved { position });
    proba.rajzol();

    let teteje = |p: &Proba, fajta: &str, nev: &str| -> Result<u32, String> {
        Ok((p.sor_kozepe(fajta, nev)?.1 - 11.0).round() as u32)
    };
    let kep = proba.kep();
    let mut bukott = Vec::new();
    let fejlec = teteje(&proba, "collection", "Utazás")?;
    let mappasor = proba.sor_teteje(proba.tag_sora("2025-tel")?).round() as u32;
    for (allapot, fajl, y) in [
        (
            "gyujtemeny-fejlec",
            "picasapy-gyujtemeny-fejlec.png",
            fejlec,
        ),
        (
            "gyujtemeny-mappasor",
            "picasapy-gyujtemeny-mappasor.png",
            mappasor,
        ),
    ] {
        bukott.extend(szakaszok::hasonlit(&kep, allapot, fajl, (0, y, 240, 22), &kimenet.0).err());
    }

    proba.jelzore_kattint("Utazás")?;
    let kep = proba.kep();
    bukott.extend(
        szakaszok::hasonlit(
            &kep,
            "gyujtemeny-fejlec-zart",
            "picasapy-gyujtemeny-fejlec-zart.png",
            (0, fejlec, 240, 22),
            &kimenet.0,
        )
        .err(),
    );
    proba.jelzore_kattint("Utazás")?;

    proba.uj_gyujtemeny("2026-nyar")?;
    let kep = proba.kep();
    bukott.extend(
        szakaszok::hasonlit(
            &kep,
            "uj-gyujtemeny",
            "picasapy-uj-gyujtemeny.png",
            (364, 276, 272, 128),
            &kimenet.0,
        )
        .err(),
    );
    proba.gepel("Utazás");
    proba.billentyu(Key::Return.into());
    let kep = proba.kep();
    bukott.extend(
        szakaszok::hasonlit(
            &kep,
            "foglalt-nev",
            "picasapy-foglalt-nev.png",
            (364, 264, 272, 151),
            &kimenet.0,
        )
        .err(),
    );
    proba.billentyu(Key::Escape.into());

    proba.menubol("collection", "Utazás", &["Gyűjtemény eltávolítása"])?;
    let kep = proba.kep();
    bukott.extend(
        szakaszok::hasonlit(
            &kep,
            "gyujtemeny-torles",
            "picasapy-gyujtemeny-torles.png",
            (334, 267, 332, 145),
            &kimenet.0,
        )
        .err(),
    );
    proba.billentyu(Key::Escape.into());

    proba.menubol(
        "folder",
        "2026-nyar",
        &["Áthelyezés gyűjteménybe", "Utazás"],
    )?;
    proba.var("mindkét mappa a gyűjteményben", |p| {
        p.sorok().contains(&"#Utazás (2)".to_owned())
    })?;
    proba.jelzore_kattint("Utazás")?;
    let kep = proba.kep();
    bukott.extend(
        szakaszok::hasonlit(
            &kep,
            "gyujtemeny-bezaras",
            "picasapy-gyujtemeny-bezaras.png",
            (334, 227, 332, 225),
            &kimenet.0,
        )
        .err(),
    );
    proba.kattint(proba.bezaras_pontja(ZARAS_IGEN), PointerEventButton::Left);
    proba.var("a rács kiürül", |p| p.lathato() == 0)?;
    match bukott.is_empty() {
        true => Ok(()),
        false => Err(bukott.join("\n")),
    }
}

#[path = "gyujtemeny_szakaszok_904_tesztek.rs"]
mod szakaszok;

#[path = "gyujtemeny_kovetes_904_tesztek.rs"]
mod kovetes;

#[path = "gyujtemeny_maradek_904_tesztek.rs"]
mod maradek;

#[path = "gyujtemeny_meres_904_tesztek.rs"]
mod meres;

#[path = "gyujtemeny_zaro_904_tesztek.rs"]
mod zaro;
