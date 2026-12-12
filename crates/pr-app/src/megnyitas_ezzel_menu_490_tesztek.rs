//! A kép helyi menüjének mérete és kiemelése a PicasaPy-hoz képest (#490). A képösszevetés
//! (maszkolt és nyers eltérés, kiadáskép) a #395 mérőtesztjében van
//! (`megnyitas_ezzel_kep_meres_tesztek.rs`); itt a két mért tulajdonság külön, pontosan áll.

use super::pad::{feliratok, Eredmeny, Tarsitas};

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
    assert!(
        !feliratok(&gyoker).contains(&"Eltávolítás az Emberek albumból"),
        "a szélességmérés ne jelenítse meg a rejtett sort"
    );
    Ok(())
}

#[test]
fn a_tarsitas_almenu_elso_sora_a_picasapy_kekjevel_jelolt() -> Eredmeny {
    let t = Tarsitas::uj("almenu-kek")?;
    let sorok = t.almenut_nyit(1)?;
    let elso = sorok.first().ok_or("üres a Társítás almenü")?;
    let pixel = t.pixel(elso.x + 3.0, elso.y + elso.magassag / 2.0)?;

    assert_eq!(pixel, PICASAPY_KIEMELES);
    Ok(())
}
