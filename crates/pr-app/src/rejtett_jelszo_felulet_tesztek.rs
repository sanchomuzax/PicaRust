//! A jelszópárbeszéd (`CollectionPasswordDialog`) hibaüzenetének, fókuszának,
//! kezelőgombjainak és `lockHidden` zárási útjainak valódi kattintásos próbái (#461).

use std::time::{Duration, Instant};

use slint::platform::WindowEvent;
use slint::{ComponentHandle, Model};

use super::{
    jelszo_ellenorzes_megvarasa, jelszo_gombra_kattint, mentes_megvarasa, proba, proba_magassag,
    rejtett_menupont_kattintasa, touch_terulet_merettel, Torles,
};
use crate::beallitas_tar;
use crate::felulet_generalt::RejtettJelszoAllapot;
use crate::gyujtemeny_jelszo::{GyujtemenyAllapot, Jelszo, Lenyomat};

fn jelszo_csere_gombra_kattint(proba: &mut super::super::Proba) -> Result<(), String> {
    let (x, y, szel, mag) = touch_terulet_merettel(proba, 191.0, 29.0)
        .ok_or("hiányzik a Jelszó megadása/módosítása gomb")?;
    proba.kattint(x + szel / 2.0, y + mag / 2.0, &[]);
    Ok(())
}

fn jelszo_torles_gombra_kattint(proba: &mut super::super::Proba) -> Result<(), String> {
    let (x, y, szel, mag) =
        touch_terulet_merettel(proba, 104.0, 29.0).ok_or("hiányzik a A jelszó törlése gomb")?;
    proba.kattint(x + szel / 2.0, y + mag / 2.0, &[]);
    Ok(())
}

fn gepel_szoveget(proba: &mut super::super::Proba, szoveg: &str) {
    for ch in szoveg.chars() {
        let jel = ch.to_string();
        proba
            .app
            .window()
            .dispatch_event(slint::platform::WindowEvent::KeyPressed {
                text: jel.clone().into(),
            });
        proba
            .app
            .window()
            .dispatch_event(slint::platform::WindowEvent::KeyReleased { text: jel.into() });
    }
}

fn jelszo_kezelo_menupont_kattintas(
    proba: &mut super::super::Proba,
    menu: &str,
    azonosito: &str,
) -> Result<(), String> {
    proba.menupont_kattintas(menu, azonosito)?;
    jelszoablak_megvarasa(proba, azonosito)
}

fn jelszo_menupont_felirata(proba: &super::super::Proba, azonosito: &str) -> Option<String> {
    let menuk = proba.app.global::<crate::MenuAllapot>();
    menuk.get_panelek().iter().find_map(|panel| {
        panel
            .tetelek
            .iter()
            .find(|tetel| tetel.azonosito == azonosito)
            .map(|tetel| tetel.felirat.to_string())
    })
}

fn jelszoablak_megvarasa(proba: &mut super::super::Proba, azonosito: &str) -> Result<(), String> {
    let hatarido = Instant::now() + Duration::from_secs(3);
    loop {
        proba.kezelo.utem(&proba.app);
        proba.menut_rajzol();
        if proba.app.global::<RejtettJelszoAllapot>().get_nyitva() {
            return Ok(());
        }
        if Instant::now() >= hatarido {
            let nyitott_menu = proba.app.global::<crate::MenuAllapot>().get_nyitott();
            let uzemmod = proba
                .app
                .global::<RejtettJelszoAllapot>()
                .get_uzemmod()
                .to_string();
            return Err(format!(
                "a(z) {azonosito} menüpont nem nyitotta meg a jelszóablakot; nyitott menü: {nyitott_menu}, párbeszédmód: {uzemmod}"
            ));
        }
        std::thread::sleep(Duration::from_millis(20));
    }
}

fn jelszoablak_megse(proba: &mut super::super::Proba) -> Result<(), String> {
    proba.app.window().dispatch_event(WindowEvent::KeyPressed {
        text: slint::platform::Key::Escape.into(),
    });
    proba.app.window().dispatch_event(WindowEvent::KeyReleased {
        text: slint::platform::Key::Escape.into(),
    });
    proba.kezelo.utem(&proba.app);
    if proba.app.global::<RejtettJelszoAllapot>().get_nyitva() {
        return Err("a jelszóablak bezárási kérése nem zárta be az ablakot".to_owned());
    }
    Ok(())
}

fn modvaltas_megvarasa(proba: &mut super::super::Proba, vart_mod: &str) -> Result<(), String> {
    let hatarido = Instant::now() + Duration::from_secs(3);
    loop {
        proba.kezelo.utem(&proba.app);
        let kesz = {
            let felulet = proba.app.global::<RejtettJelszoAllapot>();
            !felulet.get_folyamatban()
                && (felulet.get_uzemmod().as_str() == vart_mod || !felulet.get_hiba().is_empty())
        };
        if kesz {
            slint::platform::update_timers_and_animations();
            proba.ablak.request_redraw();
            let meret = proba.ablak.size();
            let mut puffer =
                vec![slint::Rgb8Pixel::default(); meret.width as usize * meret.height as usize];
            proba.ablak.draw_if_needed(|rajzolo| {
                rajzolo.render(&mut puffer, meret.width as usize);
            });
            return Ok(());
        }
        if Instant::now() >= hatarido {
            return Err("a jelszópárbeszéd módváltása nem fejeződött be".to_owned());
        }
        std::thread::sleep(Duration::from_millis(20));
    }
}

#[test]
fn a_hibas_jelszo_piros_hibauzenetet_mutat_es_megtartja_a_fokuszat() -> Result<(), String> {
    let (mut proba, gyoker) = proba()?;
    let _tak = Torles(&gyoker);
    *proba.kezelo.rejtett_jelszo.borrow_mut() = GyujtemenyAllapot {
        lenyomat: Lenyomat::picasa(&Jelszo::uj("titok")),
        ..GyujtemenyAllapot::default()
    };

    rejtett_menupont_kattintasa(&mut proba)?;
    {
        let felulet = proba.app.global::<RejtettJelszoAllapot>();
        assert_eq!(felulet.get_uzemmod().as_str(), "manage");
        assert!(felulet.get_kezelo_gombok_latszanak());
        assert_eq!(felulet.get_hiba().as_str(), "");
        felulet.set_jelszo("hibas".into());
    }
    jelszo_gombra_kattint(&mut proba)?;
    jelszo_ellenorzes_megvarasa(&mut proba)?;

    {
        let felulet = proba.app.global::<RejtettJelszoAllapot>();
        assert!(felulet.get_nyitva());
        assert!(!felulet.get_rejtettek_latszanak());
        assert_eq!(felulet.get_jelszo().as_str(), "");
        assert_eq!(felulet.get_hiba().as_str(), "Adjon meg érvényes jelszót.");
    }

    gepel_szoveget(&mut proba, "x");
    let felulet = proba.app.global::<RejtettJelszoAllapot>();
    assert_eq!(
        felulet.get_jelszo().as_str(),
        "x",
        "hibás jelszó után a fókusz nem maradt a jelszómezőben"
    );
    assert_eq!(
        felulet.get_hiba().as_str(),
        "",
        "új begépelésre a hibaüzenetnek el kell tűnnie"
    );
    Ok(())
}

#[test]
fn a_nezet_menubol_valodi_kattintasra_eloszor_beallitoablak_nyilik() -> Result<(), String> {
    let (mut proba, gyoker) = proba()?;
    let _tak = Torles(&gyoker);
    assert!(!proba.kezelo.rejtett_jelszo.borrow().van_jelszo());
    let nezeti_felirat = jelszo_menupont_felirata(&proba, "menuViewHiddenPassword")
        .ok_or("hiányzik a Nézet menü jelszókezelője")?;
    assert_eq!(nezeti_felirat, "Jelszó megadása/módosítása...");
    jelszo_kezelo_menupont_kattintas(&mut proba, "menuView", "menuViewHiddenPassword")?;

    {
        let felulet = proba.app.global::<RejtettJelszoAllapot>();
        assert_eq!(felulet.get_uzemmod().as_str(), "set");
        assert_eq!(felulet.get_cim().as_str(), "Jelszó megadása");
        assert!(felulet.get_uj_latszik());
        assert!(!felulet.get_jelenlegi_latszik());
        felulet.set_uj_jelszo("titok".into());
        felulet.set_ellenorzes("titok".into());
    }
    jelszo_gombra_kattint(&mut proba)?;
    jelszo_ellenorzes_megvarasa(&mut proba)?;
    assert!(!proba.app.global::<RejtettJelszoAllapot>().get_nyitva());
    let lenyomat = proba
        .kezelo
        .rejtett_jelszo
        .borrow()
        .lenyomat
        .szoveg()
        .to_owned();
    assert!(
        !lenyomat.is_empty(),
        "a beállítás nem készített jelszólenyomatot"
    );
    mentes_megvarasa(&proba);
    assert_eq!(
        beallitas_tar::beolvas(&gyoker)
            .rejtett_jelszo_lenyomat
            .as_deref(),
        Some(lenyomat.as_str()),
        "az új jelszó lenyomata nem került a beállításokba"
    );
    Ok(())
}

fn elso_jelszoablak_magassagon(magassag: u32) -> Result<(), String> {
    let (mut proba, gyoker) = proba_magassag(magassag)?;
    let _tak = Torles(&gyoker);
    jelszo_kezelo_menupont_kattintas(&mut proba, "menuView", "menuViewHiddenPassword")?;
    let felulet = proba.app.global::<RejtettJelszoAllapot>();
    assert_eq!(felulet.get_uzemmod().as_str(), "set");
    assert_eq!(felulet.get_cim().as_str(), "Jelszó megadása");
    jelszoablak_megse(&mut proba)
}

#[test]
fn a_nezet_jelszoablaka_675_magassagon_is_mukodik() -> Result<(), String> {
    elso_jelszoablak_magassagon(675)
}

#[test]
fn a_nezet_jelszoablaka_685_magassagon_is_mukodik() -> Result<(), String> {
    elso_jelszoablak_magassagon(685)
}

#[test]
fn a_feloldott_jelszo_modosithato_a_kezeloablakbol_jelenlegi_jelszo_nelkul() -> Result<(), String> {
    let (mut proba, gyoker) = proba()?;
    let _tak = Torles(&gyoker);
    *proba.kezelo.rejtett_jelszo.borrow_mut() = GyujtemenyAllapot {
        lenyomat: Lenyomat::picasa(&Jelszo::uj("titok")),
        feloldva: true,
        ..GyujtemenyAllapot::default()
    };
    jelszo_kezelo_menupont_kattintas(&mut proba, "menuView", "menuViewHiddenPassword")?;
    jelszo_csere_gombra_kattint(&mut proba)?;
    modvaltas_megvarasa(&mut proba, "change")?;
    {
        let felulet = proba.app.global::<RejtettJelszoAllapot>();
        assert_eq!(felulet.get_uzemmod().as_str(), "change");
        assert!(!felulet.get_jelenlegi_latszik());
        felulet.set_uj_jelszo("ujtitok".into());
        felulet.set_ellenorzes("ujtitok".into());
    }
    jelszo_gombra_kattint(&mut proba)?;
    jelszo_ellenorzes_megvarasa(&mut proba)?;
    assert_eq!(
        proba.kezelo.rejtett_jelszo.borrow().lenyomat.szoveg(),
        Lenyomat::picasa(&Jelszo::uj("ujtitok")).szoveg()
    );
    Ok(())
}

#[test]
fn a_feloldott_jelszo_torolheto_a_kezeloablakbol_jelenlegi_jelszo_nelkul() -> Result<(), String> {
    let (mut proba, gyoker) = proba()?;
    let _tak = Torles(&gyoker);
    *proba.kezelo.rejtett_jelszo.borrow_mut() = GyujtemenyAllapot {
        lenyomat: Lenyomat::picasa(&Jelszo::uj("titok")),
        feloldva: true,
        ..GyujtemenyAllapot::default()
    };
    jelszo_kezelo_menupont_kattintas(&mut proba, "menuView", "menuViewHiddenPassword")?;
    jelszo_torles_gombra_kattint(&mut proba)?;
    jelszo_ellenorzes_megvarasa(&mut proba)?;
    assert!(!proba.kezelo.rejtett_jelszo.borrow().van_jelszo());
    assert!(!proba.app.global::<RejtettJelszoAllapot>().get_nyitva());
    Ok(())
}

#[test]
fn a_hibas_jelszo_hibauzenete_a_picasapy_piros_szinet_hasznalja() -> Result<(), String> {
    let forras = include_str!("../ui/rejtett_jelszo.slint");
    let (_, maradek) = forras
        .split_once("// Hibás jelszó (`collectionPasswordError`)")
        .ok_or_else(|| "hiányzik a hibás jelszó üzenete".to_owned())?;
    let (hiba, _) = maradek
        .split_once("// Erősebb védelem")
        .ok_or_else(|| "nem zárul a hibás jelszó elem".to_owned())?;
    assert!(
        hiba.contains("color: #e04a3f;"),
        "a hibás jelszó üzenetének színe kövesse a PicasaPy piros színét"
    );
    Ok(())
}

#[test]
fn a_jelszo_cserese_a_kezelomodbol_menti_a_lenyomatot_es_zar() -> Result<(), String> {
    let (mut proba, gyoker) = proba()?;
    let _tak = Torles(&gyoker);
    let regi = Lenyomat::picasa(&Jelszo::uj("titok"));
    std::fs::write(
        gyoker.join(beallitas_tar::BEALLITAS_FAJL),
        format!(
            "view/showHidden=true\nview/hiddenPasswordHash={}\n",
            regi.szoveg()
        ),
    )
    .map_err(|hiba| hiba.to_string())?;
    let indulo = crate::munkasok::InduloBeallitas {
        tarolt: beallitas_tar::beolvas(&gyoker),
        ..crate::munkasok::InduloBeallitas::default()
    };
    crate::felulet::racs_felulet::alkalmaz_indulo_beallitas(&mut proba.kezelo, &proba.app, indulo);

    rejtett_menupont_kattintasa(&mut proba)?;
    assert!(proba.app.global::<RejtettJelszoAllapot>().get_nyitva());

    // Üres jelenlegivel a módosítás gomb nem vált módot és nem ír hibát (PicasaPy).
    jelszo_csere_gombra_kattint(&mut proba)?;
    proba.kezelo.utem(&proba.app);
    {
        let felulet = proba.app.global::<RejtettJelszoAllapot>();
        assert_eq!(felulet.get_uzemmod().as_str(), "manage");
        assert_eq!(felulet.get_hiba().as_str(), "");
        felulet.set_jelszo("hibas".into());
    }

    // Rossz jelenlegivel marad kezelőmódban, és piros hibaüzenetet mutat.
    jelszo_csere_gombra_kattint(&mut proba)?;
    modvaltas_megvarasa(&mut proba, "change")?;
    {
        let felulet = proba.app.global::<RejtettJelszoAllapot>();
        assert_eq!(felulet.get_uzemmod().as_str(), "manage");
        assert_eq!(felulet.get_hiba().as_str(), "Adjon meg érvényes jelszót.");
        felulet.set_jelszo("titok".into());
    }

    // Helyes jelenlegivel cseremódba lép, és az új jelszó mező kap fókuszt.
    jelszo_csere_gombra_kattint(&mut proba)?;
    modvaltas_megvarasa(&mut proba, "change")?;
    {
        let felulet = proba.app.global::<RejtettJelszoAllapot>();
        assert_eq!(felulet.get_uzemmod().as_str(), "change");
        assert!(felulet.get_uj_latszik());
        assert!(!felulet.get_kezelo_gombok_latszanak());
        assert!(felulet.get_erosebb_latszik());
        assert_eq!(felulet.get_hiba().as_str(), "");
    }

    gepel_szoveget(&mut proba, "u");
    {
        let felulet = proba.app.global::<RejtettJelszoAllapot>();
        assert_eq!(
            felulet.get_uj_jelszo().as_str(),
            "u",
            "cseremódba lépve nem az új jelszó mező kapta a fókuszt"
        );
        felulet.set_uj_jelszo("ujtitok".into());
        felulet.set_ellenorzes("ujtitok".into());
    }
    jelszo_gombra_kattint(&mut proba)?;
    jelszo_ellenorzes_megvarasa(&mut proba)?;

    {
        let felulet = proba.app.global::<RejtettJelszoAllapot>();
        assert!(!felulet.get_nyitva());
        assert!(!felulet.get_rejtettek_latszanak());
    }
    assert!(!proba.kezelo.rejtett_jelszo.borrow().feloldva);
    let uj_lenyomat = Lenyomat::picasa(&Jelszo::uj("ujtitok"));
    assert_eq!(
        proba.kezelo.rejtett_jelszo.borrow().lenyomat.szoveg(),
        uj_lenyomat.szoveg()
    );
    mentes_megvarasa(&proba);
    let mentett = beallitas_tar::beolvas(&gyoker);
    assert_eq!(
        mentett.rejtett_jelszo_lenyomat.as_deref(),
        Some(uj_lenyomat.szoveg()),
        "a csere nem mentette el az új lenyomatot"
    );
    assert_eq!(
        mentett.rejtettek_latszanak.as_deref(),
        Some("false"),
        "a jelszó cseréje nem hívta a lockHidden zárást"
    );

    // Az új jelszóval nyitható, a régivel elutasítva.
    rejtett_menupont_kattintasa(&mut proba)?;
    {
        let felulet = proba.app.global::<RejtettJelszoAllapot>();
        assert!(felulet.get_nyitva());
        felulet.set_jelszo("titok".into());
    }
    jelszo_gombra_kattint(&mut proba)?;
    jelszo_ellenorzes_megvarasa(&mut proba)?;
    {
        let felulet = proba.app.global::<RejtettJelszoAllapot>();
        assert!(felulet.get_nyitva());
        felulet.set_jelszo("ujtitok".into());
    }
    jelszo_gombra_kattint(&mut proba)?;
    jelszo_ellenorzes_megvarasa(&mut proba)?;
    let felulet = proba.app.global::<RejtettJelszoAllapot>();
    assert!(!felulet.get_nyitva());
    assert!(felulet.get_rejtettek_latszanak());
    Ok(())
}

#[test]
fn a_jelszo_torlese_a_kezelomodbol_torli_a_lenyomatot_es_zar() -> Result<(), String> {
    let (mut proba, gyoker) = proba()?;
    let _tak = Torles(&gyoker);
    let lenyomat = Lenyomat::picasa(&Jelszo::uj("titok"));
    std::fs::write(
        gyoker.join(beallitas_tar::BEALLITAS_FAJL),
        format!(
            "view/showHidden=true\nview/hiddenPasswordHash={}\n",
            lenyomat.szoveg()
        ),
    )
    .map_err(|hiba| hiba.to_string())?;
    let indulo = crate::munkasok::InduloBeallitas {
        tarolt: beallitas_tar::beolvas(&gyoker),
        ..crate::munkasok::InduloBeallitas::default()
    };
    crate::felulet::racs_felulet::alkalmaz_indulo_beallitas(&mut proba.kezelo, &proba.app, indulo);

    rejtett_menupont_kattintasa(&mut proba)?;
    {
        let felulet = proba.app.global::<RejtettJelszoAllapot>();
        assert!(felulet.get_nyitva());
        felulet.set_jelszo("hibas".into());
    }
    jelszo_torles_gombra_kattint(&mut proba)?;
    jelszo_ellenorzes_megvarasa(&mut proba)?;
    {
        let felulet = proba.app.global::<RejtettJelszoAllapot>();
        assert!(felulet.get_nyitva());
        assert_eq!(felulet.get_hiba().as_str(), "Adjon meg érvényes jelszót.");
        assert_eq!(felulet.get_jelszo().as_str(), "");
        felulet.set_jelszo("titok".into());
    }
    jelszo_torles_gombra_kattint(&mut proba)?;
    jelszo_ellenorzes_megvarasa(&mut proba)?;

    {
        let felulet = proba.app.global::<RejtettJelszoAllapot>();
        assert!(!felulet.get_nyitva());
        assert!(!felulet.get_rejtettek_latszanak());
    }
    assert!(!proba.kezelo.rejtett_jelszo.borrow().van_jelszo());
    mentes_megvarasa(&proba);
    let mentett = beallitas_tar::beolvas(&gyoker);
    assert_eq!(
        mentett.rejtett_jelszo_lenyomat, None,
        "a törlés nem távolította el a tárolt lenyomatot"
    );
    assert_eq!(
        mentett.rejtettek_latszanak.as_deref(),
        Some("false"),
        "a jelszó törlése nem hívta a lockHidden zárást"
    );

    // Törlés után a következő menükattintás jelszóablak nélkül bekapcsolja a rejtetteket.
    rejtett_menupont_kattintasa(&mut proba)?;
    let felulet = proba.app.global::<RejtettJelszoAllapot>();
    assert!(!felulet.get_nyitva());
    assert!(felulet.get_rejtettek_latszanak());
    Ok(())
}

#[test]
fn a_megse_folyamat_kozben_hatastalan_es_az_ures_enter_nem_kuld_be() -> Result<(), String> {
    let (mut proba, gyoker) = proba()?;
    let _tak = Torles(&gyoker);
    *proba.kezelo.rejtett_jelszo.borrow_mut() = GyujtemenyAllapot {
        lenyomat: Lenyomat::picasa(&Jelszo::uj("titok")),
        ..GyujtemenyAllapot::default()
    };

    rejtett_menupont_kattintasa(&mut proba)?;
    jelszo_csere_gombra_kattint(&mut proba)?;

    // Üres mezőből az Enter nem indít beküldést.
    proba
        .app
        .window()
        .dispatch_event(slint::platform::WindowEvent::KeyPressed { text: "\n".into() });
    proba
        .app
        .window()
        .dispatch_event(slint::platform::WindowEvent::KeyReleased { text: "\n".into() });
    proba.kezelo.utem(&proba.app);
    {
        let felulet = proba.app.global::<RejtettJelszoAllapot>();
        assert!(!felulet.get_folyamatban());
        assert!(felulet.get_nyitva());
        assert_eq!(felulet.get_hiba().as_str(), "");
        felulet.set_folyamatban(true);
    }

    // Folyamat közben az Esc nem zárja be a párbeszédet.
    proba
        .app
        .window()
        .dispatch_event(slint::platform::WindowEvent::KeyPressed {
            text: slint::platform::Key::Escape.into(),
        });
    proba
        .app
        .window()
        .dispatch_event(slint::platform::WindowEvent::KeyReleased {
            text: slint::platform::Key::Escape.into(),
        });
    proba.kezelo.utem(&proba.app);
    assert!(proba.app.global::<RejtettJelszoAllapot>().get_nyitva());
    Ok(())
}

#[test]
fn a_jelszokapu_a_helytelent_elutasitja_es_kikapcsolas_utan_feloldva_marad() -> Result<(), String> {
    let (mut proba, gyoker) = proba()?;
    let _tak = Torles(&gyoker);
    *proba.kezelo.rejtett_jelszo.borrow_mut() = GyujtemenyAllapot {
        lenyomat: Lenyomat::picasa(&Jelszo::uj("titok")),
        ..GyujtemenyAllapot::default()
    };

    for (index, magassag) in [675, 680, 685].into_iter().enumerate() {
        if index > 0 {
            proba.kezelo.rejtett_jelszo.borrow_mut().feloldva = false;
            crate::felulet::rejtett_kepek_felulet::indulo_beallitas(
                &mut proba.kezelo,
                &proba.app,
                (Some("false".to_owned()), None),
            );
        }
        proba
            .ablak
            .set_size(slint::PhysicalSize::new(1000, magassag));
        rejtett_menupont_kattintasa(&mut proba)?;
        assert!(
            proba.app.global::<RejtettJelszoAllapot>().get_nyitva(),
            "jelszó nélkül a kapu nem nyílt meg"
        );
        assert_eq!(proba.kezelo.allapot.borrow().lathato_db(), 5);

        proba
            .app
            .global::<RejtettJelszoAllapot>()
            .set_jelszo("hibas".into());
        jelszo_gombra_kattint(&mut proba)?;
        jelszo_ellenorzes_megvarasa(&mut proba)?;
        assert!(
            proba.app.global::<RejtettJelszoAllapot>().get_nyitva(),
            "a hibás jelszó bezárta a kaput"
        );
        assert!(!proba
            .app
            .global::<RejtettJelszoAllapot>()
            .get_rejtettek_latszanak());
        assert_eq!(proba.kezelo.allapot.borrow().lathato_db(), 5);

        proba
            .app
            .global::<RejtettJelszoAllapot>()
            .set_jelszo("titok".into());
        jelszo_gombra_kattint(&mut proba)?;
        jelszo_ellenorzes_megvarasa(&mut proba)?;
        assert!(
            !proba.app.global::<RejtettJelszoAllapot>().get_nyitva(),
            "a helyes jelszó nem zárta be a kaput"
        );
        assert!(proba
            .app
            .global::<RejtettJelszoAllapot>()
            .get_rejtettek_latszanak());
        assert_eq!(proba.kezelo.allapot.borrow().lathato_db(), 6);
        mentes_megvarasa(&proba);

        rejtett_menupont_kattintasa(&mut proba)?;
        assert!(!proba
            .app
            .global::<RejtettJelszoAllapot>()
            .get_rejtettek_latszanak());
        assert!(
            proba.kezelo.rejtett_jelszo.borrow().feloldva,
            "a kikapcsolás a PicasaPy-tól eltérően visszazárta a jelszót"
        );
        mentes_megvarasa(&proba);
        assert_eq!(
            beallitas_tar::beolvas(&gyoker)
                .rejtettek_latszanak
                .as_deref(),
            Some("false")
        );

        rejtett_menupont_kattintasa(&mut proba)?;
        assert!(proba
            .app
            .global::<RejtettJelszoAllapot>()
            .get_rejtettek_latszanak());
        assert!(
            !proba.app.global::<RejtettJelszoAllapot>().get_nyitva(),
            "a már feloldott jelszót újra kérte"
        );
        rejtett_menupont_kattintasa(&mut proba)?;
    }
    Ok(())
}
