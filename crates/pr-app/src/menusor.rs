//! A főmenüsor felület nélküli adatmodellje, a PicasaPy nyolc főmenüje szerint.
//!
//! A modell csak adat: menük sorrendben, tételenként azonosító, angol és magyar felirat,
//! gyorsbillentyű, elválasztó, almenü és a feltételek (változó felirat, feltételes
//! megjelenés, futásidőben épülő tétel). A felület (Slint) bekötése külön feladat.
//!
//! Az adatokat a `crates/pr-app/tests/menusor_kinyero.py` (a QML-elemzője a
//! `menusor_qml.py`) olvassa ki a PicasaPy `Picasa*Menu.qml` fájljaiból és a `picasapy_hu.ts`
//! fordításból. Forrás: PicasaPy main `f344ecf32`; a munkafa gyökere a PICASAPY_ROOT
//! környezeti változó. A kimenete bájtra megegyezik a beágyazott `menusor_tabla.rs` táblával:
//!
//! ```sh
//! PICASAPY_ROOT=/ut/a/PicasaPy python3 -B crates/pr-app/tests/menusor_kinyero.py | cmp - crates/pr-app/src/menusor_tabla.rs
//! PICASAPY_ROOT=/ut/a/PicasaPy python3 -B crates/pr-app/tests/menusor_kinyero.py --tsv | cmp - crates/pr-app/tests/data/menusor_kinyeres.tsv
//! ```
//!
//! A táblát kézzel nem szerkesztjük: a forrás változásakor a kinyerőt futtatjuk újra.

#[path = "menusor_tabla.rs"]
mod tabla;

/// A menüelem fajtája.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Fajta {
    /// A menüsor egy menüje (Fájl, Szerkesztés, ...).
    Fomenu,
    /// Almenü: saját tételei vannak, a `gyerekek` listában.
    Almenu,
    /// Végrehajtható parancs (QML `MenuItem` vagy `PicasaMenuItem`).
    Parancs,
    /// Csoporthatár (QML `MenuSeparator`).
    Elvalaszto,
    /// Futásidőben épülő tételcsoport (QML `Instantiator`); a `gyerekek` a sablon.
    Dinamikus,
}

/// A tétel állapota a PicasaPy QML-je szerint (a `PicasaMenuItem` jelölései).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Allapot {
    /// Él: a PicasaPyban végrehajtódik.
    Elo,
    /// Helyfoglaló: a helye megvan, de a PicasaPyban sincs bekötve.
    Helyfoglalo,
    /// Nyugdíjazott: megszűnt szolgáltatás, véglegesen szürke.
    Nyugdijazott,
}

/// Feltételes felirat: ha a feltétel igaz, az alap felirat helyett ez látszik.
/// A változatokat sorrendben kell kiértékelni, az első egyező nyer.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Valtozat {
    pub feltetel: &'static str,
    pub angol: &'static str,
    pub magyar: &'static str,
}

/// Egy menüelem. A felirat a QML `qsTr` szövege a `&` gyorsbetűvel együtt.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Tetel {
    /// A QML `objectName`, annak híján az `id`, végül a felirat szlugja (a funkcióleltár
    /// azonosítóképzése szerint). Elválasztónak üres.
    pub azonosito: &'static str,
    pub fajta: Fajta,
    /// Az alap (feltétel nélküli) angol felirat; a `qsTr` szövege, `&`-val.
    pub angol: &'static str,
    /// Az alap magyar felirat a `picasapy_hu.ts` fordításából.
    pub magyar: &'static str,
    /// A felirat mellett látszó billentyű, például `Ctrl+N`; üres, ha nincs.
    pub gyorsbillentyu: &'static str,
    pub allapot: Allapot,
    /// A PicasaPy saját parancsa, az eredeti Picasában nem létezett.
    pub sajat: bool,
    /// Pipálható tétel (QML `checkable`).
    pub kapcsolhato: bool,
    /// Feltétel, amelyhez a tétel megjelenése vagy a csoport léte kötött; üres, ha mindig látszik.
    pub feltetel: &'static str,
    /// A felirat feltételes változatai.
    pub valtozatok: &'static [Valtozat],
    /// A QML fájl törzse, ahol a menü kezdődik; csak a fájl gyökerén áll, egyébként üres.
    pub forras: &'static str,
    pub gyerekek: &'static [Tetel],
}

/// A tábla közös alapértéke; a generált sorok ebből indulnak.
pub const ALAP: Tetel = Tetel {
    azonosito: "",
    fajta: Fajta::Parancs,
    angol: "",
    magyar: "",
    gyorsbillentyu: "",
    allapot: Allapot::Elo,
    sajat: false,
    kapcsolhato: false,
    feltetel: "",
    valtozatok: &[],
    forras: "",
    gyerekek: &[],
};

/// Csoporthatár.
pub const ELVALASZTO: Tetel = Tetel {
    fajta: Fajta::Elvalaszto,
    ..ALAP
};

/// Azok a tételek (azonosító szerint), amelyeknek a parancsát a PicaRust már végrehajtja.
/// A parancsokat a `menusor_felulet.rs` osztja el: a Fájl ▸ Kilépés leállítja a programot, a
/// Nézet ▸ Library View pedig a nézőből visszavisz a könyvtárba, ugyanúgy, mint az Esc a
/// `ui/app.slint` `key-pressed` kezelőjében (`root.vissza()`, a `felulet.rs` `on_vissza`
/// hívása). A Szerkesztés menü kijelölési tételei a rács kijelölését módosítják, a Nézet ▸
/// Nézet ▸ Indexkép felirata öt tétele a rács feliratmódját állítja, a Mappanézet 13 tétele pedig
/// a bal oldalsáv nézetmenüjének műveletét hívja (`nezet-menu-valasztva`). Az Eszközök ▸ Import a
/// Picasából tétel megnyitja a régi Picasa adatainak párbeszédét. A Keresés a lemezen tételek a
/// rendszer fájlkezelőjét nyitják meg (`lemezen_megkeres_felulet`).
/// A Nézet ▸ Kis és Normál indexképek a csúszka útján 96, illetve 144 képpontra állítja a rácsot.
/// A tesztek ehhez a forráshoz kötik a listát.
pub const MUKODO_TETELEK: &[&str] = &[
    "menuFileNewAlbum",
    "menuFileAddFolder",
    "menuFileImportFrom",
    "menuFileMoveToNewFolder",
    "menuFileRename",
    "menuFileSave",
    "menuFileRevert",
    "menuFileSaveAs",
    "menuFileSaveCopy",
    "menuFileExport",
    "menuFileLocate",
    "menuFileDelete",
    "menuFileExit",
    "menuEditUndoPasteAllEffects",
    "menuEditUndoBatchEdit",
    "menuEditCut",
    "menuEditCopy",
    "menuEditPaste",
    "menuEditCopyEffects",
    "menuEditPasteEffects",
    "menuEditCopyText",
    "menuEditPasteText",
    "select-all",
    "select-starred",
    "menuEditInvertSelection",
    "c-lear-selection",
    "menuViewLibraryView",
    "menuViewSmallThumbnails",
    "menuViewNormalThumbnails",
    "menuViewProperties",
    "menuViewSlideshow",
    "menuViewTimeline",
    "menuViewHidden",
    "menuViewThumbCaptionNone",
    "menuViewThumbCaptionFilename",
    "menuViewThumbCaptionCaption",
    "menuViewThumbCaptionTags",
    "menuViewThumbCaptionResolution",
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
    "menuFolderEditDescription",
    "menuFolderSlideshow",
    "refresh-thumbnails",
    "menuFolderSortByDate",
    "menuFolderSortByName",
    "menuFolderSortBySize",
    "menuFolderSortByChanged",
    "menuFolderSortReverse",
    "menuFolderHide",
    "menuFolderShow",
    "menuFolderLocate",
    "menuFolderRemoveFromPicasa",
    "menuFolderMove",
    "menuFolderDelete",
    "menuBatchRename",
    "menuBatchRotateRight",
    "menuBatchRotateLeft",
    "menuBatchAutoContrast",
    "menuBatchAutoColor",
    "menuBatchEnhance",
    "menuBatchSepia",
    "menuBatchSharpen",
    "menuBatchWarmify",
    "menuBatchFilmGrain",
    "menuBatchBlackWhite",
    "menuPictureShowText",
    "menuPictureHideText",
    "menuPictureProperties",
    "menuCreateWallpaper",
    "menuCreatePoster",
    "menuToolsFolderManager",
    "menuToolsAdjustTimestamp",
    "menuToolsDedupManager",
    "menuToolsSearchRed",
    "menuToolsSearchOrange",
    "menuToolsSearchYellow",
    "menuToolsSearchGreen",
    "menuToolsSearchBlue",
    "menuToolsSearchPurple",
    "menuToolsSearchBlack",
    "menuToolsOptions",
    "menuToolsImportFromPicasa",
];

impl Tetel {
    /// Végrehajtja-e már a PicaRust ezt a tételt.
    pub fn mukodik(&self) -> bool {
        MUKODO_TETELEK.contains(&self.azonosito)
    }
}

/// Egy menüelem a bejárásban: a hely a fában és a QML fájl, ahol a tétel él.
#[derive(Debug, Clone, Copy)]
pub struct Hely {
    pub tetel: &'static Tetel,
    /// 0 a főmenü, 1 a főmenü tételei, 2 az almenü tételei, és így tovább.
    pub szint: usize,
    /// A QML fájl törzse (például `PicasaFileMenu`), ahol a tétel definiálva van.
    pub forras: &'static str,
}

/// A menüsor menüi a PicasaPy sorrendjében.
pub fn fomenuk() -> &'static [Tetel] {
    tabla::FOMENUK
}

/// A teljes fa mélységi, sorrendtartó bejárása: a szülő megelőzi a gyerekeit.
pub fn bejar() -> Vec<Hely> {
    let mut vegeredmeny = Vec::new();
    let mut verem: Vec<Hely> = fomenuk()
        .iter()
        .rev()
        .map(|tetel| Hely {
            tetel,
            szint: 0,
            forras: tetel.forras,
        })
        .collect();
    while let Some(hely) = verem.pop() {
        vegeredmeny.push(hely);
        for gyerek in hely.tetel.gyerekek.iter().rev() {
            verem.push(Hely {
                tetel: gyerek,
                szint: hely.szint + 1,
                forras: if gyerek.forras.is_empty() {
                    hely.forras
                } else {
                    gyerek.forras
                },
            });
        }
    }
    vegeredmeny
}

/// A tétel keresése azonosító szerint; az azonosítók egyediek a teljes menüsoron.
pub fn keres(azonosito: &str) -> Option<&'static Tetel> {
    if azonosito.is_empty() {
        return None;
    }
    bejar()
        .into_iter()
        .map(|hely| hely.tetel)
        .find(|tetel| tetel.azonosito == azonosito)
}

#[cfg(test)]
#[path = "menusor_tesztek.rs"]
mod tesztek;

#[cfg(test)]
mod legutobbi_tesztek {
    //! A Mappa ▸ Rendezés ▸ Legutóbbi változtatások kapcsolója valódi menükattintással
    //! (#1066): be- és kikapcsolás, a hasáb rendezésének hatása és az újraindítás.

    use std::cell::RefCell;
    use std::path::{Path, PathBuf};
    use std::rc::Rc;
    use std::time::{Duration, Instant};

    use slint::platform::software_renderer::MinimalSoftwareWindow;
    use slint::platform::{PointerEventButton, WindowEvent};
    use slint::{ComponentHandle, LogicalPosition, Rgb8Pixel, SharedString};

    use crate::felulet::Kezelo;
    use crate::mappalista_nezet::RendszerMappak;
    use crate::munkasok::{Foto, Mappa};
    use crate::ures_allapot::tesztek::probaablak;
    use crate::{AppWindow, MenuAllapot};

    type Sorok = Rc<RefCell<Vec<(String, f32, f32)>>>;

    struct Proba {
        ablak: Rc<MinimalSoftwareWindow>,
        app: AppWindow,
        kezelo: Kezelo,
        sorok: Sorok,
    }

    fn mappa(nev: &str, regi_ns: i128, uj_ns: i128) -> Mappa {
        let ut = PathBuf::from("/teszt/keptar").join(nev);
        Mappa {
            nev: nev.to_owned(),
            fotok: [regi_ns, uj_ns]
                .into_iter()
                .enumerate()
                .map(|(i, mtime_ns)| Foto {
                    ut: ut.join(format!("kep-{i}.jpg")),
                    meret: 100,
                    mtime_ns,
                })
                .collect(),
            ut,
        }
    }

    /// Három mappa: a dátum (régi kép), a név és a változtatás (legújabb kép)
    /// sorrendje mind különbözik, ahogy a PicasaPy próbájában.
    fn mappak() -> Vec<Mappa> {
        vec![
            mappa("alma", 1_577_836_800_000_000_000, 1_583_020_800_000_000_000),
            mappa(
                "mokus",
                1_704_067_200_000_000_000,
                1_730_419_200_000_000_000,
            ),
            mappa(
                "zebra",
                1_646_092_800_000_000_000,
                1_746_057_600_000_000_000,
            ),
        ]
    }

    impl Proba {
        fn indit(gyorstar: &Path) -> Result<Self, String> {
            let (ablak, app) = probaablak()?;
            let mut kezelo = Kezelo::teszt_uj(
                &app,
                PathBuf::from("/teszt"),
                gyorstar.to_path_buf(),
                RendszerMappak::default(),
                Vec::new(),
            );
            crate::menusor_felulet::bekot_kilepessel(&app, || {});
            let sorok = Sorok::default();
            let jegyzet = Rc::clone(&sorok);
            app.global::<MenuAllapot>().on_megjelent(
                move |_, _, felirat: SharedString, _, x, y, _, magassag| {
                    jegyzet
                        .borrow_mut()
                        .push((felirat.into(), x + 12.0, y + magassag / 2.0));
                },
            );
            app.global::<MenuAllapot>().set_jelentsen(true);
            kezelo.teszt_betolt_figyelo_nelkul(&app, mappak())?;
            let mut proba = Self {
                ablak,
                app,
                kezelo,
                sorok,
            };
            proba.utem();
            Ok(proba)
        }

        fn rajzol(&self) {
            slint::platform::update_timers_and_animations();
            let meret = self.ablak.size();
            let (szeles, magas) = (meret.width as usize, meret.height as usize);
            let mut puffer = vec![Rgb8Pixel::default(); szeles * magas];
            self.ablak.request_redraw();
            self.ablak
                .draw_if_needed(|rajzolo| {
                    rajzolo.render(&mut puffer, szeles);
                });
            std::thread::sleep(Duration::from_millis(3));
            slint::platform::update_timers_and_animations();
        }

        fn utem(&mut self) {
            for _ in 0..4 {
                self.kezelo.utem(&self.app);
                self.rajzol();
            }
        }

        fn sor(&self, felirat: &str) -> Option<(f32, f32)> {
            self.sorok
                .borrow()
                .iter()
                .rev()
                .find(|(nev, _, _)| nev == felirat)
                .map(|(_, x, y)| (*x, *y))
        }

        fn mutat(&self, pont: (f32, f32)) {
            self.app.window().dispatch_event(WindowEvent::PointerMoved {
                position: LogicalPosition::new(pont.0, pont.1),
            });
        }

        fn kattint(&mut self, pont: (f32, f32)) {
            self.mutat(pont);
            let position = LogicalPosition::new(pont.0, pont.1);
            for esemeny in [
                WindowEvent::PointerPressed {
                    position,
                    button: PointerEventButton::Left,
                },
                WindowEvent::PointerReleased {
                    position,
                    button: PointerEventButton::Left,
                },
            ] {
                self.app.window().dispatch_event(esemeny);
            }
            self.utem();
        }

        /// Menü, almenü és tétel valódi egérrel: címre kattint, almenü fölé mutat, tételre kattint.
        fn menupont(&mut self, fomenu: &str, almenu: &str, tetel: &str) -> Result<(), String> {
            self.sorok.borrow_mut().clear();
            self.rajzol();
            let cim = self
                .sor(fomenu)
                .ok_or_else(|| format!("nincs {fomenu} főmenü"))?;
            self.kattint(cim);
            let hatarido = Instant::now() + Duration::from_secs(10);
            loop {
                if let Some(pont) = self.sor(almenu) {
                    self.mutat(pont);
                }
                self.rajzol();
                if self.sor(tetel).is_some() {
                    break;
                }
                if Instant::now() >= hatarido {
                    return Err(format!("nem nyílt meg az almenü: {almenu} -> {tetel}"));
                }
                std::thread::sleep(Duration::from_millis(10));
            }
            let pont = self
                .sor(tetel)
                .ok_or_else(|| format!("nincs menütétel: {tetel}"))?;
            self.kattint(pont);
            Ok(())
        }

        fn racs_sorrend(&self) -> Vec<String> {
            self.kezelo
                .allapot
                .borrow()
                .mappak
                .iter()
                .map(|mappa| mappa.nev.clone())
                .collect()
        }

        fn legutobbi_kattintas(&mut self) -> Result<(), String> {
            self.menupont("Mappa", "Rendezés", "Legutóbbi változtatások")
        }
    }

    fn beallitas_var(gyorstar: &Path, vart: &str) -> Result<(), String> {
        let hatarido = Instant::now() + Duration::from_secs(10);
        loop {
            let tartalom =
                std::fs::read_to_string(gyorstar.join("beallitasok.ini")).unwrap_or_default();
            if tartalom.contains(vart) {
                return Ok(());
            }
            if Instant::now() >= hatarido {
                return Err(format!(
                    "a beállítás nem mentődött: {vart}, tartalom: {tartalom}"
                ));
            }
            std::thread::sleep(Duration::from_millis(10));
        }
    }

    fn szakasz(gyorstar: PathBuf, elso: bool) -> Result<(), String> {
        let mut proba = Proba::indit(&gyorstar)?;
        if elso {
            // betöltési sorrend, pipa nélkül
            assert_eq!(proba.racs_sorrend(), ["alma", "mokus", "zebra"]);
            assert!(!proba.app.get_nezet_menu().legutobbi_pipa);
            proba.legutobbi_kattintas()?;
            // a legutóbb módosított mappa elöl, pipa és mentett beállítás
            assert_eq!(proba.racs_sorrend(), ["zebra", "mokus", "alma"]);
            assert!(proba.app.get_nezet_menu().legutobbi_pipa);
            beallitas_var(&gyorstar, "view/folderSort=changed")?;
            proba.legutobbi_kattintas()?;
            // kikapcsolva a dátum szerinti sorrend áll vissza
            assert_eq!(proba.racs_sorrend(), ["mokus", "zebra", "alma"]);
            assert!(!proba.app.get_nezet_menu().legutobbi_pipa);
            beallitas_var(&gyorstar, "view/folderSort=date")?;
            proba.legutobbi_kattintas()?;
            assert!(proba.app.get_nezet_menu().legutobbi_pipa);
            // a hasáb rendezésének választása kikapcsolja, a rács a név szerinti sorrendet követi
            proba.menupont("Nézet", "Mappanézet", "Rendezés név alapján")?;
            assert_eq!(proba.racs_sorrend(), ["alma", "mokus", "zebra"]);
            assert!(!proba.app.get_nezet_menu().legutobbi_pipa);
            proba.legutobbi_kattintas()?;
            assert_eq!(proba.racs_sorrend(), ["zebra", "mokus", "alma"]);
            beallitas_var(&gyorstar, "view/folderSort=changed")?;
        } else {
            // újraindítás után a tárolt mód rendez, a pipa áll
            assert_eq!(proba.racs_sorrend(), ["zebra", "mokus", "alma"]);
            assert!(proba.app.get_nezet_menu().legutobbi_pipa);
            proba.legutobbi_kattintas()?;
            // kikapcsolva a hasáb név szerinti sorrendje érvényes a rácson is
            assert_eq!(proba.racs_sorrend(), ["alma", "mokus", "zebra"]);
            assert!(!proba.app.get_nezet_menu().legutobbi_pipa);
        }
        Ok(())
    }

    #[test]
    fn a_legutobbi_valtoztatasok_menupont_kattintassal_kapcsol_es_megmarad() -> Result<(), String> {
        let gyorstar = std::env::temp_dir().join(format!(
            "picarust-1066-{}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .map_err(|hiba| hiba.to_string())?
                .as_nanos()
        ));
        std::fs::create_dir_all(&gyorstar).map_err(|hiba| hiba.to_string())?;
        for elso in [true, false] {
            let ut = gyorstar.clone();
            std::thread::spawn(move || szakasz(ut, elso))
                .join()
                .map_err(|_| "a próba elszállt".to_string())??;
        }
        let _ = std::fs::remove_dir_all(&gyorstar);
        Ok(())
    }
}
