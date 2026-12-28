//! A képaláírás-sáv (#610) valódi megnyitási úton: rács, dupla kattintás, képnéző. A viselkedés
//! és a képek a PicasaPy futásából valók (referencia/picasapy-kepalairas).

use std::collections::HashMap;
use std::io::Write;
use std::path::{Path, PathBuf};
use std::time::{Duration, SystemTime};

use image::{ImageFormat, Rgb, RgbImage};
use slint::platform::{Key, WindowEvent};
use slint::{ComponentHandle, SharedString};

use super::{foto_iras, szines_minta, VagasProba};
use crate::beallitas_tar::{BeallitasIro, TaroltMappalistaAdat, KULCS_KEPALAIRAS_SAV};
use crate::kepernyokep::racs_tesztek::TesztMappa;
use crate::kepernyokep::{kepek_osszevetese, keszit, picasapy_referencia_fajl, KepernyokepCel};
use crate::mappalista_nezet::{RendszerMappak, TaroltErtek, KULCS_FA_NEZET, KULCS_RENDEZES};
use crate::munkasok::InduloBeallitas;
use crate::KepalairasAllapot;

const FELIRAT: &str = "Tóparti nyár a hegyek alatt";

struct Nezo {
    p: VagasProba,
    utak: Vec<PathBuf>,
    mappa: TesztMappa,
}

/// Két JPEG-es album, az első kép a rácsból dupla kattintással megnyitva.
fn nezo(nev: &str, szel: u32, mag: u32, felirat: Option<&str>) -> Result<Nezo, String> {
    let mappa = TesztMappa::uj(nev)?;
    let mut fotok = Vec::new();
    for fajl in ["a.jpg", "b.jpg"] {
        fotok.push(foto_iras(
            &mappa.0.join(fajl),
            &szines_minta(640, 480),
            ImageFormat::Jpeg,
        )?);
    }
    let utak: Vec<PathBuf> = fotok.iter().map(|foto| foto.ut.clone()).collect();
    let iro = BeallitasIro::indit(mappa.0.clone());
    let mut p = VagasProba::uj_iroval(&mappa.0, &fotok, szel, mag, Some(iro))?;
    if let Some(felirat) = felirat {
        let bajtok = std::fs::read(&utak[0]).map_err(|h| h.to_string())?;
        let uj = pr_index::iptc::felirat_beirva(&bajtok, felirat).ok_or("nem ép JPEG")?;
        std::fs::write(&utak[0], uj).map_err(|h| h.to_string())?;
        let adat = pr_index::AllapotAdat {
            felirat: Some(felirat.to_owned()),
            ..pr_index::AllapotAdat::default()
        };
        p.kezelo
            .allapot
            .borrow_mut()
            .felirat_adatok_beallit(HashMap::from([(utak[0].as_os_str().to_owned(), adat)]));
    }
    megnyit(&mut p)?;
    Ok(Nezo { p, utak, mappa })
}

fn megnyit(p: &mut VagasProba) -> Result<(), String> {
    pihen(p);
    let cella = crate::elrendezes::cella_kiosztott_szelesseg(p.szel as f32 - 278.0, 144.0);
    p.dupla_kattint(272.0 + cella * 0.5, 90.0 + 135.0 + 9.0 + 72.0);
    p.varj("a képnéző megnyílik", |p| {
        p.app.get_nezo_nyitva()
            && p.app.get_nezo_kep().size().width > 0
            && p.app.get_szerkeszto_allapot().szerkesztheto
    })?;
    pihen(p);
    Ok(())
}

fn pihen(p: &mut VagasProba) {
    for _ in 0..3 {
        slint::platform::update_timers_and_animations();
        p.kezelo.utem(&p.app);
        let _ = p.rajzol();
    }
}

/// A sáv felső éle: a 29 px-es menüsor és a 105 px-es tálca közti terület alja.
fn sav_y(p: &VagasProba) -> u32 {
    p.mag - 126
}

fn kattint(p: &mut VagasProba, x: f32, y: f32) {
    p.kattint(x, y);
    pihen(p);
}

/// A mező jobb széle felé kattint, így a kurzor a meglévő szöveg végére kerül.
fn mezobe_kattint(p: &mut VagasProba) {
    let (x, y) = (p.szel as f32 - 40.0, sav_y(p) as f32 + 10.0);
    kattint(p, x, y);
}

fn kukara_kattint(p: &mut VagasProba) {
    let (x, y) = (p.szel as f32 - 12.0, sav_y(p) as f32 + 10.0);
    kattint(p, x, y);
}

fn kapcsolora_kattint(p: &mut VagasProba) {
    let y = sav_y(p) as f32 + 10.0;
    kattint(p, 289.0, y);
}

fn gepel(p: &mut VagasProba, szoveg: &str) {
    for jel in szoveg.chars() {
        let text: SharedString = jel.to_string().into();
        let ablak = p.app.window();
        ablak.dispatch_event(WindowEvent::KeyPressed { text: text.clone() });
        ablak.dispatch_event(WindowEvent::KeyReleased { text });
    }
    pihen(p);
}

fn bill(p: &mut VagasProba, kod: Key) {
    p.billentyu(kod);
    pihen(p);
}

fn minden_kijelol(p: &mut VagasProba) {
    let ablak = p.app.window();
    let ctrl: SharedString = Key::Control.into();
    ablak.dispatch_event(WindowEvent::KeyPressed { text: ctrl.clone() });
    ablak.dispatch_event(WindowEvent::KeyPressed { text: "a".into() });
    ablak.dispatch_event(WindowEvent::KeyReleased { text: "a".into() });
    ablak.dispatch_event(WindowEvent::KeyReleased { text: ctrl });
    pihen(p);
}

/// A PicasaPy mért billentyűsora (`meres.txt`, `nyil-szokoz-delete-szerkesztes-kozben`):
/// a mezőben utána `Uj felirat ` áll.
fn mert_billentyusor(p: &mut VagasProba) {
    gepel(p, "Uj felirat");
    for kod in [Key::LeftArrow, Key::RightArrow, Key::RightArrow] {
        bill(p, kod);
    }
    gepel(p, " ");
    bill(p, Key::Delete);
}

/// A kép a villogó kurzor kikapcsolt fázisában, ahogy a PicasaPy képén. Az `End` újraindítja a
/// villogást, ezért a várakozás utáni egyetlen időzítő-ütés biztosan elrejti a kurzort.
fn kurzor_nelkul(p: &mut VagasProba) -> RgbImage {
    p.billentyu(Key::End);
    std::thread::sleep(Duration::from_millis(600));
    slint::platform::update_timers_and_animations();
    p.rajzol()
}

fn mezo(p: &VagasProba) -> String {
    p.app.global::<KepalairasAllapot>().get_szoveg().into()
}

fn kerdes(p: &VagasProba) -> bool {
    p.app.global::<KepalairasAllapot>().get_kerdes_nyitva()
}

fn nezett(p: &VagasProba) -> Option<usize> {
    p.kezelo.allapot.borrow().nezett
}

fn lemez(ut: &Path) -> Option<String> {
    std::fs::read(ut)
        .ok()
        .and_then(|bajtok| pr_index::iptc::olvas(&bajtok).felirat)
}

#[test]
fn kepalairas_enter_ment_es_bezar_a_nyilak_a_mezoe_es_ujranyitva_is_megvan() -> Result<(), String> {
    let mut n = nezo("610-enter", 1000, 680, None)?;
    let p = &mut n.p;
    assert_eq!(mezo(p), "");
    mezobe_kattint(p);
    mert_billentyusor(p);
    assert_eq!(mezo(p), "Uj felirat ", "a billentyűk a mezőbe írnak");
    assert_eq!(nezett(p), Some(0), "a nyíl a mezőé, nem lapoz");
    // a nyíl a kurzort viszi: a betű a vége elé kettővel kerül
    bill(p, Key::LeftArrow);
    bill(p, Key::LeftArrow);
    gepel(p, "x");
    assert_eq!(mezo(p), "Uj feliraxt ", "a kurzor a nyilakkal mozog");
    minden_kijelol(p);
    gepel(p, "  Uj felirat  ");
    bill(p, Key::Return);
    // PicasaPy `meres.txt` `enter-utan`: a felirat mentve, a néző bezárva
    assert!(!p.app.get_nezo_nyitva(), "az Enter a nézőt is bezárja");
    let ut = n.utak[0].clone();
    p.varj("a felirat a fájlba kerül", |_| {
        lemez(&ut).as_deref() == Some("Uj felirat")
    })?;
    megnyit(p)?;
    assert_eq!(mezo(p), "Uj felirat", "újranyitás után is megvan");
    bill(p, Key::RightArrow);
    p.varj("a nyíl lapoz", |p| nezett(p) == Some(1))?;
    assert_eq!(mezo(p), "");
    bill(p, Key::LeftArrow);
    p.varj("vissza az első képre", |p| nezett(p) == Some(0))?;
    assert_eq!(mezo(p), "Uj felirat");
    bill(p, Key::Escape);
    assert!(!p.app.get_nezo_nyitva());
    Ok(())
}

#[test]
fn kepalairas_esc_elvet_a_fotora_kattintas_es_a_lapozas_ment() -> Result<(), String> {
    let mut n = nezo("610-esc", 1000, 680, Some(FELIRAT))?;
    let p = &mut n.p;
    let (elso, masodik) = (n.utak[0].clone(), n.utak[1].clone());
    assert_eq!(mezo(p), FELIRAT);
    mezobe_kattint(p);
    gepel(p, "x");
    assert_eq!(mezo(p), format!("{FELIRAT}x"));
    bill(p, Key::Escape);
    assert!(
        p.app.get_nezo_nyitva(),
        "az Esc a mezőé, a néző nyitva marad"
    );
    assert_eq!(mezo(p), FELIRAT);

    mezobe_kattint(p);
    gepel(p, "!");
    kattint(p, 640.0, 300.0);
    let vart = format!("{FELIRAT}!");
    p.varj("a fotóra kattintás ment", |_| {
        lemez(&elso).as_deref() == Some(vart.as_str())
    })?;
    bill(p, Key::RightArrow);
    p.varj("a mező elengedte a billentyűzetet", |p| {
        nezett(p) == Some(1)
    })?;

    mezobe_kattint(p);
    gepel(p, "lapozas elott");
    p.app.invoke_nezo_lapozas(-1);
    pihen(p);
    p.varj("a felirat a lapozás előtti képhez íródik", |_| {
        lemez(&masodik).as_deref() == Some("lapozas elott")
    })?;
    assert_eq!(nezett(p), Some(0));
    assert_eq!(mezo(p), vart);
    assert_eq!(lemez(&elso), Some(vart));
    Ok(())
}

#[test]
fn kepalairas_torlese_megerositest_ker_a_kapcsolo_elrejti_a_savot() -> Result<(), String> {
    let mut n = nezo("610-kuka", 1000, 680, Some(FELIRAT))?;
    let p = &mut n.p;
    let ut = n.utak[0].clone();
    kukara_kattint(p);
    assert!(kerdes(p));
    bill(p, Key::Return);
    assert!(!kerdes(p), "a fókusz a Nem gombon indul");
    assert_eq!(mezo(p), FELIRAT);
    assert_eq!(lemez(&ut).as_deref(), Some(FELIRAT));
    kukara_kattint(p);
    bill(p, Key::Tab);
    bill(p, Key::Tab);
    bill(p, Key::Return);
    assert!(!kerdes(p));
    assert_eq!(
        mezo(p),
        FELIRAT,
        "két Tab után a fókusz megint a Nem gombon"
    );
    kukara_kattint(p);
    bill(p, Key::Escape);
    assert!(!kerdes(p));
    assert!(p.app.get_nezo_nyitva(), "az Esc csak a kérdést zárja be");
    kukara_kattint(p);
    bill(p, Key::Tab);
    bill(p, Key::Return);
    assert!(!kerdes(p));
    assert_eq!(mezo(p), "", "a Nem gombról a Tab a törlésre lép");
    p.varj("a felirat törlődik a fájlból", |_| lemez(&ut).is_none())?;
    // egérrel is
    mezobe_kattint(p);
    gepel(p, "uj");
    kattint(p, 640.0, 300.0);
    p.varj("az új felirat a fájlba kerül", |_| {
        lemez(&ut).as_deref() == Some("uj")
    })?;
    kukara_kattint(p);
    kattint(p, 547.0, 368.0);
    assert!(!kerdes(p));
    assert_eq!(mezo(p), "");
    p.varj("a felirat törlődik a fájlból", |_| lemez(&ut).is_none())?;
    kukara_kattint(p);
    assert!(!kerdes(p), "üres feliratnál a ✕ nem kérdez");

    let sav = |p: &VagasProba| p.app.global::<KepalairasAllapot>().get_sav_latszik();
    let gyorstar = n.mappa.0.clone();
    let tarolt = |ertek: &str| {
        crate::beallitas_tar::ertek(&gyorstar, KULCS_KEPALAIRAS_SAV).as_deref() == Some(ertek)
    };
    kapcsolora_kattint(p);
    assert!(!sav(p));
    p.varj("a rejtés tárolódik", |_| tarolt("false"))?;
    kapcsolora_kattint(p);
    assert!(sav(p));
    p.varj("a visszahozás tárolódik", |_| tarolt("true"))?;

    crate::felulet::nezo_felulet::enter_beallitas_alkalmazasa(
        &p.app,
        &InduloBeallitas {
            tarolt: TaroltMappalistaAdat {
                caption_visible: Some("false".to_owned()),
                ..TaroltMappalistaAdat::default()
            },
            rendszer_mappak: RendszerMappak::default(),
            fa_rendszermappak: Vec::new(),
            figyelt_gyokerek: Vec::new(),
            kizart_gyokerek: Vec::new(),
            befoglalo_gyokerek: Vec::new(),
            dupla_kattintas_ms: None,
            dupla_kattintas_tavolsag_px: None,
        },
    );
    assert!(!sav(p), "induláskor a tárolt érték érvényes");
    Ok(())
}

type Terulet = (u32, u32, u32, u32);

/// Minden mért területre érvényes határ (5%), ezrelékben.
const HATAR_EZRELEK: usize = 50;

/// Egy mért terület: a PicaRust-ablak és a PicasaPy-referencia azonos tartalmú részlete.
fn merj(
    rust: &RgbImage,
    referencia: &str,
    allapot: &str,
    eredet: (u32, u32),
    terulet: Terulet,
    hibak: &mut Vec<String>,
) -> Result<(), String> {
    let ut = picasapy_referencia_fajl(&format!("picasapy-kepalairas/{referencia}.png"))?;
    let py = image::open(ut).map_err(|h| h.to_string())?.into_rgb8();
    let (x, y, w, h) = terulet;
    let egyik = image::imageops::crop_imm(rust, eredet.0 + x, eredet.1 + y, w, h).to_image();
    let masik = image::imageops::crop_imm(&py, x, y, w, h).to_image();
    let elteres = kepek_osszevetese(&egyik, &masik, 64)?;
    let sor = format!(
        "FELULETHUSEG: {allapot} terulet={},{},{w}x{h} kuszob=64 eltero={}/{}\n",
        eredet.0 + x,
        eredet.1 + y,
        elteres.eltero_pixel,
        elteres.osszes_pixel
    );
    std::io::stdout()
        .lock()
        .write_all(sor.as_bytes())
        .map_err(|h| h.to_string())?;
    if elteres.eltero_pixel * 1000 > elteres.osszes_pixel * HATAR_EZRELEK {
        hibak.push(sor);
    }
    Ok(())
}

fn meretben_merj(szel: u32, mag: u32) -> Result<Vec<String>, String> {
    let mut hibak = Vec::new();
    let mut n = nezo(&format!("610-meres-{szel}"), szel, mag, None)?;
    let p = &mut n.p;
    let bar = (280, sav_y(p));
    let sav_szel = szel - 280;
    let meret = format!("{szel}x{mag}");
    let ures = p.rajzol();
    let ref_nev = format!("ures-{meret}");
    for (nev, terulet) in [
        ("sav", (0, 0, sav_szel, 21)),
        ("helyorzo", (sav_szel / 2 - 62, 4, 124, 15)),
        ("kapcsolo", (1, 4, 17, 13)),
        ("kuka", (sav_szel - 20, 4, 17, 13)),
    ] {
        let allapot = format!("ures-{meret}-{nev}");
        merj(&ures, &ref_nev, &allapot, bar, terulet, &mut hibak)?;
    }
    if szel != 1000 {
        return Ok(hibak);
    }

    mezobe_kattint(p);
    // a PicasaPy szerkesztett képe a mért billentyűsor után készült, záró szóközzel
    mert_billentyusor(p);
    let szerkesztes = kurzor_nelkul(p);
    for (nev, terulet) in [
        ("sav", (0, 0, sav_szel, 21)),
        ("szoveg", (sav_szel / 2 - 45, 3, 90, 16)),
    ] {
        let allapot = format!("szerkesztes-{meret}-{nev}");
        let ref_nev = format!("szerkesztes-{meret}");
        merj(&szerkesztes, &ref_nev, &allapot, bar, terulet, &mut hibak)?;
    }
    bill(p, Key::Escape);
    kapcsolora_kattint(p);
    let rejtett = p.rajzol();
    merj(
        &rejtett,
        &format!("rejtett-{meret}"),
        &format!("rejtett-{meret}-sav"),
        bar,
        (0, 0, sav_szel, 21),
        &mut hibak,
    )?;
    Ok(hibak)
}

fn felirattal_merj() -> Result<Vec<String>, String> {
    let mut hibak = Vec::new();
    let mut n = nezo("610-meres-felirat", 1000, 680, Some(FELIRAT))?;
    let p = &mut n.p;
    let bar = (280, sav_y(p));
    let kep = p.rajzol();
    for (nev, terulet) in [
        ("sav", (0, 0, 720, 21)),
        ("szoveg", (270, 3, 180, 16)),
        ("kuka", (700, 4, 17, 13)),
    ] {
        let allapot = format!("felirat-1000x680-{nev}");
        merj(&kep, "felirat-1000x680", &allapot, bar, terulet, &mut hibak)?;
    }
    kukara_kattint(p);
    let kerdes = p.rajzol();
    merj(
        &kerdes,
        "kuka-kerdes",
        "kerdes-1000x680",
        (334, 290),
        (0, 0, 332, 99),
        &mut hibak,
    )?;
    Ok(hibak)
}

#[test]
fn kepalairas_savja_harom_meretben_a_picasapyval_egyezik() -> Result<(), String> {
    // ablakméretenként külön szál: a Slint platform szálanként egyszer állítható be
    let mut hibak = Vec::new();
    for (szel, mag) in [(1000, 680), (1280, 800), (900, 640)] {
        let mut uj = std::thread::spawn(move || meretben_merj(szel, mag))
            .join()
            .map_err(|_| "a mérő szál elszállt")??;
        hibak.append(&mut uj);
    }
    let mut uj = std::thread::spawn(felirattal_merj)
        .join()
        .map_err(|_| "a felirattal mért próba elszállt")??;
    hibak.append(&mut uj);
    assert!(
        hibak.is_empty(),
        "határ feletti eltérés:\n{}",
        hibak.concat()
    );
    Ok(())
}

/// A PicasaPy mérő képtára (`kepalairas_picasapy.py`): a `nyar` mappa négy egyszínű képe, a
/// másodikon IPTC, a PNG-n ini felirat.
fn meres_keptar(keptar: &Path) -> Result<(), String> {
    let mappa = keptar.join("nyar");
    std::fs::create_dir_all(&mappa).map_err(|h| h.to_string())?;
    let kepek = [
        ("a-ures.jpg", [70, 110, 160]),
        ("b-felirat.jpg", [170, 60, 50]),
        ("c-ini.png", [60, 140, 90]),
        ("d-vedett.jpg", [190, 150, 40]),
    ];
    for (sorszam, (nev, szin)) in kepek.into_iter().enumerate() {
        let ut = mappa.join(nev);
        let kep = RgbImage::from_pixel(640, 480, Rgb(szin));
        if nev.ends_with(".png") {
            kep.save_with_format(&ut, ImageFormat::Png)
                .map_err(|h| h.to_string())?;
        } else {
            let mut bajtok = Vec::new();
            image::codecs::jpeg::JpegEncoder::new_with_quality(&mut bajtok, 92)
                .encode_image(&kep)
                .map_err(|h| h.to_string())?;
            if nev == "b-felirat.jpg" {
                bajtok = pr_index::iptc::felirat_beirva(&bajtok, FELIRAT).ok_or("nem ép JPEG")?;
            }
            std::fs::write(&ut, bajtok).map_err(|h| h.to_string())?;
        }
        let ido = SystemTime::UNIX_EPOCH + Duration::from_secs(1_700_000_000 + sorszam as u64);
        std::fs::File::options()
            .write(true)
            .open(&ut)
            .and_then(|fajl| fajl.set_modified(ido))
            .map_err(|h| h.to_string())?;
    }
    std::fs::write(
        mappa.join(".picasa.ini"),
        "[c-ini.png]\r\ncaption=Régi felirat\r\n",
    )
    .map_err(|h| h.to_string())
}

#[test]
fn kepalairas_teljes_ablak_a_picasapyval_egyezik() -> Result<(), String> {
    let alap = TesztMappa::uj("610-ablak")?;
    let (keptar, gyorstar) = (alap.0.join("keptar"), alap.0.join("gyorstar"));
    meres_keptar(&keptar)?;
    crate::beallitas_tar::kiir(
        &gyorstar,
        &[
            (KULCS_FA_NEZET, TaroltErtek::Logikai(false)),
            (KULCS_RENDEZES, TaroltErtek::Szoveg("name".to_owned())),
        ],
    )?;
    let kimenet = alap.0.join("ablak.png");
    // a tálcán az első kép kijelölve, a nézőben a feliratos második
    let cel = KepernyokepCel {
        gyoker: keptar,
        gyorstar,
        kimenet: kimenet.clone(),
        szelesseg: 1000,
        magassag: 680,
        aktiv_mappa: None,
        allapot: None,
        nezo_id: Some(1),
        kereses: None,
        kijelolt: Some(0),
        cella_meret: 144,
        felirat_mod: "none".to_owned(),
    };
    std::thread::spawn(move || keszit(&cel))
        .join()
        .map_err(|_| "a képernyőkép-készítő szál elszállt".to_owned())??;
    let rust = image::open(&kimenet)
        .map_err(|h| h.to_string())?
        .into_rgb8();
    let mut hibak = Vec::new();
    for (nev, terulet) in [
        ("ablak-felirat", (0, 0, 1000, 680)),
        ("ablak-felirat-szoveg", (550, 557, 180, 16)),
    ] {
        merj(&rust, "ablak-felirat", nev, (0, 0), terulet, &mut hibak)?;
    }
    assert!(
        hibak.is_empty(),
        "határ feletti eltérés:\n{}",
        hibak.concat()
    );
    Ok(())
}
