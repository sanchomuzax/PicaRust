//! Az Időrend mértana: a kártyák görbéje, a dátumsáv pontjai és a vezetővonal, a PicasaPy
//! `timeline_motion.py` és `TimelineView.qml` alapján.

/// A lap magassága egységben; minden hely és méret ehhez viszonyul.
pub(super) const LAP_MAGAS: f64 = 480.0;
/// A kártya mérete egységben, w = 1 esetén.
pub(super) const KARTYA_SZELES: f64 = 76.0;
pub(super) const KARTYA_MAGAS: f64 = 72.0;
/// Két szomszédos kártya paraméterbeli távolsága a görbén.
const KARTYA_LEPES: f64 = 0.049_999_998_882_412_91;
/// Ennél kisebb w mellett a kártya nem látszik.
const LATHATO_W: f64 = 0.1;
/// A fókuszban álló kártya vízszintes helye a lap arányában.
const FOKUSZ_X: f64 = 0.666;
/// A perspektivikus Bézier-görbe vezérlőpontjai: x, y, mélységsúly.
const GORBE: [(f64, f64, f64); 4] = [
    (-3.0, -3.0, 10.0),
    (-1.0, -0.5, 4.0),
    (-0.3, 0.9, 0.6),
    (0.9, 0.75, 1.1),
];

/// A görbe egy pontja: hely a lap arányában (0..1) és a perspektíva szerinti méret.
#[derive(Debug, Clone, Copy, Default)]
pub(super) struct Pont {
    pub x: f64,
    pub y: f64,
    pub w: f64,
}

fn bezier(t: f64) -> [f64; 4] {
    let u = 1.0 - t;
    [u * u * u, 3.0 * u * u * t, 3.0 * u * t * t, t * t * t]
}

pub(super) fn gorbe_pontja(t: f64) -> Pont {
    let (mut x, mut y, mut d) = (0.0, 0.0, 0.0);
    for (suly, (px, py, pw)) in bezier(t).into_iter().zip(GORBE) {
        x += suly * px;
        y += suly * py;
        d += suly * pw;
    }
    Pont {
        x: (x - 0.5) / d + 0.5,
        y: (y - 0.5) / d + 0.5,
        w: 1.0 / d,
    }
}

/// A görbe első paramétere a -1..1 sávban, ahol a pont a legközelebb van a fókuszhoz.
pub(super) fn fokusz_parameter() -> f64 {
    let mut legjobb = (f64::INFINITY, 0.0);
    for lepes in 0..=20_000 {
        let t = f64::from(lepes) / 10_000.0 - 1.0;
        let tavolsag = (gorbe_pontja(t).x - FOKUSZ_X).abs();
        if tavolsag < legjobb.0 {
            legjobb = (tavolsag, t);
        }
    }
    legjobb.1
}

/// A látható kártyák indexe és helye, hátulról előre (a rajzolás sorrendjében).
pub(super) fn lathato_kartyak(darab: usize, kijelolt: usize, fokusz: f64) -> Vec<(usize, Pont)> {
    let eltolas = fokusz - kijelolt as f64 * KARTYA_LEPES;
    let mut lathatok: Vec<(usize, Pont)> = (0..darab)
        .map(|i| (i, gorbe_pontja(i as f64 * KARTYA_LEPES + eltolas)))
        .filter(|(_, pont)| pont.w > LATHATO_W)
        .collect();
    lathatok.sort_by(|a, b| a.1.w.total_cmp(&b.1.w));
    lathatok
}

/// A kártya átlátszatlansága 0..256 között.
pub(super) fn kartya_alfa(w: f64) -> u16 {
    if w <= 0.0 {
        return 0;
    }
    let melyseg = ((1.0 / w - 1.0) / 9.0).max(0.0);
    ((1.0 - melyseg.powf(1.5)) * 256.0)
        .round()
        .clamp(0.0, 256.0) as u16
}

/// A köteg egy képének eltolása a kártya méretének arányában; rögzített álvéletlen.
pub(super) fn koteg_eltolas(kartya: usize, kep: usize) -> (f64, f64) {
    let mag = 0x9E37_79B9_u32
        ^ (kartya as u32).wrapping_add(1).wrapping_mul(0x85EB_CA6B)
        ^ (kep as u32).wrapping_add(1).wrapping_mul(0xC2B2_AE35);
    let mut allapot = mag.max(1);
    let mut kovetkezo = || {
        allapot ^= allapot << 13;
        allapot ^= allapot >> 17;
        allapot ^= allapot << 5;
        (f64::from(allapot) / 4_294_967_296.0 - 0.5) * 0.15
    };
    let x = kovetkezo();
    (x, kovetkezo())
}

/// A dátumsáv pontjai a sáv egységeiben. Az azonos hónapok pontjai egymás fölé kerülnek; a
/// PicasaPy a sorozat első, második és negyedik tagját rajzolja ki.
pub(super) fn pontok_helye(aranyok: &[f64]) -> Vec<(f32, f32)> {
    let mut sorozat = 0;
    let mut elozo = None;
    let mut helyek = Vec::new();
    for &arany in aranyok {
        sorozat = if elozo == Some(arany) { sorozat + 1 } else { 0 };
        elozo = Some(arany);
        let emeles = match sorozat {
            0 => 0.0,
            1 => 7.0,
            3 => 14.0,
            _ => continue,
        };
        helyek.push(((arany * 240.0 - 3.0).trunc() as f32, 9.0 - emeles));
    }
    helyek
}

/// A sáv hüvelykjének bal széle a sáv egységeiben.
pub(super) fn huvelyk_helye(arany: f64) -> f32 {
    ((arany * 244.0).clamp(0.0, 244.0) - 12.0).trunc() as f32
}

/// A felirattól a fókuszban álló kártyáig vezető pontsor, egységben.
pub(super) fn vezeto_pontok(lap_szel: f64, fokusz: Pont) -> [(f64, f64); 10] {
    let eleje = (lap_szel - 106.0, 158.0 + 22.2);
    let vege = (
        fokusz.x * lap_szel,
        fokusz.y * LAP_MAGAS - KARTYA_MAGAS * fokusz.w / 2.0 - 20.0,
    );
    let pontok = [
        eleje,
        (eleje.0, eleje.1 + 50.0),
        (vege.0, vege.1 - 50.0),
        vege,
    ];
    std::array::from_fn(|i| {
        let sulyok = bezier(i as f64 / 9.0);
        sulyok
            .into_iter()
            .zip(pontok)
            .fold((0.0, 0.0), |(x, y), (suly, (px, py))| {
                (x + suly * px, y + suly * py)
            })
    })
}

#[cfg(test)]
mod tesztek {
    use super::*;

    fn kozel(a: f64, b: f64) -> bool {
        (a - b).abs() < 1e-9
    }

    #[test]
    fn a_fokusz_a_gorben_ott_van_ahol_a_picasapyban() {
        let t = fokusz_parameter();
        assert!(kozel(t, 0.9358), "{t}");
        let p = gorbe_pontja(t);
        assert!(kozel(p.x, 0.666_022_838_753_413_3), "{p:?}");
        assert!(kozel(p.y, 0.747_098_315_739_201_9), "{p:?}");
        assert!(kozel(p.w, 0.950_950_726_178_830_5), "{p:?}");
    }

    #[test]
    fn a_tavoli_kartya_halvanyabb() {
        assert_eq!(
            [0.951, 0.5, 0.12, 0.0, -1.0].map(kartya_alfa),
            [256, 247, 68, 0, 0]
        );
    }

    #[test]
    fn a_koteg_kepeinek_eltolasa_a_picasapye() {
        for (kartya, kep, x, y) in [
            (0, 0, -0.037_177_551_048_807_8, -0.032_783_490_931_615_235),
            (0, 1, 0.043_710_690_701_846_03, -0.036_339_542_968_198_656),
            (3, 2, 0.009_957_536_752_335_726, -0.027_047_833_555_843_68),
            (7, 3, 0.068_736_775_091_383_61, 0.012_833_119_626_156_986),
        ] {
            let (a, b) = koteg_eltolas(kartya, kep);
            assert!(kozel(a, x) && kozel(b, y), "({kartya},{kep}): {a} {b}");
        }
    }

    #[test]
    fn az_azonos_honapok_pontjai_egymas_folott_allnak() {
        let helyek = pontok_helye(&[0.0, 0.0, 0.0, 0.0, 0.0, 0.5, 1.0]);
        assert_eq!(
            helyek,
            [
                (-3.0, 9.0),
                (-3.0, 2.0),
                (-3.0, -5.0),
                (117.0, 9.0),
                (237.0, 9.0)
            ]
        );
    }

    #[test]
    fn a_huvelyk_a_kijelolt_pontja_fole_all() {
        assert_eq!([0.0, 0.5, 1.0].map(huvelyk_helye), [-12.0, 110.0, 232.0]);
    }

    #[test]
    fn a_vezetovonal_a_felirattol_a_fokuszig_fut() {
        // a (599; 180,2) pontból a (470; 300) pontba mért mintapontok
        let fokusz = Pont {
            x: 470.0 / 705.0,
            y: (300.0 + 72.0 * 1.0 / 2.0 + 20.0) / 480.0,
            w: 1.0,
        };
        let pontok = vezeto_pontok(705.0, fokusz);
        for (index, x, y) in [
            (0, 599.0, 180.2),
            (1, 594.576, 195.831),
            (4, 545.206, 234.273),
            (9, 470.0, 300.0),
        ] {
            let (a, b) = pontok[index];
            assert!(
                (a - x).abs() < 1e-3 && (b - y).abs() < 1e-3,
                "{index}: {a} {b}"
            );
        }
    }
}
