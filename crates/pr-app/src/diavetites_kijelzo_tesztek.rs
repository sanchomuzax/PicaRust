//! A dia kirajzolt képének helye, vászna és a kiadott kép őre (#638), felület nélkül.

use std::path::Path;

use image::{Rgb, RgbImage};
use slint::{Image, Rgb8Pixel, SharedPixelBuffer};

use super::{kezdopont, nagyitott_vaszonra, vaszonra, KiadottKep};
use crate::nezo_kijelzo::elkeszit;
use crate::nezo_kijelzo::tesztek::finom_minta;

#[test]
fn a_dia_kezdopontja_a_picasapy_mert_helye() {
    // a PicasaPy 1000x680-as vetítőjén mérve: 498,05 képpont széles fotó a 250. oszloptól,
    // 666,99 magas a 6. sortól, 906,67 széles a 46. oszloptól (`picasapy-diavetites-638`)
    assert_eq!(kezdopont((750, 1024), (1000, 680)), (250, 0));
    assert_eq!(kezdopont((1024, 683), (1000, 680)), (0, 6));
    assert_eq!(kezdopont((1024, 768), (1000, 680)), (46, 0));
    // a régi referenciák 600x400-as diái: 666,67 magas, a 6. sortól
    assert_eq!(kezdopont((600, 400), (1000, 680)), (0, 6));
    // egész eltolás: a lebegőpontos hiba nem visz egy képponttal feljebb
    assert_eq!(kezdopont((500, 680), (1000, 680)), (250, 0));
    assert_eq!(kezdopont((300, 100), (999, 999)), (0, 333));
    assert_eq!(kezdopont((1000, 680), (1000, 680)), (0, 0));
    assert_eq!(kezdopont((10, 10), (0, 0)), (0, 0));
}

#[test]
fn a_vaszon_kozepre_teve_a_kezdopontra_viszi_a_kepet() {
    for (kep, doboz) in [
        ((750, 1024), (1000, 680)),
        ((1024, 683), (1000, 680)),
        ((1024, 768), (1250, 850)),
        ((300, 200), (2000, 1360)),
        ((500, 680), (1000, 680)),
    ] {
        let forras = finom_minta(kep.0, kep.1);
        let vaszon = vaszonra(&forras, doboz);
        let kesz = elkeszit(&forras, doboz);
        // a rajzoló a vásznat a doboz közepére teszi: a bal felső sarka a kezdőpont
        let (x0, y0) = kezdopont(kep, doboz);
        let hely = (doboz.0 - vaszon.width(), doboz.1 - vaszon.height());
        assert_eq!(hely, (2 * x0, 2 * y0), "{kep:?} a {doboz:?} dobozban");
        // a simított kép a vászon bal felső sarkában áll, a maradék átlátszó
        let tobblet = (
            vaszon.width() - kesz.width(),
            vaszon.height() - kesz.height(),
        );
        assert!(tobblet.0 <= 2 && tobblet.1 <= 2, "{kep:?}: {tobblet:?}");
        for (x, y, pont) in vaszon.enumerate_pixels() {
            if x < kesz.width() && y < kesz.height() {
                let Rgb([r, g, b]) = *kesz.get_pixel(x, y);
                assert_eq!(pont.0, [r, g, b, 255], "{kep:?}: ({x}, {y})");
            } else {
                assert_eq!(pont.0[3], 0, "{kep:?}: ({x}, {y}) nem átlátszó");
            }
        }
    }
}

#[test]
fn ugyanahhoz_a_diahoz_ugyanaz_a_kepobjektum_megy_ki() {
    let uj_kep = || Image::from_rgb8(SharedPixelBuffer::<Rgb8Pixel>::new(4, 4));
    let (a, b) = (Path::new("a.jpg"), Path::new("b.jpg"));
    let mut kiadott = KiadottKep::default();
    // a Slint a képet a pufferéről ismeri fel: az egyenlő kép nem indít újraszámolást
    let elso = kiadott.kep(a, 0, uj_kep);
    assert!(
        kiadott.kep(a, 0, uj_kep) == elso,
        "ugyanaz a dia új képet kapott"
    );
    let forgatott = kiadott.kep(a, 1, uj_kep);
    assert!(forgatott != elso, "forgatás után a régi kép maradt");
    let masik = kiadott.kep(b, 1, uj_kep);
    assert!(masik != forgatott, "másik dia a régi képet kapta");
    // más úthoz érkezett pixelek nem érintik, a sajátjához érkezők igen
    kiadott.elavult(a);
    assert!(kiadott.kep(b, 1, uj_kep) == masik);
    kiadott.elavult(b);
    assert!(
        kiadott.kep(b, 1, uj_kep) != masik,
        "új pixelek után a régi kép maradt"
    );
    kiadott.torol();
    assert!(kiadott.kep(b, 1, uj_kep) != masik);
}

/// A vörös vízszintesen, a zöld függőlegesen nő 0-tól 255-ig: a képpontból leolvasható,
/// a forrás melyik helyéről származik.
fn atmenet_minta(szel: u32, mag: u32) -> RgbImage {
    RgbImage::from_fn(szel, mag, |x, y| {
        Rgb([(x * 255 / (szel - 1)) as u8, (y * 255 / (mag - 1)) as u8, 0])
    })
}

#[test]
fn a_nagyitott_vaszon_csak_a_lathato_ablakot_kesziti_el() {
    let fekvo = atmenet_minta(2000, 1500);
    let vaszon = nagyitott_vaszonra(&fekvo, (1000, 680), 4.0);
    assert_eq!(vaszon.dimensions(), (1000, 680));
    // keskeny álló kép 1.12x-es nagyításnál: a szélesség belefér az ablakba, a magasság vágott
    let allo = atmenet_minta(600, 1000);
    let allo_vaszon = nagyitott_vaszonra(&allo, (1000, 680), 1.12);
    assert!(allo_vaszon.width() <= 1000);
    assert_eq!(allo_vaszon.height(), 680);
    // a kivágás középre igazított: a vászon közepén a forrás közepe látszik
    for vaszon in [&vaszon, &allo_vaszon] {
        let [r, g, _, a] = vaszon.get_pixel(vaszon.width() / 2, vaszon.height() / 2).0;
        assert!(
            r.abs_diff(127) <= 1 && g.abs_diff(127) <= 1 && a == u8::MAX,
            "{:?}: a közép ({r}, {g}, a={a}) nem a forrás közepe",
            vaszon.dimensions()
        );
    }
}
