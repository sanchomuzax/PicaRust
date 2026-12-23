//! A Mappakezelő valódi Slint-eseményei és mentése (#360).

use std::cell::RefCell;
use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};
use std::rc::Rc;
use std::sync::{mpsc, Arc};
use std::thread;
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use slint::platform::software_renderer::MinimalSoftwareWindow;
use slint::platform::{Key, PointerEventButton, WindowEvent};
use slint::{ComponentHandle, Model, PhysicalSize, Rgb8Pixel, SharedString};

use crate::feladat::Sorban;
use crate::mappakezelo_felulet::{Kezelo as MappakezeloKezelo, Valtozas};
use crate::munkasok::{Foto, Mappa, Munka};
use crate::{AppWindow, MappaElem, MenuAllapot};

#[path = "mappakezelo_kepernyokep_tesztek.rs"]
mod kepernyokep_meres;
#[path = "mappakezelo_ugras_tesztek.rs"]
mod ugras;
#[path = "mappakezelo_viselkedes_tesztek.rs"]
mod viselkedes;

#[path = "mappakezelo_ablak_662_tesztek.rs"]
mod ablak_662;
#[path = "mappakezelo_figyelt_662_tesztek.rs"]
mod figyelt_662;
#[path = "mappakezelo_kizaras_tesztek.rs"]
mod kizaras;
#[cfg(unix)]
#[path = "mappakezelo_felulet_488_tesztek.rs"]
mod regresszio_488;

const SZELESSEG: usize = 1000;
// csak határidő a háttérszálas lépésekre: a sikeres próba nem vár ennyit. A kizárás utáni
// frissítésre a próbák a háttérszál befejezéséig várnak, nem erre a határra (#535)
const VARAKOZAS: Duration = Duration::from_secs(15);

#[derive(Clone, Copy)]
struct Rajzolt {
    panel: i32,
    sor: i32,
    x: f32,
    y: f32,
    szelesseg: f32,
    magassag: f32,
}

struct Proba {
    ablak: Rc<MinimalSoftwareWindow>,
    app: AppWindow,
    rajzoltak: Rc<RefCell<Vec<Rajzolt>>>,
    mappakezelo: Rc<RefCell<MappakezeloKezelo>>,
    racs: crate::felulet::Kezelo,
    gyoker: PathBuf,
    kulso: PathBuf,
    adatmappa: PathBuf,
    kizarando: PathBuf,
    megse_mappa: PathBuf,
    magassag: u32,
    _arc_be: mpsc::Receiver<Foto>,
    ideiglenes: PathBuf,
}

impl Proba {
    fn uj(magassag: u32) -> Result<Self, String> {
        Self::uj_belso(magassag, false, true, false)
    }

    fn uj_kulso_faval() -> Result<Self, String> {
        Self::uj_belso(680, true, true, false)
    }

    fn uj_indexelt() -> Result<Self, String> {
        Self::uj_belso(680, false, false, false)
    }

    fn uj_indexelt_kulso_faval() -> Result<Self, String> {
        Self::uj_belso(680, true, false, false)
    }

    #[cfg(unix)]
    fn uj_indexelt_symlinkes_gyokerrel() -> Result<Self, String> {
        Self::uj_belso(680, false, false, true)
    }

    fn uj_belso(
        magassag: u32,
        kulso_fa: bool,
        probamodell: bool,
        symlinkes_gyoker: bool,
    ) -> Result<Self, String> {
        Self::uj_belso_beallitassal(magassag, kulso_fa, probamodell, symlinkes_gyoker, false)
    }

    #[cfg(unix)]
    fn uj_regi_szimlinkes_kizarassal() -> Result<Self, String> {
        Self::uj_belso_beallitassal(680, false, false, false, true)
    }

    fn uj_belso_beallitassal(
        magassag: u32,
        kulso_fa: bool,
        probamodell: bool,
        symlinkes_gyoker: bool,
        indulasi_szimlinkes_kizaras: bool,
    ) -> Result<Self, String> {
        let ido = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map_err(|hiba| hiba.to_string())?
            .as_nanos();
        let ideiglenes = Path::new(env!("CARGO_MANIFEST_DIR"))
            .ancestors()
            .nth(2)
            .ok_or("nem található a munkafa gyökere")?
            .join(".tmp")
            .join(format!("pr-360-felulet-{}-{ido}", std::process::id()));
        let konyvtar = ideiglenes.join("keptar");
        let adatmappa = ideiglenes.join("alkalmazas-adatok");
        let kizarando = konyvtar.join("kizarando");
        let megse_mappa = konyvtar.join("megse-mappa");
        let kulso = ideiglenes.join("kulso-keptar");
        fs::create_dir_all(&kizarando).map_err(|hiba| hiba.to_string())?;
        fs::create_dir_all(&megse_mappa).map_err(|hiba| hiba.to_string())?;
        fs::create_dir_all(&adatmappa).map_err(|hiba| hiba.to_string())?;
        fs::create_dir_all(&kulso).map_err(|hiba| hiba.to_string())?;
        if !probamodell {
            // a kizárandó mappa alatt alfa is van: a kizárás a teljes ágat érinti
            let alfa = kizarando.join("alfa");
            fs::create_dir_all(&alfa).map_err(|hiba| hiba.to_string())?;
            for (mappa, kep) in [
                (&kizarando, "kizarando-egyedi.jpg"),
                (&alfa, "kizarando-alfa.jpg"),
                (&megse_mappa, "marado-egyedi.jpg"),
            ] {
                fs::write(mappa.join(kep), b"kep").map_err(|hiba| hiba.to_string())?;
            }
        }
        if indulasi_szimlinkes_kizaras {
            fs::write(konyvtar.join("gyokeri-kep.jpg"), b"kep").map_err(|hiba| hiba.to_string())?;
        }
        let fizikai_gyoker = crate::munkasok::figyelt_gyokerek::feloldott_utvonal(&konyvtar);
        #[cfg(unix)]
        let gyoker = if symlinkes_gyoker {
            let link = ideiglenes.join("keptar-link");
            std::os::unix::fs::symlink(&fizikai_gyoker, &link).map_err(|hiba| hiba.to_string())?;
            link
        } else {
            fizikai_gyoker
        };
        #[cfg(not(unix))]
        let gyoker = {
            let _ = symlinkes_gyoker;
            fizikai_gyoker
        };
        let kizarando = crate::munkasok::figyelt_gyokerek::feloldott_utvonal(&kizarando);
        let megse_mappa = crate::munkasok::figyelt_gyokerek::feloldott_utvonal(&megse_mappa);
        let kulso = crate::munkasok::figyelt_gyokerek::feloldott_utvonal(&kulso);
        let figyelt =
            pr_scan::watched::write_watched_folders(&[gyoker.to_string_lossy().into_owned()]);
        fs::write(adatmappa.join("watchedfolders.txt"), figyelt)
            .map_err(|hiba| hiba.to_string())?;
        #[cfg(unix)]
        if indulasi_szimlinkes_kizaras {
            let link = ideiglenes.join("regi-kizaras-link");
            std::os::unix::fs::symlink(&kizarando, &link).map_err(|hiba| hiba.to_string())?;
            let kizaras = link.to_string_lossy().into_owned();
            fs::write(
                adatmappa.join("scanlist.txt"),
                pr_scan::scanlist::write_scan_list(&[], std::slice::from_ref(&kizaras), &[]),
            )
            .map_err(|hiba| hiba.to_string())?;
        }

        let (ablak, app) = crate::ures_allapot::tesztek::probaablak()?;
        ablak.set_size(PhysicalSize::new(SZELESSEG as u32, magassag));

        let (eredmeny_ki, eredmeny_be) = mpsc::channel();
        let (arc_ki, arc_be) = mpsc::channel();
        let mut racs = if indulasi_szimlinkes_kizaras {
            let gyorstar = adatmappa.clone();
            let indulo_gyoker = gyoker.clone();
            let indulo = thread::spawn(move || {
                crate::munkasok::figyelt_gyokerek::indulo_beallitas(&gyorstar, &indulo_gyoker)
            })
            .join()
            .map_err(|_| "az induló beállítás próbája pánikolt".to_owned())?;
            crate::felulet::Kezelo::teszt_uj_indulo_beallitassal(
                &app,
                gyoker.clone(),
                adatmappa.clone(),
                indulo,
            )
        } else if probamodell {
            crate::felulet::Kezelo::uj_kepernyokephez(
                &app,
                gyoker.clone(),
                Arc::new(Sorban::<Munka>::uj()),
                eredmeny_ki,
                eredmeny_be,
                arc_ki,
                "none",
            )
        } else {
            crate::felulet::Kezelo::teszt_uj(
                &app,
                gyoker.clone(),
                adatmappa.clone(),
                Default::default(),
                vec![gyoker.to_string_lossy().into_owned()],
            )
        };
        if probamodell {
            let mappak = [&gyoker, &kizarando, &megse_mappa]
                .into_iter()
                .map(|ut| Mappa {
                    ut: ut.to_path_buf(),
                    nev: ut
                        .file_name()
                        .map(|nev| nev.to_string_lossy().into_owned())
                        .unwrap_or_default(),
                    fotok: vec![Foto {
                        ut: ut.join("pelda.jpg"),
                        meret: 0,
                        mtime_ns: 0,
                    }],
                })
                .collect();
            racs.mappakezelo_valtozas(&app, Valtozas::BeolvasottMappak(mappak));
        }

        crate::menusor_felulet::bekot(&app);
        let fa_gyoker = if kulso_fa {
            kulso.clone()
        } else {
            gyoker.clone()
        };
        let mappakezelo = MappakezeloKezelo::bekot_tesztgyokerekkel(
            &app,
            gyoker.clone(),
            adatmappa.clone(),
            vec![fa_gyoker],
        );
        let rajzoltak = Rc::new(RefCell::new(Vec::new()));
        let naplo = Rc::clone(&rajzoltak);
        app.global::<MenuAllapot>().on_megjelent(
            move |panel, sor, _felirat, _billentyu, x, y, szelesseg, magassag| {
                naplo.borrow_mut().push(Rajzolt {
                    panel,
                    sor,
                    x,
                    y,
                    szelesseg,
                    magassag,
                });
            },
        );
        app.global::<MenuAllapot>().set_jelentsen(true);

        Ok(Self {
            ablak,
            app,
            rajzoltak,
            mappakezelo,
            racs,
            gyoker,
            kulso,
            adatmappa,
            kizarando,
            megse_mappa,
            magassag,
            _arc_be: arc_be,
            ideiglenes,
        })
    }

    fn rajz(&self) -> Vec<Rgb8Pixel> {
        slint::platform::update_timers_and_animations();
        let mut puffer = vec![Rgb8Pixel::default(); SZELESSEG * self.magassag as usize];
        self.ablak.request_redraw();
        self.ablak.draw_if_needed(|rajzolo| {
            rajzolo.render(&mut puffer, SZELESSEG);
        });
        puffer
    }

    fn pixel(&self, x: usize, y: usize) -> Rgb8Pixel {
        self.rajz()[y * SZELESSEG + x]
    }

    fn utem(&mut self) {
        let valtozasok = self.mappakezelo.borrow_mut().utem(&self.app);
        for valtozas in valtozasok {
            self.racs.mappakezelo_valtozas(&self.app, valtozas);
        }
        self.racs.utem(&self.app);
        let _ = self.rajz();
    }

    #[cfg(unix)]
    fn indulo_beolvasas(&mut self) -> Result<(), String> {
        self.racs.inditsd_a_keresot(&self.app, &self.adatmappa);
        crate::munkasok::indit_indulo_beolvasas_nezetre(
            self.gyoker.clone(),
            self.adatmappa.clone(),
            self.adatmappa.join("arcok.tsv"),
            self.racs.eredmeny_kuldo().clone(),
        );
        self.racs
            .varj_indulora(&self.app, Duration::from_secs(20))?;
        self.racs.utem(&self.app);
        Ok(())
    }

    fn varj<F>(&mut self, uzenet: &str, kesz: F) -> Result<(), String>
    where
        F: Fn(&Self) -> bool,
    {
        let hatarido = Instant::now() + VARAKOZAS;
        while Instant::now() < hatarido {
            self.utem();
            if kesz(self) {
                return Ok(());
            }
            thread::sleep(Duration::from_millis(5));
        }
        Err(format!("időtúllépés: {uzenet}"))
    }

    fn kattint(&self, x: f32, y: f32) {
        let hely = slint::LogicalPosition::new(x, y);
        let ablak = self.app.window();
        ablak.dispatch_event(WindowEvent::PointerMoved { position: hely });
        ablak.dispatch_event(WindowEvent::PointerPressed {
            position: hely,
            button: PointerEventButton::Left,
        });
        ablak.dispatch_event(WindowEvent::PointerReleased {
            position: hely,
            button: PointerEventButton::Left,
        });
        let _ = self.rajz();
    }

    fn kattingomb(&self, x: f32, y: f32) {
        self.kattint(x, y);
    }

    fn billentyu(&self, betu: char) {
        let ablak = self.app.window();
        let modosito: SharedString = Key::Alt.into();
        let szoveg: SharedString = betu.to_string().into();
        ablak.dispatch_event(WindowEvent::KeyPressed {
            text: modosito.clone(),
        });
        ablak.dispatch_event(WindowEvent::KeyPressed {
            text: szoveg.clone(),
        });
        ablak.dispatch_event(WindowEvent::KeyReleased { text: szoveg });
        ablak.dispatch_event(WindowEvent::KeyReleased { text: modosito });
        let _ = self.rajz();
    }

    fn plain_billentyu(&self, betu: char) {
        let ablak = self.app.window();
        let szoveg: SharedString = betu.to_string().into();
        ablak.dispatch_event(WindowEvent::KeyPressed {
            text: szoveg.clone(),
        });
        ablak.dispatch_event(WindowEvent::KeyReleased { text: szoveg });
        let _ = self.rajz();
    }

    fn menubol_megnyit(&mut self, menu_index: usize, azonosito: &str) -> Result<(), String> {
        let eszkozok = self
            .app
            .global::<MenuAllapot>()
            .get_cimek()
            .row_data(menu_index)
            .ok_or("hiányzik a menücím")?;
        self.varj("az Eszközök menücím kirajzolására", |proba| {
            proba
                .rajzoltak
                .borrow()
                .iter()
                .any(|sor| sor.panel == -1 && sor.sor == menu_index as i32)
        })?;
        let cim = self
            .rajzoltak
            .borrow()
            .iter()
            .find(|sor| sor.panel == -1 && sor.sor == menu_index as i32)
            .copied()
            .ok_or("a menücím nem rajzolódott ki")?;
        self.kattint(cim.x + cim.szelesseg / 2.0, cim.y + cim.magassag / 2.0);
        if self.app.global::<MenuAllapot>().get_nyitott() != menu_index as i32 {
            return Err("a menü nem nyílt meg egérrel".to_owned());
        }
        let panel = eszkozok.panel;
        let sor = self
            .app
            .global::<MenuAllapot>()
            .get_panelek()
            .row_data(panel as usize)
            .and_then(|panel| {
                (0..panel.tetelek.row_count()).find(|index| {
                    panel
                        .tetelek
                        .row_data(*index)
                        .is_some_and(|tetel| tetel.azonosito == azonosito)
                })
            })
            .ok_or("hiányzik a kért menüpont")?;
        self.varj("a Mappakezelő menüpont kirajzolására", |proba| {
            proba
                .rajzoltak
                .borrow()
                .iter()
                .any(|rajzolt| rajzolt.panel == panel && rajzolt.sor == sor as i32)
        })?;
        let tetel = self
            .rajzoltak
            .borrow()
            .iter()
            .find(|rajzolt| rajzolt.panel == panel && rajzolt.sor == sor as i32)
            .copied()
            .ok_or("a kért menüpont nem rajzolódott ki")?;
        self.kattint(tetel.x + 12.0, tetel.y + tetel.magassag / 2.0);
        self.varj("a Mappakezelő menüből nyitására", |proba| {
            proba.app.get_mappakezelo_nyitva()
        })?;
        let panel_szel = (SZELESSEG as u32 - 24).min(550) as usize;
        let x = (SZELESSEG + panel_szel) / 2 + 20;
        let y = self.magassag as usize / 2;
        let pixel = self.pixel(x, y);
        if pixel.r >= 240 || pixel.g >= 240 || pixel.b >= 240 {
            return Err(format!(
                "a Mappakezelő háttere nem sötétült el a párbeszéd mellett: {pixel:?}"
            ));
        }
        Ok(())
    }

    fn billentyuvel_megnyit(&mut self) -> Result<(), String> {
        self.billentyu('e');
        if self.app.global::<MenuAllapot>().get_nyitott() != 6 {
            return Err("az Alt+E nem nyitotta meg az Eszközök menüt".to_owned());
        }
        self.plain_billentyu('m');
        self.varj("az Alt+E utáni M Mappakezelő megnyitására", |proba| {
            proba.app.get_mappakezelo_nyitva()
        })
    }

    fn kattint_allapot(&self, allapot: &str) {
        let (x, y) = match allapot {
            "always" => (
                self.app.get_mappakezelo_mindig_x(),
                self.app.get_mappakezelo_mindig_y(),
            ),
            "once" => (
                self.app.get_mappakezelo_egyszer_x(),
                self.app.get_mappakezelo_egyszer_y(),
            ),
            _ => (
                self.app.get_mappakezelo_kizar_x(),
                self.app.get_mappakezelo_kizar_y(),
            ),
        };
        self.kattingomb(x, y);
    }

    fn figyelt_beallitasok(&mut self) -> Result<(), String> {
        self.menubol_megnyit(6, "menuToolsFolderManager")?;
        self.varj("a mappafa betöltésére", |proba| {
            !proba.app.get_mappakezelo_betoltes()
        })?;
        self.kattint(
            self.app.get_mappakezelo_fa_kinyito_x(),
            self.app.get_mappakezelo_fa_y(),
        );
        self.varj("a képtár gyerekeinek betöltésére", |proba| {
            proba.app.get_mappakezelo_sorok().row_count() > 1
        })?;
        let fa_sorok = self.app.get_mappakezelo_sorok();
        let fa_sor_index = (0..fa_sorok.row_count())
            .find(|index| {
                fa_sorok
                    .row_data(*index)
                    .is_some_and(|sor| sor.ut.as_str() == self.kizarando.to_string_lossy())
            })
            .ok_or("a kizárandó mappa nem jelent meg a kinyitott fában")?;
        let fa_sor = self
            .app
            .get_mappakezelo_sorok()
            .row_data(fa_sor_index)
            .ok_or("a mappafa második sora hiányzik")?;
        let panel_szel = (SZELESSEG as f32 - 24.0).min(550.0);
        let vart_fa_szel = (panel_szel - 26.0) / 2.0;
        if (self.app.get_mappakezelo_fa_szel() - vart_fa_szel).abs() > 3.0 {
            return Err(
                "a mappafa szélessége nem a párbeszédoszlop geometriáját követi".to_owned(),
            );
        }
        let fa_x = self.app.get_mappakezelo_fa_x();
        let fa_y = self.fa_sor_y(fa_sor_index);
        self.kattint(fa_x, fa_y);
        let vart_ut = fa_sor.ut.clone();
        self.varj("a mappafa egérrel választott sorára", |proba| {
            proba.app.get_mappakezelo_kijelolt_utvonal() == vart_ut
        })?;
        if !self.oldalsavban_latszik(&self.kizarando) {
            return Err("a kizárandó mappa nem jelent meg a bal oldalsávban".to_owned());
        }

        self.app.invoke_mappakezelo_mappa_valasztva(
            self.kizarando.to_string_lossy().into_owned().into(),
        );
        for allapot in ["always", "once", "none"] {
            self.kattint_allapot(allapot);
            if self.app.get_mappakezelo_kijelolt_allapot().as_str() != allapot {
                return Err(format!(
                    "az egérkattintás után nem ez az állapot lett kijelölve: {allapot}"
                ));
            }
        }
        if self.app.get_mappakezelo_modal_tipus() != 0 {
            return Err("a nem figyelt mappa kizárása váratlan megerősítést kért".to_owned());
        }
        let (x, y) = (
            self.app.get_mappakezelo_ok_x(),
            self.app.get_mappakezelo_ok_y(),
        );
        self.kattingomb(x, y);
        self.varj("a beállítások mentésére", |proba| {
            !proba.app.get_mappakezelo_nyitva()
        })?;

        let scanlista = fs::read(self.adatmappa.join("scanlist.txt"))
            .map_err(|hiba| format!("a scanlist mentése hiányzik: {hiba}"))?;
        let scanlista = pr_scan::scanlist::read_scan_list(&scanlista)
            .map_err(|hiba| format!("a scanlist nem olvasható: {hiba}"))?;
        if !scanlista
            .excluded
            .contains(&self.kizarando.to_string_lossy().into_owned())
        {
            return Err("a kizárt mappa nem került a mentett scanlistbe".to_owned());
        }
        let figyelt = fs::read(self.adatmappa.join("watchedfolders.txt"))
            .map_err(|hiba| format!("a figyelt mappák mentése hiányzik: {hiba}"))?;
        let figyelt = pr_scan::watched::read_watched_folders(&figyelt)
            .map_err(|hiba| format!("a figyelt mappák nem olvashatók: {hiba}"))?;
        if figyelt != [self.gyoker.to_string_lossy().into_owned()] {
            return Err(format!("a figyelt mappák oda-vissza eltérnek: {figyelt:?}"));
        }
        if self.oldalsavban_latszik(&self.kizarando) {
            return Err("a kizárt mappa a mentés után is megjelenik az oldalsávban".to_owned());
        }
        if !self.oldalsavban_latszik(&self.megse_mappa) {
            return Err("a nem kizárt mappa eltűnt az oldalsávból".to_owned());
        }
        if !fajlok(&self.gyoker)?.is_empty() {
            return Err("a Mappakezelő fájlt írt a képtárba".to_owned());
        }

        self.billentyuvel_megnyit()?;
        self.varj("az újranyitott mappafa betöltésére", |proba| {
            !proba.app.get_mappakezelo_betoltes()
        })?;
        let sorok = self.app.get_mappakezelo_sorok();
        let visszaolvasott = (0..sorok.row_count())
            .filter_map(|index| sorok.row_data(index))
            .find(|sor| sor.ut.as_str() == self.kizarando.to_string_lossy())
            .ok_or("a kizárt mappa hiányzik az újranyitáskor")?;
        if visszaolvasott.allapot != "none" {
            return Err("az újranyitás nem mutatta a mentett kizárt állapotot".to_owned());
        }
        self.egyszeri_allapot_ment_es_visszaolvas()?;
        let mentett = beallitasok(&self.adatmappa)?;
        self.app.invoke_mappakezelo_mappa_valasztva(
            self.megse_mappa.to_string_lossy().into_owned().into(),
        );
        self.kattint_allapot("always");
        let (x, y) = (
            self.app.get_mappakezelo_megse_x(),
            self.app.get_mappakezelo_megse_y(),
        );
        self.kattingomb(x, y);
        self.varj("a Mégse bezárására", |proba| {
            !proba.app.get_mappakezelo_nyitva()
        })?;
        if beallitasok(&self.adatmappa)? != mentett {
            return Err("a Mégse után megváltozott egy beállításfájl".to_owned());
        }
        if !fajlok(&self.gyoker)?.is_empty() {
            return Err("a Mégse után fájl került a képtárba".to_owned());
        }
        Ok(())
    }

    /// Az egyszeri állapot oda-vissza mentése valódi egérrel és billentyűvel: a scanlist előtag nélküli
    /// sora, a kizárás és a figyelt lista változatlan, az újranyitott párbeszéd `once` állapotot
    /// mutat. A PicasaPy a figyelt gyökér alatti mappánál csak a scanlistet írja (a `scanFolderOnce`
    /// ott nem csinál semmit), a mappa a következő induláskor is bejárt marad.
    fn egyszeri_allapot_ment_es_visszaolvas(&mut self) -> Result<(), String> {
        let mappa = self.megse_mappa.to_string_lossy().into_owned();
        self.app
            .invoke_mappakezelo_mappa_valasztva(mappa.clone().into());
        let _ = self.rajz();
        self.kattint_allapot("once");
        if self.app.get_mappakezelo_kijelolt_allapot().as_str() != "once" {
            return Err("az egérkattintás után nem az egyszer állapot lett kijelölve".to_owned());
        }
        let (x, y) = (
            self.app.get_mappakezelo_ok_x(),
            self.app.get_mappakezelo_ok_y(),
        );
        self.kattingomb(x, y);
        self.varj("az egyszeri állapot mentésére", |proba| {
            !proba.app.get_mappakezelo_nyitva()
        })?;

        let scanlista = fs::read(self.adatmappa.join("scanlist.txt"))
            .map_err(|hiba| format!("a scanlist mentése hiányzik: {hiba}"))?;
        let scanlista = pr_scan::scanlist::read_scan_list(&scanlista)
            .map_err(|hiba| format!("a scanlist nem olvasható: {hiba}"))?;
        let kizarando = self.kizarando.to_string_lossy().into_owned();
        if scanlista.scanned != [mappa.clone()]
            || scanlista.excluded != [kizarando]
            || !scanlista.included.is_empty()
        {
            let (egyszer, kizart, mindig) =
                (&scanlista.scanned, &scanlista.excluded, &scanlista.included);
            return Err(format!(
                "scanlist: egyszer {egyszer:?}, kizárt {kizart:?}, mindig {mindig:?}"
            ));
        }
        let figyelt = fs::read(self.adatmappa.join("watchedfolders.txt"))
            .map_err(|hiba| format!("a figyelt mappák mentése hiányzik: {hiba}"))?;
        let figyelt = pr_scan::watched::read_watched_folders(&figyelt)
            .map_err(|hiba| format!("a figyelt mappák nem olvashatók: {hiba}"))?;
        if figyelt != [self.gyoker.to_string_lossy().into_owned()] {
            return Err(format!(
                "az egyszeri mappa a figyeltek közé került: {figyelt:?}"
            ));
        }
        if !self.oldalsavban_latszik(&self.megse_mappa) {
            return Err("az egyszer keresett mappa eltűnt az oldalsávból".to_owned());
        }

        self.billentyuvel_megnyit()?;
        self.varj("az újranyitott mappafa betöltésére", |proba| {
            !proba.app.get_mappakezelo_betoltes()
        })?;
        self.app.invoke_mappakezelo_mappa_valasztva(mappa.into());
        let _ = self.rajz();
        if self.app.get_mappakezelo_kijelolt_allapot().as_str() != "once" {
            return Err("az újranyitás nem mutatta a mentett egyszeri állapotot".to_owned());
        }
        Ok(())
    }

    /// A fa `index`-edik sorának közepe.
    fn fa_sor_y(&self, index: usize) -> f32 {
        self.app.get_mappakezelo_fa_y() + index as f32 * self.app.get_mappakezelo_fa_sormagas()
    }

    fn oldalsavban_latszik(&self, ut: &Path) -> bool {
        let modell = self.app.get_mappak();
        (0..modell.row_count())
            .filter_map(|index| modell.row_data(index))
            .any(|sor: MappaElem| sor.ut.as_str() == ut.to_string_lossy())
    }
}

impl Drop for Proba {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.ideiglenes);
    }
}

fn fajlok(gyoker: &Path) -> Result<Vec<PathBuf>, String> {
    let mut talalatok = Vec::new();
    let bejar = fs::read_dir(gyoker).map_err(|hiba| hiba.to_string())?;
    for elem in bejar {
        let elem = elem.map_err(|hiba| hiba.to_string())?;
        let ut = elem.path();
        if ut.is_dir() {
            talalatok.extend(fajlok(&ut)?);
        } else {
            talalatok.push(ut);
        }
    }
    Ok(talalatok)
}

fn beallitasok(gyoker: &Path) -> Result<BTreeMap<PathBuf, Vec<u8>>, String> {
    fn bejar(
        gyoker: &Path,
        alap: &Path,
        adatok: &mut BTreeMap<PathBuf, Vec<u8>>,
    ) -> Result<(), String> {
        for elem in fs::read_dir(gyoker).map_err(|hiba| hiba.to_string())? {
            let ut = elem.map_err(|hiba| hiba.to_string())?.path();
            if ut.is_dir() {
                bejar(&ut, alap, adatok)?;
            } else {
                let relativ = ut
                    .strip_prefix(alap)
                    .map_err(|hiba| hiba.to_string())?
                    .to_path_buf();
                adatok.insert(relativ, fs::read(ut).map_err(|hiba| hiba.to_string())?);
            }
        }
        Ok(())
    }
    let mut adatok = BTreeMap::new();
    bejar(gyoker, gyoker, &mut adatok)?;
    Ok(adatok)
}
#[test]
fn a_mappakezelo_egeres_es_billentyuesemenyre_ment_es_elvet() -> Result<(), String> {
    for magassag in [675, 680, 685] {
        thread::spawn(move || {
            let mut proba = Proba::uj(magassag)?;
            proba.figyelt_beallitasok()
        })
        .join()
        .map_err(|_| "a Slint-próbaszál pánikolt".to_owned())??;
    }
    Ok(())
}

#[test]
fn a_fajl_mappa_hozzaadasa_menu_valodi_kattintassal_nyitja_meg() -> Result<(), String> {
    thread::spawn(|| {
        let mut proba = Proba::uj(680)?;
        proba.menubol_megnyit(0, "menuFileAddFolder")?;
        assert!(proba.app.get_mappakezelo_nyitva());
        Ok(())
    })
    .join()
    .map_err(|_| "a Slint-próbaszál pánikolt".to_owned())?
}
