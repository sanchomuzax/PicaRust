//! A körhinta modellje a futó PicasaPy-ból rögzített értékekkel (#380): három kártyán nyíl,
//! majd kattintás a harmadikra, 1000x680-as offscreen ablakban, `carouselOffset`,
//! `transitionProgress` és a fejléc `opacity` mintavételével.

use super::{atmenet_alfa, easing, felirat_alfa, Mozgas, ATUSZAS_MP, KARTYA_LEPES};

/// Az álló körhinta eltolása az első kártyán.
const ELSO: f64 = 0.9358;
/// A teljes átlátszatlanság alfája.
const TELJES_ALFA: u16 = 256;

fn kozel(a: f64, b: f64) -> bool {
    (a - b).abs() < 1e-6
}

/// Mennyi idő telt el, amikor a PicasaPy a `haladas` értéket mutatta (a görbe visszafordítása).
fn eltelt(haladas: f64, tartam: f64) -> f64 {
    let (mut also, mut felso) = (0.0_f64, 1.0_f64);
    for _ in 0..80 {
        let kozep = (also + felso) / 2.0;
        if easing(kozep) < haladas {
            also = kozep;
        } else {
            felso = kozep;
        }
    }
    also * tartam
}

#[test]
fn a_lepes_palyaja_a_picasapye() {
    for (haladas, eltolas) in [
        (0.052_959_454_903_428_61, 0.931_876_548_129_824_6),
        (0.761_291_414_635_391_2, 0.896_815_573_085_205_3),
        (0.966_464_496_268_817_7, 0.887_345_642_527_731),
        (0.996_194_087_961_869_9, 0.885_973_448_945_979_2),
    ] {
        let mut mozgas = Mozgas::uj(3);
        mozgas.lep(1, 10.0);
        assert_eq!(mozgas.utem(10.0 + eltelt(haladas, 2.0)), None);
        assert!(
            kozel(mozgas.eltolas(), eltolas),
            "{haladas}: {}",
            mozgas.eltolas()
        );
        assert_eq!(mozgas.kijelolt(), 0, "mozgás közben a régi a kijelölt");
    }
}

#[test]
fn a_kartyara_ugras_negy_masodperces() {
    for (haladas, eltolas) in [
        (0.756_945_280_706_254_7, 0.847_475_092_098_955_1),
        (0.967_867_540_823_511_2, 0.837_342_498_061_958),
        (0.998_967_681_230_543_2, 0.835_848_463_549_330_6),
    ] {
        let mut mozgas = Mozgas::uj(3);
        mozgas.lep(1, 0.0);
        assert_eq!(mozgas.utem(5.0), Some(1));
        mozgas.utem(10.0);
        assert!(mozgas.ide(2, 20.0));
        mozgas.utem(20.0 + eltelt(haladas, 4.0));
        assert!(
            kozel(mozgas.eltolas(), eltolas),
            "{haladas}: {}",
            mozgas.eltolas()
        );
        assert_eq!(mozgas.kijelolt(), 1);
    }
}

#[test]
fn a_megallas_utan_valt_a_kijeloles_es_atuszik_a_hatter() {
    let mut mozgas = Mozgas::uj(3);
    assert_eq!(mozgas.alfa(), TELJES_ALFA);
    mozgas.lep(1, 0.0);
    assert_eq!(mozgas.alfa(), 0, "induláskor a fejléc nem látszik");
    // a `pos(t)` 0,02 s előretartása miatt 1,98 s-nál ér célba
    assert_eq!(mozgas.utem(1.979), None);
    assert_eq!(mozgas.utem(1.981), Some(1));
    assert_eq!((mozgas.kijelolt(), mozgas.elozo()), (1, 0));
    assert!(kozel(mozgas.eltolas(), ELSO - KARTYA_LEPES));
    assert_eq!(mozgas.alfa(), 0);
    mozgas.utem(1.981 + ATUSZAS_MP / 2.0);
    assert!(mozgas.alfa().abs_diff(128) <= 1, "{}", mozgas.alfa());
    assert!(mozgas.mozog());
    mozgas.utem(1.981 + ATUSZAS_MP);
    assert_eq!((mozgas.alfa(), mozgas.elozo()), (TELJES_ALFA, 1));
    assert!(!mozgas.mozog());
}

#[test]
fn a_fejlec_alfaja_a_picasapye() {
    for (haladas, opacity) in [
        (0.0, 0),
        (0.68, 0),
        (0.728_685_720_350_061_2, 37),
        (0.730_514_291_737_760_8, 39),
        (0.761_291_414_635_391_2, 64),
        (0.866_742_860_121_386_3, 148),
        (0.890_742_859_584_944_6, 167),
        (0.966_464_496_268_817_7, 228),
        (1.0, 255),
    ] {
        let kapott = felirat_alfa(atmenet_alfa(haladas)) * 255.0;
        assert_eq!(kapott.round() as i32, opacity, "{haladas}");
    }
}

#[test]
fn a_gyors_lepesek_osszeadodnak() {
    let mut mozgas = Mozgas::uj(5);
    mozgas.lep(1, 0.0);
    mozgas.lep(1, 0.1);
    mozgas.lep(1, 0.2);
    assert_eq!(mozgas.utem(2.19), Some(3));
}

#[test]
fn a_szelen_a_sav_all_de_a_fejlec_elhalvanyul() {
    let mut mozgas = Mozgas::uj(3);
    mozgas.lep(-1, 0.0);
    assert_eq!(mozgas.utem(0.1), None);
    assert!(kozel(mozgas.eltolas(), ELSO));
    assert_eq!(mozgas.alfa(), 0);
    assert_eq!(mozgas.utem(2.0), Some(0));
    assert_eq!(mozgas.alfa(), TELJES_ALFA);
    assert!(!mozgas.mozog());
}

#[test]
fn az_allo_kartyara_ugras_nem_indit_mozgast() {
    let mut mozgas = Mozgas::uj(3);
    assert!(!mozgas.ide(0, 0.0));
    assert!(!mozgas.mozog());
    assert!(!Mozgas::uj(0).ide(0, 0.0));
}

#[test]
fn a_lenyomas_ott_allitja_meg_ahol_tart() {
    let mut mozgas = Mozgas::uj(5);
    assert!(mozgas.ide(4, 0.0));
    let kijelolt = mozgas.megall(0.5);
    assert!(kijelolt > 0 && kijelolt < 4, "{kijelolt}");
    let hely = mozgas.eltolas();
    mozgas.utem(10.0);
    assert!(kozel(mozgas.eltolas(), hely), "a mozgás nem állt meg");
}
