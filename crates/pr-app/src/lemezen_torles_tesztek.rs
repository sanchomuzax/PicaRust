use super::{
    bekot_inditoval, bekot_lomtarral, fs, lomtarba, torles_csoportok, torles_szovege,
    torles_vegrehajt, torles_vegrehajt_azonnalival, FeluletiEsemeny, Indito, LomtarFuggveny,
    Platform, TorlesHiba,
};
use crate::feladat::Sorban;
use crate::munkasok::Foto;
use crate::racsmodell::Allapot;
use crate::{AthelyezesAllapot, AthelyezesLap};
use slint::platform::{PointerEventButton, WindowEvent};
use slint::{ComponentHandle, LogicalPosition, PhysicalSize};
use std::{
    cell::RefCell,
    path::{Path, PathBuf},
    rc::Rc,
    sync::Arc,
};
fn proba_mappa(nev: &str) -> Result<PathBuf, String> {
    let gyoker = std::env::temp_dir().join(format!("pr-torles-{nev}-{}", std::process::id()));
    let _ = fs::remove_dir_all(&gyoker);
    fs::create_dir_all(&gyoker).map_err(|e| e.to_string())?;
    Ok(gyoker)
}
fn ir(ut: &PathBuf, tartalom: &[u8]) -> Result<(), String> {
    fs::write(ut, tartalom).map_err(|e| e.to_string())
}
fn olvas(ut: &PathBuf) -> Result<Vec<u8>, String> {
    fs::read(ut).map_err(|e| e.to_string())
}
#[test]
fn a_kep_a_lomtarba_kerul_infofajl_parral() -> Result<(), String> {
    let gyoker = proba_mappa("lomtar")?;
    let (kep, lomtar) = (gyoker.join("Nyaralás 100%.jpg"), gyoker.join("Trash"));
    ir(&kep, b"jpeg")?;
    let (toroltek, hibak) = torles_vegrehajt(vec![kep.clone()], true, Some(lomtar.clone()));
    assert!(hibak.is_empty() && toroltek == [kep.clone()]);
    assert!(!kep.exists(), "a kép a helyén maradt");
    let cel = lomtar.join("files/Nyaralás 100%.jpg");
    assert_eq!(olvas(&cel)?, b"jpeg");
    let info = String::from_utf8_lossy(&olvas(&lomtar.join("info/Nyaralás 100%.jpg.trashinfo"))?)
        .into_owned();
    assert!(info.contains("Nyaral%C3%A1s%20100%25.jpg"), "{info}");
    let datum = info.split("DeletionDate=").nth(1).unwrap_or("").trim();
    assert!(datum.len() == 19 && &datum[10..11] == "T", "{datum}");
    ir(&kep, b"masik")?;
    let cel2 = lomtarba(&kep, Some(&lomtar)).map_err(|e| e.to_string())?;
    assert_eq!(cel2, lomtar.join("files/Nyaralás 100%_1.jpg"));
    assert!(lomtar.join("info/Nyaralás 100%_1.jpg.trashinfo").exists());
    assert_eq!(olvas(&cel)?, b"jpeg");
    ir(&kep, b"jpeg")?;
    let (toroltek, hibak) = torles_vegrehajt(vec![kep.clone()], false, None);
    assert!(hibak.is_empty() && toroltek == [kep.clone()] && !kep.exists());
    assert_eq!(torles_vegrehajt(vec![kep], false, None).1.len(), 1);
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let (uid, csoportok) = super::azonositok().ok_or("nincs azonosító")?;
        let allit = |m| {
            fs::set_permissions(&gyoker, fs::Permissions::from_mode(m)).map_err(|e| e.to_string())
        };
        allit(0o555)?;
        assert!(!super::irhato(&gyoker, uid, &csoportok) && !super::irhato(&gyoker, uid + 1, &[]));
        allit(0o755)?;
        assert!(super::irhato(&gyoker, uid, &csoportok));
    }
    let _ = fs::remove_dir_all(&gyoker);
    Ok(())
}
#[test]
fn a_megse_gomb_valodi_kattintassal_semmit_sem_torol() -> Result<(), String> {
    let gyoker = proba_mappa("megse")?;
    let kep = gyoker.join("a.jpg");
    ir(&kep, b"jpeg")?;
    let (_ablak, app, _orzo) = parbeszed_proba(&gyoker, &kep, None, None)?;
    app.global::<AthelyezesAllapot>().invoke_torles_kert();
    varj_a_parbeszedre(&app);
    let felulet = app.global::<AthelyezesAllapot>();
    assert_eq!(felulet.get_lap(), AthelyezesLap::Megerosites);
    assert_eq!(felulet.get_cim().as_str(), "Elemek törlése");
    assert_eq!(felulet.get_gomb().as_str(), "Kép törlése");
    let hely = LogicalPosition::new(630.0, 406.0);
    let gomb = PointerEventButton::Left;
    for esemeny in [
        WindowEvent::PointerMoved { position: hely },
        WindowEvent::PointerPressed {
            position: hely,
            button: gomb,
        },
        WindowEvent::PointerReleased {
            position: hely,
            button: gomb,
        },
    ] {
        app.window().dispatch_event(esemeny);
    }
    assert_eq!(felulet.get_lap(), AthelyezesLap::Nincs);
    assert!(!felulet.get_torles_jelolo(), "a törlésjelölő beragadt");
    std::thread::sleep(std::time::Duration::from_millis(300));
    slint::platform::update_timers_and_animations();
    assert!(kep.exists(), "Mégse után a fájl eltűnt");
    let _ = fs::remove_dir_all(&gyoker);
    Ok(())
}
#[test]
fn a_megerosites_szovege_a_picasapy_negy_aga_szo_szerint() {
    let esetek = [
        (1, true, "Kép törlése", "Biztosan a Kukába szeretné küldeni a kijelölt fájlt? (Így az összes olyan albumból is el fog tűnni, amelyben eddig látható volt.)"),
        (3, true, "Elemek törlése", "Biztosan a Kukába szeretné küldeni a(z) 3 kijelölt elemet?\n(Így az összes olyan albumból is el fognak tűnni, amelyben eddig láthatók voltak.)"),
        (1, false, "Fájl törlése", "Biztosan végleg törli a kijelölt fájlt? (A művelet nem vonható vissza.)"),
        (2, false, "Fájlok törlése", "Biztosan törli a kijelölt 2 fájlt? (A művelet nem vonható vissza.)"),
    ];
    for (db, l, g, u) in esetek {
        assert_eq!(torles_szovege(db, l), ("Elemek törlése", u.into(), g));
    }
}
#[test]
fn a_kiserok_es_ini_szakaszaik_a_keppel_egyutt_mennek() -> Result<(), String> {
    let gyoker = proba_mappa("kiserok")?;
    let kep = gyoker.join("a.jpg");
    ir(&kep, b"jpeg")?;
    let eredetiek = gyoker.join(".picasaoriginals");
    let pillanatok = eredetiek.join(".picasapy-snapshots");
    fs::create_dir_all(&pillanatok).map_err(|e| e.to_string())?;
    ir(&eredetiek.join("a.jpg"), b"eredeti")?;
    ir(&eredetiek.join("a.1.jpg"), b"regi-pillanat")?;
    ir(&pillanatok.join("a.2.jpg"), b"uj-pillanat")?;
    ir(&gyoker.join("a.3.jpg"), b"onallo")?;
    ir(&eredetiek.join("a.3.jpg"), b"idegen-eredeti")?;
    ir(
        &eredetiek.join(".picasa.ini"),
        b"[a.jpg]\nstar=yes\n[a.1.jpg]\nstar=yes\n[mas.jpg]\nstar=yes\n",
    )?;
    ir(
        &gyoker.join(".picasa.ini"),
        b"[a.jpg]\nstar=yes\n[mas.jpg]\nstar=yes\n",
    )?;
    let lomtar = gyoker.join("Trash");
    let (toroltek, hibak) = torles_vegrehajt(vec![kep.clone()], true, Some(lomtar.clone()));
    assert!(hibak.is_empty(), "{hibak:?}");
    assert_eq!(toroltek, [kep]);
    for nev in ["a.jpg", "a.1.jpg", "a.2.jpg"] {
        assert!(
            lomtar.join("files").join(nev).exists(),
            "{nev} nincs a lomtárban"
        );
        assert!(
            lomtar
                .join("info")
                .join(format!("{nev}.trashinfo"))
                .exists(),
            "{nev} trashinfo párja hiányzik"
        );
    }
    assert!(eredetiek.join("a.3.jpg").exists(), "idegen eredeti elment");
    let ini = String::from_utf8_lossy(&olvas(&eredetiek.join(".picasa.ini"))?).into_owned();
    assert!(
        !ini.contains("[a.jpg]") && !ini.contains("[a.1.jpg]"),
        "{ini}"
    );
    assert!(ini.contains("[mas.jpg]"), "{ini}");
    let fo_ini = String::from_utf8_lossy(&olvas(&gyoker.join(".picasa.ini"))?).into_owned();
    assert!(
        fo_ini.contains("[a.jpg]") && fo_ini.contains("[mas.jpg]"),
        "a kép saját szakasza elveszett: {fo_ini}"
    );
    let _ = fs::remove_dir_all(&gyoker);
    Ok(())
}
#[test]
fn az_enter_es_az_esc_is_megse_a_torles_parbeszeden() -> Result<(), String> {
    let gyoker = proba_mappa("billentyu")?;
    let kep = gyoker.join("a.jpg");
    ir(&kep, b"jpeg")?;
    let (_ablak, app, _orzo) = parbeszed_proba(&gyoker, &kep, None, None)?;
    for billentyu in [slint::platform::Key::Return, slint::platform::Key::Escape] {
        app.global::<AthelyezesAllapot>().invoke_torles_kert();
        varj_a_parbeszedre(&app);
        app.window().dispatch_event(WindowEvent::KeyPressed {
            text: billentyu.into(),
        });
        app.window().dispatch_event(WindowEvent::KeyReleased {
            text: billentyu.into(),
        });
        assert_eq!(
            app.global::<AthelyezesAllapot>().get_lap(),
            AthelyezesLap::Nincs,
            "{billentyu:?} nem zárta be a párbeszédet"
        );
        std::thread::sleep(std::time::Duration::from_millis(200));
        slint::platform::update_timers_and_animations();
        assert!(kep.exists(), "{billentyu:?} törölt");
    }
    let _ = fs::remove_dir_all(&gyoker);
    Ok(())
}
#[test]
fn a_torles_parbeszed_felulethuseg_merese() -> Result<(), String> {
    let gyoker = proba_mappa("meres")?;
    let kep = gyoker.join("a.jpg");
    ir(&kep, b"jpeg")?;
    let (ablak, app, _orzo) = parbeszed_proba(&gyoker, &kep, None, None)?;
    app.global::<AthelyezesAllapot>().invoke_torles_kert();
    varj_a_parbeszedre(&app);
    assert_eq!(
        app.global::<AthelyezesAllapot>().get_lap(),
        AthelyezesLap::Megerosites
    );
    slint::platform::update_timers_and_animations();
    ablak.request_redraw();
    let mut puffer = vec![slint::Rgb8Pixel::default(); 1000 * 680];
    ablak.draw_if_needed(|rajzolo| {
        rajzolo.render(&mut puffer, 1000);
    });
    let nyers: Vec<u8> = puffer.iter().flat_map(|p| [p.r, p.g, p.b]).collect();
    let sajat = image::RgbImage::from_raw(1000, 680, nyers).ok_or("rossz képméret")?;
    let minta = image::open(crate::kepernyokep::picasapy_referencia_fajl(
        "picasapy-torles/picasapy-torles-megerosites.png",
    )?)
    .map_err(|hiba| hiba.to_string())?
    .into_rgb8();
    let (x, y, szel, mag) = (334, 253, 332, 174);
    let a = image::imageops::crop_imm(&sajat, x, y, szel, mag).to_image();
    let b = image::imageops::crop_imm(&minta, x, y, szel, mag).to_image();
    let e = crate::kepernyokep::kepek_osszevetese(&a, &b, 64)?;
    std::io::Write::write_all(
        &mut std::io::stdout(),
        format!(
            "FELULETHUSEG: torles-parbeszed terulet={x},{y},{szel}x{mag} kuszob=64 eltero={}/{}\n",
            e.eltero_pixel, e.osszes_pixel
        )
        .as_bytes(),
    )
    .map_err(|hiba| hiba.to_string())?;
    assert!(
        e.eltero_pixel * 100 <= e.osszes_pixel * 5,
        "a párbeszéd eltérése 5% fölött: {}/{}",
        e.eltero_pixel,
        e.osszes_pixel
    );
    let _ = fs::remove_dir_all(&gyoker);
    Ok(())
}
struct SosemIndit;
impl Indito for SosemIndit {
    fn indit(&self, _parancs: &super::Parancssor) -> std::io::Result<super::Varakozas> {
        Err(std::io::Error::other("a próba nem indít fájlkezelőt"))
    }
}
fn parbeszed_proba(
    gyoker: &Path,
    kep: &Path,
    gyorstar: Option<PathBuf>,
    iro: Option<Rc<crate::beallitas_tar::BeallitasIro>>,
) -> Result<
    (
        Rc<slint::platform::software_renderer::MinimalSoftwareWindow>,
        crate::AppWindow,
        super::Orzo,
    ),
    String,
> {
    let kepek = [kep.to_path_buf()];
    parbeszed_proba_lomtarral(gyoker, &kepek, gyorstar, iro, None, None)
}
fn parbeszed_proba_lomtarral(
    gyoker: &Path,
    kepek: &[PathBuf],
    gyorstar: Option<PathBuf>,
    iro: Option<Rc<crate::beallitas_tar::BeallitasIro>>,
    lomtar_fuggveny: Option<LomtarFuggveny>,
    felulet_ki: Option<std::sync::mpsc::Sender<FeluletiEsemeny>>,
) -> Result<
    (
        Rc<slint::platform::software_renderer::MinimalSoftwareWindow>,
        crate::AppWindow,
        super::Orzo,
    ),
    String,
> {
    let (ablak, app) = crate::ures_allapot::tesztek::probaablak()?;
    ablak.set_size(PhysicalSize::new(1000, 680));
    let allapot = Rc::new(RefCell::new(Allapot::uj(4, Arc::new(Sorban::uj()))));
    for kep in kepek {
        allapot.borrow_mut().fotok.push(Foto {
            ut: kep.clone(),
            meret: 4,
            mtime_ns: 0,
        });
    }
    let kijeloles: Vec<usize> = (0..kepek.len()).collect();
    allapot.borrow_mut().kijeloles_frissit(&kijeloles);
    let (sajat_ki, _felulet_be) = std::sync::mpsc::channel();
    let felulet_ki = felulet_ki.unwrap_or(sajat_ki);
    let orzo = match lomtar_fuggveny {
        Some(fuggveny) => bekot_lomtarral(
            &app,
            &allapot,
            Platform::futo(),
            Arc::new(SosemIndit),
            felulet_ki,
            (Some(gyoker.join("Trash")), fuggveny),
            (gyorstar, iro),
        ),
        None => bekot_inditoval(
            &app,
            &allapot,
            Platform::futo(),
            Arc::new(SosemIndit),
            felulet_ki,
            Some(gyoker.join("Trash")),
            (gyorstar, iro),
        ),
    };
    Ok((ablak, app, orzo))
}
fn varj_a_parbeszedre(app: &crate::AppWindow) {
    let mut varakozas = 0;
    while app.global::<AthelyezesAllapot>().get_lap() != AthelyezesLap::Megerosites
        && varakozas < 100
    {
        slint::platform::update_timers_and_animations();
        std::thread::sleep(std::time::Duration::from_millis(20));
        varakozas += 1;
    }
    assert_eq!(
        app.global::<AthelyezesAllapot>().get_lap(),
        AthelyezesLap::Megerosites
    );
}
fn varj_amig(mut feltetel: impl FnMut() -> bool) {
    for _ in 0..100 {
        if !feltetel() {
            break;
        }
        slint::platform::update_timers_and_animations();
        std::thread::sleep(std::time::Duration::from_millis(20));
    }
}
#[test]
fn a_dupla_torleskeres_nem_nyit_masodik_kerdest() -> Result<(), String> {
    let gyoker = proba_mappa("dupla")?;
    let kep = gyoker.join("a.jpg");
    ir(&kep, b"jpeg")?;
    let (_ablak, app, _orzo) = parbeszed_proba(&gyoker, &kep, None, None)?;
    let felulet = app.global::<AthelyezesAllapot>();
    felulet.invoke_torles_kert();
    felulet.invoke_torles_kert();
    felulet.invoke_torles_kert();
    varj_a_parbeszedre(&app);
    felulet.invoke_torles_valasz(0);
    assert_eq!(felulet.get_lap(), AthelyezesLap::Nincs);
    for _ in 0..25 {
        slint::platform::update_timers_and_animations();
        std::thread::sleep(std::time::Duration::from_millis(20));
        assert_eq!(
            felulet.get_lap(),
            AthelyezesLap::Nincs,
            "a második kérés kérdése felugrott Mégse után"
        );
    }
    assert!(kep.exists());
    let _ = fs::remove_dir_all(&gyoker);
    Ok(())
}
#[test]
fn a_ne_kerdezzen_jelolo_a_jo_kulcsra_ment_es_elnyom() -> Result<(), String> {
    let gyoker = proba_mappa("nekerdezzen")?;
    let gyorstar = gyoker.join("gyorstar");
    fs::create_dir_all(&gyorstar).map_err(|e| e.to_string())?;
    let kep = gyoker.join("a.jpg");
    ir(&kep, b"jpeg")?;
    let iro = Rc::new(crate::beallitas_tar::BeallitasIro::indit(gyorstar.clone()));
    let (_ablak, app, _orzo) =
        parbeszed_proba(&gyoker, &kep, Some(gyorstar.clone()), Some(Rc::clone(&iro)))?;
    let felulet = app.global::<AthelyezesAllapot>();
    felulet.invoke_torles_kert();
    varj_a_parbeszedre(&app);
    felulet.set_torles_ne_kerdezzen(true);
    felulet.invoke_torles_valasz(1);
    varj_amig(|| kep.exists());
    assert!(!kep.exists(), "a jóváhagyott törlés nem ment végbe");
    varj_amig(|| {
        crate::beallitas_tar::ertek(&gyorstar, "confirm/delete/remember").as_deref() != Some("true")
    });
    assert_eq!(
        crate::beallitas_tar::ertek(&gyorstar, "confirm/delete/remember").as_deref(),
        Some("true")
    );
    assert_eq!(
        crate::beallitas_tar::ertek(&gyorstar, "confirm/deletePermanently/remember"),
        None,
        "a végleges ág kulcsa is elnémult"
    );
    for _ in 0..15 {
        slint::platform::update_timers_and_animations();
        std::thread::sleep(std::time::Duration::from_millis(20));
    }
    ir(&kep, b"jpeg")?;
    felulet.invoke_torles_kert();
    varj_amig(|| {
        assert_ne!(
            felulet.get_lap(),
            AthelyezesLap::Megerosites,
            "elnyomott kérdés mégis megnyílt"
        );
        kep.exists()
    });
    assert!(!kep.exists(), "az elnyomott törlés nem ment végbe");
    drop(iro);
    let _ = fs::remove_dir_all(&gyoker);
    Ok(())
}
#[test]
fn a_hibaagak_es_kisero_szabalyok() -> Result<(), String> {
    let gyoker = proba_mappa("hibaag")?;
    let kep = gyoker.join("a.jpg");
    ir(&kep, b"jpeg")?;
    let eredetiek = gyoker.join(".picasaoriginals");
    let pillanatok = eredetiek.join(".picasapy-snapshots");
    fs::create_dir_all(&pillanatok).map_err(|e| e.to_string())?;
    ir(&eredetiek.join("a.+5.jpg"), b"nem-pillanat")?;
    ir(&pillanatok.join("a.5.jpg"), b"pillanat")?;
    let lomtar = gyoker.join("Trash");
    let (toroltek, hibak) = torles_vegrehajt(vec![kep.clone()], true, Some(lomtar.clone()));
    assert!(hibak.is_empty() && toroltek == [kep], "{hibak:?}");
    assert!(eredetiek.join("a.+5.jpg").exists(), "a +5-ös fájl elment");
    assert!(lomtar.join("files/a.5.jpg").exists());
    assert!(!pillanatok.exists(), "az üres pillanatkép-mappa ott maradt");
    let kep2 = gyoker.join("b.jpg");
    ir(&kep2, b"jpeg")?;
    let eredeti2 = gyoker.join("Originals");
    fs::create_dir_all(&eredeti2).map_err(|e| e.to_string())?;
    ir(&eredeti2.join("b.jpg"), b"eredeti")?;
    let rossz_lomtar = gyoker.join("rossz-trash");
    ir(&rossz_lomtar, b"ez fajl, nem mappa")?;
    let (toroltek, hibak) = torles_vegrehajt(vec![kep2.clone()], true, Some(rossz_lomtar));
    assert!(toroltek.is_empty() && !hibak.is_empty(), "{hibak:?}");
    assert!(kep2.exists(), "bukott lomtárazásnál a kép eltűnt");
    assert!(
        eredeti2.join("b.jpg").exists(),
        "a kísérő nem került vissza"
    );
    let kep3 = gyoker.join("c.jpg");
    fs::create_dir_all(&kep3).map_err(|e| e.to_string())?;
    let (toroltek, hibak) = torles_vegrehajt(vec![kep3.clone()], false, None);
    assert!(toroltek.is_empty());
    assert!(
        hibak.iter().any(|h| h.contains("c.jpg")),
        "a hiba nem nevezi meg a fájlt: {hibak:?}"
    );
    assert!(kep3.exists());
    #[cfg(unix)]
    {
        use std::os::unix::ffi::OsStringExt;
        let nev = std::ffi::OsString::from_vec(b"rossz-\xff.jpg".to_vec());
        let kep4 = gyoker.join(&nev);
        ir(&kep4, b"jpeg")?;
        ir(&eredeti2.join(&nev), b"eredeti")?;
        let (toroltek, hibak) = torles_vegrehajt(vec![kep4.clone()], true, Some(lomtar.clone()));
        assert!(hibak.is_empty() && toroltek == [kep4], "{hibak:?}");
        assert!(
            !eredeti2.join(&nev).exists(),
            "a nem UTF-8 kísérő árván maradt"
        );
    }
    let kepmappa = gyoker.join("csak-kep");
    fs::create_dir_all(kepmappa.join("Originals")).map_err(|e| e.to_string())?;
    ir(&kepmappa.join("d.jpg"), b"jpeg")?;
    ir(&kepmappa.join("Originals/d.jpg"), b"eredeti")?;
    let (toroltek, hibak) = torles_vegrehajt(vec![kepmappa.join("d.jpg")], false, None);
    assert!(hibak.is_empty() && toroltek.len() == 1, "{hibak:?}");
    assert!(
        kepmappa.is_dir() && !kepmappa.join("Originals").exists(),
        "képmappa/kísérőmappa"
    );
    let csoportok = torles_csoportok(
        vec![
            PathBuf::from("/a.jpg"),
            PathBuf::from("/b.jpg"),
            PathBuf::from("/c.jpg"),
        ],
        |ut| ut != Path::new("/b.jpg"),
    );
    assert_eq!(csoportok.len(), 2);
    assert!(csoportok[0].1 && csoportok[0].0.len() == 2);
    assert_eq!(csoportok[1], (vec![PathBuf::from("/b.jpg")], false));
    let _ = fs::remove_dir_all(&gyoker);
    Ok(())
}

#[test]
fn a_lomtar_nelkuli_kep_kulon_kerdest_kap_es_csak_jovahagyasra_torlodik() -> Result<(), String> {
    let gyoker = proba_mappa("azonnali")?;
    let kep = gyoker.join("a.jpg");
    ir(&kep, b"jpeg")?;
    ir(
        &gyoker.join(".picasa.ini"),
        b"[a.jpg]\nstar=yes\n[mas.jpg]\nstar=yes\n",
    )?;
    let eredetiek = gyoker.join("Originals");
    fs::create_dir_all(&eredetiek).map_err(|e| e.to_string())?;
    ir(&eredetiek.join("a.jpg"), b"eredeti")?;
    ir(&eredetiek.join(".picasa.ini"), b"[a.jpg]\nstar=yes\n")?;
    // a 15-ös válasz saját hiba: a kép nem kerülhet a lomtárba, érintetlen marad
    let tizenot: LomtarFuggveny = Arc::new(|_, _| Err(TorlesHiba::Azonnali));
    let (toroltek, hibak, azonnali) =
        torles_vegrehajt_azonnalival(vec![kep.clone()], true, None, &*tizenot);
    assert!(toroltek.is_empty() && hibak.is_empty(), "{hibak:?}");
    assert_eq!(azonnali, std::slice::from_ref(&kep));
    assert!(kep.exists(), "a kép a kérdés előtt eltűnt");
    // csak a parancs 15-ös kódja kér külön kérdést
    let hiba = |kod| TorlesHiba::from((kod, "sikertelen".to_owned()));
    assert!(matches!(hiba(Some(15)), TorlesHiba::Azonnali));
    assert!(matches!(hiba(Some(2)), TorlesHiba::Uzenet(_)));
    assert!(matches!(hiba(None), TorlesHiba::Uzenet(_)));
    // más hiba nem indít végleges törlést
    let mas_hiba: LomtarFuggveny =
        Arc::new(|_, _| Err(TorlesHiba::Uzenet("a lomtár nem elérhető".into())));
    let (_, hibak, azonnali) =
        torles_vegrehajt_azonnalival(vec![kep.clone()], true, None, &*mas_hiba);
    assert_eq!(hibak.len(), 1);
    assert!(azonnali.is_empty() && kep.exists());
    let (felulet_ki, felulet_be) = std::sync::mpsc::channel();
    let (_ablak, app, _orzo) = parbeszed_proba_lomtarral(
        &gyoker,
        std::slice::from_ref(&kep),
        None,
        None,
        Some(tizenot),
        Some(felulet_ki),
    )?;
    let felulet = app.global::<AthelyezesAllapot>();
    let kattint = |x: f32, y: f32| {
        let hely = LogicalPosition::new(x, y);
        for esemeny in [
            WindowEvent::PointerMoved { position: hely },
            WindowEvent::PointerPressed {
                position: hely,
                button: PointerEventButton::Left,
            },
            WindowEvent::PointerReleased {
                position: hely,
                button: PointerEventButton::Left,
            },
        ] {
            app.window().dispatch_event(esemeny);
        }
    };
    // Esc és Enter is Mégse a külön kérdésnél
    for billentyu in [slint::platform::Key::Escape, slint::platform::Key::Return] {
        felulet.invoke_torles_kert();
        varj_a_parbeszedre(&app);
        felulet.invoke_torles_valasz(1);
        varj_amig(|| !felulet.get_torles_azonnali());
        assert!(
            felulet.get_torles_azonnali(),
            "a külön kérdés nem nyílt meg"
        );
        app.window().dispatch_event(WindowEvent::KeyPressed {
            text: billentyu.into(),
        });
        app.window().dispatch_event(WindowEvent::KeyReleased {
            text: billentyu.into(),
        });
        varj_amig(|| felulet.get_torles_azonnali());
        std::thread::sleep(std::time::Duration::from_millis(300));
        assert!(
            !felulet.get_torles_azonnali() && kep.exists(),
            "{billentyu:?} törölt"
        );
    }
    for jovahagyas in [false, true] {
        felulet.invoke_torles_kert();
        varj_a_parbeszedre(&app);
        felulet.invoke_torles_valasz(1);
        varj_amig(|| !felulet.get_torles_azonnali());
        assert!(
            felulet.get_torles_azonnali(),
            "a külön kérdés nem nyílt meg"
        );
        assert_eq!(felulet.get_cim().as_str(), "Elemek törlése");
        assert_eq!(felulet.get_gomb().as_str(), "Törlés");
        assert_eq!(
            felulet.get_szoveg().as_str(),
            "A fájl nem helyezhető át a Kukába, a program azonnal törölni fogja. Biztosan folytatja a műveletet?"
        );
        assert!(
            !felulet.get_torles_emlekezo(),
            "ne kérdezzen jelölő látszik"
        );
        assert!(kep.exists(), "a kép a válasz előtt eltűnt");
        // a Mégse, illetve a Törlés gomb valódi kattintással
        if jovahagyas {
            std::thread::sleep(std::time::Duration::from_millis(450));
            kattint(567.0, 377.0);
        } else {
            kattint(631.0, 377.0);
        }
        varj_amig(|| felulet.get_torles_azonnali());
        assert!(!felulet.get_torles_azonnali() && !felulet.get_torles_jelolo());
        if jovahagyas {
            // a jelzés a törlés legvégén jön, addigra a kísérők is rendben vannak
            let mut kesz = Vec::new();
            varj_amig(|| {
                while let Ok(jel) = felulet_be.try_recv() {
                    if let FeluletiEsemeny::TorlesKesz(utak) = jel {
                        kesz.extend(utak);
                    }
                }
                kesz.is_empty()
            });
            assert_eq!(
                kesz,
                std::slice::from_ref(&kep),
                "a TorlesKesz jelzés hiányzik"
            );
            assert!(!kep.exists(), "elfogadás után a kép nem törlődött");
            // a kísérő törlődik, a kép saját szakasza megmarad, ahogy a PicasaPyban
            assert!(!eredetiek.join("a.jpg").exists(), "a kísérő ott maradt");
            let kisero_ini =
                String::from_utf8_lossy(&olvas(&eredetiek.join(".picasa.ini"))?).into_owned();
            assert!(!kisero_ini.contains("[a.jpg]"), "{kisero_ini}");
            let ini = String::from_utf8_lossy(&olvas(&gyoker.join(".picasa.ini"))?).into_owned();
            assert!(
                ini.contains("[a.jpg]") && ini.contains("[mas.jpg]"),
                "{ini}"
            );
        } else {
            std::thread::sleep(std::time::Duration::from_millis(300));
            slint::platform::update_timers_and_animations();
            assert!(kep.exists(), "Mégse után a kép eltűnt");
        }
    }
    let _ = fs::remove_dir_all(&gyoker);
    Ok(())
}

#[test]
fn a_dupla_kattintas_es_az_idegen_bezaras_nem_torol_veglegesen() -> Result<(), String> {
    let gyoker = proba_mappa("azonnali-dupla")?;
    let (a, b) = (gyoker.join("a.jpg"), gyoker.join("b.jpg"));
    ir(&a, b"jpeg")?;
    ir(&b, b"jpeg")?;
    // kapcsolható lomtár: előbb 15-ös válasz, utána siker mozgatás nélkül
    let mukodik = Arc::new(std::sync::atomic::AtomicBool::new(false));
    let kapcsol = Arc::clone(&mukodik);
    let lomtar: LomtarFuggveny = Arc::new(move |ut, _| {
        if kapcsol.load(std::sync::atomic::Ordering::SeqCst) {
            Ok(ut.to_path_buf())
        } else {
            Err(TorlesHiba::Azonnali)
        }
    });
    let kepek = [a.clone(), b.clone()];
    let (_ablak, app, _orzo) =
        parbeszed_proba_lomtarral(&gyoker, &kepek, None, None, Some(lomtar), None)?;
    let felulet = app.global::<AthelyezesAllapot>();
    let kattint = |x: f32, y: f32| {
        let hely = LogicalPosition::new(x, y);
        for esemeny in [
            WindowEvent::PointerMoved { position: hely },
            WindowEvent::PointerPressed {
                position: hely,
                button: PointerEventButton::Left,
            },
            WindowEvent::PointerReleased {
                position: hely,
                button: PointerEventButton::Left,
            },
        ] {
            app.window().dispatch_event(esemeny);
        }
    };
    let kulon_kerdes = |felulet: &AthelyezesAllapot<'_>| {
        felulet.invoke_torles_kert();
        varj_a_parbeszedre(&app);
        felulet.invoke_torles_valasz(1);
        varj_amig(|| !felulet.get_torles_azonnali());
        assert!(
            felulet.get_torles_azonnali(),
            "a külön kérdés nem nyílt meg"
        );
    };
    kulon_kerdes(&felulet);
    // a nyíláskor még úton lévő kattintás semmit nem töröl
    kattint(567.0, 377.0);
    std::thread::sleep(std::time::Duration::from_millis(450));
    assert!(a.exists() && felulet.get_torles_azonnali());
    // dupla kattintás a Törlés gombra: csak az első kép törlődhet
    kattint(567.0, 377.0);
    kattint(567.0, 377.0);
    varj_amig(|| a.exists());
    std::thread::sleep(std::time::Duration::from_millis(300));
    slint::platform::update_timers_and_animations();
    assert!(!a.exists(), "az első kép nem törlődött");
    assert!(b.exists(), "a dupla kattintás a második képet is törölte");
    assert!(felulet.get_torles_azonnali(), "a második kérdés bezárult");
    // a kiszorított kérdés jön vissza a rögtön kért új törlés helyett
    felulet.set_lap(AthelyezesLap::Osszegzes);
    varj_amig(|| felulet.get_torles_azonnali());
    felulet.set_lap(AthelyezesLap::Nincs);
    felulet.invoke_torles_kert();
    varj_amig(|| !felulet.get_torles_azonnali());
    assert!(
        felulet.get_torles_azonnali(),
        "a várakozó kép kérdése elveszett"
    );
    felulet.invoke_torles_valasz(0);
    // beragadt jelző és működő lomtár: sima kérdés, nem a végleges ág
    mukodik.store(true, std::sync::atomic::Ordering::SeqCst);
    felulet.set_torles_azonnali(true);
    felulet.invoke_torles_kert();
    varj_a_parbeszedre(&app);
    assert!(
        !felulet.get_torles_azonnali(),
        "a beragadt jelző a sima kérdést a végleges ágra vitte"
    );
    felulet.invoke_torles_valasz(1);
    std::thread::sleep(std::time::Duration::from_millis(300));
    slint::platform::update_timers_and_animations();
    assert!(b.exists(), "a sima elfogadás végleg törölte a képet");
    // a már törölt első képre hibaablak jött; amíg nyitva van, a külön kérdés vár
    let tarsitas = app.global::<crate::TarsitasAllapot>();
    assert!(tarsitas.get_hiba().contains("a.jpg"));
    tarsitas.invoke_hiba_bezar();
    // másik párbeszéd alatt a külön kérdés vár, bezárása után nyílik
    mukodik.store(false, std::sync::atomic::Ordering::SeqCst);
    felulet.invoke_torles_kert();
    varj_a_parbeszedre(&app);
    felulet.invoke_torles_valasz(1);
    felulet.set_lap(AthelyezesLap::Osszegzes);
    std::thread::sleep(std::time::Duration::from_millis(300));
    slint::platform::update_timers_and_animations();
    assert!(
        !felulet.get_torles_azonnali() && felulet.get_lap() == AthelyezesLap::Osszegzes,
        "a külön kérdés másik párbeszédre nyílt"
    );
    assert!(b.exists(), "a kép a kérdés előtt eltűnt");
    felulet.set_lap(AthelyezesLap::Nincs);
    // a törölt első kép még ki van jelölve: a hibaablaka itt is a kérdés előtt áll
    assert!(tarsitas.get_hiba().contains("a.jpg"));
    tarsitas.invoke_hiba_bezar();
    varj_amig(|| !felulet.get_torles_azonnali());
    assert!(
        felulet.get_torles_azonnali(),
        "a külön kérdés a bezárás után sem nyílt meg"
    );
    kattint(631.0, 377.0);
    varj_amig(|| felulet.get_torles_azonnali());
    assert!(!felulet.get_torles_azonnali(), "a Mégse nem zárt");
    std::thread::sleep(std::time::Duration::from_millis(300));
    assert!(b.exists(), "Mégse után a kép eltűnt");
    let _ = fs::remove_dir_all(&gyoker);
    Ok(())
}

#[test]
fn a_kiszoritott_kulon_kerdes_ujra_megnyilik_es_az_exportra_var() -> Result<(), String> {
    let gyoker = proba_mappa("azonnali-kiszoritva")?;
    let kep = gyoker.join("a.jpg");
    ir(&kep, b"jpeg")?;
    let lomtar: LomtarFuggveny = Arc::new(|_, _| Err(TorlesHiba::Azonnali));
    let kepek = std::slice::from_ref(&kep);
    let (_ablak, app, _orzo) =
        parbeszed_proba_lomtarral(&gyoker, kepek, None, None, Some(lomtar), None)?;
    let felulet = app.global::<AthelyezesAllapot>();
    // nyitott Exportálás ablak alatt a kérdés vár
    felulet.invoke_torles_kert();
    varj_a_parbeszedre(&app);
    felulet.set_export_nyitva(true);
    felulet.invoke_torles_valasz(1);
    std::thread::sleep(std::time::Duration::from_millis(300));
    slint::platform::update_timers_and_animations();
    assert!(!felulet.get_torles_azonnali(), "az Exportálás alatt nyílt");
    felulet.set_export_nyitva(false);
    varj_amig(|| !felulet.get_torles_azonnali());
    assert!(
        felulet.get_torles_azonnali(),
        "az Exportálás után nem nyílt"
    );
    // másik párbeszéd kiszorítja, majd bezárul: ugyanaz a kérdés jön vissza
    felulet.set_torles_jelolo(false);
    felulet.set_lap(AthelyezesLap::Osszegzes);
    varj_amig(|| felulet.get_torles_azonnali());
    assert!(!felulet.get_torles_azonnali(), "a jelző beragadt");
    felulet.set_lap(AthelyezesLap::Nincs);
    varj_amig(|| !felulet.get_torles_azonnali());
    assert!(felulet.get_torles_azonnali(), "a kérdés nem tért vissza");
    // Mégse után a törlés újra kérhető, a kép megvan
    felulet.invoke_torles_valasz(0);
    assert!(kep.exists() && felulet.get_lap() == AthelyezesLap::Nincs);
    felulet.invoke_torles_kert();
    varj_a_parbeszedre(&app);
    assert_eq!(felulet.get_lap(), AthelyezesLap::Megerosites);
    let _ = fs::remove_dir_all(&gyoker);
    Ok(())
}

#[path = "lemezen_torles_sor_tesztek.rs"]
mod sor;
