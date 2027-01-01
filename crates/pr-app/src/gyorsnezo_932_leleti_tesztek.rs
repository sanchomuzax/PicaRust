//! A gyorsnéző tartott gombjának, 1:1 rajzának, mozgatásának és görgőjének próbái (#932).
//! Mind a kirajzolt képpontot vagy a lépések számát nézi, nem belső jelzőt.

use super::gyorsnezo_932_felulet_tesztek::{gyorsnezo, kozep};
use super::racs_tesztek::Proba;
use crate::gyorsnezo_932::Orzo;
use crate::kepernyokep::racs_tesztek::TesztMappa;
use crate::nezo_kijelzo::tesztek::kirajzol;
use crate::ures_allapot::tesztek::ProbaOra;
use crate::GyorsNezoAllapot;
use image::{Rgb, RgbImage};
use slint::platform::{Key, PointerEventButton, WindowEvent};
use slint::{ComponentHandle, LogicalPosition, PhysicalSize};
use std::time::{Duration, Instant};

fn mozgat(proba: &Proba, (x, y): (f32, f32)) {
    proba.ablak.dispatch_event(WindowEvent::PointerMoved {
        position: LogicalPosition::new(x, y),
    });
}

fn lenyom(proba: &Proba, (x, y): (f32, f32)) {
    mozgat(proba, (x, y));
    proba.ablak.dispatch_event(WindowEvent::PointerPressed {
        position: LogicalPosition::new(x, y),
        button: PointerEventButton::Left,
    });
}

fn felenged(proba: &Proba, (x, y): (f32, f32)) {
    proba.ablak.dispatch_event(WindowEvent::PointerReleased {
        position: LogicalPosition::new(x, y),
        button: PointerEventButton::Left,
    });
}

/// A bal gombot `tartas_ms` ideig lenyomva tartja; a próbaóra tíz ezredmásodperces lépésekben halad. A felengedés
/// után még 400 ms telik el: addig sem jöhet újabb lépés.
fn tartott_kattintas(proba: &mut Proba, hely: (f32, f32), tartas_ms: u64) {
    let ora = ProbaOra::megallit();
    lenyom(proba, hely);
    for _ in 0..tartas_ms / 10 {
        ora.tovabb(Duration::from_millis(10));
    }
    felenged(proba, hely);
    for _ in 0..40 {
        ora.tovabb(Duration::from_millis(10));
    }
    proba.kezelo.utem(&proba.app);
}

fn nagyitas(proba: &Proba) -> f32 {
    proba.app.global::<GyorsNezoAllapot>().get_nagyitas()
}

#[test]
fn a_rovid_nyomas_egyet_lep_a_tartas_a_picasapy_uteme_szerint_ismetel() -> Result<(), String> {
    let (mut proba, _alap, _mappa) = gyorsnezo(800, 1)?;
    let plusz = kozep(800, 253.0, 744.0, 29.0, 19.0);
    let minusz = kozep(800, 283.0, 744.0, 28.0, 19.0);
    let elozo = kozep(800, 473.0, 739.0, 29.0, 30.0);
    let kovetkezo = kozep(800, 523.0, 738.0, 28.0, 30.0);
    let horgony = |proba: &Proba| proba.kezelo.allapot.borrow().nezo_horgony();

    for ido in [130, 250] {
        proba.app.global::<GyorsNezoAllapot>().set_nagyitas(0.0);
        tartott_kattintas(&mut proba, plusz, ido);
        let lett = nagyitas(&proba);
        assert!((lett - 0.05).abs() < 0.001, "{ido} ms, plusz: {lett}");

        proba.app.global::<GyorsNezoAllapot>().set_nagyitas(0.5);
        tartott_kattintas(&mut proba, minusz, ido);
        let lett = nagyitas(&proba);
        assert!((lett - 0.45).abs() < 0.001, "{ido} ms, mínusz: {lett}");

        assert_eq!(horgony(&proba), Some(1));
        tartott_kattintas(&mut proba, kovetkezo, ido);
        assert_eq!(horgony(&proba), Some(2), "{ido} ms, Következő");
        tartott_kattintas(&mut proba, elozo, ido);
        assert_eq!(horgony(&proba), Some(1), "{ido} ms, Előző");
    }

    // 750 ms: 400, 500, 600 és 700 ms-nál lép, a felengedés már nem
    proba.app.global::<GyorsNezoAllapot>().set_nagyitas(0.0);
    tartott_kattintas(&mut proba, plusz, 750);
    let lett = nagyitas(&proba);
    assert!((lett - 0.2).abs() < 0.001, "750 ms, plusz: {lett}");
    tartott_kattintas(&mut proba, kovetkezo, 750);
    assert_eq!(horgony(&proba), Some(5), "750 ms, Következő");
    Ok(())
}

/// Gyorsnéző, amelyben mind a hat tétel a megadott kép másolata, a program bekötéseivel.
fn gyorsnezo_kepen(
    nev: &str,
    kep: &RgbImage,
    ini: &str,
) -> Result<(Proba, TesztMappa, Orzo), String> {
    let mut proba = Proba::uj(800)?;
    proba.ablak.set_size(PhysicalSize::new(800, 800));
    let alap = TesztMappa::uj(nev)?;
    let mappa = alap.0.join("kepek");
    std::fs::create_dir_all(&mappa).map_err(|hiba| hiba.to_string())?;
    let minta = mappa.join("minta.png");
    kep.save(&minta).map_err(|hiba| hiba.to_string())?;
    {
        let mut allapot = proba.kezelo.allapot.borrow_mut();
        for (index, foto) in allapot.fotok.iter_mut().enumerate() {
            foto.ut = mappa.join(format!("{index}.png"));
            std::fs::copy(&minta, &foto.ut).map_err(|hiba| hiba.to_string())?;
        }
    }
    if !ini.is_empty() {
        std::fs::write(mappa.join(".picasa.ini"), ini).map_err(|hiba| hiba.to_string())?;
    }
    crate::nezo_kijelzo::bekot(&proba.app);
    let orzo = crate::gyorsnezo_932::bekot(&proba.app, &proba.kezelo.allapot, &proba.kezelo.modell);
    proba.kezelo.gyorsinditas.kep = Some(mappa.join("0.png"));
    proba.app.global::<GyorsNezoAllapot>().set_aktiv(true);
    proba.kezelo.gyorsnezo_utem(&proba.app);
    proba
        .kezelo
        .varj_nagy_kepre(&proba.app, Duration::from_secs(30))?;
    Ok((proba, alap, orzo))
}

/// A program ütemeit és az időzítőket pörgetve vár, amíg a kirajzolt kép megfelel.
fn varj_rajzra(
    proba: &mut Proba,
    mit: &str,
    megfelel: impl Fn(&RgbImage) -> Result<(), String>,
) -> Result<(), String> {
    let veg = Instant::now() + Duration::from_secs(30);
    loop {
        slint::platform::update_timers_and_animations();
        proba.kezelo.utem(&proba.app);
        let Err(hiba) = megfelel(&kirajzol(&proba.ablak)) else {
            return Ok(());
        };
        if Instant::now() > veg {
            return Err(format!("{mit}: {hiba}"));
        }
        std::thread::sleep(Duration::from_millis(20));
    }
}

/// Az 1:1 gomb, utána az egér elvitele, hogy a buboréksúgó ne takarjon.
fn egy_az_egyben(proba: &mut Proba) {
    let egy = kozep(800, 312.0, 744.0, 28.0, 19.0);
    proba.kattint(egy.0, egy.1, &[]);
    proba.ablak.dispatch_event(WindowEvent::PointerExited);
}

/// Egy képpontos csíkokból a szomszédos képpontok éles különbsége csak 1:1-ben marad meg.
fn elesen_valtakozik(pontok: &[u8]) -> Result<(), String> {
    let elesek = pontok
        .windows(2)
        .filter(|par| par[0].abs_diff(par[1]) > 200)
        .count();
    let kell = (pontok.len() - 1) * 98 / 100;
    if elesek >= kell {
        Ok(())
    } else {
        Err(format!(
            "éles váltás {elesek} a {} szomszédos párból",
            pontok.len() - 1
        ))
    }
}

#[test]
fn az_egy_az_egy_a_teljes_felbontasu_kepbol_rajzol() -> Result<(), String> {
    let csikok = RgbImage::from_fn(4000, 600, |x, _| Rgb([if x % 2 == 0 { 0 } else { 255 }; 3]));
    let (mut proba, _alap, _orzo) = gyorsnezo_kepen("932-egy-az-egy", &csikok, "")?;
    egy_az_egyben(&mut proba);
    varj_rajzra(&mut proba, "vízszintes 1:1", |rajz| {
        let sor: Vec<u8> = (20..780).map(|x| rajz.get_pixel(x, 358).0[0]).collect();
        elesen_valtakozik(&sor)
    })
}

#[test]
fn az_egy_az_egy_az_elforgatott_kepet_mutatja() -> Result<(), String> {
    let csikok = RgbImage::from_fn(4000, 600, |x, _| Rgb([if x % 2 == 0 { 0 } else { 255 }; 3]));
    let (mut proba, _alap, _orzo) = gyorsnezo_kepen(
        "932-egy-az-egy-forgatva",
        &csikok,
        "[0.png]\nrotate=rotate(1)\n",
    )?;
    egy_az_egyben(&mut proba);
    varj_rajzra(&mut proba, "elforgatott 1:1", |rajz| {
        let oszlop: Vec<u8> = (20..690).map(|y| rajz.get_pixel(400, y).0[0]).collect();
        elesen_valtakozik(&oszlop)
    })
}

/// Vágott képnél az 1:1 mércéje a vágott méret, akkor is, ha az ablak átméretezése utáni
/// újradekódolás közben visszaírja a fájl teljes méretét.
#[test]
fn a_vagott_kep_egy_az_egyje_az_ujradekodolas_utan_is_kepponthu() -> Result<(), String> {
    let csikok = RgbImage::from_fn(4000, 600, |x, _| Rgb([if x % 2 == 0 { 0 } else { 255 }; 3]));
    let (mut proba, _alap, _orzo) = gyorsnezo_kepen(
        "932-egy-az-egy-vagott",
        &csikok,
        // a bal fele marad
        "[0.png]\nfilters=crop64=1,000000008000ffff;\ncrop=rect64(000000008000ffff)\n",
    )?;
    egy_az_egyben(&mut proba);
    let elesen = |rajz: &RgbImage| {
        let sor: Vec<u8> = (20..780).map(|x| rajz.get_pixel(x, 358).0[0]).collect();
        elesen_valtakozik(&sor)
    };
    varj_rajzra(&mut proba, "vágott 1:1", elesen)?;
    proba.app.global::<GyorsNezoAllapot>().set_fajl_szel(4000);
    varj_rajzra(&mut proba, "vágott 1:1 az újradekódolás után", elesen)
}

/// A képpont a forrásbeli helyét hordozza (8192x2048 képpontig).
fn helykodolt(szel: u32, mag: u32) -> RgbImage {
    RgbImage::from_fn(szel, mag, |x, y| {
        Rgb([
            (x % 256) as u8,
            (y % 256) as u8,
            ((x / 256) * 8 + y / 256) as u8,
        ])
    })
}

/// A képernyő adott pontján a forráskép `vart` helyének kell látszania.
fn forras_itt(rajz: &RgbImage, (x, y): (u32, u32), vart: (i64, i64)) -> Result<(), String> {
    let [r, g, b] = rajz.get_pixel(x, y).0.map(i64::from);
    let lett = (r + 256 * (b / 8), g + 256 * (b % 8));
    if (lett.0 - vart.0).abs() <= 1 && (lett.1 - vart.1).abs() <= 1 {
        Ok(())
    } else {
        Err(format!(
            "a ({x}, {y}) pontban {lett:?} látszik, a várt {vart:?}"
        ))
    }
}

fn huz(proba: &Proba, honnan: (f32, f32), hova: (f32, f32)) {
    lenyom(proba, honnan);
    mozgat(proba, hova);
    felenged(proba, hova);
    proba.ablak.dispatch_event(WindowEvent::PointerExited);
}

#[test]
fn a_nagyitott_kep_huzassal_mozog_a_szelen_megall_es_kepcserekor_kozepre_all() -> Result<(), String>
{
    let minta = helykodolt(3000, 2000);
    let (mut proba, _alap, _orzo) = gyorsnezo_kepen("932-huzas", &minta, "")?;
    egy_az_egyben(&mut proba);
    varj_rajzra(&mut proba, "középre igazított 1:1", |rajz| {
        forras_itt(rajz, (400, 358), (1500, 1000))
    })?;

    huz(&proba, (400.0, 358.0), (450.0, 388.0));
    varj_rajzra(&mut proba, "a húzás viszi a képet", |rajz| {
        forras_itt(rajz, (400, 358), (1450, 970))
    })?;

    // a bal felső sarokig: tovább a kép széle nem jön be a területre
    huz(&proba, (100.0, 100.0), (4000.0, 4000.0));
    varj_rajzra(&mut proba, "a bal felső szélen megáll", |rajz| {
        forras_itt(rajz, (16, 16), (2, 2))
    })?;
    huz(&proba, (400.0, 358.0), (-4000.0, -4000.0));
    varj_rajzra(&mut proba, "a jobb alsó szélen megáll", |rajz| {
        forras_itt(rajz, (783, 699), (2997, 1997))
    })?;

    let kovetkezo = kozep(800, 523.0, 738.0, 28.0, 30.0);
    proba.kattint(kovetkezo.0, kovetkezo.1, &[]);
    proba
        .kezelo
        .varj_nagy_kepre(&proba.app, Duration::from_secs(30))?;
    // a valódi eseményhurok a két kattintás között lefuttatja a változáskezelőket
    slint::platform::update_timers_and_animations();
    egy_az_egyben(&mut proba);
    varj_rajzra(&mut proba, "a következő kép középről indul", |rajz| {
        forras_itt(rajz, (400, 358), (1500, 1000))
    })
}

/// A rajzoló a 4096 képpontnál nagyobb forráseltolást némán eldobja: a túlsó szél is látsszon.
#[test]
fn a_hatezer_keppontos_kep_tulso_szele_is_kirajzolodik() -> Result<(), String> {
    let minta = helykodolt(6000, 600);
    let (mut proba, _alap, _orzo) = gyorsnezo_kepen("932-tulso-szel", &minta, "")?;
    egy_az_egyben(&mut proba);
    varj_rajzra(&mut proba, "középre igazított 1:1", |rajz| {
        forras_itt(rajz, (400, 358), (3000, 300))
    })?;
    huz(&proba, (400.0, 358.0), (-6000.0, 358.0));
    varj_rajzra(&mut proba, "a jobb szél", |rajz| {
        forras_itt(rajz, (783, 358), (5997, 300))
    })
}

fn gorget(proba: &mut Proba, delta_y: f32) {
    let position = LogicalPosition::new(400.0, 300.0);
    mozgat(proba, (400.0, 300.0));
    proba.ablak.dispatch_event(WindowEvent::PointerScrolled {
        position,
        delta_x: 0.0,
        delta_y,
    });
    proba.kezelo.utem(&proba.app);
}

#[test]
fn a_gorgo_lapoz_ctrl_lenyomasaval_nagyit() -> Result<(), String> {
    let (mut proba, _alap, _mappa) = gyorsnezo(800, 1)?;
    let horgony = |proba: &Proba| proba.kezelo.allapot.borrow().nezo_horgony();
    // egy kerékfogás a Slintben 60 képpont; lefelé a következő kép
    gorget(&mut proba, -60.0);
    assert_eq!(horgony(&proba), Some(2), "lefelé görgetve a következő kép");
    gorget(&mut proba, 60.0);
    assert_eq!(horgony(&proba), Some(1), "felfelé görgetve az előző kép");
    gorget(&mut proba, -30.0);
    assert_eq!(horgony(&proba), Some(1), "fél fogás még nem lapoz");
    gorget(&mut proba, -30.0);
    assert_eq!(horgony(&proba), Some(2), "két fél fogás egy lapozás");

    proba.app.global::<GyorsNezoAllapot>().set_nagyitas(0.0);
    proba.ablak.dispatch_event(WindowEvent::KeyPressed {
        text: Key::Control.into(),
    });
    for (delta, vart) in [(60.0, 0.05), (60.0, 0.1), (-60.0, 0.05)] {
        gorget(&mut proba, delta);
        let lett = nagyitas(&proba);
        assert!(
            (lett - vart).abs() < 0.001,
            "Ctrl+görgő: {lett}, várt {vart}"
        );
    }
    proba.ablak.dispatch_event(WindowEvent::KeyReleased {
        text: Key::Control.into(),
    });
    assert_eq!(horgony(&proba), Some(2), "Ctrl lenyomásával nem lapoz");
    Ok(())
}

#[test]
fn a_nagy_gorgomozdulat_a_picasapy_szerint_tobb_keppel_lapoz() -> Result<(), String> {
    let (mut proba, _alap, _mappa) = gyorsnezo(800, 1)?;
    gorget(&mut proba, -150.0);
    assert_eq!(
        proba.kezelo.allapot.borrow().nezo_horgony(),
        Some(3),
        "a 2,5 fogásnyi mozdulat két képet lép, a fél fogást megtartja"
    );
    gorget(&mut proba, -30.0);
    assert_eq!(proba.kezelo.allapot.borrow().nezo_horgony(), Some(4));
    Ok(())
}
