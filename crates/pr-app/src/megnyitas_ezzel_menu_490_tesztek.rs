//! A kép helyi menüjének mérete és kiemelése a PicasaPy-hoz képest (#490). A képösszevetés
//! (maszkolt és nyers eltérés, kiadáskép) a #395 mérőtesztjében van
//! (`megnyitas_ezzel_kep_meres_tesztek.rs`); itt a két mért tulajdonság külön, pontosan áll.

use slint::{ComponentHandle, Model};

use super::pad::{feliratok, Eredmeny, Tarsitas};
use crate::MenuAllapot;

/// A futó PicasaPy gyökérmenüje 280 képpont széles (a `PicasaMenu.qml` a rejtett tételeket is
/// beleméri: a legszélesebb az "Eltávolítás az Emberek albumból").
const PICASAPY_MENU_SZELESSEG: f32 = 280.0;
/// A geometriai tűrés képpontban (a Slint a szöveg szélességét egész, a Qt tört képpontra méri).
const TURES: f32 = 3.0;
/// A PicasaPy almenüjének kiemelt (aktuális) sora.
const PICASAPY_KIEMELES: [u8; 3] = [0x30, 0x8c, 0xc6];

#[test]
fn a_rejtett_tetel_szelesege_beleszamit_a_kep_helyi_menujebe() -> Eredmeny {
    let t = Tarsitas::uj("rejtett-szelesseg")?;
    t.jobb_kattint(1);
    t.szinkron()?;

    let gyoker = t.gyokerpanel();
    let elso = gyoker.first().ok_or("üres a kép helyi menüje")?;
    // a panel a keretével együtt két képponttal szélesebb a sorainál
    let kulso_szelesseg = elso.szelesseg + 2.0;

    assert!(
        (kulso_szelesseg - PICASAPY_MENU_SZELESSEG).abs() <= TURES,
        "a menü szélessége a PicasaPy {PICASAPY_MENU_SZELESSEG} px értékétől legfeljebb \
         {TURES} px-t térhet el: {kulso_szelesseg}"
    );

    let helyi = t.proba.app.global::<crate::HelyiMenuAllapot>();
    let panelek = t.proba.app.global::<MenuAllapot>().get_panelek();
    let gyoker_modell = panelek
        .row_data(helyi.get_panel() as usize)
        .ok_or("hiányzik a kép helyi menüjének modellje")?;
    let meresi_feliratok: Vec<String> = gyoker_modell
        .meres_tetelek
        .iter()
        .map(|tetel| tetel.felirat.to_string())
        .collect();
    assert!(
        meresi_feliratok.contains(&"Eltávolítás az Emberek albumból".to_string()),
        "a rejtett tétel mérési modellje hiányzik: {meresi_feliratok:?}"
    );
    assert!(
        !feliratok(&gyoker).contains(&"Eltávolítás az Emberek albumból"),
        "a rejtett sort ne tegye a látható menüsorok közé"
    );
    let lathato_almenuk = gyoker_modell
        .tetelek
        .iter()
        .filter(|tetel| tetel.almenu >= 0)
        .count();
    assert_eq!(
        panelek.row_count(),
        lathato_almenuk + 1,
        "a rejtett almenük ne építsenek elérhetetlen paneleket"
    );

    // A rejtett sorok mérési rétege mellett is a látható Társítás sor kapja az egérkattintást.
    let almenusorok = t.panel(t.almenu()?);
    assert_eq!(feliratok(&almenusorok), super::pad::ALMENU_HAROMMAL);
    Ok(())
}

#[test]
fn album_nezetben_is_beleszamit_a_rejtett_tetel_a_menu_szelessegebe() -> Eredmeny {
    let t = Tarsitas::uj("album-rejtett-szelesseg")?;
    t.proba.app.set_aktiv_album("alb-490".into());
    t.jobb_kattint(1);
    t.szinkron()?;

    let gyoker = t.gyokerpanel();
    let elso = gyoker.first().ok_or("üres az album képmenüje")?;
    let kulso_szelesseg = elso.szelesseg + 2.0;
    assert!(
        (kulso_szelesseg - PICASAPY_MENU_SZELESSEG).abs() <= TURES,
        "album-nézetben a menü szélessége {kulso_szelesseg} px, elvárt: \
         {PICASAPY_MENU_SZELESSEG} ± {TURES} px"
    );

    let helyi = t.proba.app.global::<crate::HelyiMenuAllapot>();
    let panelek = t.proba.app.global::<MenuAllapot>().get_panelek();
    let gyoker_modell = panelek
        .row_data(helyi.get_panel() as usize)
        .ok_or("hiányzik az album képmenüjének modellje")?;
    assert!(gyoker_modell
        .meres_tetelek
        .iter()
        .any(|tetel| tetel.felirat == "Eltávolítás az Emberek albumból"));
    assert!(!feliratok(&gyoker).contains(&"Eltávolítás az Emberek albumból"));
    Ok(())
}

#[test]
fn a_tarsitas_almenu_a_picasapyhoz_igazitva_a_menu_mellett_nyilik() -> Eredmeny {
    let t = Tarsitas::uj("almenu-x")?;
    let sorok = t.almenut_nyit_helyen(480.0, 306.0)?;
    let gyoker = t.gyokerpanel();
    let menualja = gyoker.first().ok_or("üres a kép helyi menüje")?;
    let almenualja = sorok.first().ok_or("üres a Társítás almenü")?;
    let elteres = (almenualja.x - menualja.x) - (PICASAPY_MENU_SZELESSEG - 2.0);

    assert!(
        elteres.abs() <= TURES,
        "a Társítás almenü a PicasaPy 278 px-es eltolásától legfeljebb {TURES} px-re \
         nyílhat: gyökér={}, almenü={}, eltérés={elteres}",
        menualja.x,
        almenualja.x
    );
    Ok(())
}

#[test]
fn a_tarsitas_almenu_elso_sora_a_picasapy_kekjevel_jelolt() -> Eredmeny {
    let t = Tarsitas::uj("almenu-kek")?;
    let sorok = t.almenut_nyit_helyen(480.0, 306.0)?;
    let elso = sorok.first().ok_or("üres a Társítás almenü")?;
    let masodik = sorok.get(1).ok_or("a Társítás almenüben nincs második sor")?;
    let ellenoriz = |sor: &super::super::probapad::Rajzolt, vart: [u8; 3]| -> Eredmeny {
        for y in 1..5 {
            for x in 1..5 {
                let pixel = t.pixel(sor.x + x as f32, sor.y + y as f32)?;
                assert_eq!(pixel, vart, "pixel: ({x}, {y}), sor: {}", sor.felirat);
            }
        }
        Ok(())
    };

    ellenoriz(elso, PICASAPY_KIEMELES)?;
    t.kattint_sorra(&sorok, &masodik.felirat)?;
    ellenoriz(elso, [0xff, 0xff, 0xff])?;
    ellenoriz(masodik, PICASAPY_KIEMELES)?;
    Ok(())
}
