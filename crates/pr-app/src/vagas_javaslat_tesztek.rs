//! A vágási javaslatok egyezése a PicasaPy `suggest_crops` tényleges futásával (#552).
//!
//! Az elvárt téglalapok a `crates/pr-app/tests/vagas_javaslat_picasapy.py` lefuttatásából
//! származnak (PicasaPy venv, mércepillanatkép), nem levezetésből. A próbaképet ez a fájl
//! és a Python szkript ugyanazzal az egész számos képlettel építi fel.

use super::{vagas_javaslatok, Strategia};
use image::{Rgb, RgbImage};

/// A Python `minta_kep` szó szerinti tükre: ezrelékes határok, csak egész osztás és maradék.
fn minta_kep(szel: u32, mag: u32) -> RgbImage {
    RgbImage::from_fn(szel, mag, |x, y| {
        let xe = x * 1000 / szel;
        let ye = y * 1000 / mag;
        let (r, g, b) = if ye < 380 {
            (120 + (x % 7) * 3, 170, 230 - (y % 5) * 4)
        } else if (120..420).contains(&xe) && (560..900).contains(&ye) {
            (200 + (y % 3) * 4, 60, 50)
        } else if (620..900).contains(&xe) && (480..800).contains(&ye) {
            (50, 170 + (x % 4) * 5, 70)
        } else {
            let t = (x * 7 + y * 13) % 23;
            (90 + t, 100 + t * 2, 80 + t)
        };
        Rgb([r as u8, g as u8, b as u8])
    })
}

struct Eset {
    nev: &'static str,
    szel: u32,
    mag: u32,
    arcok: &'static [[f64; 4]],
    arany: f64,
}

const ARC: &[[f64; 4]] = &[[0.20, 0.10, 0.35, 0.40]];
const KET_ARC: &[[f64; 4]] = &[[0.20, 0.10, 0.35, 0.40], [0.55, 0.15, 0.70, 0.45]];

/// A Python `eset_lista` tükre; a 0.0 arány a Pythonban `None`.
#[rustfmt::skip]
const ESETEK: &[Eset] = &[
    Eset { nev: "kicsi-arc-nelkul-szabad", szel: 96, mag: 64, arcok: &[], arany: 0.0 },
    Eset { nev: "kicsi-arc-nelkul-16-9", szel: 96, mag: 64, arcok: &[], arany: 16.0 / 9.0 },
    Eset { nev: "kicsi-arc-nelkul-4-3", szel: 96, mag: 64, arcok: &[], arany: 4.0 / 3.0 },
    Eset { nev: "kicsi-arcos-szabad", szel: 96, mag: 64, arcok: ARC, arany: 0.0 },
    Eset { nev: "kicsi-arcos-3-2", szel: 96, mag: 64, arcok: ARC, arany: 1.5 },
    Eset { nev: "kicsi-ket-arc-szabad", szel: 96, mag: 64, arcok: KET_ARC, arany: 0.0 },
    Eset { nev: "alvo-arc-nelkul-szabad", szel: 64, mag: 96, arcok: &[], arany: 0.0 },
    Eset { nev: "alvo-arc-nelkul-fekvo-arany", szel: 64, mag: 96, arcok: &[], arany: 1.5 },
    Eset { nev: "nagy-arc-nelkul-szabad", szel: 400, mag: 300, arcok: &[], arany: 0.0 },
    Eset { nev: "nagy-arc-nelkul-3-2", szel: 400, mag: 300, arcok: &[], arany: 1.5 },
    Eset { nev: "nagy-arcos-szabad", szel: 400, mag: 300, arcok: ARC, arany: 0.0 },
    Eset { nev: "nagy-alvo-nezet-4-3", szel: 300, mag: 400, arcok: &[], arany: 4.0 / 3.0 },
];

/// A PicasaPy `suggest_crops` kimenete esetenként: (eset, kulcs, [bal, felső, jobb, alsó]).
#[rustfmt::skip]
const ELVART: &[(&str, &str, [f64; 4])] = &[
    ("kicsi-arc-nelkul-szabad", "variance", [0.23958333333333334, 0.25, 0.9895833333333334, 1.0]),
    ("kicsi-arc-nelkul-szabad", "horizon", [0.125, 0.13095238095238093, 0.875, 0.8809523809523809]),
    ("kicsi-arc-nelkul-szabad", "red_green", [0.125, 0.25, 0.875, 1.0]),
    ("kicsi-arc-nelkul-16-9", "variance", [0.23958333333333334, 0.3671875, 0.9895833333333334, 1.0]),
    ("kicsi-arc-nelkul-16-9", "horizon", [0.125, 0.17001488095238093, 0.875, 0.8028273809523809]),
    ("kicsi-arc-nelkul-16-9", "red_green", [0.125, 0.3671875, 0.875, 1.0]),
    ("kicsi-arc-nelkul-4-3", "variance", [0.3229166666666667, 0.25, 0.9895833333333333, 1.0]),
    ("kicsi-arc-nelkul-4-3", "horizon", [0.16666666666666669, 0.13095238095238093, 0.8333333333333333, 0.8809523809523809]),
    ("kicsi-arc-nelkul-4-3", "red_green", [0.125, 0.25, 0.7916666666666666, 1.0]),
    ("kicsi-arcos-szabad", "faces_tight", [0.11750000000000005, 0.017499999999999988, 0.4325, 0.48250000000000004]),
    ("kicsi-arcos-szabad", "faces_compose", [0.0, 0.010000000000000009, 0.72, 0.73]),
    ("kicsi-arcos-szabad", "variance", [0.23958333333333334, 0.25, 0.9895833333333334, 1.0]),
    ("kicsi-arcos-3-2", "faces_tight", [0.04250000000000001, 0.017499999999999988, 0.5075000000000001, 0.48250000000000004]),
    ("kicsi-arcos-3-2", "faces_compose", [0.0, 0.010000000000000009, 0.72, 0.73]),
    ("kicsi-arcos-3-2", "variance", [0.23958333333333334, 0.25, 0.9895833333333334, 1.0]),
    ("kicsi-ket-arc-szabad", "faces_tight", [0.007499999999999951, 0.0, 0.8925, 0.7350000000000001]),
    ("kicsi-ket-arc-szabad", "faces_compose", [0.08999999999999997, 0.03500000000000003, 0.8099999999999999, 0.755]),
    ("kicsi-ket-arc-szabad", "variance", [0.23958333333333334, 0.25, 0.9895833333333334, 1.0]),
    ("alvo-arc-nelkul-szabad", "variance", [0.234375, 0.25, 0.984375, 1.0]),
    ("alvo-arc-nelkul-szabad", "horizon", [0.125, 0.12894736842105264, 0.875, 0.8789473684210527]),
    ("alvo-arc-nelkul-szabad", "red_green", [0.125, 0.25, 0.875, 1.0]),
    ("alvo-arc-nelkul-fekvo-arany", "variance", [0.234375, 0.375, 0.984375, 0.7083333333333333]),
    ("alvo-arc-nelkul-fekvo-arany", "horizon", [0.125, 0.26783625730994154, 0.875, 0.6011695906432748]),
    ("alvo-arc-nelkul-fekvo-arany", "red_green", [0.125, 0.5625, 0.875, 0.8958333333333333]),
    ("nagy-arc-nelkul-szabad", "variance", [0.1640625, 0.23958333333333334, 0.9140625, 0.9895833333333334]),
    ("nagy-arc-nelkul-szabad", "horizon", [0.125, 0.12894736842105264, 0.875, 0.8789473684210527]),
    ("nagy-arc-nelkul-szabad", "red_green", [0.125, 0.25, 0.875, 1.0]),
    ("nagy-arc-nelkul-3-2", "variance", [0.1640625, 0.3229166666666667, 0.9140625, 0.9895833333333333]),
    ("nagy-arc-nelkul-3-2", "horizon", [0.125, 0.15672514619883043, 0.875, 0.8233918128654971]),
    ("nagy-arc-nelkul-3-2", "red_green", [0.125, 0.3333333333333333, 0.875, 1.0]),
    ("nagy-arcos-szabad", "faces_tight", [0.11750000000000005, 0.017499999999999988, 0.4325, 0.48250000000000004]),
    ("nagy-arcos-szabad", "faces_compose", [0.0, 0.010000000000000009, 0.72, 0.73]),
    ("nagy-arcos-szabad", "variance", [0.1640625, 0.23958333333333334, 0.9140625, 0.9895833333333334]),
    ("nagy-alvo-nezet-4-3", "variance", [0.23958333333333334, 0.3671875, 0.9895833333333334, 0.7890625]),
    ("nagy-alvo-nezet-4-3", "horizon", [0.125, 0.2373277559055118, 0.875, 0.6592027559055118]),
    ("nagy-alvo-nezet-4-3", "red_green", [0.125, 0.4765625, 0.875, 0.8984375]),
];

fn esetet_ellenoriz(eset: &Eset) -> Result<(), String> {
    let elvart: Vec<_> = ELVART
        .iter()
        .filter(|(nev, _, _)| *nev == eset.nev)
        .collect();
    let kep = minta_kep(eset.szel, eset.mag);
    let kapott = vagas_javaslatok(&kep, eset.arcok, eset.arany);
    let kulcsok: Vec<_> = kapott.iter().map(|j| j.strategia.kulcs()).collect();
    let elvart_kulcsok: Vec<_> = elvart.iter().map(|(_, kulcs, _)| *kulcs).collect();
    if kulcsok != elvart_kulcsok {
        return Err(format!(
            "{}: a javaslatok sorrendje eltér: kapott {kulcsok:?}, elvárt {elvart_kulcsok:?}",
            eset.nev
        ));
    }
    for (javaslat, (_, kulcs, [b, f, j, a])) in kapott.iter().zip(&elvart) {
        let k = javaslat.keret;
        let kapott_keret = [k.bal, k.felso, k.jobb, k.also];
        let eltero = kapott_keret
            .iter()
            .zip([b, f, j, a])
            .any(|(x, y)| (x - y).abs() > 1e-9);
        if eltero {
            return Err(format!(
                "{} / {kulcs}: kapott {kapott_keret:?}, a PicasaPy-tól elvárt {:?}",
                eset.nev,
                [b, f, j, a]
            ));
        }
    }
    Ok(())
}

#[test]
fn a_javaslatok_a_picasapy_lanc_futasaval_egyeznek_kicsi_kepen() -> Result<(), String> {
    for eset in ESETEK.iter().filter(|e| e.szel.max(e.mag) <= 128) {
        esetet_ellenoriz(eset)?;
    }
    Ok(())
}

#[test]
fn a_javaslatok_a_picasapy_lanc_futasaval_egyeznek_nagy_kepen_is() -> Result<(), String> {
    for eset in ESETEK.iter().filter(|e| e.szel.max(e.mag) > 128) {
        esetet_ellenoriz(eset)?;
    }
    Ok(())
}

#[test]
fn arcos_kepnel_az_arcos_strategiak_elozik_meg_a_tartalomalapot() {
    let kep = minta_kep(96, 64);
    let kulcsok: Vec<_> = vagas_javaslatok(&kep, ARC, 0.0)
        .iter()
        .map(|j| j.strategia)
        .collect();
    assert_eq!(
        kulcsok,
        [
            Strategia::ArcSzoros,
            Strategia::ArcKompozicio,
            Strategia::Variancia
        ]
    );
}

#[test]
fn ervenytelen_vagy_tul_kicsi_kepre_nincs_javaslat() {
    assert!(vagas_javaslatok(&RgbImage::new(1, 40), &[], 0.0).is_empty());
    assert!(vagas_javaslatok(&RgbImage::new(40, 1), &[], 0.0).is_empty());
}
