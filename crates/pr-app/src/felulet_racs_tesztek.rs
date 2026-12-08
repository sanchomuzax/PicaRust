//! A rács egér-, billentyű- és méreteseményei a kész modellel.

use super::racs_felulet::FeluletiEsemeny;
use super::*;
use crate::feladat::Sorban;
use crate::munkasok::{Foto, Mappa};
use crate::racsmodell::Allapot;
use crate::ures_allapot::tesztek::probaablak;
use crate::MenuAllapot;
use slint::platform::{Key, PointerEventButton, WindowEvent};
use slint::{ComponentHandle, LogicalPosition, Model, PhysicalSize, SharedString};
use std::cell::Cell;

#[path = "allapotsor_felulet_tesztek.rs"]
mod allapotsor_felulet;

type RajzoltMenupont = (i32, i32, f32, f32, f32, f32);
const RACS_TETEJE: f32 = 51.0;

pub(super) struct Proba {
    pub(super) ablak: Rc<slint::platform::software_renderer::MinimalSoftwareWindow>,
    pub(super) app: AppWindow,
    pub(super) kezelo: Kezelo,
    felulet_ki: Sender<FeluletiEsemeny>,
    menupontok: Rc<RefCell<Vec<RajzoltMenupont>>>,
    _arc_be: Receiver<Foto>,
}

impl Proba {
    pub(super) fn uj(magassag: u32) -> Result<Self, String> {
        Self::uj_beallitassal(magassag, None)
    }

    pub(super) fn uj_beallitassal(
        magassag: u32,
        iro: Option<crate::beallitas_tar::BeallitasIro>,
    ) -> Result<Self, String> {
        let (ablak, app) = probaablak()?;
        ablak.set_size(PhysicalSize::new(1000, magassag));

        let munkak = Arc::new(Sorban::uj());
        let (eredmeny_ki, be) = mpsc::channel();
        let (arc_ki, arc_be) = mpsc::channel();
        let allapot = Rc::new(RefCell::new(Allapot::uj(4, Arc::clone(&munkak))));
        let fotok = (0..6)
            .map(|index| Foto {
                ut: PathBuf::from(format!("album/{index}.jpg")),
                meret: 1,
                mtime_ns: 0,
            })
            .collect();
        allapot.borrow_mut().hozzaad(
            Mappa {
                ut: PathBuf::from("album"),
                nev: "album".to_string(),
                fotok,
            },
            6,
        );
        let modell = Rc::new(RacsModell::uj(Rc::clone(&allapot)));
        app.set_sorok(ModelRc::from(Rc::clone(&modell)));
        let mappalista = Rc::new(VecModel::<MappaElem>::default());
        app.set_mappak(ModelRc::from(Rc::clone(&mappalista)));
        let mut oldalsav_kezelo = OldalsavKezelo::uj(
            &TaroltBeallitas::default(),
            mappalista,
            RendszerMappak::default(),
            Vec::new(),
            iro,
        );
        oldalsav_kezelo.alkalmaz_mappak(
            &app,
            &[Mappa {
                ut: PathBuf::from("album"),
                nev: "album".to_string(),
                fotok: (0..6)
                    .map(|index| Foto {
                        ut: PathBuf::from(format!("album/{index}.jpg")),
                        meret: 1,
                        mtime_ns: 0,
                    })
                    .collect(),
            }],
        );
        let oldalsav_kezelo = Rc::new(RefCell::new(oldalsav_kezelo));

        let (felulet_ki, felulet_be) = mpsc::channel();
        let kereses = KeresesKezelo::uj(&app, Rc::clone(&allapot), Rc::clone(&modell));
        let kezelo = Kezelo {
            allapot,
            modell,
            oldalsav_kezelo,
            be,
            eredmeny_ki: eredmeny_ki.clone(),
            munkak,
            gyoker: PathBuf::from("album"),
            gyorstar: None,
            indulo: InduloAllapot {
                kesz: true,
                ..InduloAllapot::default()
            },
            mappa_sor: VecDeque::new(),
            arc_ki,
            arc_szamlalo: Arc::default(),
            sav: Default::default(),
            kijeloles: Kijeloles::uj(),
            felulet_ki: felulet_ki.clone(),
            felulet_be,
            figyelot_indito_mappak: None,
            figyelo_ismert_almappak: HashSet::new(),
            figyelo_olvasas: Arc::default(),
            kereses: Rc::new(RefCell::new(kereses)),
        };
        visszahivasok(
            &app,
            &kezelo.allapot,
            &kezelo.oldalsav_kezelo,
            &eredmeny_ki,
            &felulet_ki,
        );
        let menupontok = Rc::new(RefCell::new(Vec::new()));
        let jelentesek = Rc::clone(&menupontok);
        app.global::<MenuAllapot>().on_megjelent(
            move |panel, sor, _felirat, _billentyu, x, y, szelesseg, magassag| {
                jelentesek
                    .borrow_mut()
                    .push((panel, sor, x, y, szelesseg, magassag));
            },
        );
        app.global::<MenuAllapot>().set_jelentsen(true);
        crate::menusor_felulet::bekot_kilepessel(&app, || {});

        Ok(Self {
            ablak,
            app,
            kezelo,
            felulet_ki,
            menupontok,
            _arc_be: arc_be,
        })
    }

    fn ket_mappas() -> Result<Self, String> {
        let proba = Self::uj(680)?;
        let fotok = (0..2)
            .map(|index| Foto {
                ut: PathBuf::from(format!("masodik/{index}.jpg")),
                meret: 1,
                mtime_ns: 0,
            })
            .collect();
        proba.kezelo.allapot.borrow_mut().hozzaad(
            Mappa {
                ut: PathBuf::from("masodik"),
                nev: "masodik".to_string(),
                fotok,
            },
            2,
        );
        proba.kezelo.oldalsav_kezelo.borrow_mut().alkalmaz_mappak(
            &proba.app,
            &[
                Mappa {
                    ut: PathBuf::from("album"),
                    nev: "album".to_string(),
                    fotok: (0..6)
                        .map(|index| Foto {
                            ut: PathBuf::from(format!("album/{index}.jpg")),
                            meret: 1,
                            mtime_ns: 0,
                        })
                        .collect(),
                },
                Mappa {
                    ut: PathBuf::from("masodik"),
                    nev: "masodik".to_string(),
                    fotok: (0..2)
                        .map(|index| Foto {
                            ut: PathBuf::from(format!("masodik/{index}.jpg")),
                            meret: 1,
                            mtime_ns: 0,
                        })
                        .collect(),
                },
            ],
        );
        proba.kezelo.modell.ujraepit();
        Ok(proba)
    }

    fn hosszu_mappa() -> Result<Self, String> {
        let proba = Self::uj(680)?;
        let fotok = (6..42)
            .map(|index| Foto {
                ut: PathBuf::from(format!("album/{index}.jpg")),
                meret: 1,
                mtime_ns: 0,
            })
            .collect();
        proba.kezelo.allapot.borrow_mut().hozzaad(
            Mappa {
                ut: PathBuf::from("album"),
                nev: "album".to_string(),
                fotok,
            },
            42,
        );
        proba.kezelo.modell.ujraepit();
        Ok(proba)
    }

    fn mappat_valaszt(&mut self, mappa: usize) -> Result<(), String> {
        self.felulet_ki
            .send(FeluletiEsemeny::MappaValasztva(mappa))
            .map_err(|hiba| hiba.to_string())?;
        self.kezelo.utem(&self.app);
        Ok(())
    }

    fn ctrl_a(&mut self) {
        let ablak = self.app.window();
        ablak.dispatch_event(WindowEvent::KeyPressed {
            text: Key::Control.into(),
        });
        ablak.dispatch_event(WindowEvent::KeyPressed {
            text: SharedString::from("a"),
        });
        ablak.dispatch_event(WindowEvent::KeyReleased {
            text: SharedString::from("a"),
        });
        ablak.dispatch_event(WindowEvent::KeyReleased {
            text: Key::Control.into(),
        });
        self.kezelo.utem(&self.app);
    }

    fn kep_kattintas(&mut self, index: usize, modositok: &[Key]) -> Result<(), String> {
        let (sor, oszlop, sor_magassag, sor_db) = {
            let allapot = self.kezelo.allapot.borrow();
            let sor = crate::elrendezes::foto_sora(&allapot.sorok, index)
                .ok_or_else(|| format!("a(z) {index}. képnek nincs rácssora"))?;
            let Some(crate::elrendezes::SorTipus::Kepek { elso, .. }) = allapot.sorok.get(sor)
            else {
                return Err(format!("a(z) {index}. kép sora nem képsor"));
            };
            (
                sor,
                index - elso,
                allapot.sor_magassag(),
                allapot.sorok.len(),
            )
        };
        let gorgetes = crate::elrendezes::gorgetes_sorhoz_magassag(
            sor,
            sor_db,
            self.app.get_racs_magassag(),
            sor_magassag,
        );
        self.app.set_gorgetes(gorgetes);
        self.ablak.request_redraw();
        let mut puffer =
            vec![slint::Rgb8Pixel::default(); 1000 * self.ablak.size().height as usize];
        self.ablak.draw_if_needed(|rajzolo| {
            rajzolo.render(&mut puffer, 1000);
        });
        let meret = self.app.get_cella_meret();
        let x = 230.0 + 8.0 + oszlop as f32 * (meret + 18.0) + meret / 2.0;
        let y = RACS_TETEJE + sor as f32 * sor_magassag + 9.0 + meret / 2.0 + gorgetes;
        self.kattint(x, y, modositok);
        Ok(())
    }

    fn kattint(&mut self, x: f32, y: f32, modositok: &[Key]) {
        let ablak = self.app.window();
        for &billentyu in modositok {
            ablak.dispatch_event(WindowEvent::KeyPressed {
                text: billentyu.into(),
            });
        }
        let hely = LogicalPosition::new(x, y);
        ablak.dispatch_event(WindowEvent::PointerMoved { position: hely });
        ablak.dispatch_event(WindowEvent::PointerPressed {
            position: hely,
            button: PointerEventButton::Left,
        });
        ablak.dispatch_event(WindowEvent::PointerReleased {
            position: hely,
            button: PointerEventButton::Left,
        });
        for &billentyu in modositok.iter().rev() {
            ablak.dispatch_event(WindowEvent::KeyReleased {
                text: billentyu.into(),
            });
        }
        self.kezelo.utem(&self.app);
    }

    fn helyi_menu_tetel_kattintas(&mut self, azonosito: &str) -> Result<(), String> {
        self.menupontok.borrow_mut().clear();
        // az első mappasor közepe a Mappák fejléce alatt, amely az Albumok szakasszal mozog
        let hely = LogicalPosition::new(60.0, self.app.get_mappafejlec_y() + 33.0);
        let ablak = self.app.window();
        ablak.dispatch_event(WindowEvent::PointerMoved { position: hely });
        ablak.dispatch_event(WindowEvent::PointerPressed {
            position: hely,
            button: PointerEventButton::Right,
        });
        ablak.dispatch_event(WindowEvent::PointerReleased {
            position: hely,
            button: PointerEventButton::Right,
        });
        self.menut_rajzol();

        let panelek = self.app.global::<MenuAllapot>().get_panelek();
        let (panel, sor, tetel) = panelek
            .iter()
            .enumerate()
            .find_map(|(panel, adat)| {
                adat.tetelek
                    .iter()
                    .enumerate()
                    .find(|(_, tetel)| tetel.azonosito == azonosito)
                    .map(|(sor, tetel)| (panel, sor, tetel))
            })
            .ok_or_else(|| format!("nincs {azonosito} a megnyitott mappamenüben"))?;
        if tetel.tiltott {
            return Err(format!("a mappamenü {azonosito} tétele szürke"));
        }
        let (x, y, szelesseg, magassag) = self
            .menupontok
            .borrow()
            .iter()
            .find(|(p, s, ..)| *p == panel as i32 && *s == sor as i32)
            .map(|(_, _, x, y, sz, m)| (*x, *y, *sz, *m))
            .ok_or_else(|| format!("nem rajzolódott ki a(z) {azonosito} menüpont"))?;
        self.kattint(x + szelesseg / 2.0, y + magassag / 2.0, &[]);
        Ok(())
    }

    fn dupla_kattintas(&mut self, x: f32, y: f32) {
        let ablak = self.app.window();
        let hely = LogicalPosition::new(x, y);
        ablak.dispatch_event(WindowEvent::PointerMoved { position: hely });
        for _ in 0..2 {
            ablak.dispatch_event(WindowEvent::PointerPressed {
                position: hely,
                button: PointerEventButton::Left,
            });
            ablak.dispatch_event(WindowEvent::PointerReleased {
                position: hely,
                button: PointerEventButton::Left,
            });
        }
        self.kezelo.utem(&self.app);
    }

    fn kijelolt(&self) -> Vec<usize> {
        self.kezelo.kijeloles.kijelolt().to_vec()
    }

    fn aktiv_mappa_ut(&self) -> Option<String> {
        let sor = usize::try_from(self.app.get_aktiv_mappa()).ok()?;
        self.kezelo
            .oldalsav_kezelo
            .borrow()
            .lista
            .row_data(sor)
            .map(|elem| elem.ut.to_string())
    }

    fn cella_kijelolt(&self, index: usize) -> bool {
        self.kezelo
            .modell
            .row_data(1 + index / 4)
            .and_then(|sor| sor.cellak.row_data(index % 4))
            .is_some_and(|cella| cella.kijelolt)
    }

    fn menut_rajzol(&self) {
        slint::platform::update_timers_and_animations();
        self.ablak.request_redraw();
        let mut puffer =
            vec![slint::Rgb8Pixel::default(); 1000 * self.ablak.size().height as usize];
        self.ablak.draw_if_needed(|rajzolo| {
            rajzolo.render(&mut puffer, 1000);
        });
        std::thread::sleep(std::time::Duration::from_millis(3));
        slint::platform::update_timers_and_animations();
    }

    pub(super) fn menupont_kattintas(
        &mut self,
        fomenu: &str,
        azonosito: &str,
    ) -> Result<(), String> {
        self.menupontok.borrow_mut().clear();
        self.menut_rajzol();
        let cim_sor = {
            let menu = self.app.global::<MenuAllapot>();
            menu.get_cimek()
                .iter()
                .position(|cim| cim.azonosito == fomenu)
                .ok_or_else(|| format!("nincs {fomenu} főmenü"))?
        };
        let cim_pont = self
            .menupontok
            .borrow()
            .iter()
            .find(|(panel, sor, ..)| *panel == -1 && *sor == cim_sor as i32)
            .copied()
            .ok_or_else(|| format!("nem rajzolódott ki a(z) {fomenu} főmenü"))?;
        self.kattint(
            cim_pont.2 + cim_pont.4 / 2.0,
            cim_pont.3 + cim_pont.5 / 2.0,
            &[],
        );

        self.menupontok.borrow_mut().clear();
        self.menut_rajzol();
        let (gyoker_panel, panel_sor, item_sor, nyitando) = {
            let menu = self.app.global::<MenuAllapot>();
            let panelek = menu.get_panelek();
            let gyoker_panel = menu
                .get_cimek()
                .row_data(cim_sor)
                .ok_or_else(|| format!("nincs {fomenu} főmenüpanel"))?
                .panel;
            let (panel_sor, item_sor) = panelek
                .iter()
                .enumerate()
                .find_map(|(panel, adatok)| {
                    adatok
                        .tetelek
                        .iter()
                        .position(|tetel| tetel.azonosito == azonosito)
                        .map(|sor| (panel, sor))
                })
                .ok_or_else(|| format!("nincs ilyen menütétel: {azonosito}"))?;
            let nyitando = if panel_sor as i32 == gyoker_panel {
                None
            } else {
                panelek.row_data(gyoker_panel as usize).and_then(|panel| {
                    panel
                        .tetelek
                        .iter()
                        .position(|tetel| tetel.almenu == panel_sor as i32)
                })
            };
            (gyoker_panel, panel_sor, item_sor, nyitando)
        };
        if panel_sor as i32 != gyoker_panel {
            let nyitando = nyitando.ok_or_else(|| format!("nincs almenüútvonal: {azonosito}"))?;
            let parent = self
                .menupontok
                .borrow()
                .iter()
                .find(|(panel, sor, ..)| *panel == gyoker_panel && *sor == nyitando as i32)
                .copied()
                .ok_or_else(|| format!("nem rajzolódott ki az almenü: {azonosito}"))?;
            self.kattint(parent.2 + parent.4 / 2.0, parent.3 + parent.5 / 2.0, &[]);
            self.menupontok.borrow_mut().clear();
            self.menut_rajzol();
        }
        let item_pont = self
            .menupontok
            .borrow()
            .iter()
            .find(|(panel, sor, ..)| *panel == panel_sor as i32 && *sor == item_sor as i32)
            .copied()
            .ok_or_else(|| format!("nem rajzolódott ki a(z) {azonosito} menütétel"))?;
        self.kattint(
            item_pont.2 + item_pont.4 / 2.0,
            item_pont.3 + item_pont.5 / 2.0,
            &[],
        );
        Ok(())
    }
}

#[test]
fn egerkattintas_ctrl_es_shift_a_kijeloles_modell_szerint_frissit() -> Result<(), String> {
    let mut proba = Proba::uj(680)?;

    for magassag in [675, 680, 685] {
        proba.ablak.set_size(PhysicalSize::new(1000, magassag));
        proba.kep_kattintas(0, &[])?;
        assert_eq!(proba.kijelolt(), [0]);
        assert!(proba.cella_kijelolt(0));

        proba.kep_kattintas(1, &[Key::Control])?;
        assert_eq!(proba.kijelolt(), [0, 1]);
        proba.kep_kattintas(0, &[Key::Control])?;
        assert_eq!(proba.kijelolt(), [1]);

        proba.kep_kattintas(3, &[Key::Shift])?;
        assert_eq!(proba.kijelolt(), [0, 1, 2, 3]);
        assert!(proba.cella_kijelolt(3));
    }
    Ok(())
}

#[test]
fn hosszu_mappaban_kepre_kattintas_nem_gorget_es_dupla_kattintas_megnyitja() -> Result<(), String> {
    let mut proba = Proba::hosszu_mappa()?;
    let cel = 30;
    let mut utolso_hely = (0.0, 0.0);
    for magassag in [675, 680, 685] {
        proba.ablak.set_size(PhysicalSize::new(1000, magassag));
        let (sor, oszlop, sor_magassag, sor_db) = {
            let allapot = proba.kezelo.allapot.borrow();
            let sor = crate::elrendezes::foto_sora(&allapot.sorok, cel)
                .ok_or_else(|| "a célképnek nincs rácssora".to_string())?;
            let Some(crate::elrendezes::SorTipus::Kepek { elso, .. }) = allapot.sorok.get(sor)
            else {
                return Err("a célkép sora nem képsor".to_string());
            };
            (sor, cel - elso, allapot.sor_magassag(), allapot.sorok.len())
        };
        let gorgetes = crate::elrendezes::gorgetes_sorhoz_magassag(
            sor,
            sor_db,
            proba.app.get_racs_magassag(),
            sor_magassag,
        );
        proba.app.set_gorgetes(gorgetes);
        let gorgetes_kattintas_elott = proba.app.get_gorgetes();
        let meret = proba.app.get_cella_meret();
        let x = 230.0 + 8.0 + oszlop as f32 * (meret + 18.0) + meret / 2.0;
        let y = RACS_TETEJE + sor as f32 * sor_magassag + 9.0 + meret / 2.0 + gorgetes;
        utolso_hely = (x, y);

        proba.kattint(x, y, &[]);
        assert_eq!(proba.app.get_gorgetes(), gorgetes_kattintas_elott);
    }
    proba.dupla_kattintas(utolso_hely.0, utolso_hely.1);
    assert!(proba.app.get_nezo_nyitva());
    assert_eq!(proba.app.get_nezo_cim().as_str(), "album/30.jpg");
    Ok(())
}

#[test]
fn kepernyokep_kijelolese_nem_gorgeti_a_racsot() -> Result<(), String> {
    let mut proba = Proba::hosszu_mappa()?;
    let cel = 30;
    let (sor, sor_magassag, sor_db) = {
        let allapot = proba.kezelo.allapot.borrow();
        let sor = crate::elrendezes::foto_sora(&allapot.sorok, cel)
            .ok_or_else(|| "a célképnek nincs rácssora".to_string())?;
        (sor, allapot.sor_magassag(), allapot.sorok.len())
    };
    let gorgetes = crate::elrendezes::gorgetes_sorhoz_magassag(
        sor,
        sor_db,
        proba.app.get_racs_magassag(),
        sor_magassag,
    );
    proba.app.set_gorgetes(gorgetes);

    proba
        .kezelo
        .kepernyokep_allapot(&proba.app, Some(cel), 144)?;

    assert_eq!(proba.app.get_gorgetes(), gorgetes);
    assert_eq!(proba.kijelolt(), [cel]);
    Ok(())
}

#[test]
fn ctrl_a_a_aktiv_mappa_kepeit_jeloli_ki() -> Result<(), String> {
    let mut proba = Proba::uj(680)?;
    for magassag in [675, 680, 685] {
        proba.ablak.set_size(PhysicalSize::new(1000, magassag));
        proba.kep_kattintas(2, &[])?;
        proba.ctrl_a();

        assert_eq!(proba.kijelolt(), [0, 1, 2, 3, 4, 5]);
        assert!(proba.cella_kijelolt(5));
    }
    Ok(())
}

#[test]
fn szerkesztes_menu_es_ctrl_a_az_aktiv_mappa_minden_kepet_kijeloli() -> Result<(), String> {
    let mut proba = Proba::uj(680)?;
    proba.app.set_aktiv_mappa(0);
    let mappa = proba
        .app
        .get_mappak()
        .row_data(0)
        .ok_or("a teszt aktív mappája hiányzik")?;
    assert_eq!(
        mappa.db, 6,
        "a menü tesztadatának hat képet kell jeleznie: {mappa:?}"
    );

    proba.menupont_kattintas("menuEdit", "select-all")?;
    assert_eq!(proba.kijelolt(), [0, 1, 2, 3, 4, 5]);
    assert!(proba.cella_kijelolt(5));

    proba.kep_kattintas(1, &[])?;
    assert_eq!(proba.kijelolt(), [1]);
    proba.ctrl_a();
    assert_eq!(proba.kijelolt(), [0, 1, 2, 3, 4, 5]);
    assert!(proba.cella_kijelolt(5));
    Ok(())
}

#[test]
fn a_mappamenuben_valodi_egerkattintas_mukodteti_a_harom_kijelolest() -> Result<(), String> {
    let mut proba = Proba::uj(680)?;
    proba.app.set_aktiv_mappa(0);

    for magassag in [675, 680, 685] {
        proba.ablak.set_size(PhysicalSize::new(1000, magassag));
        proba.helyi_menu_tetel_kattintas("folderMenuSelectAll")?;
        assert_eq!(proba.kijelolt(), [0, 1, 2, 3, 4, 5]);

        proba.helyi_menu_tetel_kattintas("folderMenuClearSelection")?;
        assert!(proba.kijelolt().is_empty());

        proba.kep_kattintas(1, &[])?;
        proba.kep_kattintas(3, &[Key::Control])?;
        assert_eq!(proba.kijelolt(), [1, 3]);
        proba.helyi_menu_tetel_kattintas("folderMenuInvertSelection")?;
        assert_eq!(proba.kijelolt(), [0, 2, 4, 5]);
    }
    Ok(())
}

#[test]
fn ctrl_a_aktiv_mappa_nelkul_a_picasapy_elso_mappajat_jeloli() -> Result<(), String> {
    let mut proba = Proba::ket_mappas()?;
    for magassag in [675, 680, 685] {
        proba.ablak.set_size(PhysicalSize::new(1000, magassag));
        assert_eq!(proba.app.get_aktiv_mappa(), -1);

        proba.ctrl_a();

        assert_eq!(proba.kijelolt(), [0, 1, 2, 3, 4, 5]);
    }
    Ok(())
}

#[test]
fn csuszka_utan_a_ctrl_a_es_az_esc_is_elerheto() -> Result<(), String> {
    let mut proba = Proba::uj(680)?;
    let vissza_db = Rc::new(Cell::new(0));
    let vissza_db_klon = Rc::clone(&vissza_db);
    proba.app.on_vissza(move || {
        vissza_db_klon.set(vissza_db_klon.get() + 1);
    });

    for (index, magassag) in [675, 680, 685].into_iter().enumerate() {
        proba.ablak.set_size(PhysicalSize::new(1000, magassag));
        let csuszka_kozep = LogicalPosition::new(230.0 + 40.0 + 120.0, magassag as f32 - 44.0);
        {
            let ablak = proba.app.window();
            ablak.dispatch_event(WindowEvent::PointerMoved {
                position: csuszka_kozep,
            });
            ablak.dispatch_event(WindowEvent::PointerPressed {
                position: csuszka_kozep,
                button: PointerEventButton::Left,
            });
            ablak.dispatch_event(WindowEvent::PointerReleased {
                position: csuszka_kozep,
                button: PointerEventButton::Left,
            });
        }
        proba.kezelo.utem(&proba.app);
        assert_ne!(proba.app.get_cella_meret(), 144.0);

        proba.ctrl_a();
        assert_eq!(proba.kijelolt(), [0, 1, 2, 3, 4, 5]);
        proba.app.window().dispatch_event(WindowEvent::KeyPressed {
            text: Key::Escape.into(),
        });
        assert_eq!(vissza_db.get(), index + 1);
    }
    Ok(())
}

#[test]
fn mappavaltas_megtartja_a_kijelolest_ha_a_kurzor_az_uj_mappaban_van() -> Result<(), String> {
    let mut proba = Proba::ket_mappas()?;
    for magassag in [675, 680, 685] {
        proba.ablak.set_size(PhysicalSize::new(1000, magassag));
        proba.kep_kattintas(6, &[])?;
        // Az oldalsáv már a célútvonalat mutatja, mire a felületi esemény sorra kerül.
        assert_eq!(proba.aktiv_mappa_ut().as_deref(), Some("masodik"));
        proba.mappat_valaszt(1)?;

        assert_eq!(proba.kijelolt(), [6]);
        assert_eq!(proba.aktiv_mappa_ut().as_deref(), Some("masodik"));
    }
    Ok(())
}

#[test]
fn mappavaltas_torli_a_kijelolest_ha_a_kurzor_nincs_az_uj_mappaban() -> Result<(), String> {
    let mut proba = Proba::ket_mappas()?;
    for magassag in [675, 680, 685] {
        proba.ablak.set_size(PhysicalSize::new(1000, magassag));
        proba.app.set_aktiv_mappa(0);
        proba.kep_kattintas(1, &[])?;
        // Az oldalsáv már a célútvonalat mutatja, a rács eseménye még csak sorban áll.
        proba.kezelo.valassz_mappat(&proba.app, 1);
        proba.mappat_valaszt(1)?;

        assert!(proba.kijelolt().is_empty());
    }
    Ok(())
}

#[test]
fn shift_kattintas_mappahataron_a_modell_horgonycsoportjat_hasznalja() -> Result<(), String> {
    let mut proba = Proba::ket_mappas()?;
    for magassag in [675, 680, 685] {
        proba.ablak.set_size(PhysicalSize::new(1000, magassag));
        proba.kep_kattintas(4, &[])?;
        proba.kep_kattintas(6, &[Key::Shift])?;

        assert_eq!(proba.kijelolt(), [4, 5]);
        assert_eq!(proba.aktiv_mappa_ut().as_deref(), Some("album"));
    }
    Ok(())
}

#[test]
fn csuszka_harom_ablakmagassagon_atmeretezi_a_racsot() -> Result<(), String> {
    let mut proba = Proba::uj(675)?;
    let ablak = proba.app.window();
    let csuszka_x = 230.0 + 40.0;
    let csuszka_szelesseg = 240.0;
    for magassag in [675, 680, 685] {
        proba.ablak.set_size(PhysicalSize::new(1000, magassag));
        for (x, kicsi) in [
            (csuszka_x + 4.0, true),
            (csuszka_x + csuszka_szelesseg - 4.0, false),
        ] {
            let hely = LogicalPosition::new(x, magassag as f32 - 44.0);
            ablak.dispatch_event(WindowEvent::PointerMoved { position: hely });
            ablak.dispatch_event(WindowEvent::PointerPressed {
                position: hely,
                button: PointerEventButton::Left,
            });
            ablak.dispatch_event(WindowEvent::PointerReleased {
                position: hely,
                button: PointerEventButton::Left,
            });
            proba.kezelo.utem(&proba.app);
            if kicsi {
                assert!(proba.app.get_cella_meret() < 100.0);
                assert_eq!(proba.kezelo.allapot.borrow().oszlop, 8);
            } else {
                assert!(proba.app.get_cella_meret() > 230.0);
                assert_eq!(proba.kezelo.allapot.borrow().oszlop, 2);
            }
        }
    }
    Ok(())
}

#[test]
fn az_idorendbol_kilepve_az_oldalsav_es_a_racs_a_valasztott_mappat_mutatja() -> Result<(), String> {
    let mut proba = Proba::ket_mappas()?;
    // alacsony ablakban a második mappa csak görgetéssel látszik
    proba.ablak.set_size(PhysicalSize::new(1000, 400));
    proba.menut_rajzol();
    crate::idorend_felulet::bekot(
        &proba.app,
        &proba.kezelo.allapot,
        &proba.kezelo.oldalsav_kezelo,
    );
    let idorend = proba.app.global::<crate::IdorendAllapot>();
    idorend.invoke_kapcsol();
    idorend.invoke_lapozas(1);
    // a körhinta mozgásának és átúszásának végére
    for _ in 0..2 {
        crate::idorend_felulet::ora::leptet(5.0);
        idorend.invoke_utem();
    }
    assert_eq!(idorend.get_nev(), "masodik");
    assert_eq!(proba.app.get_gorgetes(), 0.0);
    idorend.invoke_kilepes();
    assert_ne!(
        proba.app.get_gorgetes(),
        0.0,
        "a rács nem görgött a mappához"
    );
    proba.kezelo.utem(&proba.app);
    assert_eq!(proba.aktiv_mappa_ut().as_deref(), Some("masodik"));
    assert_eq!(proba.kijelolt(), [6]);
    Ok(())
}
