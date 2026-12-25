//! A néző kirajzolt képének próbái (#627): a teszt a kirajzolt ablakot nézi.

use image::{Rgb, RgbImage};
use pr_thumbs::belyegkep::Pixelek;
use slint::platform::software_renderer::MinimalSoftwareWindow;
use slint::platform::WindowEvent;
use slint::{Image, PhysicalSize, Rgb8Pixel};

use super::{bekot, elkeszit, fizikai_doboz, illesztett};
use crate::racsmodell::kep_slintbe;
use crate::ures_allapot::tesztek::probaablak;
use crate::AppWindow;

/// A néző háttere világos témán (#608); a próbaképeken ez a szín nem fordul elő.
const SZURKE: Rgb<u8> = Rgb([128, 128, 128]);

#[test]
fn a_fizikai_doboz_a_logikai_meret_es_a_meretarany_szorzata_lefele_kerekitve() {
    assert_eq!(fizikai_doboz(692.0, 456.0, 1.0), (692, 456));
    assert_eq!(fizikai_doboz(692.0, 456.0, 1.25), (865, 570));
    assert_eq!(fizikai_doboz(692.0, 456.0, 2.0), (1384, 912));
    assert_eq!(fizikai_doboz(100.5, 10.0, 1.5), (150, 15));
    assert_eq!(fizikai_doboz(692.0, 456.0, f32::NAN), (692, 456));
    assert_eq!(fizikai_doboz(-5.0, 456.0, 1.0), (1, 456));
    assert_eq!(fizikai_doboz(0.4, 0.4, 1.0), (1, 1));
    // 1001 képpontos ablak 1,5-ös aránynál: a logikai szélesség tört, a
    // visszaszorzott érték 538,99997 körül van, a képterület mégis 539 képpont
    let logikai = 1001.0_f32 / 1.5 - 308.0;
    assert_eq!(fizikai_doboz(logikai, 10.0, 1.5).0, 539);
}

#[test]
fn az_illesztett_meret_kicsinyit_es_nagyit_is_aranyosan() {
    assert_eq!(illesztett((2560, 1700), (692, 456)), (687, 456));
    assert_eq!(illesztett((300, 200), (692, 456)), (684, 456));
    assert_eq!(illesztett((1700, 2560), (692, 456)), (303, 456));
    assert_eq!(illesztett((4000, 10), (692, 456)), (692, 2));
    assert_eq!(illesztett((10, 10), (0, 0)), (1, 1));
}

#[test]
fn a_kicsinyites_simit_es_nem_a_legkozelebbi_kepponttal_mintavetelez() {
    // 1 képpontos sakktábla felére kicsinyítve: simítva középszürke lesz,
    // legközelebbi képponttal tiszta fekete vagy fehér maradna.
    let tabla = RgbImage::from_fn(400, 400, |x, y| {
        if (x + y) % 2 == 0 {
            Rgb([0, 0, 0])
        } else {
            Rgb([255, 255, 255])
        }
    });
    let kesz = elkeszit(&tabla, (200, 200));
    assert_eq!(kesz.dimensions(), (200, 200));
    for p in kesz.pixels() {
        assert!((100..=156).contains(&p.0[0]), "nem simított képpont: {p:?}");
    }
}

#[test]
fn a_nagyitas_is_simit_es_nem_ismetli_a_kepponokat() {
    // 2x2-es sakktábla négyszeres nagyításban: simítva köztes értékek is vannak
    let forras = RgbImage::from_fn(2, 2, |x, y| {
        let v = if (x + y) % 2 == 0 { 0 } else { 255 };
        Rgb([v, v, v])
    });
    let kesz = elkeszit(&forras, (8, 8));
    assert_eq!(kesz.dimensions(), (8, 8));
    let koztes = kesz
        .pixels()
        .filter(|p| (40..=215).contains(&p.0[0]))
        .count();
    assert!(koztes >= 16, "csak {koztes} köztes képpont: nem simít");
}

/// Finom, minden irányban változó minta: recés kicsinyítésnél moaré lesz belőle.
pub(crate) fn finom_minta(szel: u32, mag: u32) -> RgbImage {
    RgbImage::from_fn(szel, mag, |x, y| {
        let (fx, fy) = (f64::from(x), f64::from(y));
        let r = 127.5 + 127.5 * ((fx * fx + fy * fy) / 900.0).sin();
        let b = 127.5 + 127.5 * (fx / 3.0 + fy / 7.0).cos();
        Rgb([r as u8, 30, b as u8])
    })
}

pub(crate) fn kirajzol(ablak: &MinimalSoftwareWindow) -> RgbImage {
    let meret = ablak.size();
    let (szel, mag) = (meret.width as usize, meret.height as usize);
    let mut puffer = vec![Rgb8Pixel::default(); szel * mag];
    ablak.request_redraw();
    ablak.draw_if_needed(|rajzolo| {
        rajzolo.render(&mut puffer, szel);
    });
    RgbImage::from_fn(meret.width, meret.height, |x, y| {
        let p = puffer[(y as usize) * szel + (x as usize)];
        Rgb([p.r, p.g, p.b])
    })
}

/// Kontroll: a bekötés nélküli állapot, a kép nyersen kerül a rajzolóhoz.
pub(super) fn simitas_nelkul(app: &AppWindow, kep: &RgbImage) {
    app.on_nezo_kijelzo_keszit(|_, _, _, _, _, _| Image::default());
    kitesz(app, kep);
}

fn kitesz(app: &AppWindow, kep: &RgbImage) {
    app.set_nezo_kep(kep_slintbe(&Pixelek::from(kep.clone())));
}

fn kijelzo_meret(app: &AppWindow) -> (u32, u32) {
    let meret = app.get_nezo_kijelzo().size();
    (meret.width, meret.height)
}

/// A képterületen a háttértől eltérő képpontok befoglaló téglalapja.
fn festett_resz(kep: &RgbImage, terulet: (u32, u32, u32, u32)) -> Option<RgbImage> {
    let (tx, ty, tszel, tmag) = terulet;
    let mut doboz: Option<(u32, u32, u32, u32)> = None;
    for y in ty..ty + tmag {
        for x in tx..tx + tszel {
            if *kep.get_pixel(x, y) != SZURKE {
                doboz = Some(doboz.map_or((x, y, x, y), |(x0, y0, x1, y1)| {
                    (x0.min(x), y0.min(y), x1.max(x), y1.max(y))
                }));
            }
        }
    }
    let (x0, y0, x1, y1) = doboz?;
    Some(image::imageops::crop_imm(kep, x0, y0, x1 - x0 + 1, y1 - y0 + 1).to_image())
}

pub(crate) fn elteres_arany(kapott: &RgbImage, vart: &RgbImage) -> f64 {
    if kapott.dimensions() != vart.dimensions() {
        return 1.0;
    }
    let elter = kapott
        .pixels()
        .zip(vart.pixels())
        .filter(|(a, b)| a != b)
        .count();
    elter as f64 / f64::from(vart.width() * vart.height())
}

fn proba_meretaranyokkal() -> Result<(), String> {
    let (ablak, app) = probaablak()?;
    app.set_nezo_nyitva(true);
    let forrasok = [finom_minta(2560, 1700), finom_minta(300, 200)];
    // a logikai ablak mindhárom aránynál 1000x680
    for (arany, szel, mag) in [
        (1.0_f32, 1000_u32, 680_u32),
        (1.25, 1250, 850),
        (2.0, 2000, 1360),
    ] {
        bekot(&app);
        kitesz(&app, &forrasok[1]);
        ablak.dispatch_event(WindowEvent::ScaleFactorChanged {
            scale_factor: arany,
        });
        ablak.set_size(PhysicalSize::new(szel, mag));
        // a képterület: jobbra a 280-as panel és 14 képpont margó, fent a 29-es
        // menüsor, a 46-os felső sáv és 14 képpont, alul 30 + 105 képpont (#608)
        assert_eq!(app.get_nezo_kepterulet_szel(), 692.0);
        assert_eq!(app.get_nezo_kepterulet_mag(), 456.0);
        let doboz = fizikai_doboz(692.0, 456.0, arany);
        let fizikai = |hossz: f32| (hossz * arany).round() as u32;
        let terulet = (fizikai(294.0), fizikai(89.0), doboz.0, doboz.1);
        for forras in &forrasok {
            bekot(&app);
            kitesz(&app, forras);
            let vart = elkeszit(forras, doboz);
            let festett = festett_resz(&kirajzol(&ablak), terulet).ok_or("nincs festett kép")?;
            let elteres = elteres_arany(&festett, &vart);
            assert!(
                elteres == 0.0,
                "{arany}-es arány, {:?} forrás: a kirajzolt kép {:?}, várt {:?}, eltérő képpont {:.2}%",
                forras.dimensions(),
                festett.dimensions(),
                vart.dimensions(),
                elteres * 100.0
            );
            // kontroll: a kész kép nélkül a rajzoló maga méretez, és az eredmény eltér
            simitas_nelkul(&app, forras);
            let nyers = festett_resz(&kirajzol(&ablak), terulet).ok_or("nincs festett kép")?;
            assert!(
                elteres_arany(&nyers, &vart) > 0.2,
                "{arany}-es arány: a kontroll nem különbözik, a próba nem mér"
            );
        }
    }
    Ok(())
}

#[test]
fn a_nezo_kepe_a_kepterulet_fizikai_mereteben_kepponthuen_rajzolodik() -> Result<(), String> {
    std::thread::spawn(proba_meretaranyokkal)
        .join()
        .map_err(|_| "a próbaszál összeomlott".to_owned())?
}

fn proba_atmeretezes() -> Result<(), String> {
    let (ablak, app) = probaablak()?;
    bekot(&app);
    app.set_nezo_nyitva(true);
    let kep = finom_minta(300, 200);
    kitesz(&app, &kep);
    ablak.set_size(PhysicalSize::new(1000, 680));
    assert_eq!(kijelzo_meret(&app), illesztett((300, 200), (692, 456)));
    // a kép cseréje nélkül, csak az ablakmérettől
    ablak.set_size(PhysicalSize::new(1200, 800));
    assert_eq!(app.get_nezo_kepterulet_szel(), 892.0);
    assert_eq!(app.get_nezo_kepterulet_mag(), 576.0);
    assert_eq!(kijelzo_meret(&app), illesztett((300, 200), (892, 576)));
    // és csak a méretaránytól, változatlan logikai méretnél
    ablak.dispatch_event(WindowEvent::ScaleFactorChanged { scale_factor: 1.25 });
    ablak.set_size(PhysicalSize::new(1500, 1000));
    assert_eq!(app.get_nezo_kepterulet_szel(), 892.0);
    assert_eq!(kijelzo_meret(&app), illesztett((300, 200), (1115, 720)));
    Ok(())
}

#[test]
fn ablakmeret_es_meretarany_valtasakor_ujra_elkeszul_a_kep() -> Result<(), String> {
    std::thread::spawn(proba_atmeretezes)
        .join()
        .map_err(|_| "a próbaszál összeomlott".to_owned())?
}

/// A képterületen az első rajzoláskor képpontra a várt kép áll.
fn latszik(ablak: &MinimalSoftwareWindow, vart: &RgbImage) -> bool {
    festett_resz(&kirajzol(ablak), (294, 89, 692, 456))
        .is_some_and(|festett| elteres_arany(&festett, vart) == 0.0)
}

/// Időzítők és eseménykör futtatása nélkül: már az első rajzolás a friss képet adja.
fn proba_elso_kepkocka() -> Result<(), String> {
    let (ablak, app) = probaablak()?;
    bekot(&app);
    app.set_nezo_nyitva(true);
    ablak.set_size(PhysicalSize::new(1000, 680));
    let doboz = fizikai_doboz(692.0, 456.0, 1.0);
    let elso = finom_minta(1600, 1000);
    let szerkesztett = RgbImage::from_fn(1600, 1000, |x, y| {
        let p = elso.get_pixel(x, y).0;
        Rgb([255 - p[0], p[1], p[2]])
    });
    let vagott = image::imageops::crop_imm(&elso, 100, 100, 700, 900).to_image();
    // nyitás, szerkesztés ugyanakkora képpel, visszavonás, vágás
    for (nev, kep) in [
        ("nyitás", &elso),
        ("szerkesztés", &szerkesztett),
        ("visszavonás", &elso),
        ("vágás", &vagott),
    ] {
        kitesz(&app, kep);
        assert!(
            latszik(&ablak, &elkeszit(kep, doboz)),
            "{nev}: az első képkockán nem a friss, simított kép látszik"
        );
    }
    // bezárt képnél a kirajzolt kép is eltűnik
    app.set_nezo_kep(Image::default());
    assert_eq!(kijelzo_meret(&app), (0, 0), "az előző fotó látszik");
    Ok(())
}

#[test]
fn szerkeszteskor_es_vagaskor_mar_az_elso_kepkocka_a_friss_simitott_kep() -> Result<(), String> {
    std::thread::spawn(proba_elso_kepkocka)
        .join()
        .map_err(|_| "a próbaszál összeomlott".to_owned())?
}
