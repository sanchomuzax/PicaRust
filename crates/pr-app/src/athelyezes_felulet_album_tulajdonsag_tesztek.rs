use super::super::super::mappa_felulet::tesztek::{kep, Kornyezet};
use crate::albumlista::{self, AlbumDefinicio, AlbumMappaAdat};
use crate::{AthelyezesLap, HibasavAllapot, MenuAllapot, UjMappaAllapot};
use slint::platform::{Key, WindowEvent};
use slint::{ComponentHandle, Model, SharedString};
use std::fs;
type Eredmeny = Result<(), Box<dyn std::error::Error>>;
const NEV: (f32, f32) = (603.0, 231.0);
const DATUM: (f32, f32) = (473.0, 265.0);
const NAPTAR_JEL: (f32, f32) = (524.0, 265.0);
const NAPTAR_17: (f32, f32) = (519.0, 390.0);
const ZENE_UTJA: (f32, f32) = (549.0, 319.0);
const HELY: (f32, f32) = (533.0, 351.0);
const LEIRAS: (f32, f32) = (606.0, 402.0);
const OK: (f32, f32) = (644.0, 472.0);
const MEGSE: (f32, f32) = (736.0, 472.0);
const INI: &str = "[.album:tok]\nname=Nyári album\ntoken=tok\ndate=2024-07-12\nlocation=Balaton\ndescription=Régi leírás\nusemusic=1\nmusic=/zene/regi.mp3\n[a.jpg]\nalbums=tok\n";
const ZENE_NELKUL: &str = "[.album:tok]\nname=Nyári album\ntoken=tok\ndate=2024-07-12\nlocation=Balaton\ndescription=Régi leírás\n[a.jpg]\nalbums=tok\n";
fn kornyezet(ini: &str) -> Result<Kornyezet, Box<dyn std::error::Error>> {
    let ini = ini.to_owned();
    let k = Kornyezet::felepitve(move |gyoker| {
        let harom = ini.replace("[a.jpg]\nalbums=tok", "[b.jpg]\nalbums=masik");
        for (mappa, kep_nev, ini) in [
            ("Egy", "a.jpg", ini.clone()),
            ("Kettő", "a.jpg", ini),
            ("Három", "b.jpg", harom),
        ] {
            kep(&gyoker.join(mappa).join(kep_nev))?;
            fs::write(gyoker.join(mappa).join(".picasa.ini"), ini)?;
        }
        Ok(())
    })?;
    let mappak = pr_scan::fa_beolvas_kizarasokkal(&k.gyoker, &[]);
    let index_ut = k.gyorstar.join(crate::munkasok::INDEX_FAJL);
    pr_index::Index::megnyit(&index_ut)?.frissit(&mappak)?;
    k.p.kezelo.oldalsav_kezelo.borrow_mut().albumok.albumlista =
        lista("tok", "Nyári album", Vec::new());
    Ok(k)
}
fn lista(token: &str, nev: &str, fotok: Vec<albumlista::AlbumFotoAdat>) -> albumlista::AlbumLista {
    let albumok = vec![
        AlbumDefinicio::uj(token, Some(nev)),
        AlbumDefinicio::uj("masik", Some("Másik album")),
    ];
    let mappa = AlbumMappaAdat { albumok, fotok };
    albumlista::osszeallit(&[mappa], u128::MAX)
}
fn gepel(k: &mut Kornyezet, szoveg: &str) {
    szoveg
        .chars()
        .for_each(|betu| billentyu(k, betu.to_string()))
}
fn atir_tobb(k: &mut Kornyezet, m: &[((f32, f32), &str)]) {
    m.iter().for_each(|(mezo, szoveg)| atir(k, *mezo, szoveg))
}
fn mezok_erteke(k: &Kornyezet, nev: &str, datum: &str, hely: &str, leiras: &str) {
    let mezok = mezok(k);
    assert_eq!(mezok.get_nev(), nev);
    assert_eq!(mezok.get_datum(), datum);
    assert_eq!(mezok.get_hely(), hely);
    assert_eq!(mezok.get_leiras(), leiras);
}
fn tetel_allapot(k: &mut Kornyezet, token: &str) -> Option<(bool, String)> {
    {
        let oldalsav = std::rc::Rc::clone(&k.p.kezelo.oldalsav_kezelo);
        let modell = std::rc::Rc::clone(&k.p.kezelo.modell);
        let mut allapot = k.p.kezelo.allapot.borrow_mut();
        if token.is_empty() {
            oldalsav.borrow_mut().albumok.vissza_konyvtarba(
                &k.p.app,
                &mut allapot,
                &mut k.p.kezelo.kijeloles,
                &modell,
            );
        } else {
            oldalsav.borrow_mut().albumok.album_valasztas(
                &k.p.app,
                &mut allapot,
                &mut k.p.kezelo.kijeloles,
                &modell,
                token,
            );
        }
    }
    k.mappa_menu();
    tetel(k)
}
fn ures_album(
    _k: &Kornyezet,
    index_ut: &std::path::Path,
) -> Result<pr_index::IndexUresAlbum, Box<dyn std::error::Error>> {
    pr_index::Index::megnyit(index_ut)?
        .ures_albumok()?
        .into_iter()
        .find(|a| a.token == "ures1")
        .ok_or_else(|| "az üres album eltűnt az indexből".into())
}
fn ment(k: &mut Kornyezet, token: &str, mezok: &[((f32, f32), &str)]) -> Eredmeny {
    nyit(k, token)?;
    atir_tobb(k, mezok);
    kattint(k, OK);
    zar(k)
}
fn ini_tartalmaz(k: &Kornyezet, mappak: &[&str], reszek: &[&str]) -> Eredmeny {
    for mappa in mappak {
        let ini = ini(k, mappa)?;
        reszek
            .iter()
            .for_each(|r| assert!(ini.contains(r), "{mappa}: {ini}"));
    }
    Ok(())
}
fn kattint(k: &mut Kornyezet, (x, y): (f32, f32)) {
    k.p.menut_rajzol();
    k.p.kattint(x, y, &[]);
    k.p.kezelo.utem(&k.p.app);
    k.p.menut_rajzol();
}
fn billentyu(k: &mut Kornyezet, szoveg: impl Into<SharedString>) {
    let text: SharedString = szoveg.into();
    for esemeny in [
        WindowEvent::KeyPressed { text: text.clone() },
        WindowEvent::KeyReleased { text },
    ] {
        k.p.app.window().dispatch_event(esemeny);
    }
    k.p.kezelo.utem(&k.p.app);
}
fn atir(k: &mut Kornyezet, mezo: (f32, f32), szoveg: &str) {
    kattint(k, mezo);
    let ablak = k.p.app.window();
    let ctrl: SharedString = Key::Control.into();
    for (nyomva, text) in [
        (true, ctrl.clone()),
        (true, "a".into()),
        (false, "a".into()),
        (false, ctrl),
    ] {
        ablak.dispatch_event(if nyomva {
            WindowEvent::KeyPressed { text }
        } else {
            WindowEvent::KeyReleased { text }
        });
    }
    if szoveg.is_empty() {
        billentyu(k, Key::Delete);
    } else {
        gepel(k, szoveg);
    }
}
fn nyit(k: &mut Kornyezet, token: &str) -> Eredmeny {
    k.p.app.set_aktiv_album(token.into());
    k.mappa_menu();
    k.nyitott_tetel("menuFolderEditDescription")?;
    k.var("az album ablaka", |k| k.lap() == AthelyezesLap::UjMappa)?;
    k.p.menut_rajzol();
    Ok(())
}
fn mezok(k: &Kornyezet) -> UjMappaAllapot<'_> {
    k.p.app.global()
}
fn hibasav(k: &Kornyezet) -> String {
    k.p.app.global::<HibasavAllapot>().get_szoveg().into()
}
fn mentes_vege(k: &mut Kornyezet) -> Eredmeny {
    k.var("a mentő szál vége", |k| {
        !matches!(&k.p.kezelo.athelyezes.szakasz,
                super::super::Szakasz::Tulajdonsag(lepes)
                    if matches!(**lepes, super::super::Lepes::AlbumMentes(_)
                        | super::super::Lepes::Mentes { .. }))
    })
}
fn fomenu_cime(k: &Kornyezet) -> Option<String> {
    k.p.app
        .global::<MenuAllapot>()
        .get_cimek()
        .iter()
        .find(|cim| cim.azonosito == "menuFolder")
        .map(|cim| cim.felirat.to_string())
}
fn lathato_nev(k: &Kornyezet, token: &str) -> Option<String> {
    k.p.kezelo
        .oldalsav_kezelo
        .borrow()
        .albumok
        .lista
        .iter()
        .find(|elem| elem.token == token)
        .map(|elem| elem.nev.to_string())
}
fn zar(k: &mut Kornyezet) -> Eredmeny {
    k.var("az ablak bezárása", |k| k.lap() == AthelyezesLap::Nincs)
}
fn ini(k: &Kornyezet, mappa: &str) -> std::io::Result<String> {
    fs::read_to_string(k.gyoker.join(mappa).join(".picasa.ini"))
}
fn tetel(k: &Kornyezet) -> Option<(bool, String)> {
    k.p.app
        .global::<MenuAllapot>()
        .get_panelek()
        .iter()
        .flat_map(|panel| panel.tetelek.iter().collect::<Vec<_>>())
        .find(|t| t.azonosito == "menuFolderEditDescription")
        .map(|t| (t.tiltott, t.felirat.to_string()))
}
#[test]
fn albumnezetben_a_menu_az_album_mezoit_nyitja_es_minden_mappaba_ment() -> Eredmeny {
    let mut k = kornyezet(INI)?;
    k.p.app.set_aktiv_album("tok".into());
    k.p.app
        .global::<MenuAllapot>()
        .invoke_billentyu("a".into(), false, false, true, false);
    k.p.kezelo.utem(&k.p.app);
    assert_eq!(fomenu_cime(&k).as_deref(), Some("Album"));
    assert_eq!(
        tetel(&k),
        Some((false, "Albumleírás szerkesztése...".into()))
    );
    k.p.app
        .global::<MenuAllapot>()
        .invoke_billentyu("a".into(), false, false, false, false);
    k.p.kezelo.utem(&k.p.app);
    k.var("az album ablaka", |k| k.lap() == AthelyezesLap::UjMappa)?;
    assert!(mezok(&k).get_album_mod(), "nem album módban nyílt");
    mezok_erteke(&k, "Nyári album", "2024. 07. 12.", "Balaton", "Régi leírás");
    atir_tobb(
        &mut k,
        &[
            (NEV, "Téli album"),
            (DATUM, "2025. 01. 02."),
            (ZENE_UTJA, "/zene/uj.mp3"),
            (HELY, "Tihany"),
            (LEIRAS, "Első sor"),
        ],
    );
    mezok(&k).set_leiras("  Első sor\n[rossz  ".into());
    kattint(&mut k, OK);
    zar(&mut k)?;
    ini_tartalmaz(
        &k,
        &["Egy", "Kettő", "Három"],
        &[
            "name=Téli album",
            "date=2025-01-02",
            "location=Tihany",
            "music=/zene/uj.mp3",
            "description=Első sor [rossz",
        ],
    )?;
    assert!(ini(&k, "Egy")?.contains("albums=tok"));
    let harom = ini(&k, "Három")?;
    assert!(harom.contains("albums=masik"), "{harom}");
    assert!(!harom.contains("albums=tok"), "{harom}");
    ment(&mut k, "tok", &[(NEV, "")])?;
    assert!(ini(&k, "Egy")?.contains("name=Téli album"));
    assert_eq!(lathato_nev(&k, "tok").as_deref(), Some("Téli album"));
    for mappa in ["Egy", "Kettő", "Három"] {
        fs::write(k.gyoker.join(mappa).join(".picasa.ini"), ZENE_NELKUL)?;
    }
    ures(&mut k)
}
fn ures(k: &mut Kornyezet) -> Eredmeny {
    let index_ut = k.gyorstar.join(crate::munkasok::INDEX_FAJL);
    {
        let _sor = crate::index_sor::sorra_var(&index_ut);
        let mut index = pr_index::Index::megnyit(&index_ut)?;
        let mentve = index.ures_albumot_ment(&pr_index::IndexUresAlbum {
            token: "ures1".to_owned(),
            mappa: k.gyoker.join("Egy"),
            nev: Some("Üres album".to_owned()),
            datum: "2024-07-12".to_owned(),
            hely: "Balaton".to_owned(),
            leiras: "Régi leírás".to_owned(),
            ..Default::default()
        })?;
        assert!(mentve, "az üres album nem mentődött az indexbe");
    }
    k.p.kezelo.oldalsav_kezelo.borrow_mut().albumok.albumlista =
        lista("ures1", "Üres album", Vec::new());
    nyit(k, "ures1")?;
    mezok_erteke(k, "Üres album", "2024. 07. 12.", "Balaton", "Régi leírás");
    atir_tobb(k, &[(NEV, "Alma album"), (LEIRAS, "Új leírás")]);
    kattint(k, OK);
    zar(k)?;
    let album = ures_album(k, &index_ut)?;
    assert_eq!(album.nev.as_deref(), Some("Alma album"));
    let sorrend: Vec<String> = {
        let oldalsav = k.p.kezelo.oldalsav_kezelo.borrow();
        oldalsav
            .albumok
            .albumlista
            .albumok()
            .iter()
            .map(|sor| sor.token().to_owned())
            .collect()
    };
    assert_eq!(sorrend, ["]star", "ures1", "masik"], "rossz a sorrend");
    assert_eq!(album.leiras, "Új leírás");
    assert_eq!(ini(k, "Egy")?, ZENE_NELKUL, "ini íródott az üres albumnál");
    let lathato = lathato_nev(k, "ures1");
    assert_eq!(
        lathato.as_deref(),
        Some("Alma album"),
        "régi név az oldalsávon"
    );
    let ujra = albumlista::osszeallit(&[], u128::MAX)
        .helyi_uresekkel(&k.p.kezelo.oldalsav_kezelo.borrow().albumok.albumlista);
    let sor = ujra.albumok().iter().find(|sor| sor.token() == "ures1");
    assert_eq!(sor.and_then(|sor| sor.nev()), Some("Alma album"));
    nyit(k, "ures1")?;
    atir(k, NEV, "");
    kattint(k, OK);
    zar(k)?;
    assert_eq!(ures_album(k, &index_ut)?.nev, None);
    assert_eq!(lathato_nev(k, "ures1").as_deref(), Some("Album ures1"));
    nyit(k, "ures1")?;
    atir(k, NEV, "Elveszne");
    fs::remove_dir_all(k.gyoker.join("Egy"))?;
    kattint(k, OK);
    zar(k)?;
    mentes_vege(k)?;
    assert!(hibasav(k).is_empty(), "{}", hibasav(k));
    let album = ures_album(k, &index_ut)?;
    assert_eq!(album.nev.as_deref(), Some("Elveszne"));
    nyit(k, "ures1")?;
    atir(k, NEV, "");
    kattint(k, OK);
    zar(k)?;
    crate::keptalca::felulet::album::albumhoz_ad(
        &[k.gyoker.join("Kettő").join("a.jpg")],
        "ures1",
        Some(&index_ut),
        &[],
    )?;
    ini_tartalmaz(
        k,
        &["Kettő"],
        &[
            "[.album:ures1]",
            "date=2024-07-12",
            "location=Balaton",
            "description=Új leírás",
            "albums=tok,ures1",
        ],
    )?;
    assert!(
        ures_album(k, &index_ut).is_err(),
        "a függő rekord megmaradt"
    );
    Ok(())
}
#[test]
fn februar_harmincadikaval_az_ok_es_az_enter_sem_ment() -> Eredmeny {
    let mut k = kornyezet(INI)?;
    nyit(&mut k, "tok")?;
    atir(&mut k, DATUM, "2024. 02. 30.");
    kattint(&mut k, OK);
    billentyu(&mut k, Key::Return);
    mentes_vege(&mut k)?;
    assert_eq!(k.lap(), AthelyezesLap::UjMappa, "hibás dátummal bezárult");
    assert_eq!(mezok(&k).get_datum(), "2024. 02. 30.");
    assert_eq!(ini(&k, "Egy")?, INI);
    atir(&mut k, DATUM, "2024. 07. 12.");
    kattint(&mut k, NAPTAR_JEL);
    assert_eq!(mezok(&k).get_naptar_honap(), 2024 * 12 + 6);
    kattint(&mut k, NAPTAR_17);
    assert!(!mezok(&k).get_naptar_nyitva(), "a nap után nyitva maradt");
    assert_eq!(mezok(&k).get_datum(), "2024. 07. 17.");
    atir(&mut k, DATUM, "2024. 07. 17.");
    billentyu(&mut k, Key::Return);
    zar(&mut k)?;
    ini_tartalmaz(&k, &["Egy"], &["date=2024-07-17"])?;
    for mappa in ["Egy", "Kettő", "Három"] {
        fs::write(k.gyoker.join(mappa).join(".picasa.ini"), ZENE_NELKUL)?;
    }
    tiltott(&mut k)?;
    mappaablak(&mut k)
}
fn tiltott(k: &mut Kornyezet) -> Eredmeny {
    nyit(k, "tok")?;
    assert!(!mezok(k).get_zene_be(), "a zene be van kapcsolva");
    kattint(k, ZENE_UTJA);
    gepel(k, "uj.mp3");
    assert_eq!(mezok(k).get_zene(), "", "a tiltott mezőbe írt");
    atir(k, NEV, "Másik album");
    kattint(k, MEGSE);
    zar(k)?;
    assert_eq!(ini(k, "Egy")?, ZENE_NELKUL);
    Ok(())
}
#[test]
fn album_irasi_hibanal_az_ablak_bezarul_es_a_hibasav_szol() -> Eredmeny {
    let mut k = kornyezet(INI)?;
    fs::create_dir(k.gyoker.join("Egy").join(".picasa.ini.bak"))?;
    nyit(&mut k, "tok")?;
    atir(&mut k, LEIRAS, "Új leírás");
    kattint(&mut k, OK);
    zar(&mut k)?;
    assert_eq!(ini(&k, "Egy")?, INI);
    assert!(hibasav(&k).contains(".picasa.ini"));
    let kert = k.p.kezelo.figyelo_olvasas.ujraolvasando_elvesz();
    for mappa in ["Egy", "Kettő", "Három"] {
        assert!(kert.contains(&k.gyoker.join(mappa)), "{mappa}: {kert:?}");
    }
    fs::remove_dir(k.gyoker.join("Egy").join(".picasa.ini.bak"))?;
    indexhiba(&mut k)
}
#[test]
fn csillagozott_albumnal_es_mappa_nelkul_a_tetel_szurke() -> Eredmeny {
    assert!(crate::athelyezes::csak_betut_valt(
        std::path::Path::new("Straße.jpg"),
        std::path::Path::new("STRASSE.jpg")
    ));
    let mut k = kornyezet(INI)?;
    // mappasorok vannak, de megnyitott mappa nincs: a szürke tétel gyorsbetűje sem hat
    k.mappa_menu();
    k.p.app
        .global::<MenuAllapot>()
        .invoke_billentyu("l".into(), false, false, false, false);
    k.p.kezelo.utem(&k.p.app);
    assert!(
        k.p.app.global::<MenuAllapot>().get_nyitott() >= 0,
        "a menü bezárult"
    );
    assert_eq!(k.lap(), AthelyezesLap::Nincs);
    k.p.app
        .global::<MenuAllapot>()
        .invoke_billentyu("Esc".into(), false, false, false, false);
    k.p.kezelo.utem(&k.p.app);
    fs::create_dir(k.gyoker.join("Straße"))?;
    let szam = std::cell::Cell::new(0);
    let atnevez = |a: &std::path::Path, b: &std::path::Path| {
        szam.set(szam.get() + 1);
        fs::rename(a, b)
    };
    let muveletek = crate::athelyezes::mappa::MappaMuveletek {
        atnevez: &atnevez,
        ..crate::athelyezes::mappa::MappaMuveletek::valodi()
    };
    crate::athelyezes::mappa::mappat_atnevez(
        &k.gyoker.join("Straße"),
        &k.gyoker.join("STRASSE"),
        &muveletek,
    )?;
    assert_eq!(szam.get(), 2, "nem köztes néven át nevezett át");
    assert!(k.gyoker.join("STRASSE").is_dir());
    assert_eq!(tetel_allapot(&mut k, "]star").map(|t| t.0), Some(true));
    assert_eq!(tetel_allapot(&mut k, "").map(|t| t.0), Some(true));
    legutobb(&mut k)?;
    eltunt(&mut k)
}
fn legutobb(k: &mut Kornyezet) -> Eredmeny {
    let foto = albumlista::AlbumFotoAdat {
        ut: "a.jpg".into(),
        modositva_ns: u128::MAX - 1,
        felvetel_mp: None,
        kezi_datum_mp: None,
        csillagos: false,
        album_tokenek: Vec::new(),
        albumorder: None,
    };
    k.p.kezelo.oldalsav_kezelo.borrow_mut().albumok.albumlista =
        lista("tok", "Nyári album", vec![foto]);
    assert_eq!(tetel_allapot(k, "]updated").map(|t| t.0), Some(false));
    let menu = k.p.app.global::<MenuAllapot>();
    menu.invoke_billentyu("a".into(), false, false, true, false);
    k.p.kezelo.utem(&k.p.app);
    menu.invoke_billentyu("a".into(), false, false, false, false);
    k.p.kezelo.utem(&k.p.app);
    k.var("az album ablaka", |k| k.lap() == AthelyezesLap::UjMappa)?;
    assert!(mezok(k).get_album_mod());
    assert_eq!(mezok(k).get_nev(), "", "a Név nem üres");
    kattint(k, OK);
    zar(k)?;
    assert!(hibasav(k).is_empty());
    assert_eq!(ini(k, "Egy")?, INI);
    assert_eq!(
        lathato_nev(k, "]updated").as_deref(),
        Some("Legutóbb frissítve")
    );
    Ok(())
}
#[test]
fn a_token_szakasz_a_picasapy_modjara_mezoket_kap() -> Eredmeny {
    let mut k = kornyezet(INI)?;
    let szakasz_nelkul = "[.album:tok]\ntoken=tok\n[a.jpg]\nalbums=masik\n";
    fs::write(k.gyoker.join("Kettő").join(".picasa.ini"), szakasz_nelkul)?;
    ment(&mut k, "tok", &[(NEV, "Téli album")])?;
    assert!(ini(&k, "Egy")?.contains("name=Téli album"));
    assert!(ini(&k, "Három")?.contains("name=Téli album"));
    assert!(
        ini(&k, "Kettő")?.contains("name=Téli album"),
        "{}",
        ini(&k, "Kettő")?
    );
    let ures_szakasz = "[a.jpg]\nalbums=tok\n";
    for mappa in ["Egy", "Három"] {
        fs::write(k.gyoker.join(mappa).join(".picasa.ini"), ures_szakasz)?;
    }
    ment(&mut k, "tok", &[(NEV, "Új név")])?;
    for m in ["Egy", "Három"] {
        assert_eq!(ini(&k, m)?, ures_szakasz, "{m}");
    }
    assert!(ini(&k, "Kettő")?.contains("name=Új név"));
    assert!(hibasav(&k).is_empty());
    Ok(())
}
fn indexhiba(k: &mut Kornyezet) -> Eredmeny {
    let index_ut = k.gyorstar.join(crate::munkasok::INDEX_FAJL);
    fs::remove_file(&index_ut)?;
    fs::create_dir(&index_ut)?;
    nyit(k, "tok")?;
    atir(k, NEV, "Új név");
    kattint(k, OK);
    zar(k)?;
    let mezok = mezok(k);
    assert!(
        mezok.get_hiba().is_empty(),
        "az albumhiba külön ablakot nyitott"
    );
    assert!(
        hibasav(k).starts_with("Az albumot nem sikerült menteni:"),
        "a hiba nem a hibasávra került: {}",
        hibasav(k)
    );
    assert_eq!(ini(k, "Egy")?, INI, "indexhiba mellett írt");
    let adat = super::AlbumAdat {
        token: "tok".into(),
        ..Default::default()
    };
    let (_, hiba) = super::mentes(adat, &super::AlbumDef::default(), Some(k.gyorstar.clone()));
    assert!(hiba.is_some(), "az indexhiba elveszett");
    Ok(())
}
fn eltunt(k: &mut Kornyezet) -> Eredmeny {
    let ini = INI.replace("date=2024-07-12", "date=regi-alak");
    fs::write(k.gyoker.join("Egy").join(".picasa.ini"), ini)?;
    nyit(k, "tok")?;
    assert_eq!(mezok(k).get_datum(), "regi-alak");
    kattint(k, MEGSE);
    zar(k)?;
    k.p.app.set_aktiv_album("eltunt-token".into());
    let menu = k.p.app.global::<MenuAllapot>();
    menu.invoke_billentyu("a".into(), false, false, true, false);
    k.p.kezelo.utem(&k.p.app);
    menu.invoke_billentyu("a".into(), false, false, false, false);
    k.p.kezelo.utem(&k.p.app);
    assert_eq!(k.lap(), AthelyezesLap::Nincs, "eltűnt albumra ablak nyílt");
    Ok(())
}
fn mappaablak(k: &mut Kornyezet) -> Eredmeny {
    k.p.app.set_aktiv_album("".into());
    let egy = k.gyoker.join("Egy");
    k.bal_kattintas_a_soron(&egy)?;
    k.mappa_menu();
    assert_eq!(fomenu_cime(k).as_deref(), Some("Mappa"));
    k.nyitott_tetel("menuFolderEditDescription")?;
    k.var("a mappa ablaka", |k| k.lap() == AthelyezesLap::UjMappa)?;
    assert!(!mezok(k).get_album_mod(), "album módban nyílt");
    atir(k, DATUM, "2024. 02. 30.");
    kattint(k, OK);
    billentyu(k, Key::Return);
    mentes_vege(k)?;
    assert_eq!(k.lap(), AthelyezesLap::UjMappa, "hibás dátummal bezárult");
    assert_eq!(mezok(k).get_datum(), "2024. 02. 30.");
    assert_eq!(ini(k, "Egy")?, ZENE_NELKUL);
    atir(k, DATUM, "2024. 07. 12.");
    kattint(k, NAPTAR_JEL);
    assert!(
        mezok(k).get_naptar_nyitva(),
        "a jelre nem nyílt meg a naptár"
    );
    kattint(k, NAPTAR_17);
    assert_eq!(mezok(k).get_datum(), "2024. 07. 17.");
    assert!(!mezok(k).get_zene_be(), "a zene be van kapcsolva");
    kattint(k, ZENE_UTJA);
    gepel(k, "uj.mp3");
    assert_eq!(mezok(k).get_zene(), "", "a tiltott mezőbe írt");
    // a gépelés a fókuszban maradt dátummezőbe került, a hibás dátum lejjebb tolja a jelölőt
    atir(k, DATUM, "2024. 07. 17.");
    kattint(k, (439.0, 295.0));
    assert!(mezok(k).get_zene_be(), "a jelölő nem kapcsolt be");
    atir(k, ZENE_UTJA, "uj.mp3");
    assert_eq!(mezok(k).get_zene(), "uj.mp3");
    atir(k, DATUM, "2024. 07. 17.");
    billentyu(k, Key::Return);
    zar(k)?;
    k.mappa_menu();
    k.nyitott_tetel("menuFolderEditDescription")?;
    k.var("a mappa ablaka újra", |k| {
        k.lap() == AthelyezesLap::UjMappa
    })?;
    assert_eq!(mezok(k).get_datum(), "2024. 07. 17.");
    assert_eq!(mezok(k).get_zene(), "uj.mp3");
    kattint(k, MEGSE);
    zar(k)
}

#[path = "athelyezes_felulet_album_tulajdonsag_1038_tesztek.rs"]
mod lelet_1038;
