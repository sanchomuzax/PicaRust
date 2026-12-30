//! A jelszópárbeszéd (`CollectionPasswordDialog`) hibaüzenetének, fókuszának,
//! kezelőgombjainak és `lockHidden` zárási útjainak valódi kattintásos próbái (#461).

use std::time::{Duration, Instant};

use slint::ComponentHandle;

use super::{
    jelszo_gombra_kattint, mentes_megvarasa, proba, rejtett_menupont_kattintasa,
    touch_terulet_merettel, Proba, Torles,
};
use crate::beallitas_tar;
use crate::felulet_generalt::RejtettJelszoAllapot;
use crate::gyujtemeny_jelszo::{GyujtemenyAllapot, Jelszo, Lenyomat};

/// Valódi kattintás, amelynek el kell indítania a jelszó háttérellenőrzését. Csak a felületi
/// eseményt hajtja végre: a teljes ütem a gyors választ is feldolgozhatná, és akkor az indulás
/// már nem látszana (#1105).
pub(super) fn ellenorzest_indit_kattintassal(
    proba: &mut Proba,
    x: f32,
    y: f32,
) -> Result<(), String> {
    let ablak = proba.app.window();
    let position = slint::LogicalPosition::new(x, y);
    let button = slint::platform::PointerEventButton::Left;
    ablak.dispatch_event(slint::platform::WindowEvent::PointerMoved { position });
    ablak.dispatch_event(slint::platform::WindowEvent::PointerPressed { position, button });
    ablak.dispatch_event(slint::platform::WindowEvent::PointerReleased { position, button });
    proba.kezelo.feluleti_esemenyek(&proba.app);
    if proba.app.global::<RejtettJelszoAllapot>().get_folyamatban() {
        return Ok(());
    }
    Err("a valódi kattintás nem indította el a jelszó ellenőrzését".to_owned())
}

pub(super) fn jelszo_ellenorzes_megvarasa(proba: &mut Proba) -> Result<(), String> {
    let hatarido = Instant::now() + Duration::from_secs(20);
    let felulet = proba.app.global::<RejtettJelszoAllapot>();
    while felulet.get_folyamatban() {
        if Instant::now() >= hatarido {
            return Err("a jelszó ellenőrzése nem fejeződött be".to_owned());
        }
        std::thread::sleep(Duration::from_millis(20));
        proba.kezelo.utem(&proba.app);
    }
    Ok(())
}

pub(super) fn jelszo_csere_gombra_kattint(proba: &mut Proba) -> Result<(), String> {
    let (x, y, szel, mag) = touch_terulet_merettel(proba, 191.0, 29.0)
        .ok_or("hiányzik a Jelszó megadása/módosítása gomb")?;
    proba.kattint(x + szel / 2.0, y + mag / 2.0, &[]);
    Ok(())
}

pub(super) fn jelszo_torles_gombra_kattint(proba: &mut Proba) -> Result<(), String> {
    let (x, y, szel, mag) =
        touch_terulet_merettel(proba, 104.0, 29.0).ok_or("hiányzik a A jelszó törlése gomb")?;
    ellenorzest_indit_kattintassal(proba, x + szel / 2.0, y + mag / 2.0)
}

fn gepel_szoveget(proba: &mut Proba, szoveg: &str) {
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

pub(super) fn modvaltas_megvarasa(proba: &mut Proba, vart_mod: &str) -> Result<(), String> {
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
fn a_jelszoablak_pipaja_kattintasra_erosebb_lenyomatot_ment() -> Result<(), String> {
    let (mut proba, gyoker) = super::proba_magassag(680)?;
    let _tak = Torles(&gyoker);
    super::jelszo_menuk_felulet_tesztek::rejtett_csoport_elokeszites(&mut proba);
    super::jelszo_menuk_felulet_tesztek::jelszomenupont_kattintas_rejtett_fejlecrol(
        &mut proba,
    )?;
    {
        let felulet = proba.app.global::<RejtettJelszoAllapot>();
        assert!(felulet.get_nyitva());
        assert!(felulet.get_erosebb_latszik());
        assert!(!felulet.get_erosebb());
    }
    let (x, y, _, _) = touch_terulet_merettel(&proba, 390.0, 20.0)
        .ok_or("nem található a valódi Erősebb védelem jelölő területe")?;
    proba.kattint(x + 7.0, y + 10.0, &[]);
    assert!(
        proba.app.global::<RejtettJelszoAllapot>().get_erosebb(),
        "a valódi jelölőre kattintás nem váltott állapotot"
    );
    {
        let felulet = proba.app.global::<RejtettJelszoAllapot>();
        felulet.set_uj_jelszo("eros-jelszo".into());
        felulet.set_ellenorzes("eros-jelszo".into());
    }
    jelszo_gombra_kattint(&mut proba)?;
    jelszo_ellenorzes_megvarasa(&mut proba)?;
    let lenyomat = proba.kezelo.rejtett_jelszo.borrow().lenyomat.clone();
    assert!(lenyomat.erosebb_alaku(), "a jelölő állapota nem jutott el a mentésig");
    mentes_megvarasa(&proba);
    let mentett = beallitas_tar::beolvas(&gyoker);
    assert_eq!(
        mentett.rejtett_jelszo_lenyomat.as_deref(),
        Some(lenyomat.szoveg()),
        "a kattintott jelölő szerinti modern lenyomat nem mentődött"
    );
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
