//! A diavetítés Enter és Ctrl+R semlegessége (#7189) és a kurzor láthatósága (#6571) (#1115).

use slint::platform::{Key, WindowEvent};
use slint::{ComponentHandle, SharedString};

use super::*;

#[test]
fn a_diavetites_kozben_az_enter_es_a_ctrl_r_semleges_7189_1115() -> Result<(), String> {
    let pad = DiaPad::uj(3)?;
    pad.menubol_indit(2, "menuViewSlideshow")?;
    // A léptető időzítő valós időben jár: az alap 3 mp-nél lassabb gépen közben a kép nélküli
    // következő diára lépne. A leghosszabb időközzel a próba nem függ a gép sebességétől.
    pad.dia().invoke_ido_valtozott(20);
    let _ = pad.var();

    let elotte = pad.dia().get_aktualis_index();
    let nyitva_elotte = pad.dia().get_nyitva();
    let lejatszik_elotte = pad.dia().get_lejatszik();
    assert!(nyitva_elotte && lejatszik_elotte);

    let aszimmetrikus = Pixelek {
        szel: 8,
        mag: 4,
        rgb: (0..(8 * 4))
            .flat_map(|i| [(30 + i * 5) as u8, 120, 200])
            .collect(),
    };
    pad.kezelo.borrow_mut().kep_erkezett(
        &pad.proba.app,
        &PathBuf::from("keptar/nyar/kep-0.png"),
        1,
        Some(aszimmetrikus),
    );
    let elotte_kep = pad.dia().get_kep();
    let elotte_meret = elotte_kep.size();
    let elotte_pixelek = elotte_kep
        .to_rgb8()
        .ok_or("hiányzik a kiinduló diakép")?
        .as_bytes()
        .to_vec();
    assert_eq!((elotte_meret.width, elotte_meret.height), (8, 4));

    // Az Enter vetítés közben semleges: nem lép, nem szüneteltet, nem nyit nézőt.
    pad.billentyu("Enter")?;
    assert!(pad.dia().get_nyitva());
    assert!(pad.dia().get_lejatszik());
    assert!(!pad.proba.app.get_nezo_nyitva());
    assert_eq!(
        pad.dia().get_aktualis_index(),
        elotte,
        "az Enter vetítés közben nem léptethet képet"
    );

    // A Ctrl+R vetítés közben nem forgat és nem lép ki.
    let ablak = pad.proba.app.window();
    let ctrl: SharedString = Key::Control.into();
    ablak.dispatch_event(WindowEvent::KeyPressed { text: ctrl.clone() });
    pad.billentyu("r")?;
    ablak.dispatch_event(WindowEvent::KeyReleased { text: ctrl });
    let _ = pad.var();

    assert!(pad.dia().get_nyitva());
    assert!(pad.dia().get_lejatszik());
    assert_eq!(
        pad.dia().get_aktualis_index(),
        elotte,
        "a Ctrl+R vetítés közben nem módosíthatja az aktuális képet"
    );
    let utana_kep = pad.dia().get_kep();
    assert_eq!(
        utana_kep.size(),
        elotte_meret,
        "a Ctrl+R vetítés közben nem forgathatja el a képet"
    );
    assert_eq!(
        utana_kep
            .to_rgb8()
            .ok_or("hiányzik a Ctrl+R utáni diakép")?
            .as_bytes(),
        elotte_pixelek.as_slice(),
        "a Ctrl+R vetítés közben nem változtathatja meg a kép pixeleit"
    );

    // Ellenpróba: a kezelősáv forgatógombja valóban elfordítja a 8x4-es képet 4x8-ra.
    pad.gyors_mozdit((100.0, 100.0), (220.0, 100.0));
    pad.vezerlore_kattint("slideshowRotateRightButton")?;
    let forgatott = pad.dia().get_kep().size();
    assert_eq!(
        (forgatott.width, forgatott.height),
        (4, 8),
        "a valódi forgatógombnak el kell forgatnia a képet"
    );
    Ok(())
}

#[test]
fn a_diavetito_kurzor_allapota_lejatszaskor_es_szuneten_a_picasapy_szerinti_6571_1115(
) -> Result<(), String> {
    let pad = DiaPad::uj(2)?;
    pad.menubol_indit(2, "menuViewSlideshow")?;
    let _ = pad.var();

    // Lejátszáskor először >50 px mozdításra megjelenik a sáv, majd szünetre kattintható.
    assert!(pad.dia().get_lejatszik());
    pad.gyors_mozdit((100.0, 100.0), (220.0, 100.0));
    assert!(pad.dia().get_vezerlok_latszanak());
    let sav = pad.vezerlo("slideshowPlayButton")?;
    assert!(pad.dia().get_lejatszik());

    // A szünet vezérlőre mozdítva és kattintva szünetre vált, így a normál kurzor állapota él.
    pad.gyors_mozdit(
        (220.0, 100.0),
        (sav.x + sav.szel / 2.0, sav.y + sav.mag / 2.0),
    );
    pad.vezerlore_kattint("slideshowPlayButton")?;
    assert!(!pad.dia().get_lejatszik());

    // Forrás-őr: a Slint kurzorszabály pontosan a PicasaPy `lejatszik && !sav-felett` feltételét adja.
    let slint_forras = include_str!("../ui/diavetites.slint");
    assert!(
        slint_forras.contains(
            "mouse-cursor: (DiavetitesAllapot.lejatszik && !root.sav-felett) ? none : default;"
        ),
        "hiányzik a kurzor-elrejtő szabály a diavetites.slint-ből"
    );
    Ok(())
}
