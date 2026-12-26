use super::super::Proba;
use crate::{MenuAllapot, TulajdonsagAllapot};
use slint::platform::{Key, WindowEvent};
use slint::{ComponentHandle, Model, Rgb8Pixel};
use std::path::PathBuf;

#[test]
fn menu_es_fejlec_kattintas_nezo_alt_enter_nyitja_zarja_a_panelt() -> Result<(), String> {
    let mut proba = Proba::uj_gyorstarral(680, PathBuf::from(".tmp/905-fiok"))?;
    proba.kep_kattintas(0, &[])?;

    proba.menupont_kattintas("menuView", "menuViewProperties")?;
    assert!(proba.app.global::<TulajdonsagAllapot>().get_nyitva());

    let felso = proba.app.global::<MenuAllapot>().get_magassag() + 35.0;
    proba.kattint(987.0, felso + 15.0, &[]);
    assert!(!proba.app.global::<TulajdonsagAllapot>().get_nyitva());
    let (x, y) = proba.cella_kozepe(0)?;
    proba.dupla_kattintas(x, y);
    assert!(
        proba.app.get_nezo_nyitva(),
        "a valódi dupla kattintás nyissa meg a nézőt"
    );

    alt_enter(&mut proba);
    assert!(proba.app.global::<TulajdonsagAllapot>().get_nyitva());

    let meret = proba.ablak.size();
    proba.ablak.request_redraw();
    let mut puffer = vec![Rgb8Pixel::default(); 1000 * meret.height as usize];
    proba.ablak.draw_if_needed(|rajzolo| {
        rajzolo.render(&mut puffer, 1000);
    });
    let panelen_kivuli_pont = puffer[80 * 1000 + 760];
    assert_ne!(
        panelen_kivuli_pont,
        Rgb8Pixel::new(243, 243, 243),
        "a 210 px-es nézőpanel bal széle x=790; x=760 a nézőterület része"
    );
    alt_enter(&mut proba);
    assert!(!proba.app.global::<TulajdonsagAllapot>().get_nyitva());
    Ok(())
}

#[test]
fn kijelolesvaltas_frissit_es_elavult_tulajdonsagot_elutasit() -> Result<(), String> {
    let mut proba = Proba::uj_gyorstarral(680, PathBuf::from(".tmp/905-fiok"))?;
    proba.kep_kattintas(0, &[])?;
    proba.menupont_kattintas("menuView", "menuViewProperties")?;
    assert_eq!(
        proba.app.global::<TulajdonsagAllapot>().get_fajl_cim(),
        "0.jpg tulajdonságai:"
    );

    proba.kep_kattintas(1, &[])?;
    proba.kezelo.utem(&proba.app);
    assert_eq!(
        proba.app.global::<TulajdonsagAllapot>().get_fajl_cim(),
        "1.jpg tulajdonságai:"
    );

    proba
        .kezelo
        .eredmeny_ki
        .send(crate::munkasok::Eredmeny::Tulajdonsagok {
            keres_id: 1,
            foto_ut: PathBuf::from("album/0.jpg"),
            sorok: vec![("Hely".to_owned(), "ELAVULT".to_owned())],
        })
        .map_err(|hiba| hiba.to_string())?;
    proba.kezelo.utem(&proba.app);
    assert_eq!(
        proba.app.global::<TulajdonsagAllapot>().get_fajl_cim(),
        "1.jpg tulajdonságai:"
    );
    assert!(!proba
        .app
        .global::<TulajdonsagAllapot>()
        .get_sorok()
        .iter()
        .any(|sor| sor.ertek == "ELAVULT"));
    Ok(())
}

fn alt_enter(proba: &mut Proba) {
    let ablak = proba.app.window();
    ablak.dispatch_event(WindowEvent::KeyPressed {
        text: Key::Alt.into(),
    });
    ablak.dispatch_event(WindowEvent::KeyPressed {
        text: Key::Return.into(),
    });
    ablak.dispatch_event(WindowEvent::KeyReleased {
        text: Key::Return.into(),
    });
    ablak.dispatch_event(WindowEvent::KeyReleased {
        text: Key::Alt.into(),
    });
    proba.kezelo.utem(&proba.app);
}
