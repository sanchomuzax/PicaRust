//! A nagyítás átnézésén talált hibák próbái (#965), valódi egéreseményekkel.

use super::{foto_iras, huz, kulon_slint_szal, nyitott_pasznazott, VagasProba};
use crate::felulet_generalt::{
    EffektAllapot, FinomAllapot, MenuAllapot, NezoNagyitasAllapot, SzovegAllapot,
};
use crate::kepernyokep::racs_tesztek::TesztMappa;
use crate::GyorsNezoAllapot;
use image::{ImageFormat, Rgb, RgbImage};
use slint::platform::{Key, PointerEventButton, WindowEvent};
use slint::{ComponentHandle, LogicalPosition, PhysicalSize, SharedString};
use std::cell::Cell;
use std::rc::Rc;

const KEP_SZEL: f32 = 2400.0;
const KEP_MAG: f32 = 1600.0;

/// Egy megnyitott `a.png`; az első mező a próbamappát tartja életben.
pub(super) struct Nyitott {
    _alap: TesztMappa,
    pub(super) proba: VagasProba,
}

pub(super) fn nyit(nev: &str, kep: &RgbImage, ini: Option<&str>) -> Result<Nyitott, String> {
    let alap = TesztMappa::uj(nev)?;
    let mappa = alap.0.join("album");
    std::fs::create_dir_all(&mappa).map_err(|hiba| hiba.to_string())?;
    let foto = foto_iras(&mappa.join("a.png"), kep, ImageFormat::Png)?;
    if let Some(ini) = ini {
        std::fs::write(mappa.join(".picasa.ini"), ini).map_err(|hiba| hiba.to_string())?;
    }
    let mut proba = VagasProba::uj_merettel(&mappa, &[foto], 1000, 680)?;
    crate::nezo_kijelzo::bekot(&proba.app);
    if !proba.kezelo.nyiss_nezot(&proba.app, 0) {
        return Err("a próbakép nem nyílt meg".to_owned());
    }
    proba.varj("a kép megnyitása", |p| {
        p.kezelo.szerkeszto.borrow().eredeti().is_some()
    })?;
    Ok(Nyitott { _alap: alap, proba })
}

pub(super) fn egyszinu(ertek: u8) -> RgbImage {
    RgbImage::from_pixel(2400, 1600, Rgb([ertek, ertek, ertek]))
}

/// A képterület közepe ablakkoordinátában.
pub(super) fn kozep(p: &VagasProba) -> (f32, f32) {
    (
        294.0 + p.app.get_nezo_kepterulet_szel() / 2.0,
        p.app.global::<MenuAllapot>().get_magassag() + 60.0 + p.app.get_nezo_kepterulet_mag() / 2.0,
    )
}

pub(super) fn allit(p: &mut VagasProba, ertek: f32) {
    p.app.global::<NezoNagyitasAllapot>().set_ertek(ertek);
    frissit(p);
}

/// A késleltetett `changed` kezelők lefuttatása és egy rajzolás.
pub(super) fn frissit(p: &mut VagasProba) {
    for _ in 0..3 {
        slint::platform::update_timers_and_animations();
        p.kezelo.utem(&p.app);
        let _ = p.rajzol();
    }
}

pub(super) fn ertek(p: &VagasProba) -> f32 {
    p.app.global::<NezoNagyitasAllapot>().get_ertek()
}

fn eltolas(p: &VagasProba) -> (f32, f32) {
    let nagyitas = p.app.global::<NezoNagyitasAllapot>();
    (nagyitas.get_pan_x(), nagyitas.get_pan_y())
}

fn gorget(p: &VagasProba, delta: f32, ctrl: bool) {
    let ablak = p.app.window();
    let gomb: SharedString = Key::Control.into();
    if ctrl {
        ablak.dispatch_event(WindowEvent::KeyPressed { text: gomb.clone() });
    }
    let (x, y) = kozep(p);
    ablak.dispatch_event(WindowEvent::PointerScrolled {
        position: LogicalPosition::new(x, y),
        delta_x: 0.0,
        delta_y: delta,
    });
    if ctrl {
        ablak.dispatch_event(WindowEvent::KeyReleased { text: gomb });
    }
}

/// Ctrl-húzás két mozdulattal, ahogy az egér valóban jön.
fn ctrl_huz(p: &mut VagasProba, honnan: (f32, f32), at: (f32, f32), hova: (f32, f32)) {
    let gomb: SharedString = Key::Control.into();
    let pont = |(x, y): (f32, f32)| LogicalPosition::new(x, y);
    p.app
        .window()
        .dispatch_event(WindowEvent::KeyPressed { text: gomb.clone() });
    p.app.window().dispatch_event(WindowEvent::PointerMoved {
        position: pont(honnan),
    });
    p.app.window().dispatch_event(WindowEvent::PointerPressed {
        position: pont(honnan),
        button: PointerEventButton::Left,
    });
    for lepes in [at, hova] {
        p.app.window().dispatch_event(WindowEvent::PointerMoved {
            position: pont(lepes),
        });
        let _ = p.rajzol();
    }
    p.app.window().dispatch_event(WindowEvent::PointerReleased {
        position: pont(hova),
        button: PointerEventButton::Left,
    });
    p.app
        .window()
        .dispatch_event(WindowEvent::KeyReleased { text: gomb });
    let _ = p.rajzol();
}

pub(super) fn eszkozt_nyit(p: &mut VagasProba, esemeny: &str, eszkoz: &str) -> Result<(), String> {
    p.app.invoke_szerkeszto_esemeny(esemeny.into(), 0.0);
    let eszkoz = eszkoz.to_owned();
    p.varj("az eszköz megnyitása", move |p| {
        p.app.get_szerkeszto_allapot().aktiv_eszkoz == eszkoz.as_str()
    })?;
    frissit(p);
    Ok(())
}

/// A teljes felbontású kép első képpontjának vörös értéke, ha már megjött.
fn teljes_kep_erteke(p: &VagasProba) -> Option<u8> {
    let kep = p.app.global::<GyorsNezoAllapot>().get_teljes_kep();
    if kep.size().width != 2400 {
        return None;
    }
    kep.to_rgb8()?.as_slice().first().map(|keppont| keppont.r)
}

fn kozep_erteke(p: &mut VagasProba) -> u8 {
    let (x, y) = kozep(p);
    p.rajzol().get_pixel(x as u32, y as u32).0[0]
}

#[test]
fn tdd965_nagyitva_szerkesztve_az_uj_kep_latszik() -> Result<(), String> {
    let mut n = nyit("965-atnezes-szerkesztes", &egyszinu(40), None)?;
    let p = &mut n.proba;
    let _orzo = crate::gyorsnezo_932::bekot(&p.app, &p.kezelo.allapot, &p.kezelo.modell);
    allit(p, 1.0);
    p.varj("a teljes kép", |p| {
        teljes_kep_erteke(p).is_some_and(|v| v < 60)
    })?;
    // még ki nem írt módosítás: az előnézet lánca a lemezen nincs benne
    p.app.invoke_szerkeszto_esemeny("fill-preview".into(), 1.0);
    p.varj("a ki nem írt derítőfény a teljes képen", |p| {
        teljes_kep_erteke(p).is_some_and(|v| v > 80) && kozep_erteke(p) > 80
    })?;
    p.app.invoke_szerkeszto_esemeny("fill-commit".into(), 1.0);
    p.varj("a véglegesített derítőfény", |p| {
        teljes_kep_erteke(p).is_some_and(|v| v > 80) && kozep_erteke(p) > 80
    })?;
    p.app.invoke_szerkeszto_esemeny("undo".into(), 0.0);
    p.varj("a visszavont kép", |p| {
        teljes_kep_erteke(p).is_some_and(|v| v < 60) && kozep_erteke(p) < 60
    })?;
    assert_eq!(ertek(p), 1.0, "a szerkesztés nem veszi el a nagyítást");
    Ok(())
}

#[test]
fn tdd965_az_egy_az_egy_arany_a_mostani_vagas_meretebol_szamol() -> Result<(), String> {
    let ini = "[a.png]\nfilters=crop64=1,40004000c000c000;\ncrop=rect64(40004000c000c000)\n";
    let mut n = nyit("965-atnezes-vagas-meret", &egyszinu(90), Some(ini))?;
    let p = &mut n.proba;
    let _orzo = crate::gyorsnezo_932::bekot(&p.app, &p.kezelo.allapot, &p.kezelo.modell);
    let meret = |p: &VagasProba| {
        let gyors = p.app.global::<GyorsNezoAllapot>();
        (gyors.get_fajl_szel(), gyors.get_fajl_mag())
    };
    // a felezett vágás mérete teljes kép dekódolása nélkül is megvan
    p.varj("a vágott méret", |p| meret(p) == (1200, 800))?;
    p.app.invoke_szerkeszto_esemeny("undo".into(), 0.0);
    p.varj("a visszavont vágás mérete", |p| meret(p) == (2400, 1600))?;
    Ok(())
}

#[test]
fn tdd965_a_retusalas_ctrl_huzasa_a_kep_hataraig_viszi_az_eltolast() -> Result<(), String> {
    let mut n = nyit("965-atnezes-ctrl", &egyszinu(120), None)?;
    let p = &mut n.proba;
    eszkozt_nyit(p, "retouch", "retouch")?;
    allit(p, 0.5);
    let (x, y) = kozep(p);
    ctrl_huz(p, (x, y), (x + 40.0, y + 20.0), (x + 80.0, y + 40.0));
    let (pan_x, pan_y) = eltolas(p);
    assert!(
        (pan_x - 80.0).abs() < 1.5 && (pan_y - 40.0).abs() < 1.5,
        "a kép a mutatót követi: {pan_x}, {pan_y}"
    );
    for _ in 0..5 {
        ctrl_huz(p, (x - 150.0, y - 100.0), (x, y), (x + 150.0, y + 100.0));
    }
    let max_x = (KEP_SZEL - p.app.get_nezo_kepterulet_szel()) / 2.0;
    let max_y = (KEP_MAG - p.app.get_nezo_kepterulet_mag()) / 2.0;
    let (pan_x, pan_y) = eltolas(p);
    assert!(
        (pan_x - max_x).abs() <= 2.0 && (pan_y - max_y).abs() <= 2.0,
        "a határ a kép széle: {pan_x}/{max_x}, {pan_y}/{max_y}"
    );
    assert!(!p.app.get_szerkeszto_allapot().retouch_cel_van);
    allit(p, 0.0);
    ctrl_huz(p, (x, y), (x + 40.0, y + 20.0), (x + 80.0, y + 40.0));
    assert_eq!(eltolas(p), (0.0, 0.0), "illesztett nézetben nincs eltolás");
    Ok(())
}

#[test]
fn tdd965_a_retusalas_retege_a_rajzolt_keppel_marad() -> Result<(), String> {
    let mut n = nyit("965-atnezes-reteg", &egyszinu(120), None)?;
    let p = &mut n.proba;
    eszkozt_nyit(p, "retouch", "retouch")?;
    allit(p, 0.5);
    // a kép a saját határára vágja: a rétegnek ugyanott kell lennie
    p.app.global::<NezoNagyitasAllapot>().set_pan_x(5000.0);
    frissit(p);
    let (x, y) = kozep(p);
    p.kattint(x, y);
    let allapot = p.app.get_szerkeszto_allapot();
    assert!(allapot.retouch_cel_van, "a kattintás eléri a képet");
    let vart = p.app.get_nezo_kepterulet_szel() / 2.0 / KEP_SZEL;
    assert!(
        (allapot.retouch_cel_x - vart).abs() < 0.01,
        "a cél a látott képponton: {} / {vart}",
        allapot.retouch_cel_x
    );
    Ok(())
}

#[test]
fn tdd965_a_retusalo_ecset_kore_a_nagyitassal_no() -> Result<(), String> {
    let mut n = nyit("965-atnezes-ecset", &egyszinu(120), None)?;
    let p = &mut n.proba;
    eszkozt_nyit(p, "retouch", "retouch")?;
    allit(p, 0.5);
    let (x, y) = kozep(p);
    p.app.window().dispatch_event(WindowEvent::PointerMoved {
        position: LogicalPosition::new(x, y),
    });
    frissit(p);
    let kep = p.rajzol();
    let sugar = (0..60)
        .find(|tav| kep.get_pixel(x as u32 + tav, y as u32).0[0] < 60)
        .ok_or("nincs látható ecsetkör")?;
    // 1:1-ben a negyed ecset sugara 100 * 0,25 = 25 képpont
    assert!((23..=27).contains(&sugar), "az ecsetkör sugara: {sugar}");
    Ok(())
}

#[test]
fn tdd965_a_pipettak_es_a_fokuszpont_a_nagyitott_keppontot_adjak() -> Result<(), String> {
    let (_alap, mut p, regi_kozep, pan_x, pan_y) = nyitott_pasznazott("965-atnezes-pipetta", 680)?;
    frissit(&mut p);
    let valodi = kozep(&p);
    let vart = (
        0.5 + (regi_kozep.0 - valodi.0 - pan_x) / KEP_SZEL,
        0.5 + (regi_kozep.1 - valodi.1 - pan_y) / KEP_MAG,
    );
    let minta: Rc<Cell<Option<(f32, f32)>>> = Rc::default();
    let jel = Rc::clone(&minta);
    p.app
        .global::<FinomAllapot>()
        .on_minta(move |u, v| jel.set(Some((u, v))));
    let param: Rc<Cell<Option<(f32, f32)>>> = Rc::default();
    let jel = Rc::clone(&param);
    p.app
        .global::<EffektAllapot>()
        .on_param_minta(move |_, u, v| jel.set(Some((u, v))));
    let puck: Rc<Cell<Option<(f32, f32)>>> = Rc::default();
    let jel = Rc::clone(&puck);
    p.app
        .global::<EffektAllapot>()
        .on_param_puck(move |u, v| jel.set(Some((u, v))));

    let egyezik = |kapott: Option<(f32, f32)>, mi: &str| {
        let (u, v) = kapott.ok_or_else(|| format!("{mi}: nem jött minta"))?;
        if (u - vart.0).abs() < 0.004 && (v - vart.1).abs() < 0.004 {
            Ok(())
        } else {
            Err(format!("{mi}: ({u}, {v}), várt {vart:?}"))
        }
    };

    p.app.global::<EffektAllapot>().set_ful(1);
    p.app.global::<FinomAllapot>().set_pipetta_aktiv(true);
    frissit(&mut p);
    p.kattint(regi_kozep.0, regi_kozep.1);
    egyezik(minta.get(), "finomhangolás pipetta")?;

    let effekt = p.app.global::<EffektAllapot>();
    effekt.set_param_panel_kulcs("focalzoom".into());
    effekt.set_param_panel_nyitva(true);
    effekt.set_param_pipetta_cel(0);
    frissit(&mut p);
    p.kattint(regi_kozep.0, regi_kozep.1);
    egyezik(param.get(), "paraméter-pipetta")?;

    p.app.global::<EffektAllapot>().set_param_pipetta_cel(-1);
    frissit(&mut p);
    p.kattint(regi_kozep.0, regi_kozep.1);
    egyezik(puck.get(), "fókuszpont")?;
    Ok(())
}

#[test]
fn tdd965_a_csuszka_fogantyuja_a_valos_erteken_all_es_folytonos() -> Result<(), String> {
    let mut n = nyit("965-atnezes-csuszka", &egyszinu(120), None)?;
    let p = &mut n.proba;
    let bal = p.app.get_nezo_nagyitas_x() - 110.0;
    let mag = p.app.window().size().height;
    let sor = mag as f32 - 74.0;
    let helye = |ertek: f32| bal + 110.0 + 8.0 + ertek * 111.0;
    let rajz = |p: &mut VagasProba| {
        frissit(p);
        image::imageops::crop_imm(&p.rajzol(), bal as u32 + 110, mag - 85, 127, 24).to_image()
    };
    allit(p, 0.5);
    let felen = rajz(p);
    allit(p, 0.0);
    let elejen = rajz(p);
    assert!(felen != elejen, "a fogantyú helye látszik a képen");

    p.kattint(helye(0.75), sor);
    p.kattint(bal + 18.5, sor);
    assert_eq!(ertek(p), 0.0);
    assert!(rajz(p) == elejen, "Illesztés után a fogantyú az elején áll");
    p.kattint(bal + 55.5, sor);
    assert!(
        rajz(p) == felen,
        "Tényleges méret után a fogantyú középen áll"
    );

    for (honnan, hova) in [(0.2, 0.33), (0.33, 0.48), (0.4, 0.61)] {
        p.huz(helye(honnan), sor, helye(hova), sor);
        assert!(
            (ertek(p) - hova).abs() < 0.006,
            "a húzás folytonos: {} / {hova}",
            ertek(p)
        );
    }
    Ok(())
}

#[test]
fn tdd965_a_finom_gorgetes_osszegyulik_es_egy_fok_egy_lepes() -> Result<(), String> {
    let mut n = nyit("965-atnezes-gorgo", &egyszinu(120), None)?;
    let p = &mut n.proba;
    for _ in 0..10 {
        gorget(p, 6.0, true);
    }
    assert!(
        (ertek(p) - 0.05).abs() < 1e-4,
        "tíz tizedfok egy lépés: {}",
        ertek(p)
    );
    gorget(p, 60.0, true);
    assert!((ertek(p) - 0.1).abs() < 1e-4, "egy fok 0,05: {}", ertek(p));
    gorget(p, -60.0, true);
    gorget(p, -60.0, true);
    assert_eq!(ertek(p), 0.0, "lefelé is pontosan illesztésig");
    Ok(())
}

#[test]
fn tdd965_iranyitott_effekt_dupla_kattintas_es_video() -> Result<(), String> {
    let mut n = nyit("965-atnezes-visszaallas", &egyszinu(120), None)?;
    let p = &mut n.proba;

    for kulcs in [
        "radblur",
        "radsat",
        "linblur",
        "dir_tint",
        "radtint",
        "dir_sat",
        "dir_brite",
        "dir_sharp",
    ] {
        allit(p, 0.75);
        let effekt = p.app.global::<EffektAllapot>();
        effekt.set_param_panel_kulcs(kulcs.into());
        effekt.set_param_panel_nyitva(true);
        frissit(p);
        assert_eq!(ertek(p), 0.0, "{kulcs} illesztett nézetben nyílik");
        p.app
            .global::<EffektAllapot>()
            .set_param_panel_nyitva(false);
        frissit(p);
    }

    allit(p, 0.75);
    let (x, y) = kozep(p);
    p.dupla_kattint(x, y);
    frissit(p);
    assert!(p.app.get_nezo_nyitva());
    assert_eq!(ertek(p), 0.0, "a dupla kattintás illeszt");

    p.app.set_nezo_aktualis_video(true);
    gorget(p, 60.0, true);
    assert_eq!(ertek(p), 0.0, "videón a Ctrl + görgő nem nagyít");
    p.app.set_nezo_aktualis_video(false);

    allit(p, 0.75);
    eszkozt_nyit(p, "tilt-enter", "tilt")?;
    assert_eq!(ertek(p), 0.0, "a kiegyenesítés illesztett nézetben nyílik");
    Ok(())
}

#[test]
fn tdd965_atmeretezeskor_az_eltolas_ujra_a_hatarra_vagodik() -> Result<(), String> {
    let (_alap, mut p, regi_kozep, _, _) = nyitott_pasznazott("965-atnezes-meret", 680)?;
    let (x, y) = regi_kozep;
    for _ in 0..6 {
        huz(
            p.app.window(),
            (x - 150.0, y - 100.0),
            (x + 150.0, y + 100.0),
        );
    }
    assert_eq!(ertek(&p), 0.5, "két gyors húzás nem dupla kattintás");
    let elotte = eltolas(&p);
    // csak szélesedik: a magassághoz illeszkedő képnél a nagyítás nem változik
    p.ablak.set_size(PhysicalSize::new(1400, 680));
    p.szel = 1400;
    frissit(&mut p);
    let max_x = (KEP_SZEL - p.app.get_nezo_kepterulet_szel()) / 2.0;
    let max_y = (KEP_MAG - p.app.get_nezo_kepterulet_mag()) / 2.0;
    assert!(elotte.0 > max_x + 50.0, "a próba előfeltétele");
    let (pan_x, pan_y) = eltolas(&p);
    assert!(
        pan_x <= max_x + 1.0 && pan_y <= max_y + 1.0,
        "az eltolás az új határon belül: {pan_x}/{max_x}, {pan_y}/{max_y}"
    );
    Ok(())
}

/// Egy kattintás a felirat bal felső sarkánál, az eltolt kép szerint számolva.
fn felirat_eltalalva(eltolva: bool) -> Result<bool, String> {
    use pr_render::lanc::szoveg::{sorosit, SzovegBlokk};
    let mut blokk = SzovegBlokk::uj("ZOOM".to_owned(), 0.4, 0.4);
    blokk.meret = 48.0 / 360.0;
    let ini = format!("[a.png]\ntext={}\ntextactive=1\n", sorosit(&[blokk]));
    let mut n = nyit(
        &format!("965-atnezes-felirat-{eltolva}"),
        &egyszinu(120),
        Some(&ini),
    )?;
    let p = &mut n.proba;
    allit(p, 0.5);
    let (x, y) = kozep(p);
    if eltolva {
        for _ in 0..2 {
            huz(p.app.window(), (x, y), (x - 50.0, y - 35.0));
        }
    }
    eszkozt_nyit(p, "text", "text")?;
    p.varj("a Szöveg eszköz", |p| {
        p.app.global::<SzovegAllapot>().get_van_hely()
    })?;
    // a felirat (960, 640) képpontja (-100, -70) eltolásnál (300..900, 86.5..300) lesz;
    // eltolás nélkül (400..1000, 156.5..370), így (320, 106.5) eltolva eltalálja, egyébként nem.
    p.kattint(
        x - KEP_SZEL / 2.0 - 100.0 + 980.0,
        y - KEP_MAG / 2.0 - 70.0 + 660.0,
    );
    let szoveg = p.app.global::<SzovegAllapot>();
    Ok(szoveg.get_kijelolt() && (szoveg.get_x() - 0.4).abs() < 0.02)
}

#[test]
fn tdd965_a_felirat_csak_az_eltolassal_egyutt_talalhato() -> Result<(), String> {
    // két külön szálon: egy szálon a Slint-platform csak egyszer állítható be
    kulon_slint_szal(|| {
        assert!(felirat_eltalalva(true)?, "az eltolt felirat kijelölhető");
        Ok(())
    })?;
    kulon_slint_szal(|| {
        assert!(
            !felirat_eltalalva(false)?,
            "eltolás nélkül ugyanez a kattintás mellé megy"
        );
        Ok(())
    })
}
