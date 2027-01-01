use super::tesztek::{ablak, alkalmazott_kijelzokkel, kijelzo, mappa, HamisAblak};
use super::*;
use crate::beallitas_tar::BEALLITAS_FAJL;

#[test]
fn kijelzohataron_es_atnyulo_ablaknal_nincs_ugras() {
    let ketto = vec![
        kijelzo((0, 0), (1920, 1080), 1.0),
        kijelzo((1920, 0), (1920, 1080), 1.0),
    ];
    assert_eq!(
        cel_kijelzo((1920, 0), &ketto).map(|k| k.hely),
        Some((1920, 0))
    );
    let mentett = |x, szel| ertelmez(Some(x), Some("100"), Some(szel), Some("800"), Some("false"));
    assert_eq!(
        alkalmazott_kijelzokkel(mentett("1920", "1200"), ketto.clone()),
        ["meretez 1200x800", "helyez 1920,100"]
    );
    assert_eq!(
        cel_kijelzo((1913, 100), &ketto).map(|k| k.hely),
        Some((1920, 0))
    );
    assert_eq!(
        alkalmazott_kijelzokkel(mentett("1913", "1200"), ketto.clone()),
        ["meretez 1200x800", "helyez 1913,100"]
    );
    assert_eq!(
        alkalmazott_kijelzokkel(mentett("1000", "2500"), ketto.clone()),
        ["meretez 2500x800", "helyez 1000,100"]
    );
    assert_eq!(
        alkalmazott_kijelzokkel(mentett("1900", "1200"), ketto),
        ["meretez 1200x800", "helyez 1900,100"]
    );
    let res = vec![
        kijelzo((0, 0), (1920, 1080), 1.0),
        kijelzo((0, 1400), (1920, 1080), 1.0),
    ];
    assert_eq!(
        alkalmazott_kijelzokkel(
            ertelmez(
                Some("100"),
                Some("1200"),
                Some("1200"),
                Some("800"),
                Some("false")
            ),
            res
        ),
        ["meretez 1200x800", "helyez 100,1032"]
    );
    let bal = vec![
        kijelzo((-3840, 0), (3840, 2160), 2.0),
        kijelzo((0, 0), (1920, 1080), 1.0),
    ];
    assert_eq!(cel_kijelzo((0, 0), &bal).map(|k| k.hely), Some((0, 0)));
    assert_eq!(
        alkalmazott_kijelzokkel(
            ertelmez(
                Some("0"),
                Some("0"),
                Some("1100"),
                Some("760"),
                Some("false")
            ),
            bal
        ),
        ["meretez 1100x760", "helyez 0,0"]
    );
}

#[test]
fn a_kesoi_teruletvalasz_csak_kivul_eso_helyet_igazit() {
    let mut egy = kijelzo((0, 0), (1920, 1080), 1.0);
    egy.hasznalhato = Some((0, 0, 1920, 1040));
    let eset = |hely: (i32, i32), mentett: Mentett, nagyra: bool, alkalmazott: (i32, i32)| {
        let ablak = HamisAblak {
            hely: Some(hely),
            meret: mentett.meret.unwrap_or((1100, 760)),
            kijelzok: vec![egy],
            nagyra_nyitott: nagyra,
            ..ablak()
        };
        kesoi_igazitas(
            &ablak,
            mentett,
            LEGKISEBB_ABLAK,
            &ablak.kijelzok.clone(),
            Some(alkalmazott),
            mentett.meret,
        );
        ablak.hivasok.into_inner()
    };
    let bent = ertelmez(
        Some("100"),
        Some("50"),
        Some("1200"),
        Some("800"),
        Some("false"),
    );
    assert_eq!(
        eset((100, 50), bent, false, (100, 50)),
        Vec::<String>::new()
    );
    let kint = ertelmez(
        Some("100"),
        Some("1020"),
        Some("1200"),
        Some("1060"),
        Some("false"),
    );
    assert_eq!(
        eset((100, 1020), kint, false, (100, 1020)),
        ["meretez 1200x1040", "helyez 100,992"]
    );
    assert_eq!(
        eset((100, 1020), kint, true, (100, 1020)),
        Vec::<String>::new()
    );
    assert_eq!(
        eset((300, 50), kint, false, (100, 1020)),
        Vec::<String>::new()
    );
    // a felhasználó közben átméretezett: a terület késői adata a méretét nem
    // írja felül, csak a kívül eső helyet igazítja a jelenlegi szélességgel
    let atmeretezett = HamisAblak {
        hely: Some((100, 1020)),
        meret: (1150, 700),
        kijelzok: vec![egy],
        ..ablak()
    };
    kesoi_igazitas(
        &atmeretezett,
        kint,
        LEGKISEBB_ABLAK,
        &atmeretezett.kijelzok.clone(),
        Some((100, 1020)),
        Some((1200, 1060)),
    );
    assert_eq!(*atmeretezett.hivasok.borrow(), ["helyez 100,992"]);
}

#[test]
fn a_regi_logikai_helykulcs_atalakulva_all_vissza() -> Result<(), String> {
    let gyorstar = mappa("regikulcs")?;
    std::fs::write(
        gyorstar.join(BEALLITAS_FAJL),
        "window/x=600\nwindow/y=300\nwindow/width=1280\nwindow/height=720\nwindow/maximized=false\n",
    )
    .map_err(|hiba| hiba.to_string())?;
    let mentett = olvas(&gyorstar);
    let _ = std::fs::remove_dir_all(&gyorstar);
    assert_eq!(mentett.regi_hely, Some((600, 300)));
    let kijelzok = vec![kijelzo((0, 0), (3840, 2160), 2.0)];
    assert_eq!(
        alkalmazott_kijelzokkel(mentett, kijelzok),
        ["meretez 1280x720", "helyez 1200,600"]
    );
    assert_eq!(helye(mentett, &[]), None);
    Ok(())
}

#[test]
fn mentett_hely_meret_nelkul_is_visszaall_es_a_minimum_emel() {
    let egy = vec![kijelzo((0, 0), (1920, 1080), 1.0)];
    let csak_hely = ertelmez(Some("100"), Some("50"), None, None, Some("false"));
    assert_eq!(
        alkalmazott_kijelzokkel(csak_hely, egy.clone()),
        ["helyez 100,50"]
    );
    // a jelenlegi méret a minimum alatt van: induláskor a minimumra emelkedik
    let kicsi = HamisAblak {
        meret: (800, 500),
        kijelzok: egy,
        ..ablak()
    };
    alkalmaz(&kicsi, csak_hely);
    assert_eq!(
        *kicsi.hivasok.borrow(),
        ["meretez 1013x500", "helyez 100,50"]
    );
    // a kijelzők listája nélkül a csak helyből álló mentés is vár, nem vész el
    let varo_ablak = ablak();
    let (varo, _, _) = elso_alkalmazas(&varo_ablak, csak_hely, LEGKISEBB_ABLAK, &[]);
    assert_eq!(varo, Some(csak_hely));
    assert_eq!(*varo_ablak.hivasok.borrow(), Vec::<String>::new());
}

#[test]
fn resben_levo_cimsor_a_kijelzore_huzodik() {
    // két kijelző között rés van; a 990-nél kezdődő címsor sávjából csak 10 képpont
    // esik a felső kijelzőre, a többi a résben van, ezért feljebb húzódik
    let res = vec![
        kijelzo((0, 0), (1920, 1000), 1.0),
        kijelzo((0, 1400), (1920, 1000), 1.0),
    ];
    let mentett = |y| {
        ertelmez(
            Some("100"),
            Some(y),
            Some("1200"),
            Some("800"),
            Some("false"),
        )
    };
    assert_eq!(
        alkalmazott_kijelzokkel(mentett("990"), res.clone()),
        ["meretez 1200x800", "helyez 100,952"]
    );
    // a teljes 48 képpontos címsor sávja kijelzőn van: a hely nem mozdul
    assert_eq!(
        alkalmazott_kijelzokkel(mentett("900"), res),
        ["meretez 1200x800", "helyez 100,900"]
    );
}

#[test]
fn linuxos_panel_terulete_a_munkateruletbol() {
    let munka = linux_panel::munkaterulet_a_kimenetbol(
        b"_NET_WORKAREA(CARDINAL) = 0, 32, 3840, 1048, 0, 32, 3840, 1048\n",
    );
    assert_eq!(munka, Some((0, 32, 3840, 1048)));
    let monitorok = linux_panel::monitorok_a_kimenetbol(
        b"Monitors: 2\n 0: +*DP-1 1920/527x1080/296+0+0  DP-1\n 1: +HDMI-1 1920/527x1080/296+1920+0  HDMI-1\n",
    );
    assert_eq!(monitorok, [(0, 0, 1920, 1080), (1920, 0, 1920, 1080)]);
    // a főkijelzőtől balra álló monitor negatív helyen van
    assert_eq!(
        linux_panel::monitorok_a_kimenetbol(b" 1: +HDMI-1 1920/527x1080/296+-1920+0  HDMI-1\n"),
        [(-1920, 0, 1920, 1080)]
    );
    let Some(munka) = munka else {
        return;
    };
    assert_eq!(
        linux_panel::linux_hasznalhato_teruletek(&monitorok, munka),
        [
            ((0, 0, 1920, 1080), (0, 32, 1920, 1048)),
            ((1920, 0, 1920, 1080), (1920, 32, 1920, 1048)),
        ]
    );
    // bal oldali panel: a használható terület a panel után kezdődik
    assert_eq!(
        linux_panel::linux_hasznalhato_teruletek(&[(0, 0, 1920, 1080)], (64, 0, 1856, 1080)),
        [((0, 0, 1920, 1080), (64, 0, 1856, 1080))]
    );
    assert_eq!(
        linux_panel::munkaterulet_a_kimenetbol(b"_NET_WORKAREA:  not found.\n"),
        None
    );
    // felső panel alatt a címsor nem kerülhet a panel alá
    let mut egy = kijelzo((0, 0), (1920, 1080), 1.0);
    egy.hasznalhato = Some((0, 32, 1920, 1048));
    assert_eq!(
        alkalmazott_kijelzokkel(
            ertelmez(
                Some("100"),
                Some("0"),
                Some("1200"),
                Some("800"),
                Some("false")
            ),
            vec![egy]
        ),
        ["meretez 1200x800", "helyez 100,32"]
    );
}

#[test]
fn a_keson_erkezo_kijelzo_nem_irja_felul_a_felhasznalo_atmeretezeset() {
    let mentett = ertelmez(
        Some("2100"),
        Some("50"),
        Some("1200"),
        Some("800"),
        Some("true"),
    );
    let kijelzok = vec![kijelzo((0, 0), (3840, 1080), 1.0)];
    // üres kijelző listánál a méret beáll, a hely és a nagyra nyitás vár
    let varo_ablak = ablak();
    let (varo, _, alkalmazott_meret) = elso_alkalmazas(&varo_ablak, mentett, LEGKISEBB_ABLAK, &[]);
    assert_eq!(varo, Some(mentett));
    assert_eq!(alkalmazott_meret, Some((1200, 800)));
    // a felhasználó a várakozás alatt átméretezett: a mérete megmarad, de a
    // mentett hely és a nagyra nyitott állapot ilyenkor is érvénybe lép
    let atmeretezett = HamisAblak {
        meret: (1150, 700),
        kijelzok: kijelzok.clone(),
        ..ablak()
    };
    let _ = kijelzo_megerkezett(
        &atmeretezett,
        mentett,
        LEGKISEBB_ABLAK,
        &kijelzok,
        alkalmazott_meret,
    );
    assert_eq!(
        *atmeretezett.hivasok.borrow(),
        ["helyez 2100,50", "nagyra_nyit"]
    );
    // beavatkozás nélkül a mentett hely és a nagyra nyitott állapot áll vissza
    let erintetlen = HamisAblak {
        meret: (1200, 800),
        kijelzok: kijelzok.clone(),
        ..ablak()
    };
    let _ = kijelzo_megerkezett(
        &erintetlen,
        mentett,
        LEGKISEBB_ABLAK,
        &kijelzok,
        alkalmazott_meret,
    );
    assert_eq!(
        *erintetlen.hivasok.borrow(),
        ["meretez 1200x800", "helyez 2100,50", "nagyra_nyit"]
    );
}

#[test]
fn ures_kijelzolistan_a_nagyra_nyitott_allapot_a_varakozas_vegen_is_megmarad() {
    let mentett = ertelmez(
        Some("2100"),
        Some("50"),
        Some("1200"),
        Some("800"),
        Some("true"),
    );
    // a kijelzők listája sosem érkezik meg: a nagyra nyitott állapot érvénybe lép
    let erintetlen = HamisAblak {
        meret: (1200, 800),
        ..ablak()
    };
    varakozas_vege(&erintetlen, mentett);
    assert_eq!(*erintetlen.hivasok.borrow(), ["nagyra_nyit"]);
    // a felhasználó közben átméretezett: a nagyra nyitott állapot így is érvénybe lép
    let atmeretezett = HamisAblak {
        meret: (1150, 700),
        ..ablak()
    };
    varakozas_vege(&atmeretezett, mentett);
    assert_eq!(*atmeretezett.hivasok.borrow(), ["nagyra_nyit"]);
    // mentett nagyra nyitás nélkül a várakozás vége nem változtat semmin
    let normal = Mentett {
        maximalizalt: false,
        ..mentett
    };
    varakozas_vege(&erintetlen, normal);
    assert_eq!(*erintetlen.hivasok.borrow(), ["nagyra_nyit"]);
}

/// Az időzítők léptetése a feltétel teljesüléséig; az eltelt idővel tér vissza.
fn pumpa(feltetel: &dyn Fn() -> bool, hatar: Duration) -> Duration {
    let kezd = std::time::Instant::now();
    while !feltetel() && kezd.elapsed() < hatar {
        std::thread::sleep(Duration::from_millis(20));
        slint::platform::update_timers_and_animations();
    }
    kezd.elapsed()
}

#[test]
fn a_kesoi_valasz_a_visszaallit_idozitojen_megy_vegig() -> Result<(), String> {
    use slint::ComponentHandle;
    // a mentett válasz a csatornán késve érkezik: a visszaallit időzítője alkalmazza
    let (_ablak, app) = crate::ures_allapot::tesztek::probaablak()?;
    app.window().set_size(slint::PhysicalSize::new(1000, 680));
    let (mentett_ki, mentett_be) = mpsc::channel();
    let (terulet_ki, terulet_be) = mpsc::channel();
    let _ = terulet_ki.send(Vec::new());
    let idozito = visszaallit(&app, Olvasas(mentett_be, terulet_be));
    assert!(idozito.is_some(), "a késői válasz időzítőt kér");
    mentett_ki
        .send(ertelmez(
            None,
            None,
            Some("1200"),
            Some("800"),
            Some("false"),
        ))
        .map_err(|hiba| hiba.to_string())?;
    pumpa(
        &|| app.window().size() == slint::PhysicalSize::new(1200, 800),
        Duration::from_secs(2),
    );
    assert_eq!(app.window().size(), slint::PhysicalSize::new(1200, 800));
    drop(idozito);
    Ok(())
}

/// Üres kijelzőlista: a méret azonnal beáll, a nagyra nyitás a várakozás végén, kb. 3 másodperc
/// alatt lép érvénybe. Külön próba, mert a próbaablak szálanként egyszer nyitható.
#[test]
fn az_ures_kijelzolista_a_visszaallit_idozitojen_megy_vegig() -> Result<(), String> {
    use slint::ComponentHandle;
    let (_ablak2, app2) = crate::ures_allapot::tesztek::probaablak()?;
    app2.window().set_maximized(false);
    app2.window().set_size(slint::PhysicalSize::new(1100, 760));
    let (mentett_ki2, mentett_be2) = mpsc::channel();
    let (terulet_ki2, terulet_be2) = mpsc::channel();
    let _ = terulet_ki2.send(Vec::new());
    mentett_ki2
        .send(ertelmez(
            Some("2100"),
            Some("50"),
            Some("1200"),
            Some("800"),
            Some("true"),
        ))
        .map_err(|hiba| hiba.to_string())?;
    let idozito2 = visszaallit(&app2, Olvasas(mentett_be2, terulet_be2));
    assert!(idozito2.is_some());
    assert_eq!(app2.window().size(), slint::PhysicalSize::new(1200, 800));
    assert!(
        !app2.window().is_maximized(),
        "a helyre várva még nem nagyra nyitott"
    );
    let eltelt = pumpa(&|| app2.window().is_maximized(), Duration::from_secs(5));
    assert!(app2.window().is_maximized(), "üres listánál is nagyra nyit");
    assert!(
        eltelt < Duration::from_secs(4),
        "a várakozás túl hosszú: {eltelt:?}"
    );
    Ok(())
}

#[test]
fn a_picasapy_hianyzo_esetei_is_vedettek() {
    let egy = vec![kijelzo((0, 0), (1920, 1080), 1.0)];
    // érvényes mentés változatlanul áll vissza, a minimumnál nagyobb méret is
    assert_eq!(
        alkalmazott_kijelzokkel(
            ertelmez(
                Some("60"),
                Some("40"),
                Some("1100"),
                Some("760"),
                Some("false")
            ),
            egy.clone()
        ),
        ["meretez 1100x760", "helyez 60,40"]
    );
    // minimum nélkül a régi viselkedés: a mentett méret változatlan
    assert_eq!(
        igazit_meret((958, 1120), Some((0, 0, 1920, 1200)), (0, 0)),
        Some((958, 1120))
    );
    // szűk asztalon a minimum nyer, a PicasaPy számaival
    assert_eq!(
        igazit_meret((700, 500), Some((0, 0, 800, 600)), (993, 419)),
        Some((993, 500))
    );
    // a hely igazítása a minimumra emelt mérettel számol
    assert_eq!(
        alkalmazott_kijelzokkel(
            ertelmez(
                Some("1900"),
                Some("100"),
                Some("300"),
                Some("500"),
                Some("false")
            ),
            egy
        ),
        ["meretez 1013x500", "helyez 1872,100"]
    );
    // lebontott beállításíróval a mentés csendben elmarad, nem dob
    ment(&ablak(), None);
}
