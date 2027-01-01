//! A kép helyi menüjének Megnyitás és Keresés pontjai (#1000): valódi kattintás és
//! billentyű, helyettesített indítóval. Valódi program nem indul.

use super::*;

/// A menü modelljének tételazonosítói, minden panelből.
fn azonositok(lemez: &Lemez) -> Vec<String> {
    let panelek = lemez.proba.app.global::<MenuAllapot>().get_panelek();
    panelek
        .iter()
        .flat_map(|panel| panel.tetelek.iter().collect::<Vec<_>>())
        .map(|tetel| tetel.azonosito.to_string())
        .collect()
}

/// Megvárja, hogy a tétel a menü modelljében legyen (az eredeti-próba háttérben fut),
/// majd kirajzol: az újraépült menü új sorai ekkor jelentik a helyüket.
fn var_tetel(lemez: &mut Lemez, azonosito: &str) -> Result<(), String> {
    for _ in 0..80 {
        if azonositok(lemez).iter().any(|a| a == azonosito) {
            lemez.proba.menut_rajzol();
            return Ok(());
        }
        var_egy_kicsit();
        lemez.proba.kezelo.utem(&lemez.proba.app);
    }
    Err(format!("nem jelent meg a menüben: {azonosito}"))
}

/// A próbakép helyére valódi fájl kerül: a hiányzó fájlt a megnyitás nem indítja el.
/// A visszaadott mappát a próba törli.
fn valodi_kep(lemez: &mut Lemez, id: usize, nev: &str) -> Result<PathBuf, String> {
    let mappa = std::env::temp_dir().join(format!("picarust-1000-{nev}-{}", std::process::id()));
    std::fs::create_dir_all(&mappa).map_err(|hiba| hiba.to_string())?;
    let kep = mappa.join("kep.jpg");
    std::fs::write(&kep, b"kep").map_err(|hiba| hiba.to_string())?;
    lemez.proba.kezelo.allapot.borrow_mut().fotok[id].ut = kep;
    Ok(mappa)
}

/// Valódi kép, mellette megőrzött eredeti.
fn eredetis_kep(lemez: &mut Lemez, id: usize, nev: &str) -> Result<PathBuf, String> {
    let mappa = valodi_kep(lemez, id, nev)?;
    let eredetik = mappa.join(".picasaoriginals");
    std::fs::create_dir_all(&eredetik).map_err(|hiba| hiba.to_string())?;
    std::fs::write(eredetik.join("kep.jpg"), b"kep").map_err(|hiba| hiba.to_string())?;
    Ok(mappa)
}

fn szovegkent(ut: &std::path::Path) -> String {
    ut.to_string_lossy().into_owned()
}

fn almenu_tetel(lemez: &mut Lemez, almenu: &str, tetel: &str) -> Result<(), String> {
    var_tetel(lemez, almenu)?;
    lemez.helyi_tetel(almenu)?;
    lemez.proba.menupontok.borrow_mut().clear();
    lemez.proba.menut_rajzol();
    lemez.helyi_tetel(tetel)
}

/// Az első szinten nyitott almenüt nyitó tétel azonosítója.
fn nyitott_almenu(lemez: &Lemez) -> Option<String> {
    let menu = lemez.proba.app.global::<MenuAllapot>();
    let al1 = menu.get_al1();
    menu.get_panelek()
        .iter()
        .flat_map(|panel| panel.tetelek.iter().collect::<Vec<_>>())
        .find(|tetel| al1 >= 0 && tetel.almenu == al1)
        .map(|tetel| tetel.azonosito.to_string())
}

#[test]
fn a_fajl_megnyitasa_es_a_ctrl_shift_o_a_tarsitott_programot_inditja() -> Result<(), String> {
    let mut proba = Proba::uj(680)?;
    let (x, y) = proba.cella_kozepe(3)?;
    let mut lemez = Lemez::uj(proba, 0);
    let mappa = valodi_kep(&mut lemez, 3, "megnyitas")?;
    let kep = szovegkent(&mappa.join("kep.jpg"));

    lemez.jobb_kattintas(x, y);
    var_tetel(&mut lemez, "contextMenuOpenFile")?;
    lemez.helyi_tetel("contextMenuOpenFile")?;
    assert_eq!(lemez.inditasok(1), vec![parancs(&["open", &kep])]);

    let ablak = lemez.proba.app.window();
    let billentyuk = [
        SharedString::from(Key::Control),
        SharedString::from(Key::Shift),
    ];
    for text in &billentyuk {
        ablak.dispatch_event(WindowEvent::KeyPressed { text: text.clone() });
    }
    ablak.dispatch_event(WindowEvent::KeyPressed { text: "O".into() });
    ablak.dispatch_event(WindowEvent::KeyReleased { text: "O".into() });
    for text in billentyuk.iter().rev() {
        ablak.dispatch_event(WindowEvent::KeyReleased { text: text.clone() });
    }
    lemez.proba.kezelo.utem(&lemez.proba.app);
    let inditasok = lemez.inditasok(2);
    drop(std::fs::remove_dir_all(&mappa));
    assert_eq!(
        inditasok,
        vec![parancs(&["open", &kep]), parancs(&["open", &kep])]
    );
    Ok(())
}

#[test]
fn eredetivel_kereses_almenu_nyilik_a_racsban_es_a_nezoben() -> Result<(), String> {
    let mut proba = Proba::uj(680)?;
    let (x, y) = proba.cella_kozepe(2)?;
    let mut lemez = Lemez::uj(proba, 0);
    let mappa = eredetis_kep(&mut lemez, 2, "almenu")?;
    let kep = szovegkent(&mappa.join("kep.jpg"));
    let eredeti = szovegkent(&mappa.join(".picasaoriginals").join("kep.jpg"));

    lemez.jobb_kattintas(x, y);
    almenu_tetel(
        &mut lemez,
        "contextMenuLocateMenu",
        "contextMenuLocateOriginal",
    )?;
    assert_eq!(lemez.inditasok(1), vec![parancs(&["open", "-R", &eredeti])]);
    lemez.jobb_kattintas(x, y);
    almenu_tetel(&mut lemez, "contextMenuLocateMenu", "contextMenuLocateFile")?;
    assert_eq!(lemez.inditasok(2)[1], parancs(&["open", "-R", &kep]));

    lemez.proba.dupla_kattintas(x, y);
    lemez.jobb_kattintas(500.0, 300.0);
    var_tetel(&mut lemez, "viewerMenuLocateMenu")?;
    lemez.helyi_tetel("viewerMenuOpenFile")?;
    assert_eq!(lemez.inditasok(3)[2], parancs(&["open", &kep]));
    lemez.jobb_kattintas(500.0, 300.0);
    almenu_tetel(&mut lemez, "viewerMenuLocateMenu", "viewerMenuLocateFile")?;
    assert_eq!(lemez.inditasok(4)[3], parancs(&["open", "-R", &kep]));
    lemez.jobb_kattintas(500.0, 300.0);
    almenu_tetel(
        &mut lemez,
        "viewerMenuLocateMenu",
        "viewerMenuLocateOriginal",
    )?;
    assert_eq!(lemez.inditasok(5)[4], parancs(&["open", "-R", &eredeti]));
    drop(std::fs::remove_dir_all(&mappa));
    Ok(())
}

#[test]
fn a_nezo_lapos_keresese_a_kep_fajljat_mutatja() -> Result<(), String> {
    let mut proba = Proba::uj(680)?;
    let (x, y) = proba.cella_kozepe(4)?;
    proba.dupla_kattintas(x, y);
    let mut lemez = Lemez::uj(proba, 0);
    lemez.jobb_kattintas(500.0, 300.0);
    var_tetel(&mut lemez, "viewerMenuLocate")?;
    lemez.helyi_tetel("viewerMenuLocate")?;
    assert_eq!(
        lemez.inditasok(1),
        vec![parancs(&["open", "-R", "album/4.jpg"])]
    );
    Ok(())
}

#[test]
fn a_picasaban_kereses_az_albumbol_a_mappahoz_gorget_es_torli_a_keresest() -> Result<(), String> {
    let mut lemez = Lemez::uj(Proba::uj(680)?, 0);
    lemez.proba.app.set_aktiv_album("alb".into());
    lemez
        .proba
        .app
        .global::<KeresoAllapot>()
        .set_szoveg("alma".into());
    let (x, y) = lemez.proba.cella_kozepe(2)?;
    lemez.jobb_kattintas(x, y);
    lemez.helyi_tetel("contextMenuLocateInPicasa")?;
    lemez.proba.kezelo.utem(&lemez.proba.app);
    assert_eq!(lemez.proba.aktiv_mappa_ut().as_deref(), Some("album"));
    let szoveg = lemez.proba.app.global::<KeresoAllapot>().get_szoveg();
    assert!(szoveg.is_empty(), "a keresés nem törlődött");
    Ok(())
}

#[test]
fn picasaban_kereses_keresessel_es_csillag_szurovel_is_a_mappahoz_gorget() -> Result<(), String> {
    let mut lemez = Lemez::uj(Proba::ket_mappas()?, 0);
    let gyorstar =
        std::env::temp_dir().join(format!("picarust-1000-kereso-{}", std::process::id()));
    std::fs::create_dir_all(&gyorstar).map_err(|hiba| hiba.to_string())?;
    lemez
        .proba
        .kezelo
        .inditsd_a_keresot(&lemez.proba.app, &gyorstar);
    // az indulás kész: a keresősáv kérései a háttérszálra mennek
    lemez.proba.kezelo.utem(&lemez.proba.app);
    lemez.proba.app.set_aktiv_album("alb".into());
    let kereso = lemez.proba.app.global::<KeresoAllapot>();
    kereso.set_szoveg("masodik".into());
    kereso.invoke_szoveg_valtozott("masodik".into());
    kereso.invoke_gomb_nyomva(0);
    assert!(kereso.get_csillag_aktiv(), "a csillagszűrő nem kapcsolt be");
    // az üres index válaszát be kell várni, különben felülírná a kézi szűrést
    for _ in 0..80 {
        if lemez.proba.kezelo.allapot.borrow().szurt() {
            break;
        }
        var_egy_kicsit();
        lemez.proba.kezelo.utem(&lemez.proba.app);
    }
    assert!(
        lemez.proba.kezelo.allapot.borrow().szurt(),
        "a keresés válasza nem jött meg"
    );
    let utak: std::collections::HashSet<PathBuf> = lemez
        .proba
        .kezelo
        .allapot
        .borrow()
        .fotok
        .iter()
        .map(|foto| foto.ut.clone())
        .collect();
    lemez.proba.kezelo.allapot.borrow_mut().szurd(Some(utak));
    lemez.proba.kezelo.modell.ujraepit();
    lemez.proba.kezelo.utem(&lemez.proba.app);

    let (x, y) = lemez.proba.cella_kozepe(6)?;
    lemez.jobb_kattintas(x, y);
    lemez.helyi_tetel("contextMenuLocateInPicasa")?;
    lemez.proba.kezelo.utem(&lemez.proba.app);
    let gorgetes = lemez.proba.app.get_gorgetes();
    for _ in 0..3 {
        lemez.proba.kezelo.utem(&lemez.proba.app);
    }
    drop(std::fs::remove_dir_all(&gyorstar));
    assert_eq!(lemez.proba.aktiv_mappa_ut().as_deref(), Some("masodik"));
    assert_eq!(
        lemez.proba.app.get_gorgetes(),
        gorgetes,
        "a görgetés felülíródott"
    );
    let kereso = lemez.proba.app.global::<KeresoAllapot>();
    assert!(!kereso.get_csillag_aktiv() && kereso.get_szoveg().is_empty());
    assert!(
        !lemez.proba.kezelo.allapot.borrow().szurt(),
        "a szűrés maradt"
    );
    Ok(())
}

#[test]
fn a_fajl_menu_szerkeszto_tetele_a_kijelolest_nyitja() -> Result<(), String> {
    let mut proba = Proba::uj(680)?;
    proba.kep_kattintas(2, &[])?;
    let mut lemez = Lemez::uj(proba, 0);
    let mappa = valodi_kep(&mut lemez, 2, "szerkeszto")?;
    lemez
        .proba
        .menupont_kattintas("menuFile", "menuFileOpenInEditor")?;
    let inditasok = lemez.inditasok(1);
    drop(std::fs::remove_dir_all(&mappa));
    assert_eq!(
        inditasok,
        vec![parancs(&["open", &szovegkent(&mappa.join("kep.jpg"))])]
    );
    Ok(())
}

#[test]
fn az_eredeti_almenu_ujranyitasnal_megmarad_masik_kepnel_nem() -> Result<(), String> {
    let mut proba = Proba::uj(680)?;
    let ((x, y), (x3, y3)) = (proba.cella_kozepe(2)?, proba.cella_kozepe(3)?);
    let mut lemez = Lemez::uj(proba, 0);
    let mappa = eredetis_kep(&mut lemez, 2, "ujra")?;
    lemez.jobb_kattintas(x, y);
    // az eredeti-próba háttérszálon fut; a válasza egyszer építi újra a menüt
    var_tetel(&mut lemez, "contextMenuLocateMenu")?;
    let panelek = lemez.proba.app.global::<MenuAllapot>().get_panelek();
    for _ in 0..4 {
        var_egy_kicsit();
        lemez.proba.kezelo.utem(&lemez.proba.app);
    }
    assert!(
        lemez.proba.app.global::<MenuAllapot>().get_panelek() == panelek,
        "a menü változatlan válasz mellett is újraépült"
    );
    lemez.helyi_tetel("contextMenuOpenWithMenu")?;
    // a válasz megváltozása újraépíti a menüt, a nyitott almenü megmarad
    for van in [false, true] {
        crate::helyimenu_felulet::eredeti_allapot(&lemez.proba.app, van);
        assert_eq!(
            nyitott_almenu(&lemez).as_deref(),
            Some("contextMenuOpenWithMenu"),
            "a nyitott almenü bezárult az újraépítés után"
        );
    }
    assert!(
        lemez.proba.app.global::<MenuAllapot>().get_panelek() != panelek,
        "a megváltozott válasz nem építette újra a menüt"
    );
    lemez.lenyom(&[Key::Escape]);
    lemez.jobb_kattintas(x, y);
    var_tetel(&mut lemez, "contextMenuLocateMenu")?;
    lemez.lenyom(&[Key::Escape]);
    lemez.jobb_kattintas(x3, y3);
    for _ in 0..10 {
        var_egy_kicsit();
        lemez.proba.kezelo.utem(&lemez.proba.app);
    }
    let tetelek = azonositok(&lemez);
    drop(std::fs::remove_dir_all(&mappa));
    assert!(
        tetelek.iter().any(|a| a == "contextMenuLocate"),
        "{tetelek:?}"
    );
    assert!(
        !tetelek.iter().any(|a| a == "contextMenuLocateMenu"),
        "az előző kép almenüje maradt: {tetelek:?}"
    );
    Ok(())
}

/// A Keresés almenü a PicasaPy `PhotoContextMenu.qml` `contextMenuLocateMenu` képéhez mérve.
#[test]
fn a_kereses_almenu_kepe_egyezik_a_picasapyval() -> Result<(), String> {
    let mut proba = Proba::uj(680)?;
    belyegkepekkel(&proba);
    proba.kezelo.modell.ujraepit();
    let (x, y) = proba.cella_kozepe(2)?;
    let mut lemez = Lemez::uj(proba, 0);
    let mappa = eredetis_kep(&mut lemez, 2, "kep")?;
    lemez.jobb_kattintas(x, y);
    var_tetel(&mut lemez, "contextMenuLocateMenu")?;
    lemez.helyi_tetel("contextMenuLocateMenu")?;
    lemez.proba.menupontok.borrow_mut().clear();
    lemez.proba.menut_rajzol();

    let menu = lemez.proba.app.global::<MenuAllapot>();
    let almenu = menu.get_al1();
    let (sor_x, sor_y) = lemez
        .proba
        .menupontok
        .borrow()
        .iter()
        .filter(|sor| sor.0 == almenu)
        .map(|sor| (sor.2, sor.3))
        .min_by(|a, b| a.1.total_cmp(&b.1))
        .ok_or("az almenü sorai nem rajzolódtak ki")?;
    // a panel 1 képpontos kerete az első sortól balra és felfelé van
    let (bal, fent) = (sor_x.round() as u32 - 1, sor_y.round() as u32 - 1);

    let minta = image::open(crate::kepernyokep::picasapy_referencia_fajl(
        "picasapy-helyimenu-kereses-1000/photo-locate.png",
    )?)
    .map_err(|hiba| hiba.to_string())?
    .into_rgb8();
    let (szel, mag) = minta.dimensions();
    let terulet = (1, 1, szel - 2, mag - 2);
    let mert = |lemez: &Lemez, nev: &str| -> Result<usize, String> {
        let ablak = ablakkep(&lemez.proba)?;
        let resz = image::imageops::crop_imm(&ablak, bal, fent, szel, mag).to_image();
        elteres([&resz, &minta], terulet, &[], nev)
    };

    let eltero = mert(&lemez, "kereses")?;
    let osszes = (terulet.2 * terulet.3) as usize;
    kiir(&format!(
        "FELULETHUSEG: kereses-almenu terulet={},{},{}x{} kuszob=64 eltero={eltero}/{osszes}\n",
        bal + 1,
        fent + 1,
        terulet.2,
        terulet.3
    ))?;

    // ellenpróba: felirat nélkül az eltérés 5% fölött van, a mérés tehát látja a szöveget
    let panel = menu
        .get_panelek()
        .row_data(usize::try_from(almenu).map_err(|_| "nincs nyitott almenü")?)
        .ok_or("nincs almenüpanel")?;
    for sor in 0..panel.tetelek.row_count() {
        if let Some(mut tetel) = panel.tetelek.row_data(sor) {
            tetel.felirat = SharedString::default();
            tetel.gyorsbillentyu = SharedString::default();
            panel.tetelek.set_row_data(sor, tetel);
        }
    }
    let ures = mert(&lemez, "kereses-felirat-nelkul")?;
    drop(std::fs::remove_dir_all(&mappa));
    kiir(&format!(
        "ELLENPROBA (hiányzó felirat): kereses-almenu kuszob=64 eltero={ures}/{osszes}\n"
    ))?;
    assert!(
        ures * 100 > osszes * 5,
        "a mérés vak: felirat nélkül is 5% alatt ({ures}/{osszes})"
    );
    assert!(
        eltero * 100 <= osszes * 5,
        "a Keresés almenü eltérése 5% fölött: {eltero}/{osszes}"
    );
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
    assert!(
        args.iter().any(|a| a
            .to_string_lossy()
            .contains("Invoke-Item -LiteralPath 'C:\\Képek\\nyári út\\á, b\u{2019}\u{2019}c.jpg'")),
        "{args:?}"
    );
    let futtat_hibak = |celok: &[Celpont], kod: i32, osszegzo: bool| {
        let hibak = Mutex::new(Vec::new());
        let rogzito = Rogzito {
            hivasok: Mutex::default(),
            kilepesi_kod: kod,
        };
        futtat(Platform::Windows, celok, osszegzo, &rogzito, &|uzenet| {
            if let Ok(mut hibak) = hibak.lock() {
                hibak.push(uzenet);
            }
        });
        let inditasok = rogzito.hivasok.lock().map(|h| h.len()).unwrap_or(9);
        (hibak.into_inner().unwrap_or_default(), inditasok)
    };
    let hianyzo = Celpont::Megnyitas(PathBuf::from("nincs-ilyen-kep.jpg"));
    assert_eq!(
        futtat_hibak(std::slice::from_ref(&hianyzo), 0, false),
        (vec!["nincs ilyen fájl: nincs-ilyen-kep.jpg".to_string()], 0)
    );
    let ut = std::env::temp_dir().join(format!("picarust-1000-{}.jpg", std::process::id()));
    std::fs::write(&ut, b"kep").map_err(|h| h.to_string())?;
    assert_eq!(
        futtat_hibak(&[Celpont::Megnyitas(ut.clone())], 1, false).0,
        vec![format!("nem sikerült megnyitni: {}", ut.display())]
    );
    let celok = [
        hianyzo,
        Celpont::Megnyitas(ut.clone()),
        Celpont::Megnyitas(PathBuf::from("masik-nincs.jpg")),
    ];
    assert_eq!(
        futtat_hibak(&celok, 0, true).0,
        vec!["A rendszer alapértelmezett alkalmazása nem tudta megnyitni a kijelölt fájlok 2/3 részét.".to_string()]
    );
    drop(std::fs::remove_file(&ut));
    Ok(())
}

/// Több valódi fájl egy mappában, a megadott képekhez rendelve.
fn valodi_kepek(lemez: &mut Lemez, nev: &str, kepek: &[(usize, &str)]) -> Result<PathBuf, String> {
    let mappa = std::env::temp_dir().join(format!("picarust-1000-{nev}-{}", std::process::id()));
    std::fs::create_dir_all(&mappa).map_err(|hiba| hiba.to_string())?;
    for (id, fajl) in kepek {
        let kep = mappa.join(fajl);
        std::fs::write(&kep, b"kep").map_err(|hiba| hiba.to_string())?;
        lemez.proba.kezelo.allapot.borrow_mut().fotok[*id].ut = kep;
    }
    Ok(mappa)
}

#[test]
fn tobb_kep_megnyitasa_a_kijeloles_sorrendjet_koveti() -> Result<(), String> {
    let mut proba = Proba::uj(680)?;
    // a kijelölés sorrendje eltér a rács sorrendjétől
    proba.kep_kattintas(4, &[])?;
    proba.kep_kattintas(2, &[Key::Control])?;
    proba.kep_kattintas(5, &[Key::Control])?;
    let mut lemez = Lemez::uj(proba, 0);
    let mappa = valodi_kepek(
        &mut lemez,
        "sorrend",
        &[(2, "ketto.jpg"), (4, "negy.jpg"), (5, "ot.jpg")],
    )?;
    let vart: Vec<Vec<String>> = ["negy.jpg", "ketto.jpg", "ot.jpg"]
        .iter()
        .map(|fajl| parancs(&["open", &szovegkent(&mappa.join(fajl))]))
        .collect();

    lemez
        .proba
        .menupont_kattintas("menuFile", "menuFileOpenInEditor")?;
    assert_eq!(lemez.inditasok(3), vart, "a Fájl menü sorrendje");

    // a Ctrl+Shift+O ugyanazt a kijelölést nyitja, ugyanabban a sorrendben
    let ablak = lemez.proba.app.window();
    for text in [
        SharedString::from(Key::Control),
        SharedString::from(Key::Shift),
    ] {
        ablak.dispatch_event(WindowEvent::KeyPressed { text });
    }
    ablak.dispatch_event(WindowEvent::KeyPressed { text: "O".into() });
    ablak.dispatch_event(WindowEvent::KeyReleased { text: "O".into() });
    for text in [
        SharedString::from(Key::Shift),
        SharedString::from(Key::Control),
    ] {
        ablak.dispatch_event(WindowEvent::KeyReleased { text });
    }
    lemez.proba.kezelo.utem(&lemez.proba.app);
    let inditasok = lemez.inditasok(6);
    drop(std::fs::remove_dir_all(&mappa));
    assert_eq!(inditasok.len(), 6, "{inditasok:?}");
    assert_eq!(&inditasok[3..], vart.as_slice(), "a billentyű sorrendje");
    Ok(())
}

#[test]
fn tobb_kep_hibaja_egyetlen_osszegzo_uzenet() -> Result<(), String> {
    let mut proba = Proba::uj(680)?;
    proba.kep_kattintas(4, &[])?;
    proba.kep_kattintas(2, &[Key::Control])?;
    proba.kep_kattintas(5, &[Key::Control])?;
    let mut lemez = Lemez::uj(proba, 0);
    // csak a középső kijelölt kép valódi fájl, a másik kettő hiányzik
    let mappa = valodi_kepek(&mut lemez, "osszegzes", &[(2, "ketto.jpg")])?;

    lemez
        .proba
        .menupont_kattintas("menuFile", "menuFileOpenInEditor")?;
    let kezdet = std::time::Instant::now();
    while lemez
        .proba
        .app
        .global::<TarsitasAllapot>()
        .get_hiba()
        .is_empty()
        && kezdet.elapsed() < std::time::Duration::from_secs(2)
    {
        var_egy_kicsit();
    }
    // az összegzés után sem érkezhet külön üzenet a hiányzó fájlokról
    var_egy_kicsit();
    var_egy_kicsit();
    let hiba = lemez
        .proba
        .app
        .global::<TarsitasAllapot>()
        .get_hiba()
        .to_string();
    let inditasok = lemez.inditasok(1);
    drop(std::fs::remove_dir_all(&mappa));
    assert_eq!(
        hiba,
        "A rendszer alapértelmezett alkalmazása nem tudta megnyitni a kijelölt fájlok 2/3 részét."
    );
    assert_eq!(
        inditasok,
        vec![parancs(&["open", &szovegkent(&mappa.join("ketto.jpg"))])],
        "csak a valódi fájl indult el"
    );
    Ok(())
}

/// Megvárja a hibaablak üzenetét, és még egy kicsit, hogy külön üzenet ne jöjjön.
fn var_hiba(lemez: &Lemez) -> String {
    let kezdet = std::time::Instant::now();
    while lemez
        .proba
        .app
        .global::<TarsitasAllapot>()
        .get_hiba()
        .is_empty()
        && kezdet.elapsed() < std::time::Duration::from_secs(2)
    {
        var_egy_kicsit();
    }
    var_egy_kicsit();
    var_egy_kicsit();
    lemez
        .proba
        .app
        .global::<TarsitasAllapot>()
        .get_hiba()
        .to_string()
}

/// Valódi Ctrl+Shift+O billentyű.
fn ctrl_shift_o(lemez: &mut Lemez) {
    let ablak = lemez.proba.app.window();
    for text in [
        SharedString::from(Key::Control),
        SharedString::from(Key::Shift),
    ] {
        ablak.dispatch_event(WindowEvent::KeyPressed { text });
    }
    ablak.dispatch_event(WindowEvent::KeyPressed { text: "O".into() });
    ablak.dispatch_event(WindowEvent::KeyReleased { text: "O".into() });
    for text in [
        SharedString::from(Key::Shift),
        SharedString::from(Key::Control),
    ] {
        ablak.dispatch_event(WindowEvent::KeyReleased { text });
    }
    lemez.proba.kezelo.utem(&lemez.proba.app);
}

#[test]
fn egyetlen_hibas_fajl_a_fajl_menuben_es_ctrl_shift_o_val_osszegzo_uzenet() -> Result<(), String> {
    let mut proba = Proba::uj(680)?;
    // a kijelölt kép fájlja nincs a lemezen
    proba.kep_kattintas(2, &[])?;
    let mut lemez = Lemez::uj(proba, 0);
    let vart = "A rendszer alapértelmezett alkalmazása nem tudta \
                megnyitni a kijelölt fájlok 1/1 részét.";

    lemez
        .proba
        .menupont_kattintas("menuFile", "menuFileOpenInEditor")?;
    assert_eq!(var_hiba(&lemez), vart, "a Fájl menü összegzése");

    lemez
        .proba
        .app
        .global::<TarsitasAllapot>()
        .set_hiba(SharedString::default());
    ctrl_shift_o(&mut lemez);
    assert_eq!(var_hiba(&lemez), vart, "a Ctrl+Shift+O összegzése");
    Ok(())
}

#[test]
fn a_nezo_fajl_megnyitasa_egyetlen_hibas_fajlnal_egyedi_uzenet() -> Result<(), String> {
    let mut proba = Proba::uj(680)?;
    let (x, y) = proba.cella_kozepe(2)?;
    let mut lemez = Lemez::uj(proba, 0);
    lemez.proba.dupla_kattintas(x, y);
    lemez.jobb_kattintas(500.0, 300.0);
    var_tetel(&mut lemez, "viewerMenuOpenFile")?;
    lemez.helyi_tetel("viewerMenuOpenFile")?;
    assert_eq!(var_hiba(&lemez), "nincs ilyen fájl: album/2.jpg");
    Ok(())
}

/// Az összegző hibaablak a PicasaPy képéhez mérve. A referenciát az
/// `osszegzo_hibaablak_kep_picasapy_1000.py` készíti, amikor lefut, és a
/// `referencia/picasapy-osszegzo-hibaablak-1000/` mappába kerül.
#[test]
fn az_osszegzo_hibaablak_kepe_egyezik_a_picasapyval() -> Result<(), String> {
    let mut proba = Proba::uj(680)?;
    proba.kep_kattintas(4, &[])?;
    proba.kep_kattintas(2, &[Key::Control])?;
    proba.kep_kattintas(5, &[Key::Control])?;
    let mut lemez = Lemez::uj(proba, 0);
    // csak a középső kijelölt kép valódi fájl, a másik kettő hiányzik: 2/3
    let mappa = valodi_kepek(&mut lemez, "osszegzo-ablak", &[(2, "ketto.jpg")])?;
    lemez
        .proba
        .menupont_kattintas("menuFile", "menuFileOpenInEditor")?;
    let hiba = var_hiba(&lemez);
    let cim = lemez
        .proba
        .app
        .global::<TarsitasAllapot>()
        .get_hiba_cim()
        .to_string();
    assert_eq!(cim, "A fájlművelet nem sikerült");
    assert_eq!(
        hiba,
        "A rendszer alapértelmezett alkalmazása nem tudta megnyitni a kijelölt fájlok 2/3 részét."
    );

    let minta = image::open(crate::kepernyokep::picasapy_referencia_fajl(
        "picasapy-osszegzo-hibaablak-1000/osszegzo-hiba.png",
    )?)
    .map_err(|hiba| hiba.to_string())?
    .into_rgb8();
    let (szel, mag) = minta.dimensions();
    // a hibaablak lapja középen áll, az ablak aljától 40 képponttal feljebb végződő
    // területre igazítva, ahogy a PicasaPy `fileOpsErrorDialog` ablaka
    let (bal, fent) = ((1000 - szel) / 2, (680 - 40 - mag) / 2);
    let ablak = ablakkep(&lemez.proba)?;
    let resz = image::imageops::crop_imm(&ablak, bal, fent, szel, mag).to_image();
    drop(std::fs::remove_dir_all(&mappa));
    let eltero = elteres([&resz, &minta], (0, 0, szel, mag), &[], "osszegzo-hiba")?;
    let osszes = (szel * mag) as usize;
    kiir(&format!(
        "FELULETHUSEG: osszegzo-hibaablak terulet={bal},{fent},{szel}x{mag} \
         kuszob=64 eltero={eltero}/{osszes}\n"
    ))?;
    assert!(
        eltero * 100 <= osszes * 5,
        "az összegző hibaablak eltérése 5% fölött: {eltero}/{osszes}"
    );
    Ok(())
}
