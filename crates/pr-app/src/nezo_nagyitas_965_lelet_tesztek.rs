//! A #965 utolsó független leletének pontjai (1.1-1.3, 1.5-1.7, 3.1, 3.3), valódi
//! eseményekkel és a kirajzolt képpontokkal.

use std::path::{Path, PathBuf};
use std::time::Duration;

use image::{ImageFormat, Rgb, RgbImage};
use slint::platform::{PointerEventButton, WindowEvent};
use slint::{ComponentHandle, Image, LogicalPosition, Rgb8Pixel, SharedPixelBuffer};

use super::atnezes::{allit, egyszinu, ertek, eszkozt_nyit, frissit, kozep, nyit};
use super::{foto_iras, kulon_slint_szal, VagasProba};
use crate::felulet_generalt::{MenuAllapot, NezoNagyitasAllapot};
use crate::gyorsnezo_932::horog;
use crate::kepernyokep::racs_tesztek::TesztMappa;
use crate::GyorsNezoAllapot;

/// 1 képpont széles fekete-fehér csíkok: a kicsinyítés és a méretezés minden hibája látszik.
fn csikos() -> RgbImage {
    RgbImage::from_fn(2400, 1600, |x, _| {
        let ertek = if x % 2 == 0 { 0 } else { 255 };
        Rgb([ertek, ertek, ertek])
    })
}

/// Minden képpont a helyét kódolja: a rajzolt képpont egyetlen forráspont lehet.
fn egyedi() -> RgbImage {
    RgbImage::from_fn(2400, 1600, |x, y| {
        Rgb([
            (x % 256) as u8,
            (y % 256) as u8,
            (((x / 256) << 4) | (y / 256)) as u8,
        ])
    })
}

/// A képterület bal felső sarka és mérete ablakkoordinátában.
fn terulet(p: &VagasProba) -> (f32, f32, f32, f32) {
    (
        294.0,
        p.app.global::<MenuAllapot>().get_magassag() + 60.0,
        p.app.get_nezo_kepterulet_szel(),
        p.app.get_nezo_kepterulet_mag(),
    )
}

/// Megvárja, hogy a 20 ms-os ütemek és a háttérszálak lefussanak.
fn telik(p: &mut VagasProba, ms: u64) {
    for _ in 0..ms / 10 {
        std::thread::sleep(Duration::from_millis(10));
        slint::platform::update_timers_and_animations();
        p.kezelo.utem(&p.app);
    }
    frissit(p);
}

/// A képterület közepe fölötti sor 40 képpontja.
fn sor_minta(p: &mut VagasProba) -> Vec<u8> {
    let (x, y) = kozep(p);
    let kep = p.rajzol();
    (0..40)
        .map(|i| kep.get_pixel(x as u32 - 20 + i, y as u32 - 60).0[0])
        .collect()
}

/// Az 1 képpontos csíkok a rajzolt képen is 1 képpontosak.
fn eles(p: &mut VagasProba) -> bool {
    sor_minta(p)
        .windows(2)
        .all(|par| par[0].abs_diff(par[1]) > 200)
}

/// A kicsinyített csíkok szürkék: nincs tiszta fekete és fehér képpont (recésedés).
fn szurt(p: &mut VagasProba) -> bool {
    sor_minta(p).iter().all(|v| (40..=215).contains(v))
}

fn teljes_szel(p: &VagasProba) -> u32 {
    p.app
        .global::<GyorsNezoAllapot>()
        .get_teljes_kep()
        .size()
        .width
}

/// A legvilágosabb és a legsötétebb érték különbsége.
fn szoras(minta: &[u8]) -> u8 {
    let (also, felso) = minta
        .iter()
        .fold((u8::MAX, u8::MIN), |(a, f), &v| (a.min(v), f.max(v)));
    felso.saturating_sub(also)
}

/// A teljes kép egy képpontjának vörös értéke.
fn teljes_keppont(p: &VagasProba, x: u32, y: u32) -> Option<u8> {
    let kep = p.app.global::<GyorsNezoAllapot>().get_teljes_kep();
    let puffer = kep.to_rgb8()?;
    let hely = (y as usize) * (puffer.width() as usize) + (x as usize);
    puffer.as_slice().get(hely).map(|keppont| keppont.r)
}

fn nezett_ut(p: &VagasProba) -> Result<PathBuf, String> {
    let allapot = p.kezelo.allapot.borrow();
    allapot
        .nezett
        .and_then(|id| allapot.fotok.get(id).map(|foto| foto.ut.clone()))
        .ok_or_else(|| "nincs nézett kép".to_owned())
}

/// A nézőt a megadott képpel, a teljes kép kezelőjével együtt nyitja meg.
fn nyit_mappat(mappa: &Path, nev: &str, kep: &RgbImage) -> Result<VagasProba, String> {
    let foto = foto_iras(&mappa.join(nev), kep, ImageFormat::Png)?;
    let mut proba = VagasProba::uj_merettel(mappa, &[foto], 1000, 680)?;
    crate::nezo_kijelzo::bekot(&proba.app);
    if !proba.kezelo.nyiss_nezot(&proba.app, 0) {
        return Err("a próbakép nem nyílt meg".to_owned());
    }
    proba.varj("a kép megnyitása", |p| {
        p.kezelo.szerkeszto.borrow().eredeti().is_some()
    })?;
    Ok(proba)
}

#[test]
fn tdd965_nyitott_eszkoznel_a_nagyitott_kep_eles() -> Result<(), String> {
    for (esemeny, eszkoz) in [
        ("retouch", "retouch"),
        ("redeye-enter", "redeye"),
        ("text", "text"),
    ] {
        kulon_slint_szal(move || {
            let mut n = nyit(&format!("965-lelet-eles-{eszkoz}"), &csikos(), None)?;
            let p = &mut n.proba;
            let _orzo = crate::gyorsnezo_932::bekot(&p.app, &p.kezelo.allapot, &p.kezelo.modell);
            eszkozt_nyit(p, esemeny, eszkoz)?;
            allit(p, 0.5);
            p.varj(&format!("{eszkoz}: a teljes kép"), |p| {
                teljes_szel(p) == 2400
            })?;
            telik(p, 100);
            assert!(
                eles(p),
                "{eszkoz}: a nagyított kép éles: {:?}",
                sor_minta(p)
            );
            Ok(())
        })?;
    }
    Ok(())
}

#[test]
fn tdd965_nyitott_eszkoznel_a_fuggoben_levo_folt_az_eles_kepen_latszik() -> Result<(), String> {
    // bal fele sima, jobb fele 4 képpontos csíkos: a folt (Poisson-keverés) a mintázatot viszi át
    let kep = RgbImage::from_fn(2400, 1600, |x, _| {
        let ertek = match x {
            0..1200 => 120,
            _ if (x / 4) % 2 == 0 => 60,
            _ => 180,
        };
        Rgb([ertek, ertek, ertek])
    });
    let mut n = nyit("965-lelet-folt", &kep, None)?;
    let p = &mut n.proba;
    let _orzo = crate::gyorsnezo_932::bekot(&p.app, &p.kezelo.allapot, &p.kezelo.modell);
    eszkozt_nyit(p, "retouch", "retouch")?;
    allit(p, 0.5);
    p.varj("a teljes kép", |p| teljes_szel(p) == 2400)?;
    let (x0, y0, szel, mag) = terulet(p);
    let (cx, cy) = kozep(p);
    // a kép oszlopa és sora a (cx - 100, cy) ablakpontban
    let oszlop = (cx - 100.0 - x0 - ((szel - 2400.0) / 2.0).round()) as u32;
    let sor = (cy - y0 - ((mag - 1600.0) / 2.0).round()) as u32;
    let teljes_szoras = move |p: &VagasProba| {
        let minta: Option<Vec<u8>> = (0..16)
            .map(|i| teljes_keppont(p, oszlop - 8 + i, sor))
            .collect();
        minta.map(|minta| szoras(&minta))
    };
    assert_eq!(teljes_szoras(p), Some(0), "a cél a folt előtt sima");

    p.kattint(cx - 100.0, cy);
    frissit(p);
    assert!(
        p.app.get_szerkeszto_allapot().retouch_cel_van,
        "cél kijelölve"
    );
    p.kattint(cx + 100.0, cy);
    p.varj("a folt mintázata az éles képen", move |p| {
        teljes_szoras(p).is_some_and(|szoras| szoras > 50)
    })?;
    telik(p, 100);
    let rajz = p.rajzol();
    let latott: Vec<u8> = (0..16)
        .map(|i| rajz.get_pixel(cx as u32 - 108 + i, cy as u32).0[0])
        .collect();
    assert!(szoras(&latott) > 50, "a folt a kirajzolt képen: {latott:?}");
    Ok(())
}

#[test]
fn tdd965_egyszerre_egy_dekodolas_es_kozben_az_elo_elonezet_latszik() -> Result<(), String> {
    let mut n = nyit("965-lelet-egy-dekodolas", &egyszinu(40), None)?;
    let p = &mut n.proba;
    let ut = nezett_ut(p)?;
    let _orzo = crate::gyorsnezo_932::bekot(&p.app, &p.kezelo.allapot, &p.kezelo.modell);
    let vilagos = |p: &VagasProba| teljes_keppont(p, 0, 0);
    allit(p, 1.0);
    p.varj("a teljes kép", move |p| vilagos(p).is_some_and(|v| v < 60))?;

    let latott = |p: &mut VagasProba| {
        let (x, y) = kozep(p);
        p.rajzol().get_pixel(x as u32, y as u32).0[0]
    };
    assert!(latott(p) < 60, "a kiinduló kép sötét");

    horog::ujra(&ut, true);
    p.app.invoke_szerkeszto_esemeny("fill-preview".into(), 0.3);
    p.kezelo.utem(&p.app);
    assert_eq!(teljes_szel(p), 2400, "az éles kép nem tűnik el azonnal");
    for ertek in [0.4, 0.7, 1.0] {
        p.app
            .invoke_szerkeszto_esemeny("fill-preview".into(), ertek);
        telik(p, 100);
    }
    p.varj("nagyítva az élő előnézet", |p| teljes_szel(p) == 0)?;
    telik(p, 300);
    let elo = latott(p);
    assert!(
        elo > 80,
        "a csúszka hatása nagyítva is azonnal látszik: {elo}"
    );
    eszkozt_nyit(p, "retouch", "retouch")?;
    telik(p, 100);
    eszkozt_nyit(p, "retouch-cancel", "")?;
    telik(p, 100);
    // az utolsó kérés tartalma: ennek kell a végén látszania
    p.app.invoke_szerkeszto_esemeny("fill-commit".into(), 1.0);
    telik(p, 100);
    let futas = horog::allas(&ut);
    assert_eq!(
        (futas.indult, futas.csucs),
        (1, 1),
        "egyszerre egy dekódolás"
    );

    horog::nyit(&ut);
    p.varj("a legutóbbi tartalom", move |p| {
        vilagos(p).is_some_and(|v| v > 80)
    })?;
    telik(p, 300);
    let futas = horog::allas(&ut);
    assert!(
        futas.indult <= 2 && futas.csucs == 1,
        "a közbenső kérések kimaradnak: {} indult, csúcs {}",
        futas.indult,
        futas.csucs
    );
    Ok(())
}

#[test]
fn tdd965_illesztes_es_100_kozott_a_kicsinyitett_kep_szurt() -> Result<(), String> {
    let mut n = nyit("965-lelet-szurt", &csikos(), None)?;
    let p = &mut n.proba;
    let _orzo = crate::gyorsnezo_932::bekot(&p.app, &p.kezelo.allapot, &p.kezelo.modell);
    for ertek in [0.25, 0.4] {
        allit(p, ertek);
        p.varj(&format!("{ertek}: a szűrt kicsinyítés"), |p| {
            teljes_szel(p) == 2400 && szurt(p)
        })?;
    }
    // 1:1-nél és fölötte a fájl képpontjai maradnak
    allit(p, 0.5);
    p.varj("1:1-ben éles", eles)?;
    Ok(())
}

/// Nagyításkor a régi, kisebb szűrt kép nem nyúlhat fel: az új elkészültéig a teljes kép látszik.
#[test]
fn tdd965_a_kinott_szurt_kep_nem_nyulik_fel() -> Result<(), String> {
    let mut n = nyit("965-lelet-kinott", &csikos(), None)?;
    let p = &mut n.proba;
    let _orzo = crate::gyorsnezo_932::bekot(&p.app, &p.kezelo.allapot, &p.kezelo.modell);
    allit(p, 0.25);
    p.varj("a szűrt kicsinyítés", |p| {
        teljes_szel(p) == 2400 && szurt(p)
    })?;
    // a kirajzoltnál kisebb szűrt kép, ahogy közvetlenül egy nagyítás után marad
    let mut kicsi = SharedPixelBuffer::<Rgb8Pixel>::new(400, 266);
    kicsi
        .make_mut_slice()
        .fill(Rgb8Pixel { r: 255, g: 0, b: 0 });
    p.app
        .global::<GyorsNezoAllapot>()
        .set_kicsinyitett_kep(Image::from_rgb8(kicsi));
    let (x, y) = kozep(p);
    let keppont = *p.rajzol().get_pixel(x as u32, y as u32 - 60);
    assert_eq!(
        keppont.0[0], keppont.0[1],
        "a teljes kép látszik: {keppont:?}"
    );
    Ok(())
}

#[test]
fn tdd965_a_kep_sorszamanak_eltolodasakor_a_nagyitott_kep_eles_marad() -> Result<(), String> {
    let alap = TesztMappa::uj("965-lelet-sorszam")?;
    let mappa = alap.0.join("album");
    let mut proba = nyit_mappat(&mappa, "b.png", &csikos())?;
    let p = &mut proba;
    let _orzo = crate::gyorsnezo_932::bekot(&p.app, &p.kezelo.allapot, &p.kezelo.modell);
    allit(p, 0.5);
    p.varj("az éles kép", |p| teljes_szel(p) == 2400 && eles(p))?;

    let elso = foto_iras(&mappa.join("a.png"), &egyszinu(90), ImageFormat::Png)?;
    let uj_ut = elso.ut.clone();
    let mut mappak = p.kezelo.allapot.borrow().konyvtar_pillanatkep();
    mappak[0].fotok.insert(0, elso);
    p.kezelo.valtozasok_erkeztek(
        &p.app,
        pr_scan::Valtozasok {
            uj_kepek: vec![uj_ut],
            ..Default::default()
        },
        mappak,
    );
    assert_eq!(p.kezelo.allapot.borrow().nezett, Some(1), "eltolódott");
    telik(p, 300);
    assert_eq!(teljes_szel(p), 2400, "a teljes kép megmarad");
    assert!(eles(p), "a nagyított kép éles marad: {:?}", sor_minta(p));
    Ok(())
}

#[test]
fn tdd965_a_lemezen_megvaltozott_fajl_uj_tartalma_latszik() -> Result<(), String> {
    let mut n = nyit("965-lelet-fajlcsere", &egyszinu(40), None)?;
    let p = &mut n.proba;
    let ut = nezett_ut(p)?;
    let _orzo = crate::gyorsnezo_932::bekot(&p.app, &p.kezelo.allapot, &p.kezelo.modell);
    allit(p, 1.0);
    p.varj("a teljes kép", |p| {
        teljes_keppont(p, 0, 0).is_some_and(|v| v < 60)
    })?;

    let cserelt = foto_iras(&ut, &egyszinu(200), ImageFormat::Png)?;
    let mut mappak = p.kezelo.allapot.borrow().konyvtar_pillanatkep();
    mappak[0].fotok[0].meret = cserelt.meret;
    mappak[0].fotok[0].mtime_ns = 2;
    p.kezelo.valtozasok_erkeztek(
        &p.app,
        pr_scan::Valtozasok {
            modosult_kepek: vec![ut],
            ..Default::default()
        },
        mappak,
    );
    p.varj("az új tartalom a teljes képen", |p| {
        teljes_keppont(p, 0, 0).is_some_and(|v| v > 150)
    })?;
    telik(p, 100);
    let (x, y) = kozep(p);
    let latott = p.rajzol().get_pixel(x as u32, y as u32).0[0];
    assert!(latott > 150, "az új tartalom látszik: {latott}");
    assert_eq!(ertek(p), 1.0);
    Ok(())
}

#[test]
fn tdd965_a_talca_nagyito_gombjai_lenyomasra_hatnak() -> Result<(), String> {
    let mut n = nyit("965-lelet-gombok", &egyszinu(90), None)?;
    let p = &mut n.proba;
    let y = p.app.window().size().height as f32 - 74.0;
    let bal = p.app.get_nezo_nagyitas_x() - 110.0;
    for (x, vart, mit) in [(bal + 18.5, 0.0_f32, "Illesztés"), (bal + 55.5, 0.5, "1:1")] {
        allit(p, 0.25);
        let pont = LogicalPosition::new(x, y);
        p.app
            .window()
            .dispatch_event(WindowEvent::PointerMoved { position: pont });
        p.app.window().dispatch_event(WindowEvent::PointerPressed {
            position: pont,
            button: PointerEventButton::Left,
        });
        frissit(p);
        let lenyomva = p.app.global::<NezoNagyitasAllapot>().get_ertek();
        p.app.window().dispatch_event(WindowEvent::PointerReleased {
            position: pont,
            button: PointerEventButton::Left,
        });
        assert_eq!(lenyomva, vart, "{mit}: lenyomásra hat");
    }
    Ok(())
}

/// A képterület középső környékén a rajzolt képpontok a `vart` kép saját képpontjai.
fn fajl_keppontjai(p: &mut VagasProba, vart: &RgbImage, nagyitas: u32) -> Result<(), String> {
    let (x0, y0, szel, mag) = terulet(p);
    let k = i64::from(nagyitas);
    let kezdo =
        |terulet: f32, oldal: u32| ((terulet - (oldal * nagyitas) as f32) / 2.0).round() as i64;
    let (kep_x, kep_y) = (kezdo(szel, vart.width()), kezdo(mag, vart.height()));
    let (cx, cy) = kozep(p);
    let kozepso =
        |ablak: f32, eredet: f32, kep_eleje: i64| ((ablak - eredet) as i64 - kep_eleje) / k;
    let (ko, ks) = (kozepso(cx, x0, kep_x), kozepso(cy, y0, kep_y));
    let rajz = p.rajzol();
    for (di, dj) in [(-37, -23), (0, 0), (-51, 40), (-60, 33), (13, -38)] {
        let (i, j) = (ko + di, ks + dj);
        let sx = x0 as i64 + kep_x + k * i + k / 2;
        let sy = y0 as i64 + kep_y + k * j + k / 2;
        let rajzolt = *rajz.get_pixel(sx as u32, sy as u32);
        let fajl = *vart.get_pixel(i as u32, j as u32);
        if rajzolt != fajl {
            return Err(format!(
                "{nagyitas}x, ({i}, {j}): rajzolt {rajzolt:?}, a fájlban {fajl:?}"
            ));
        }
    }
    Ok(())
}

#[test]
fn tdd965_a_rendes_nezo_a_fajl_valodi_keppontjait_rajzolja() -> Result<(), String> {
    let forras = egyedi();
    let vagott = image::imageops::crop_imm(&forras, 600, 400, 1200, 800).to_image();
    let forgatott = image::imageops::rotate90(&vagott);
    let masik_irany = image::imageops::rotate270(&vagott);
    let ini = "[a.png]\nfilters=crop64=1,40004000c000c000;\n\
               crop=rect64(40004000c000c000)\nrotate=rotate(1)\n";
    let ini_270 = "[a.png]\nfilters=crop64=1,40004000c000c000;\n\
                   crop=rect64(40004000c000c000)\nrotate=rotate(3)\n";
    let esetek = [
        ("sima", None, &forras, None),
        ("forgatott-vagott", Some(ini), &forgatott, None),
        // a PicasaPy `test_1_az_1_forgatott_kepnel_3760.py` mindkét iránya (#1116)
        ("forgatott-270", Some(ini_270), &masik_irany, None),
        ("eszkozzel", Some(ini), &forgatott, Some("retouch")),
    ];
    for (nev, ini, vart, eszkoz) in esetek {
        let (forras, vart) = (forras.clone(), vart.clone());
        kulon_slint_szal(move || {
            let mut n = nyit(&format!("965-lelet-keppont-{nev}"), &forras, ini)?;
            let p = &mut n.proba;
            let _orzo = crate::gyorsnezo_932::bekot(&p.app, &p.kezelo.allapot, &p.kezelo.modell);
            if let Some(eszkoz) = eszkoz {
                eszkozt_nyit(p, eszkoz, eszkoz)?;
            }
            for (ertek, nagyitas) in [(0.5, 1), (1.0, 4)] {
                allit(p, ertek);
                let szel = vart.width();
                p.varj(&format!("{nev}: a teljes kép"), move |p| {
                    teljes_szel(p) == szel
                })?;
                telik(p, 100);
                fajl_keppontjai(p, &vart, nagyitas).map_err(|hiba| format!("{nev}: {hiba}"))?;
            }
            Ok(())
        })?;
    }
    Ok(())
}

/// Dekódolási hiba után a régi tartalmú éles kép nem marad kint, és a közben újra olvasható
/// fájl illesztés és újra nagyítás után újra dekódolódik (#1070).
#[test]
fn tdd1070_dekodolasi_hiba_utan_a_mostani_tartalom_latszik() -> Result<(), String> {
    let mut n = nyit("1070-dekodolasi-hiba", &egyszinu(40), None)?;
    let p = &mut n.proba;
    let ut = nezett_ut(p)?;
    let _orzo = crate::gyorsnezo_932::bekot(&p.app, &p.kezelo.allapot, &p.kezelo.modell);
    allit(p, 1.0);
    p.varj("a teljes kép", |p| {
        teljes_keppont(p, 0, 0).is_some_and(|v| v < 60)
    })?;

    std::fs::write(&ut, b"nem kep").map_err(|hiba| hiba.to_string())?;
    let mut mappak = p.kezelo.allapot.borrow().konyvtar_pillanatkep();
    mappak[0].fotok[0].meret = 7;
    mappak[0].fotok[0].mtime_ns = 2;
    p.kezelo.valtozasok_erkeztek(
        &p.app,
        pr_scan::Valtozasok {
            modosult_kepek: vec![ut.clone()],
            ..Default::default()
        },
        mappak,
    );
    p.varj("a régi éles kép lekerül", |p| teljes_szel(p) == 0)?;
    telik(p, 200);
    assert_eq!(teljes_szel(p), 0, "a régi tartalom nem tér vissza");

    // a fájl újra olvasható, de erről nem érkezik változás: az Illesztés és a Tényleges
    // méret gomb kattintása indítja újra a dekódolást
    let _ = foto_iras(&ut, &egyszinu(200), ImageFormat::Png)?;
    let y = p.app.window().size().height as f32 - 74.0;
    let bal = p.app.get_nezo_nagyitas_x() - 110.0;
    p.kattint(bal + 18.5, y);
    telik(p, 100);
    assert_eq!(ertek(p), 0.0, "az Illesztés gomb visszaállít");
    p.kattint(bal + 55.5, y);
    p.varj("az újra olvasható fájl teljes képe", |p| {
        teljes_keppont(p, 0, 0).is_some_and(|v| v > 150)
    })?;
    telik(p, 100);
    let (x, y) = kozep(p);
    let latott = p.rajzol().get_pixel(x as u32, y as u32).0[0];
    assert!(latott > 150, "a mostani tartalom látszik: {latott}");
    Ok(())
}

/// Törlés után másik kép kerül ugyanarra a sorszámra: a nagyított nézet annak a saját
/// tartalmát és méretét mutatja, nem a törölt képét (#1070).
#[test]
fn tdd1070_torles_utan_a_sorszamra_lepo_kep_sajat_tartalma_latszik() -> Result<(), String> {
    let alap = TesztMappa::uj("1070-torles-sorszam")?;
    let mappa = alap.0.join("album");
    let torolt = foto_iras(&mappa.join("a.png"), &egyszinu(40), ImageFormat::Png)?;
    let lepo_kep = RgbImage::from_pixel(1200, 800, Rgb([200, 200, 200]));
    let lepo = foto_iras(&mappa.join("b.png"), &lepo_kep, ImageFormat::Png)?;
    let lepo_ut = lepo.ut.clone();
    let mut proba = VagasProba::uj_merettel(&mappa, &[torolt.clone(), lepo], 1000, 680)?;
    crate::nezo_kijelzo::bekot(&proba.app);
    if !proba.kezelo.nyiss_nezot(&proba.app, 0) {
        return Err("a próbakép nem nyílt meg".to_owned());
    }
    proba.varj("a kép megnyitása", |p| {
        p.kezelo.szerkeszto.borrow().eredeti().is_some()
    })?;
    let p = &mut proba;
    let _orzo = crate::gyorsnezo_932::bekot(&p.app, &p.kezelo.allapot, &p.kezelo.modell);
    allit(p, 1.0);
    p.varj("a törlendő kép teljes képe", |p| {
        teljes_szel(p) == 2400 && teljes_keppont(p, 0, 0).is_some_and(|v| v < 60)
    })?;

    std::fs::remove_file(&torolt.ut).map_err(|hiba| hiba.to_string())?;
    let mut mappak = p.kezelo.allapot.borrow().konyvtar_pillanatkep();
    mappak[0].fotok.remove(0);
    p.kezelo.valtozasok_erkeztek(
        &p.app,
        pr_scan::Valtozasok {
            megszunt_kepek: vec![torolt.ut.clone()],
            ..Default::default()
        },
        mappak,
    );
    let vart_ut = lepo_ut.clone();
    p.varj("a sorszámra lépő kép a nézőben", move |p| {
        let allapot = p.kezelo.allapot.borrow();
        allapot.nezett == Some(0) && allapot.fotok.first().is_some_and(|foto| foto.ut == vart_ut)
    })?;
    assert_eq!(nezett_ut(p)?, lepo_ut, "a másik kép áll a sorszámon");
    // valódi kattintás a Tényleges méret gombra: a nagyított kép a lépő képé
    let y = p.app.window().size().height as f32 - 74.0;
    let bal = p.app.get_nezo_nagyitas_x() - 110.0;
    p.kattint(bal + 55.5, y);
    p.varj("a lépő kép teljes képe", |p| {
        teljes_szel(p) == 1200 && teljes_keppont(p, 0, 0).is_some_and(|v| v > 150)
    })?;
    telik(p, 100);
    assert_eq!(teljes_szel(p), 1200, "a méret sem a törölt képé");
    let (x, y) = kozep(p);
    let latott = p.rajzol().get_pixel(x as u32, y as u32).0[0];
    assert!(latott > 150, "a lépő kép tartalma látszik: {latott}");
    Ok(())
}

/// Kívülről átnevezett kép nagyítva szerkesztve is látszik, egy második átnevezés után is (#1070).
#[test]
fn tdd1070_atnevezes_utan_szerkesztve_is_latszik_a_nagyitott_kep() -> Result<(), String> {
    let mut n = nyit("1070-atnevezes", &egyszinu(40), None)?;
    let p = &mut n.proba;
    let _orzo = crate::gyorsnezo_932::bekot(&p.app, &p.kezelo.allapot, &p.kezelo.modell);
    allit(p, 1.0);
    p.varj("a teljes kép", |p| {
        teljes_szel(p) == 2400 && teljes_keppont(p, 0, 0).is_some_and(|v| v < 60)
    })?;
    for (nev, ertek) in [("b.png", 1.0), ("c.png", 0.0)] {
        let regi = nezett_ut(p)?;
        let uj = regi.with_file_name(nev);
        std::fs::rename(&regi, &uj).map_err(|hiba| hiba.to_string())?;
        let mut mappak = p.kezelo.allapot.borrow().konyvtar_pillanatkep();
        for foto in mappak.iter_mut().flat_map(|mappa| &mut mappa.fotok) {
            if foto.ut == regi {
                foto.ut.clone_from(&uj);
            }
        }
        let valtozasok = pr_scan::Valtozasok {
            uj_kepek: vec![uj.clone()],
            megszunt_kepek: vec![regi],
            ..Default::default()
        };
        p.kezelo.valtozasok_erkeztek(&p.app, valtozasok, mappak);
        assert_eq!(nezett_ut(p)?, uj, "a néző az átnevezett képen marad");
        p.app
            .invoke_szerkeszto_esemeny("fill-preview".into(), ertek);
        // a derítés a teljes képen is látszik, tehát a szerkesztés utáni kép készült el
        p.varj("a szerkesztett teljes kép", move |p| {
            teljes_szel(p) == 2400
                && teljes_keppont(p, 0, 0).is_some_and(|v| (v > 80) == (ertek > 0.5))
        })?;
        telik(p, 100);
        assert_eq!(teljes_szel(p), 2400, "{nev}: a nagyított kép kint marad");
    }
    Ok(())
}

/// A kívülről javított fájl új megnyitáskor nagyítva is a friss képet mutatja,
/// a korábbi dekódolási hiba nem tiltja le végleg (#1070).
#[test]
fn tdd1070_kivulrol_javitott_fajl_uj_megnyitaskor_friss_kepet_mutat() -> Result<(), String> {
    let mut n = nyit("1070-ujramegnyitas", &egyszinu(40), None)?;
    let p = &mut n.proba;
    let ut = nezett_ut(p)?;
    let _orzo = crate::gyorsnezo_932::bekot(&p.app, &p.kezelo.allapot, &p.kezelo.modell);
    allit(p, 1.0);
    p.varj("a teljes kép", |p| {
        teljes_keppont(p, 0, 0).is_some_and(|v| v < 60)
    })?;

    std::fs::write(&ut, b"nem kep").map_err(|hiba| hiba.to_string())?;
    let mut mappak = p.kezelo.allapot.borrow().konyvtar_pillanatkep();
    mappak[0].fotok[0].meret = 7;
    mappak[0].fotok[0].mtime_ns = 2;
    p.kezelo.valtozasok_erkeztek(
        &p.app,
        pr_scan::Valtozasok {
            modosult_kepek: vec![ut.clone()],
            ..Default::default()
        },
        mappak,
    );
    p.varj("a régi éles kép lekerül", |p| teljes_szel(p) == 0)?;
    telik(p, 200);
    assert_eq!(teljes_szel(p), 0, "a hibás fájl nem ad éles képet");

    // a fájl kívülről megjavul, változás nem érkezik róla: az új megnyitás a belépési pont
    let _ = foto_iras(&ut, &egyszinu(200), ImageFormat::Png)?;
    if !p.kezelo.nyiss_nezot(&p.app, 0) {
        return Err("az új megnyitás nem sikerült".to_owned());
    }
    telik(p, 100);
    // valódi kattintás a Tényleges méret gombra
    let y = p.app.window().size().height as f32 - 74.0;
    let bal = p.app.get_nezo_nagyitas_x() - 110.0;
    p.kattint(bal + 55.5, y);
    p.varj("a javított fájl teljes képe", |p| {
        teljes_keppont(p, 0, 0).is_some_and(|v| v > 150)
    })?;
    telik(p, 100);
    let (x, y) = kozep(p);
    let latott = p.rajzol().get_pixel(x as u32, y as u32).0[0];
    assert!(latott > 150, "nagyítva is a friss kép látszik: {latott}");
    Ok(())
}

/// 3760: a 270 fokkal forgatott kép 1:1 mérete a fájl valódi mérete felcserélt oldalakkal,
/// a fájl bal felső sarkának jele a kirajzolt kép bal alsó sarkában, valódi méretben.
#[test]
fn a_270_fokkal_forgatott_kep_egy_az_egy_merete_es_sarokjele_3760() -> Result<(), String> {
    let kep = RgbImage::from_fn(300, 500, |x, y| {
        if x < 40 && y < 40 {
            Rgb([0, 255, 0])
        } else {
            Rgb([220, 30, 200])
        }
    });
    let mut n = nyit(
        "1116-forgatott-270",
        &kep,
        Some("[a.png]\nrotate=rotate(3)\n"),
    )?;
    let p = &mut n.proba;
    let _orzo = crate::gyorsnezo_932::bekot(&p.app, &p.kezelo.allapot, &p.kezelo.modell);
    allit(p, 0.5);
    p.varj("a forgatott teljes kép", |p| teljes_szel(p) == 500)?;
    telik(p, 100);

    let rajz = p.rajzol();
    let doboz = |cel: [u8; 3]| {
        let (mut x0, mut y0) = (u32::MAX, u32::MAX);
        let (mut x1, mut y1) = (0_u32, 0_u32);
        for (x, y, keppont) in rajz.enumerate_pixels() {
            if (0..3).all(|i| keppont.0[i].abs_diff(cel[i]) <= 40) {
                x0 = x0.min(x);
                y0 = y0.min(y);
                x1 = x1.max(x);
                y1 = y1.max(y);
            }
        }
        (x0, y0, x1, y1)
    };
    let (kx0, ky0, kx1, ky1) = doboz([220, 30, 200]);
    let (jx0, jy0, jx1, jy1) = doboz([0, 255, 0]);
    assert!(kx0 != u32::MAX && jx0 != u32::MAX, "a kép és a jel látszik");
    // a jel a kép része: a teljes doboz a kettő egyesítése
    let (teljes_x0, teljes_y0) = (kx0.min(jx0), ky0.min(jy0));
    let (teljes_x1, teljes_y1) = (kx1.max(jx1), ky1.max(jy1));
    assert!(
        (teljes_x1 - teljes_x0 + 1).abs_diff(500) <= 1,
        "1:1 szélesség: {}",
        teljes_x1 - teljes_x0 + 1
    );
    assert!(
        (teljes_y1 - teljes_y0 + 1).abs_diff(300) <= 1,
        "1:1 magasság: {}",
        teljes_y1 - teljes_y0 + 1
    );
    assert!(
        (jx1 - jx0 + 1).abs_diff(40) <= 1 && (jy1 - jy0 + 1).abs_diff(40) <= 1,
        "a jel valódi méretű: {}x{}",
        jx1 - jx0 + 1,
        jy1 - jy0 + 1
    );
    assert!(jx0.abs_diff(teljes_x0) <= 1, "a jel a bal szélen");
    assert!(jy1.abs_diff(teljes_y1) <= 1, "a jel az alsó szélen");
    Ok(())
}

/// 3760: a 90 fokkal forgatott kép 1:1 mérete a Tényleges méret gomb valódi
/// kattintásával is a fájl valódi mérete felcserélt oldalakkal, a fájl bal
/// felső sarkának jele a kirajzolt kép jobb felső sarkában, valódi méretben.
#[test]
fn a_90_fokkal_forgatott_kep_tenyleges_merete_es_sarokjele_3760() -> Result<(), String> {
    let kep = RgbImage::from_fn(300, 500, |x, y| {
        if x < 40 && y < 40 {
            Rgb([0, 255, 0])
        } else {
            Rgb([220, 30, 200])
        }
    });
    let mut n = nyit(
        "1116-forgatott-90",
        &kep,
        Some("[a.png]\nrotate=rotate(1)\n"),
    )?;
    let p = &mut n.proba;
    let _orzo = crate::gyorsnezo_932::bekot(&p.app, &p.kezelo.allapot, &p.kezelo.modell);
    let y = p.app.window().size().height as f32 - 74.0;
    let bal = p.app.get_nezo_nagyitas_x() - 110.0;
    p.kattint(bal + 55.5, y);
    p.varj("a forgatott teljes kép", |p| teljes_szel(p) == 500)?;
    telik(p, 100);

    let rajz = p.rajzol();
    let doboz = |cel: [u8; 3]| {
        let (mut x0, mut y0) = (u32::MAX, u32::MAX);
        let (mut x1, mut y1) = (0_u32, 0_u32);
        for (x, y, keppont) in rajz.enumerate_pixels() {
            if (0..3).all(|i| keppont.0[i].abs_diff(cel[i]) <= 40) {
                x0 = x0.min(x);
                y0 = y0.min(y);
                x1 = x1.max(x);
                y1 = y1.max(y);
            }
        }
        (x0, y0, x1, y1)
    };
    let (kx0, ky0, kx1, ky1) = doboz([220, 30, 200]);
    let (jx0, jy0, jx1, jy1) = doboz([0, 255, 0]);
    assert!(kx0 != u32::MAX && jx0 != u32::MAX, "a kép és a jel látszik");
    let (teljes_x0, teljes_y0) = (kx0.min(jx0), ky0.min(jy0));
    let (teljes_x1, teljes_y1) = (kx1.max(jx1), ky1.max(jy1));
    assert!(
        (teljes_x1 - teljes_x0 + 1).abs_diff(500) <= 1,
        "1:1 szélesség: {}",
        teljes_x1 - teljes_x0 + 1
    );
    assert!(
        (teljes_y1 - teljes_y0 + 1).abs_diff(300) <= 1,
        "1:1 magasság: {}",
        teljes_y1 - teljes_y0 + 1
    );
    assert!(
        (jx1 - jx0 + 1).abs_diff(40) <= 1 && (jy1 - jy0 + 1).abs_diff(40) <= 1,
        "a jel valódi méretű: {}x{}",
        jx1 - jx0 + 1,
        jy1 - jy0 + 1
    );
    assert!(jx1.abs_diff(teljes_x1) <= 1, "a jel a jobb szélen");
    assert!(jy0.abs_diff(teljes_y0) <= 1, "a jel a felső szélen");
    Ok(())
}
