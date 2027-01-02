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

fn feny_forras(
    proba: &mut Proba,
    nev: &str,
    mut allapot: impl FnMut(&mut Proba, bool),
) -> Result<bool, String> {
    allapot(proba, true);
    let aktiv_hatarido = Instant::now() + Duration::from_secs(2);
    while !proba.app.global::<KeptalcaAllapot>().get_hatter_munka() {
        if Instant::now() >= aktiv_hatarido {
            allapot(proba, false);
            return Ok(false);
        }
        lep(proba);
        std::thread::sleep(Duration::from_millis(10));
    }
    allapot(proba, false);
    let leallas_hatarido = Instant::now() + Duration::from_secs(2);
    while proba.app.global::<KeptalcaAllapot>().get_hatter_munka() {
        if Instant::now() >= leallas_hatarido {
            return Err(format!("a fénycsík nem állt le: {nev}"));
        }
        lep(proba);
        std::thread::sleep(Duration::from_millis(10));
    }
    Ok(true)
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
    if !feny_forras(&mut proba, "mappa áthelyezése", |proba, fut| {
        proba.app.global::<AthelyezesAllapot>().set_mappa_mozog(fut);
    })? {
        hianyzo.push("mappa áthelyezése");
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
    if !feny_forras(&mut proba, "kollázs készítése", |proba, fut| {
        proba.app.set_kollazs_keszul(fut);
    })? {
        hianyzo.push("kollázs készítése");
    }

    let worker =
        crate::szerkeszto_munkas::SzerkesztoMunkas::indit(proba.kezelo.eredmeny_ki.clone());
    let (release_ki, release_be) = std::sync::mpsc::channel();
    let (entered_ki, entered_be) = std::sync::mpsc::channel();
    worker.teszt_mentes_kaput_beallit(release_be, entered_ki);
    let foto = Foto {
        ut: PathBuf::from("album/0.jpg"),
        meret: 1,
        mtime_ns: 0,
    };
    assert!(worker.mentes(0, &foto, 1, "sepia=1;".into(), None));
    entered_be
        .recv_timeout(Duration::from_secs(2))
        .map_err(|hiba| hiba.to_string())?;
    assert!(worker.mentes_fut(), "a kapun váró mentés számlálva van");
    proba.kezelo.szerkeszto_munkas = Some(worker.clone());
    let mut release_ki = Some(release_ki);
    let mentes_latszott = feny_forras(&mut proba, "képmentés", |_, fut| {
        if !fut {
            if let Some(release) = release_ki.take() {
                let _ = release.send(());
            }
        }
    })?;
    if !mentes_latszott {
        hianyzo.push("képmentés");
    }
    if worker.varj_kilepeskor(Duration::from_secs(2)) != Some(true) {
        return Err("a próba képmentése nem zárult le".into());
    }
    if hianyzo.is_empty() {
        Ok(())
    } else {
        Err(format!(
            "a fénycsík nem követi ezeket: {}",
            hianyzo.join(", ")
        ))
    }
}

#[test]
fn keresofokuszos_escape_megszakitja_a_huzast_a_keresest_meghagyja() -> Result<(), String> {
    let mut proba = Proba::uj(680)?;
    // A kereső fixture-je egy képet tartalmaz, így a keresés eredménye egy találat.
    let foto = Foto {
        ut: PathBuf::from("album/0.jpg"),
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
    huzas_mozog(&proba, (340.0, 150.0));
    assert!(
        proba.app.global::<AthelyezesAllapot>().get_huzas(),
        "a találat húzása elindult"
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
    egeresemeny(&proba.app, (340.0, 150.0), PointerEventButton::Left, false);
    lep(&mut proba);
    assert_ne!(
        proba.app.global::<AthelyezesAllapot>().get_lap(),
        AthelyezesLap::UjMappa,
        "a felengedés nem nyit albumot"
    );
    Ok(())
}

#[test]
fn a_racs_cancel_esemenye_megszakitja_a_huzast() -> Result<(), String> {
    let mut proba = Proba::uj(680)?;
    proba.kep_kattintas(0, &[])?;
    let kezdo = proba.cella_kozepe(0)?;
    egeresemeny(&proba.app, kezdo, PointerEventButton::Left, true);
    huzas_mozog(&proba, (340.0, 150.0));
    assert!(proba.app.global::<AthelyezesAllapot>().get_huzas());
    proba
        .app
        .window()
        .dispatch_event(WindowEvent::PointerExited);
    lep(&mut proba);
    assert!(
        !proba.app.global::<AthelyezesAllapot>().get_huzas(),
        "a rács cancel eseménye leállítja a húzást"
    );
    egeresemeny(&proba.app, (340.0, 150.0), PointerEventButton::Left, false);
    assert_ne!(
        proba.app.global::<AthelyezesAllapot>().get_lap(),
        AthelyezesLap::UjMappa,
        "a felengedés nem nyit albumot"
    );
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
    proba
        .app
        .window()
        .dispatch_event(WindowEvent::PointerExited);
    lep(&mut proba);
    assert!(
        !proba.app.global::<AthelyezesAllapot>().get_huzas(),
        "a tálca cancel eseménye leállítja a húzást"
    );
    egeresemeny(&proba.app, UJ_ALBUM_CEL, PointerEventButton::Left, false);
    lep(&mut proba);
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
