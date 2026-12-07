//! A mappafa és a nézetmenü felületi bekötésének integrációs tesztjei (#342).

use std::path::Path;
use std::sync::atomic::{AtomicUsize, Ordering};

use slint::platform::software_renderer::MinimalSoftwareWindow;
use slint::{Model, Rgb8Pixel};

use super::*;
use crate::mappalista_nezet::RendszerMappak;
use crate::menusor;
use crate::munkasok::InduloBeallitas;
use crate::oldalsav;
use crate::ures_allapot::tesztek::probaablak;

impl Kezelo {
    /// Az ablak indításának útja: közös konstruktor, visszahívások, majd a háttér
    /// induló beállítás-üzenete.
    pub(super) fn teszt_uj(
        app: &AppWindow,
        gyoker: PathBuf,
        gyorstar: PathBuf,
        rendszer_mappak: RendszerMappak,
        figyelt_gyokerek: Vec<String>,
    ) -> Self {
        let gyorstar_olvas = gyorstar.clone();
        let tarolt = std::thread::spawn(move || crate::beallitas_tar::beolvas(&gyorstar_olvas))
            .join()
            .unwrap_or_default();
        let (eredmeny_ki, be) = mpsc::channel();
        let (arc_ki, _arc_be) = mpsc::channel();
        let mut kezelo = Self::uj(
            app,
            gyoker,
            Arc::new(Sorban::uj()),
            (eredmeny_ki, be),
            arc_ki,
            Some(BeallitasIro::indit(gyorstar)),
            crate::belyegfelirat::ALAPMOD,
        );
        visszahivasok(
            app,
            &kezelo.allapot,
            &kezelo.oldalsav_kezelo,
            &kezelo.eredmeny_ki,
            &kezelo.felulet_ki,
        );
        // a háttér sorrendje: Képek, Zene, Videók, Dokumentumok, Asztal
        let fa_rendszermappak = [
            &rendszer_mappak.mypics,
            &rendszer_mappak.mydocs,
            &rendszer_mappak.desktop,
        ]
        .into_iter()
        .filter_map(Clone::clone)
        .collect();
        kezelo.egy_eredmeny(
            app,
            Eredmeny::InduloBeallitas(InduloBeallitas {
                tarolt,
                fa_rendszermappak,
                rendszer_mappak,
                figyelt_gyokerek,
            }),
        );
        kezelo
    }

    pub(super) fn teszt_betolt(
        &mut self,
        app: &AppWindow,
        mappak: Vec<Mappa>,
    ) -> Result<(), String> {
        let rendezesi_sorok = oldalsav::rendezesi_sorok_mappakbol(&mappak);
        self.eredmeny_ki
            .send(Eredmeny::NezetAdat { rendezesi_sorok })
            .map_err(|hiba| hiba.to_string())?;
        self.eredmeny_ki
            .send(Eredmeny::Indulo(Ok(InduloAdat {
                mappak,
                arc_kesz_kulcsok: HashSet::new(),
            })))
            .map_err(|hiba| hiba.to_string())?;
        for _ in 0..32 {
            self.utem(app);
            if self.mappa_sor.is_empty() {
                break;
            }
        }
        Ok(())
    }

    fn teszt_mentes_bevarasa(&self) {
        if let Some(iro) = &self.oldalsav_kezelo.borrow().iro {
            iro.kivar();
        }
    }

    pub(super) fn oldalsav_lista(&self) -> Rc<VecModel<MappaElem>> {
        Rc::clone(&self.oldalsav_kezelo.borrow().lista)
    }
}

static TESZT_SZAMLALO: AtomicUsize = AtomicUsize::new(0);

#[test]
fn kezelo_uj_a_modell_szerinti_ures_racs_feliratot_allitja_be() -> Result<(), String> {
    let (_ablak, app) = probaablak()?;
    app.set_ures_racs_felirat("".into());
    let (eredmeny_ki, be) = std::sync::mpsc::channel();
    let (arc_ki, _arc_be) = std::sync::mpsc::channel();
    let _kezelo = Kezelo::uj(
        &app,
        PathBuf::from("keptar"),
        Arc::new(Sorban::uj()),
        (eredmeny_ki, be),
        arc_ki,
        None,
        crate::belyegfelirat::ALAPMOD,
    );

    assert_eq!(
        app.get_ures_racs_felirat().as_str(),
        crate::ures_allapot::URES_RACS_FELIRAT
    );
    Ok(())
}

pub(super) struct TesztGyorstar(pub(super) PathBuf);

impl TesztGyorstar {
    pub(super) fn uj(nev: &str) -> Result<Self, String> {
        let munkafa = Path::new(env!("CARGO_MANIFEST_DIR"))
            .ancestors()
            .nth(2)
            .ok_or_else(|| "nem található a munkafa gyökere".to_string())?;
        let sorszam = TESZT_SZAMLALO.fetch_add(1, Ordering::SeqCst);
        let ut = munkafa
            .join(".tmp")
            .join(format!("pr-342-{nev}-{}-{sorszam}", std::process::id()));
        if ut.exists() {
            std::fs::remove_dir_all(&ut).map_err(|hiba| hiba.to_string())?;
        }
        std::fs::create_dir_all(&ut).map_err(|hiba| hiba.to_string())?;
        Ok(Self(ut))
    }
}

impl Drop for TesztGyorstar {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

pub(super) fn rajz(ablak: &MinimalSoftwareWindow) -> Vec<Rgb8Pixel> {
    let meret = ablak.size();
    let szeles = meret.width as usize;
    let magas = meret.height as usize;
    let mut puffer = vec![Rgb8Pixel::default(); szeles * magas];
    ablak.request_redraw();
    ablak.draw_if_needed(|rajzolo| {
        rajzolo.render(&mut puffer, szeles);
    });
    puffer
}

fn van_elteres_teruleten(
    egyik: &[Rgb8Pixel],
    masik: &[Rgb8Pixel],
    szeles: usize,
    x0: usize,
    y0: usize,
    x1: usize,
    y1: usize,
) -> bool {
    (y0..y1).any(|y| (x0..x1).any(|x| egyik[y * szeles + x] != masik[y * szeles + x]))
}

pub(super) fn teszt_mappa(ut: &str, fotok: Vec<(u64, i128)>) -> Mappa {
    let ut_buf = PathBuf::from(ut);
    let nev = ut_buf
        .file_name()
        .map_or_else(String::new, |n| n.to_string_lossy().into_owned());
    Mappa {
        nev,
        fotok: fotok
            .into_iter()
            .enumerate()
            .map(|(i, (meret, mtime_ns))| Foto {
                ut: ut_buf.join(format!("kep-{i}.jpg")),
                meret,
                mtime_ns,
            })
            .collect(),
        ut: ut_buf,
    }
}

#[test]
fn a_menusor_nezet_mappanezet_mind_a_tizenhárom_parancsa_mukodik() -> Result<(), String> {
    let kovetelt = [
        "menuViewFlatFolderView",
        "menuViewTreeView",
        "menuViewSortByDate",
        "menuViewSortByRecent",
        "menuViewSortBySize",
        "menuViewSortByName",
        "menuViewSortReverse",
        "menuViewShortcutDesktop",
        "menuViewShortcutMyDocuments",
        "menuViewShortcutMyPictures",
        "menuViewShortcutMyComputer",
        "menuViewAlbumThumbnails",
        "menuViewSimplifiedTreeView",
    ];
    for id in kovetelt {
        let tetel =
            menusor::keres(id).ok_or_else(|| format!("hiányzó menütétel a modellből: {id}"))?;
        assert!(
            tetel.mukodik(),
            "a(z) {id} menütétel még nem szerepel a MUKODO_TETELEK listában"
        );
    }
    Ok(())
}

#[test]
fn a_nezetmenu_a_bal_oldalsav_es_a_perzisztencia_a_modellek_szerint_mukodik() -> Result<(), String>
{
    let gyorstar = TesztGyorstar::uj("felulet")?;
    let (ablak, app) = probaablak()?;

    let mut kezelo = Kezelo::teszt_uj(
        &app,
        PathBuf::from("/teszt"),
        gyorstar.0.clone(),
        RendszerMappak {
            desktop: Some("/teszt/Asztal".to_owned()),
            mydocs: Some("/teszt/Dokumentumok".to_owned()),
            mypics: Some("/teszt/Kepek".to_owned()),
        },
        vec!["/teszt/keptar/beta".to_owned()],
    );

    // Három mappa eltérő dátummal (mtime), mérettel és névvel, valamint egy kép a Kepek alatt.
    // 2024-05-01 = 1_714_521_600 s, 2022-03-01 = 1_646_092_800 s, 2023-07-01 = 1_688_169_600 s
    let mappak = vec![
        teszt_mappa("/teszt/keptar/zeta", vec![(100, 1_646_092_800_000_000_000)]),
        teszt_mappa(
            "/teszt/keptar/alpha/egy",
            vec![(500, 1_714_521_600_000_000_000)],
        ),
        teszt_mappa(
            "/teszt/keptar/beta/ketto",
            vec![
                (200, 1_688_169_600_000_000_000),
                (50, 1_688_169_600_000_000_000),
            ],
        ),
        teszt_mappa("/teszt/Kepek/nyar", vec![(300, 1_600_000_000_000_000_000)]),
    ];
    kezelo.teszt_betolt(&app, mappak)?;

    // 1. Alapállapot: lapos nézet, dátum szerint csökkenő, évszám-elválasztók, első sor előtt nincs fejléc.
    assert!(!app.get_fa_nezet());
    assert_eq!(app.get_mappafejlec().as_str(), "Alapértelmezett nézet");
    let menu = app.get_nezet_menu();
    assert!(menu.flat_pipa);
    assert!(!menu.tree_pipa);
    assert!(menu.sort_date_pipa);
    assert!(menu.album_thumbs_aktiv);
    assert!(!menu.shortcut_desktop_aktiv);
    assert!(menu.shortcut_mypics_aktiv);

    let oldalsav = kezelo.oldalsav_lista();
    let lapos_datum_nevek: Vec<String> = (0..oldalsav.row_count())
        .filter_map(|i| oldalsav.row_data(i))
        .map(|s| format!("{}:{}", s.fajta, s.nev))
        .collect();
    assert_eq!(
        lapos_datum_nevek,
        vec![
            "folder:egy",
            "year:2023",
            "folder:ketto",
            "year:2022",
            "folder:zeta",
            "year:2020",
            "folder:nyar",
        ]
    );

    let alap_kep = rajz(&ablak);

    // 2. Név szerinti rendezés: növekvő, évszám-elválasztók nélkül.
    app.invoke_nezet_menu_valasztva("menuViewSortByName".into());
    kezelo.utem(&app);
    assert!(app.get_nezet_menu().sort_name_pipa);
    assert!(!app.get_nezet_menu().sort_date_pipa);
    let nev_sorok: Vec<String> = (0..oldalsav.row_count())
        .filter_map(|i| oldalsav.row_data(i))
        .map(|s| format!("{}:{}", s.fajta, s.nev))
        .collect();
    assert_eq!(
        nev_sorok,
        vec!["folder:egy", "folder:ketto", "folder:nyar", "folder:zeta",]
    );

    // 3. Fordított rendezés: megmarad szempontváltáskor is.
    app.invoke_nezet_menu_valasztva("menuViewSortReverse".into());
    kezelo.utem(&app);
    assert!(app.get_nezet_menu().sort_reverse_pipa);
    let forditott_nev: Vec<String> = (0..oldalsav.row_count())
        .filter_map(|i| oldalsav.row_data(i))
        .map(|s| s.nev.to_string())
        .collect();
    assert_eq!(forditott_nev, vec!["zeta", "nyar", "ketto", "egy"]);

    // 4. Méret szerinti rendezés (a fordított megmarad -> növekvő méret!).
    app.invoke_nezet_menu_valasztva("menuViewSortBySize".into());
    kezelo.utem(&app);
    assert!(app.get_nezet_menu().sort_size_pipa);
    assert!(app.get_nezet_menu().sort_reverse_pipa);
    let meret_sorok: Vec<String> = (0..oldalsav.row_count())
        .filter_map(|i| oldalsav.row_data(i))
        .map(|s| s.nev.to_string())
        .collect();
    assert_eq!(meret_sorok, vec!["zeta", "ketto", "nyar", "egy"]);

    // 5. Legutóbbi változtatások: havi fejlécek (fordított még aktív: 2020 -> 2022 -> 2023 -> 2024).
    app.invoke_nezet_menu_valasztva("menuViewSortByRecent".into());
    kezelo.utem(&app);
    assert!(app.get_nezet_menu().sort_recent_pipa);
    let recent_sorok: Vec<String> = (0..oldalsav.row_count())
        .filter_map(|i| oldalsav.row_data(i))
        .map(|s| format!("{}:{}", s.fajta, s.nev))
        .collect();
    assert!(
        recent_sorok
            .iter()
            .any(|s| s.starts_with("year:Frissítve ")),
        "hiányzik a havi elválasztó: {recent_sorok:?}"
    );

    // 6. Fanézet: Sajátgép gyökér, részfa-képszám, Indexképek tiltva, és a renderelt kép eltér.
    app.invoke_nezet_menu_valasztva("menuViewTreeView".into());
    kezelo.utem(&app);
    assert!(app.get_fa_nezet());
    assert_eq!(app.get_mappafejlec().as_str(), "Sajátgép");
    let menu_fa = app.get_nezet_menu();
    assert!(menu_fa.tree_pipa);
    assert!(!menu_fa.flat_pipa);
    assert!(!menu_fa.album_thumbs_aktiv);

    let fa_kep = rajz(&ablak);
    assert!(
        van_elteres_teruleten(&alap_kep, &fa_kep, 1000, 0, 18, 230, 300),
        "a fanézetre váltás nem rajzolta át a bal oldalsávot"
    );

    // Gyökérsor (0) darabszáma az összes 5 kép.
    let gyoker_sor = oldalsav
        .row_data(0)
        .ok_or_else(|| "hiányzik a gyökérsor".to_owned())?;
    assert_eq!(gyoker_sor.fajta.as_str(), "root");
    assert_eq!(gyoker_sor.nev.as_str(), "Sajátgép");
    assert_eq!(gyoker_sor.db, 5);
    assert!(gyoker_sor.van_gyerek);
    assert!(gyoker_sor.kibontva);

    // Ág összecsukása (gyökér becsuk -> csak 1 sor marad).
    app.invoke_fa_ag_kapcsol(0);
    kezelo.utem(&app);
    assert_eq!(oldalsav.row_count(), 1);
    let csukott_fa_kep = rajz(&ablak);
    assert!(
        van_elteres_teruleten(&fa_kep, &csukott_fa_kep, 1000, 0, 40, 230, 300),
        "az ág összecsukása nem látszik a renderelt képen"
    );

    // Visszanyitás + Egyszerűsített fanézet: a figyelt gyökérre (/teszt/keptar/beta) szűkít,
    // mellette a rendszermappák: 2 figyelt kép + 1 kép a Kepek alatt.
    app.invoke_fa_ag_kapcsol(0);
    app.invoke_nezet_menu_valasztva("menuViewSimplifiedTreeView".into());
    kezelo.utem(&app);
    assert!(app.get_nezet_menu().simplified_pipa);
    let egyszeru_sorok: Vec<(String, i32)> = (0..oldalsav.row_count())
        .filter_map(|i| oldalsav.row_data(i))
        .map(|s| (s.nev.to_string(), s.db))
        .collect();
    assert_eq!(egyszeru_sorok[0], ("Sajátgép".to_owned(), 3));

    // Shortcuts -> My Pictures: átvált a Kepek gyökérre és felfedi /teszt/Kepek/nyar-at.
    app.invoke_nezet_menu_valasztva("menuViewShortcutMyPictures".into());
    kezelo.utem(&app);
    assert_eq!(app.get_mappafejlec().as_str(), "Kepek");
    assert!(app.get_nezet_menu().shortcut_mypics_pipa);

    // Nyitott menü renderelt ellenőrzése.
    app.set_nezet_menu_nyitva(true);
    app.set_mappanezet_almenu_nyitva(true);
    let nyitott_menu_kep = rajz(&ablak);
    assert!(
        van_elteres_teruleten(&csukott_fa_kep, &nyitott_menu_kep, 1000, 10, 18, 500, 400),
        "a nyitott nézetmenü nem jelent meg a képen"
    );
    app.set_nezet_menu_nyitva(false);
    app.set_mappanezet_almenu_nyitva(false);

    // Várakozás a háttér-mentésre és újraindítási ellenőrzés egy második Kezelo-vel!
    kezelo.teszt_mentes_bevarasa();
    let kezelo_ujra = Kezelo::teszt_uj(
        &app,
        PathBuf::from("/teszt"),
        gyorstar.0.clone(),
        RendszerMappak {
            desktop: Some("/teszt/Asztal".to_owned()),
            mydocs: Some("/teszt/Dokumentumok".to_owned()),
            mypics: Some("/teszt/Kepek".to_owned()),
        },
        vec!["/teszt/keptar/beta".to_owned()],
    );
    assert!(app.get_fa_nezet());
    let menu_ujra = app.get_nezet_menu();
    assert!(menu_ujra.tree_pipa);
    assert!(menu_ujra.simplified_pipa);
    assert!(menu_ujra.sort_recent_pipa);
    assert!(menu_ujra.sort_reverse_pipa);
    assert!(menu_ujra.shortcut_mypics_pipa);
    drop(kezelo_ujra);
    Ok(())
}
