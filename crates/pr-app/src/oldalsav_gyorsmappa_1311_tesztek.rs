//! A Nézet menü gyorsmappa-tételeinek próbái albumnézetből és keresés közben (#1311).

use std::collections::HashSet;
use std::path::{Path, PathBuf};
use std::time::Duration;

use image::{ImageFormat, Rgb, RgbImage};
use pr_index::Index;
use slint::platform::{PointerEventButton, WindowEvent};
use slint::{ComponentHandle, LogicalPosition, Model, PhysicalSize};

use super::super::kereses_felulet::kereses_aktiv;
use super::super::mappalista_felulet_tesztek::{rajz, TesztGyorstar};
use super::super::Kezelo;
use super::{nezet_gomb_pontja, DOKUMENTUMOK, GYORSMENU, KEPEK, KIJELOLES, SOR_MAGASSAG, T2022};
use crate::albumlista::{self, AlbumDefinicio, AlbumFotoAdat, AlbumLista, AlbumMappaAdat};
use crate::felulet_generalt::KeresoAllapot;
use crate::mappalista_nezet::RendszerMappak;
use crate::munkasok::figyelt_gyokerek::feloldott_utvonal;
use crate::munkasok::{Eredmeny, Foto, Mappa, INDEX_FAJL};
use crate::ures_allapot::tesztek::probaablak;
use crate::{AppWindow, HibasavAllapot};

const OLDALSAV_TETEJE: f32 = 29.0 + 35.0;
const ELERHETETLEN_SZOVEG: &str = "Ez a mappa jelenleg nem elérhető (például lecsatolt meghajtó vagy hálózati megosztás). A képei az adatbázisban maradnak, a bélyegképek a gyorsítótárból látszanak, de az eredeti fájlok most nem nyithatók meg és nem szerkeszthetők.";

fn teszt_kepet_ir(ut: &Path, szin: [u8; 3]) -> Result<(), String> {
    if let Some(szulo) = ut.parent() {
        std::fs::create_dir_all(szulo).map_err(|h| h.to_string())?;
    }
    RgbImage::from_pixel(48, 36, Rgb(szin))
        .save_with_format(ut, ImageFormat::Png)
        .map_err(|h| h.to_string())
}

fn mappa_adat(ut: &Path, kep_nev: &str, ido_ns: i128) -> Mappa {
    let nev = ut
        .file_name()
        .map_or_else(String::new, |n| n.to_string_lossy().into_owned());
    let kep_ut = ut.join(kep_nev);
    Mappa {
        ut: ut.to_path_buf(),
        nev,
        fotok: vec![Foto {
            ut: kep_ut,
            meret: 120,
            mtime_ns: ido_ns,
        }],
    }
}

struct GyorsmappaProba {
    ablak: std::rc::Rc<slint::platform::software_renderer::MinimalSoftwareWindow>,
    app: AppWindow,
    kezelo: Kezelo,
    _gyorstar: TesztGyorstar,
    kepek_ut: PathBuf,
    dok_ut: PathBuf,
    teljes_foto_db: usize,
}

impl GyorsmappaProba {
    fn uj(nev: &str, magassag: u32) -> Result<Self, String> {
        let gyorstar = TesztGyorstar::uj(nev)?;
        let gyoker = gyorstar.0.join("keptar");
        let kulso = gyorstar.0.join("kulso");
        let alfa = gyoker.join("01-alfa");
        let kepek = gyoker.join("kepek");
        let dok = kulso.join("dokumentumok");

        teszt_kepet_ir(&alfa.join("alfa.png"), [200, 60, 60])?;
        let mut nyers_mappak = vec![(alfa.clone(), "alfa.png".to_owned())];
        for (idx, nev_mappa) in [
            "02-beta",
            "03-gamma",
            "04-delta",
            "05-epszilon",
            "06-zeta",
            "07-eta",
            "08-theta",
        ]
        .into_iter()
        .enumerate()
        {
            let m = gyoker.join(nev_mappa);
            let fajl = format!("kep-{idx}.png");
            teszt_kepet_ir(&m.join(&fajl), [60, 120, 200])?;
            nyers_mappak.push((m, fajl));
        }
        teszt_kepet_ir(&kepek.join("kepek.png"), [60, 180, 90])?;
        teszt_kepet_ir(&dok.join("dok.png"), [180, 140, 40])?;

        let gyoker_feloldott = feloldott_utvonal(&gyoker);
        let kepek_ut = feloldott_utvonal(&kepek);
        let dok_ut = feloldott_utvonal(&dok);
        let alfa_ut = feloldott_utvonal(&alfa);

        let mut mappak: Vec<Mappa> = nyers_mappak
            .iter()
            .enumerate()
            .map(|(i, (m, fajl))| {
                mappa_adat(
                    &feloldott_utvonal(m),
                    fajl,
                    T2022 - (i as i128) * 1_000_000_000,
                )
            })
            .collect();
        mappak.push(mappa_adat(&kepek_ut, "kepek.png", T2022 - 20_000_000_000));
        mappak.push(mappa_adat(&dok_ut, "dok.png", T2022 - 30_000_000_000));
        let teljes_foto_db = mappak.len();

        let mut index = Index::megnyit(&gyorstar.0.join(INDEX_FAJL)).map_err(|h| h.to_string())?;
        index.frissit(&mappak).map_err(|h| h.to_string())?;
        drop(index);

        let album_mappa = AlbumMappaAdat {
            albumok: vec![AlbumDefinicio::uj("alb-alfa", Some("Alfa album"))],
            fotok: vec![AlbumFotoAdat {
                ut: alfa_ut.join("alfa.png"),
                modositva_ns: T2022 as u128,
                felvetel_mp: None,
                kezi_datum_mp: None,
                csillagos: true,
                album_tokenek: vec!["alb-alfa".to_owned()],
                albumorder: None,
            }],
        };
        let albumlista: AlbumLista = albumlista::osszeallit(&[album_mappa], u128::MAX);

        let (ablak, app) = probaablak()?;
        ablak.set_size(PhysicalSize::new(1000, magassag));
        let kepek_szoveg = kepek_ut.to_string_lossy().into_owned();
        let dok_szoveg = dok_ut.to_string_lossy().into_owned();
        let mut kezelo = Kezelo::teszt_uj(
            &app,
            gyoker_feloldott,
            gyorstar.0.clone(),
            RendszerMappak {
                desktop: None,
                mydocs: Some(dok_szoveg),
                mypics: Some(kepek_szoveg),
            },
            Vec::new(),
        );
        kezelo.inditsd_a_keresot(&app, &gyorstar.0);
        kezelo.teszt_betolt_figyelo_nelkul(&app, mappak)?;
        kezelo.egy_eredmeny(&app, Eredmeny::AlbumAdat(albumlista, None));
        kezelo.egy_eredmeny(
            &app,
            Eredmeny::ElerhetetlenMappak(HashSet::from([dok_ut.clone()])),
        );
        kezelo.utem(&app);
        rajz(&ablak);

        Ok(Self {
            ablak,
            app,
            kezelo,
            _gyorstar: gyorstar,
            kepek_ut,
            dok_ut,
            teljes_foto_db,
        })
    }

    fn kattint(&mut self, (x, y): (f32, f32)) {
        rajz(&self.ablak);
        let position = LogicalPosition::new(x, y);
        let button = PointerEventButton::Left;
        let ablak = self.app.window();
        ablak.dispatch_event(WindowEvent::PointerMoved { position });
        ablak.dispatch_event(WindowEvent::PointerPressed { position, button });
        std::thread::sleep(Duration::from_millis(120));
        slint::platform::update_timers_and_animations();
        ablak.dispatch_event(WindowEvent::PointerReleased { position, button });
        slint::platform::update_timers_and_animations();
        self.kezelo.utem(&self.app);
        rajz(&self.ablak);
    }

    fn gyorsmappa(&mut self, tetel: (f32, f32)) {
        let gomb = nezet_gomb_pontja(&self.app);
        self.kattint(gomb);
        self.kattint(GYORSMENU);
        self.kattint(tetel);
    }

    fn albumra_kattint(&mut self, token: &str) -> Result<(), String> {
        let lista = self.app.get_hasab_albumok();
        let idx = (0..lista.row_count())
            .filter_map(|i| lista.row_data(i))
            .position(|a| a.token == token)
            .ok_or_else(|| format!("hiányzó album a bal hasábban: {token}"))?;
        let y = OLDALSAV_TETEJE + SOR_MAGASSAG + (idx as f32) * SOR_MAGASSAG + SOR_MAGASSAG / 2.0;
        self.kattint((80.0, y));
        Ok(())
    }

    fn kijelolt_ut(&self) -> Option<String> {
        let idx = usize::try_from(self.app.get_aktiv_mappa()).ok()?;
        self.kezelo
            .oldalsav_lista()
            .row_data(idx)
            .map(|e| e.ut.to_string())
    }

    fn kijeloles_latszik(&self) -> bool {
        let kep = rajz(&self.ablak);
        let szeles = self.ablak.size().width as usize;
        let teteje = (self.app.get_mappafejlec_y() + SOR_MAGASSAG).round() as usize;
        let alja = self.ablak.size().height as usize - 24;
        (teteje..alja).any(|y| kep[y * szeles + 2] == KIJELOLES)
    }

    fn racs_fotok_db(&self) -> usize {
        self.kezelo.allapot.borrow().lathato_db()
    }
}

#[test]
fn a_gyorsmappa_albumnezetbol_kilep_es_megnyitja_a_mappat_1311() -> Result<(), String> {
    let mut p = GyorsmappaProba::uj("gyorsmappa-album-1311", 680)?;
    let kepek_szoveg = p.kepek_ut.to_string_lossy().into_owned();
    let dok_szoveg = p.dok_ut.to_string_lossy().into_owned();

    for magassag in [675, 680, 685] {
        p.ablak.set_size(PhysicalSize::new(1000, magassag));
        p.app
            .invoke_nezet_menu_valasztva("menuViewFlatFolderView".into());
        p.app.set_gorgetes(0.0);
        {
            let sav = p.app.global::<HibasavAllapot>();
            sav.set_szoveg(Default::default());
            sav.set_ertesites_szoveg(Default::default());
        }

        // Elérhető gyorsmappa (Képek) albumnézetből valódi menükattintással.
        p.albumra_kattint("alb-alfa")?;
        assert_eq!(p.app.get_aktiv_album().as_str(), "alb-alfa");
        assert_eq!(
            p.racs_fotok_db(),
            1,
            "az albumnézet nem szűkítette a rácsot"
        );

        p.gyorsmappa(KEPEK);
        assert!(
            p.app.get_aktiv_album().is_empty(),
            "{magassag}px: a gyorsmappa nem lépett ki az albumból"
        );
        assert!(
            !p.kezelo.oldalsav_kezelo.borrow().albumok.aktiv_e(),
            "{magassag}px: az albumok kezelője aktív maradt"
        );
        assert_eq!(
            p.racs_fotok_db(),
            p.teljes_foto_db,
            "{magassag}px: a teljes képtár nem állt vissza"
        );
        assert_eq!(p.kijelolt_ut().as_deref(), Some(kepek_szoveg.as_str()));
        assert!(
            p.kijeloles_latszik(),
            "{magassag}px: a célmappa kijelölése nem látszik"
        );
        assert!(
            p.app.get_gorgetes() < 0.0,
            "{magassag}px: a rács nem görgetett a megnyitott Képek mappára"
        );
        assert_eq!(
            p.app.global::<HibasavAllapot>().get_szoveg().as_str(),
            "",
            "{magassag}px: elérhető mappánál is tájékoztató jelent meg"
        );

        // Nem elérhető gyorsmappa (Dokumentumok) albumnézetből valódi menükattintással.
        p.albumra_kattint("alb-alfa")?;
        assert_eq!(p.app.get_aktiv_album().as_str(), "alb-alfa");
        {
            let sav = p.app.global::<HibasavAllapot>();
            sav.set_szoveg(Default::default());
            sav.set_ertesites_szoveg(Default::default());
        }

        p.gyorsmappa(DOKUMENTUMOK);
        assert!(
            p.app.get_aktiv_album().is_empty(),
            "{magassag}px: a nem elérhető gyorsmappa nem lépett ki az albumból"
        );
        assert_eq!(
            p.racs_fotok_db(),
            p.teljes_foto_db,
            "{magassag}px: a teljes képtár nem állt vissza"
        );
        assert_eq!(p.kijelolt_ut().as_deref(), Some(dok_szoveg.as_str()));
        assert!(
            p.kijeloles_latszik(),
            "{magassag}px: a Dokumentumok kijelölése nem látszik"
        );
        assert!(
            p.app.get_gorgetes() < 0.0,
            "{magassag}px: a rács nem görgetett a Dokumentumok mappára"
        );
        let sav = p.app.global::<HibasavAllapot>();
        assert_eq!(
            sav.get_szoveg().as_str(),
            ELERHETETLEN_SZOVEG,
            "{magassag}px: a nem elérhető célmappa üzenete nem jelent meg albumból"
        );
        assert_eq!(sav.get_szoveg(), sav.get_ertesites_szoveg());
    }
    Ok(())
}

#[test]
fn a_gyorsmappa_kereses_kozben_torli_a_szurest_es_megnyitja_a_mappat_1311() -> Result<(), String> {
    let mut p = GyorsmappaProba::uj("gyorsmappa-kereses-1311", 680)?;
    let kepek_szoveg = p.kepek_ut.to_string_lossy().into_owned();
    let dok_szoveg = p.dok_ut.to_string_lossy().into_owned();

    for magassag in [675, 680, 685] {
        p.ablak.set_size(PhysicalSize::new(1000, magassag));
        p.app
            .invoke_nezet_menu_valasztva("menuViewFlatFolderView".into());
        p.app.set_gorgetes(0.0);
        {
            let sav = p.app.global::<HibasavAllapot>();
            sav.set_szoveg(Default::default());
            sav.set_ertesites_szoveg(Default::default());
        }

        // Elérhető gyorsmappa (Képek) szöveges keresés közben valódi menükattintással.
        p.kezelo.keress(&p.app, "alfa");
        p.kezelo.varj_keresesre(&p.app, Duration::from_secs(5))?;
        p.kezelo.utem(&p.app);
        assert!(kereses_aktiv(&p.app), "{magassag}px: a keresés nem aktív");
        assert!(p.kezelo.allapot.borrow().szurt());
        assert_eq!(
            p.racs_fotok_db(),
            1,
            "{magassag}px: nem egy találat látszik"
        );

        p.gyorsmappa(KEPEK);
        assert!(
            !kereses_aktiv(&p.app),
            "{magassag}px: a gyorsmappa nem lépett ki a keresésből"
        );
        assert!(
            !p.kezelo.allapot.borrow().szurt(),
            "{magassag}px: a rács szűrése megmaradt"
        );
        let kereso = p.app.global::<KeresoAllapot>();
        assert!(!kereso.get_szoveges_kereses());
        assert!(!kereso.get_sav_lathato());
        assert!(kereso.get_mezo_elhagyva());
        assert_eq!(
            p.racs_fotok_db(),
            p.teljes_foto_db,
            "{magassag}px: a teljes képtár nem állt vissza keresés után"
        );
        assert_eq!(p.kijelolt_ut().as_deref(), Some(kepek_szoveg.as_str()));
        assert!(
            p.kijeloles_latszik(),
            "{magassag}px: a Képek kijelölése nem látszik"
        );
        assert!(
            p.app.get_gorgetes() < 0.0,
            "{magassag}px: a rács nem görgetett a Képek mappára"
        );

        // Nem elérhető gyorsmappa (Dokumentumok) keresés közben valódi menükattintással.
        p.kezelo.keress(&p.app, "alfa");
        p.kezelo.varj_keresesre(&p.app, Duration::from_secs(5))?;
        p.kezelo.utem(&p.app);
        assert!(kereses_aktiv(&p.app));
        assert!(p.kezelo.allapot.borrow().szurt());
        {
            let sav = p.app.global::<HibasavAllapot>();
            sav.set_szoveg(Default::default());
            sav.set_ertesites_szoveg(Default::default());
        }

        p.gyorsmappa(DOKUMENTUMOK);
        assert!(
            !kereses_aktiv(&p.app),
            "{magassag}px: a nem elérhető gyorsmappa nem lépett ki a keresésből"
        );
        assert!(!p.kezelo.allapot.borrow().szurt());
        assert_eq!(p.racs_fotok_db(), p.teljes_foto_db);
        assert_eq!(p.kijelolt_ut().as_deref(), Some(dok_szoveg.as_str()));
        assert!(
            p.kijeloles_latszik(),
            "{magassag}px: a Dokumentumok kijelölése nem látszik"
        );
        assert!(
            p.app.get_gorgetes() < 0.0,
            "{magassag}px: a rács nem görgetett a Dokumentumok mappára"
        );
        let sav = p.app.global::<HibasavAllapot>();
        assert_eq!(
            sav.get_szoveg().as_str(),
            ELERHETETLEN_SZOVEG,
            "{magassag}px: a nem elérhető célmappa üzenete nem jelent meg keresésből"
        );
        assert_eq!(sav.get_szoveg(), sav.get_ertesites_szoveg());
    }
    Ok(())
}
