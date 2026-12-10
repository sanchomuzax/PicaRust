use super::*;

#[test]
fn a_g_formatum_a_python_alakjat_adja() {
    for (ertek, pontossag, vart) in [
        (3.0, 6, "3"),
        (2.5, 6, "2.5"),
        (123_456.0, 6, "123456"),
        (1_234_567.0, 6, "1.23457e+06"),
        (0.0001, 6, "0.0001"),
        (0.000_012_5, 6, "1.25e-05"),
        (0.0, 6, "0"),
        (-1.0, 6, "-1"),
        (1.0, 10, "1"),
        (0.333_333_333_333, 10, "0.3333333333"),
        (12_345_678_901.0, 10, "1.23456789e+10"),
    ] {
        assert_eq!(g_formatum(ertek, pontossag), vart, "{ertek} {pontossag}");
    }
}

#[test]
fn a_prioritas_es_a_hely_mindig_tizedes_alaku() {
    assert_eq!(prioritas_szoveg(3.0), "3.0");
    assert_eq!(prioritas_szoveg(1.5), "1.5");
    assert_eq!(hely_szoveg(2.0), "2.0");
    assert_eq!(hely_szoveg(0.25), "0.25");
}

#[test]
fn a_geotag_hat_tizedessel_es_ervenytelenre_nincs() {
    assert_eq!(
        geotag_szoveg(47.4979, 19.0402).as_deref(),
        Some("47.497900,19.040200")
    );
    assert_eq!(
        geotag_szoveg(0.0, 0.0).as_deref(),
        Some("0.000000,0.000000")
    );
    assert_eq!(geotag_szoveg(91.0, 0.0), None);
    assert_eq!(geotag_szoveg(0.0, f64::NAN), None);
}

#[test]
fn a_rect_kanonikus_alakja_16_jegyu_kisbetus() {
    assert_eq!(
        rect_kanonikus("rect64(ABC)").as_deref(),
        Some("0000000000000abc")
    );
    assert_eq!(rect_kanonikus("rect64()"), None);
    assert_eq!(rect_kanonikus("abc"), None);
    assert_eq!(
        meglevo_rectek("rect64(1),a;hibas;rect64(2),zz;rect64(3),ffffffffffffffff"),
        ["0000000000000001", "0000000000000003"]
    );
}
