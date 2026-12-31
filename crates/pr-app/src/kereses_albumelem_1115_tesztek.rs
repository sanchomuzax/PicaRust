//! A keresési találati sor az Albumok szakaszban (`searchResultsAlbumRow`), a szűrt saját
//! albumok láthatósága és kattinthatósága, a kompakt mappacsoport-fejléc (`SearchGroupHeader`),
//! a mappakattintáskor megmaradó keresőszöveg és szűrő, valamint a mappafejléc visszaállása
//! törlés után (#1115, PicasaPy `test_search.py`).

use std::io::Write;
use std::time::{Duration, Instant};

use image::{imageops, RgbImage};
use slint::platform::{Key, PointerEventButton, WindowEvent};
use slint::{ComponentHandle, LogicalPosition, Model, PhysicalSize};

use super::{rajz, Proba, CSILLAG, MEZO, MIND, VARAKOZAS};
use crate::elrendezes::{FEJLEC_MAGASSAG, KERESESI_FEJLEC_MAGASSAG};
use crate::felulet_generalt::{EszkozokAllapot, KeresoAllapot};

fn kepernyokep(p: &mut Proba) -> Result<RgbImage, String> {
    p.app.window().dispatch_event(WindowEvent::PointerMoved {
        position: LogicalPosition::new(5.0, 400.0),
    });
    p.kezelo.utem(&p.app);
    slint::platform::update_timers_and_animations();
    let meret = p.ablak.size();
    let nyers: Vec<u8> = rajz(&p.ablak)
        .iter()
        .flat_map(|kp| [kp.r, kp.g, kp.b])
        .collect();
    RgbImage::from_raw(meret.width, meret.height, nyers)
        .ok_or_else(|| "a kirajzolt puffer mérete nem egyezik a képével".to_string())
}

/// A PicasaPy-mérés (`kereses_albumok_1115_picasapy.py`) két albuma a `nyaralas` ini-jében: az
/// index így az album nevére is talál.
const KET_ALBUM_INI: &str = "[.album:alb-tenger]\r\nname=Tenger album\r\ntoken=alb-tenger\r\n\
    [.album:alb-masik]\r\nname=Másik album\r\ntoken=alb-masik\r\n\
    [Tenger-reggel.png]\r\nstar=yes\r\nalbums=alb-tenger\r\n\
    [hegy.png]\r\nstar=yes\r\nalbums=alb-masik\r\ncaption=naplemente\r\n";

/// A bal hasábban látott albumsorok nevei.
fn hasab_nevek(p: &Proba) -> Vec<String> {
    p.app
        .get_hasab_albumok()
        .iter()
        .map(|album| album.nev.to_string())
        .collect()
}

#[test]
fn az_albumok_keresesi_talalati_sora_mappavalasztas_es_torles_utani_visszaallas_1115(
) -> Result<(), String> {
    let mut p = Proba::uj_inivel("kereses-albumsor-1115", KET_ALBUM_INI)?;
    p.var(&MIND)?;
    var_amig(&mut p, "a két album megjelenik", |p| {
        album_db(p, "Tenger album") == Some(1) && album_db(p, "Másik album") == Some(1)
    })?;
    assert!(!p.app.global::<KeresoAllapot>().get_szoveges_kereses());
    assert_eq!(p.kezelo.allapot.borrow().fejlec_magassag(), FEJLEC_MAGASSAG);

    p.kattint(MEZO);
    p.gepel("tenger");
    p.var(&["tenger-este.png", "Tenger-reggel.png"])?;

    {
        let sav = p.app.global::<KeresoAllapot>();
        assert!(sav.get_szoveges_kereses(), "szöveges keresés aktív legyen");
        assert_eq!(sav.get_talalat_db(), 2, "két találat látszódjon");
    }
    assert_eq!(
        hasab_nevek(&p),
        vec!["Tenger album".to_string()],
        "kereséskor csak a keresőszóra illő saját albumok maradhatnak"
    );
    assert_eq!(
        p.kezelo.allapot.borrow().fejlec_magassag(),
        KERESESI_FEJLEC_MAGASSAG,
        "keresés közben 24 px-es kompakt csoportfejléc áll"
    );

    // A teljes Albumok szakasz összevetése a PicasaPy-képpel (Albumok (2), találati sor, Tenger album (1)),
    // a PicasaPy 10 px-es mindig látszó görgetősávja nélküli 230 px-es tartalomsávban.
    let teljes_album_kep = kepernyokep(&mut p)?;
    let ref_ut = crate::kepernyokep::picasapy_referencia_fajl(
        "picasapy-keresesi-opciok/1000/picasapy-albumok-kereses-1115.png",
    )?;
    let py = image::open(ref_ut).map_err(|h| h.to_string())?.into_rgb8();
    let vart = imageops::crop_imm(&py, 0, 64, 230, 66).to_image();
    let kapott = imageops::crop_imm(&teljes_album_kep, 0, 64, 230, 66).to_image();
    let e = crate::kepernyokep::kepek_osszevetese(&vart, &kapott, 64)?;
    writeln!(
        std::io::stdout().lock(),
        "FELULETHUSEG: albumok-kereses-szakasz terulet=0,64,230x66 kuszob=64 eltero={}/{}",
        e.eltero_pixel,
        e.osszes_pixel
    )
    .map_err(|h| h.to_string())?;
    assert!(
        e.egyezik(0.05),
        "albumok-kereses-szakasz eltérés: {}/{}",
        e.eltero_pixel,
        e.osszes_pixel
    );

    // A két kompakt csoportfejléc (`SearchGroupHeader`): a PicasaPy csoportlistája térköz nélküli,
    // ezért a második fejléc közvetlenül az első mappa képsora alatt áll. A zöld sáv
    // 26 képponttal lejjebb tolja a rácsot, ahogy a PicasaPy-képen is (#1115).
    let mut hibak = Vec::new();
    for (nev, x, y, szel, mag) in [
        ("kereses-kompakt-fejlec-elso", 272, 116, 722, 24),
        ("kereses-kompakt-fejlec-elso-felirat", 273, 120, 64, 16),
        ("kereses-kompakt-fejlec-masodik", 272, 302, 722, 24),
        ("kereses-kompakt-fejlec-masodik-felirat", 273, 306, 64, 16),
    ] {
        let vart = imageops::crop_imm(&py, x, y, szel, mag).to_image();
        let kapott = imageops::crop_imm(&teljes_album_kep, x, y, szel, mag).to_image();
        let e = crate::kepernyokep::kepek_osszevetese(&vart, &kapott, 64)?;
        writeln!(
            std::io::stdout().lock(),
            "FELULETHUSEG: {nev} terulet={x},{y},{szel}x{mag} kuszob=64 eltero={}/{}",
            e.eltero_pixel,
            e.osszes_pixel
        )
        .map_err(|h| h.to_string())?;
        if !e.egyezik(0.05) {
            hibak.push(format!("{nev}: {}/{}", e.eltero_pixel, e.osszes_pixel));
        }
    }
    assert!(hibak.is_empty(), "kompakt fejléc eltérés: {hibak:?}");
    // A térköz helye képpontra: a második fejléc fölötti fehér sor, a keret és a háttér teteje.
    // A teljes sáv 5%-os küszöbe a 14 képpontos csúszást is átengedné.
    let e = crate::kepernyokep::kepek_osszevetese(
        &imageops::crop_imm(&py, 272, 301, 722, 4).to_image(),
        &imageops::crop_imm(&teljes_album_kep, 272, 301, 722, 4).to_image(),
        8,
    )?;
    assert!(
        e.egyezik(0.0),
        "a második fejléc nem a PicasaPy helyén kezdődik: {}/{}",
        e.eltero_pixel,
        e.osszes_pixel
    );

    // Kattintás az oldalsáv egyik mappájára keresés közben (selectFolderKeepSearch):
    // a keresőszöveg és a szűrő is megmarad.
    let mut mappasor = None;
    let lista = p.kezelo.oldalsav_lista();
    for i in 0..lista.row_count() {
        if let Some(elem) = lista.row_data(i) {
            if elem.fajta == "folder" && elem.nev == "nyaralas" {
                mappasor = Some(i as i32);
                break;
            }
        }
    }
    let idx = mappasor.ok_or("hiányzik a nyaralas mappasor")?;
    // Valódi kattintás a hasáb mappasorra, nem közvetlen hívás (#1115).
    p.kattint((60.0, p.app.get_mappafejlec_y() + 33.0 + 22.0 * idx as f32));
    p.kezelo.utem(&p.app);
    let aktiv_elotti = p.app.get_aktiv_mappa();
    assert!(aktiv_elotti >= 0);

    assert_eq!(
        p.mezo(),
        "tenger",
        "a keresőszöveg mappaválasztásra ne tűnjön el"
    );
    assert!(
        p.kezelo.allapot.borrow().szurt(),
        "a keresőszűrő aktív marad mappaválasztás után"
    );
    assert!(p.app.global::<KeresoAllapot>().get_szoveges_kereses());
    // A rács a választott mappa találataira szűkül, a találati sor az összes találatot mutatja,
    // és a zöld sáv a látható darabszámot írja (#1115).
    p.var(&["Tenger-reggel.png"])?;
    {
        let sav = p.app.global::<KeresoAllapot>();
        assert!(sav.get_sav_lathato(), "a zöld sáv látszódjon");
        // A sáv teljes szövege: darabszám, mért idő és méret (#1115).
        let szoveg = sav.get_sav_szoveg().to_string();
        let ido_resz = szoveg
            .strip_prefix("1 mappa / 1 kép látható (")
            .and_then(|maradek| maradek.strip_suffix(" másodperc) 0,0 GB"))
            .ok_or_else(|| format!("a sáv teljes szövege hibás: {szoveg}"))?;
        let ido: f64 = ido_resz
            .replace(',', ".")
            .parse()
            .map_err(|h| format!("a sáv ideje nem szám: {ido_resz} ({h})"))?;
        assert!(ido >= 0.0, "a mért idő nem lehet negatív: {ido}");
        assert_eq!(
            sav.get_talalat_db(),
            2,
            "a találati sor az összes találatot mutatja"
        );
    }
    // A zöld sáv képe a PicasaPy-éhoz mérve (`kereses_zoldsav_1115_picasapy.py`); a mért idő
    // számjegyei eltérhetnek, a küszöb ezt elbírja (#1115).
    {
        let sav_ref = crate::kepernyokep::picasapy_referencia_fajl(
            "picasapy-kereses-zoldsav-1115/1000/picasapy-zoldsav-1115.png",
        )?;
        let sav_kep = kepernyokep(&mut p)?;
        let sav_py = image::open(sav_ref).map_err(|h| h.to_string())?.into_rgb8();
        let e = crate::kepernyokep::kepek_osszevetese(
            &imageops::crop_imm(&sav_py, 246, 64, 754, 26).to_image(),
            &imageops::crop_imm(&sav_kep, 246, 64, 754, 26).to_image(),
            64,
        )?;
        writeln!(
            std::io::stdout().lock(),
            "FELULETHUSEG: zoldsav terulet=246,64,754x26 kuszob=64 eltero={}/{}",
            e.eltero_pixel,
            e.osszes_pixel
        )
        .map_err(|h| h.to_string())?;
        assert!(
            e.egyezik(0.05),
            "zöld sáv eltérés: {}/{}",
            e.eltero_pixel,
            e.osszes_pixel
        );
    }
    // A sáv visszalépő gombja törli a keresést, a sáv eltűnik.
    p.kattint((330.0, 77.0));
    p.kezelo.utem(&p.app);
    p.var(&MIND)?;
    assert!(!p.app.global::<KeresoAllapot>().get_sav_lathato());
    assert_eq!(p.mezo(), "");
    // A folytatáshoz újra keresünk.
    p.kattint(MEZO);
    p.gepel("tenger");
    p.var(&["tenger-este.png", "Tenger-reggel.png"])?;
    let aktiv_elotti = p.app.get_aktiv_mappa();

    // A találati sor a PicasaPy-ban nem kattintható, és hover-/kijelölő színt sem kap.
    p.app.window().dispatch_event(WindowEvent::PointerMoved {
        position: LogicalPosition::new(100.0, 97.0),
    });
    p.kezelo.utem(&p.app);
    let hover_buf = rajz(&p.ablak);
    let sor_bg = hover_buf[97 * 1000 + 4];
    assert_eq!(
        [sor_bg.r, sor_bg.g, sor_bg.b],
        [0xf3, 0xf3, 0xf3],
        "a találati sor ne kapjon hover- vagy kijelölési hátteret"
    );
    p.kattint((100.0, 97.0));
    p.kezelo.utem(&p.app);
    assert_eq!(
        p.app.get_aktiv_mappa(),
        aktiv_elotti,
        "a találati sor nem kattintható"
    );
    assert!(p.app.global::<KeresoAllapot>().get_szoveges_kereses());

    // A szűrt saját albumsor keresés közben is kattintható, és törli a keresést.
    for magassag in [675_u32, 680, 685] {
        p.ablak.set_size(PhysicalSize::new(1000, magassag));
        let kep = kepernyokep(&mut p)?;
        assert_eq!(kep.height(), magassag);
        p.kattint((100.0, 119.0));
        p.kezelo.utem(&p.app);
        assert_eq!(p.app.get_aktiv_album(), "alb-tenger");
        assert!(!p.app.global::<KeresoAllapot>().get_szoveges_kereses());
        assert_eq!(p.mezo(), "");
        if magassag != 685 {
            // Mappanézetre visszatérve állítjuk vissza a következő magasságpróba keresését.
            p.app.invoke_mappa_valasztva(idx);
            p.kezelo.utem(&p.app);
            p.kattint(MEZO);
            p.gepel("tenger");
            p.var(&["tenger-este.png", "Tenger-reggel.png"])?;
        }
    }
    p.ablak.set_size(PhysicalSize::new(1000, 680));
    p.app.invoke_mappa_valasztva(idx);
    p.kezelo.utem(&p.app);

    // Csak albumnévre illő keresés: a PicasaPy az album képét találatnak veszi
    // (`meres-albumok-1115.txt`: `resultCount=1`, `searchRowVis=True`, `Albumok (2)`).
    p.kattint(MEZO);
    p.gepel("másik");
    p.var(&["hegy.png"])?;
    {
        let sav = p.app.global::<KeresoAllapot>();
        assert!(sav.get_szoveges_kereses());
        assert_eq!(sav.get_talalat_db(), 1);
    }
    assert_eq!(hasab_nevek(&p), vec!["Másik album".to_string()]);
    assert_eq!(
        p.app.get_mappafejlec_y(),
        64.0 + 66.0 + 22.0,
        "az Albumok fejléce, a találati sor és az egyező album adja a magasságot"
    );

    p.kattint(MEZO);
    p.billentyu(Key::Escape.into());
    p.var(&MIND)?;
    p.kattint(MEZO);
    p.gepel("nincstalalat");
    p.var(&[])?;
    assert!(hasab_nevek(&p).is_empty());
    assert_eq!(
        p.app.get_mappafejlec_y(),
        64.0 + 22.0,
        "találat és egyező album nélkül az Albumok szakasz elrejtőzik (csak Projektek marad)"
    );

    // Keresés törlése után a teljes 135 px-es mappafejléc, az összes album és a rács visszaáll.
    p.kattint(MEZO);
    p.billentyu(Key::Escape.into());
    p.var(&MIND)?;
    assert!(!p.app.global::<KeresoAllapot>().get_szoveges_kereses());
    assert_eq!(p.kezelo.allapot.borrow().fejlec_magassag(), FEJLEC_MAGASSAG);
    let helyreallt_nevek = hasab_nevek(&p);
    assert!(
        helyreallt_nevek.iter().any(|n| n == "Másik album")
            && helyreallt_nevek.iter().any(|n| n == "Csillagozott képek"),
        "törlés után a többi album és a Csillagozott sor visszatér: {helyreallt_nevek:?}"
    );
    Ok(())
}

/// Keresés közben a 24 képpontos `SearchGroupHeader` miatt több sor fér a rácsba, mint a
/// 135 képpontos mappafejléccel: a felépített sorablaknak a rács aljáig kell érnie, görgetve is.
#[test]
fn keresesi_talalatoknal_a_racs_alja_sem_marad_ures_1115() -> Result<(), String> {
    const MAPPA_DB: usize = 20;
    const RACS_BAL: usize = 272;
    const RACS_TETO: usize = 116;
    const SAV: usize = 150;
    let kepek: Vec<String> = (0..MAPPA_DB)
        .map(|i| format!("z{i:02}/zebra.png"))
        .collect();
    let kepek: Vec<&str> = kepek.iter().map(String::as_str).collect();
    let mut p = Proba::uj_tovabbi("kereses-racsalja-1115", &kepek)?;
    p.ablak.set_size(PhysicalSize::new(1000, 1447));
    rajz(&p.ablak);
    p.kattint(MEZO);
    p.gepel("zebra");
    p.var(&["zebra.png"; MAPPA_DB])?;
    assert!(p.app.global::<KeresoAllapot>().get_szoveges_kereses());
    let magassag = p.app.get_racs_magassag();
    assert!(magassag >= 1200.0, "a rács alacsony: {magassag}");
    let (jobb, alj) = (
        RACS_BAL + p.app.get_racs_szelesseg() as usize,
        RACS_TETO + magassag as usize,
    );
    // a bélyegképek megérkeztek: a rács alján is valódi cellák látszanak, nem csak fejlécek
    let fotok = p.kezelo.allapot.borrow().fotok.clone();
    for (id, foto) in fotok.into_iter().enumerate() {
        let (szel, mag) = (192, 144);
        let rgb = [40, 90, 160].repeat(192 * 144);
        p.kezelo
            .eredmeny_kuldo()
            .send(crate::munkasok::Eredmeny::Belyegkep {
                id,
                foto,
                kep: Some(pr_thumbs::belyegkep::Pixelek { szel, mag, rgb }),
                szerkesztett: false,
            })
            .map_err(|h| h.to_string())?;
    }
    p.kezelo.utem(&p.app);
    // a 186 képpontos csoportok (fejléc és képsor) különböző fázisai a rács tetején
    for gorgetes in [0.0_f32, -1023.0, -1185.0] {
        p.app.set_gorgetes(gorgetes);
        p.kezelo.utem(&p.app);
        rajz(&p.ablak);
        p.kezelo.utem(&p.app);
        let puffer = rajz(&p.ablak);
        // a rács fehér: ami nem az, az fejléc vagy cella (a jobb oldali görgetősáv nélkül)
        let nem_ures = (alj - SAV..alj)
            .flat_map(|y| (RACS_BAL..jobb - 16).map(move |x| y * 1000 + x))
            .filter(|&hely| {
                let kp = puffer[hely];
                [kp.r, kp.g, kp.b] != [255, 255, 255]
            })
            .count();
        assert!(
            nem_ures > 500,
            "a rács alsó {SAV} képpontja üres ({nem_ures} nem fehér képpont), görgetés: {gorgetes}"
        );
    }
    Ok(())
}

/// A PicasaPy `searchQuery` a vágott keresőszó: a találati sor nem őrzi a beírt szélső szóközöket.
#[test]
fn a_talalati_sor_a_vagott_keresoszot_irja_ki_1115() -> Result<(), String> {
    let mut p = Proba::uj("kereses-vagott-szo-1115")?;
    p.var(&MIND)?;
    let sor_kepe = |p: &mut Proba, beirt: &str| -> Result<RgbImage, String> {
        p.kattint(MEZO);
        p.gepel(beirt);
        p.var(&["tenger-este.png", "Tenger-reggel.png"])?;
        let kep = kepernyokep(p)?;
        p.billentyu(Key::Escape.into());
        p.var(&MIND)?;
        // az Albumok fejléce alatti egyetlen sor (86..108)
        Ok(imageops::crop_imm(&kep, 0, 86, 230, 22).to_image())
    };
    let vagott = sor_kepe(&mut p, "tenger")?;
    let szokozos = sor_kepe(&mut p, "  tenger  ")?;
    assert!(
        vagott
            .enumerate_pixels()
            .any(|(x, _, kp)| x > 34 && kp.0.iter().all(|&c| c < 90)),
        "a találati sor felirata nincs a mért sávban"
    );
    assert_eq!(
        vagott, szokozos,
        "a találati sor a beírt szóközöket is kiírja"
    );
    Ok(())
}

/// Három saját album a `nyaralas` mappában: a "tenger" szóra a "Tenger album" és a "Tengerpart"
/// illik, az "Alfa" nem, pedig névsorban az az első. A két illő albumban csak a
/// `Tenger-reggel.png` van, ezért a képtalálat a név szerinti kettő marad.
const HAROM_ALBUM_INI: &str = "[.album:alb-alfa]\r\nname=Alfa\r\ntoken=alb-alfa\r\n\
    [.album:alb-tenger]\r\nname=Tenger album\r\ntoken=alb-tenger\r\n\
    [.album:alb-part]\r\nname=Tengerpart\r\ntoken=alb-part\r\n\
    [Tenger-reggel.png]\r\nstar=yes\r\nalbums=alb-tenger,alb-part\r\n\
    [hegy.png]\r\nstar=yes\r\nalbums=alb-alfa\r\ncaption=naplemente\r\n";

/// Addig ütemez, amíg a feltétel igaz lesz.
fn var_amig(p: &mut Proba, mit: &str, igaz: impl Fn(&Proba) -> bool) -> Result<(), String> {
    let veg = Instant::now() + VARAKOZAS;
    loop {
        p.kezelo.utem(&p.app);
        if igaz(p) {
            return Ok(());
        }
        if Instant::now() > veg {
            return Err(format!("nem teljesült: {mit}"));
        }
        std::thread::sleep(Duration::from_millis(5));
    }
}

/// A névvel megadott album képszáma a menük teljes albumlistájában.
fn album_db(p: &Proba, nev: &str) -> Option<i32> {
    p.app
        .get_albumok()
        .iter()
        .find(|album| album.nev == nev)
        .map(|album| album.db)
}

/// A három albumos képtár a "tenger" szóra szűkítve.
fn harom_albumos_kereses(nev: &str) -> Result<Proba, String> {
    let mut p = Proba::uj_inivel(nev, HAROM_ALBUM_INI)?;
    p.var(&MIND)?;
    var_amig(&mut p, "a három album megjelenik", |p| {
        ["Alfa", "Tenger album", "Tengerpart"]
            .iter()
            .all(|nev| album_db(p, nev) == Some(1))
    })?;
    p.kattint(MEZO);
    p.gepel("tenger");
    p.var(&["tenger-este.png", "Tenger-reggel.png"])?;
    Ok(p)
}

/// A PicasaPy csak a bal hasábot szűri (`FolderPaneContent.qml`), a kép menüje a teljes
/// albumlistát kapja (`MainPhotoContextMenu.qml`).
#[test]
fn kereses_kozben_a_keresoszora_nem_illo_albumba_is_adhato_kep_1115() -> Result<(), String> {
    let mut p = harom_albumos_kereses("kereses-albummenu-1115")?;
    let sorok = p.menusorokat_figyel();
    let sor = |felirat: &str| {
        sorok
            .borrow()
            .iter()
            .find(|(f, ..)| f == felirat)
            .map(|&(_, x, y)| (x, y))
    };
    p.jobb_kattint(p.belyegkep_kattintasi_pont(0));
    p.kattint(sor("Hozzáadás az albumhoz").ok_or("nincs albumos almenü")?);
    // az almenü sorai a kirajzolás utáni 1 ms-os időzítőkből érkeznek
    for _ in 0..100 {
        if sor("Tenger album").is_some() {
            break;
        }
        rajz(&p.ablak);
        std::thread::sleep(Duration::from_millis(3));
        slint::platform::update_timers_and_animations();
    }
    p.kattint(sor("Alfa").ok_or("a keresőszóra nem illő album hiányzik az almenüből")?);
    var_amig(&mut p, "az Alfa album megkapja a képet", |p| {
        album_db(p, "Alfa") == Some(2)
    })?;
    let ini = p.keptar.join("csalad").join(".picasa.ini");
    let szoveg = std::fs::read_to_string(&ini).map_err(|h| h.to_string())?;
    assert!(
        szoveg.contains("[tenger-este.png]") && szoveg.contains("albums=alb-alfa"),
        "a kép tagsága nem került az ini-be: {szoveg}"
    );
    Ok(())
}

/// Valódi húzás: lenyomás a képen, nyolc lépés a célig, felengedés.
fn huz(p: &mut Proba, honnan: (f32, f32), hova: (f32, f32)) {
    // két egymás utáni lenyomás ne olvadjon dupla kattintássá
    std::thread::sleep(Duration::from_millis(550));
    slint::platform::update_timers_and_animations();
    rajz(&p.ablak);
    let button = PointerEventButton::Left;
    let kezdet = LogicalPosition::new(honnan.0, honnan.1);
    let ablak = p.app.window();
    ablak.dispatch_event(WindowEvent::PointerMoved { position: kezdet });
    ablak.dispatch_event(WindowEvent::PointerPressed {
        position: kezdet,
        button,
    });
    for lepes in 1..=8 {
        let arany = lepes as f32 / 8.0;
        let position = LogicalPosition::new(
            honnan.0 + (hova.0 - honnan.0) * arany,
            honnan.1 + (hova.1 - honnan.1) * arany,
        );
        p.app
            .window()
            .dispatch_event(WindowEvent::PointerMoved { position });
        slint::platform::update_timers_and_animations();
        p.kezelo.utem(&p.app);
        rajz(&p.ablak);
    }
    p.app.window().dispatch_event(WindowEvent::PointerReleased {
        position: LogicalPosition::new(hova.0, hova.1),
        button,
    });
    slint::platform::update_timers_and_animations();
    p.kezelo.utem(&p.app);
}

/// Keresés közben a húzás a látott albumsorba ír: a 22 képpontos találati sor lejjebb tolja a
/// sorokat, és a hasáb szűrt listája számít, amelyben az "Alfa" nincs benne.
#[test]
fn kereses_kozben_az_albumsorra_huzott_kep_a_latott_albumba_kerul_1115() -> Result<(), String> {
    // 64..86 a szakaszfej, 86..108 a találati sor, alatta a két illő album
    const TALALATI_SOR: (f32, f32) = (100.0, 97.0);
    const TENGER_ALBUM: (f32, f32) = (100.0, 119.0);
    const TENGERPART: (f32, f32) = (100.0, 141.0);
    let mut p = harom_albumos_kereses("kereses-albumhuzas-1115")?;
    let ini = p.keptar.join("csalad").join(".picasa.ini");
    let tagsag = || {
        std::fs::read_to_string(&ini).ok().and_then(|szoveg| {
            szoveg
                .lines()
                .find(|sor| sor.starts_with("albums="))
                .map(str::to_owned)
        })
    };
    let kep = p.belyegkep_kattintasi_pont(0);

    huz(&mut p, kep, TALALATI_SOR);
    huz(&mut p, kep, TENGERPART);
    var_amig(&mut p, "a második album megkapja a képet", |_| {
        tagsag().is_some()
    })?;
    // ha a találati sorra ejtés is írt volna, az írósorban ez előtt állna a tagsága
    assert_eq!(tagsag().as_deref(), Some("albums=alb-part"));

    // a mentés utáni újraolvasás a rácsot újraépíti: a következő húzás csak utána indul
    let nyugalom = Instant::now() + Duration::from_secs(2);
    var_amig(&mut p, "a mentés utáni nyugalom", |_| {
        Instant::now() > nyugalom
    })?;
    p.kivar()?;
    p.var(&["tenger-este.png", "Tenger-reggel.png"])?;
    huz(&mut p, kep, TENGER_ALBUM);
    var_amig(&mut p, "az első album megkapja a képet", |_| {
        tagsag().is_some_and(|sor| sor.contains("alb-tenger"))
    })?;
    assert_eq!(tagsag().as_deref(), Some("albums=alb-part,alb-tenger"));
    assert_eq!(p.mezo(), "tenger", "a húzás nem törli a keresést");
    Ok(())
}

/// Valódi kattintás a bal hasáb megnevezett mappasorra.
fn mappasorra_kattint(p: &mut Proba, nev: &str) -> Result<(), String> {
    let lista = p.kezelo.oldalsav_lista();
    let mut sor = None;
    for i in 0..lista.row_count() {
        if let Some(elem) = lista.row_data(i) {
            if elem.fajta == "folder" && elem.nev == nev {
                sor = Some(i as i32);
                break;
            }
        }
    }
    let idx = sor.ok_or_else(|| format!("hiányzik a {nev} mappasor"))?;
    p.kattint((60.0, p.app.get_mappafejlec_y() + 33.0 + 22.0 * idx as f32));
    p.kezelo.utem(&p.app);
    Ok(())
}

/// A szűrőgomb ki- és bekapcsolása megtartja a mappára szűkítést, találat nélküli
/// mappára kattintva pedig üres marad a rács a zöld sávval (#1115).
#[test]
fn a_szurogomb_megtartja_a_szukitest_es_ures_mappa_ures_racsot_ad_1115() -> Result<(), String> {
    let mut p = Proba::uj_tovabbi("kereses-szurogomb-1115", &["ures/ures.png"])?;
    p.kattint(MEZO);
    p.gepel("tenger");
    p.var(&["tenger-este.png", "Tenger-reggel.png"])?;
    mappasorra_kattint(&mut p, "nyaralas")?;
    p.var(&["Tenger-reggel.png"])?;

    p.kattint(CSILLAG);
    p.kivar()?;
    assert_eq!(p.lathato(), ["Tenger-reggel.png"]);
    p.kattint(CSILLAG);
    p.kivar()?;
    assert_eq!(
        p.lathato(),
        ["Tenger-reggel.png"],
        "a szűrőgomb kapcsolása eldobta a szűkítést"
    );
    assert_eq!(p.mezo(), "tenger");
    assert_eq!(p.kezelo.allapot.borrow().talalat_db(), 2);

    mappasorra_kattint(&mut p, "ures")?;
    p.var(&[])?;
    let sav = p.app.global::<KeresoAllapot>();
    assert!(
        sav.get_sav_lathato(),
        "üres rács mellett is álljon a zöld sáv"
    );
    assert_eq!(sav.get_talalat_db(), 2);
    assert_eq!(p.mezo(), "tenger");
    Ok(())
}

/// Új szöveg után a régi találatok nem szűkülnek: a függő keresés alatti
/// mappakattintás csak feljegyzi a szűkítést, a válaszra lép életbe (#1115).
#[test]
fn fuggo_kereses_alatti_kattintas_csak_feljegyzi_a_szukitest_1115() -> Result<(), String> {
    let mut p = Proba::uj("kereses-fuggo-1115")?;
    p.var(&MIND)?;
    p.kattint(MEZO);
    p.gepel("tenger");
    p.var(&["tenger-este.png", "Tenger-reggel.png"])?;
    mappasorra_kattint(&mut p, "nyaralas")?;
    p.var(&["Tenger-reggel.png"])?;

    p.kattint(MEZO);
    p.billentyu(Key::End.into());
    p.gepel(" reggel");
    mappasorra_kattint(&mut p, "csalad")?;
    assert_ne!(
        p.lathato(),
        ["tenger-este.png"],
        "a régi találatok maradtak az új szöveg alatt"
    );
    p.var(&[])?;
    let sav = p.app.global::<KeresoAllapot>();
    assert!(
        sav.get_sav_lathato(),
        "a feljegyzett szűkítés életbe lépett"
    );
    assert_eq!(sav.get_talalat_db(), 1);
    assert_eq!(p.mezo(), "tenger reggel");
    Ok(())
}

/// Album nézetből indított keresés közben a mappára kattintás szűkít, nem lép
/// ki a keresésből (#1115).
#[test]
fn albumnezetbol_inditott_keresesben_a_mappakattintas_szukit_1115() -> Result<(), String> {
    let mut p = Proba::uj_inivel("kereses-albumnezet-1115", KET_ALBUM_INI)?;
    p.var(&MIND)?;
    var_amig(&mut p, "a két album megjelenik", |p| {
        album_db(p, "Tenger album") == Some(1) && album_db(p, "Másik album") == Some(1)
    })?;
    p.kattint(MEZO);
    p.gepel("tenger");
    p.var(&["tenger-este.png", "Tenger-reggel.png"])?;
    // az illő albumsor nyitja az album nézetet, a keresés törlődik
    p.kattint((100.0, 119.0));
    p.kezelo.utem(&p.app);
    assert_eq!(p.app.get_aktiv_album(), "alb-tenger");
    assert_eq!(p.mezo(), "");

    p.kattint(MEZO);
    p.gepel("tenger");
    // albumnézetben a keresés az album képei között szűr
    p.var(&["Tenger-reggel.png"])?;
    mappasorra_kattint(&mut p, "nyaralas")?;
    p.var(&["Tenger-reggel.png"])?;
    assert_eq!(p.mezo(), "tenger", "a kattintás kilépett a keresésből");
    assert_eq!(p.app.get_aktiv_album(), "alb-tenger");
    assert!(p.app.global::<KeresoAllapot>().get_sav_lathato());
    // az albumban kép nélküli mappa üres rácsot ad, a kattintás nem marad hatástalan
    mappasorra_kattint(&mut p, "csalad")?;
    p.var(&[])?;
    assert_eq!(p.mezo(), "tenger");
    Ok(())
}

/// Ezer fölötti keresés kis mappára szűkítve is kérdez a mentés előtt: a
/// szűkítés az összes találat számát nem változtatja (#1115).
#[test]
fn ezer_folotti_kereses_kis_mappara_szukitve_is_kerdez_1115() -> Result<(), String> {
    let mut kepek: Vec<String> = (0..1000).map(|i| format!("sok/kep{i:04}.png")).collect();
    kepek.push("kicsi/kep.png".to_string());
    let kepek: Vec<&str> = kepek.iter().map(String::as_str).collect();
    let mut p = Proba::uj_tovabbi("kereses-ezer-1115", &kepek)?;
    p.kattint(MEZO);
    p.gepel("kep");
    var_amig(&mut p, "1001 találat", |p| {
        p.app.global::<KeresoAllapot>().get_talalat_db() == 1001
    })?;
    mappasorra_kattint(&mut p, "kicsi")?;
    p.var(&["kep.png"])?;
    assert_eq!(p.kezelo.allapot.borrow().talalat_db(), 1001);
    crate::felulet::eszkozok_felulet::kereses_mentese(&p.app);
    assert!(
        p.app
            .global::<EszkozokAllapot>()
            .get_kereses_mentes_kerdes(),
        "kis mappára szűkítve nem kérdezett a mentés"
    );
    Ok(())
}
