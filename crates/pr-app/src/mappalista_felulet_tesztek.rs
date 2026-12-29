//! A mappafa és a nézetmenü felületi bekötésének integrációs tesztjei (#342).

use std::path::Path;
use std::sync::atomic::{AtomicUsize, Ordering};

use slint::platform::software_renderer::MinimalSoftwareWindow;
use slint::{Model, Rgb8Pixel};

use super::nezetmenu_felulet_tesztek::{nezet_gomb_pontja, FA};
use super::*;
use crate::beallitas_tar::TaroltMappalistaAdat;
use crate::mappalista_nezet::RendszerMappak;
use crate::menusor;
use crate::munkasok::{InduloAdat, InduloBeallitas};
use crate::oldalsav;
use crate::ures_allapot::tesztek::probaablak;

impl Kezelo {
    /// Az ablak indításának útja: közös konstruktor, visszahívások, majd a háttér
    /// induló beállítás-üzenete.
    pub(crate) fn teszt_uj(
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
        Self::teszt_uj_indulo_beallitassal(
            app,
            gyoker,
            gyorstar,
            InduloBeallitas {
                tarolt,
                fa_rendszermappak: [
                    &rendszer_mappak.mypics,
                    &rendszer_mappak.mydocs,
                    &rendszer_mappak.desktop,
                ]
                .into_iter()
                .filter_map(Clone::clone)
                .collect(),
                rendszer_mappak,
                figyelt_gyokerek,
                kizart_gyokerek: Vec::new(),
                befoglalo_gyokerek: Vec::new(),
                dupla_kattintas_ms: None,
                dupla_kattintas_tavolsag: None,
            },
        )
    }

    pub(crate) fn teszt_uj_indulo_beallitassal(
        app: &AppWindow,
        gyoker: PathBuf,
        gyorstar: PathBuf,
        indulo: InduloBeallitas,
    ) -> Self {
        let mut kezelo = Self::teszt_uj_indulo_nelkul(app, gyoker, gyorstar);
        kezelo.egy_eredmeny(app, Eredmeny::InduloBeallitas(indulo));
        kezelo
    }

    pub(crate) fn teszt_uj_indulo_nelkul(
        app: &AppWindow,
        gyoker: PathBuf,
        gyorstar: PathBuf,
    ) -> Self {
        let (eredmeny_ki, be) = mpsc::channel();
        let (arc_ki, _arc_be) = mpsc::channel();
        let kezelo = Self::uj(
            app,
            gyoker,
            Arc::new(Sorban::uj()),
            (eredmeny_ki, be),
            arc_ki,
            (Some(gyorstar.clone()), Some(BeallitasIro::indit(gyorstar))),
            crate::belyegfelirat::ALAPMOD,
        );
        visszahivasok(
            app,
            &kezelo.allapot,
            &kezelo.oldalsav_kezelo,
            &kezelo.eredmeny_ki,
            &kezelo.felulet_ki,
            kezelo.sav.prioritas(),
            (&kezelo.szerkeszto, kezelo.szerkeszto_munkas.clone()),
        );
        kezelo
    }

    pub(super) fn teszt_betolt(
        &mut self,
        app: &AppWindow,
        mappak: Vec<Mappa>,
    ) -> Result<(), String> {
        self.teszt_betolt_opcioval(app, mappak, true)
    }

    pub(crate) fn teszt_betolt_figyelo_nelkul(
        &mut self,
        app: &AppWindow,
        mappak: Vec<Mappa>,
    ) -> Result<(), String> {
        self.teszt_betolt_opcioval(app, mappak, false)
    }

    fn teszt_betolt_opcioval(
        &mut self,
        app: &AppWindow,
        mappak: Vec<Mappa>,
        indit_figyelot: bool,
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
            if !indit_figyelot {
                self.eredmenyek(app);
                self.figyelot_indito_mappak = None;
            }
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

    pub(crate) fn oldalsav_lista(&self) -> Rc<VecModel<MappaElem>> {
        Rc::clone(&self.oldalsav_kezelo.borrow().lista)
    }

    /// Elengedi a jelenlegi mappát, ahogy a PicasaPy-referenciát készítő szkript is (#735).
    #[cfg(unix)]
    pub(crate) fn teszt_aktiv_mappa_elengedese(&self, app: &AppWindow) {
        let mut oldalsav = self.oldalsav_kezelo.borrow_mut();
        oldalsav.aktiv_kivetelnel(|_| true);
        oldalsav.szinkronizal(app);
    }

    pub(crate) fn teszt_kijelolt(&self) -> Vec<usize> {
        self.kijeloles.kijelolt().to_vec()
    }

    /// Kiüríti a munkasort, és visszaadja a benne várakozó képek útvonalait.
    pub(crate) fn teszt_hattermunkak_utjai(&self) -> Vec<PathBuf> {
        (0..self.munkak.hossz())
            .map(|_| self.munkak.kivesz().foto.ut)
            .collect()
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
        (None, None),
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

pub(crate) fn rajz(ablak: &MinimalSoftwareWindow) -> Vec<Rgb8Pixel> {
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

fn valodi_teszt_kep(ut: &Path, szin: image::Rgb<u8>) -> Result<Foto, String> {
    if let Some(szulo) = ut.parent() {
        std::fs::create_dir_all(szulo).map_err(|h| h.to_string())?;
    }
    image::RgbImage::from_pixel(32, 24, szin)
        .save_with_format(ut, image::ImageFormat::Png)
        .map_err(|h| h.to_string())?;
    let meta = std::fs::metadata(ut).map_err(|h| h.to_string())?;
    let mtime_ns = meta
        .modified()
        .ok()
        .and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok())
        .map_or(0, |d| d.as_nanos() as i128);
    Ok(Foto {
        ut: ut.to_path_buf(),
        meret: meta.len(),
        mtime_ns,
    })
}

#[test]
fn inditaskor_a_borito_munkak_a_hatter_elejere_kerulnek() -> Result<(), String> {
    let gyorstar = TesztGyorstar::uj("borito_sorrend")?;
    crate::beallitas_tar::kiir(
        &gyorstar.0,
        &[(
            crate::mappalista_nezet::KULCS_FA_NEZET,
            crate::mappalista_nezet::TaroltErtek::Logikai(true),
        )],
    )?;
    let (_ablak, app) = probaablak()?;
    let mut kezelo = Kezelo::teszt_uj(
        &app,
        PathBuf::from("/teszt"),
        gyorstar.0.clone(),
        RendszerMappak::default(),
        Vec::new(),
    );
    let mappak = vec![
        teszt_mappa("/teszt/a", vec![(10, 1), (20, 2), (30, 3), (40, 4)]),
        teszt_mappa("/teszt/b", vec![(50, 0)]),
    ];
    kezelo.teszt_betolt(&app, mappak)?;

    assert_eq!(kezelo.borito_munkak().len(), 2);
    let elso = kezelo.munkak.kivesz();
    let masodik = kezelo.munkak.kivesz();
    assert!(
        elso.mutat && masodik.mutat,
        "a borítómunkák nem kerültek előre megjelenítő kéréssel: ({}, {})",
        elso.mutat,
        masodik.mutat
    );
    let elso_utak = [elso.foto.ut, masodik.foto.ut];
    assert_eq!(
        elso_utak,
        [
            PathBuf::from("/teszt/a/kep-0.jpg"),
            PathBuf::from("/teszt/b/kep-0.jpg"),
        ]
    );
    Ok(())
}

/// A háttérsorban álló megjelenítő kérések útvonalai, a sorrendjükben; a sort kiüríti.
/// A sürgős sor a rács látható celláié, az nem borítókérés.
fn sorban_allo_boritok(kezelo: &Kezelo) -> Vec<PathBuf> {
    while kezelo.munkak.kivesz_surgos().is_some() {}
    std::iter::from_fn(|| (kezelo.munkak.hossz() > 0).then(|| kezelo.munkak.kivesz()))
        .filter(|munka| munka.mutat)
        .map(|munka| munka.foto.ut)
        .collect()
}

/// Fanézettel induló ablak (a borítók látszanak), két mappával; az induló kéréseket is adja.
fn fanezetes_ket_mappa(nev: &str) -> Result<(TesztGyorstar, AppWindow, Kezelo), String> {
    let gyorstar = TesztGyorstar::uj(nev)?;
    crate::beallitas_tar::kiir(
        &gyorstar.0,
        &[(
            crate::mappalista_nezet::KULCS_FA_NEZET,
            crate::mappalista_nezet::TaroltErtek::Logikai(true),
        )],
    )?;
    let (_ablak, app) = probaablak()?;
    let mut kezelo = Kezelo::teszt_uj(
        &app,
        PathBuf::from("/teszt"),
        gyorstar.0.clone(),
        RendszerMappak::default(),
        Vec::new(),
    );
    kezelo.teszt_betolt(&app, ket_mappa())?;
    Ok((gyorstar, app, kezelo))
}

/// Egy nap ns-ban. A 0 fájlidejű mappának nincs dátuma: a PicasaPy szerint is a lista végén áll.
const NAP: i128 = 86_400_000_000_000;

fn ket_mappa() -> Vec<Mappa> {
    vec![
        teszt_mappa("/teszt/a", vec![(10, NAP), (20, NAP)]),
        teszt_mappa("/teszt/b", vec![(50, 5)]),
    ]
}

#[test]
fn valtozaskor_csak_a_meg_nem_kert_boritok_mennek_ujra() -> Result<(), String> {
    let (_gyorstar, app, mut kezelo) = fanezetes_ket_mappa("borito_valtozas")?;
    assert_eq!(
        sorban_allo_boritok(&kezelo),
        [
            PathBuf::from("/teszt/a/kep-0.jpg"),
            PathBuf::from("/teszt/b/kep-0.jpg"),
        ]
    );

    // az `a` változatlan, a `b` első képe módosult, a `c` új mappa
    let mappak = vec![
        teszt_mappa("/teszt/a", vec![(10, NAP), (20, NAP)]),
        teszt_mappa("/teszt/b", vec![(51, 6)]),
        teszt_mappa("/teszt/c", vec![(70, 0)]),
    ];
    let valtozasok = pr_scan::Valtozasok {
        uj_mappak: vec![PathBuf::from("/teszt/c")],
        uj_kepek: vec![PathBuf::from("/teszt/c/kep-0.jpg")],
        modosult_kepek: vec![PathBuf::from("/teszt/b/kep-0.jpg")],
        ..pr_scan::Valtozasok::default()
    };
    kezelo.egy_eredmeny(&app, Eredmeny::Valtozasok { valtozasok, mappak });

    // a módosult képet a rács is megjelenítő kéréssel frissíti, a háttérsor végén
    assert_eq!(
        sorban_allo_boritok(&kezelo),
        [
            PathBuf::from("/teszt/b/kep-0.jpg"),
            PathBuf::from("/teszt/c/kep-0.jpg"),
            PathBuf::from("/teszt/b/kep-0.jpg"),
        ]
    );
    Ok(())
}

#[test]
fn a_mar_kert_boritot_ujabb_nezetvaltas_sem_keri_megegyszer() -> Result<(), String> {
    let (_gyorstar, app, kezelo) = fanezetes_ket_mappa("borito_kettozes")?;
    assert_eq!(sorban_allo_boritok(&kezelo).len(), 2);

    // a két váltás mindegyike újra végigmegy a borítókérésen
    app.invoke_nezet_menu_valasztva("menuViewFlatFolderView".into());
    app.invoke_nezet_menu_valasztva("menuViewTreeView".into());

    assert!(app.get_fa_nezet());
    assert_eq!(sorban_allo_boritok(&kezelo), Vec::<PathBuf>::new());
    Ok(())
}

/// Induláskor a tárolt fanézet a mappalista után is érkezhet: a borítók akkor kerülnek a
/// háttérsor elejére, a már sorban álló rácsmunkák elé.
#[test]
fn a_mappak_utan_erkezo_indulo_beallitas_is_elore_keri_a_boritokat() -> Result<(), String> {
    let (_ablak, app) = probaablak()?;
    let (eredmeny_ki, be) = mpsc::channel();
    let (arc_ki, _arc_be) = mpsc::channel();
    let mut kezelo = Kezelo::uj(
        &app,
        PathBuf::from("/teszt"),
        Arc::new(Sorban::uj()),
        (eredmeny_ki, be),
        arc_ki,
        (None, None),
        crate::belyegfelirat::ALAPMOD,
    );
    kezelo.teszt_betolt(&app, ket_mappa())?;
    // lapos nézet indexképek nélkül: eddig csak a három rácsmunka áll sorban
    assert_eq!(kezelo.munkak.hossz(), 3);

    kezelo.egy_eredmeny(
        &app,
        Eredmeny::InduloBeallitas(InduloBeallitas {
            tarolt: TaroltMappalistaAdat {
                fa_nezet: Some("true".to_owned()),
                ..TaroltMappalistaAdat::default()
            },
            rendszer_mappak: RendszerMappak::default(),
            fa_rendszermappak: Vec::new(),
            figyelt_gyokerek: Vec::new(),
            kizart_gyokerek: Vec::new(),
            befoglalo_gyokerek: Vec::new(),
            dupla_kattintas_ms: None,
            dupla_kattintas_tavolsag: None,
        }),
    );

    assert!(app.get_fa_nezet());
    assert_eq!(kezelo.munkak.hossz(), 5);
    let elol = [kezelo.munkak.kivesz(), kezelo.munkak.kivesz()];
    assert!(elol.iter().all(|munka| munka.mutat));
    assert_eq!(
        elol.map(|munka| munka.foto.ut),
        [
            PathBuf::from("/teszt/a/kep-0.jpg"),
            PathBuf::from("/teszt/b/kep-0.jpg"),
        ]
    );
    Ok(())
}

#[test]
fn nezetvaltaskor_a_borito_munkak_betoltodnek_a_hattersorbol() -> Result<(), String> {
    let alap = TesztGyorstar::uj("borito_valtas")?;
    let keptar = alap.0.join("keptar");
    let gyorstar = alap.0.join("gyorstar");
    std::fs::create_dir_all(&gyorstar).map_err(|h| h.to_string())?;
    let m1_fotok = vec![
        valodi_teszt_kep(&keptar.join("alpha/0.png"), image::Rgb([200, 30, 30]))?,
        valodi_teszt_kep(&keptar.join("alpha/1.png"), image::Rgb([200, 30, 30]))?,
    ];
    let m2_fotok = vec![valodi_teszt_kep(
        &keptar.join("beta/0.png"),
        image::Rgb([30, 120, 220]),
    )?];
    let mappak = vec![
        Mappa {
            ut: keptar.join("alpha"),
            nev: "alpha".to_owned(),
            fotok: m1_fotok,
        },
        Mappa {
            ut: keptar.join("beta"),
            nev: "beta".to_owned(),
            fotok: m2_fotok,
        },
    ];

    let (ablak, app) = probaablak()?;
    let mut kezelo = Kezelo::teszt_uj(
        &app,
        keptar,
        gyorstar.clone(),
        RendszerMappak::default(),
        Vec::new(),
    );
    munkasok::indit_belyegkep_szalak(1, &kezelo.munkak, kezelo.eredmeny_kuldo(), &gyorstar);
    kezelo.teszt_betolt(&app, mappak)?;

    let hatar = Instant::now() + Duration::from_secs(3);
    while kezelo.munkak.hossz() > 0 && Instant::now() < hatar {
        kezelo.utem(&app);
        std::thread::sleep(Duration::from_millis(10));
    }
    kezelo.utem(&app);
    let _ = rajz(&ablak);
    let oldalsav = kezelo.oldalsav_lista();
    assert!(
        (0..oldalsav.row_count())
            .filter_map(|i| oldalsav.row_data(i))
            .all(|e| !e.van_borito),
        "lapos módban kikapcsolt indexképnél nem lehet borító"
    );

    // Valódi nézetváltás (az oldalsáv menügombja, majd Fanézet) után a borítók előtöltődnek.
    let ablak_ref = app.window();
    let _ = rajz(&ablak);
    for (x, y) in [nezet_gomb_pontja(&app), FA] {
        let _ = rajz(&ablak);
        let position = slint::LogicalPosition::new(x, y);
        let button = slint::platform::PointerEventButton::Left;
        ablak_ref.dispatch_event(slint::platform::WindowEvent::PointerMoved { position });
        ablak_ref.dispatch_event(slint::platform::WindowEvent::PointerPressed { position, button });
        std::thread::sleep(Duration::from_millis(120));
        slint::platform::update_timers_and_animations();
        ablak_ref
            .dispatch_event(slint::platform::WindowEvent::PointerReleased { position, button });
        slint::platform::update_timers_and_animations();
        kezelo.utem(&app);
        let _ = rajz(&ablak);
    }

    assert!(app.get_fa_nezet(), "a fanézetre kattintás nem váltott át");

    let hatar = Instant::now() + Duration::from_secs(3);
    let mut kesz = false;
    while Instant::now() < hatar {
        kezelo.utem(&app);
        let mappasorok: Vec<MappaElem> = (0..oldalsav.row_count())
            .filter_map(|i| oldalsav.row_data(i))
            .filter(|e| e.fajta == "folder" && (e.nev == "alpha" || e.nev == "beta"))
            .collect();
        if mappasorok.len() == 2 && mappasorok.iter().all(|e| e.van_borito) {
            kesz = true;
            break;
        }
        std::thread::sleep(Duration::from_millis(10));
    }
    assert!(
        kesz,
        "nézetváltáskor a borítómunkák nem töltötték be az oldalsáv borítóit"
    );
    Ok(())
}
