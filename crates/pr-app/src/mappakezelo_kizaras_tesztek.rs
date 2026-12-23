//! A valódi Mappakezelő-egérkattintás után a kizárás a rácsban, az indexben és az oldalsávban is
//! érvényes (#373). Az indexet a tesztek közvetlenül kérdezik le, a rács szűrése nélkül.

use super::*;

fn kulon_szalon(
    proba: impl FnOnce(&mut Proba) -> Result<(), String> + Send + 'static,
) -> Result<(), String> {
    thread::spawn(move || proba(&mut Proba::uj_indexelt()?))
        .join()
        .map_err(|_| "a Slint-próbaszál pánikolt".to_owned())?
}

fn kell(feltetel: bool, uzenet: &str) -> Result<(), String> {
    feltetel.then_some(()).ok_or_else(|| uzenet.to_owned())
}

/// Az index közvetlen lekérdezése: nem megy át a rács szűrésén, ezért azt méri, amit az index
/// tárol.
fn index_utak(adatmappa: &Path, kereses: &str) -> Result<Vec<PathBuf>, String> {
    let index = pr_index::Index::megnyit(&adatmappa.join(crate::munkasok::INDEX_FAJL))
        .map_err(|hiba| hiba.to_string())?;
    let talalatok = index.keres(kereses).map_err(|hiba| hiba.to_string())?;
    Ok(talalatok.into_iter().map(|sor| sor.ut).collect())
}

fn indulo_beolvasas(proba: &mut Proba) -> Result<(), String> {
    proba.racs.inditsd_a_keresot(&proba.app, &proba.adatmappa);
    crate::munkasok::indit_indulo_beolvasas_nezetre(
        proba.gyoker.clone(),
        proba.adatmappa.clone(),
        proba.adatmappa.join("arcok.tsv"),
        proba.racs.eredmeny_kuldo().clone(),
    );
    proba
        .racs
        .varj_indulora(&proba.app, Duration::from_secs(20))?;
    proba.racs.utem(&proba.app);
    Ok(())
}

/// Keresés a rácson át. A keresőszál sorrendtartó: a válasz érkezésekor az előtte sorba állt
/// indexfrissítés már lefutott, ezért utána az index közvetlen lekérdezése megbízható.
fn keres_es_var(proba: &mut Proba, szoveg: &str) -> Result<usize, String> {
    proba.racs.keress(&proba.app, szoveg);
    proba
        .racs
        .varj_keresesre(&proba.app, Duration::from_secs(15))?;
    Ok(proba.racs.allapot.borrow().lathato_db())
}

/// Az útvonal a mappa alatt van, akár feloldott, akár a link nevén megadott gyökérrel. A hibás
/// működés (a sor linkes alakban marad) így a valódi állításon bukik, nem az előfeltételen.
fn mappa_alatt(proba: &Proba, utvonal: &Path, mappa: &Path) -> bool {
    let gyoker = crate::munkasok::figyelt_gyokerek::feloldott_utvonal(&proba.gyoker);
    let link_alak = mappa
        .strip_prefix(gyoker)
        .ok()
        .map(|reszut| proba.gyoker.join(reszut));
    utvonal.starts_with(mappa) || link_alak.is_some_and(|link| utvonal.starts_with(link))
}

#[cfg(unix)]
/// A felület és a háttérfigyelő pár másodpercig dolgozik; a figyelő első körei után a rács és az
/// oldalsáv a figyelő beolvasását mutatja, nem az induló beolvasásét.
fn figyelokorok_alatt(proba: &mut Proba, idotartam: Duration) {
    let hatar = Instant::now() + idotartam;
    while Instant::now() < hatar {
        proba.utem();
        thread::sleep(Duration::from_millis(5));
    }
}

fn racsban_van(proba: &Proba, mappa: &Path) -> bool {
    let allapot = proba.racs.allapot.borrow();
    allapot
        .fotok
        .iter()
        .any(|foto| mappa_alatt(proba, &foto.ut, mappa))
}

fn oldalsav_alatt(proba: &Proba, mappa: &Path) -> bool {
    let modell = proba.app.get_mappak();
    (0..modell.row_count())
        .filter_map(|index| modell.row_data(index))
        .any(|sor: MappaElem| mappa_alatt(proba, Path::new(sor.ut.as_str()), mappa))
}

/// A Mappakezelő megnyitása a menüből, a mappa kijelölése a fán és a Kizár állapot mentése, csupa
/// egérkattintással, ahogy a felhasználó teszi.
fn kizaras_egerrel(proba: &mut Proba, ut: &Path) -> Result<(), String> {
    proba.menubol_megnyit(6, "menuToolsFolderManager")?;
    proba.varj("a mappafa betöltésére", |proba| {
        !proba.app.get_mappakezelo_betoltes()
    })?;
    viselkedes::kattints_fasorra(proba, ut)?;
    proba.kattint(
        proba.app.get_mappakezelo_kizar_x(),
        proba.app.get_mappakezelo_kizar_y(),
    );
    kell(
        proba.app.get_mappakezelo_kijelolt_allapot() == "none",
        "az egérkattintás nem választotta ki a kizárt állapotot",
    )?;
    proba.kattint(
        proba.app.get_mappakezelo_ok_x(),
        proba.app.get_mappakezelo_ok_y(),
    );
    proba.varj("a kizárás mentésére", |proba| {
        !proba.app.get_mappakezelo_nyitva()
    })
}

/// Megvárja a kizárás háttérszálát, és átveszi az eredményét. A próba nem rögzített ideig vár,
/// ezért a terhelt gép lassú szála nem buktatja el (#535).
fn kizaras_utan(proba: &mut Proba) -> Result<(), String> {
    crate::munkasok::picasa::kizaras_szalak::bevar()?;
    proba.utem();
    Ok(())
}

/// A már mentett kizárás feloldása után a mappa a képtáron belül marad. A változásnak az OK
/// után, újraindítás nélkül kell visszahoznia a konkrét képet. A választható állapotot valódi
/// egérkattintás állítja be.
fn kizart_keptar_mappa_visszahozasa(allapot: &'static str) -> Result<(), String> {
    kulon_szalon(move |proba| {
        let cel = proba.kizarando.clone();
        let kep = cel.join("kizarando-visszahozott.png");
        let testver_kep = proba.megse_mappa.join("testver-kep.png");
        image::RgbImage::from_pixel(16, 12, image::Rgb([37, 91, 143]))
            .save(&kep)
            .map_err(|hiba| hiba.to_string())?;
        image::RgbImage::from_pixel(16, 12, image::Rgb([143, 91, 37]))
            .save(&testver_kep)
            .map_err(|hiba| hiba.to_string())?;
        let cel_szoveg = cel.to_string_lossy().into_owned();
        fs::write(
            proba.adatmappa.join("watchedfolders.txt"),
            pr_scan::watched::write_watched_folders(std::slice::from_ref(&cel_szoveg)),
        )
        .map_err(|hiba| hiba.to_string())?;
        fs::write(
            proba.adatmappa.join("scanlist.txt"),
            pr_scan::scanlist::write_scan_list(&[], &[], &[]),
        )
        .map_err(|hiba| hiba.to_string())?;
        let mappa = |ut: PathBuf, kep: PathBuf| Mappa {
            nev: ut
                .file_name()
                .unwrap_or_default()
                .to_string_lossy()
                .into_owned(),
            ut,
            fotok: vec![Foto {
                ut: kep,
                meret: 0,
                mtime_ns: 0,
            }],
        };
        proba.racs.mappakezelo_valtozas(
            &proba.app,
            Valtozas::BeolvasottMappak(vec![
                mappa(cel.clone(), kep.clone()),
                mappa(proba.megse_mappa.clone(), testver_kep),
            ]),
        );
        kell(
            racsban_van(proba, &cel) && oldalsav_alatt(proba, &cel),
            "a figyelt almappa nem látszott az eltávolítás előtt",
        )?;

        // A mappa valódi, mentett Keresés mindig állapotból indul. Eltávolítás után ugyanabban az
        // alkalmazásban nyitjuk újra a párbeszédet, majd a beállított keresési móddal mentünk.
        proba.menubol_megnyit(6, "menuToolsFolderManager")?;
        proba.varj("a mappafa betöltésére", |proba| {
            !proba.app.get_mappakezelo_betoltes()
        })?;
        viselkedes::kattints_fasorra(proba, &cel)?;
        kell(
            proba.app.get_mappakezelo_kijelolt_allapot() == "always",
            "a mentett Keresés mindig állapot nem jelent meg induláskor",
        )?;
        proba.kattint_allapot("none");
        proba.varj("az Eltávolítás megerősítésére", |proba| {
            proba.app.get_mappakezelo_modal_tipus() != 0
        })?;
        proba.kattint(
            proba.app.get_mappakezelo_modal_igen_x(),
            proba.app.get_mappakezelo_modal_igen_y(),
        );
        kell(
            proba.app.get_mappakezelo_kijelolt_allapot() == "none",
            "az eltávolítás megerősítése nem állította kizártra a mappát",
        )?;
        proba.kattint(
            proba.app.get_mappakezelo_ok_x(),
            proba.app.get_mappakezelo_ok_y(),
        );
        proba.varj("az Eltávolítás mentésére", |proba| {
            !proba.app.get_mappakezelo_nyitva()
                && !racsban_van(proba, &cel)
                && !oldalsav_alatt(proba, &cel)
        })?;

        proba.menubol_megnyit(6, "menuToolsFolderManager")?;
        proba.varj(
            "az eltávolított mappa állapotának betöltésére",
            |proba| !proba.app.get_mappakezelo_betoltes(),
        )?;
        viselkedes::kattints_fasorra(proba, &cel)?;
        kell(
            proba.app.get_mappakezelo_kijelolt_allapot() == "none",
            "az eltávolítás után a mappa nem a Keresés egyszer állapotból indul",
        )?;
        proba.kattint_allapot(allapot);
        kell(
            proba.app.get_mappakezelo_kijelolt_allapot() == allapot,
            "az állapotválasztó egérkattintása nem érvényesült",
        )?;
        proba.kattint(
            proba.app.get_mappakezelo_ok_x(),
            proba.app.get_mappakezelo_ok_y(),
        );
        proba.varj("a Mappakezelő mentésére", |proba| {
            !proba.app.get_mappakezelo_nyitva()
        })?;

        let hatar = Instant::now() + Duration::from_millis(700);
        while Instant::now() < hatar {
            proba.utem();
            if racsban_van(proba, &cel) && oldalsav_alatt(proba, &cel) {
                let fotok = proba.racs.allapot.borrow().fotok.clone();
                if fotok.iter().any(|foto| foto.ut == kep) {
                    return ismetelt_beolvasas_nem_kettoz(proba, &cel, &kep);
                }
            }
            thread::yield_now();
        }
        Err(format!(
            "az OK után nem jött vissza {} és a képe {} állapotban",
            cel.display(),
            allapot
        ))
    })
}

/// A visszavett szülő beolvasása a már látható almappát is hozza: a rácsban egyszer maradjon.
fn ismetelt_beolvasas_nem_kettoz(proba: &mut Proba, cel: &Path, kep: &Path) -> Result<(), String> {
    let ismetelt = |ut: &Path, kep: &Path| Mappa {
        nev: "ismetelt".to_owned(),
        ut: ut.to_path_buf(),
        fotok: vec![Foto {
            ut: kep.to_path_buf(),
            meret: 0,
            mtime_ns: 0,
        }],
    };
    let testver = proba.megse_mappa.clone();
    let testver_kep = testver.join("testver-kep.png");
    proba.racs.mappakezelo_valtozas(
        &proba.app,
        Valtozas::BeolvasottMappak(vec![ismetelt(&testver, &testver_kep), ismetelt(cel, kep)]),
    );
    let fotok = proba.racs.allapot.borrow().fotok.clone();
    for ut in [kep, testver_kep.as_path()] {
        let db = fotok.iter().filter(|foto| foto.ut == ut).count();
        kell(
            db == 1,
            "az ismételt beolvasás után a kép nem egyszer áll a rácsban",
        )?;
    }
    Ok(())
}

/// A párbeszéd betöltése csak olvassa a mentett figyelési és kizárási gyökereket; önmagában nem
/// írja át azokat.
#[test]
fn a_mappakezelo_puszta_megnyitasa_nem_valtoztatja_meg_a_gyokereket_662() -> Result<(), String> {
    kulon_szalon(|proba| {
        let figyelt_ut = proba.adatmappa.join("watchedfolders.txt");
        let scanlista_ut = proba.adatmappa.join("scanlist.txt");
        let figyelt_elotte = fs::read(&figyelt_ut).map_err(|hiba| hiba.to_string())?;
        let scanlista_elotte = fs::read(&scanlista_ut).ok();

        proba.menubol_megnyit(6, "menuToolsFolderManager")?;
        proba.varj("a mappafa betöltésére", |proba| {
            !proba.app.get_mappakezelo_betoltes()
        })?;

        let figyelt_utana = fs::read(&figyelt_ut).map_err(|hiba| hiba.to_string())?;
        let scanlista_utana = fs::read(&scanlista_ut).ok();
        kell(
            figyelt_utana == figyelt_elotte && scanlista_utana == scanlista_elotte,
            "a párbeszéd megnyitása módosította a mentett gyökereket",
        )
    })
}

#[test]
fn a_kizart_keptaron_beluli_figyelt_mappa_mindig_allapottal_visszajon_662() -> Result<(), String> {
    kizart_keptar_mappa_visszahozasa("always")
}

#[test]
fn a_kizart_keptaron_beluli_figyelt_mappa_egyszer_allapottal_visszajon_662() -> Result<(), String> {
    kizart_keptar_mappa_visszahozasa("once")
}

/// Az újraindított program rácsa, keresési találatai és az index tartalma a kizárt névre.
fn ujrainditas_utan(
    gyoker: PathBuf,
    adatmappa: PathBuf,
) -> Result<(Vec<PathBuf>, usize, Vec<PathBuf>), String> {
    let (_ablak, app) = crate::ures_allapot::tesztek::probaablak()?;
    let mut racs = crate::felulet::Kezelo::teszt_uj(
        &app,
        gyoker.clone(),
        adatmappa.clone(),
        Default::default(),
        vec![gyoker.to_string_lossy().into_owned()],
    );
    racs.inditsd_a_keresot(&app, &adatmappa);
    crate::munkasok::indit_indulo_beolvasas_nezetre(
        gyoker.clone(),
        adatmappa.clone(),
        adatmappa.join("arcok.tsv"),
        racs.eredmeny_kuldo().clone(),
    );
    racs.varj_indulora(&app, Duration::from_secs(20))?;
    let fotok = racs
        .allapot
        .borrow()
        .fotok
        .iter()
        .map(|foto| foto.ut.clone())
        .collect();
    racs.keress(&app, "kizarando");
    racs.varj_keresesre(&app, Duration::from_secs(15))?;
    let talalat_db = racs.allapot.borrow().lathato_db();
    Ok((fotok, talalat_db, index_utak(&adatmappa, "kizarando")?))
}

#[test]
fn az_egeres_kizaras_a_racsbol_az_indexbol_es_az_oldalsavbol_is_eltunteti_a_kepeket(
) -> Result<(), String> {
    kulon_szalon(|proba| {
        indulo_beolvasas(proba)?;
        let kizarando = proba.kizarando.clone();
        let alfa = kizarando.join("alfa");
        let marado_kep = proba.megse_mappa.join("marado-egyedi.jpg");

        kell(
            keres_es_var(proba, "kizarando")? == 2,
            "a kizárandó mappa és alfájának képe nem jelent meg induláskor a találatok között",
        )?;
        let kezdeti = index_utak(&proba.adatmappa, "kizarando")?;
        kell(
            kezdeti.iter().any(|ut| ut.starts_with(&alfa))
                && kezdeti
                    .iter()
                    .any(|ut| ut.parent() == Some(kizarando.as_path())),
            "az index kizárás előtt nem tartalmazta a kizárandó képeket",
        )?;
        kell(
            oldalsav_alatt(proba, &kizarando),
            "a kizárandó mappa induláskor nem látszott az oldalsávban",
        )?;

        kizaras_egerrel(proba, &kizarando)?;

        // az oldalsáv a mentéskor szűr; a figyelő következő köre még nem járt le, így ez a szűrő
        // állítása, nem az újraolvasásé
        kell(
            !oldalsav_alatt(proba, &kizarando),
            "a kizárt mappa vagy alfája az oldalsávban maradt",
        )?;
        kell(
            proba.oldalsavban_latszik(&proba.megse_mappa),
            "a kizárás a megmaradó mappát is eltüntette az oldalsávból",
        )?;
        kizaras_utan(proba)?;
        kell(
            !racsban_van(proba, &proba.kizarando),
            "a kizárás után a kizárt mappa képe a rácsban maradt",
        )?;
        kell(
            racsban_van(proba, &proba.megse_mappa),
            "a kizárás a megmaradó mappa képét is eltávolította a rácsból",
        )?;

        // a rácsra szűrt keresés csak kiegészítés; az állítás az index közvetlen lekérdezése
        kell(
            keres_es_var(proba, "kizarando")? == 0,
            "a kizárt mappa képe keresési találatként látható maradt",
        )?;
        let index = index_utak(&proba.adatmappa, "kizarando")?;
        kell(
            index.iter().all(|ut| !ut.starts_with(&kizarando)),
            "az index a kizárás után is visszaadja a kizárt mappa vagy alfája képét",
        )?;
        kell(
            index_utak(&proba.adatmappa, "marado")?.contains(&marado_kep),
            "a kizárás a megmaradó mappa képét az indexből is kivette",
        )?;

        let (gyoker, adatmappa) = (proba.gyoker.clone(), proba.adatmappa.clone());
        let (fotok, talalat_db, index) = thread::spawn(move || ujrainditas_utan(gyoker, adatmappa))
            .join()
            .map_err(|_| "az újraindított próbaszál pánikolt".to_owned())??;
        kell(
            fotok.iter().all(|ut| !ut.starts_with(&kizarando)),
            "újraindítás után a kizárt mappa vagy alfája képe visszakerült a rácsba",
        )?;
        kell(
            talalat_db == 0 && index.iter().all(|ut| !ut.starts_with(&kizarando)),
            "újraindítás után a kizárt mappa képe keresési találatként vagy az indexben megjelent",
        )
    })
}

#[cfg(unix)]
#[test]
fn a_symlink_gyokeru_mappakezelo_kanonikus_kizarast_ment() -> Result<(), String> {
    thread::spawn(|| {
        let mut proba = Proba::uj_indexelt_symlinkes_gyokerrel()?;
        indulo_beolvasas(&mut proba)?;
        figyelokorok_alatt(&mut proba, Duration::from_millis(2500));
        let kizarando = proba.kizarando.clone();
        kell(
            racsban_van(&proba, &kizarando),
            "a szimbolikus gyökerű képtár kizárandó képe nem jelent meg induláskor",
        )?;
        kell(
            oldalsav_alatt(&proba, &kizarando),
            "a kizárandó mappa induláskor nem látszott az oldalsávban a feloldott úton",
        )?;

        kizaras_egerrel(&mut proba, &kizarando)?;

        // a Mappakezelő feloldott utat ment, a gyökér link: az oldalsáv szűrése a mentéskor
        // azonnal érvényesül, a figyelő következő köre előtt
        kell(
            !oldalsav_alatt(&proba, &kizarando),
            "a feloldott úton mentett kizárás után a kizárt mappa az oldalsávban maradt",
        )?;
        kizaras_utan(&mut proba)?;
        kell(
            !racsban_van(&proba, &proba.kizarando),
            "a szimbolikus gyökerű rács nem frissült a kizárás után",
        )?;

        let scanlista = crate::beallitas_tar::scanlista_beolvas(&proba.adatmappa);
        let mentett = scanlista
            .excluded
            .iter()
            .map(PathBuf::from)
            .collect::<Vec<_>>();
        kell(
            mentett.iter().any(|ut| ut == &kizarando),
            "a symlinkes gyökér alatt a Mappakezelő nem a feloldott kizárási utat mentette",
        )?;
        kell(
            mentett.iter().all(|ut| !ut.starts_with(&proba.gyoker)),
            "a scanlist kizárása a szimbolikus link útvonalát tartalmazza",
        )?;

        keres_es_var(&mut proba, "kizarando")?;
        let index = index_utak(&proba.adatmappa, "kizarando")?;
        kell(
            index.iter().all(|ut| !ut.starts_with(&kizarando)),
            "a kanonikus kizárás után az index visszaadta a kizárt képet",
        )?;
        kell(
            index_utak(&proba.adatmappa, "marado")?
                .contains(&proba.megse_mappa.join("marado-egyedi.jpg")),
            "a kanonikus kizárás a megmaradó mappa képét is kivette az indexből",
        )
    })
    .join()
    .map_err(|_| "a szimbolikus gyökerű Mappakezelő-próbaszála pánikolt".to_owned())?
}

/// A PicasaPy az üres bejárás után megtartja a korábbi indexet (védelem a leválasztott meghajtó
/// ellen). Ha a kizárt ág a képtár egyetlen képes része, a rács és az index megmarad. A tiltás
/// negatív állítás, ezért a teszt több figyelőkörön át vár.
#[cfg(unix)]
#[test]
fn uresre_kizaro_symlink_gyoker_eseten_megmarad_a_regi_rac_es_index() -> Result<(), String> {
    thread::spawn(|| {
        let mut proba = Proba::uj_indexelt_symlinkes_gyokerrel()?;
        std::fs::remove_dir_all(&proba.megse_mappa).map_err(|hiba| hiba.to_string())?;
        indulo_beolvasas(&mut proba)?;
        let kizarando = proba.kizarando.clone();
        let kep = kizarando.join("kizarando-egyedi.jpg");
        kell(
            racsban_van(&proba, &kep),
            "a kizárandó gyökérképe nem szerepelt az induló rácsban",
        )?;

        kizaras_egerrel(&mut proba, &kizarando)?;
        kizaras_utan(&mut proba)?;

        figyelokorok_alatt(&mut proba, Duration::from_secs(4));
        kell(
            racsban_van(&proba, &kep) && racsban_van(&proba, &kizarando.join("alfa")),
            "az üresre kizáró beállítás kiürítette a rácsot",
        )?;
        keres_es_var(&mut proba, "kizarando")?;
        kell(
            index_utak(&proba.adatmappa, "kizarando")?.contains(&kep),
            "az üresre bejárt symlink-gyökér kizárása törölte a korábbi indexet",
        )
    })
    .join()
    .map_err(|_| "az üres symlink-gyökér próbaszála pánikolt".to_owned())?
}

/// Az Albumok szakasz sorának közepe az oldalsávban: 22 px-es sorok a menüsor (29) és az
/// eszköztár (35) alatt, a szakasz fejléce után, mint az Albumok szakasz saját tesztjében.
fn album_pont(proba: &Proba, token: &str) -> Result<(f32, f32), String> {
    const SOR_MAGASSAG: f32 = 22.0;
    const OLDALSAV_TETEJE: f32 = 29.0 + 35.0;
    let modell = proba.app.get_albumok();
    let index = (0..modell.row_count())
        .filter_map(|index| modell.row_data(index))
        .position(|elem| elem.token == token)
        .ok_or_else(|| format!("hiányzó album a felületen: {token}"))?;
    Ok((80.0, OLDALSAV_TETEJE + SOR_MAGASSAG * (index as f32 + 1.5)))
}

/// Egy mappasor közepe az oldalsávban (a Mappák fejléc alatt, 22 px-es sorokkal).
fn mappa_pont(proba: &Proba, mappa: &Path) -> Result<(f32, f32), String> {
    const SOR_MAGASSAG: f32 = 22.0;
    let lista = proba.racs.oldalsav_lista();
    let index = (0..lista.row_count())
        .filter_map(|index| lista.row_data(index))
        .position(|sor| sor.ut.as_str() == mappa.to_string_lossy())
        .ok_or_else(|| format!("hiányzó mappa az oldalsávban: {}", mappa.display()))?;
    Ok((
        80.0,
        proba.app.get_mappafejlec_y() + SOR_MAGASSAG * (index as f32 + 1.5),
    ))
}

/// Egy `.picasa.ini`, amely az `alb-kiz` albumba teszi a megadott képet.
fn album_tagsag_ini(kep: &str) -> String {
    format!("[.album:alb-kiz]\nname=Kizárás\ntoken=alb-kiz\n[{kep}]\nalbums=alb-kiz\n")
}

/// Az album két mappából álló tagsága (a kizárandó és a megmaradó mappa egy-egy képe), és egy
/// harmadik mappa, amely nincs az albumban; visszaadja ennek az útját.
fn album_tagsagot_keszit(proba: &Proba) -> Result<PathBuf, String> {
    let kivul = proba.gyoker.join("albumon-kivul");
    std::fs::create_dir_all(&kivul).map_err(|hiba| hiba.to_string())?;
    std::fs::write(kivul.join("kivul-egyedi.jpg"), b"kep").map_err(|hiba| hiba.to_string())?;
    for (mappa, kep) in [
        (&proba.kizarando, "kizarando-egyedi.jpg"),
        (&proba.megse_mappa, "marado-egyedi.jpg"),
    ] {
        std::fs::write(mappa.join(".picasa.ini"), album_tagsag_ini(kep))
            .map_err(|hiba| hiba.to_string())?;
    }
    Ok(kivul)
}

/// Album nézetben a rács az album részhalmaza, a teljes képtár félre van téve. A Mappakezelőben
/// mentett kizárás után a félretett képtárnak kell frissülnie: az album rácsa nem mutat kizárt
/// képet, az albumon kívüli, nem kizárt mappa pedig a könyvtárnézetbe lépve is megvan.
#[test]
fn album_nezetben_a_kizaras_utan_megmarad_az_albumon_kivuli_mappa() -> Result<(), String> {
    kulon_szalon(|proba| {
        let kivul_mappa = album_tagsagot_keszit(proba)?;
        let kizarando = proba.kizarando.clone();
        indulo_beolvasas(proba)?;
        proba.varj("az album megjelenésére az oldalsávban", |proba| {
            album_pont(proba, "alb-kiz").is_ok()
        })?;
        let (x, y) = album_pont(proba, "alb-kiz")?;
        proba.kattint(x, y);
        proba.varj("az album rácsára", |proba| {
            proba.app.get_aktiv_album() == "alb-kiz"
        })?;
        kell(
            racsban_van(proba, &proba.kizarando) && racsban_van(proba, &proba.megse_mappa),
            "az album rácsa nem a két tag képét mutatja",
        )?;
        kell(
            !racsban_van(proba, &kivul_mappa),
            "az album rácsában az albumon kívüli mappa képe látszik",
        )?;

        kizaras_egerrel(proba, &kizarando)?;

        kizaras_utan(proba)?;
        kell(
            !racsban_van(proba, &proba.kizarando),
            "a kizárás után a kizárt mappa képe az album rácsában maradt",
        )?;
        kell(
            proba.app.get_aktiv_album() == "alb-kiz",
            "a kizárás kidobott az album nézetből",
        )?;
        kell(
            racsban_van(proba, &proba.megse_mappa),
            "a kizárás az album megmaradó tagját is eltávolította a rácsból",
        )?;
        kell(
            !racsban_van(proba, &kivul_mappa),
            "a kizárás után az album rácsába az albumon kívüli mappa képe került",
        )?;
        kell(
            proba.oldalsavban_latszik(&kivul_mappa) && !oldalsav_alatt(proba, &kizarando),
            "az albumon kívüli mappa kiesett az oldalsávból, vagy a kizárt mappa maradt",
        )?;

        let (x, y) = mappa_pont(proba, &kivul_mappa)?;
        proba.kattint(x, y);
        proba.varj("a visszalépésre a könyvtárnézetbe", |proba| {
            proba.app.get_aktiv_album() == ""
        })?;
        kell(
            racsban_van(proba, &kivul_mappa) && racsban_van(proba, &proba.megse_mappa),
            "a könyvtárnézetből eltűnt az albumon kívüli, nem kizárt mappa vagy a megmaradó mappa",
        )?;
        kell(
            !racsban_van(proba, &proba.kizarando),
            "a kizárt mappa képe a könyvtárnézetbe lépve visszakerült a rácsba",
        )?;
        kell(
            // a keresőszóban a kötőjel utáni szó kizárást jelentene, ezért egyszavas keresés
            keres_es_var(proba, "kivul")? == 1,
            "az albumon kívüli, nem kizárt mappa képe nem található a kereséssel",
        )
    })
}

/// A képtáron kívüli, egyszer keresett mappa képei nem a figyelőből, hanem a Mappakezelő
/// `BeolvasottMappak` útján kerülnek a rácsba; a kizárás után onnan is el kell tűnniük.
#[test]
fn az_egyszer_keresett_kizaras_utan_a_racsbol_az_indexbol_es_az_oldalsavbol_is_eltunnek_a_kepek(
) -> Result<(), String> {
    thread::spawn(|| {
        let mut proba = Proba::uj_indexelt_kulso_faval()?;
        let egyszeri = proba.kulso.join("kereses-egyszer");
        let kizart = egyszeri.join("kizarando");
        let alatta = kizart.join("alfia");
        let marado = egyszeri.join("marado");
        let mappak = [
            (kizart.clone(), "kizarando-egyedi.jpg"),
            (alatta.clone(), "kizarando-alfa.jpg"),
            (marado.clone(), "marado.jpg"),
        ];
        for (mappa, kep) in &mappak {
            std::fs::create_dir_all(mappa).map_err(|hiba| hiba.to_string())?;
            std::fs::write(mappa.join(kep), b"kep").map_err(|hiba| hiba.to_string())?;
        }
        let scanlista = pr_scan::scanlist::write_scan_list(
            &[egyszeri.to_string_lossy().into_owned()],
            &[],
            &[],
        );
        std::fs::write(proba.adatmappa.join("scanlist.txt"), scanlista)
            .map_err(|hiba| hiba.to_string())?;
        indulo_beolvasas(&mut proba)?;

        let beolvasott = mappak
            .iter()
            .map(|(ut, kep)| Mappa {
                nev: ut
                    .file_name()
                    .unwrap_or_default()
                    .to_string_lossy()
                    .into_owned(),
                ut: ut.clone(),
                fotok: vec![Foto {
                    ut: ut.join(kep),
                    meret: 3,
                    mtime_ns: 0,
                }],
            })
            .collect::<Vec<_>>();
        proba
            .racs
            .mappakezelo_valtozas(&proba.app, Valtozas::BeolvasottMappak(beolvasott));
        proba.varj("az egyszeri mappa rácsba kerülésére", |proba| {
            racsban_van(proba, &kizart) && racsban_van(proba, &marado)
        })?;

        // a Keresés egyszer nem a figyelőn át indexel: az indexet a PicasaPy módjára töltjük
        let pillanatkep = proba.racs.allapot.borrow().konyvtar_pillanatkep();
        let mut index =
            pr_index::Index::megnyit(&proba.adatmappa.join(crate::munkasok::INDEX_FAJL))
                .map_err(|hiba| hiba.to_string())?;
        index
            .frissit(&pillanatkep)
            .map_err(|hiba| hiba.to_string())?;
        drop(index);
        kell(
            index_utak(&proba.adatmappa, "kizarando")?
                .iter()
                .any(|ut| ut.starts_with(&alatta)),
            "az egyszer keresett mappa képei kizárás előtt nem voltak az indexben",
        )?;

        kizaras_egerrel(&mut proba, &kizart)?;

        kizaras_utan(&mut proba)?;
        kell(
            !racsban_van(&proba, &kizart),
            "az egyszeri kizárás után a kizárt mappa képe a rácsban maradt",
        )?;
        kell(
            racsban_van(&proba, &marado),
            "az egyszeri kizárás a megmaradó mappa képét is eltávolította a rácsból",
        )?;
        kell(
            !oldalsav_alatt(&proba, &kizart),
            "az egyszer keresett kizárt mappa vagy alfája az oldalsávban maradt",
        )?;
        keres_es_var(&mut proba, "kizarando")?;
        let index = index_utak(&proba.adatmappa, "kizarando")?;
        kell(
            index.iter().all(|ut| !ut.starts_with(&kizart)),
            "a közvetlen indexkeresés visszaadta a kizárt mappa vagy alfája képét",
        )?;
        kell(
            index_utak(&proba.adatmappa, "marado")?.contains(&marado.join("marado.jpg")),
            "az egyszeri kizárás a megmaradó mappa képét az indexből is kivette",
        )
    })
    .join()
    .map_err(|_| "az egyszeri kizárás próbaszála pánikolt".to_owned())?
}
