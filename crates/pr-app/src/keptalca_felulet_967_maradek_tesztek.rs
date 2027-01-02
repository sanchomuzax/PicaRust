//! A fénycsík, a kereső Escape-je és a húzás megszakításának próbái (#967).
use super::*;

fn huzas_mozog(proba: &Proba, pont: (f32, f32)) {
    let position = LogicalPosition::new(pont.0, pont.1);
    proba
        .app
        .window()
        .dispatch_event(WindowEvent::PointerMoved { position });
}
/// A felengedés utáni eseményeket megvárja, a megszakított húzás nem ejthet (#967).
fn felengedes_utan_nem_ejt(proba: &mut Proba) {
    for _ in 0..50 {
        lep(proba);
        assert_ne!(
            proba.app.global::<AthelyezesAllapot>().get_lap(),
            AthelyezesLap::UjMappa,
            "a megszakított húzás új albumot nyitott"
        );
        std::thread::sleep(Duration::from_millis(20));
    }
}
/// Escape a célkiemelés fölött: kiemelés el, húzás nem indul újra, nem ejt (#967).
fn escape_megszakit(proba: &mut Proba) -> Result<(), String> {
    assert!(uj_album_cel(&proba.app), "húzás közben nincs célkiemelés");
    let talca_elotte = talca_utak();
    // a mappasor fölött valódi kiemelés áll, nem üres az állítás (#967)
    let (_, mappa_pont) = mappasor(proba, "album")?;
    huzas_mozog(proba, mappa_pont);
    assert!(
        proba.app.global::<AthelyezesAllapot>().get_cel_sor() >= 0,
        "nincs mappasor kiemelés"
    );
    proba.billentyu(Key::Escape);
    assert!(
        !uj_album_cel(&proba.app),
        "az Escape után megmaradt a kiemelés"
    );
    assert_eq!(
        proba.app.global::<AthelyezesAllapot>().get_cel_sor(),
        -1,
        "mappasor kiemelés maradt"
    );
    assert!(
        !proba.app.global::<AthelyezesAllapot>().get_huzas(),
        "az Escape után fut tovább a húzás"
    );
    huzas_mozog(proba, (UJ_ALBUM_CEL.0 + 4.0, UJ_ALBUM_CEL.1));
    assert!(!uj_album_cel(&proba.app), "a megszakított húzás újraindult");
    egeresemeny(&proba.app, UJ_ALBUM_CEL, PointerEventButton::Left, false);
    felengedes_utan_nem_ejt(proba);
    assert_eq!(talca_elotte.len(), 1, "húzás előtt a kép a tálcán áll");
    assert_eq!(talca_utak(), talca_elotte, "a megszakítás a tálcához nyúlt");
    Ok(())
}
fn escape_utan_uj_huzas(
    proba: &mut Proba,
    kezdo: (f32, f32),
    fajl: &std::path::Path,
) -> Result<(), String> {
    proba.menut_rajzol();
    egeresemeny(&proba.app, kezdo, PointerEventButton::Left, true);
    huzas_mozog(proba, (120.0, 400.0));
    huzas_mozog(proba, UJ_ALBUM_CEL);
    escape_megszakit(proba)?;
    proba.menut_rajzol();
    egeresemeny(&proba.app, kezdo, PointerEventButton::Left, true);
    huzas_mozog(proba, (120.0, 400.0));
    huzas_mozog(proba, UJ_ALBUM_CEL);
    assert!(uj_album_cel(&proba.app), "az új húzás nem indult el");
    egeresemeny(&proba.app, UJ_ALBUM_CEL, PointerEventButton::Left, false);
    uj_album_tagjai(proba, fajl, 1)
}

fn feny_felvillan(proba: &mut Proba, nev: &str) -> Result<(), String> {
    let aktiv_hatarido = Instant::now() + Duration::from_secs(3);
    while !proba.app.global::<KeptalcaAllapot>().get_hatter_munka() {
        if Instant::now() >= aktiv_hatarido {
            return Err(format!("a fénycsík nem indult el: {nev}"));
        }
        lep(proba);
        std::thread::sleep(Duration::from_millis(10));
    }
    Ok(())
}

fn feny_eltunik(proba: &mut Proba, nev: &str) -> Result<(), String> {
    let leallas_hatarido = Instant::now() + Duration::from_secs(3);
    while proba.app.global::<KeptalcaAllapot>().get_hatter_munka() {
        if Instant::now() >= leallas_hatarido {
            return Err(format!("a fénycsík nem állt le: {nev}"));
        }
        // a Proba nem futtat bélyegkép-dekódolót, ezért az újrakeresett bélyegképet itt adjuk át
        belyegkepek_megjottek(proba)?;
        while proba.kezelo.munkak.hossz() > 0 {
            let _ = proba.kezelo.munkak.kivesz();
        }
        slint::platform::update_timers_and_animations();
        lep(proba);
        std::thread::sleep(Duration::from_millis(10));
    }
    Ok(())
}

fn feny_forras(
    proba: &mut Proba,
    nev: &str,
    mut allapot: impl FnMut(&mut Proba, bool),
) -> Result<bool, String> {
    allapot(proba, true);
    if feny_felvillan(proba, nev).is_err() {
        allapot(proba, false);
        return Ok(false);
    }
    allapot(proba, false);
    feny_eltunik(proba, nev)?;
    Ok(true)
}

fn valodi_mentes_pad(
    nev: &str,
) -> Result<(Proba, crate::athelyezes::tesztek::Tar, PathBuf), String> {
    use crate::athelyezes::tesztek::{ir, Tar};
    use crate::kepernyokep::picasapy_referencia_fajl;
    let tar = Tar::uj(nev)?;
    let lib = tar.mappa("keptar")?;
    let mappa = lib.join("Nyári képek");
    let bemenet = picasapy_referencia_fajl("picasapy-mentes-872/bemenet.jpg")?;
    let jpg = std::fs::read(bemenet).map_err(|h| h.to_string())?;
    ir(&mappa.join("kep.jpg"), &jpg)?;
    ir(&mappa.join(".picasa.ini"), b"[kep.jpg]\nfilters=sepia=1;\n")?;
    let mut proba = Proba::uj_szerkesztovel(680, None)?;
    proba.kezelo.gyoker = lib.clone();
    let mut uj = crate::racsmodell::Allapot::uj(4, std::sync::Arc::clone(&proba.kezelo.munkak));
    uj.hozzaad(
        Mappa {
            ut: mappa.clone(),
            nev: "Nyári képek".into(),
            fotok: vec![Foto {
                ut: mappa.join("kep.jpg"),
                meret: 1,
                mtime_ns: 0,
            }],
        },
        1,
    );
    *proba.kezelo.allapot.borrow_mut() = uj;
    proba.kezelo.modell.ujraepit();
    belyegkepek_megjottek(&mut proba)?;
    while proba.kezelo.munkak.hossz() > 0 {
        let _ = proba.kezelo.munkak.kivesz();
    }
    lep(&mut proba);
    Ok((proba, tar, mappa))
}

#[test]
fn a_fenycsik_a_hianyzo_hattermunkakat_es_az_indulast_is_koveti() -> Result<(), String> {
    let mut proba = Proba::uj(680)?;
    belyegkepek_megjottek(&mut proba)?;
    while proba.kezelo.munkak.hossz() > 0 {
        let _ = proba.kezelo.munkak.kivesz();
    }
    lep(&mut proba);
    let mut hianyzo = Vec::new();
    crate::felulet::csoportos_szerkesztes_felulet::teszt_munka_fut_beallit(false);
    if !feny_forras(&mut proba, "induló betöltés", |proba, fut| {
        proba.kezelo.indulo.kesz = !fut;
    })? {
        hianyzo.push("induló betöltés");
    }
    if !feny_forras(&mut proba, "importálás", |proba, fut| {
        proba
            .app
            .global::<ImportalasAllapot>()
            .set_importalas_fut(fut);
    })? {
        hianyzo.push("importálás");
    }
    if !feny_forras(&mut proba, "importforrás beolvasása", |proba, fut| {
        proba
            .app
            .global::<ImportalasAllapot>()
            .set_beolvasas_fut(fut);
    })? {
        hianyzo.push("importforrás beolvasása");
    }
    if !feny_forras(&mut proba, "csoportos szerkesztés", |_, fut| {
        crate::felulet::csoportos_szerkesztes_felulet::teszt_munka_fut_beallit(fut);
        assert_eq!(
            crate::felulet::csoportos_szerkesztes_felulet::munka_fut(),
            fut
        );
    })? {
        hianyzo.push("csoportos szerkesztés");
    }
    if !feny_forras(&mut proba, "duplikátumkeresés", |proba, fut| {
        proba
            .app
            .global::<DuplikatumAllapot>()
            .set_keres_folyamatban(fut);
    })? {
        hianyzo.push("duplikátumkeresés");
    }
    let mut export = Some(crate::exportalas::uj_leallitas_jelzo());
    if !feny_forras(&mut proba, "exportálás", |_, fut| {
        if !fut {
            drop(export.take());
        }
    })? {
        hianyzo.push("exportálás");
    }
    if !feny_forras(&mut proba, "weboldal készítése", |proba, fut| {
        proba
            .app
            .global::<crate::WebExportAllapot>()
            .set_futasban(fut);
    })? {
        hianyzo.push("weboldal készítése");
    }
    if !feny_forras(&mut proba, "kollázs készítése", |proba, fut| {
        proba.app.set_kollazs_keszul(fut);
    })? {
        hianyzo.push("kollázs készítése");
    }
    if !hianyzo.is_empty() {
        return Err(format!(
            "a fénycsík nem követi ezeket: {}",
            hianyzo.join(", ")
        ));
    }

    // Valódi Mentés és Visszaállítás (mentes-eredeti szál), valamint Mentés másként (mentes-masolat)
    // külön szálon, mert a Slint tesztplatformja szálanként egyszer indítható (#967)
    std::thread::spawn(|| -> Result<(), String> {
        let (mut m_proba, _m_tar, m_mappa) = valodi_mentes_pad("967-mentes-valodi")?;
        m_proba.kep_kattintas(0, &[])?;
        let (indult_ki, indult_be) = std::sync::mpsc::channel();
        let (enged_ki, enged_be) = std::sync::mpsc::channel();
        m_proba
            ._mentes
            .as_ref()
            .ok_or("nincs mentési őrző")?
            .2
            .teszt_kaput_beallit(indult_ki, enged_be);
        m_proba.app.global::<crate::MentesAllapot>().invoke_kerve();
        let hatar = Instant::now() + Duration::from_secs(3);
        while m_proba.app.global::<crate::MentesAllapot>().get_parbeszed() != 1 {
            if Instant::now() >= hatar {
                return Err("a Mentés kérdésablaka nem nyílt meg".into());
            }
            slint::platform::update_timers_and_animations();
            lep(&mut m_proba);
            std::thread::sleep(Duration::from_millis(10));
        }
        m_proba
            .app
            .global::<crate::MentesAllapot>()
            .invoke_valasz(true, false);
        indult_be
            .recv_timeout(Duration::from_secs(2))
            .map_err(|h| format!("a mentes-eredeti szál nem indult el: {h}"))?;
        feny_felvillan(&mut m_proba, "valódi Mentés")?;
        let _ = enged_ki.send(());
        feny_eltunik(&mut m_proba, "valódi Mentés")?;
        assert!(
            m_mappa.join(".picasaoriginals").join("kep.jpg").is_file(),
            "a valódi Mentés nem készített eredeti másolatot"
        );

        // Valódi Eredeti visszaállítása (mentes-eredeti szál)
        let (v_indult_ki, v_indult_be) = std::sync::mpsc::channel();
        let (v_enged_ki, v_enged_be) = std::sync::mpsc::channel();
        m_proba
            ._mentes
            .as_ref()
            .ok_or("nincs mentési őrző")?
            .2
            .teszt_kaput_beallit(v_indult_ki, v_enged_be);
        m_proba
            .app
            .global::<crate::MentesAllapot>()
            .invoke_vissza_kerve();
        lep(&mut m_proba);
        m_proba
            .app
            .global::<crate::MentesAllapot>()
            .invoke_vissza_valasz(1);
        let v_hatar = Instant::now() + Duration::from_secs(3);
        while v_indult_be.try_recv().is_err() {
            if Instant::now() >= v_hatar {
                return Err("a visszaállítás szála nem indult el".into());
            }
            slint::platform::update_timers_and_animations();
            lep(&mut m_proba);
            std::thread::sleep(Duration::from_millis(15));
        }
        feny_felvillan(&mut m_proba, "valódi Visszaállítás")?;
        let _ = v_enged_ki.send(());
        feny_eltunik(&mut m_proba, "valódi Visszaállítás")?;

        // Valódi Mentés másként (mentes-masolat szál)
        let (s_indult_ki, s_indult_be) = std::sync::mpsc::channel();
        let (s_enged_ki, s_enged_be) = std::sync::mpsc::channel();
        let cel_kep = m_mappa.join("masolat.jpg");
        let cel_v = cel_kep.clone();
        let mento_zar = std::sync::Mutex::new(Some((s_indult_ki, s_enged_be)));
        let _masolat_orzo = crate::mentes_masolat::bekot_mentovel(
            &m_proba.app,
            &m_proba.kezelo.allapot,
            std::sync::Arc::new(move |_| Ok(Some(cel_v.clone()))),
            std::sync::Arc::new(move |forras, cel| {
                if let Ok(mut g) = mento_zar.lock() {
                    if let Some((ki, be)) = g.take() {
                        let _ = ki.send(());
                        let _ = be.recv();
                    }
                }
                let cel = cel.ok_or(crate::mentes_masolat::MentesHiba::Lemez)?;
                std::fs::copy(forras, cel).map_err(|_| crate::mentes_masolat::MentesHiba::Lemez)?;
                Ok(cel.to_path_buf())
            }),
        );
        m_proba
            .app
            .global::<MenuAllapot>()
            .invoke_mentes_kerve(true);
        s_indult_be
            .recv_timeout(Duration::from_secs(2))
            .map_err(|h| format!("a mentes-masolat szál nem indult el: {h}"))?;
        feny_felvillan(&mut m_proba, "valódi Mentés másként")?;
        let _ = s_enged_ki.send(());
        feny_eltunik(&mut m_proba, "valódi Mentés másként")?;
        assert!(cel_kep.is_file(), "a Mentés másként nem írt fájlt");
        Ok(())
    })
    .join()
    .map_err(|_| "a mentés próbaszála összeomlott".to_owned())??;

    // A PicasaPy `moveFolder` nem jelentkezik be a foglaltság-nyilvántartásba, ezért a mappa
    // áthelyezése és a célmappa választása közben itt sincs fénycsík
    std::thread::spawn(|| -> Result<(), String> {
        let (mut a_proba, a_tar, a_forras) = valodi_mentes_pad("967-mappa-valodi")?;
        let cel_szulo = a_tar.mappa("cel_szulo")?;
        let cel_v = cel_szulo.clone();
        a_proba
            .kezelo
            .athelyezes
            .teszt_mappa_valaszto(std::sync::Arc::new(move |_, _| Ok(Some(cel_v.clone()))));
        let (a_enged_ki, a_felold_be) = std::sync::mpsc::channel();
        let (a_elert_ki, a_elert_be) = std::sync::mpsc::channel();
        a_proba
            .kezelo
            .szerkeszto_munkas
            .as_ref()
            .ok_or("nincs szerkesztő munkás")?
            .kapu()
            .teszt_zaras_utan_megall(a_felold_be, a_elert_ki);
        a_proba
            .kezelo
            .felulet_ki
            .send(
                crate::felulet::racs_felulet::FeluletiEsemeny::MappaAthelyezesKerelem(
                    a_forras.clone(),
                ),
            )
            .map_err(|h| h.to_string())?;
        let a_hatar = Instant::now() + Duration::from_secs(3);
        while a_elert_be.try_recv().is_err() {
            if Instant::now() >= a_hatar {
                return Err("a valódi mappaáthelyezés nem érte el a kaput".into());
            }
            lep(&mut a_proba);
            std::thread::sleep(Duration::from_millis(10));
        }
        let veg = Instant::now() + Duration::from_millis(600);
        while Instant::now() < veg {
            lep(&mut a_proba);
            assert!(
                !a_proba.app.global::<KeptalcaAllapot>().get_hatter_munka(),
                "a mappa áthelyezése nem adhat fénycsíkot"
            );
            std::thread::sleep(Duration::from_millis(20));
        }
        let _ = a_enged_ki.send(());
        let hatar = Instant::now() + Duration::from_secs(10);
        while !cel_szulo.join("Nyári képek").is_dir() {
            if Instant::now() >= hatar {
                return Err("a valódi mappaáthelyezés nem mozgatta át a mappát".into());
            }
            lep(&mut a_proba);
            std::thread::sleep(Duration::from_millis(10));
        }
        Ok(())
    })
    .join()
    .map_err(|_| "az áthelyezés próbaszála összeomlott".to_owned())??;
    Ok(())
}

#[test]
fn a_picasapyban_nem_jelzo_muveletek_nem_adnak_fenycsikot() -> Result<(), String> {
    let (mut proba, _tar, mappa) = valodi_mentes_pad("967-ellenproba")?;
    let (enged_ki, enged_be) = std::sync::mpsc::channel();
    let (indult_ki, indult_be) = std::sync::mpsc::channel();
    let munkas = proba
        .kezelo
        .szerkeszto_munkas
        .as_ref()
        .ok_or("nincs szerkesztő munkás")?
        .clone();
    munkas.teszt_mentes_kaput_beallit(enged_be, indult_ki);
    let foto = Foto {
        ut: mappa.join("kep.jpg"),
        meret: 1,
        mtime_ns: 0,
    };
    assert!(munkas.mentes(0, &foto, 1, "sepia=1;".into(), None));
    indult_be
        .recv_timeout(Duration::from_secs(2))
        .map_err(|h| h.to_string())?;
    let veg = Instant::now() + Duration::from_millis(400);
    while Instant::now() < veg {
        lep(&mut proba);
        assert!(
            !proba.app.global::<KeptalcaAllapot>().get_hatter_munka(),
            "a szerkesztő .picasa.ini-sora nem adhat fénycsíkot"
        );
        std::thread::sleep(Duration::from_millis(20));
    }
    let _ = enged_ki.send(());
    let _ = munkas.varj_kilepeskor(Duration::from_secs(2));

    // A csoportos forgatás, tükrözés és csillagozás a PicasaPy-ban sem jelentkezik be
    let ki = proba.kezelo.felulet_ki.clone();
    let _orzo = crate::felulet::csoportos_szerkesztes_felulet::bekot(
        &proba.app,
        &proba.kezelo.allapot,
        ki,
        &mappa,
    );
    proba.kep_kattintas(0, &[])?;
    for azonosito in [
        "menuBatchRotateRight",
        "jelTukrozesVizszintes",
        "jelCsillagValtas",
    ] {
        let (c_indult_ki, c_indult_be) = std::sync::mpsc::channel();
        let (c_enged_ki, c_enged_be) = std::sync::mpsc::channel();
        crate::felulet::csoportos_szerkesztes_felulet::teszt_kovetkezo_munkat_lassit(
            c_indult_ki,
            c_enged_be,
        );
        proba
            .app
            .global::<MenuAllapot>()
            .invoke_csoportos_kerve(azonosito.into());
        c_indult_be
            .recv_timeout(Duration::from_secs(2))
            .map_err(|h| format!("{azonosito} nem indult el: {h}"))?;
        let c_veg = Instant::now() + Duration::from_millis(400);
        while Instant::now() < c_veg {
            lep(&mut proba);
            assert!(
                !proba.app.global::<KeptalcaAllapot>().get_hatter_munka(),
                "{azonosito} nem adhat fénycsíkot"
            );
            std::thread::sleep(Duration::from_millis(20));
        }
        let _ = c_enged_ki.send(());
        lep(&mut proba);
        // a forgatás és tükrözés újrakéri a bélyegképet: ezt lezárjuk a következő lépés előtt
        belyegkepek_megjottek(&mut proba)?;
        while proba.kezelo.munkak.hossz() > 0 {
            let _ = proba.kezelo.munkak.kivesz();
        }
        lep(&mut proba);
    }

    // Az importforrás beolvasása valós forrásmappán át beindítja a jelzőt (#967)
    let forras_mappa = mappa.clone();
    proba.kezelo.importalas.teszthez_forrast_beallit(
        &proba.app,
        crate::importalas::Forras::Mappa(forras_mappa.to_string_lossy().into_owned()),
        None,
    );
    assert!(
        proba.app.global::<ImportalasAllapot>().get_beolvasas_fut(),
        "az importforrás beolvasása elindult"
    );
    let t = Instant::now();
    proba.kezelo.allapotsor_utem(&proba.app, t);
    proba
        .kezelo
        .allapotsor_utem(&proba.app, t + Duration::from_millis(350));
    assert!(
        proba.app.global::<KeptalcaAllapot>().get_hatter_munka(),
        "importforrás beolvasása közben nincs fénycsík"
    );
    let b_hatar = Instant::now() + Duration::from_secs(3);
    while proba.app.global::<ImportalasAllapot>().get_beolvasas_fut() {
        if Instant::now() >= b_hatar {
            return Err("az importforrás beolvasása nem fejeződött be".into());
        }
        lep(&mut proba);
        std::thread::sleep(Duration::from_millis(10));
    }
    let t_kesz = t + Duration::from_millis(400);
    proba.kezelo.allapotsor_utem(&proba.app, t_kesz);
    proba
        .kezelo
        .allapotsor_utem(&proba.app, t_kesz + Duration::from_millis(600));
    assert!(
        !proba.app.global::<KeptalcaAllapot>().get_hatter_munka(),
        "az importforrás beolvasása után nem állt le a fénycsík"
    );
    Ok(())
}

#[test]
fn keresofokuszos_escape_megszakitja_a_huzast_a_keresest_meghagyja() -> Result<(), String> {
    let mut proba = Proba::uj(680)?;
    // A kereső fixture-je egy képet tartalmaz, így a keresés eredménye egy találat.
    let foto = Foto {
        ut: PathBuf::from("album").join("0.jpg"),
        meret: 1,
        mtime_ns: 0,
    };
    let mut allapot =
        crate::racsmodell::Allapot::uj(4, std::sync::Arc::clone(&proba.kezelo.munkak));
    allapot.hozzaad(
        Mappa {
            ut: PathBuf::from("album"),
            nev: "album".into(),
            fotok: vec![foto],
        },
        1,
    );
    *proba.kezelo.allapot.borrow_mut() = allapot;
    proba.kezelo.modell.ujraepit();
    proba.kezelo.keress(&proba.app, "0.jpg");
    proba.kep_kattintas(0, &[])?;
    proba.app.global::<KeresoAllapot>().set_fokusz_keres(1);
    slint::platform::update_timers_and_animations();
    for jel in "0.jpg".chars() {
        let text: SharedString = jel.to_string().into();
        proba
            .app
            .window()
            .dispatch_event(WindowEvent::KeyPressed { text: text.clone() });
        proba
            .app
            .window()
            .dispatch_event(WindowEvent::KeyReleased { text });
    }
    lep(&mut proba);
    assert_eq!(
        proba.kezelo.modell.row_count(),
        2,
        "egy mappafejléc és egy találat"
    );
    assert_eq!(
        proba.app.global::<KeresoAllapot>().get_szoveg().as_str(),
        "0.jpg"
    );
    let kezdo = proba.cella_kozepe(0)?;
    egeresemeny(&proba.app, kezdo, PointerEventButton::Left, true);
    huzas_mozog(&proba, UJ_ALBUM_CEL);
    assert!(
        proba.app.global::<AthelyezesAllapot>().get_huzas(),
        "a találat húzása elindult"
    );
    assert!(
        uj_album_cel(&proba.app),
        "megszakítás nélkül itt nyílna az új album"
    );
    assert!(
        proba.app.global::<KeresoAllapot>().get_mezo_fokuszban(),
        "a keresőmező a húzáskor fókuszban áll"
    );
    proba.billentyu(Key::Escape);
    assert_eq!(
        proba.app.global::<KeresoAllapot>().get_szoveg().as_str(),
        "0.jpg",
        "az Escape a húzást szakítja meg, a keresést nem törli"
    );
    assert!(
        !proba.app.global::<AthelyezesAllapot>().get_huzas(),
        "az Escape után nincs függő húzás"
    );
    assert!(
        !uj_album_cel(&proba.app),
        "az Escape után eltűnt a célkiemelés"
    );
    egeresemeny(&proba.app, UJ_ALBUM_CEL, PointerEventButton::Left, false);
    felengedes_utan_nem_ejt(&mut proba);
    Ok(())
}

#[test]
fn a_racs_cancel_esemenye_megszakitja_a_huzast() -> Result<(), String> {
    let mut proba = Proba::uj(680)?;
    proba.kep_kattintas(0, &[])?;
    let kezdo = proba.cella_kozepe(0)?;
    egeresemeny(&proba.app, kezdo, PointerEventButton::Left, true);
    huzas_mozog(&proba, UJ_ALBUM_CEL);
    assert!(proba.app.global::<AthelyezesAllapot>().get_huzas());
    assert!(
        uj_album_cel(&proba.app),
        "megszakítás nélkül itt nyílna az új album"
    );
    proba
        .app
        .window()
        .dispatch_event(WindowEvent::PointerExited);
    lep(&mut proba);
    assert!(
        !proba.app.global::<AthelyezesAllapot>().get_huzas(),
        "a rács cancel eseménye leállítja a húzást"
    );
    assert!(
        !uj_album_cel(&proba.app),
        "a cancel után eltűnt a célkiemelés"
    );
    egeresemeny(&proba.app, UJ_ALBUM_CEL, PointerEventButton::Left, false);
    felengedes_utan_nem_ejt(&mut proba);
    Ok(())
}

#[test]
fn a_talca_cancel_esemenye_megszakitja_a_huzast() -> Result<(), String> {
    let mut proba = Proba::uj(680)?;
    proba.kep_kattintas(0, &[])?;
    bal(&mut proba, MEGTARTAS);
    assert_eq!(talca_utak(), utak(&["album/0.jpg"]), "a kép a tálcán áll");
    // A tálca csak a kijelölt bélyegképet húzza, ezért előbb kijelöljük (#967).
    bal(&mut proba, ELSO_BELYEG);
    egeresemeny(&proba.app, ELSO_BELYEG, PointerEventButton::Left, true);
    huzas_mozog(&proba, (80.0, 360.0));
    huzas_mozog(&proba, UJ_ALBUM_CEL);
    assert!(proba.app.global::<AthelyezesAllapot>().get_huzas());
    assert!(
        uj_album_cel(&proba.app),
        "megszakítás nélkül itt nyílna az új album"
    );
    proba
        .app
        .window()
        .dispatch_event(WindowEvent::PointerExited);
    lep(&mut proba);
    assert!(
        !proba.app.global::<AthelyezesAllapot>().get_huzas(),
        "a tálca cancel eseménye leállítja a húzást"
    );
    assert!(
        !uj_album_cel(&proba.app),
        "a cancel után eltűnt a célkiemelés"
    );
    egeresemeny(&proba.app, UJ_ALBUM_CEL, PointerEventButton::Left, false);
    felengedes_utan_nem_ejt(&mut proba);
    assert_eq!(
        proba.app.get_albumok().row_count(),
        0,
        "a megszakítás nem nyit albumot"
    );
    Ok(())
}
#[test]
fn az_escape_a_talcarol_huzast_a_cel_kiemelesevel_egyutt_szakitja_meg() -> Result<(), String> {
    let mut proba = Proba::uj(680)?;
    let (_tar, fajlok) = lemezes_mappa(&mut proba)?;
    proba.kep_kattintas(6, &[])?;
    bal(&mut proba, ELSO_BELYEG);
    escape_utan_uj_huzas(&mut proba, ELSO_BELYEG, &fajlok[0])?;
    // az új album megnyílik, ez törli a kijelölést, és a nem megtartott kép lekerül a tálcáról
    // (PicasaPy `Main.qml`, `openAlbum`: `clearSelection`)
    assert!(
        talca_utak().is_empty(),
        "az új album után is ott a kijelölt kép"
    );
    Ok(())
}
#[test]
fn az_escape_a_racsbol_huzast_is_megszakitja_es_az_uj_huzas_elindul() -> Result<(), String> {
    let mut proba = Proba::uj(680)?;
    let (_tar, fajlok) = lemezes_mappa(&mut proba)?;
    proba.kep_kattintas(6, &[])?;
    let kezdo = proba.cella_kozepe(6)?;
    escape_utan_uj_huzas(&mut proba, kezdo, &fajlok[0])
}
