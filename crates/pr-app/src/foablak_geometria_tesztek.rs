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
pub(super) struct HamisAblak {
    pub(super) hely: Option<(i32, i32)>,
    pub(super) meret: (i32, i32),
    pub(super) kijelzok: Vec<Kijelzo>,
    pub(super) nagyra_nyitott: bool,
    pub(super) teljes_kepernyos: bool,
    pub(super) minimalizalt: bool,
    pub(super) hivasok: RefCell<Vec<String>>,
}

impl Ablakfelulet for HamisAblak {
    fn fizikai_hely(&self) -> Option<(i32, i32)> {
        self.hely
    }

    fn meret(&self) -> (i32, i32) {
        self.meret
    }

    fn kijelzok(&self) -> Vec<Kijelzo> {
        self.kijelzok.clone()
    }

    fn nagyra_nyitott(&self) -> bool {
        self.nagyra_nyitott || self.teljes_kepernyos
    }

    fn teljes_kepernyos(&self) -> bool {
        self.teljes_kepernyos
    }

    fn maximalizalt(&self) -> bool {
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

    fn helyez(&self, x: i32, y: i32) {
        self.hivasok.borrow_mut().push(format!("helyez {x},{y}"));
    }

    fn nagyra_nyit(&self) {
        self.hivasok.borrow_mut().push("nagyra_nyit".to_owned());
    }
}

pub(super) fn ablak() -> HamisAblak {
    HamisAblak {
        hely: Some((60, 40)),
        meret: (1100, 760),
        kijelzok: Vec::new(),
        nagyra_nyitott: false,
        teljes_kepernyos: false,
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

pub(super) fn kijelzo(hely: (i32, i32), meret: (i32, i32), arany: f64) -> Kijelzo {
    Kijelzo {
        hely,
        meret,
        arany,
        hasznalhato: None,
    }
}

pub(super) fn alkalmazott_asztallal(
    mentett: Mentett,
    asztal: Option<(i32, i32, i32, i32)>,
) -> Vec<String> {
    let kijelzok = asztal
        .map(|(x, y, szel, mag)| vec![kijelzo((x, y), (szel, mag), 1.0)])
        .unwrap_or_default();
    let ablak = HamisAblak {
        kijelzok,
        ..ablak()
    };
    alkalmaz(&ablak, mentett);
    ablak.hivasok.into_inner()
}

pub(super) fn alkalmazott_kijelzokkel(mentett: Mentett, kijelzok: Vec<Kijelzo>) -> Vec<String> {
    let ablak = HamisAblak {
        kijelzok,
        ..ablak()
    };
    alkalmaz(&ablak, mentett);
    ablak.hivasok.into_inner()
}

pub(super) fn mappa(nev: &str) -> Result<PathBuf, String> {
    let ut = std::env::temp_dir().join(format!("picarust-1014-{nev}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&ut);
    std::fs::create_dir_all(&ut).map_err(|hiba| hiba.to_string())?;
    Ok(ut)
}

#[test]
fn asztal_nelkul_a_mentett_meret_es_a_nagyra_nyitott_allapot_all_vissza() {
    // monitorlista nélkül a hely nem ellenőrizhető, ezért csak a méret és a nagyra nyitás áll vissza
    assert_eq!(
        alkalmazott(ertelmez(
            Some("100"),
            Some("50"),
            Some("1200"),
            Some("800"),
            Some("false")
        )),
        ["meretez 1200x800"]
    );
    assert_eq!(
        alkalmazott(ertelmez(
            Some("100"),
            Some("50"),
            Some("1200"),
            Some("800"),
            Some("true")
        )),
        ["meretez 1200x800", "nagyra_nyit"]
    );
    assert_eq!(
        alkalmazott(ertelmez(None, None, None, None, None)),
        Vec::<String>::new()
    );
    // az első zárás nagyra nyitva történt, méret sosem íródott
    assert_eq!(
        alkalmazott(ertelmez(None, None, None, None, Some("true"))),
        ["nagyra_nyit"]
    );
}

/// Induláskor még nincs winit ablak: a nagyra nyitás a helyreállított helyre vár, különben az
/// ablak a visszakicsinyítéskor máshova ugrana, és a mentett hely a zárásnál elveszne (#1014).
#[test]
fn a_nagyra_nyitas_a_mentett_hely_beallitasa_utan_kovetkezik() {
    let mentett = ertelmez(
        Some("2100"),
        Some("50"),
        Some("1200"),
        Some("800"),
        Some("true"),
    );
    let ablak = ablak();
    let (varo, _) = elso_alkalmazas(&ablak, mentett, LEGKISEBB_ABLAK, &[]);
    assert_eq!(*ablak.hivasok.borrow(), ["meretez 1200x800"]);
    assert_eq!(varo, Some(mentett), "a hely és a nagyra nyitás vár");

    ablak.hivasok.borrow_mut().clear();
    let ket_kijelzo = [kijelzo((0, 0), (3840, 1080), 1.0)];
    let (varo, _) = elso_alkalmazas(&ablak, mentett, LEGKISEBB_ABLAK, &ket_kijelzo);
    assert_eq!(
        *ablak.hivasok.borrow(),
        ["meretez 1200x800", "helyez 2100,50", "nagyra_nyit"]
    );
    assert_eq!(varo, None);

    // mentett hely nélkül nincs mire várni
    ablak.hivasok.borrow_mut().clear();
    let hely_nelkul = Mentett {
        hely: None,
        ..mentett
    };
    let (varo, _) = elso_alkalmazas(&ablak, hely_nelkul, LEGKISEBB_ABLAK, &[]);
    assert_eq!(*ablak.hivasok.borrow(), ["meretez 1200x800", "nagyra_nyit"]);
    assert_eq!(varo, None);
}

#[test]
fn a_hely_es_a_meret_a_virtualis_asztalhoz_igazodik() {
    let egy_monitor = Some((0, 0, 1920, 1080));
    // lecsatolt jobb és alsó monitor: legalább 48 px látható sáv marad az asztalon
    assert_eq!(
        alkalmazott_asztallal(
            ertelmez(
                Some("3000"),
                Some("2000"),
                Some("1200"),
                Some("800"),
                Some("false")
            ),
            egy_monitor
        ),
        ["meretez 1200x800", "helyez 1872,1032"]
    );
    // lecsatolt bal és felső monitor: a címsor nem mehet az asztal fölé (y >= vy)
    assert_eq!(
        alkalmazott_asztallal(
            ertelmez(
                Some("-1500"),
                Some("-500"),
                Some("1200"),
                Some("800"),
                Some("false")
            ),
            egy_monitor
        ),
        ["meretez 1200x800", "helyez -1152,0"]
    );
    // bal oldali kijelző csatlakoztatva: a negatív X megmarad
    let bal_monitor = Some((-1920, 0, 3840, 1080));
    assert_eq!(
        alkalmazott_asztallal(
            ertelmez(
                Some("-1500"),
                Some("100"),
                Some("1200"),
                Some("800"),
                Some("false")
            ),
            bal_monitor
        ),
        ["meretez 1200x800", "helyez -1500,100"]
    );
    // felső kijelző csatlakoztatva: a negatív Y megmarad
    let felso_monitor = Some((0, -1080, 1920, 2160));
    assert_eq!(
        alkalmazott_asztallal(
            ertelmez(
                Some("100"),
                Some("-900"),
                Some("1200"),
                Some("800"),
                Some("false")
            ),
            felso_monitor
        ),
        ["meretez 1200x800", "helyez 100,-900"]
    );
    // az asztalnál nagyobb mentett méret az asztalra vágódik
    assert_eq!(
        alkalmazott_asztallal(
            ertelmez(
                Some("1200"),
                Some("100"),
                Some("1600"),
                Some("900"),
                Some("false")
            ),
            Some((0, 0, 1280, 720))
        ),
        ["meretez 1280x720", "helyez 1200,100"]
    );
    // ha az asztal keskenyebb a minimumnál, a minimum nyer, és a jobb szélre igazítás is ezzel számol
    assert_eq!(
        alkalmazott_asztallal(
            ertelmez(
                Some("780"),
                Some("100"),
                Some("1200"),
                Some("800"),
                Some("false")
            ),
            Some((0, 0, 800, 720))
        ),
        ["meretez 1013x720", "helyez 752,100"]
    );
    // Wayland: nincs mentett hely, a méret az asztalhoz vágva akkor is visszaáll
    assert_eq!(
        alkalmazott_asztallal(
            ertelmez(None, None, Some("1200"), Some("800"), Some("false")),
            egy_monitor
        ),
        ["meretez 1200x800"]
    );
    // üres virtuális asztalnál a hely és a méret kimarad, a maximalizált jelző marad
    assert_eq!(
        alkalmazott_asztallal(
            ertelmez(
                Some("100"),
                Some("50"),
                Some("1200"),
                Some("800"),
                Some("true")
            ),
            Some((0, 0, 0, 0))
        ),
        ["nagyra_nyit"]
    );
}

#[test]
fn a_virtualis_asztal_monitorokbol_kezel_negativ_es_hidpi_kijelzot() {
    let kijelzok = vec![
        kijelzo((0, 0), (1920, 1080), 1.0),
        kijelzo((1920, 0), (3840, 2160), 2.0),
    ];
    assert_eq!(
        alkalmazott_kijelzokkel(
            ertelmez(
                Some("2100"),
                Some("100"),
                Some("1200"),
                Some("800"),
                Some("false")
            ),
            kijelzok.clone()
        ),
        ["meretez 1200x800", "helyez 2100,100"]
    );
    assert_eq!(
        alkalmazott_kijelzokkel(
            ertelmez(
                Some("6000"),
                Some("100"),
                Some("1200"),
                Some("800"),
                Some("false")
            ),
            kijelzok.clone()
        ),
        ["meretez 1200x800", "helyez 5664,100"]
    );
    let bal = vec![
        kijelzo((-3840, 0), (3840, 2160), 2.0),
        kijelzo((0, 0), (1920, 1080), 1.0),
    ];
    assert_eq!(
        alkalmazott_kijelzokkel(
            ertelmez(
                Some("-3000"),
                Some("100"),
                Some("1200"),
                Some("800"),
                Some("false")
            ),
            bal
        ),
        ["meretez 1200x800", "helyez -3000,100"]
    );
    assert_eq!(cel_kijelzo((0, 0), &[]).map(|k| k.hely), None);
}

#[test]
fn az_igazitas_a_hasznalhato_terulethez_mer_talca_nelkul() {
    let mut egy_kijelzo = kijelzo((0, 0), (1920, 1080), 1.0);
    egy_kijelzo.hasznalhato = Some((0, 0, 1920, 1040));
    assert_eq!(
        alkalmazott_kijelzokkel(
            ertelmez(
                Some("100"),
                Some("1020"),
                Some("1200"),
                Some("1060"),
                Some("false")
            ),
            vec![egy_kijelzo]
        ),
        ["meretez 1200x1040", "helyez 100,992"]
    );
    let teruletek = hasznalhato_teruletek_a_kimenetbol(
        b"0,0,1920,1080,0,0,1920,1040\r\n1920,0,1920,1080,1920,0,1920,1080\nrossz sor\n",
    );
    assert_eq!(teruletek.len(), 2);
    let illesztett = hasznalhato_hozzaad(
        vec![
            kijelzo((0, 0), (1920, 1080), 1.0),
            kijelzo((0, 0), (800, 600), 1.0),
        ],
        &teruletek,
    );
    assert_eq!(illesztett[0].hasznalhato, Some((0, 0, 1920, 1040)));
    assert_eq!(illesztett[1].hasznalhato, None);
}

#[test]
fn ures_kijelzolistan_a_nagyra_nyitott_ablak_tovabb_var_a_normal_helyre() {
    let maximalizalt = ertelmez(
        Some("2100"),
        Some("50"),
        Some("1200"),
        Some("800"),
        Some("true"),
    );
    let ablak = ablak();
    assert_eq!(
        elso_alkalmazas(&ablak, maximalizalt, LEGKISEBB_ABLAK, &[]).0,
        Some(maximalizalt)
    );
    assert!(
        varasi_hatar(maximalizalt)
            > varasi_hatar(Mentett {
                maximalizalt: false,
                ..maximalizalt
            })
    );
    let kijelzok = [kijelzo((0, 0), (3840, 1080), 1.0)];
    ablak.hivasok.borrow_mut().clear();
    let _ = alkalmaz_kijelzokkel(&ablak, maximalizalt, LEGKISEBB_ABLAK, &kijelzok);
    assert_eq!(
        *ablak.hivasok.borrow(),
        ["meretez 1200x800", "helyez 2100,50", "nagyra_nyit"]
    );
}

#[test]
fn hibas_vagy_torpe_mentes_nem_all_vissza() {
    for (szelesseg, magassag) in [
        (Some("nem-szam"), Some("700")),
        (Some("900"), None),
        (Some("50"), Some("40")),
        (Some("900"), Some("199")),
        (Some("199"), Some("700")),
    ] {
        assert_eq!(
            alkalmazott(ertelmez(Some("100"), Some("50"), szelesseg, magassag, None)),
            Vec::<String>::new(),
            "{szelesseg:?} x {magassag:?}"
        );
    }
}

#[test]
fn a_tul_nagy_mentett_meret_az_asztalra_vagodik_nem_esik_vissza() {
    let egy_monitor = Some((0, 0, 1920, 1080));
    assert_eq!(
        alkalmazott_asztallal(
            ertelmez(
                Some("100"),
                Some("50"),
                Some("99999"),
                Some("700"),
                Some("false")
            ),
            egy_monitor
        ),
        ["meretez 1920x700", "helyez 100,50"]
    );
    assert_eq!(
        alkalmazott_asztallal(
            ertelmez(
                Some("100"),
                Some("50"),
                Some("20000"),
                Some("15000"),
                Some("false")
            ),
            egy_monitor
        ),
        ["meretez 1920x1080", "helyez 100,50"]
    );
}

#[test]
fn a_minimumnal_keskenyebb_mentett_meret_a_minimumra_emelkedik() {
    assert_eq!(
        alkalmazott(ertelmez(None, None, Some("300"), Some("250"), None)),
        ["meretez 1013x250"]
    );
}

#[test]
fn bal_oldali_monitorra_mentett_negativ_hely_a_mentesben_marad() {
    let valtozasok = mentendo(&HamisAblak {
        hely: Some((-1500, -300)),
        ..ablak()
    });
    assert_eq!(
        valtozasok,
        [
            (KULCS_MAXIMALIZALT, TaroltErtek::Logikai(false)),
            (KULCS_SZELESSEG, szoveg(1100)),
            (KULCS_MAGASSAG, szoveg(760)),
            (KULCS_X, szoveg(-1500)),
            (KULCS_Y, szoveg(-300)),
        ]
    );
}

#[test]
fn a_nulla_nulla_hely_mentodik_ha_ismert() {
    let valtozasok = mentendo(&HamisAblak {
        hely: Some((0, 0)),
        ..ablak()
    });
    assert_eq!(
        valtozasok,
        [
            (KULCS_MAXIMALIZALT, TaroltErtek::Logikai(false)),
            (KULCS_SZELESSEG, szoveg(1100)),
            (KULCS_MAGASSAG, szoveg(760)),
            (KULCS_X, szoveg(0)),
            (KULCS_Y, szoveg(0)),
        ]
    );
    assert_eq!(
        alkalmazott_asztallal(
            ertelmez(
                Some("0"),
                Some("0"),
                Some("1100"),
                Some("760"),
                Some("false")
            ),
            Some((0, 0, 1920, 1080))
        ),
        ["meretez 1100x760", "helyez 0,0"]
    );
}

#[test]
fn ismeretlen_hely_nem_irja_felul_a_mentett_helyet() {
    // Waylanden a winit nem ad ablakhelyet, ezért az előző mentett hely megmarad
    let kulcsok: Vec<&str> = mentendo(&HamisAblak {
        hely: None,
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
            hely: Some((-32000, -32000)),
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
fn a_lemezrol_olvasott_hely_es_meret_visszaall() -> Result<(), String> {
    let gyorstar = mappa("olvas")?;
    std::fs::write(
        gyorstar.join(BEALLITAS_FAJL),
        "window/x=9999\nwindow/y=9999\nwindow/physical-x=-120\nwindow/physical-y=45\nwindow/width=1280\nwindow/height=720\nwindow/maximized=false\n",
    )
    .map_err(|hiba| hiba.to_string())?;
    let mentett = olvas(&gyorstar);
    let _ = std::fs::remove_dir_all(&gyorstar);
    assert_eq!(
        alkalmazott_asztallal(mentett, Some((-1920, 0, 3840, 1080))),
        ["meretez 1280x720", "helyez -120,45"]
    );
    Ok(())
}

#[test]
fn lemezre_iras_es_ujraolvasas_ugyanoda_es_ugyanakkorara_all() -> Result<(), String> {
    let gyorstar = mappa("korbe")?;
    let iro = BeallitasIro::indit(gyorstar.clone());
    ment(
        &HamisAblak {
            hely: Some((0, 0)),
            meret: (1280, 720),
            ..ablak()
        },
        Some(&iro),
    );
    let fajl = std::fs::read_to_string(gyorstar.join(BEALLITAS_FAJL)).map_err(|h| h.to_string())?;
    assert!(fajl.contains("window/physical-x=0"), "{fajl}");
    assert!(fajl.contains("window/physical-y=0"), "{fajl}");
    let olvasas = olvasas_indit(&gyorstar);
    let ujra = olvasas
        .0
        .recv_timeout(HATTERVARAS_FELSO_KORLAT)
        .map_err(|h| h.to_string())?;
    let _teruletek = olvasas
        .1
        .recv_timeout(HATTERVARAS_FELSO_KORLAT)
        .map_err(|h| h.to_string())?;
    let _ = std::fs::remove_dir_all(&gyorstar);
    assert_eq!(
        alkalmazott_asztallal(ujra, Some((0, 0, 1920, 1080))),
        ["meretez 1280x720", "helyez 0,0"]
    );
    Ok(())
}

#[test]
fn a_keson_erkezo_olvasas_idozitobol_all_be() -> Result<(), String> {
    let (_ablak, app) = probaablak()?;
    let (ki, be) = mpsc::channel();
    let (terulet_ki, terulet_be) = mpsc::channel();
    let idozito = visszaallit(&app, Olvasas(be, terulet_be));
    assert!(idozito.is_some(), "a késő olvasásra időzítő vár");
    ki.send(ertelmez(None, None, Some("1100"), Some("760"), None))
        .map_err(|hiba| hiba.to_string())?;
    terulet_ki
        .send(Vec::new())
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

#[test]
fn a_legkisebb_ablakmagassag_nyitott_importpanelnel_a_picasapye() -> Result<(), String> {
    use crate::felulet_generalt::ImportalasAllapot;
    let (_ablak, app) = probaablak()?;
    let min_mag = |app: &AppWindow| {
        slint::platform::update_timers_and_animations();
        app.get_ablak_min_magassag() as i32
    };
    assert_eq!(min_mag(&app), 29);

    let import = app.global::<ImportalasAllapot>();
    import.set_nyitva(true);
    assert_eq!(min_mag(&app), 450);

    import.set_van_forras(true);
    import.set_beolvasas_fut(true);
    assert_eq!(min_mag(&app), 498);

    import.set_beolvasas_fut(false);
    assert_eq!(min_mag(&app), 475);

    import.set_van_hiba(true);
    assert_eq!(min_mag(&app), 475);

    import.set_van_hiba(false);
    import.set_talalt_db(2);
    import.set_masodpeldany_db(1);
    assert_eq!(min_mag(&app), 537);

    import.set_nyitva(false);
    assert_eq!(min_mag(&app), 29);

    // ha a néző korábban már megnyílt, az import bezárása után a néző minimuma marad
    app.set_nezo_nyitva(true);
    assert_eq!(min_mag(&app), 429);
    app.set_nezo_nyitva(false);
    import.set_nyitva(true);
    assert_eq!(min_mag(&app), 537);
    import.set_nyitva(false);
    assert_eq!(min_mag(&app), 429);
    Ok(())
}

#[test]
fn menubol_kilepve_a_nulla_nulla_hely_is_mentodik() -> Result<(), String> {
    let gyorstar = mappa("menukilepes")?;
    let iro = BeallitasIro::indit(gyorstar.clone());
    let mentve = std::cell::Cell::new(false);
    ment_kilepes_elott(
        &HamisAblak {
            hely: Some((0, 0)),
            ..ablak()
        },
        &iro,
        &mentve,
    );
    assert!(mentve.get());
    iro.kivar();
    let fajl = std::fs::read_to_string(gyorstar.join(BEALLITAS_FAJL)).map_err(|h| h.to_string())?;
    let _ = std::fs::remove_dir_all(&gyorstar);
    assert!(fajl.contains("window/physical-x=0"), "{fajl}");
    assert!(fajl.contains("window/physical-y=0"), "{fajl}");
    Ok(())
}

#[test]
fn az_ablak_a_legkisebb_meret_ala_nem_allithato() -> Result<(), String> {
    let (_ablak, app) = probaablak()?;
    slint::platform::update_timers_and_animations();
    assert_eq!(app.get_ablak_min_szelesseg() as i32, LEGKISEBB_ABLAK.0);
    assert!(app.get_ablak_min_magassag() as i32 >= LEGKISEBB_ABLAK.1);
    for asztal in [None, Some((0, 0, 800, 600)), Some((0, 0, 1920, 1080))] {
        let hivasok = alkalmazott_asztallal(
            ertelmez(
                Some("0"),
                Some("0"),
                Some("300"),
                Some("250"),
                Some("false"),
            ),
            asztal,
        );
        assert_eq!(hivasok[0], "meretez 1013x250", "{asztal:?}");
    }
    Ok(())
}
