use super::super::Proba;
use crate::{MenuAllapot, TulajdonsagAllapot};
use slint::platform::{Key, WindowEvent};
use slint::{ComponentHandle, Model, Rgb8Pixel};
use std::path::PathBuf;

#[test]
fn menu_es_fejlec_kattintas_nezo_alt_enter_nyitja_zarja_a_panelt() -> Result<(), String> {
    let mut proba = Proba::uj_gyorstarral(680, PathBuf::from(".tmp/905-fiok"))?;
    proba.kep_kattintas(0, &[])?;
    rajzol(&mut proba);
    let teljes_racs = proba.app.get_racs_szelesseg();

    proba.menupont_kattintas("menuView", "menuViewProperties")?;
    assert!(proba.app.global::<TulajdonsagAllapot>().get_nyitva());
    rajzol(&mut proba);
    assert_eq!(
        proba.app.get_racs_szelesseg(),
        teljes_racs - 280.0,
        "a PicasaPy-ban a rács a fiók mellé húzódik össze, nem alá"
    );

    let felso = proba.app.global::<MenuAllapot>().get_magassag() + 35.0;
    proba.kattint(987.0, felso + 15.0, &[]);
    assert!(!proba.app.global::<TulajdonsagAllapot>().get_nyitva());
    let (x, y) = proba.cella_kozepe(0)?;
    proba.dupla_kattintas(x, y);
    assert!(
        proba.app.get_nezo_nyitva(),
        "a valódi dupla kattintás nyissa meg a nézőt"
    );

    let teljes_kepterulet = proba.app.get_nezo_kepterulet_szel();
    alt_enter(&mut proba);
    assert!(proba.app.global::<TulajdonsagAllapot>().get_nyitva());
    assert_eq!(
        proba.app.get_nezo_kepterulet_szel(),
        teljes_kepterulet - 210.0,
        "a néző képterülete a 210 px-es panel mellé húzódik össze"
    );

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

// a sorok cseréje után a kirajzolás a Slint részleges rajzolójában pánikolt
#[test]
fn uj_sorok_kirajzolasa_a_nyitott_panelen_nem_panikol() -> Result<(), String> {
    let mut proba = Proba::uj_gyorstarral(680, PathBuf::from(".tmp/905-fiok"))?;
    proba.kep_kattintas(0, &[])?;
    proba.menupont_kattintas("menuView", "menuViewProperties")?;
    for kep in [0, 1, 0] {
        proba.kep_kattintas(kep, &[])?;
        // az első kirajzolás még az üres listát, a későbbiek a megérkezett sorokat látják
        for _ in 0..500 {
            rajzol(&mut proba);
            let panel = proba.app.global::<TulajdonsagAllapot>();
            if panel.get_sorok().row_count() > 0 {
                break;
            }
            std::thread::sleep(std::time::Duration::from_millis(10));
        }
        rajzol(&mut proba);
        let panel = proba.app.global::<TulajdonsagAllapot>();
        assert!(panel.get_sorok().row_count() > 0, "{kep}. kép: nincs sor");
    }
    Ok(())
}

fn rajzol(proba: &mut Proba) {
    proba.ablak.request_redraw();
    let mut puffer = vec![Rgb8Pixel::default(); 1000 * 680];
    proba.ablak.draw_if_needed(|rajzolo| {
        rajzolo.render(&mut puffer, 1000);
    });
    proba.kezelo.utem(&proba.app);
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
