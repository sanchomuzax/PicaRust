
    use super::*;

    fn ideiglenes_mappa(nev: &str) -> Result<PathBuf, String> {
        let mappa = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../.tmp").join(format!("picarust-935-{nev}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&mappa);
        std::fs::create_dir_all(&mappa).map_err(|h| h.to_string())?;
        Ok(mappa)
    }

    fn sor(mappa: &Path, nev: &str, meret: u64, befagyasztott: i128) -> IndexeltAdat {
        IndexeltAdat {
            ut: mappa.join(nev),
            felveteli_datum: None,
            befagyasztott_ido_ns: befagyasztott,
            atlagos_szin: None,
            meret,
            mtime_ns: befagyasztott,
        }
    }

    fn ini_sorrend(mappa: &Path) -> Vec<String> {
        let mut parok: Vec<(f64, String)> = ini_helyek(mappa)
            .into_iter()
            .map(|((_, nev), hely)| (hely, nev))
            .collect();
        parok.sort_by(|bal, jobb| bal.0.total_cmp(&jobb.0));
        parok.into_iter().map(|(_, nev)| nev).collect()
    }

    fn ujraolvasott(mappa: &Path) -> Vec<String> {
        let nev = |f: &pr_scan::Foto| f.ut.file_name().map(|n| n.to_string_lossy().into_owned());
        pr_scan::fa_beolvas(mappa)
            .first()
            .map(|m| m.fotok.iter().filter_map(nev).collect())
            .unwrap_or_default()
    }

    fn e<T>(eredmeny: Result<T, impl std::fmt::Display>) -> Result<T, String> {
        eredmeny.map_err(|h| h.to_string())
    }

    #[test]
    fn a_picasapyval_mert_sorok_minden_modra() -> Result<(), String> {
        let mappa = ideiglenes_mappa("mert")?;
        let mut sorok = vec![
            sor(&mappa, "á2.jpg", 100, 0),
            sor(&mappa, "a10.jpg", 100, 0),
            sor(&mappa, "A2.jpg", 100, 0),
            sor(&mappa, "ő1.jpg", 50, 1_700_000_000_123_456_000),
            sor(&mappa, "b.jpg", 50, 0),
        ];
        for index in [0, 1, 2] {
            sorok[index].felveteli_datum = Some("2024-01-01T10:00:00".to_owned());
        }
        sorok[3].felveteli_datum = Some("2023-01-01T10:00:00".to_owned());
        sorok[4].felveteli_datum = Some("2023-01-01T10:00:00".to_owned());
        for nev in ["á2.jpg", "a10.jpg", "A2.jpg", "ő1.jpg", "b.jpg"] {
            std::fs::write(mappa.join(nev), b"x").map_err(|h| h.to_string())?;
        }
        // a várt érték a helyi eltolásból készül, időzónától függetlenül
        let helyi_mp = 1_700_000_000 + crate::exportalas::metaadat::helyi_eltolas(1_700_000_000);
        let vart = crate::oldalsav::iso_datum_ns(i128::from(helyi_mp) * 1_000_000_000)
            .ok_or("nincs dátum")?;
        let mut mtime_kulcs = sorok[3].clone();
        mtime_kulcs.felveteli_datum = None;
        assert_eq!(datum_kulcs(&mtime_kulcs), format!("{vart}.123456"));
        let mut kerekitett = mtime_kulcs;
        kerekitett.befagyasztott_ido_ns = 1_700_000_000_123_456_789;
        assert!(datum_kulcs(&kerekitett).ends_with(".123457"));
        kerekitett.befagyasztott_ido_ns = 1_700_000_000_999_999_500;
        let vart = crate::oldalsav::iso_datum_ns(i128::from(helyi_mp + 1) * 1_000_000_000)
            .ok_or("nincs dátum")?;
        assert_eq!(datum_kulcs(&kerekitett), vart);
        // a várt sorok a futtatott PicasaPy kimenetéből valók (#935)
        let vart: [(&str, [&str; 5]); 3] = [
            ("date", ["ő1.jpg", "b.jpg", "á2.jpg", "A2.jpg", "a10.jpg"]),
            ("name", ["á2.jpg", "ő1.jpg", "A2.jpg", "a10.jpg", "b.jpg"]),
            ("size", ["b.jpg", "ő1.jpg", "A2.jpg", "a10.jpg", "á2.jpg"]),
        ];
        for (mod_ertek, sorrend) in vart {
            assert!(rendezes_es_iras(&mappa, mod_ertek, &sorok)?);
            assert_eq!(ini_sorrend(&mappa), sorrend, "{mod_ertek}");
            assert_eq!(ujraolvasott(&mappa), sorrend, "{mod_ertek} újraolvasva");
        }
        let ini = "[á2.jpg]\npriority=2.0\n[a10.jpg]\npriority=1.0\n";
        std::fs::write(mappa.join(".picasa.ini"), ini).map_err(|h| h.to_string())?;
        assert!(rendezes_es_iras(&mappa, "priority", &sorok)?);
        assert_eq!(
            ini_sorrend(&mappa).join(","),
            "a10.jpg,á2.jpg,A2.jpg,b.jpg,ő1.jpg"
        );
        assert!(rendezes_es_iras(&mappa, "reverse", &sorok)?);
        assert_eq!(
            ini_sorrend(&mappa).join(","),
            "ő1.jpg,b.jpg,A2.jpg,á2.jpg,a10.jpg"
        );
        assert!(mappa.join(".picasa.ini.bak").is_file(), "hiányzik a .bak fájl");
        let par_mappa = ideiglenes_mappa("par")?;
        for nev in ["a10.jpg", "a2.jpg"] {
            std::fs::write(par_mappa.join(nev), b"x").map_err(|h| h.to_string())?;
        }
        let mut par: Vec<_> = ["a10.jpg", "a2.jpg"]
            .iter()
            .map(|n| sor(&par_mappa, n, 1, 0))
            .collect();
        for sor in &mut par {
            sor.felveteli_datum = Some("2024-01-01T10:00:00".to_owned());
        }
        assert!(rendezes_es_iras(&par_mappa, "date", &par)?);
        assert_eq!(ini_sorrend(&par_mappa), ["a2.jpg", "a10.jpg"]);
        // A PicasaPy az indexelt képeket rendezi; más lemezfájl nem akadály (#935).
        std::fs::write(mappa.join("uj.jpg"), b"x").map_err(|h| h.to_string())?;
        #[cfg(unix)]
        std::os::unix::fs::symlink(mappa.join("a10.jpg"), mappa.join("link.jpg"))
            .map_err(|h| h.to_string())?;
        assert!(rendezes_es_iras(&mappa, "name", &sorok)?);
        assert_eq!(
            ini_sorrend(&mappa).join(","),
            "á2.jpg,ő1.jpg,A2.jpg,a10.jpg,b.jpg"
        );
        Ok(())
    }

    #[test]
    fn a_szin_sorrend_az_ini_fajlba_kerul_es_nyersnel_nem_ir() -> Result<(), String> {
        let mappa = ideiglenes_mappa("szin")?;
        let kepek: [(&str, [u8; 3], [u8; 3]); 4] = [
            ("kek.png", [0, 0, 255], [0, 255, 255]),
            ("piros.png", [255, 0, 0], [255, 128, 0]),
            ("narancs2.png", [255, 255, 0], [0, 255, 0]),
            ("narancs1.png", [255, 128, 0], [255, 255, 0]),
        ];
        let mut sorok = Vec::new();
        for (index, (nev, bal, jobb)) in kepek.iter().enumerate() {
            let kep =
                image::RgbImage::from_fn(4, 4, |x, _| image::Rgb(if x < 2 { *bal } else { *jobb }));
            kep.save(mappa.join(nev)).map_err(|h| h.to_string())?;
            let mut sor = sor(&mappa, nev, 10, index as i128 + 1);
            sor.atlagos_szin = crate::munkasok::szinindex::atlagos_szin_a_fajlbol(&sor.ut);
            sorok.push(sor);
        }
        assert_eq!(
            sorok[1].atlagos_szin,
            Some((255 << 24) | (255 << 16) | (64 << 8))
        );
        assert!(rendezes_es_iras(&mappa, "color", &sorok)?);
        assert_eq!(
            ini_sorrend(&mappa).join(","),
            "piros.png,narancs1.png,narancs2.png,kek.png"
        );
        assert_eq!(ujraolvasott(&mappa), ini_sorrend(&mappa));
        // nyers kép a valódi index adatúton: nem kap átlagos színt (#935)
        std::fs::write(mappa.join("nyers.cr2"), b"x").map_err(|h| h.to_string())?;
        let gyorstar = mappa.join("gyorstar");
        std::fs::create_dir_all(&gyorstar).map_err(|h| h.to_string())?;
        let mut index = e(pr_index::Index::megnyit(
            &gyorstar.join(crate::munkasok::INDEX_FAJL),
        ))?;
        e(index.frissit(&[pr_scan::mappa_beolvas(&mappa)]))?;
        let jeloltek = e(index.szinindex_jeloltek())?;
        let tokenek: Vec<_> = jeloltek
            .iter()
            .cloned()
            .map(|k| (k, vec!["red".into()]))
            .collect();
        e(index.szintokeneket_tarol(&tokenek))?;
        let png = |kep: &pr_index::KepSor| kep.ut.extension().is_some_and(|k| k == "png");
        let szinek: Vec<_> = jeloltek
            .into_iter()
            .filter(png)
            .map(|k| (k, 0xff00_0000))
            .collect();
        e(index.atlagos_szineket_tarol(&szinek))?;
        assert!(e(index.atlagos_szin_jeloltek())?.is_empty());
        drop(index);
        let index_sorok = index_sorok(&gyorstar, &mappa)?;
        assert!(!rendezes_es_iras(&mappa, "color", &index_sorok)?);
        assert_eq!(
            ini_sorrend(&mappa).join(","),
            "piros.png,narancs1.png,narancs2.png,kek.png"
        );
        Ok(())
    }

    #[test]
    fn a_cel_es_a_tetelek_modja() {
        let album = Some(("album".into(), "x".into()));
        assert_eq!(
            cel_valasztas(album, "/kepek").as_deref(),
            Some(Path::new("/kepek"))
        );
        assert_eq!(
            cel_valasztas(None, "/kepek").as_deref(),
            Some(Path::new("/kepek"))
        );
        let mappa = Some(("folder".into(), "/masik".into()));
        assert_eq!(
            cel_valasztas(mappa, "/kepek").as_deref(),
            Some(Path::new("/masik"))
        );
        assert_eq!(cel_valasztas(None, ""), None);
        for (azonosito, vart) in [
            ("folderMenuSortByName", ("name", true)),
            ("folderMenuSortByDate", ("date", true)),
            ("folderMenuSortBySize", ("size", true)),
            ("folderMenuSortByColor", ("color", true)),
            ("folderMenuSortByPriority", ("priority", true)),
            ("folderMenuSortReverse", ("reverse", true)),
            ("menuFolderSortByDate", ("date", false)),
            ("menuFolderSortByName", ("name", false)),
            ("menuFolderSortBySize", ("size", false)),
            ("menuFolderSortReverse", ("reverse", false)),
        ] {
            assert_eq!(tetel_modja(azonosito), Some(vart), "{azonosito}");
            // a bekötés közös próbája: minden pont parancsot ad (#935)
            assert_eq!(
                crate::menusor_felulet::tetel_parancsa(azonosito),
                Some(crate::menusor_felulet::Parancs::MappaRendezes(
                    vart.0, vart.1
                )),
                "{azonosito}"
            );
        }
        assert_eq!(tetel_modja("menuFolderSortByChanged"), None);
    }

    #[test]
    fn a_forditott_a_racsban_latott_sorrendet_forditja() -> Result<(), String> {
        // tárolt hely nélkül a rács casefold sorrendet mutat: a, B, c (#935)
        let mappa = ideiglenes_mappa("forditott")?;
        for nev in ["B.jpg", "a.jpg", "c.jpg"] {
            std::fs::write(mappa.join(nev), b"x").map_err(|h| h.to_string())?;
        }
        let sorok = vec![
            sor(&mappa, "a.jpg", 1, 1),
            sor(&mappa, "c.jpg", 1, 1),
            sor(&mappa, "B.jpg", 1, 1),
        ];
        assert!(rendezes_es_iras(&mappa, "reverse", &sorok)?);
        assert_eq!(ini_sorrend(&mappa), ["c.jpg", "B.jpg", "a.jpg"]);
        assert_eq!(ujraolvasott(&mappa), ["c.jpg", "B.jpg", "a.jpg"]);
        Ok(())
    }

    fn racs_nevek(proba: &crate::felulet::racs_tesztek::Proba) -> Vec<String> {
        let modell = &proba.kezelo.modell;
        let idk: Vec<usize> = (0..modell.row_count())
            .filter_map(|sor| modell.row_data(sor))
            .flat_map(|sor| (0..sor.cellak.row_count()).filter_map(move |c| sor.cellak.row_data(c)))
            .filter_map(|cella| usize::try_from(cella.id).ok())
            .collect();
        let allapot = proba.kezelo.allapot.borrow();
        idk
            .into_iter()
            .filter_map(|id| allapot.fotok.get(id))
            .filter_map(|f| f.ut.file_name().map(|n| n.to_string_lossy().into_owned()))
            .collect()
    }

    fn forditott_mappa() -> crate::munkasok::Mappa {
        crate::munkasok::Mappa {
            ut: PathBuf::from("album"),
            nev: "album".to_string(),
            fotok: (0..6)
                .rev()
                .map(|index| crate::munkasok::Foto {
                    ut: PathBuf::from(format!("album/{index}.jpg")),
                    meret: 1,
                    mtime_ns: 0,
                })
                .collect(),
        }
    }

    #[test]
    fn a_rendezes_kesz_a_kirajzolt_racsot_es_a_szerkesztot_koveti() -> Result<(), String> {
        let mut proba = crate::felulet::racs_tesztek::Proba::uj(680)?;
        proba.kezelo.kijeloles.kattintas(1, false, false, None);
        proba.kezelo.kijeloles.kattintas(3, true, false, None);
        proba
            .kezelo
            .szerkeszto
            .borrow_mut()
            .kep_id_frissitese(Some(2));
        proba.app.set_nezo_nyitva(true);
        proba
            .kezelo
            .allapot
            .borrow_mut()
            .megnyit(2)
            .ok_or("a nézett kép nem nyitható meg")?;
        proba.app.set_nezo_cim("album/2.jpg".into());
        crate::felulet::nezo_felulet::filmszalag_frissites(
            &proba.app,
            &proba.kezelo.allapot,
        );
        rendezes_kesz(&mut proba.kezelo, &proba.app, forditott_mappa());
        assert_eq!(
            racs_nevek(&proba).join(","),
            "5.jpg,4.jpg,3.jpg,2.jpg,1.jpg,0.jpg"
        );
        assert_eq!(proba.app.get_nezo_cim(), "album/2.jpg");
        let filmszalag = proba.app.get_nezo_filmszalag();
        let filmszalag_uts: Vec<String> = (0..filmszalag.row_count())
            .filter_map(|sor| filmszalag.row_data(sor))
            .filter(|cella| cella.id >= 0)
            .map(|cella| cella.ut.to_string())
            .collect();
        assert_eq!(
            filmszalag_uts,
            (0..=5)
                .rev()
                .map(|index| format!("{:?}", PathBuf::from(format!("album/{index}.jpg"))))
                .collect::<Vec<_>>()
        );
        let kozep = (0..filmszalag.row_count())
            .filter_map(|sor| filmszalag.row_data(sor))
            .find(|cella| cella.aktualis)
            .ok_or("nincs kijelölt filmszalagkép")?;
        assert_eq!(kozep.id, 3);
        assert_eq!(
            proba.kezelo.allapot.borrow().fotok[kozep.id as usize].ut,
            PathBuf::from("album/2.jpg")
        );
        let kovetkezo = proba
            .kezelo
            .allapot
            .borrow()
            .nezo_szomszed(1)
            .ok_or("nincs következő kép")?;
        assert_eq!(
            proba.kezelo.allapot.borrow().fotok[kovetkezo].ut,
            PathBuf::from("album/1.jpg")
        );
        // a kijelölés, a kurzor és a szerkesztő követ; a horgony marad (#935)
        let allapot = proba.kezelo.allapot.borrow();
        let kijelolt = proba.kezelo.kijeloles.kijelolt();
        assert_eq!(kijelolt.len(), 2);
        let kijelolt_utak: Vec<_> = kijelolt.iter().map(|id| &allapot.fotok[*id].ut).collect();
        assert!(kijelolt_utak.contains(&&PathBuf::from("album/1.jpg")));
        assert!(kijelolt_utak.contains(&&PathBuf::from("album/3.jpg")));
        let kurzor = proba.kezelo.kijeloles.kurzor().ok_or("nincs kurzor")?;
        assert_eq!(allapot.fotok[kurzor].ut, PathBuf::from("album/3.jpg"));
        assert_eq!(proba.kezelo.kijeloles.horgony(), Some(3));
        drop(allapot);
        // Shift kattintás a megőrzött horgonytól jelöl ki tartományt (#935)
        proba.kezelo.kijeloles.kattintas(0, false, true, None);
        assert_eq!(proba.kezelo.kijeloles.kijelolt(), [0, 1, 2, 3]);
        let allapot = proba.kezelo.allapot.borrow();
        let szerkeszto_id = proba
            .kezelo
            .szerkeszto
            .borrow()
            .kep_id()
            .ok_or("nincs kép")?;
        assert_eq!(
            allapot.fotok[szerkeszto_id].ut,
            PathBuf::from("album/2.jpg")
        );
        Ok(())
    }

    #[test]
    fn betoltes_kozben_a_sorban_allo_mappa_sem_marad_ki() -> Result<(), String> {
        // a sorban álló mappa is bekerül a rácsba, nem dobja el a sor ürítése
        let mut proba = crate::felulet::racs_tesztek::Proba::uj(680)?;
        let foto = crate::munkasok::Foto {
            ut: PathBuf::from("sorban/9.jpg"),
            meret: 1,
            mtime_ns: 0,
        };
        let sorban = crate::munkasok::Mappa {
            ut: PathBuf::from("sorban"),
            nev: "sorban".to_string(),
            fotok: vec![foto],
        };
        proba
            .kezelo
            .mappa_sor
            .push_back(crate::felulet::felulet_indulo::UtemezettMappa::uj(sorban));
        rendezes_kesz(&mut proba.kezelo, &proba.app, forditott_mappa());
        let nevek = racs_nevek(&proba).join(",");
        assert!(
            nevek.contains("5.jpg") && nevek.contains("9.jpg"),
            "{nevek}"
        );
        Ok(())
    }

    #[test]
    fn album_nezetben_a_rendezes_kesz_nem_nyul_a_racshoz() -> Result<(), String> {
        let mut proba = crate::felulet::racs_tesztek::Proba::uj(680)?;
        let adatok = crate::albumlista::AlbumMappaAdat {
            albumok: vec![crate::albumlista::AlbumDefinicio::uj(
                "album-935",
                Some("Album"),
            )],
            fotok: (0..6)
                .map(|index| crate::albumlista::AlbumFotoAdat {
                    ut: PathBuf::from(format!("album/{index}.jpg")),
                    modositva_ns: 0,
                    felvetel_mp: None,
                    kezi_datum_mp: None,
                    csillagos: false,
                    album_tokenek: (index % 2 == 0)
                        .then(|| "album-935".into())
                        .into_iter()
                        .collect(),
                    albumorder: None,
                })
                .collect(),
        };
        let lista = crate::albumlista::osszeallit(&[adatok], 0);
        let oldalsav = Rc::clone(&proba.kezelo.oldalsav_kezelo);
        let modell = Rc::clone(&proba.kezelo.modell);
        oldalsav.borrow_mut().albumok.alkalmaz(&proba.app, lista);
        {
            let mut allapot = proba.kezelo.allapot.borrow_mut();
            oldalsav.borrow_mut().albumok.album_valasztas(
                &proba.app,
                &mut allapot,
                &mut proba.kezelo.kijeloles,
                &modell,
                "album-935",
            );
        }
        assert_eq!(racs_nevek(&proba), ["0.jpg", "2.jpg", "4.jpg"]);
        rendezes_kesz(&mut proba.kezelo, &proba.app, forditott_mappa());
        assert_eq!(racs_nevek(&proba), ["0.jpg", "2.jpg", "4.jpg"]);
        let felretett = oldalsav
            .borrow()
            .albumok
            .felretett()
            .map(|f| f.mappak_masolata());
        let felretett = felretett.ok_or("nincs félretett képtár")?;
        let nev =
            |f: &crate::munkasok::Foto| f.ut.file_name().map(|n| n.to_string_lossy().into_owned());
        let nevek: Vec<String> = felretett[0].fotok.iter().filter_map(nev).collect();
        assert_eq!(nevek.join(","), "5.jpg,4.jpg,3.jpg,2.jpg,1.jpg,0.jpg");
        Ok(())
    }
