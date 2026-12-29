//! A néző sima görgője lapoz, a PicasaPy `wheelStep` szerint (#964), valódi görgőeseménnyel.
//!
//! Mérés a futó PicasaPy-ban (offscreen, valódi `QWheelEvent`): lefelé a következő, felfelé az
//! előző kép; nyitott eszköznél és nagyítva is lapoz; a fotóterület szürke margója és a
//! képaláírás sávja is lapoz, a szerkesztőpanel és a felső sáv nem.

use super::{foto_iras, VagasProba};
use crate::felulet_generalt::{
    BeallitasokAllapot, MenuAllapot, NezoNagyitasAllapot, SzovegAllapot,
};
use crate::kepernyokep::racs_tesztek::TesztMappa;
use crate::VagasAllapot;
use image::{ImageFormat, Rgb, RgbImage};
use slint::platform::{Key, PointerEventButton, WindowEvent};
use slint::{ComponentHandle, LogicalPosition, SharedString};

/// Egy görgőfogás a Slint `delta-y` egységében.
const FOGAS: f32 = 60.0;

/// Négy képből álló megnyitott album; az első mező a próbamappát tartja életben.
struct Nezo {
    _alap: TesztMappa,
    p: VagasProba,
}

fn nyit(nev: &str) -> Result<Nezo, String> {
    let alap = TesztMappa::uj(nev)?;
    let mappa = alap.0.join("album");
    let mut fotok = Vec::new();
    for (sorszam, voros) in [40u8, 90, 140, 190].into_iter().enumerate() {
        let kep = RgbImage::from_pixel(480, 320, Rgb([voros, 120, 200]));
        let ut = mappa.join(format!("kep-{sorszam}.png"));
        fotok.push(foto_iras(&ut, &kep, ImageFormat::Png)?);
    }
    let mut p = VagasProba::uj_merettel(&mappa, &fotok, 1000, 680)?;
    crate::nezo_kijelzo::bekot(&p.app);
    if !p.kezelo.nyiss_nezot(&p.app, 0) {
        return Err("a próbakép nem nyílt meg".to_owned());
    }
    var_betoltott(&mut p)?;
    Ok(Nezo { _alap: alap, p })
}

fn var_betoltott(p: &mut VagasProba) -> Result<(), String> {
    p.varj("a nézett kép betöltése", |p| {
        let nezett = p.kezelo.allapot.borrow().nezett;
        let szerkeszto = p.kezelo.szerkeszto.borrow();
        szerkeszto.kep_id() == nezett && szerkeszto.eredeti().is_some()
    })?;
    frissit(p);
    Ok(())
}

/// A késleltetett `changed` kezelők lefuttatása és egy rajzolás.
fn frissit(p: &mut VagasProba) {
    for _ in 0..3 {
        slint::platform::update_timers_and_animations();
        p.kezelo.utem(&p.app);
        let _ = p.rajzol();
    }
}

fn nezett(p: &VagasProba) -> Option<usize> {
    p.kezelo.allapot.borrow().nezett
}

fn gorget(p: &mut VagasProba, (x, y): (f32, f32), delta: f32) {
    let hely = LogicalPosition::new(x, y);
    let ablak = p.app.window();
    ablak.dispatch_event(WindowEvent::PointerMoved { position: hely });
    ablak.dispatch_event(WindowEvent::PointerScrolled {
        position: hely,
        delta_x: 0.0,
        delta_y: delta,
    });
    frissit(p);
}

fn menu_mag(p: &VagasProba) -> f32 {
    p.app.global::<MenuAllapot>().get_magassag()
}

fn kep_pont(p: &VagasProba) -> (f32, f32) {
    (
        294.0 + p.app.get_nezo_kepterulet_szel() / 2.0,
        menu_mag(p) + 60.0 + p.app.get_nezo_kepterulet_mag() / 2.0,
    )
}

/// A kép görgetése, és a nézett kép sorszáma utána.
fn kepen(p: &mut VagasProba, delta: f32) -> Option<usize> {
    let pont = kep_pont(p);
    gorget(p, pont, delta);
    nezett(p)
}

#[test]
fn gorgo_le_kovetkezo_fel_elozo_es_a_mappa_vegein_megall() -> Result<(), String> {
    let mut nezo = nyit("964-iranyok")?;
    let p = &mut nezo.p;
    assert_eq!(
        kepen(p, FOGAS),
        Some(0),
        "az elsőn a felfelé görgetés megáll"
    );
    assert_eq!(kepen(p, -FOGAS), Some(1), "lefelé a következő");
    assert_eq!(kepen(p, FOGAS), Some(0), "felfelé az előző");
    for vart in 1..=3 {
        assert_eq!(kepen(p, -FOGAS), Some(vart));
    }
    assert_eq!(kepen(p, -FOGAS), Some(3), "az utolsón megáll");
    assert_eq!(kepen(p, FOGAS), Some(2), "onnan vissza lehet");
    Ok(())
}

#[test]
fn gorgo_negy_kis_lepes_egy_kepet_leptet() -> Result<(), String> {
    let mut nezo = nyit("964-kis-lepes")?;
    let p = &mut nezo.p;
    for _ in 0..3 {
        assert_eq!(kepen(p, -FOGAS / 4.0), Some(0));
    }
    assert_eq!(
        kepen(p, -FOGAS / 4.0),
        Some(1),
        "a negyedik kis lépés léptet"
    );
    Ok(())
}

#[test]
fn gorgo_iranyvaltaskor_es_kepvaltaskor_a_maradek_megmarad() -> Result<(), String> {
    let mut nezo = nyit("964-maradek")?;
    let p = &mut nezo.p;
    // PicasaPy `wheelAccum`: -40, +20, -40 összege -60, tehát egy lépés
    assert_eq!(kepen(p, -40.0), Some(0));
    assert_eq!(kepen(p, 20.0), Some(0));
    assert_eq!(kepen(p, -40.0), Some(1));
    // képváltás (a felső sáv gombjának útja) nem nullázza a maradékot
    assert_eq!(kepen(p, -30.0), Some(1));
    p.app.invoke_nezo_lapozas(1);
    frissit(p);
    assert_eq!(nezett(p), Some(2));
    assert_eq!(kepen(p, -30.0), Some(3), "a korábbi -30 még számít");
    // a néző bezárása sem: a PicasaPy nézője egyszer töltődik be
    assert_eq!(kepen(p, 30.0), Some(3));
    p.app.invoke_vissza();
    frissit(p);
    assert!(p.kezelo.nyiss_nezot(&p.app, 3), "a néző újra megnyílik");
    var_betoltott(p)?;
    assert_eq!(kepen(p, 30.0), Some(2), "a +30 a bezárás után is megvan");
    Ok(())
}

#[test]
fn gorgo_egy_nagy_esemeny_tobb_kepet_leptet_es_a_vegen_megall() -> Result<(), String> {
    let mut nezo = nyit("964-nagy-esemeny")?;
    let p = &mut nezo.p;
    assert_eq!(kepen(p, -2.0 * FOGAS), Some(2), "két fogás egy eseményben");
    assert_eq!(kepen(p, 20.0 * FOGAS), Some(0));
    assert_eq!(kepen(p, -20.0 * FOGAS), Some(3));
    Ok(())
}

#[test]
fn gorgo_a_fotoerulet_margojan_es_a_felirat_savjan_is_lapoz() -> Result<(), String> {
    let mut nezo = nyit("964-margo")?;
    let p = &mut nezo.p;
    let teto = menu_mag(p) + 60.0;
    let (kozep_x, kozep_y) = kep_pont(p);
    let mag = p.app.get_nezo_kepterulet_mag();
    gorget(p, (286.0, kozep_y), -FOGAS);
    assert_eq!(nezett(p), Some(1), "bal szürke margó");
    gorget(p, (994.0, kozep_y), -FOGAS);
    assert_eq!(nezett(p), Some(2), "jobb szürke margó");
    gorget(p, (kozep_x, teto + mag + 15.0), -FOGAS);
    assert_eq!(nezett(p), Some(3), "a képaláírás sávja");
    gorget(p, (kozep_x, teto - 6.0), FOGAS);
    assert_eq!(nezett(p), Some(2), "felső szürke margó");
    Ok(())
}

#[test]
fn gorgo_a_szerkesztopanel_es_a_felso_sav_folott_nem_lapoz() -> Result<(), String> {
    let mut nezo = nyit("964-panel")?;
    let p = &mut nezo.p;
    let teto = menu_mag(p);
    for pont in [
        (140.0, teto + 300.0),
        (140.0, teto + 60.0),
        (640.0, teto + 20.0),
    ] {
        gorget(p, pont, -FOGAS);
        assert_eq!(
            nezett(p),
            Some(0),
            "a ({}, {}) pont nem lapoz",
            pont.0,
            pont.1
        );
    }
    assert_eq!(kepen(p, -FOGAS), Some(1), "a képen viszont lapoz");
    Ok(())
}

#[test]
fn gorgo_nagyitott_kepnel_is_lapoz_a_ctrl_gorgo_nagyit() -> Result<(), String> {
    let mut nezo = nyit("964-nagyitas")?;
    let p = &mut nezo.p;
    p.app.global::<NezoNagyitasAllapot>().set_ertek(0.8);
    frissit(p);
    assert_eq!(kepen(p, -FOGAS), Some(1), "nagyítva is lapoz, nem pásztáz");
    assert_eq!(p.app.global::<NezoNagyitasAllapot>().get_ertek(), 0.0);
    let ctrl: SharedString = Key::Control.into();
    p.app
        .window()
        .dispatch_event(WindowEvent::KeyPressed { text: ctrl.clone() });
    assert_eq!(kepen(p, FOGAS), Some(1), "Ctrl mellett nem lapoz");
    p.app
        .window()
        .dispatch_event(WindowEvent::KeyReleased { text: ctrl });
    let ertek = p.app.global::<NezoNagyitasAllapot>().get_ertek();
    assert!((ertek - 0.05).abs() < 0.001, "Ctrl+görgő nagyít: {ertek}");
    Ok(())
}

/// Nyitott eszköz félbehagyott, még nem alkalmazott szerkesztéssel.
fn eszkoz_felbehagyott_modositassal(
    p: &mut VagasProba,
    esemeny: &str,
    eszkoz: &str,
) -> Result<(), String> {
    p.app.invoke_szerkeszto_esemeny(esemeny.into(), 0.0);
    let vart = eszkoz.to_owned();
    p.varj("az eszköz megnyitása", move |p| {
        p.app.get_szerkeszto_allapot().aktiv_eszkoz == vart.as_str()
    })?;
    frissit(p);
    match eszkoz {
        "crop" => {
            let vagas = p.app.global::<VagasAllapot>();
            vagas.set_sel_bal(0.1);
            vagas.set_sel_felso(0.1);
            vagas.set_sel_szel(0.5);
            vagas.set_sel_mag(0.5);
            vagas.set_sel_van(true);
        }
        "tilt" => p.app.global::<VagasAllapot>().set_tilt_ertek(0.4),
        "retouch" => {
            let (x, y) = kep_pont(p);
            p.kattint(x, y);
            p.varj("a retusálás célpontja", |p| {
                p.app.get_szerkeszto_allapot().retouch_cel_van
            })?;
        }
        _ => {}
    }
    frissit(p);
    Ok(())
}

/// A lapozás utáni állás: kép, eszköz, a félbehagyott kijelölés, döntés és retusálási cél.
type Allas = (Option<usize>, String, bool, f32, bool);

fn allas(p: &VagasProba) -> Allas {
    let allapot = p.app.get_szerkeszto_allapot();
    let vagas = p.app.global::<VagasAllapot>();
    (
        nezett(p),
        allapot.aktiv_eszkoz.to_string(),
        vagas.get_sel_van(),
        vagas.get_tilt_ertek(),
        allapot.retouch_cel_van,
    )
}

/// Félbehagyott módosítással lapoz (a felső sáv gombjával vagy görgővel), külön Slint-szálon:
/// egy szálon csak egy próbaablak nyitható.
fn lapozas_utani_allas(
    esemeny: &'static str,
    eszkoz: &'static str,
    gorgovel: bool,
) -> Result<Allas, String> {
    let szal = std::thread::Builder::new()
        .stack_size(8 * 1024 * 1024)
        .spawn(move || {
            let mod_nev = if gorgovel { "gorgo" } else { "gomb" };
            let mut nezo = nyit(&format!("964-{mod_nev}-{eszkoz}"))?;
            let p = &mut nezo.p;
            eszkoz_felbehagyott_modositassal(p, esemeny, eszkoz)?;
            if gorgovel {
                kepen(p, -FOGAS);
            } else {
                // a „Következő fotó” gomb (`navigacio-x` 410 képpont + 342)
                let teto = menu_mag(p);
                p.kattint(767.0, teto + 22.0);
            }
            var_betoltott(p)?;
            Ok::<_, String>(allas(p))
        })
        .map_err(|hiba| hiba.to_string())?;
    szal.join()
        .map_err(|_| format!("a(z) {eszkoz} próbaszála leállt"))?
}

#[test]
fn gorgo_nyitott_eszkoznel_ugyanazt_teszi_mint_a_felso_sav_gombja() -> Result<(), String> {
    for (esemeny, eszkoz) in [
        ("crop-enter", "crop"),
        ("tilt-enter", "tilt"),
        ("redeye-enter", "redeye"),
        ("retouch", "retouch"),
        ("text", "text"),
    ] {
        let gombbal = lapozas_utani_allas(esemeny, eszkoz, false)?;
        assert_eq!(gombbal.0, Some(1), "{eszkoz}: a gomb lapoz");
        let gorgovel = lapozas_utani_allas(esemeny, eszkoz, true)?;
        assert_eq!(gorgovel, gombbal, "{eszkoz}: a görgő a gombbal egyező");
    }
    Ok(())
}

fn jobb_kattint(p: &mut VagasProba, (x, y): (f32, f32)) {
    let hely = LogicalPosition::new(x, y);
    let ablak = p.app.window();
    ablak.dispatch_event(WindowEvent::PointerMoved { position: hely });
    ablak.dispatch_event(WindowEvent::PointerPressed {
        position: hely,
        button: PointerEventButton::Right,
    });
    ablak.dispatch_event(WindowEvent::PointerReleased {
        position: hely,
        button: PointerEventButton::Right,
    });
    frissit(p);
}

#[test]
fn gorgo_nyitott_menu_es_helyi_menu_alatt_nem_lapoz() -> Result<(), String> {
    let mut nezo = nyit("964-menu")?;
    let p = &mut nezo.p;
    let teto = menu_mag(p);
    p.kattint(20.0, teto / 2.0);
    frissit(p);
    assert!(
        p.app.global::<MenuAllapot>().get_nyitott() >= 0,
        "Fájl menü"
    );
    assert_eq!(kepen(p, -FOGAS), Some(0), "nyitott menü alatt nem lapoz");
    p.app.global::<MenuAllapot>().set_nyitott(-1);
    frissit(p);

    let pont = kep_pont(p);
    jobb_kattint(p, pont);
    assert!(
        p.app.global::<MenuAllapot>().get_nyitott() >= 0,
        "helyi menü"
    );
    gorget(p, (990.0, pont.1), -FOGAS);
    assert_eq!(nezett(p), Some(0), "nyitott helyi menü alatt nem lapoz");
    p.app.global::<MenuAllapot>().set_nyitott(-1);
    frissit(p);
    assert_eq!(
        kepen(p, -FOGAS),
        Some(1),
        "bezárva újra lapoz, pótlás nélkül"
    );
    Ok(())
}

#[test]
fn gorgo_nyitott_parbeszed_alatt_nem_lapoz() -> Result<(), String> {
    let mut nezo = nyit("964-parbeszed")?;
    let p = &mut nezo.p;
    p.app.global::<BeallitasokAllapot>().set_nyitva(true);
    frissit(p);
    assert_eq!(kepen(p, -FOGAS), Some(0), "Beállítások párbeszéd");
    p.app.global::<BeallitasokAllapot>().set_nyitva(false);
    frissit(p);
    assert_eq!(kepen(p, -FOGAS), Some(1), "bezárva újra lapoz");
    Ok(())
}

#[test]
fn gorgo_nyitott_vagas_aranylista_alatt_nem_lapoz() -> Result<(), String> {
    let mut nezo = nyit("964-aranylista")?;
    let p = &mut nezo.p;
    p.app.invoke_szerkeszto_esemeny("crop-enter".into(), 0.0);
    frissit(p);
    p.app.global::<VagasAllapot>().set_lista_nyitva(true);
    frissit(p);
    assert_eq!(kepen(p, -FOGAS), Some(0), "a vágás képarány-listája");
    p.app.global::<VagasAllapot>().set_lista_nyitva(false);
    frissit(p);
    assert_eq!(kepen(p, -FOGAS), Some(1), "bezárva újra lapoz");
    Ok(())
}

#[test]
fn gorgo_nyitott_szinvalaszto_alatt_nem_lapoz() -> Result<(), String> {
    let mut nezo = nyit("964-szinvalaszto")?;
    let p = &mut nezo.p;
    p.app.invoke_szerkeszto_esemeny("text".into(), 0.0);
    frissit(p);
    p.app.global::<SzovegAllapot>().set_szinvalaszto_nyitva(1);
    frissit(p);
    assert_eq!(kepen(p, -FOGAS), Some(0), "a Szöveg színválasztója");
    p.app.global::<SzovegAllapot>().set_szinvalaszto_nyitva(0);
    frissit(p);
    assert_eq!(kepen(p, -FOGAS), Some(1), "bezárva újra lapoz");
    Ok(())
}
