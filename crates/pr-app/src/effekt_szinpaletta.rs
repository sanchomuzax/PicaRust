//! A PicasaPy HSL-színmező képe és színértékei.

use std::sync::OnceLock;

use image::{Rgba, RgbaImage};
use slint::{Image, Rgba8Pixel, SharedPixelBuffer};

const SZEL: u32 = 181;
const MAG: u32 = 147;
const HUE_ANCHORS: &[(u32, u8, u8, u8)] = &[
    (1, 213, 64, 62),
    (6, 210, 64, 47),
    (11, 210, 87, 47),
    (16, 210, 115, 47),
    (21, 210, 143, 47),
    (26, 210, 169, 47),
    (31, 210, 192, 47),
    (36, 210, 209, 47),
    (41, 196, 210, 47),
    (46, 175, 210, 47),
    (51, 149, 210, 47),
    (56, 121, 210, 47),
    (61, 95, 210, 47),
    (66, 70, 210, 47),
    (71, 52, 210, 47),
    (76, 47, 210, 55),
    (81, 47, 210, 75),
    (86, 47, 210, 102),
    (91, 47, 210, 130),
    (96, 47, 210, 157),
    (101, 47, 210, 183),
    (106, 47, 210, 204),
    (111, 47, 204, 210),
    (116, 47, 184, 210),
    (121, 47, 160, 210),
    (126, 47, 132, 210),
    (131, 47, 105, 210),
    (136, 47, 79, 210),
    (141, 47, 59, 210),
    (146, 48, 47, 210),
    (151, 67, 47, 210),
    (156, 91, 47, 210),
    (161, 119, 47, 210),
    (166, 148, 47, 210),
    (171, 174, 47, 210),
    (176, 196, 47, 210),
    (180, 212, 62, 213),
];
const LIGHTNESS_ANCHORS: &[(u32, u8, u8, u8)] = &[
    (56, 234, 250, 241),
    (61, 219, 247, 232),
    (66, 199, 242, 220),
    (71, 176, 238, 205),
    (76, 150, 233, 189),
    (81, 124, 226, 172),
    (86, 99, 221, 156),
    (91, 76, 217, 143),
    (96, 58, 212, 130),
    (101, 45, 209, 122),
    (106, 42, 195, 114),
    (111, 38, 179, 105),
    (116, 34, 158, 92),
    (121, 29, 135, 79),
    (126, 24, 112, 65),
    (131, 19, 89, 52),
    (136, 15, 69, 41),
    (141, 11, 52, 31),
    (144, 9, 44, 26),
];
static HUE_PROFILE: OnceLock<Vec<(u32, f64)>> = OnceLock::new();
static LIGHTNESS_PROFILE: OnceLock<Vec<(u32, f64)>> = OnceLock::new();
static PALETTA_KEP: OnceLock<RgbaImage> = OnceLock::new();

pub(crate) fn szin_at(x: u32, y: u32) -> String {
    let [voros, zold, kek] = szin_rgb(x, y);
    format!("#{voros:02x}{zold:02x}{kek:02x}")
}

pub(crate) fn kep() -> Image {
    let kep = PALETTA_KEP.get_or_init(|| {
        let mut kep = RgbaImage::new(SZEL, MAG);
        for x in 2..180 {
            for y in 56..145 {
                let [voros, zold, kek] = szin_rgb(x, y);
                kep.put_pixel(x, y, Rgba([voros, zold, kek, 255]));
            }
        }
        kep
    });
    Image::from_rgba8(SharedPixelBuffer::<Rgba8Pixel>::clone_from_slice(
        kep.as_raw(),
        SZEL,
        MAG,
    ))
}

fn szin_rgb(x: u32, y: u32) -> [u8; 3] {
    let x = x.clamp(2, 179);
    let y = y.clamp(56, 144);
    let hue = interpolal(HUE_PROFILE.get_or_init(|| profil(HUE_ANCHORS)), x);
    let lightness = interpolal(LIGHTNESS_PROFILE.get_or_init(vilagossag_profil), y);
    hsl_rgb(hue, 163.0 / 253.0, lightness)
}

fn profil(horgonyok: &[(u32, u8, u8, u8)]) -> Vec<(u32, f64)> {
    horgonyok
        .iter()
        .map(|&(pont, voros, zold, kek)| (pont, rgb_hls(voros, zold, kek).0 * 360.0))
        .collect()
}

fn vilagossag_profil() -> Vec<(u32, f64)> {
    LIGHTNESS_ANCHORS
        .iter()
        .map(|&(pont, voros, zold, kek)| (pont, rgb_hls(voros, zold, kek).1))
        .collect()
}

fn interpolal(profil: &[(u32, f64)], pont: u32) -> f64 {
    for ablak in profil.windows(2) {
        let (bal_x, bal) = ablak[0];
        let (jobb_x, jobb) = ablak[1];
        if pont <= jobb_x {
            let arany = f64::from(pont - bal_x) / f64::from(jobb_x - bal_x);
            return bal + (jobb - bal) * arany;
        }
    }
    profil[profil.len() - 1].1
}

fn rgb_hls(voros: u8, zold: u8, kek: u8) -> (f64, f64) {
    let (voros, zold, kek) = (
        f64::from(voros) / 255.0,
        f64::from(zold) / 255.0,
        f64::from(kek) / 255.0,
    );
    let maximum = voros.max(zold).max(kek);
    let minimum = voros.min(zold).min(kek);
    let vilagossag = (minimum + maximum) / 2.0;
    if maximum == minimum {
        return (0.0, vilagossag);
    }
    let kulonbseg = maximum - minimum;
    let voros_tav = (maximum - voros) / kulonbseg;
    let zold_tav = (maximum - zold) / kulonbseg;
    let kek_tav = (maximum - kek) / kulonbseg;
    let szektor = if voros == maximum {
        kek_tav - zold_tav
    } else if zold == maximum {
        2.0 + voros_tav - kek_tav
    } else {
        4.0 + zold_tav - voros_tav
    };
    ((szektor / 6.0).rem_euclid(1.0), vilagossag)
}

fn hsl_rgb(hue: f64, saturation: f64, lightness: f64) -> [u8; 3] {
    let h = hue / 360.0;
    let q = if lightness < 0.5 {
        lightness * (1.0 + saturation)
    } else {
        lightness + saturation - lightness * saturation
    };
    let p = 2.0 * lightness - q;
    [
        csatorna(p, q, h + 1.0 / 3.0),
        csatorna(p, q, h),
        csatorna(p, q, h - 1.0 / 3.0),
    ]
}

fn csatorna(p: f64, q: f64, mut hue: f64) -> u8 {
    if hue < 0.0 {
        hue += 1.0;
    }
    if hue > 1.0 {
        hue -= 1.0;
    }
    let ertek = if hue < 1.0 / 6.0 {
        p + (q - p) * 6.0 * hue
    } else if hue < 0.5 {
        q
    } else if hue < 2.0 / 3.0 {
        p + (q - p) * (2.0 / 3.0 - hue) * 6.0
    } else {
        p
    };
    (ertek * 255.0 + 0.5).floor() as u8
}

#[cfg(test)]
mod tesztek {
    use super::szin_at;

    #[test]
    fn picasapy_spektrum_szinei_egyeznek() {
        for (x, y, vart) in [
            (2, 56, "#faeaea"),
            (90, 100, "#2fd27d"),
            (179, 144, "#2b092c"),
            (140, 80, "#818be4"),
        ] {
            assert_eq!(szin_at(x, y), vart, "palettapont ({x}, {y})");
        }
    }
}
