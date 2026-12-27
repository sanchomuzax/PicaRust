//! A gyorsnéző gombjainak és PicasaPy-hű eszköztárának próbái (#932).

use super::racs_tesztek::Proba;
use crate::kepernyokep::racs_tesztek::TesztMappa;
use crate::kepernyokep::{kepek_osszevetese, picasapy_referencia_fajl};
use crate::{DiavetitesAllapot, GyorsNezoAllapot, HelyiMenuAllapot, MenuAllapot};
use image::{Rgb, RgbImage};
use slint::platform::{Key, WindowEvent};
use slint::LogicalPosition;
use slint::{ComponentHandle, Model, PhysicalSize, Rgb8Pixel, SharedPixelBuffer};
use std::cell::RefCell;
use std::io::Write;
use std::path::{Path, PathBuf};
use std::rc::Rc;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::time::{Duration, Instant};

static GYORSNEZO_SORSZAM: AtomicUsize = AtomicUsize::new(0);

pub(super) fn kozep(magassag: u32, alap_x: f32, alap_y: f32, szel: f32, mag: f32) -> (f32, f32) {
    (
        (800.0 - 1024.0) / 2.0 + alap_x + szel / 2.0,
        magassag as f32 - 800.0 + alap_y + mag / 2.0,
    )
}

/// A várakozás a Slint időzítőit is lépteti, ahogy a valódi eseményhurok: a forgatás
/// válasza időzítőn keresztül jut a felületre.
pub(super) fn varj(mit: &str, mut feltetel: impl FnMut() -> bool) -> Result<(), String> {
    let veg = Instant::now() + Duration::from_secs(3);
    while Instant::now() < veg {
        slint::platform::update_timers_and_animations();
        if feltetel() {
            return Ok(());
        }
        std::thread::sleep(Duration::from_millis(10));
    }
    Err(format!("időtúllépés: {mit}"))
}

fn gyorsnezo_indulo(magassag: u32, index: usize) -> Result<(Proba, TesztMappa, PathBuf), String> {
    let mut proba = Proba::uj(magassag)?;
    proba.ablak.set_size(PhysicalSize::new(800, magassag));
    let sorszam = GYORSNEZO_SORSZAM.fetch_add(1, Ordering::Relaxed);
    let alap = TesztMappa::uj(&format!("932-gyorsnezo-{sorszam}"))?;
    let mappa = alap.0.join("kepek");
    std::fs::create_dir_all(&mappa).map_err(|hiba| hiba.to_string())?;
    let minta = picasapy_referencia_fajl("picasapy-nezo-627/minta.jpg")?;
    {
        let mut allapot = proba.kezelo.allapot.borrow_mut();
        for (index, foto) in allapot.fotok.iter_mut().enumerate() {
            foto.ut = mappa.join(format!("{index}.jpg"));
            std::fs::copy(&minta, &foto.ut).map_err(|hiba| hiba.to_string())?;
        }
    }
    proba.kezelo.gyorsinditas.kep = Some(mappa.join(format!("{index}.jpg")));
    proba.app.global::<GyorsNezoAllapot>().set_aktiv(true);
    proba.kezelo.gyorsnezo_utem(&proba.app);
    if proba.kezelo.gyorsinditas.kep.is_some() || !proba.app.get_nezo_nyitva() {
        return Err("a tesztképet nem sikerült megnyitni".into());
    }
    Ok((proba, alap, mappa))
}

pub(super) fn gyorsnezo(
    magassag: u32,
    index: usize,
) -> Result<(Proba, TesztMappa, PathBuf), String> {
    let (mut proba, alap, mappa) = gyorsnezo_indulo(magassag, index)?;
    proba
        .kezelo
        .varj_nagy_kepre(&proba.app, Duration::from_secs(3))?;
    Ok((proba, alap, mappa))
}

fn gombokat_ellenoriz(
    proba: &mut Proba,
    mappa: &Path,
    magassag: u32,
    lejatszas: &RefCell<usize>,
) -> Result<(), String> {
    proba.ablak.set_size(PhysicalSize::new(800, magassag));
    let nagyitas_elotte = proba.app.global::<GyorsNezoAllapot>().get_nagyitas();
    let zoom_plusz = kozep(magassag, 253.0, 744.0, 29.0, 19.0);
    proba.kattint(zoom_plusz.0, zoom_plusz.1, &[]);
    assert!(proba.app.global::<GyorsNezoAllapot>().get_nagyitas() > nagyitas_elotte);
    let zoom_minusz = kozep(magassag, 283.0, 744.0, 28.0, 19.0);
    proba.kattint(zoom_minusz.0, zoom_minusz.1, &[]);
    assert!(
        (proba.app.global::<GyorsNezoAllapot>().get_nagyitas() - nagyitas_elotte).abs() < 0.001
    );
    proba.app.global::<GyorsNezoAllapot>().set_nagyitas(0.25);
    let zoom_egy = kozep(magassag, 312.0, 744.0, 28.0, 19.0);
    proba.kattint(zoom_egy.0, zoom_egy.1, &[]);
    let nagyitas = proba.app.global::<GyorsNezoAllapot>().get_nagyitas();
    assert!(
        (nagyitas - 0.5).abs() < 0.001,
        "1:1 nagyítási érték: mért={nagyitas}, várt=0.5"
    );

    let aktualis = proba
        .kezelo
        .allapot
        .borrow()
        .nezo_horgony()
        .ok_or("nincs nyitott kép")?;
    let elozo = kozep(magassag, 473.0, 739.0, 29.0, 30.0);
    proba.kattint(elozo.0, elozo.1, &[]);
    assert_eq!(
        proba.kezelo.allapot.borrow().nezo_horgony(),
        Some(aktualis - 1)
    );
    let kovetkezo = kozep(magassag, 523.0, 738.0, 28.0, 30.0);
    proba.kattint(kovetkezo.0, kovetkezo.1, &[]);
    assert_eq!(proba.kezelo.allapot.borrow().nezo_horgony(), Some(aktualis));

    let lejatszas_elotte = *lejatszas.borrow();
    let jatszas = kozep(magassag, 494.0, 733.0, 39.0, 35.0);
    proba.kattint(jatszas.0, jatszas.1, &[]);
    assert_eq!(*lejatszas.borrow(), lejatszas_elotte + 1);

    let feltoltes_elott = proba.app.global::<GyorsNezoAllapot>().get_nagyitas();
    let feltoltes = kozep(magassag, 555.0, 744.0, 76.0, 19.0);
    proba.kattint(feltoltes.0, feltoltes.1, &[]);
    assert_eq!(
        feltoltes_elott,
        proba.app.global::<GyorsNezoAllapot>().get_nagyitas()
    );
    // fiók nélkül a feltöltés gombja letiltott: se párbeszéd, se menü
    assert!(proba.app.get_nezo_nyitva());
    assert_eq!(proba.app.global::<MenuAllapot>().get_nyitott(), -1);

    let ini = mappa.join(".picasa.ini");
    let jobb = kozep(magassag, 668.0, 744.0, 28.0, 19.0);
    proba.kattint(jobb.0, jobb.1, &[]);
    varj("a jobbra forgatás mentése", || {
        std::fs::read_to_string(&ini).is_ok_and(|szoveg| szoveg.contains("rotate=rotate(1)"))
    })?;
    varj("a jobbra forgatás megjelenése", || {
        proba.kezelo.utem(&proba.app);
        proba.app.get_nezo_forgatas() == 1
    })?;
    let bal = kozep(magassag, 639.0, 744.0, 28.0, 19.0);
    proba.kattint(bal.0, bal.1, &[]);
    varj("a forgatások mentése", || {
        std::fs::read_to_string(&ini).is_ok_and(|szoveg| szoveg.contains("rotate=rotate(0)"))
    })?;
    varj("a balra forgatás megjelenése", || {
        proba.kezelo.utem(&proba.app);
        proba.app.get_nezo_forgatas() == 0
    })?;

    let csillag = kozep(magassag, 702.0, 744.0, 28.0, 19.0);
    proba.kattint(csillag.0, csillag.1, &[]);
    assert!(proba.app.global::<GyorsNezoAllapot>().get_csillagos());
    varj("a csillag mentése", || {
        std::fs::read_to_string(&ini).is_ok_and(|szoveg| szoveg.contains("star=yes"))
    })?;
    proba.kattint(csillag.0, csillag.1, &[]);
    varj("a csillag levétele", || {
        std::fs::read_to_string(&ini).is_ok_and(|szoveg| !szoveg.contains("star=yes"))
    })?;

    let tobb = kozep(magassag, 737.0, 743.0, 34.0, 21.0);
    proba.kattint(tobb.0, tobb.1, &[]);
    assert_ne!(proba.app.global::<MenuAllapot>().get_nyitott(), -1);
    assert!(
        proba
            .app
            .global::<MenuAllapot>()
            .get_panelek()
            .iter()
            .any(|panel| panel
                .tetelek
                .iter()
                .any(|tetel| tetel.azonosito == "viewerMenuBackToLibrary")),
        "a További lehetőségek a néző menüjét nyitja"
    );
    let helyi = proba.app.global::<HelyiMenuAllapot>();
    assert!((helyi.get_x() - (proba.ablak.size().width as f32 / 2.0 + 225.0)).abs() < 0.1);
    assert!((helyi.get_y() - (magassag as f32 - 36.0)).abs() < 0.1);
    proba.kattint(20.0, 20.0, &[]);
    assert_eq!(proba.app.global::<MenuAllapot>().get_nyitott(), -1);

    Ok(())
}

fn rajzol(proba: &mut Proba) -> RgbImage {
    let meret = proba.ablak.size();
    let szel = meret.width as usize;
    let mut puffer = vec![Rgb8Pixel::default(); szel * meret.height as usize];
    proba.ablak.request_redraw();
    proba.ablak.draw_if_needed(|rajzolo| {
        rajzolo.render(&mut puffer, szel);
    });
    RgbImage::from_fn(meret.width, meret.height, |x, y| {
        let pixel = puffer[y as usize * szel + x as usize];
        Rgb([pixel.r, pixel.g, pixel.b])
    })
}

fn kepteruleti_elteres(egyik: &RgbImage, masik: &RgbImage, kepterulet: (u32, u32)) -> usize {
    let (szel, mag) = kepterulet;
    (14..14 + mag.min(700))
        .flat_map(|y| (14..14 + szel).map(move |x| (x, y)))
        .filter(|(x, y)| egyik.get_pixel(*x, *y) != masik.get_pixel(*x, *y))
        .count()
}

fn gyorsnezo_csikos() -> Result<(Proba, TesztMappa), String> {
    let mut proba = Proba::uj(800)?;
    proba.ablak.set_size(PhysicalSize::new(800, 800));
    let alap = TesztMappa::uj("932-gyorsnezo-egy-az-egy")?;
    let mappa = alap.0.join("kepek");
    std::fs::create_dir_all(&mappa).map_err(|hiba| hiba.to_string())?;
    let minta = mappa.join("csikos.png");
    let kep = RgbImage::from_fn(1200, 600, |x, _| {
        if x / 100 % 2 == 0 {
            Rgb([235, 35, 40])
        } else {
            Rgb([35, 45, 235])
        }
    });
    kep.save(&minta).map_err(|hiba| hiba.to_string())?;
    {
        let mut allapot = proba.kezelo.allapot.borrow_mut();
        for (index, foto) in allapot.fotok.iter_mut().enumerate() {
            foto.ut = mappa.join(format!("{index}.png"));
            std::fs::copy(&minta, &foto.ut).map_err(|hiba| hiba.to_string())?;
        }
    }
    proba.kezelo.gyorsinditas.kep = Some(mappa.join("0.png"));
    proba.app.global::<GyorsNezoAllapot>().set_aktiv(true);
    proba.kezelo.gyorsnezo_utem(&proba.app);
    proba
        .kezelo
        .varj_nagy_kepre(&proba.app, Duration::from_secs(3))?;
    Ok((proba, alap))
}

fn szinvaltasok(kep: &RgbImage, y: u32) -> usize {
    let eloszo = |x: u32| {
        let pont = kep.get_pixel(x, y).0;
        pont[0] > pont[2]
    };
    (15..785).filter(|x| eloszo(*x) != eloszo(*x - 1)).count()
}

#[test]
fn a_gyorsnezo_nagyitasa_a_kirajzolt_kepet_valtoztatja() -> Result<(), String> {
    let (mut proba, _alap, _mappa) = gyorsnezo(800, 0)?;
    let zoom = kozep(800, 253.0, 744.0, 29.0, 19.0);
    let kepterulet = (
        proba.app.get_nezo_kepterulet_szel().ceil() as u32,
        proba.app.get_nezo_kepterulet_mag().ceil() as u32,
    );

    let illesztett = rajzol(&mut proba);
    proba.kattint(zoom.0, zoom.1, &[]);
    proba
        .app
        .window()
        .dispatch_event(WindowEvent::PointerExited);
    let nagyitott = rajzol(&mut proba);
    assert!(
        kepteruleti_elteres(&illesztett, &nagyitott, kepterulet) > 100,
        "a nagyítás után a kirajzolt kép nem változott"
    );

    proba.app.global::<GyorsNezoAllapot>().set_nagyitas(0.25);
    let egy = kozep(800, 312.0, 744.0, 28.0, 19.0);
    proba.kattint(egy.0, egy.1, &[]);
    proba
        .app
        .window()
        .dispatch_event(WindowEvent::PointerExited);
    let egy_az_egy = rajzol(&mut proba);
    assert!(
        kepteruleti_elteres(&illesztett, &egy_az_egy, kepterulet) > 100,
        "az 1:1 kattintás után a kirajzolt kép nem változott"
    );
    Ok(())
}

#[test]
fn az_egy_az_egyhez_a_fajl_valodi_meretet_hasznalja() -> Result<(), String> {
    let (mut proba, _alap) = gyorsnezo_csikos()?;
    crate::nezo_kijelzo::bekot(&proba.app);
    let illesztett = rajzol(&mut proba);
    let illesztett_valtasok = szinvaltasok(&illesztett, 400);
    let egy = kozep(800, 312.0, 744.0, 28.0, 19.0);
    proba.kattint(egy.0, egy.1, &[]);
    proba
        .app
        .window()
        .dispatch_event(WindowEvent::PointerExited);
    let egy_az_egy = rajzol(&mut proba);
    let egy_valtasok = szinvaltasok(&egy_az_egy, 400);
    assert!(
        egy_valtasok < illesztett_valtasok,
        "az 1:1 nézet nem a 1200x600-as fájl méretében rajzol: illesztett={illesztett_valtasok}, 1:1={egy_valtasok}"
    );
    Ok(())
}

#[test]
fn a_gyorsnezo_szerkesztes_utan_nem_marad_teljes_kepernyon() -> Result<(), String> {
    let (mut proba, _alap, _mappa) = gyorsnezo(795, 0)?;
    for (szamlalo, magassag) in [795, 800, 805].into_iter().enumerate() {
        if szamlalo > 0 {
            assert!(proba.kezelo.nyiss_nezot(&proba.app, 0));
            proba.app.global::<GyorsNezoAllapot>().set_aktiv(true);
        }
        proba.ablak.set_size(PhysicalSize::new(800, magassag));
        proba.app.window().set_fullscreen(true);
        assert!(proba.app.window().is_fullscreen());
        let szerkesztes = kozep(magassag, 351.0, 744.0, 119.0, 19.0);
        proba.kattint(szerkesztes.0, szerkesztes.1, &[]);
        assert!(!proba.app.window().is_fullscreen());
    }
    Ok(())
}

#[test]
fn a_gyorsnezo_escape_utan_nem_marad_teljes_kepernyon() -> Result<(), String> {
    let (proba, _alap, _mappa) = gyorsnezo(800, 0)?;
    proba.app.window().set_fullscreen(true);
    assert!(proba.app.window().is_fullscreen());
    proba.app.window().dispatch_event(WindowEvent::KeyPressed {
        text: Key::Escape.into(),
    });
    assert!(!proba.app.window().is_fullscreen());
    Ok(())
}

#[test]
fn a_gyorsnezo_ket_gyors_forgatasa_a_mentett_allasbol_indul() -> Result<(), String> {
    let (mut proba, _alap, mappa) = gyorsnezo_indulo(800, 2)?;
    let ini = mappa.join(".picasa.ini");
    std::fs::write(&ini, "[2.jpg]\nrotate=rotate(2)\n").map_err(|hiba| hiba.to_string())?;
    proba.app.set_nezo_forgatas(0);
    assert!(proba.kezelo.nyiss_nezot(&proba.app, 2));
    let _orzo =
        crate::gyorsnezo_932::bekot(&proba.app, &proba.kezelo.allapot, &proba.kezelo.modell);
    proba.app.global::<GyorsNezoAllapot>().invoke_forgatas(1);
    proba.app.global::<GyorsNezoAllapot>().invoke_forgatas(1);
    varj("a két gyors forgatás mentése és megjelenése", || {
        proba.kezelo.utem(&proba.app);
        std::fs::read_to_string(&ini).is_ok_and(|szoveg| szoveg.contains("rotate=rotate(0)"))
            && proba.app.get_nezo_forgatas() == 0
    })?;
    let szoveg = std::fs::read_to_string(&ini).map_err(|hiba| hiba.to_string())?;
    assert!(szoveg.contains("backuphash="), "{szoveg}");
    Ok(())
}

#[test]
fn a_gyorsnezo_mentesorzoje_kilepeskor_bevarja_a_csillagot_es_forgatast() -> Result<(), String> {
    let (proba, _alap, mappa) = gyorsnezo(800, 2)?;
    let orzo = crate::gyorsnezo_932::bekot(&proba.app, &proba.kezelo.allapot, &proba.kezelo.modell);
    proba
        .app
        .global::<GyorsNezoAllapot>()
        .invoke_csillag_kattintas();
    proba.app.global::<GyorsNezoAllapot>().invoke_forgatas(1);
    drop(orzo);
    let ini =
        std::fs::read_to_string(mappa.join(".picasa.ini")).map_err(|hiba| hiba.to_string())?;
    assert!(ini.contains("star=yes"), "{ini}");
    assert!(ini.contains("rotate=rotate(1)"), "{ini}");
    assert!(ini.contains("backuphash="), "{ini}");
    Ok(())
}

#[test]
fn a_gyorsnezo_videohoz_nem_ir_forgatast() -> Result<(), String> {
    let (proba, _alap, mappa) = gyorsnezo(800, 2)?;
    let video = mappa.join("klip.mp4");
    std::fs::write(&video, b"tesztvideo").map_err(|hiba| hiba.to_string())?;
    proba.kezelo.allapot.borrow_mut().fotok[2]
        .ut
        .clone_from(&video);
    let orzo = crate::gyorsnezo_932::bekot(&proba.app, &proba.kezelo.allapot, &proba.kezelo.modell);
    proba.app.global::<GyorsNezoAllapot>().invoke_forgatas(1);
    drop(orzo);
    let ini = std::fs::read_to_string(mappa.join(".picasa.ini")).unwrap_or_default();
    assert!(!ini.contains("rotate="), "{ini}");
    assert!(!ini.contains("backuphash="), "{ini}");
    Ok(())
}

#[test]
fn a_gyorsnezo_nagyitas_gombja_ismetli_a_tartott_kattintast() -> Result<(), String> {
    let (proba, _alap, _mappa) = gyorsnezo(795, 0)?;
    for magassag in [795, 800, 805] {
        proba.ablak.set_size(PhysicalSize::new(800, magassag));
        proba.app.global::<GyorsNezoAllapot>().set_nagyitas(0.0);
        let hely = kozep(magassag, 253.0, 744.0, 29.0, 19.0);
        proba
            .app
            .window()
            .dispatch_event(WindowEvent::PointerMoved {
                position: LogicalPosition::new(hely.0, hely.1),
            });
        proba
            .app
            .window()
            .dispatch_event(WindowEvent::PointerPressed {
                position: LogicalPosition::new(hely.0, hely.1),
                button: slint::platform::PointerEventButton::Left,
            });
        let ujra = varj("a nyomva tartott nagyítás ismétlődik", || {
            proba.app.global::<GyorsNezoAllapot>().get_nagyitas() > 0.1
        });
        proba
            .app
            .window()
            .dispatch_event(WindowEvent::PointerReleased {
                position: LogicalPosition::new(hely.0, hely.1),
                button: slint::platform::PointerEventButton::Left,
            });
        ujra?;
    }
    Ok(())
}

/// Egy téglalap a 800x800-as ablakban: bal, felső, szélesség, magasság.
type Doboz = (u32, u32, u32, u32);

/// Egy gomb a PicasaPy mért helyén, és a rajta látható jel (ikon vagy betű) doboza.
struct Gomb {
    nev: &'static str,
    hely: Doboz,
    jel: Doboz,
}

const GOMBOK: [Gomb; 12] = [
    Gomb {
        nev: "nagyitas-plusz",
        hely: (141, 744, 29, 19),
        jel: (151, 749, 9, 9),
    },
    Gomb {
        nev: "nagyitas-minusz",
        hely: (171, 744, 28, 19),
        jel: (181, 752, 8, 3),
    },
    Gomb {
        nev: "egy-az-egyhez",
        hely: (200, 744, 28, 19),
        jel: (206, 748, 15, 11),
    },
    Gomb {
        nev: "szerkesztes",
        hely: (239, 744, 119, 19),
        jel: (245, 747, 19, 13),
    },
    Gomb {
        nev: "elozo",
        hely: (361, 739, 29, 30),
        jel: (365, 739, 21, 30),
    },
    Gomb {
        nev: "lejatszas",
        hely: (382, 733, 39, 35),
        jel: (396, 746, 11, 11),
    },
    Gomb {
        nev: "kovetkezo",
        hely: (411, 738, 28, 30),
        jel: (415, 737, 20, 32),
    },
    Gomb {
        nev: "feltoltes",
        hely: (443, 744, 76, 19),
        jel: (472, 745, 16, 14),
    },
    Gomb {
        nev: "forgatas-balra",
        hely: (527, 744, 28, 19),
        jel: (533, 747, 16, 15),
    },
    Gomb {
        nev: "forgatas-jobbra",
        hely: (556, 744, 28, 19),
        jel: (562, 747, 16, 15),
    },
    Gomb {
        nev: "csillag",
        hely: (590, 744, 28, 19),
        jel: (596, 745, 16, 16),
    },
    Gomb {
        nev: "tovabbi",
        hely: (625, 743, 34, 21),
        jel: (629, 746, 26, 15),
    },
];

/// Csak a Szerkesztés gomb felirata maszkolható: a program neve eltér.
const FELIRAT_MASZK: Doboz = (272, 746, 78, 15);

/// A jel tintamennyisége ennyiszer térhet el a PicasaPy-étől (a hiányzó vagy idegen ikon bukik).
const TINTA_ARANY: std::ops::RangeInclusive<f64> = 0.75..=1.25;

fn benne((bal, felso, szel, mag): Doboz, x: u32, y: u32) -> bool {
    x >= bal && x < bal + szel && y >= felso && y < felso + mag
}

/// A gomb kivágása a maszkolt felirattal.
fn kivagas(kep: &RgbImage, doboz: Doboz) -> RgbImage {
    RgbImage::from_fn(doboz.2, doboz.3, |x, y| {
        let (x, y) = (doboz.0 + x, doboz.1 + y);
        if benne(FELIRAT_MASZK, x, y) {
            Rgb([255, 0, 255])
        } else {
            *kep.get_pixel(x, y)
        }
    })
}

/// A háttértől való eltérés összege a jel dobozában; a háttér soronként a doboz bal széle.
fn kivagas_teljes(kep: &RgbImage, doboz: Doboz) -> RgbImage {
    RgbImage::from_fn(doboz.2, doboz.3, |x, y| {
        *kep.get_pixel(doboz.0 + x, doboz.1 + y)
    })
}

fn tinta(kep: &RgbImage, (bal, felso, szel, mag): Doboz) -> u64 {
    (felso..felso + mag)
        .flat_map(|y| (bal..bal + szel).map(move |x| (x, y)))
        .map(|(x, y)| {
            let hatter = kep.get_pixel(bal - 1, y).0;
            let pont = kep.get_pixel(x, y).0;
            let elteres = (0..3).map(|i| pont[i].abs_diff(hatter[i])).max();
            u64::from(elteres.unwrap_or(0))
        })
        .sum()
}

/// A gomb a mérce szerint: legfeljebb 5% eltérő képpont, és a jele ugyanannyi "tintát" hord.
fn gomb_hibaja(sajat: &RgbImage, py: &RgbImage, gomb: &Gomb) -> Result<Option<String>, String> {
    let elteres = kepek_osszevetese(&kivagas(sajat, gomb.hely), &kivagas(py, gomb.hely), 64)?;
    let arany = tinta(sajat, gomb.jel) as f64 / tinta(py, gomb.jel).max(1) as f64;
    Ok(
        (elteres.eltero_arany() > 0.05 || !TINTA_ARANY.contains(&arany)).then(|| {
            format!(
                "{}: eltérő képpont {:.1}%, a jel tintája a PicasaPy-énak {arany:.2}-szerese",
                gomb.nev,
                elteres.eltero_arany() * 100.0
            )
        }),
    )
}

/// Az ellenpróba képe: a gomb jele a háttér színével átfestve.
fn jel_nelkul(kep: &RgbImage, (bal, felso, szel, mag): Doboz) -> RgbImage {
    let mut masolat = kep.clone();
    for y in felso..felso + mag {
        let hatter = *kep.get_pixel(bal - 1, y);
        for x in bal..bal + szel {
            masolat.put_pixel(x, y, hatter);
        }
    }
    masolat
}

fn ir(sor: String) -> Result<(), String> {
    std::io::stdout()
        .write_all(sor.as_bytes())
        .map_err(|hiba| hiba.to_string())
}

fn jelentsd_a_gombot(sajat: &RgbImage, py: &RgbImage, gomb: &Gomb) -> Result<(), String> {
    let (bal, felso, szel, mag) = gomb.hely;
    let elteres = kepek_osszevetese(&kivagas(sajat, gomb.hely), &kivagas(py, gomb.hely), 64)?;
    let maszkolt = (felso..felso + mag)
        .flat_map(|y| (bal..bal + szel).map(move |x| (x, y)))
        .filter(|(x, y)| benne(FELIRAT_MASZK, *x, *y))
        .count();
    let maszk = (maszkolt > 0).then(|| format!(" maszkolt_pixel={maszkolt}"));
    ir(format!(
        "FELULETHUSEG: gyorsnezo-{} terulet={bal},{felso},{szel}x{mag} kuszob=64 eltero={}/{}{}\n",
        gomb.nev,
        elteres.eltero_pixel,
        elteres.osszes_pixel - maszkolt,
        maszk.unwrap_or_default()
    ))
}

#[test]
fn a_gyorsnezo_minden_gombja_kattinthato_es_a_muveleteket_inditja() -> Result<(), String> {
    let (mut proba, _alap, mappa) = gyorsnezo(795, 2)?;
    let _gyorsnezo =
        crate::gyorsnezo_932::bekot(&proba.app, &proba.kezelo.allapot, &proba.kezelo.modell);
    crate::menusor_felulet::bekot(&proba.app);
    let lejatszas = Rc::new(RefCell::new(0));
    let jelzo = Rc::clone(&lejatszas);
    proba
        .app
        .global::<DiavetitesAllapot>()
        .on_indits(move || *jelzo.borrow_mut() += 1);
    for magassag in [795, 800, 805] {
        gombokat_ellenoriz(&mut proba, &mappa, magassag, &lejatszas)?;
    }
    let szerkesztes = kozep(805, 351.0, 744.0, 119.0, 19.0);
    proba.kattint(szerkesztes.0, szerkesztes.1, &[]);
    assert!(!proba.app.global::<GyorsNezoAllapot>().get_aktiv());
    assert!(!proba.app.get_nezo_nyitva());
    assert!(proba.kezelo.nyiss_nezot(&proba.app, 2));
    proba.app.global::<GyorsNezoAllapot>().set_aktiv(true);
    proba.ablak.dispatch_event(WindowEvent::KeyPressed {
        text: Key::Escape.into(),
    });
    assert!(!proba.app.global::<GyorsNezoAllapot>().get_aktiv());
    assert!(!proba.app.get_nezo_nyitva());
    Ok(())
}

#[test]
fn a_gyorsnezo_eszkosavja_a_picasapy_kepehez_illeszkedik() -> Result<(), String> {
    let (mut proba, _alap, _mappa) = gyorsnezo(800, 0)?;
    let _gyorsnezo =
        crate::gyorsnezo_932::bekot(&proba.app, &proba.kezelo.allapot, &proba.kezelo.modell);
    crate::menusor_felulet::bekot(&proba.app);
    let foto = picasapy_referencia_fajl("picasapy-nezo-627/minta.jpg")?;
    let kep = image::open(foto)
        .map_err(|hiba| hiba.to_string())?
        .into_rgb8();
    let (szel, mag) = kep.dimensions();
    proba.app.set_nezo_kep(slint::Image::from_rgb8(
        SharedPixelBuffer::<Rgb8Pixel>::clone_from_slice(kep.as_raw(), szel, mag),
    ));

    let teljes = rajzol(&mut proba);
    let referencia = picasapy_referencia_fajl("picasapy-gyorsnezo-932/gyorsnezo.png")?;
    let py = image::open(referencia)
        .map_err(|hiba| hiba.to_string())?
        .into_rgb8();

    let kepterulet = (
        proba.app.get_nezo_kepterulet_szel().round() as u32,
        proba.app.get_nezo_kepterulet_mag().round() as u32,
    );
    let festett = crate::nezo_kijelzo::illesztett((szel, mag), kepterulet);
    let ablakmeret = proba.ablak.size();
    let kep_doboz = (
        (ablakmeret.width - kepterulet.0) / 2,
        14 + (kepterulet.1 - festett.1) / 2,
        festett.0,
        festett.1,
    );
    let sajat_kep = kivagas_teljes(&teljes, kep_doboz);
    let picasapy_kep = kivagas_teljes(&py, kep_doboz);
    let kep_elteres = kepek_osszevetese(&sajat_kep, &picasapy_kep, 64)?;
    ir(format!(
        "FELULETHUSEG: gyorsnezo-kep terulet={},{},{}x{} kuszob=64 eltero={}/{}\n",
        kep_doboz.0,
        kep_doboz.1,
        kep_doboz.2,
        kep_doboz.3,
        kep_elteres.eltero_pixel,
        kep_elteres.osszes_pixel
    ))?;
    assert!(
        kep_elteres.eltero_arany() <= 0.05,
        "a gyorsnéző képe {:.1}%-ban tér el a PicasaPy-tól",
        kep_elteres.eltero_arany() * 100.0
    );

    let mut hibak = Vec::new();
    for gomb in &GOMBOK {
        jelentsd_a_gombot(&teljes, &py, gomb)?;
        hibak.extend(gomb_hibaja(&teljes, &py, gomb)?);
    }
    assert!(hibak.is_empty(), "eltérő gombok:\n{}", hibak.join("\n"));

    // ellenpróba: ha bármelyik gombról elvész a jel, a mérés észreveszi
    for gomb in &GOMBOK {
        assert!(
            gomb_hibaja(&jel_nelkul(&teljes, gomb.jel), &py, gomb)?.is_some(),
            "{}: a jel nélküli kép is átment a mérésen",
            gomb.nev
        );
    }
    Ok(())
}

#[test]
fn a_gyorsnezo_alatt_nincs_kepalairas_sav_es_kapcsoloja() -> Result<(), String> {
    let (mut proba, _alap, _mappa) = gyorsnezo(800, 0)?;
    let teljes = rajzol(&mut proba);
    let idegen = teljes
        .enumerate_pixels()
        .filter(|(_, y, pixel)| *y >= 775 && **pixel != Rgb([128, 128, 128]))
        .count();
    assert_eq!(idegen, 0, "a gyorsnéző alján idegen képpontok vannak");
    Ok(())
}

/// Az időzítőket és a változáskezelőket pörgeti. Rajzolni nem kell hozzá: az optimalizálatlan
/// teljes képrajzolás a 600 ms-os időzítő elől elvenné az időt.
fn futtasd(idotartam: Duration) {
    let veg = Instant::now() + idotartam;
    while Instant::now() < veg {
        slint::platform::update_timers_and_animations();
        std::thread::sleep(Duration::from_millis(20));
    }
    slint::platform::update_timers_and_animations();
}

fn sugo(proba: &Proba) -> String {
    proba
        .app
        .global::<GyorsNezoAllapot>()
        .get_sugo()
        .to_string()
}

fn mutass_fole(proba: &mut Proba, gomb: &Gomb) {
    let (bal, felso, szel, mag) = gomb.hely;
    let hely = LogicalPosition::new((bal + szel / 2) as f32, (felso + mag / 2) as f32);
    proba
        .app
        .window()
        .dispatch_event(WindowEvent::PointerMoved { position: hely });
}

fn sugo_kepponto_db(proba: &mut Proba) -> usize {
    rajzol(proba)
        .pixels()
        .filter(|pixel| **pixel == Rgb([244, 241, 229]))
        .count()
}

#[test]
fn a_gyorsnezo_gombjai_a_picasapy_magyar_sugojat_mutatjak() -> Result<(), String> {
    // a második kép: az Előző és a Következő is él
    let (mut proba, _alap, _mappa) = gyorsnezo(800, 1)?;
    let vart = [
        "Nagyítás",
        "Kicsinyítés",
        "Nagyítás 1:1 méretre",
        "PicaRust indítása",
        "Előző fotó",
        "Állítson össze és nézzen diavetítést ezekből a fotókból",
        "Következő fotó",
        // a letiltott Gyors feltöltés gombnak a PicasaPy-ban sincs súgója
        "",
        "Forgatás balra",
        "Forgatás jobbra",
        "Csillag",
        "Kattintson ide a további opciókért",
    ];
    // a fotóban is lehet a súgó krémszínével egyező képpont
    let alap_db = sugo_kepponto_db(&mut proba);
    for (gomb, szoveg) in GOMBOK.iter().zip(vart) {
        mutass_fole(&mut proba, gomb);
        assert_eq!(
            sugo(&proba),
            "",
            "{}: a súgó késleltetés nélkül jött",
            gomb.nev
        );
        futtasd(Duration::from_millis(800));
        assert_eq!(sugo(&proba), szoveg, "{}", gomb.nev);
        let latszik = sugo_kepponto_db(&mut proba) > alap_db;
        assert_eq!(latszik, !szoveg.is_empty(), "{}", gomb.nev);
        proba
            .app
            .window()
            .dispatch_event(WindowEvent::PointerExited);
        futtasd(Duration::from_millis(60));
        assert_eq!(sugo(&proba), "", "{}: a súgó nem tűnt el", gomb.nev);
    }
    Ok(())
}
