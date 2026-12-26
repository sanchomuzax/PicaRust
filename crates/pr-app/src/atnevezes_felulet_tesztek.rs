//! Az Átnevezés (F2) próbái (#599, #702).

use super::*;
use crate::athelyezes::tesztek::{ir, Tar};
use crate::felulet::racs_tesztek::Proba;
use crate::racsmodell::Allapot;
use slint::platform::{Key, WindowEvent};
use slint::{ComponentHandle, SharedString};
use std::time::Duration;

#[test]
fn a_702_regi_qt_nyelvkodok_es_valtozatok_terulete_megmarad() {
    for (nyelv, vart) in [
        ("tl", "8-1-2004 9-05-03 AM"),
        ("sh", "1. 8. 2004. 09-05-03"),
        ("mo", "01.08.2004 09-05-03"),
        ("in", "01-08-2004 09.05.03"),
        ("iw", "1.8.2004 9-05-03"),
        ("zh-TW_pronun", "2004-8-1 上午9-05-03"),
        ("en_GB_valami", "01-08-2004 09-05-03"),
    ] {
        assert_eq!(
            datum::datum_utotag("2004-08-01T09:05:03", nyelv),
            vart,
            "{nyelv}"
        );
    }
}

#[test]
fn a_702_picasapy_idobelyeg_esetekben_az_ido_es_a_nyers_hibas_datum_latszik() {
    for (iso, nyelv, vart) in [
        ("2004-08-01T09:05", "en_US", "8-1-2004 9-05-00 AM"),
        ("2004-08-01T09:05:03.125", "en_US", "8-1-2004 9-05-03 AM"),
        ("2004-08-01T09:05:03Z", "en_US", "8-1-2004 9-05-03 AM"),
        ("2004-08-01T09:05:03+02:30", "en_US", "8-1-2004 9-05-03 AM"),
        ("2004-02-30T09:05:03", "en_US", "2004-02-30"),
    ] {
        assert_eq!(datum::datum_utotag(iso, nyelv), vart, "{iso}");
    }
}

#[test]
fn a_702_windows_a_sajat_rovid_formajat_hasznalja_es_kihagyja_a_kornyezetet() {
    let beallitas = datum::windows_beallitas(datum::WindowsMinta {
        datum: "M/d/yy".to_owned(),
        ido: "h:mm tt".to_owned(),
        datum_elvalaszto: ".".to_owned(),
        ido_elvalaszto: ".".to_owned(),
        delelott: "AM".to_owned(),
        delutan: "PM".to_owned(),
        honap_rovid: vec![],
        honap_hosszu: vec![],
        honap_rovid_ragozott: vec![],
        honap_hosszu_ragozott: vec![],
        hetnap_rovid: vec![],
        hetnap_hosszu: vec![],
    });
    assert!(beallitas.is_some(), "a Windows rövid mintái átalakíthatók");
    let Some(beallitas) = beallitas else {
        return;
    };
    assert_eq!(
        datum::datum_utotag_beallitassal("2004-08-01T14:30:45", &beallitas),
        "8.1.2004 2.30.45 PM"
    );
    assert_eq!(
        datum::windows_minta("dd.MM.yy", true, ".", ":").as_deref(),
        Some("dd.MM.yyyy")
    );
    // a mintában már szereplő másodperc nem kerül bele még egyszer, az idézett szöveg nem elválasztó
    for (minta, vart) in [
        ("H:mm:ss", "H:mm:ss"),
        ("h:mm:ss tt", "h:mm:ss AP"),
        ("H'h'mm", "H'h'mm'ss"),
        ("H\"s\"mm", "H's'mm'ss"),
    ] {
        assert_eq!(
            datum::windows_minta(minta, false, "/", ":").as_deref(),
            Some(vart),
            "{minta}"
        );
    }
    assert_eq!(
        datum::datum_utotag("2004-08-01T14:30:45", "EN_us"),
        datum::datum_utotag("2004-08-01T14:30:45", "en_US")
    );
    assert_eq!(
        nyelv_valasztas(
            [
                Some("en_US".into()),
                Some("de_DE".into()),
                Some("fi_FI".into())
            ],
            Some("hu-HU".into()),
            true,
        ),
        "hu_HU"
    );
}

#[cfg(windows)]
#[test]
fn a_702_windows_futaskor_lekeri_a_felhasznaloi_rovid_formakat() -> Result<(), String> {
    let kimenet = windows_kimenet()?;
    let utotag = datum::datum_utotag_beallitassal("2004-08-01T14:30:45", &kimenet.beallitas);
    assert_eq!(
        utotag,
        datum::biztonsagos(&kimenet.minta),
        "{}",
        kimenet.minta
    );
    Ok(())
}

#[test]
fn a_702_windows_ps_hibaja_a_rendszernyelv_formatjara_esik_vissza() {
    assert_eq!(
        windows_regiszter_nyelv(
            "HKEY_CURRENT_USER\\Control Panel\\International\n    LocaleName    REG_SZ    de-DE\n"
        )
        .as_deref(),
        Some("de-DE")
    );
    let beallitas = windows_tartalek(Some("de-DE"));
    assert_eq!(
        datum::datum_utotag_beallitassal("2004-08-01T14:30:45", &beallitas),
        "01.08.2004 14-30-45"
    );
    let ismeretlen = windows_tartalek(None);
    assert_eq!(
        datum::datum_utotag_beallitassal("2004-08-01T14:30:45", &ismeretlen),
        "1 08 2004 14-30-45"
    );
}

#[test]
fn a_celnev_es_a_bevitel_a_picasapy_szabalyat_koveti() {
    let foglalt = ["nyaralas.jpg", "nyaralas-001.jpg", "kep-2.jpg"];
    let szabad = |ut: &Path| {
        let nev = ut.file_name().and_then(|n| n.to_str()).unwrap_or_default();
        Ok(!foglalt.contains(&nev))
    };
    let a = PathBuf::from("/kepek/a.jpg");
    for (alap, vart) in [("nyaralas", "nyaralas-002.jpg"), ("kep-2", "kep-003.jpg")] {
        assert_eq!(cel_nev(alap, &a, &szabad).ok().as_deref(), Some(vart));
    }
    assert!(matches!(cel_nev("b", &a, &|_| Ok(false)), Err(h) if h.contains("4096")));
    assert!(cel_nev("b", &a, &|_| Err("hiba".to_owned())).is_err());
    assert_eq!(szures("a/b", "regi"), "regi");
    assert_eq!(szures(&"x".repeat(201), "").chars().count(), 200);
    assert!(
        !engedelyezett("   ", "", (true, true))
            && !engedelyezett("a", "a", (false, false))
            && engedelyezett("a", "a", (true, false))
            && engedelyezett("b", "a", (false, false))
    );
    // területi dátumforma 14 és 9 órakor, a PicasaPy mérése szerint
    for (iso, nyelv, vart) in [
        ("2004-08-01T14:30:45", "hu_HU", "2004. 08. 01. 14-30-45"),
        ("2004-08-01T14:30:45", "en_US", "8-1-2004 2-30-45 PM"),
        ("2004-08-01T14:30:45", "de_DE", "01.08.2004 14-30-45"),
        ("2004-08-01", "hu_HU", "2004. 08. 01."),
        ("2004-08-01T09:30:45", "hu_HU", "2004. 08. 01. 9-30-45"),
        ("2004-08-01T09:30:45", "de_DE", "01.08.2004 09-30-45"),
        ("2004-08-01T09:30:45", "en_US", "8-1-2004 9-30-45 AM"),
        ("2004-08-01T09:30:45", "en_GB", "01-08-2004 09-30-45"),
        ("2004-08-01T14:30:45", "fi_FI", "1.8.2004 14.30.45"),
        ("2004-08-01T14:30:45", "fil_PH", "8-1-2004 2-30-45 PM"),
        // a kódolás, a változat és az írásrendszer nem számít
        ("2004-08-01T09:30:45", "hu.UTF-8", "2004. 08. 01. 9-30-45"),
        ("2004-08-01T14:30:45", "de@euro", "01.08.2004 14-30-45"),
        (
            "2004-08-01T00:30:45",
            "en_CA.UTF-8",
            "2004-08-01 12-30-45 a.m.",
        ),
        ("2004-08-01T14:30:45", "zh_Hans_CN", "2004-8-1 14-30-45"),
        ("2004-08-01T14:30:45", "no_NO", "01.08.2004 14-30-45"),
        ("2004-08-01T14:30:45", "xx_YY", "1 08 2004 14-30-45"),
        ("2004-08-01T12:00:00", "en_US", "8-1-2004 12-00-00 PM"),
        ("2004-08-01T12:59:59", "zh_TW", "2004-8-1 下午12-59-59"),
        ("ismeretlen idő", "hu_HU", "ismeretlen"),
    ] {
        assert_eq!(datum::datum_utotag(iso, nyelv), vart);
    }
    // minden területi beállítás a PicasaPy valódi kimenetéhez mérve (#702)
    let mert = include_str!("../referencia/picasapy-datumformak/elvart.tsv");
    let mut elteresek = Vec::new();
    for sor in mert.lines() {
        let mezok: Vec<&str> = sor.split('\t').collect();
        for (iso, vart) in ["2004-08-01T09:05:03", "2004-11-23T14:30:45", "2004-08-01"]
            .iter()
            .zip(&mezok[1..])
        {
            let sajat = datum::datum_utotag(iso, mezok[0]);
            if sajat != *vart {
                elteresek.push(format!("{}: {sajat} / {vart}", mezok[0]));
            }
        }
    }
    assert_eq!(mert.lines().count(), 964);
    assert!(elteresek.is_empty(), "{elteresek:#?}");
    let kep = Atnevezendo {
        ut: a.clone(),
        datum: Some("2004-08-01T14:30:45".to_owned()),
        meret: Some((640, 480)),
    };
    let beallitas = datum::beallitas("hu_HU");
    assert_eq!(
        torzs("nyar", &kep, (true, true), Some(&beallitas)),
        "nyar 2004. 08. 01. 14-30-45 640x480"
    );
    assert_eq!(torzs("nyar", &kep, (false, false), None), "nyar");
    // az LC_ALL előzi az LC_TIME értékét, Windowson a rendszeré jön
    assert_eq!(
        nyelv_valasztas(
            [Some("fi_FI".into()), Some("de_DE".into()), None],
            Some("hu-HU".into()),
            false,
        ),
        "fi_FI"
    );
    assert_eq!(
        nyelv_valasztas([None, None, None], Some("hu-HU".into()), false),
        "hu_HU"
    );
    // csak kis- és nagybetűs változásnál Windowson nincs sorszám-utótag,
    // máshol a külön létező cél foglalt, ezért sorszám jár
    #[cfg(windows)]
    let vart_betu = "A.jpg";
    #[cfg(not(windows))]
    let vart_betu = "A-001.jpg";
    assert_eq!(
        cel_nev("A", &a, &|ut| Ok(!ut.ends_with("A.jpg")))
            .ok()
            .as_deref(),
        Some(vart_betu)
    );
    assert_eq!(
        minta("a", (true, true)),
        "Példa: a 08-01-2004 2-30-45 PM 640x480.jpg"
    );
}
#[test]
fn a_koteg_hibas_fajl_utan_is_folytatodik() -> Result<(), String> {
    let tar = Tar::uj("atnevezes-koteg")?;
    let mappa = tar.mappa("kepek")?;
    ir(&mappa.join("akadaly"), b"x")?;
    ir(&mappa.join("b.jpg"), b"ketto")?;
    ir(&mappa.join("c.jpg"), b"harom")?;
    // árva szakasz foglalja a harmadik kép új nevét, ezért az kimarad
    ir(&mappa.join("c.png"), b"harom")?;
    ir(&mappa.join(".picasa.ini"), b"[nyar.png]\ncaption=x\n")?;
    // az első út ellenőrzése nem NotFound hibát ad, a második átneveződik
    let kepek = vec![
        Atnevezendo {
            ut: mappa.join("akadaly").join("a.jpg"),
            datum: None,
            meret: None,
        },
        Atnevezendo {
            ut: mappa.join("c.png"),
            datum: None,
            meret: None,
        },
        Atnevezendo {
            ut: mappa.join("b.jpg"),
            datum: None,
            meret: None,
        },
    ];
    let (uzenet, celok) = vegrehajt(&kepek, "nyar", (false, false));
    assert_eq!(uzenet.as_deref(), Some("Kihagyva: a.jpg, c.png"));
    // a kihagyott, de meglévő kép kijelölve marad, az eltűnt nem
    assert_eq!(celok, [mappa.join("c.png"), mappa.join("nyar.jpg")]);
    assert!(mappa.join("nyar.jpg").exists());
    Ok(())
}
#[test]
fn a_sorszamozas_a_bejovo_sorrendet_koveti() -> Result<(), String> {
    let tar = Tar::uj("atnevezes-sorrend")?;
    let mappa = tar.mappa("kepek")?;
    ir(&mappa.join("c.jpg"), b"c")?;
    ir(&mappa.join("a.jpg"), b"a")?;
    // a rács látható sorrendje c, a: az első kapja a sorszám nélküli nevet
    let kep = |nev: &str| Atnevezendo {
        ut: mappa.join(nev),
        datum: None,
        meret: None,
    };
    let (uzenet, celok) = vegrehajt(&[kep("c.jpg"), kep("a.jpg")], "kep", (false, false));
    assert_eq!(uzenet, None);
    assert_eq!(celok, [mappa.join("kep.jpg"), mappa.join("kep-001.jpg")]);
    // csak kis- és nagybetűs változásnál Windowson a saját ini-szakasz nem
    // akadály, az átnevezés végbemegy és a szakasz követi; máshol kihagyás
    // jár, és az üres céllista a kijelölést érintetlenül hagyja
    ir(&mappa.join("d.jpg"), b"d")?;
    ir(&mappa.join(".picasa.ini"), b"[d.jpg]\r\nstar=yes\r\n")?;
    let (uzenet, celok) = vegrehajt(&[kep("d.jpg")], "D", (false, false));
    #[cfg(windows)]
    {
        assert_eq!(uzenet, None);
        assert_eq!(celok, [mappa.join("D.jpg")]);
        let nevek: Vec<String> = std::fs::read_dir(&mappa)
            .map_err(|h| h.to_string())?
            .map(|elem| elem.map(|e| e.file_name().to_string_lossy().into_owned()))
            .collect::<Result<_, _>>()
            .map_err(|h| h.to_string())?;
        assert!(nevek.contains(&"D.jpg".to_owned()), "{nevek:?}");
        assert!(!nevek.contains(&"d.jpg".to_owned()), "{nevek:?}");
        let ini = std::fs::read_to_string(mappa.join(".picasa.ini")).map_err(|h| h.to_string())?;
        assert!(ini.contains("[D.jpg]"), "{ini}");
    }
    #[cfg(not(windows))]
    {
        assert_eq!(uzenet.as_deref(), Some("Kihagyva: d.jpg"));
        assert!(celok.is_empty());
        assert!(mappa.join("d.jpg").exists());
    }
    Ok(())
}
fn utemek(p: &mut Proba, db: usize) {
    for _ in 0..db {
        slint::platform::update_timers_and_animations();
        p.kezelo.utem(&p.app);
    }
}
fn rajzol(p: &Proba) {
    let mut puffer = vec![slint::Rgb8Pixel::default(); 1000 * 680];
    p.ablak.request_redraw();
    let _ = p.ablak.draw_if_needed(|r| {
        r.render(&mut puffer, 1000);
    });
}
fn var(p: &mut Proba, mit: &str, f: impl Fn(&Proba) -> bool) -> Result<(), String> {
    for _ in 0..1000 {
        if f(p) {
            return Ok(());
        }
        std::thread::sleep(Duration::from_millis(20));
        utemek(p, 1);
    }
    Err(format!("nem következett be: {mit}"))
}
fn f(p: &Proba) -> AthelyezesAllapot<'_> {
    p.app.global()
}
fn lap_var(p: &mut Proba, vart: AthelyezesLap) -> Result<(), String> {
    var(p, "a lap", |p| f(p).get_lap() == vart)
}
fn billentyu(p: &mut Proba, szoveg: SharedString) {
    let ablak = p.app.window();
    ablak.dispatch_event(WindowEvent::KeyPressed {
        text: szoveg.clone(),
    });
    ablak.dispatch_event(WindowEvent::KeyReleased { text: szoveg });
    utemek(p, 2);
    rajzol(p);
}
#[test]
fn a_f2_parbeszed_atnevezi_a_kijelolt_kepet_es_a_racs_frissul() -> Result<(), String> {
    let tar = Tar::uj("atnevezes-felulet")?;
    let (lib, gyorstar) = (tar.mappa("Képtár")?, tar.mappa("gyorstar")?);
    let forras = lib.join("Nyári képek");
    ir(&forras.join("a.jpg"), b"egy")?;
    ir(&forras.join("b.jpg"), b"ketto")?;
    ir(
        &forras.join(".picasa.ini"),
        "[a.jpg]\r\ncaption=Tópart\r\n[bnyar.jpg]\r\ncaption=Idegen\r\n".as_bytes(),
    )?;
    let lap = |p: &Proba| p.app.global::<AthelyezesAllapot>().get_lap();
    let mut p = Proba::uj(680)?;
    let munkak = std::sync::Arc::clone(&p.kezelo.munkak);
    *p.kezelo.allapot.borrow_mut() = Allapot::uj(4, munkak);
    p.kezelo.modell.ujraepit();
    p.kezelo.indulo = super::super::super::InduloAllapot::default();
    p.kezelo.gyorstar = Some(gyorstar.clone());
    p.kezelo.olvasd_be(&gyorstar, &[lib], true);
    p.kezelo.varj_indulora(&p.app, Duration::from_secs(20))?;
    utemek(&mut p, 3);
    rajzol(&p);
    // az új album eredményét az átnevezés üteme nem dobja el, egy hívás ütemenként
    let (ki, be) = mpsc::channel();
    let _ = ki.send(Ok(("album-az".to_owned(), Some("Album".to_owned()))));
    p.kezelo.athelyezes.szakasz = Szakasz::UjAlbum(be);
    p.kezelo.atnevezes_utem(&p.app);
    assert!(matches!(p.kezelo.athelyezes.szakasz, Szakasz::UjAlbum(_)));
    assert_eq!(
        p.kezelo
            .athelyezes
            .utem(&p.app)
            .map(|(az, _)| az)
            .as_deref(),
        Some("album-az")
    );
    let id = |p: &Proba, nev: &str| {
        let allapot = p.kezelo.allapot.borrow();
        allapot
            .fotok
            .iter()
            .position(|foto| foto.ut == forras.join(nev))
            .ok_or_else(|| format!("nincs a rácsban: {nev}"))
    };
    p.kep_kattintas(id(&p, "a.jpg")?, &[])?;
    utemek(&mut p, 2);
    billentyu(&mut p, Key::F2.into());
    lap_var(&mut p, AthelyezesLap::Atnevezes)?;
    assert_eq!(f(&p).get_atnevezes_nev(), "a");
    assert!(!f(&p).get_atnevezes_engedelyezett());
    for karakter in ["x", "/", "y"] {
        billentyu(&mut p, karakter.into());
    }
    assert_eq!(f(&p).get_atnevezes_nev(), "xy");
    assert!(f(&p).get_atnevezes_engedelyezett());
    p.kattint(524.0, 407.0, &[]);
    assert!(
        p.kezelo.athelyezes.szal.is_some(),
        "a szál fogantyúja megmarad"
    );
    // az átnevezés előbb létrehozza az új nevet, a régi csak utána tűnik el
    var(&mut p, "az átnevezett fájl", |_| {
        forras.join("xy.jpg").exists() && !forras.join("a.jpg").exists()
    })?;
    // Windowson az ini írása a fájl megjelenése után érkezhet: megvárjuk a szakaszt is
    var(&mut p, "az ini új szakasza", |_| {
        std::fs::read_to_string(forras.join(".picasa.ini"))
            .is_ok_and(|ini| ini.contains("[xy.jpg]"))
    })?;
    let ini = std::fs::read_to_string(forras.join(".picasa.ini")).map_err(|h| h.to_string())?;
    assert!(
        ini.contains("[xy.jpg]") && ini.contains("caption=Tópart"),
        "{ini}"
    );
    var(&mut p, "a rács frissülése", |p| {
        p.kezelo
            .allapot
            .borrow()
            .fotok
            .iter()
            .any(|foto| foto.ut == forras.join("xy.jpg"))
    })?;
    // a kijelölés az átnevezett képre áll vissza, kattintás nélkül
    var(&mut p, "a kijelölés visszaállítása", |p| {
        id(p, "xy.jpg").is_ok_and(|id| p.kezelo.kijeloles.kijelolt() == [id])
    })?;
    billentyu(&mut p, Key::F2.into());
    lap_var(&mut p, AthelyezesLap::Atnevezes)?;
    // Dátum jelölő: minta és engedélyezés azonos névnél is, mentéssel
    p.kattint(486.0, 329.0, &[]);
    utemek(&mut p, 2);
    assert!(f(&p).get_atnevezes_datum() && f(&p).get_atnevezes_engedelyezett());
    assert_eq!(
        f(&p).get_atnevezes_minta(),
        "Példa: xy 08-01-2004 2-30-45 PM.jpg"
    );
    var(&mut p, "a jelölő mentése", |_| {
        std::fs::read_to_string(gyorstar.join("beallitasok.ini"))
            .is_ok_and(|tartalom| tartalom.contains("RenameUseDate=true"))
    })?;
    // újraindítás után a tárolt állás töltődik vissza
    billentyu(&mut p, Key::Escape.into());
    lap_var(&mut p, AthelyezesLap::Nincs)?;
    p.kezelo.athelyezes.jelolok = (false, false);
    p.kezelo.athelyezes.jelolo_mentett = None;
    billentyu(&mut p, Key::F2.into());
    var(&mut p, "a jelölő visszatöltése", |p| {
        lap(p) == AthelyezesLap::Atnevezes && f(p).get_atnevezes_datum()
    })?;
    p.kattint(486.0, 329.0, &[]);
    utemek(&mut p, 2);
    assert!(!f(&p).get_atnevezes_datum() && !f(&p).get_atnevezes_engedelyezett());
    billentyu(&mut p, " ".into());
    assert!(!f(&p).get_atnevezes_engedelyezett());
    p.kattint(524.0, 407.0, &[]);
    utemek(&mut p, 2);
    assert_eq!(lap(&p), AthelyezesLap::Atnevezes);
    billentyu(&mut p, Key::Escape.into());
    lap_var(&mut p, AthelyezesLap::Nincs)?;
    // a rácsban b marad kijelölve, miközben a nézőben a másik képet nevezzük át
    p.kep_kattintas(id(&p, "b.jpg")?, &[])?;
    p.app
        .invoke_kep_megnyitva(i32::try_from(id(&p, "xy.jpg")?).unwrap_or(0));
    utemek(&mut p, 3);
    billentyu(&mut p, Key::F2.into());
    lap_var(&mut p, AthelyezesLap::Atnevezes)?;
    assert_eq!(
        (f(&p).get_atnevezes_db(), f(&p).get_atnevezes_nev().as_str()),
        (1, "xy")
    );
    // nézőben végrehajtva a néző az átnevezett képet mutatja tovább
    billentyu(&mut p, "a".into());
    billentyu(&mut p, "a".into());
    assert_eq!(f(&p).get_atnevezes_nev(), "aa");
    p.kattint(524.0, 407.0, &[]);
    var(&mut p, "a nézőben átnevezett fájl", |_| {
        forras.join("aa.jpg").exists()
    })?;
    var(&mut p, "a néző az átnevezett képen", |p| {
        let allapot = p.kezelo.allapot.borrow();
        allapot
            .nezett
            .and_then(|id| allapot.fotok.get(id))
            .is_some_and(|foto| foto.ut == forras.join("aa.jpg"))
    })?;
    // a néző már a fájl átnevezésekor vált (#718), a következő F2 viszont a művelet végére vár
    var(&mut p, "az átnevezés vége", |p| {
        matches!(p.kezelo.athelyezes.szakasz, Szakasz::Nyugalom)
            && p.kezelo.athelyezes.kijeloles_celok.is_empty()
    })?;
    var(&mut p, "a rács kijelölése stabil marad", |p| {
        id(p, "b.jpg").is_ok_and(|id| p.kezelo.kijeloles.kijelolt() == [id])
    })?;
    p.app.global::<crate::DiavetitesAllapot>().set_nyitva(true);
    billentyu(&mut p, Key::F2.into());
    utemek(&mut p, 3);
    assert_eq!(lap(&p), AthelyezesLap::Nincs);
    p.app.global::<crate::DiavetitesAllapot>().set_nyitva(false);
    // árva [bnyar.jpg] szakasz: a szakasz nélküli b.jpg átnevezése elutasítva
    p.app.set_nezo_nyitva(false);
    p.kep_kattintas(id(&p, "b.jpg")?, &[])?;
    utemek(&mut p, 2);
    billentyu(&mut p, Key::F2.into());
    lap_var(&mut p, AthelyezesLap::Atnevezes)?;
    // a megnyíló mezőben a régi név ki van jelölve, a gépelés felülírja
    for karakter in ["b", "n", "y", "a", "r"] {
        billentyu(&mut p, karakter.into());
    }
    assert_eq!(f(&p).get_atnevezes_nev(), "bnyar");
    p.kattint(524.0, 407.0, &[]);
    // a "Kihagyva" a nem modális hibasávon jelenik meg
    var(&mut p, "hibasáv", |p| {
        p.app
            .global::<crate::HibasavAllapot>()
            .get_szoveg()
            .contains("Kihagyva: b.jpg")
    })?;
    assert_eq!(lap(&p), AthelyezesLap::Nincs);
    assert!(forras.join("b.jpg").exists() && !forras.join("bnyar.jpg").exists());
    let ini = std::fs::read_to_string(forras.join(".picasa.ini")).map_err(|h| h.to_string())?;
    assert!(
        ini.contains("[bnyar.jpg]") && ini.contains("caption=Idegen") && !ini.contains("[b.jpg]"),
        "{ini}"
    );
    Ok(())
}

#[test]
fn a_csak_betu_valtas_es_a_feluliras_tilalma() -> Result<(), String> {
    let kep = PathBuf::from("/kepek/kep.jpg");
    assert!(crate::athelyezes::csak_betut_valt(
        &kep,
        &PathBuf::from("/kepek/Kep.jpg")
    ));
    assert!(!crate::athelyezes::csak_betut_valt(&kep, &kep));
    assert!(!crate::athelyezes::csak_betut_valt(
        &kep,
        &PathBuf::from("/kepek/mas.jpg")
    ));
    assert!(!crate::athelyezes::csak_betut_valt(
        &kep,
        &PathBuf::from("/masik/Kep.jpg")
    ));
    // valóban más, létező fájlt egyik rendszeren sem ír felül
    let tar = Tar::uj("atnevezes-feluliras")?;
    let mappa = tar.mappa("kepek")?;
    ir(&mappa.join("a.jpg"), b"egy")?;
    ir(&mappa.join("b.jpg"), b"ketto")?;
    let hiba =
        match crate::athelyezes::kep_athelyezese_fajl(&mappa.join("a.jpg"), &mappa.join("b.jpg")) {
            Ok(()) => return Err("a létező cél nem írható felül".to_owned()),
            Err(hiba) => hiba,
        };
    assert!(hiba.contains("már van ilyen nevű fájl"), "{hiba}");
    assert_eq!(
        std::fs::read(mappa.join("a.jpg")).map_err(|h| h.to_string())?,
        b"egy"
    );
    assert_eq!(
        std::fs::read(mappa.join("b.jpg")).map_err(|h| h.to_string())?,
        b"ketto"
    );
    // ahol a két név külön fájl, a betűváltás sem írja felül a másikat
    #[cfg(not(windows))]
    {
        ir(&mappa.join("kep.jpg"), b"kicsi")?;
        ir(&mappa.join("Kep.jpg"), b"nagy")?;
        assert!(crate::athelyezes::kep_athelyezese_fajl(
            &mappa.join("kep.jpg"),
            &mappa.join("Kep.jpg")
        )
        .is_err());
        assert_eq!(
            std::fs::read(mappa.join("kep.jpg")).map_err(|h| h.to_string())?,
            b"kicsi"
        );
        assert_eq!(
            std::fs::read(mappa.join("Kep.jpg")).map_err(|h| h.to_string())?,
            b"nagy"
        );
    }
    Ok(())
}

#[test]
#[cfg(windows)]
fn windowson_a_csak_betu_valto_atnevezes_az_ini_es_az_eredeti_koveti() -> Result<(), String> {
    let tar = Tar::uj("atnevezes-betu")?;
    let mappa = tar.mappa("kepek")?;
    ir(&mappa.join("kep.jpg"), b"szerkesztett")?;
    ir(&mappa.join(".picasa.ini"), b"[kep.jpg]\r\nstar=yes\r\n")?;
    ir(&mappa.join(".picasaoriginals/kep.jpg"), b"eredeti")?;
    ir(
        &mappa.join(".picasaoriginals/.picasa.ini"),
        b"[kep.jpg]\r\nfilters=autolight=1;\r\n",
    )?;
    let kepek = vec![Atnevezendo {
        ut: mappa.join("kep.jpg"),
        datum: None,
        meret: None,
    }];
    let (uzenet, celok) = vegrehajt(&kepek, "Kep", (false, false));
    assert_eq!(uzenet, None);
    assert_eq!(celok, [mappa.join("Kep.jpg")]);
    // a név tényleges alakja a mappa bejegyzéseiből látszik, nem abból, hogy létezik
    let nevek = |mappa: &Path| -> Result<Vec<String>, String> {
        std::fs::read_dir(mappa)
            .map_err(|h| h.to_string())?
            .map(|elem| elem.map(|e| e.file_name().to_string_lossy().into_owned()))
            .collect::<Result<_, _>>()
            .map_err(|h| h.to_string())
    };
    assert!(nevek(&mappa)?.contains(&"Kep.jpg".to_owned()));
    assert!(!nevek(&mappa)?.contains(&"kep.jpg".to_owned()));
    let eredetik = mappa.join(".picasaoriginals");
    assert!(nevek(&eredetik)?.contains(&"Kep.jpg".to_owned()));
    assert!(!nevek(&eredetik)?.contains(&"kep.jpg".to_owned()));
    assert_eq!(
        std::fs::read(mappa.join("Kep.jpg")).map_err(|h| h.to_string())?,
        b"szerkesztett"
    );
    assert_eq!(
        std::fs::read(eredetik.join("Kep.jpg")).map_err(|h| h.to_string())?,
        b"eredeti"
    );
    let ini = std::fs::read_to_string(mappa.join(".picasa.ini")).map_err(|h| h.to_string())?;
    assert!(
        ini.contains("[Kep.jpg]") && ini.contains("star=yes"),
        "{ini}"
    );
    let ini = std::fs::read_to_string(eredetik.join(".picasa.ini")).map_err(|h| h.to_string())?;
    assert!(
        ini.contains("[Kep.jpg]") && ini.contains("filters=autolight=1;"),
        "{ini}"
    );
    Ok(())
}

#[test]
#[cfg(windows)]
fn windowson_a_cel_neven_allo_arva_szakasznal_semmi_sem_valtozik() -> Result<(), String> {
    let tar = Tar::uj("atnevezes-arva")?;
    let mappa = tar.mappa("kepek")?;
    let ini = b"[kep.jpg]\r\nstar=yes\r\n[Kep.jpg]\r\ncaption=idegen\r\n";
    ir(&mappa.join("kep.jpg"), b"kep")?;
    ir(&mappa.join(".picasa.ini"), ini)?;
    let kepek = vec![Atnevezendo {
        ut: mappa.join("kep.jpg"),
        datum: None,
        meret: None,
    }];
    let (uzenet, celok) = vegrehajt(&kepek, "Kep", (false, false));
    assert_eq!(uzenet.as_deref(), Some("Kihagyva: kep.jpg"));
    assert!(celok.is_empty(), "{celok:?}");
    let megvan = std::fs::read_dir(&mappa)
        .map_err(|h| h.to_string())?
        .flatten()
        .any(|elem| elem.file_name() == "kep.jpg");
    assert!(megvan, "a kép régi neve megmarad");
    assert_eq!(
        std::fs::read(mappa.join(".picasa.ini")).map_err(|h| h.to_string())?,
        ini
    );
    Ok(())
}

#[test]
#[cfg(windows)]
fn windowson_a_kisbetusen_azonos_de_kulon_fajlt_nem_irja_felul() -> Result<(), String> {
    let tar = Tar::uj("atnevezes-kulon-fajl")?;
    let mappa = tar.mappa("kepek")?;
    let (egyik, masik) = (
        mappa.join("stra\u{df}e.jpg"),
        mappa.join("stra\u{1e9e}e.jpg"),
    );
    ir(&egyik, b"egyik")?;
    ir(&masik, b"masik")?;
    assert!(crate::athelyezes::csak_betut_valt(&egyik, &masik));
    assert!(!crate::athelyezes::sajat_nev(&egyik, &masik));
    assert!(crate::athelyezes::kep_athelyezese_fajl(&egyik, &masik).is_err());
    assert_eq!(std::fs::read(&egyik).map_err(|h| h.to_string())?, b"egyik");
    assert_eq!(std::fs::read(&masik).map_err(|h| h.to_string())?, b"masik");
    Ok(())
}

#[path = "atnevezes_felulet_702_tesztek.rs"]
mod maradek_702;

#[path = "atnevezes_felulet_915_tesztek.rs"]
mod maradek_915;
