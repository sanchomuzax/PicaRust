//! A diavetítő kezelősávjának saját rajzú ikonjai (#403).
//!
//! A szoftveres megjelenítő egyetlen betűkészletből rajzol, tartalék nélkül,
//! ezért a grafikus jelek (bezárás, forgatás, lejátszás, léptetés, csillag,
//! nagyító, legördülő nyíl) élsimított maszkokként készülnek.

use slint::{Image, Rgba8Pixel, SharedPixelBuffer};

const MINTA: u32 = 4;

fn maszk_atmeretezve(szel: u32, mag: u32, benne: impl Fn(f32, f32) -> bool) -> Image {
    let mut puffer = SharedPixelBuffer::<Rgba8Pixel>::new(szel, mag);
    let f_sz = (szel * MINTA) as f32;
    let f_m = (mag * MINTA) as f32;
    for (index, pont) in puffer.make_mut_slice().iter_mut().enumerate() {
        let x = index as u32 % szel;
        let y = index as u32 / szel;
        let mut talalat = 0_u32;
        for my in 0..MINTA {
            for mx in 0..MINTA {
                let fx = ((x * MINTA + mx) as f32 + 0.5) / f_sz;
                let fy = ((y * MINTA + my) as f32 + 0.5) / f_m;
                if benne(fx, fy) {
                    talalat += 1;
                }
            }
        }
        let alfa = (talalat * u32::from(u8::MAX) / (MINTA * MINTA)) as u8;
        *pont = Rgba8Pixel {
            r: u8::MAX,
            g: u8::MAX,
            b: u8::MAX,
            a: alfa,
        };
    }
    Image::from_rgba8(puffer)
}

fn sokszogben(sarkok: &[(f32, f32)], x: f32, y: f32) -> bool {
    let elozok = sarkok.iter().cycle().skip(sarkok.len().saturating_sub(1));
    sarkok
        .iter()
        .zip(elozok)
        .filter(|((ax, ay), (bx, by))| {
            (*ay > y) != (*by > y) && x < (bx - ax) * (y - ay) / (by - ay) + ax
        })
        .count()
        % 2
        == 1
}

fn tavolsag_szakasz(px: f32, py: f32, ax: f32, ay: f32, bx: f32, by: f32) -> f32 {
    let (dx, dy) = (bx - ax, by - ay);
    let l2 = dx * dx + dy * dy;
    if l2 <= 1e-9 {
        return (px - ax).hypot(py - ay);
    }
    let t = (((px - ax) * dx + (py - ay) * dy) / l2).clamp(0.0, 1.0);
    (px - (ax + t * dx)).hypot(py - (ay + t * dy))
}

pub(super) fn bezar_x() -> Image {
    maszk_atmeretezve(10, 10, |x, y| {
        tavolsag_szakasz(x, y, 0.2, 0.2, 0.8, 0.8) <= 0.085
            || tavolsag_szakasz(x, y, 0.8, 0.2, 0.2, 0.8) <= 0.085
    })
}

pub(super) fn forgat_balra() -> Image {
    let fej = [(0.16, 0.44), (0.38, 0.30), (0.38, 0.56)];
    maszk_atmeretezve(14, 14, |x, y| {
        let d = (x - 0.52).hypot(y - 0.54);
        let szog = (y - 0.54).atan2(x - 0.52);
        let iv = (0.24..=0.35).contains(&d) && !(-2.55..-0.45).contains(&szog);
        iv || sokszogben(&fej, x, y)
    })
}

pub(super) fn forgat_jobbra() -> Image {
    let fej = [(0.84, 0.44), (0.62, 0.30), (0.62, 0.56)];
    maszk_atmeretezve(14, 14, |x, y| {
        let d = (x - 0.48).hypot(y - 0.54);
        let szog = (y - 0.54).atan2(x - 0.48);
        let iv = (0.24..=0.35).contains(&d) && !(-2.69..-0.59).contains(&szog);
        iv || sokszogben(&fej, x, y)
    })
}

pub(super) fn elozo() -> Image {
    let haromszog = [(0.18, 0.50), (0.82, 0.16), (0.82, 0.84)];
    maszk_atmeretezve(10, 12, |x, y| sokszogben(&haromszog, x, y))
}

pub(super) fn lejatszas() -> Image {
    let haromszog = [(0.82, 0.50), (0.18, 0.16), (0.18, 0.84)];
    maszk_atmeretezve(10, 12, |x, y| sokszogben(&haromszog, x, y))
}

pub(super) fn szunet() -> Image {
    maszk_atmeretezve(10, 12, |x, y| {
        (0.18..=0.82).contains(&y) && ((0.18..=0.38).contains(&x) || (0.62..=0.82).contains(&x))
    })
}

pub(super) fn kovetkezo() -> Image {
    let elso = [(0.48, 0.50), (0.10, 0.16), (0.10, 0.84)];
    let masodik = [(0.90, 0.50), (0.52, 0.16), (0.52, 0.84)];
    maszk_atmeretezve(16, 12, |x, y| {
        sokszogben(&elso, x, y) || sokszogben(&masodik, x, y)
    })
}

pub(super) fn nyil_le() -> Image {
    let haromszog = [(0.15, 0.25), (0.85, 0.25), (0.50, 0.80)];
    maszk_atmeretezve(10, 6, |x, y| sokszogben(&haromszog, x, y))
}

pub(super) fn hosszu_kotojel() -> Image {
    maszk_atmeretezve(12, 12, |x, y| {
        (0.16..=0.84).contains(&x) && (0.45..=0.55).contains(&y)
    })
}

/// A csillag gomb ikonja: kitöltés + körvonal (`SlideshowControls.qml:350-362`).
pub(super) fn csillag_gomb(csillagos: bool) -> Image {
    let szel = 16_u32;
    let mag = 16_u32;
    let kulso: Vec<(f32, f32)> = (0..10_u8)
        .map(|i| {
            let sugar = if i % 2 == 0 { 0.48 } else { 0.21 };
            let szog = f32::from(i) * std::f32::consts::PI / 5.0 - std::f32::consts::FRAC_PI_2;
            (0.5 + sugar * szog.cos(), 0.52 + sugar * szog.sin())
        })
        .collect();
    let belso: Vec<(f32, f32)> = (0..10_u8)
        .map(|i| {
            let sugar = if i % 2 == 0 { 0.37 } else { 0.15 };
            let szog = f32::from(i) * std::f32::consts::PI / 5.0 - std::f32::consts::FRAC_PI_2;
            (0.5 + sugar * szog.cos(), 0.52 + sugar * szog.sin())
        })
        .collect();
    let belso_szin = if csillagos {
        [0xff_u8, 0xd3, 0x4e]
    } else {
        [0xff_u8, 0xff, 0xff]
    };
    let keret_szin = [0x9a_u8, 0x9a, 0x9a];

    let mut puffer = SharedPixelBuffer::<Rgba8Pixel>::new(szel, mag);
    let f = (szel * MINTA) as f32;
    for (index, pont) in puffer.make_mut_slice().iter_mut().enumerate() {
        let x = index as u32 % szel;
        let y = index as u32 / szel;
        let (mut r_sum, mut g_sum, mut b_sum, mut a_sum) = (0_u32, 0_u32, 0_u32, 0_u32);
        for my in 0..MINTA {
            for mx in 0..MINTA {
                let fx = ((x * MINTA + mx) as f32 + 0.5) / f;
                let fy = ((y * MINTA + my) as f32 + 0.5) / f;
                if sokszogben(&belso, fx, fy) {
                    r_sum += u32::from(belso_szin[0]);
                    g_sum += u32::from(belso_szin[1]);
                    b_sum += u32::from(belso_szin[2]);
                    a_sum += 255;
                } else if sokszogben(&kulso, fx, fy) {
                    r_sum += u32::from(keret_szin[0]);
                    g_sum += u32::from(keret_szin[1]);
                    b_sum += u32::from(keret_szin[2]);
                    a_sum += 255;
                }
            }
        }
        let minta_db = MINTA * MINTA;
        if a_sum == 0 {
            *pont = Rgba8Pixel::default();
        } else {
            *pont = Rgba8Pixel {
                r: (r_sum / (a_sum / 255).max(1)) as u8,
                g: (g_sum / (a_sum / 255).max(1)) as u8,
                b: (b_sum / (a_sum / 255).max(1)) as u8,
                a: (a_sum / minta_db) as u8,
            };
        }
    }
    Image::from_rgba8(puffer)
}
