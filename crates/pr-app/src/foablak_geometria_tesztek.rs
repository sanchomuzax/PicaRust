//! A főablak geometriájának próbái (#1014). A hely és a méret egy lecserélhető
//! ablakfelületen mérhető, mert a próbaablak helyet nem tárol.

use super::*;
use crate::beallitas_tar::BEALLITAS_FAJL;
use crate::kepernyokep::picasapy_referencia_fajl;
use crate::nezo_kijelzo::tesztek::kirajzol;
use crate::ures_allapot::tesztek::{probaablak, HATTERVARAS_FELSO_KORLAT};
use slint::PhysicalSize;
use std::cell::RefCell;
use std::path::PathBuf;
use std::time::Instant;

/// Az ablakfelület hamisított változata: megadott állapotot ad, a hívásokat feljegyzi.
struct HamisAblak {
    hely: (i32, i32),
    meret: (i32, i32),
    arany: f32,
    nagyra_nyitott: bool,
    minimalizalt: bool,
    hivasok: RefCell<Vec<String>>,
}

impl Ablakfelulet for HamisAblak {
    fn fizikai_hely(&self) -> (i32, i32) {
        self.hely
    }

    fn aranyszam(&self) -> f32 {
        self.arany
    }

    fn meret(&self) -> (i32, i32) {
        self.meret
    }

    fn nagyra_nyitott(&self) -> bool {
        self.nagyra_nyitott
    }

    fn minimalizalt(&self) -> bool {
        self.minimalizalt
    }

    fn meretez(&self, szelesseg: i32, magassag: i32) {
        self.hivasok
            .borrow_mut()
            .push(format!("meretez {szelesseg}x{magassag}"));
    }

    fn nagyra_nyit(&self) {
        self.hivasok.borrow_mut().push("nagyra_nyit".to_owned());
    }
}

fn ablak() -> HamisAblak {
    HamisAblak {
        hely: (60, 40),
        meret: (1100, 760),
        arany: 1.0,
        nagyra_nyitott: false,
        minimalizalt: false,
        hivasok: RefCell::default(),
    }
}

fn szoveg(ertek: i32) -> TaroltErtek {
    TaroltErtek::Szoveg(ertek.to_string())
}

fn alkalmazott(mentett: Mentett) -> Vec<String> {
    let ablak = ablak();
    alkalmaz(&ablak, mentett);
    ablak.hivasok.into_inner()
}

fn mappa(nev: &str) -> Result<PathBuf, String> {
    let ut = std::env::temp_dir().join(format!("picarust-1014-{nev}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&ut);
    std::fs::create_dir_all(&ut).map_err(|hiba| hiba.to_string())?;
    Ok(ut)
}

#[test]
fn a_mentett_meret_es_a_nagyra_nyitott_allapot_all_vissza_a_hely_nem() {
    // a felületnek nincs helyállító művelete: a mentett hely nem kerül az ablakra
    assert_eq!(
        alkalmazott(ertelmez(Some("1200"), Some("800"), Some("false"))),
        ["meretez 1200x800"]
    );
    assert_eq!(
        alkalmazott(ertelmez(Some("1200"), Some("800"), Some("true"))),
        ["meretez 1200x800", "nagyra_nyit"]
    );
    // az első zárás nagyra nyitva történt, méret sosem íródott
    assert_eq!(
        alkalmazott(ertelmez(None, None, Some("true"))),
        ["nagyra_nyit"]
    );
}

#[test]
fn hibas_vagy_torpe_mentes_nem_all_vissza() {
    for (szelesseg, magassag) in [
        (Some("nem-szam"), Some("700")),
        (Some("900"), None),
        (Some("50"), Some("40")),
        (Some("900"), Some("199")),
        (Some("99999"), Some("700")),
    ] {
        assert_eq!(
            alkalmazott(ertelmez(szelesseg, magassag, None)),
            Vec::<String>::new(),
            "{szelesseg:?} x {magassag:?}"
        );
    }
}

#[test]
fn a_minimumnal_keskenyebb_mentett_meret_a_minimumra_emelkedik() {
    assert_eq!(
        alkalmazott(ertelmez(Some("300"), Some("250"), None)),
        ["meretez 1013x250"]
    );
}

#[test]
fn bal_oldali_monitorra_mentett_negativ_hely_a_mentesben_marad() {
    let valtozasok = mentendo(&HamisAblak {
        hely: (-1500, -300),
        arany: 1.5,
        ..ablak()
    });
    assert_eq!(
        valtozasok,
        [
            (KULCS_MAXIMALIZALT, TaroltErtek::Logikai(false)),
            (KULCS_SZELESSEG, szoveg(1100)),
            (KULCS_MAGASSAG, szoveg(760)),
            (KULCS_X, szoveg(-1000)),
            (KULCS_Y, szoveg(-200)),
        ]
    );
}

#[test]
fn ismeretlen_hely_nem_irja_felul_a_mentett_helyet() {
    // Waylanden a Slint (0, 0)-t ad, ha nem tudja a helyet
    let kulcsok: Vec<&str> = mentendo(&HamisAblak {
        hely: (0, 0),
        ..ablak()
    })
    .into_iter()
    .map(|(kulcs, _)| kulcs)
    .collect();
    assert_eq!(
        kulcsok,
        [KULCS_MAXIMALIZALT, KULCS_SZELESSEG, KULCS_MAGASSAG]
    );
}

#[test]
fn a_kis_meretre_tett_ablak_windowsos_helye_nem_mentodik() {
    for hamis in [
        HamisAblak {
            hely: (-32000, -32000),
            arany: 1.5,
            ..ablak()
        },
        HamisAblak {
            minimalizalt: true,
            ..ablak()
        },
    ] {
        let kulcsok: Vec<&str> = mentendo(&hamis)
            .into_iter()
            .map(|(kulcs, _)| kulcs)
            .collect();
        assert_eq!(
            kulcsok,
            [KULCS_MAXIMALIZALT, KULCS_SZELESSEG, KULCS_MAGASSAG]
        );
    }
}

#[test]
fn maximalizalt_zaraskor_a_normal_geometria_megmarad() {
    let valtozasok = mentendo(&HamisAblak {
        nagyra_nyitott: true,
        meret: (1920, 1080),
        ..ablak()
    });
    assert_eq!(
        valtozasok,
        [(KULCS_MAXIMALIZALT, TaroltErtek::Logikai(true))]
    );
}

#[test]
fn a_mentes_bevarja_az_irast() -> Result<(), String> {
    let gyorstar = mappa("bevarja")?;
    let iro = BeallitasIro::indit(gyorstar.clone());
    iro.kesleltet(Duration::from_millis(300));
    ment(&ablak(), Some(&iro));
    // nincs `kivar`: a `ment` visszatérésekor a fájl már a lemezen van
    let fajl = std::fs::read_to_string(gyorstar.join(BEALLITAS_FAJL)).unwrap_or_default();
    assert!(fajl.contains("window/width=1100"), "{fajl}");
    let _ = std::fs::remove_dir_all(&gyorstar);
    Ok(())
}

#[test]
fn a_keson_erkezo_olvasas_idozitobol_all_be() -> Result<(), String> {
    let (_ablak, app) = probaablak()?;
    let (ki, be) = mpsc::channel();
    let idozito = visszaallit(&app, Olvasas(be));
    assert!(idozito.is_some(), "a késő olvasásra időzítő vár");
    ki.send(ertelmez(Some("1100"), Some("760"), None))
        .map_err(|hiba| hiba.to_string())?;
    let hatarido = Instant::now() + HATTERVARAS_FELSO_KORLAT;
    while app.window().size() != PhysicalSize::new(1100, 760) && Instant::now() < hatarido {
        std::thread::sleep(Duration::from_millis(5));
        slint::platform::update_timers_and_animations();
    }
    assert_eq!(app.window().size(), PhysicalSize::new(1100, 760));
    Ok(())
}

/// A PicasaPy mért legkisebb ablakmérete a megadott állapotban.
fn picasapy_minimum(allapot: &str) -> Result<(i32, i32), String> {
    let ut = picasapy_referencia_fajl("picasapy-foablak-1014/ablak-minimum.txt")?;
    std::fs::read_to_string(ut)
        .map_err(|hiba| hiba.to_string())?
        .lines()
        .find_map(|sor| {
            let mut mezok = sor.split_whitespace();
            (mezok.next() == Some(allapot)).then_some(())?;
            Some((mezok.next()?.parse().ok()?, mezok.next()?.parse().ok()?))
        })
        .ok_or_else(|| format!("hiányzó PicasaPy-ablakminimum: {allapot}"))
}

#[test]
fn a_legkisebb_ablakmeret_a_picasapybol_mert() -> Result<(), String> {
    let (ablak, app) = probaablak()?;
    let minimum = |app: &AppWindow| {
        slint::platform::update_timers_and_animations();
        (
            app.get_ablak_min_szelesseg() as i32,
            app.get_ablak_min_magassag() as i32,
        )
    };
    let racs = picasapy_minimum("racs")?;
    assert_eq!(minimum(&app), racs);
    assert_eq!(LEGKISEBB_ABLAK, racs);
    // a legkisebb rácsablak kirajzolható
    ablak.set_size(PhysicalSize::new(racs.0 as u32, racs.1 as u32));
    assert_eq!(kirajzol(&ablak).dimensions(), (1013, 29));

    app.set_nezo_nyitva(true);
    assert_eq!(minimum(&app), picasapy_minimum("nezo")?);
    app.set_nezo_nyitva(false);
    // a PicasaPy néző a bezárás után is betöltve marad, a minimum vele
    assert_eq!(minimum(&app), picasapy_minimum("nezo-utani-racs")?);
    Ok(())
}
