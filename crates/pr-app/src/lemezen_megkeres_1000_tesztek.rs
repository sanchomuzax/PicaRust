fn var_tetel(lemez: &mut Lemez, azonosito: &str) -> Result<(), String> {
    for _ in 0..80 {
        let panelek = lemez.proba.app.global::<MenuAllapot>().get_panelek();
        let van = panelek.iter().any(|p| p.tetelek.iter().any(|t| t.azonosito == azonosito));
        if van {
            lemez.proba.menupontok.borrow_mut().clear(); lemez.proba.menut_rajzol(); return Ok(());
        }
        var_egy_kicsit(); lemez.proba.kezelo.utem(&lemez.proba.app);
    }
    Err(format!("nem jelent meg a menüben: {azonosito}"))
}
fn eredetis_kep(lemez: &mut Lemez, nev: &str) -> Result<PathBuf, String> {
    let dir = std::env::temp_dir().join(format!("picarust-1000-{nev}-{}", std::process::id()));
    let eredetik = dir.join(".picasaoriginals");
    std::fs::create_dir_all(&eredetik).map_err(|h| h.to_string())?;
    for ut in [dir.join("kep.jpg"), eredetik.join("kep.jpg")] {
        std::fs::write(ut, b"kep").map_err(|h| h.to_string())?;
    }
    lemez.proba.kezelo.allapot.borrow_mut().fotok[2].ut = dir.join("kep.jpg");
    Ok(dir)
}
fn almenu_tetel(lemez: &mut Lemez, almenu: &str, tetel: &str) -> Result<(), String> {
    var_tetel(lemez, almenu)?; lemez.helyi_tetel(almenu)?;
    lemez.proba.menupontok.borrow_mut().clear(); lemez.proba.menut_rajzol();
    lemez.helyi_tetel(tetel)
}
#[test]
fn a_fajl_megnyitasa_es_a_ctrl_shift_o_a_tarsitott_programot_inditja() -> Result<(), String> {
    let mut proba = Proba::uj(680)?; let (x, y) = proba.cella_kozepe(3)?;
    let mut lemez = Lemez::uj(proba, 0);
    lemez.jobb_kattintas(x, y); assert!(var_tetel(&mut lemez, "contextMenuLocate").is_ok());
    lemez.helyi_tetel("contextMenuOpenFile")?;
    assert_eq!(lemez.inditasok(1), vec![parancs(&["open", "album/3.jpg"])]);
    let ablak = lemez.proba.app.window();
    let billentyuk = [SharedString::from(Key::Control), SharedString::from(Key::Shift)];
    for text in &billentyuk {
        ablak.dispatch_event(WindowEvent::KeyPressed { text: text.clone() });
    }
    ablak.dispatch_event(WindowEvent::KeyPressed { text: "O".into() });
    ablak.dispatch_event(WindowEvent::KeyReleased { text: "O".into() });
    for text in billentyuk.iter().rev() {
        ablak.dispatch_event(WindowEvent::KeyReleased { text: text.clone() });
    }
    lemez.proba.kezelo.utem(&lemez.proba.app);
    assert_eq!(lemez.inditasok(2)[1], parancs(&["open", "album/3.jpg"]));
    Ok(())
}
#[test]
fn eredetivel_kereses_almenu_nyilik_a_racsban_es_a_nezoben() -> Result<(), String> {
    let mut proba = Proba::uj(680)?; let (x, y) = proba.cella_kozepe(2)?;
    let mut lemez = Lemez::uj(proba, 0); let dir = eredetis_kep(&mut lemez, "racs")?;
    let kep = dir.join("kep.jpg").to_string_lossy().into_owned();
    let eredeti = format!("{}/.picasaoriginals/kep.jpg", dir.display()); lemez.jobb_kattintas(x, y);
    almenu_tetel(&mut lemez, "contextMenuLocateMenu", "contextMenuLocateOriginal")?;
    assert_eq!(lemez.inditasok(1), vec![parancs(&["open", "-R", &eredeti])]);
    lemez.jobb_kattintas(x, y);
    almenu_tetel(&mut lemez, "contextMenuLocateMenu", "contextMenuLocateFile")?;
    assert_eq!(lemez.inditasok(2)[1], parancs(&["open", "-R", &kep]));
    lemez.proba.dupla_kattintas(x, y); lemez.jobb_kattintas(500.0, 300.0);
    var_tetel(&mut lemez, "viewerMenuLocateMenu")?; lemez.helyi_tetel("viewerMenuOpenFile")?;
    assert_eq!(lemez.inditasok(3)[2], parancs(&["open", &kep]));
    lemez.jobb_kattintas(500.0, 300.0);
    almenu_tetel(&mut lemez, "viewerMenuLocateMenu", "viewerMenuLocateFile")?;
    assert_eq!(lemez.inditasok(4)[3], parancs(&["open", "-R", &kep]));
    lemez.jobb_kattintas(500.0, 300.0);
    almenu_tetel(&mut lemez, "viewerMenuLocateMenu", "viewerMenuLocateOriginal")?;
    assert_eq!(lemez.inditasok(5)[4], parancs(&["open", "-R", &eredeti]));
    drop(std::fs::remove_dir_all(&dir));
    Ok(())
}
#[test]
fn a_nezo_lapos_keresese_es_a_picasaban_kereses() -> Result<(), String> {
    let mut proba = Proba::uj(680)?; let (x, y) = proba.cella_kozepe(4)?;
    proba.dupla_kattintas(x, y); let mut lemez = Lemez::uj(proba, 0);
    lemez.jobb_kattintas(500.0, 300.0); var_tetel(&mut lemez, "viewerMenuLocate")?;
    lemez.helyi_tetel("viewerMenuLocate")?;
    assert_eq!(lemez.inditasok(1), vec![parancs(&["open", "-R", "album/4.jpg"])]);
    let mut lemez = Lemez::uj(Proba::uj(680)?, 0); lemez.proba.app.set_aktiv_album("alb".into());
    lemez.proba.app.global::<KeresoAllapot>().set_szoveg("alma".into());
    let (x, y) = lemez.proba.cella_kozepe(2)?;
    lemez.jobb_kattintas(x, y); lemez.helyi_tetel("contextMenuLocateInPicasa")?;
    lemez.proba.kezelo.utem(&lemez.proba.app);
    assert_eq!(lemez.proba.aktiv_mappa_ut().as_deref(), Some("album"));
    let szoveg = lemez.proba.app.global::<KeresoAllapot>().get_szoveg();
    assert!(szoveg.is_empty(), "a keresés nem törlődött");
    Ok(())
}
#[test]
fn picasaban_kereses_keresessel_es_csillag_szurovel_is_a_mappahoz_gorget() -> Result<(), String> {
    let mut lemez = Lemez::uj(Proba::ket_mappas()?, 0);
    lemez.proba.app.set_aktiv_album("alb".into());
    let kereso = lemez.proba.app.global::<KeresoAllapot>();
    kereso.set_szoveg("masodik".into()); kereso.invoke_szoveg_valtozott("masodik".into());
    kereso.invoke_gomb_nyomva(0);
    assert!(kereso.get_csillag_aktiv(), "a csillagszűrő nem kapcsolt be");
    let utak: std::collections::HashSet<PathBuf> = lemez.proba.kezelo.allapot.borrow()
        .fotok.iter().map(|foto| foto.ut.clone()).collect();
    lemez.proba.kezelo.allapot.borrow_mut().szurd(Some(utak)); lemez.proba.kezelo.modell.ujraepit();
    lemez.proba.kezelo.utem(&lemez.proba.app); let (x, y) = lemez.proba.cella_kozepe(6)?;
    lemez.jobb_kattintas(x, y); lemez.helyi_tetel("contextMenuLocateInPicasa")?;
    lemez.proba.kezelo.utem(&lemez.proba.app); let gorgetes = lemez.proba.app.get_gorgetes();
    for _ in 0..3 { lemez.proba.kezelo.utem(&lemez.proba.app); }
    assert_eq!(lemez.proba.aktiv_mappa_ut().as_deref(), Some("masodik"));
    assert_eq!(lemez.proba.app.get_gorgetes(), gorgetes, "a görgetés felülíródott");
    let kereso = lemez.proba.app.global::<KeresoAllapot>();
    assert!(!kereso.get_csillag_aktiv() && kereso.get_szoveg().is_empty());
    assert!(!lemez.proba.kezelo.allapot.borrow().szurt(), "a szűrés maradt");
    Ok(())
}
#[test]
fn a_fajl_menu_szerkeszto_tetele_a_kijelolest_nyitja() -> Result<(), String> {
    let mut proba = Proba::uj(680)?;
    proba.kep_kattintas(2, &[])?; let mut lemez = Lemez::uj(proba, 0);
    lemez.proba.menupont_kattintas("menuFile", "menuFileOpenInEditor")?;
    assert_eq!(lemez.inditasok(1), vec![parancs(&["open", "album/2.jpg"])]);
    Ok(())
}
#[test]
fn az_eredeti_almenu_ujranyitasnal_megmarad_masik_kepnel_nem() -> Result<(), String> {
    let mut proba = Proba::uj(680)?;
    let ((x, y), (x3, y3)) = (proba.cella_kozepe(2)?, proba.cella_kozepe(3)?);
    let mut lemez = Lemez::uj(proba, 0); let dir = eredetis_kep(&mut lemez, "ujra")?;
    lemez.jobb_kattintas(x, y); lemez.helyi_tetel("contextMenuOpenWithMenu")?;
    var_tetel(&mut lemez, "contextMenuLocateMenu")?;
    let menu = lemez.proba.app.global::<MenuAllapot>(); let al1 = menu.get_al1();
    let nyitott = menu.get_panelek().iter()
        .flat_map(|p| p.tetelek.iter().collect::<Vec<_>>())
        .find(|tetel| tetel.almenu == al1 && al1 >= 0)
        .map(|tetel| tetel.azonosito.to_string());
    assert_eq!(nyitott.as_deref(), Some("contextMenuOpenWithMenu"),
        "a nyitott almenü bezárult az eredeti válasza után");
    lemez.lenyom(&[Key::Escape]); lemez.jobb_kattintas(x, y);
    var_tetel(&mut lemez, "contextMenuLocateMenu")?; lemez.lenyom(&[Key::Escape]);
    lemez.jobb_kattintas(x3, y3);
    for _ in 0..10 { var_egy_kicsit(); lemez.proba.kezelo.utem(&lemez.proba.app); }
    let azonositok: Vec<String> = lemez.proba.app.global::<MenuAllapot>().get_panelek()
        .iter().flat_map(|p| p.tetelek.iter().collect::<Vec<_>>())
        .map(|tetel| tetel.azonosito.to_string()).collect();
    assert!(azonositok.iter().any(|a| a == "contextMenuLocate"), "{azonositok:?}");
    assert!(!azonositok.iter().any(|a| a == "contextMenuLocateMenu"),
        "az előző kép almenüje maradt: {azonositok:?}"); drop(std::fs::remove_dir_all(&dir));
    Ok(())
}
#[test]
fn windows_megnyitas_hianyzo_fajlra_es_tarsitasra_is_szol() -> Result<(), String> {
    let cel = Celpont::Megnyitas(PathBuf::from("C:\\Képek\\nyári út\\á, b\u{2019}c.jpg"));
    let parancs = parancssor(Platform::Windows, &cel);
    assert_eq!(parancs.program, "powershell.exe");
    let Argumentumok::Lista(args) = parancs.argumentumok else {
        return Err("a windowsos megnyitás nem lista".to_string());
    };
    assert!(args.iter().any(|a| a.to_string_lossy()
        .contains("Invoke-Item -LiteralPath 'C:\\Képek\\nyári út\\á, b\u{2019}\u{2019}c.jpg'")), "{args:?}");
    let futtat_hibak = |celok: &[Celpont], kod: i32| {
        let hibak = Mutex::new(Vec::new());
        let rogzito = Rogzito { hivasok: Mutex::default(), kilepesi_kod: kod };
        futtat(Platform::Windows, celok, &rogzito, &|uzenet| {
            if let Ok(mut hibak) = hibak.lock() { hibak.push(uzenet); }
        }); let inditasok = rogzito.hivasok.lock().map(|h| h.len()).unwrap_or(9);
        (hibak.into_inner().unwrap_or_default(), inditasok)
    }; let hianyzo = Celpont::Megnyitas(PathBuf::from("nincs-ilyen-kep.jpg"));
    assert_eq!(futtat_hibak(std::slice::from_ref(&hianyzo), 0),
        (vec!["nincs ilyen fájl: nincs-ilyen-kep.jpg".to_string()], 0));
    let ut = std::env::temp_dir().join(format!("picarust-1000-{}.jpg", std::process::id()));
    std::fs::write(&ut, b"kep").map_err(|h| h.to_string())?;
    assert_eq!(futtat_hibak(&[Celpont::Megnyitas(ut.clone())], 1).0,
        vec![format!("nem sikerült megnyitni: {}", ut.display())]);
    let celok = [hianyzo, Celpont::Megnyitas(ut.clone()),
        Celpont::Megnyitas(PathBuf::from("masik-nincs.jpg"))];
    assert_eq!(futtat_hibak(&celok, 0).0, vec!["A rendszer alapértelmezett alkalmazása nem tudta megnyitni a kijelölt fájlok 2/3 részét.".to_string()]);
    drop(std::fs::remove_file(&ut));
    Ok(())
}