//! A #944 független leletének viselkedései: futtatott PicasaPy-bájtok, kilépés közbeni írás,
//! figyelmeztetések, a néző frissítése és az előzmény.

use super::*;
use crate::felulet_generalt::KeptalcaAllapot;
use crate::{EffektAllapot, HibasavAllapot};
use std::collections::{HashMap, HashSet};
use std::sync::mpsc;
use std::thread::JoinHandle;

const VIDEO: &str = "Néhány képet nem sikerült módosítani a fájltípusa miatt. \
    Megjegyzendő, hogy mozgóképekre nem lehet effektusokat alkalmazni.";
const FORGATAS: &str = "Egy vagy több képet nem lehetett elforgatni a fájltípus miatt.";

fn dekod(sor: &str) -> Vec<u8> {
    sor.replace("\\r", "\r").replace("\\n", "\n").into_bytes()
}

fn maszkolt(bajtok: &[u8]) -> String {
    String::from_utf8_lossy(bajtok)
        .split("\r\n")
        .map(|sor| match sor.strip_prefix("backuphash=") {
            Some(ertek) if ertek.parse::<u16>().is_ok() => "backuphash=X",
            _ => sor,
        })
        .collect::<Vec<_>>()
        .join("\r\n")
}

/// Az elvárt bájtokat a futtatott PicasaPy adta (`tests/csoportos_ini_picasapy.py`); minden
/// pont valódi menükattintással fut, a kiinduló állapot: teljes, szakasz nélkül, ini nélkül,
/// meglévő `rotate=` sorral, és a nulla blokkos `text=0;`.
#[test]
fn minden_pont_kattintassal_a_picasapy_bajtjait_irja() -> Eredmeny {
    allapot_nullazasa();
    let minta = fs::read_to_string(picasapy_referencia_fajl("picasapy-csoportos/ini.txt")?)
        .map_err(|hiba| hiba.to_string())?;
    let jpg = fs::read(picasapy_referencia_fajl(
        "picasapy-idobelyeg/bemenet_1.jpg",
    )?)
    .map_err(|hiba| hiba.to_string())?;
    let mut kiindulas = HashMap::new();
    let mut esetek = Vec::new();
    for sor in minta.lines() {
        match sor.split('|').collect::<Vec<_>>()[..] {
            ["kiindulas", allapot, tartalom] => {
                kiindulas.insert(allapot, (tartalom != "-").then(|| dekod(tartalom)));
            }
            ["eredmeny", pont, allapot, tartalom] => esetek.push((pont, allapot, dekod(tartalom))),
            _ => return Err(format!("ismeretlen mintasor: {sor}")),
        }
    }
    assert_eq!(esetek.len(), 41, "a minta hiányos");
    let tar = Tar::uj("csoportos-picasapy-bajt")?;
    let (lib, gyorstar) = (tar.mappa("keptar")?, tar.mappa("gyorstar")?);
    let mappa_neve = |pont: &str, allapot: &str| lib.join(format!("{pont}--{allapot}"));
    for (pont, allapot, _) in &esetek {
        let mappa = mappa_neve(pont, allapot);
        ir(&mappa.join("kep-0.jpg"), &jpg)?;
        if let Some(Some(tartalom)) = kiindulas.get(allapot) {
            ir(&mappa.join(".picasa.ini"), tartalom)?;
        }
    }
    let (mut proba, _orzo) = indit_proba(&gyorstar, &lib)?;
    utemek(&mut proba, 4);
    let mut eltero = Vec::new();
    for (pont, allapot, vart) in &esetek {
        let mappa = mappa_neve(pont, allapot);
        let kep = mappa.join("kep-0.jpg");
        let index = proba
            .kezelo
            .allapot
            .borrow()
            .fotok
            .iter()
            .position(|foto| foto.ut == kep)
            .ok_or_else(|| format!("nincs a rácsban: {pont} {allapot}"))?;
        let ini_ut = mappa.join(".picasa.ini");
        let elotte = fs::read(&ini_ut).ok();
        proba.kep_kattintas(index, &[])?;
        assert_eq!(proba.kijelolt(), [index]);
        proba.menupont_kattintas("menuPicture", pont)?;
        let veg = Instant::now() + Duration::from_secs(5);
        // Windowson a fájlcsere közben az olvasás átmenetileg hibázik: az még nem a kész írás
        let vart = String::from_utf8_lossy(vart);
        let kesz = |most: std::io::Result<Vec<u8>>| match most {
            Ok(most) => maszkolt(&most) == vart && Some(&most) != elotte.as_ref(),
            Err(_) => false,
        };
        while !kesz(fs::read(&ini_ut)) && Instant::now() < veg {
            std::thread::sleep(Duration::from_millis(20));
            utemek(&mut proba, 1);
        }
        let kapott = fs::read(&ini_ut).unwrap_or_default();
        if maszkolt(&kapott) != vart {
            eltero.push(format!("{pont} {allapot}: {:?}", maszkolt(&kapott)));
        }
    }
    assert!(eltero.is_empty(), "{}", eltero.join("\n"));
    Ok(())
}

/// A mappa `.picasa.ini`-jének zárját tartja: az odaíró köteg addig áll, míg el nem engedik.
fn zarol(ini: PathBuf) -> Result<(mpsc::Sender<()>, JoinHandle<()>), String> {
    let (kesz_ki, kesz_be) = mpsc::channel();
    let (elenged_ki, elenged_be) = mpsc::channel::<()>();
    let szal = std::thread::spawn(move || {
        let _ = pr_ini::iras::dokumentum_frissit(&ini, false, |regi| {
            let _ = kesz_ki.send(());
            let _ = elenged_be.recv_timeout(Duration::from_secs(20));
            Ok(regi.clone())
        });
    });
    kesz_be
        .recv_timeout(Duration::from_secs(5))
        .map_err(|hiba| hiba.to_string())?;
    Ok((elenged_ki, szal))
}

/// Megvárja, hogy a köteg a zárolt mappánál álljon, majd úgy zárja be a programot, hogy az
/// írás csak a bezárás közben folytatódhat.
fn bezaras_irat_kozben(
    proba: &mut Proba,
    orzo: super::super::Orzo,
    mappa: &Path,
    zar: (mpsc::Sender<()>, JoinHandle<()>),
) -> Eredmeny {
    let mappak = HashSet::from([mappa.to_path_buf()]);
    var(proba, "a köteg elindulása", |_| {
        crate::sajat_iras::allas(&mappak).0 > 0
    })?;
    let (elenged, zarolo) = zar;
    let kesobb = std::thread::spawn(move || {
        std::thread::sleep(Duration::from_millis(300));
        let _ = elenged.send(());
    });
    drop(orzo);
    kesobb.join().map_err(|_| "az elengedő szál elszállt")?;
    zarolo.join().map_err(|_| "a zároló szál elszállt")?;
    Ok(())
}

/// Kilépéskor a futó effekt épp írt mappája elkészül, a többi érintetlen; a mögötte várakozó
/// forgatás viszont minden mappán végigmegy.
#[test]
fn kilepeskor_a_futo_effekt_mappaja_elkeszul_a_varakozo_forgatas_vegigmegy() -> Eredmeny {
    let (mut proba, _tar, mappa, orzo) = felulettel("csoportos-kilepes-effekt")?;
    let mappa2 = mappa.with_file_name("mappa2");
    ket_mappas_kijeloles(&mut proba, 3);
    let zar = zarol(mappa.join(".picasa.ini"))?;
    proba.menupont_kattintas("menuPicture", "menuBatchSepia")?;
    proba.menupont_kattintas("menuPicture", "menuBatchRotateRight")?;
    bezaras_irat_kozben(&mut proba, orzo, &mappa, zar)?;
    let (elso, masodik) = (ini(&mappa), ini(&mappa2));
    assert!(elso.contains("sepia=1;sepia=1;"), "{elso}");
    assert!(elso.contains("rotate=rotate(1)"), "{elso}");
    assert!(masodik.contains("rotate=rotate(1)"), "{masodik}");
    assert!(
        !masodik.contains("sepia"),
        "a második mappa effektet kapott: {masodik}"
    );
    Ok(())
}

#[test]
fn kilepeskor_a_forgatas_es_a_varakozo_szoveg_minden_mappan_vegigmegy() -> Eredmeny {
    let (mut proba, _tar, mappa, orzo) = felulettel("csoportos-kilepes-forgatas")?;
    let mappa2 = mappa.with_file_name("mappa2");
    ir(
        &mappa2.join(".picasa.ini"),
        format!("[d.jpg]\nfilters=warm=1;\n{SZOVEG}\n").as_bytes(),
    )?;
    ket_mappas_kijeloles(&mut proba, 3);
    let zar = zarol(mappa.join(".picasa.ini"))?;
    proba.menupont_kattintas("menuPicture", "menuBatchRotateRight")?;
    proba.menupont_kattintas("menuPicture", "menuPictureHideText")?;
    bezaras_irat_kozben(&mut proba, orzo, &mappa, zar)?;
    for mappa in [&mappa, &mappa2] {
        let tartalom = ini(mappa);
        assert!(tartalom.contains("rotate=rotate(1)"), "{tartalom}");
        assert!(tartalom.contains("textactive=0"), "{tartalom}");
    }
    Ok(())
}

#[test]
fn kilepeskor_a_visszavonas_minden_mappan_vegigmegy() -> Eredmeny {
    let (mut proba, _tar, mappa, orzo) = felulettel("csoportos-kilepes-visszavonas")?;
    let mappa2 = mappa.with_file_name("mappa2");
    ket_mappas_kijeloles(&mut proba, 3);
    proba.menupont_kattintas("menuPicture", "menuBatchSepia")?;
    var(&mut proba, "kétmappás effekt", |_| van_visszavonas())?;
    assert!(ini(&mappa2).contains("sepia"));
    let zar = zarol(mappa.join(".picasa.ini"))?;
    proba.menupont_kattintas("menuEdit", "menuEditUndoBatchEdit")?;
    bezaras_irat_kozben(&mut proba, orzo, &mappa, zar)?;
    assert!(!ini(&mappa).contains("sepia=1;sepia"), "{}", ini(&mappa));
    assert!(!ini(&mappa2).contains("sepia"), "{}", ini(&mappa2));
    Ok(())
}

#[test]
fn hibas_mappa_mellett_is_szol_a_kihagyott_videorol() -> Eredmeny {
    let (mut proba, _tar, mappa, _orzo) = felulettel("csoportos-video-hiba")?;
    // a biztonsági mentés helyén mappa áll: az első mappa írása nem sikerül
    fs::create_dir_all(mappa.join(".picasa.ini.bak")).map_err(|hiba| hiba.to_string())?;
    ket_mappas_kijeloles(&mut proba, 4);
    proba.menupont_kattintas("menuPicture", "menuBatchBlackWhite")?;
    var(&mut proba, "hibasáv és videós figyelmeztetés", |proba| {
        let jelzes = proba.app.global::<TarsitasAllapot>().get_hiba();
        let sav = proba.app.global::<HibasavAllapot>().get_szoveg();
        jelzes.as_str() == VIDEO && !sav.is_empty()
    })
}

#[test]
fn a_forgatas_videos_figyelmeztetese_a_kattintaskor_latszik() -> Eredmeny {
    let (mut proba, _tar, mappa, _orzo) = felulettel("csoportos-forgatas-video")?;
    proba.kep_kattintas(3, &[])?;
    proba.kep_kattintas(4, &[Key::Control])?;
    proba.menupont_kattintas("menuPicture", "menuBatchRotateRight")?;
    assert_eq!(
        proba.app.global::<TarsitasAllapot>().get_hiba().as_str(),
        FORGATAS
    );
    let mappa2 = mappa.with_file_name("mappa2");
    var(&mut proba, "forgatás", |_| {
        ini(&mappa2).contains("rotate=rotate(1)")
    })?;
    assert!(!ini(&mappa2).contains("film.mp4"));
    Ok(())
}

fn kijelzo(proba: &Proba) -> Vec<u8> {
    proba
        .app
        .get_nezo_kijelzo()
        .to_rgb8()
        .map_or_else(Vec::new, |kep| kep.as_bytes().to_vec())
}

/// Megnyitja a képet, és megvárja, hogy a néző képe és a felirata beálljon.
fn nezot_nyit(proba: &mut Proba, index: usize) -> Eredmeny {
    assert!(proba.kezelo.nyiss_nezot(&proba.app, index));
    var(proba, "nézőkép", |proba| {
        proba.app.get_nezo_kep().size().width > 0
            && proba.app.get_szerkeszto_allapot().szerkesztheto
    })?;
    nyugalom(proba);
    Ok(())
}

fn nyugalom(proba: &mut Proba) {
    for _ in 0..40 {
        std::thread::sleep(Duration::from_millis(20));
        utemek(proba, 1);
    }
}

#[test]
fn a_nezoben_a_szoveg_elrejtese_es_a_forgatas_azonnal_latszik() -> Eredmeny {
    let (mut proba, _tar, mappa, _orzo) = felulettel("csoportos-nezo-szoveg")?;
    nezot_nyit(&mut proba, 0)?;
    let elotte = kijelzo(&proba);
    assert!(!elotte.is_empty(), "a néző nem rajzolt képet");
    proba.menupont_kattintas("menuPicture", "menuPictureHideText")?;
    var(&mut proba, "a felirat eltűnése a nézőben", |proba| {
        ini(&mappa).matches("textactive=0").count() == 2 && kijelzo(proba) != elotte
    })?;
    assert_eq!(proba.app.get_nezo_forgatas(), 0);
    proba.menupont_kattintas("menuPicture", "menuBatchRotateRight")?;
    var(&mut proba, "a forgatás a nézőben", |proba| {
        proba.app.get_nezo_forgatas() == 1
    })
}

/// Az 5. nyitott kérdés: a nézőben nyitva hagyott paraméterpanel nem marad a könyvtárra.
#[test]
fn a_nezo_bezarasa_utan_az_almenu_nem_marad_szurke() -> Eredmeny {
    let (mut proba, _tar, _mappa, _orzo) = felulettel("csoportos-parameterpanel")?;
    nezot_nyit(&mut proba, 0)?;
    proba.menupont_kattintas("menuPicture", "menuBatchSharpen")?;
    assert!(proba.app.global::<EffektAllapot>().get_param_panel_nyitva());
    proba.app.invoke_vissza();
    utemek(&mut proba, 4);
    assert!(!proba.app.get_nezo_nyitva());
    assert!(
        !proba.app.global::<EffektAllapot>().get_param_panel_nyitva(),
        "a paraméterpanel beragadt"
    );
    assert!(elerheto(&proba, "menuBatchSepia"), "az almenü szürke");
    Ok(())
}

/// A PicasaPy a nézőbeli forgatás után is megtartja a visszavonás és az ismétlés lépéseit
/// (`referencia/picasapy-csoportos/elozmeny.txt`).
#[test]
fn a_nezobeli_forgatas_utan_az_elozmeny_megmarad() -> Eredmeny {
    let minta = fs::read_to_string(picasapy_referencia_fajl("picasapy-csoportos/elozmeny.txt")?)
        .map_err(|hiba| hiba.to_string())?;
    assert!(
        minta.contains("forgatas_utan canUndo=True canRedo=True"),
        "{minta}"
    );
    let (mut proba, _tar, mappa, _orzo) = felulettel("csoportos-elozmeny")?;
    nezot_nyit(&mut proba, 0)?;
    proba.menupont_kattintas("menuPicture", "menuBatchBlackWhite")?;
    var(&mut proba, "effekt a nézőben", |_| {
        ini(&mappa).contains("bw=1;")
    })?;
    nyugalom(&mut proba);
    proba.app.invoke_szerkeszto_esemeny("undo".into(), 0.0);
    var(&mut proba, "visszavonás a nézőben", |_| {
        !ini(&mappa).contains("bw=1;")
    })?;
    nyugalom(&mut proba);
    let allas = |proba: &Proba| {
        let a = proba.app.get_szerkeszto_allapot();
        (a.visszavonhato, a.ujranezheto)
    };
    assert_eq!(allas(&proba), (true, true), "forgatás előtt");
    proba.menupont_kattintas("menuPicture", "menuBatchRotateRight")?;
    var(&mut proba, "forgatás", |_| {
        ini(&mappa).contains("rotate=rotate(1)")
    })?;
    nyugalom(&mut proba);
    assert_eq!(allas(&proba), (true, true), "forgatás után");
    Ok(())
}

/// A képtálca felső sorának forgatógombjai 1000x680-as ablakban.
const TALCA_BALRA: (f32, f32) = (421.0, 607.0);
const TALCA_JOBBRA: (f32, f32) = (459.0, 607.0);

fn talcan_kattint(proba: &mut Proba, pont: (f32, f32)) {
    proba.menupontok.borrow_mut().retain(|m| m.0 == -1);
    proba.menut_rajzol();
    utemek(proba, 2);
    proba.kattint(pont.0, pont.1, &[]);
}

/// A megadott kép szakasza a `.picasa.ini` fájlban.
fn szakasz(mappa: &Path, kep: &str) -> String {
    let tartalom = ini(mappa);
    let fejlec = format!("[{kep}]");
    tartalom
        .lines()
        .skip_while(|sor| sor.trim() != fejlec)
        .skip(1)
        .take_while(|sor| !sor.starts_with('['))
        .collect::<Vec<_>>()
        .join("\n")
}

/// PicasaPy `trayRotateLeft`: kijelölés nélkül a fókuszkép a cél, a többi kép érintetlen marad.
#[test]
fn a_talca_forgatogombja_kijeloles_nelkul_a_fokuszkepet_forgatja() -> Eredmeny {
    let (mut proba, _tar, mappa, _orzo) = felulettel("csoportos-talca-fokusz")?;
    proba.kep_kattintas(1, &[])?;
    proba.kep_kattintas(1, &[Key::Control])?;
    utemek(&mut proba, 2);
    assert!(proba.kezelo.allapot.borrow().kijelolt_utak().is_empty());
    assert!(proba
        .app
        .global::<KeptalcaAllapot>()
        .get_forgatas_engedelyezett());

    talcan_kattint(&mut proba, TALCA_BALRA);
    var(&mut proba, "a fókuszkép forgatása", |_| {
        szakasz(&mappa, "b.jpg").contains("rotate=rotate(3)")
    })?;
    assert!(!szakasz(&mappa, "a.jpg").contains("rotate="));
    assert!(!szakasz(&mappa, "c.jpg").contains("rotate="));
    Ok(())
}

/// Több kijelölt képnél mind fordul, és csak azok.
#[test]
fn a_talca_forgatogombja_a_kijelolt_kepeket_forgatja() -> Eredmeny {
    let (mut proba, _tar, mappa, _orzo) = felulettel("csoportos-talca-tobb")?;
    proba.kep_kattintas(0, &[])?;
    proba.kep_kattintas(2, &[Key::Control])?;
    talcan_kattint(&mut proba, TALCA_JOBBRA);
    var(&mut proba, "a kijelölt képek forgatása", |_| {
        ini(&mappa).matches("rotate=rotate(1)").count() == 2
    })?;
    assert!(szakasz(&mappa, "a.jpg").contains("rotate=rotate(1)"));
    assert!(szakasz(&mappa, "c.jpg").contains("rotate=rotate(1)"));
    assert!(!szakasz(&mappa, "b.jpg").contains("rotate="));
    Ok(())
}

/// A csak videóból álló cél tiltja a gombot (PicasaPy `rotateTargetsAllVideo`).
#[test]
fn a_talca_forgatogombja_fokuszalt_videonal_tiltott() -> Eredmeny {
    let (mut proba, _tar, _mappa, _orzo) = felulettel("csoportos-talca-video")?;
    proba.kep_kattintas(4, &[])?;
    proba.kep_kattintas(4, &[Key::Control])?;
    utemek(&mut proba, 2);
    let allapot = proba.app.global::<KeptalcaAllapot>();
    assert!(allapot.get_van_csillag_cel(), "a fókusz a videón áll");
    assert!(!allapot.get_forgatas_engedelyezett());
    Ok(())
}

/// Valódi Ctrl+Shift+betű billentyűesemény a főablakra.
fn ctrl_shift_billentyu(proba: &mut Proba, betu: &str) {
    let ablak = proba.app.window();
    for modosito in [Key::Control, Key::Shift] {
        ablak.dispatch_event(WindowEvent::KeyPressed {
            text: modosito.into(),
        });
    }
    ablak.dispatch_event(WindowEvent::KeyPressed { text: betu.into() });
    ablak.dispatch_event(WindowEvent::KeyReleased { text: betu.into() });
    for modosito in [Key::Shift, Key::Control] {
        ablak.dispatch_event(WindowEvent::KeyReleased {
            text: modosito.into(),
        });
    }
    utemek(proba, 2);
}

#[test]
fn kijeloles_nelkul_a_ctrl_shift_b_es_e_tajekoztatot_mutat() -> Eredmeny {
    let (mut proba, _tar, mappa, _orzo) = felulettel("csoportos-billentyu-nincs-kijeloles")?;
    assert!(proba.kijelolt().is_empty(), "kijelölés nélkül indul");
    for betu in ["b", "e"] {
        proba.app.global::<TarsitasAllapot>().set_hiba("".into());
        ctrl_shift_billentyu(&mut proba, betu);
        assert_eq!(
            proba.app.global::<TarsitasAllapot>().get_hiba().as_str(),
            "Ehhez a művelethez képek kijelölésére van szükség.",
            "Ctrl+Shift+{betu}"
        );
        // a tájékoztató ablaka nyitva áll és elnyeli a kattintást meg a billentyűt,
        // ezért valódi Esc billentyűvel zárjuk, mint a felhasználó
        let ablak = proba.app.window();
        ablak.dispatch_event(WindowEvent::KeyPressed {
            text: Key::Escape.into(),
        });
        ablak.dispatch_event(WindowEvent::KeyReleased {
            text: Key::Escape.into(),
        });
        utemek(&mut proba, 2);
        assert_eq!(
            proba.app.global::<TarsitasAllapot>().get_hiba().as_str(),
            "",
            "az Esc bezárja a tájékoztatót"
        );
    }
    assert!(!ini(&mappa).contains("bw=1;"), "{}", ini(&mappa));
    assert!(!ini(&mappa).contains("enhance=1;"), "{}", ini(&mappa));
    // kijelöléssel a rácsban a köteg fut, mint a menüponté
    proba.kep_kattintas(0, &[])?;
    ctrl_shift_billentyu(&mut proba, "b");
    var(&mut proba, "a rácsban a fekete-fehér köteg", |_| {
        ini(&mappa).contains("bw=1;")
    })
}

#[test]
fn nezoben_a_billentyu_nem_valt_fuelt_es_nem_halmozodik() -> Eredmeny {
    let (mut proba, _tar, mappa, _orzo) = felulettel("csoportos-billentyu-nezo")?;
    nezot_nyit(&mut proba, 0)?;
    // a felhasználó a második fülön áll, a billentyű nem viszi át máshová
    proba.app.global::<EffektAllapot>().set_ful(1);
    for betu in ["b", "b", "e", "e"] {
        ctrl_shift_billentyu(&mut proba, betu);
    }
    var(
        &mut proba,
        "a nézőbeli billentyűs effektek mentése",
        |_| ini(&mappa).contains("bw=1;") && ini(&mappa).contains("enhance=1;"),
    )?;
    assert_eq!(ini(&mappa).matches("bw=1;").count(), 1, "{}", ini(&mappa));
    assert_eq!(
        ini(&mappa).matches("enhance=1;").count(),
        1,
        "{}",
        ini(&mappa)
    );
    assert_eq!(proba.app.global::<EffektAllapot>().get_ful(), 1);
    Ok(())
}

#[test]
fn nezoben_videon_es_eszkoz_alatt_a_billentyu_nem_fut() -> Eredmeny {
    let (mut proba, _tar, mappa, _orzo) = felulettel("csoportos-billentyu-tiltott")?;
    nezot_nyit(&mut proba, 0)?;
    for (nyitas, eszkoz, zaras) in [
        ("crop-enter", "crop", "crop-cancel"),
        ("retouch", "retouch", "retouch-cancel"),
        ("redeye-enter", "redeye", "redeye-cancel"),
    ] {
        proba.app.invoke_szerkeszto_esemeny(nyitas.into(), 0.0);
        utemek(&mut proba, 2);
        assert_eq!(
            proba.app.get_szerkeszto_allapot().aktiv_eszkoz.as_str(),
            eszkoz,
            "{nyitas}"
        );
        ctrl_shift_billentyu(&mut proba, "b");
        ctrl_shift_billentyu(&mut proba, "e");
        assert_eq!(
            proba.app.get_szerkeszto_allapot().aktiv_eszkoz.as_str(),
            eszkoz,
            "az eszköz nyitva marad: {eszkoz}"
        );
        proba.app.invoke_szerkeszto_esemeny(zaras.into(), 0.0);
        utemek(&mut proba, 2);
    }
    assert!(!ini(&mappa).contains("bw=1;"), "{}", ini(&mappa));
    assert!(!ini(&mappa).contains("enhance=1;"), "{}", ini(&mappa));
    // videón a billentyű némán kimarad, üzenet és írás nélkül
    assert!(proba.kezelo.nyiss_nezot(&proba.app, 4));
    var(&mut proba, "a videó a nézőben", |proba| {
        proba.app.get_nezo_aktualis_video()
    })?;
    proba.app.global::<TarsitasAllapot>().set_hiba("".into());
    ctrl_shift_billentyu(&mut proba, "b");
    ctrl_shift_billentyu(&mut proba, "e");
    utemek(&mut proba, 4);
    assert_eq!(
        proba.app.global::<TarsitasAllapot>().get_hiba().as_str(),
        ""
    );
    assert!(!ini(&mappa).contains("bw=1;"), "{}", ini(&mappa));
    let mappa2 = mappa.with_file_name("mappa2");
    assert!(!ini(&mappa2).contains("bw=1;"), "{}", ini(&mappa2));
    assert!(!ini(&mappa2).contains("enhance=1;"), "{}", ini(&mappa2));
    Ok(())
}

/// A nézőben az aktív eszköz mellett is fut a vörösszem kapcsolása, csak a nyitott
/// paraméterpanel: a köteg kapcsolja, a második kattintás leveszi. Félkész
/// vágókeret mellett a kapcsolás kimarad, a kijelölés megmarad.
#[test]
fn nezoben_vorosszem_aktiv_eszkoz_alatt_fut_es_masodik_kattintas_leveszi() -> Eredmeny {
    let (mut proba, _tar, mappa, _orzo) = felulettel("csoportos-vorosszem-eszkoz")?;
    nezot_nyit(&mut proba, 0)?;
    proba
        .app
        .invoke_szerkeszto_esemeny("crop-enter".into(), 0.0);
    utemek(&mut proba, 2);
    assert_eq!(
        proba.app.get_szerkeszto_allapot().aktiv_eszkoz.as_str(),
        "crop"
    );
    {
        let vagas = proba.app.global::<crate::VagasAllapot>();
        vagas.set_sel_bal(0.1);
        vagas.set_sel_felso(0.2);
        vagas.set_sel_szel(0.3);
        vagas.set_sel_mag(0.4);
        vagas.set_sel_van(true);
    }
    proba.menupont_kattintas("menuPicture", "menuBatchAutoRedeye")?;
    utemek(&mut proba, 4);
    assert!(!ini(&mappa).contains("redeye"), "{}", ini(&mappa));
    {
        let vagas = proba.app.global::<crate::VagasAllapot>();
        assert!(vagas.get_sel_van(), "a vágókeret kijelölése megmarad");
        assert_eq!(vagas.get_sel_bal(), 0.1);
        assert_eq!(vagas.get_sel_szel(), 0.3);
        vagas.set_sel_van(false);
    }
    proba.menupont_kattintas("menuPicture", "menuBatchAutoRedeye")?;
    var(&mut proba, "vörösszem aktív eszköz alatt", |_| {
        van_visszavonas() && ini(&mappa).contains("filters=sepia=1;redeye=1;")
    })?;
    assert_eq!(
        proba.app.get_szerkeszto_allapot().aktiv_eszkoz.as_str(),
        "crop",
        "az eszköz nyitva marad"
    );
    proba.menupont_kattintas("menuPicture", "menuBatchAutoRedeye")?;
    var(&mut proba, "a második kattintás leveszi", |_| {
        !super::super::sor_kapu::fuggo_effekt() && !ini(&mappa).contains("redeye")
    })?;
    assert!(ini(&mappa).contains("filters=sepia=1;"), "{}", ini(&mappa));
    proba
        .app
        .invoke_szerkeszto_esemeny("crop-cancel".into(), 0.0);
    Ok(())
}

/// Videón a nézőbeli vörösszem nem néma: a köteg üzenete szól a
/// kihagyott videóról, írás nem történik.
#[test]
fn nezoben_videon_a_vorosszem_uzenetet_ad() -> Eredmeny {
    let (mut proba, _tar, mappa, _orzo) = felulettel("csoportos-vorosszem-video")?;
    assert!(proba.kezelo.nyiss_nezot(&proba.app, 4));
    var(&mut proba, "a videó a nézőben", |proba| {
        proba.app.get_nezo_aktualis_video()
    })?;
    proba.app.global::<TarsitasAllapot>().set_hiba("".into());
    proba.menupont_kattintas("menuPicture", "menuBatchAutoRedeye")?;
    var(&mut proba, "a videó kihagyásának üzenete", |proba| {
        proba.app.global::<TarsitasAllapot>().get_hiba().as_str() == VIDEO
    })?;
    let mappa2 = mappa.with_file_name("mappa2");
    assert!(!ini(&mappa2).contains("redeye"), "{}", ini(&mappa2));
    assert!(!ini(&mappa2).contains("film.mp4"), "{}", ini(&mappa2));
    Ok(())
}
