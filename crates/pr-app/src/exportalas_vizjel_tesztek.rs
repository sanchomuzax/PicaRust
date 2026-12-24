//! A vízjelrajzoló belső egységtesztjei (#785).
use super::*;

#[test]
fn betumeret_es_magassagi_korlat_a_spec_szerint() {
    assert_eq!(betumeret_px(4000, 3000), 80);
    assert_eq!(betumeret_px(3000, 2000), 60);
    assert_eq!(betumeret_px(1600, 1200), 32);
    assert_eq!(betumeret_px(1024, 768), 20);
    assert_eq!(betumeret_px(640, 480), 12);
    assert_eq!(betumeret_px(20, 2000), 40);

    // 32 px alatt nincs vízjel, akkor sem, ha a kép nagyon széles
    let mut alacsony = RgbImage::new(2000, 31);
    alkalmaz(&mut alacsony, Some("Teszt"));
    assert!(alacsony.pixels().all(|p| p.0 == [0, 0, 0]));

    // 32 px magasságnál (még keskeny képen is) rákerül a vízjel
    let mut magas = RgbImage::new(120, 32);
    alkalmaz(&mut magas, Some("T"));
    assert!(magas.pixels().any(|p| p.0[0] > 180));
}

#[test]
fn osszetett_ekezetes_glif_es_hibas_betu_kezelese() {
    // Összetett ékezetes glifek (Á, í, ű, ő) renderelése fehér pixelekkel
    let mut kep = RgbImage::new(320, 200);
    alkalmaz(&mut kep, Some("Árvíztűrő"));
    let vilagosak = kep.pixels().filter(|p| p.0[0] > 180).count();
    assert!(
        vilagosak > 80,
        "túl kevés ékezetes vízjelpixel: {vilagosak}"
    );

    // Üres vagy hibás TTF bemenet nem pánikol
    assert!(TrueTypeBetu::beolvas(&[]).is_none());
    assert!(TrueTypeBetu::beolvas(b"nem-ttf-adat-1234567890").is_none());
}
