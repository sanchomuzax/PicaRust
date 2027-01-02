//! A Nézet menü gyorsmappa-tételeinek próbái albumnézetből, keresésből és sima nézetből (#1311).

use std::collections::{HashMap, HashSet};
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
use crate::elrendezes;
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

fn mappa_adat(ut: &Path, kep_nevek: &[&str], ido_ns: i128) -> Mappa {
    let nev = ut
        .file_name()
        .map_or_else(String::new, |n| n.to_string_lossy().into_owned());
    let fotok = kep_nevek
        .iter()
        .enumerate()
        .map(|(i, kep_nev)| Foto {
            ut: ut.join(kep_nev),
            meret: 120 + i as u64,
            mtime_ns: ido_ns - (i as i128) * 1_000_000,
        })
        .collect();
    Mappa {
        ut: ut.to_path_buf(),
        nev,
        fotok,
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
        Self::reszletekkel(nev, magassag, false, 8, true)
    }

    fn reszletekkel(
        nev: &str,
        magassag: u32,
        dok_csak_almappaban: bool,
        elotte_db: usize,
        kepek_aktiv: bool,
    ) -> Result<Self, String> {
        let gyorstar = TesztGyorstar::uj(nev)?;
        let gyoker = gyorstar.0.join("keptar");
        let kulso = gyorstar.0.join("kulso");
        let alfa = gyoker.join("01-alfa");
        let kepek = gyoker.join("kepek");
        let dok = kulso.join("dokumentumok");

        teszt_kepet_ir(&alfa.join("alfa.png"), [200, 60, 60])?;
        std::fs::write(alfa.join(".picasa.ini"), "[alfa.png]\r\nstar=yes\r\n")
            .map_err(|h| h.to_string())?;
        let mut nyers_mappak = vec![(alfa.clone(), vec!["alfa.png".to_owned()])];
        for idx in 2..=elotte_db {
            let m = gyoker.join(format!("{idx:02}-mappa"));
            let fajl = format!("kep-{idx}.png");
            teszt_kepet_ir(&m.join(&fajl), [60, 120, 200])?;
            nyers_mappak.push((m, vec![fajl]));
        }
        if kepek_aktiv {
            teszt_kepet_ir(&kepek.join("kepek-1.png"), [60, 180, 90])?;
            teszt_kepet_ir(&kepek.join("kepek-2.png"), [70, 180, 100])?;
            teszt_kepet_ir(&kepek.join("kepek-3.png"), [80, 180, 110])?;
        }
        if dok_csak_almappaban {
            let almappa = dok.join("almappa");
            teszt_kepet_ir(&almappa.join("belso.png"), [180, 140, 40])?;
        } else {
            teszt_kepet_ir(&dok.join("dok.png"), [180, 140, 40])?;
        }

        let mut utana_mappak = Vec::new();
        for idx in 1..=10 {
            let m = gyoker.join(format!("z{idx:02}-utana"));
            let fajl = format!("utana-{idx}.png");
            teszt_kepet_ir(&m.join(&fajl), [90, 90, 160])?;
            utana_mappak.push((m, fajl));
        }

        let gyoker_feloldott = feloldott_utvonal(&gyoker);
        let kepek_ut = feloldott_utvonal(&kepek);
        let dok_ut = feloldott_utvonal(&dok);
        let alfa_ut = feloldott_utvonal(&alfa);

        let mut mappak: Vec<Mappa> = nyers_mappak
            .iter()
            .enumerate()
            .map(|(i, (m, fajlok))| {
                let nevek: Vec<&str> = fajlok.iter().map(String::as_str).collect();
                mappa_adat(
                    &feloldott_utvonal(m),
                    &nevek,
                    T2022 - (i as i128) * 1_000_000_000,
                )
            })
            .collect();
        if kepek_aktiv {
            mappak.push(mappa_adat(
                &kepek_ut,
                &["kepek-1.png", "kepek-2.png", "kepek-3.png"],
                T2022 - 100_000_000_000,
            ));
        }
        if dok_csak_almappaban {
            mappak.push(mappa_adat(
                &feloldott_utvonal(&dok.join("almappa")),
                &["belso.png"],
                T2022 - 110_000_000_000,
            ));
        } else {
            mappak.push(mappa_adat(&dok_ut, &["dok.png"], T2022 - 110_000_000_000));
        }
        for (i, (m, fajl)) in utana_mappak.iter().enumerate() {
            mappak.push(mappa_adat(
                &feloldott_utvonal(m),
                &[fajl.as_str()],
                T2022 - (120 + i as i128) * 1_000_000_000,
            ));
        }
        let teljes_foto_db: usize = mappak.iter().map(|m| m.fotok.len()).sum();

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
        let figyelt = if kepek_aktiv {
            Vec::new()
        } else {
            vec![gyoker_feloldott.to_string_lossy().into_owned()]
        };
        let mut kezelo = Kezelo::teszt_uj(
            &app,
            gyoker_feloldott,
            gyorstar.0.clone(),
            RendszerMappak {
                desktop: None,
                mydocs: Some(dok_szoveg),
                mypics: kepek_aktiv.then_some(kepek_szoveg),
            },
            figyelt,
        );
        kezelo.inditsd_a_keresot(&app, &gyorstar.0);
        kezelo.teszt_betolt_figyelo_nelkul(&app, mappak)?;
        kezelo
            .kereses
            .borrow_mut()
            .csillagok_valtoztak(&HashMap::from([(alfa_ut.join("alfa.png"), true)]));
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

    fn fejlec_felul(&self, ut: &Path) -> Result<(), String> {
        let allapot = self.kezelo.allapot.borrow();
        let ut_str = ut.to_string_lossy();
        let mappa = allapot
            .mappa_index_ut(&ut_str)
            .ok_or_else(|| format!("a mappa nincs a rácsban: {ut_str}"))?;
        let sor = elrendezes::mappa_sora(&allapot.sorok, mappa)
            .ok_or_else(|| format!("nincs fejlécsora a mappának: {ut_str}"))?;
        let teteje = elrendezes::sor_teteje_fejleccel(
            &allapot.sorok,
            sor,
            allapot.sor_magassag(),
            allapot.fejlec_magassag(),
        );
        let gorgetes = self.app.get_gorgetes();
        if (gorgetes + teteje).abs() >= 0.5 {
            return Err(format!(
                "nem a célmappa fejléce van felül ({ut_str}): görgetés: {gorgetes}, fejléc teteje: {teteje}"
            ));
        }
        Ok(())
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
        p.fejlec_felul(&p.kepek_ut)
            .map_err(|h| format!("{magassag}px: {h}"))?;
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
        p.fejlec_felul(&p.dok_ut)
            .map_err(|h| format!("{magassag}px: {h}"))?;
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
        assert_eq!(kereso.get_szoveg().as_str(), "alfa");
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
        p.fejlec_felul(&p.kepek_ut)
            .map_err(|h| format!("{magassag}px: {h}"))?;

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
        assert_eq!(
            p.app.global::<KeresoAllapot>().get_szoveg().as_str(),
            "alfa"
        );
        assert_eq!(p.racs_fotok_db(), p.teljes_foto_db);
        assert_eq!(p.kijelolt_ut().as_deref(), Some(dok_szoveg.as_str()));
        assert!(
            p.kijeloles_latszik(),
            "{magassag}px: a Dokumentumok kijelölése nem látszik"
        );
        p.fejlec_felul(&p.dok_ut)
            .map_err(|h| format!("{magassag}px: {h}"))?;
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

#[test]
fn a_gyorsmappa_csillagszurobol_is_kilep_es_megnyitja_a_mappat_1311() -> Result<(), String> {
    let mut p = GyorsmappaProba::uj("gyorsmappa-csillag-1311", 680)?;
    let kepek_szoveg = p.kepek_ut.to_string_lossy().into_owned();
    let dok_szoveg = p.dok_ut.to_string_lossy().into_owned();

    p.app.global::<KeresoAllapot>().invoke_gomb_nyomva(0);
    p.kezelo.varj_keresesre(&p.app, Duration::from_secs(5))?;
    p.kezelo.utem(&p.app);
    assert!(p.app.global::<KeresoAllapot>().get_csillag_aktiv());
    assert!(p.kezelo.allapot.borrow().szurt());
    assert_eq!(p.racs_fotok_db(), 1);

    p.gyorsmappa(KEPEK);
    let kereso = p.app.global::<KeresoAllapot>();
    assert!(!kereso.get_csillag_aktiv());
    assert!(!kereso.get_sav_lathato());
    assert!(!p.kezelo.allapot.borrow().szurt());
    assert_eq!(p.racs_fotok_db(), p.teljes_foto_db);
    assert_eq!(p.kijelolt_ut().as_deref(), Some(kepek_szoveg.as_str()));
    assert!(p.kijeloles_latszik());
    p.fejlec_felul(&p.kepek_ut)?;
    assert_eq!(p.app.global::<HibasavAllapot>().get_szoveg().as_str(), "");

    p.app.global::<KeresoAllapot>().invoke_gomb_nyomva(0);
    p.kezelo.varj_keresesre(&p.app, Duration::from_secs(5))?;
    p.kezelo.utem(&p.app);
    assert!(p.app.global::<KeresoAllapot>().get_csillag_aktiv());
    {
        let sav = p.app.global::<HibasavAllapot>();
        sav.set_szoveg(Default::default());
        sav.set_ertesites_szoveg(Default::default());
    }

    p.gyorsmappa(DOKUMENTUMOK);
    assert!(!p.app.global::<KeresoAllapot>().get_csillag_aktiv());
    assert!(!p.kezelo.allapot.borrow().szurt());
    assert_eq!(p.racs_fotok_db(), p.teljes_foto_db);
    assert_eq!(p.kijelolt_ut().as_deref(), Some(dok_szoveg.as_str()));
    assert!(p.kijeloles_latszik());
    p.fejlec_felul(&p.dok_ut)?;
    let sav = p.app.global::<HibasavAllapot>();
    assert_eq!(sav.get_szoveg().as_str(), ELERHETETLEN_SZOVEG);
    assert_eq!(sav.get_szoveg(), sav.get_ertesites_szoveg());
    Ok(())
}

#[test]
fn a_gyorsmappa_sima_nezetben_megtartja_a_sajat_mappa_kijeloleset_es_masiknal_torli_1311(
) -> Result<(), String> {
    let mut p = GyorsmappaProba::uj("gyorsmappa-kijeloles-1311", 680)?;
    let kepek_szoveg = p.kepek_ut.to_string_lossy().into_owned();
    let dok_szoveg = p.dok_ut.to_string_lossy().into_owned();

    let kepek_idk: Vec<usize> = {
        let a = p.kezelo.allapot.borrow();
        let mappa = a
            .mappa_index_ut(&kepek_szoveg)
            .ok_or("hiányzó Képek mappa a rácsból")?;
        let t = a.mappak[mappa].tartomany;
        (t.elso..t.elso + t.db).collect()
    };
    assert_eq!(kepek_idk.len(), 3, "három kép kell a Képek mappába");

    p.app
        .invoke_kep_kattintas(kepek_idk[0] as i32, false, false);
    p.app.invoke_kep_kattintas(kepek_idk[1] as i32, true, false);
    p.app.invoke_kep_kattintas(kepek_idk[2] as i32, true, false);
    p.kezelo.utem(&p.app);
    rajz(&p.ablak);
    assert_eq!(p.kezelo.kijeloles.kijelolt(), kepek_idk.as_slice());
    assert!(p.app.get_van_kijeloles());

    // Ugyanaz a gyorsmappa sima nézetben nem törli a kijelölést.
    p.gyorsmappa(KEPEK);
    assert_eq!(
        p.kezelo.kijeloles.kijelolt(),
        kepek_idk.as_slice(),
        "sima nézetben a saját gyorsmappa törölte a kijelölést"
    );
    assert!(p.app.get_van_kijeloles());
    assert_eq!(p.kijelolt_ut().as_deref(), Some(kepek_szoveg.as_str()));
    p.fejlec_felul(&p.kepek_ut)?;

    // Másik mappára váltva a kijelölés elmegy.
    p.gyorsmappa(DOKUMENTUMOK);
    assert!(
        p.kezelo.kijeloles.kijelolt().is_empty(),
        "másik gyorsmappára váltva megmaradt a régi kijelölés"
    );
    assert!(!p.app.get_van_kijeloles());
    assert_eq!(p.kijelolt_ut().as_deref(), Some(dok_szoveg.as_str()));
    p.fejlec_felul(&p.dok_ut)?;
    Ok(())
}

#[test]
fn a_gyorsmappa_hosszu_listan_teljes_egeszeben_lathatova_gorget_1311() -> Result<(), String> {
    let mut p = GyorsmappaProba::reszletekkel("gyorsmappa-hosszu-1311", 507, false, 65, false)?;
    let dok_szoveg = p.dok_ut.to_string_lossy().into_owned();
    let magassag = p.app.get_oldalsav_magassag();
    assert!(
        magassag % SOR_MAGASSAG > 1.0,
        "töredéksorú oldalsáv kell az utóellenőrzés próbájához: {magassag}"
    );

    p.app.invoke_nezet_menu_valasztva("menuViewTreeView".into());
    p.app
        .invoke_nezet_menu_valasztva("menuViewSimplifiedTreeView".into());
    p.kezelo.utem(&p.app);
    p.app.set_oldalsav_gorgetes(0.0);
    rajz(&p.ablak);
    assert!(
        p.kezelo.oldalsav_lista().row_count() >= 65,
        "legalább 60 mappás lista kell: {}",
        p.kezelo.oldalsav_lista().row_count()
    );

    p.gyorsmappa(DOKUMENTUMOK);
    for _ in 0..5 {
        p.kezelo.utem(&p.app);
        rajz(&p.ablak);
    }

    assert_eq!(p.kijelolt_ut().as_deref(), Some(dok_szoveg.as_str()));
    let aktiv = usize::try_from(p.app.get_aktiv_mappa()).map_err(|h| h.to_string())?;
    assert!(
        aktiv >= 60,
        "a célmappa nem a hosszú lista alján van: {aktiv}"
    );
    let teteje = aktiv as f32 * SOR_MAGASSAG;
    let most = -p.app.get_oldalsav_gorgetes();
    assert!(
        teteje >= most - 0.5 && teteje + SOR_MAGASSAG <= most + magassag + 0.5,
        "a célsor kilóg az oldalsávból: a sor teteje {teteje}, a görgetés {most}, az oldalsáv magassága {magassag}"
    );

    let kep = rajz(&p.ablak);
    let szeles = p.ablak.size().width as usize;
    let lista_teteje = p.app.get_mappafejlec_y() + SOR_MAGASSAG;
    let sor_y = lista_teteje + teteje - most;
    let elso_y = (sor_y + 2.0).round() as usize;
    let utolso_y = (sor_y + SOR_MAGASSAG - 2.0).round() as usize;
    assert_eq!(
        kep[elso_y * szeles + 2],
        KIJELOLES,
        "a célsor teteje nem látszik (elso_y={elso_y}, sor_y={sor_y})"
    );
    assert_eq!(
        kep[utolso_y * szeles + 2],
        KIJELOLES,
        "a célsor alja levágódott (utolso_y={utolso_y}, sor_y={sor_y})"
    );
    Ok(())
}

#[test]
fn a_gyorsmappa_ures_celt_is_megnyit_albumnezetbol_1311() -> Result<(), String> {
    let mut p = GyorsmappaProba::reszletekkel("gyorsmappa-ures-1311", 680, true, 8, true)?;
    let dok_szoveg = p.dok_ut.to_string_lossy().into_owned();
    assert!(
        p.kezelo
            .allapot
            .borrow()
            .mappa_index_ut(&dok_szoveg)
            .is_none(),
        "a próba feltétele, hogy a Dokumentumokban közvetlenül ne legyen kép"
    );

    p.albumra_kattint("alb-alfa")?;
    assert_eq!(p.app.get_aktiv_album().as_str(), "alb-alfa");
    {
        let sav = p.app.global::<HibasavAllapot>();
        sav.set_szoveg(Default::default());
        sav.set_ertesites_szoveg(Default::default());
    }

    p.gyorsmappa(DOKUMENTUMOK);
    assert!(p.app.get_aktiv_album().is_empty());
    assert!(!p.kezelo.oldalsav_kezelo.borrow().albumok.aktiv_e());
    assert_eq!(p.racs_fotok_db(), p.teljes_foto_db);
    assert_eq!(p.kijelolt_ut().as_deref(), Some(dok_szoveg.as_str()));
    assert!(p.kijeloles_latszik());
    let sav = p.app.global::<HibasavAllapot>();
    assert_eq!(sav.get_szoveg().as_str(), ELERHETETLEN_SZOVEG);
    assert_eq!(sav.get_szoveg(), sav.get_ertesites_szoveg());
    Ok(())
}
