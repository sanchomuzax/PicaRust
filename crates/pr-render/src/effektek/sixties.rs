pub const NEV: &str = "sixties";
pub const LANC_NEV: &str = "Sixties";

const AUTOFIX_MINTA_KUSZOB: u64 = 1000;
const MT_MERET: usize = 624;
const MT_SZORZO: u32 = 1_664_525;
const MT_MASZK: u32 = 0x9908_b0df;
const SIXTIES_MASTER: [(f64, f64); 3] = [(0.0, 0.0), (150.0, 104.0), (243.0, 255.0)];
const SIXTIES_RED: [(f64, f64); 3] = [(0.0, 59.0), (96.0, 156.0), (210.0, 255.0)];
const SIXTIES_GREEN: [(f64, f64); 3] = [(0.0, 22.0), (150.0, 166.0), (255.0, 216.0)];
const SIXTIES_BLUE: [(f64, f64); 3] = [(0.0, 9.0), (126.0, 98.0), (255.0, 231.0)];

pub fn alkalmaz(
    kep: &image::RgbImage,
    parameterek: &[String],
) -> Result<image::RgbImage, crate::Hiba> {
    let fade = float_parameter(parameterek, 0, 20.0)?;
    let color = color_parameter(parameterek, 1, [255, 255, 255])?;
    let rounded = bool_parameter(parameterek, 2, true);

    let fixed = autofix(kep);
    let curved = apply_curves(&fixed);
    let grain = apply_noise(&curved);
    let faded = alpha_blend(kep, &grain, (1.0 - fade / 100.0).clamp(0.0, 1.0));

    if rounded {
        Ok(round_corners(&faded, color))
    } else {
        Ok(faded)
    }
}

fn float_parameter(
    parameterek: &[String],
    index: usize,
    alap: f64,
) -> Result<f64, crate::Hiba> {
    let Some(nyers) = parameterek.get(index) else {
        return Ok(alap);
    };
    match nyers.trim().parse::<f64>() {
        Ok(ertek) if ertek.is_finite() => Ok(ertek),
        Ok(_) => Ok(alap),
        Err(_) => Err(parameter_hiba(nyers)),
    }
}

fn color_parameter(
    parameterek: &[String],
    index: usize,
    alap: [u8; 3],
) -> Result<[u8; 3], crate::Hiba> {
    let Some(nyers) = parameterek.get(index) else {
        return Ok(alap);
    };
    let hex = nyers.trim();
    if hex.is_empty() || !hex.bytes().all(|byte| byte.is_ascii_hexdigit()) {
        return Err(parameter_hiba(nyers));
    }
    let vege = hex.len().min(8);
    let mezo = format!("{:0>8}", &hex[..vege]);
    let parse = |kezdet| u8::from_str_radix(&mezo[kezdet..kezdet + 2], 16);
    match (parse(2), parse(4), parse(6)) {
        (Ok(voros), Ok(zold), Ok(kek)) => Ok([voros, zold, kek]),
        _ => Err(parameter_hiba(nyers)),
    }
}

fn bool_parameter(parameterek: &[String], index: usize, alap: bool) -> bool {
    parameterek
        .get(index)
        .and_then(|nyers| nyers.trim().parse::<f64>().ok())
        .map_or(alap, |ertek| ertek != 0.0)
}

fn parameter_hiba(nyers: &str) -> crate::Hiba {
    crate::Hiba::HibasParameter {
        effekt: NEV.to_owned(),
        ok: nyers.to_owned(),
    }
}

fn autofix(kep: &image::RgbImage) -> image::RgbImage {
    let (szelesseg, magassag) = kep.dimensions();
    if szelesseg == 0 || magassag == 0 {
        return kep.clone();
    }
    let pixelszam = u64::from(szelesseg) * u64::from(magassag);
    let (minta_szelesseg, minta_magassag) = if pixelszam <= AUTOFIX_MINTA_KUSZOB {
        (szelesseg, magassag)
    } else {
        let arany = (AUTOFIX_MINTA_KUSZOB as f64 / pixelszam as f64) as f32;
        let skala = f64::from(arany.sqrt());
        (
            ((f64::from(szelesseg) * skala + 0.5) as u32).max(1),
            ((f64::from(magassag) * skala + 0.5) as u32).max(1),
        )
    };
    let minta = if pixelszam <= AUTOFIX_MINTA_KUSZOB {
        Vec::new()
    } else {
        pontminta_racs(kep, minta_szelesseg, minta_magassag)
    };

    let mut minimum = [u8::MAX; 3];
    let mut maximum = [u8::MIN; 3];
    if minta.is_empty() {
        for pixel in kep.pixels() {
            for csatorna in 0..3 {
                minimum[csatorna] = minimum[csatorna].min(pixel[csatorna]);
                maximum[csatorna] = maximum[csatorna].max(pixel[csatorna]);
            }
        }
    } else {
        for pixel in &minta {
            for csatorna in 0..3 {
                minimum[csatorna] = minimum[csatorna].min(pixel[csatorna]);
                maximum[csatorna] = maximum[csatorna].max(pixel[csatorna]);
            }
        }
    }

    let mut lut = [[0_u8; 256]; 3];
    for csatorna in 0..3 {
        if minimum[csatorna] == maximum[csatorna] {
            lut[csatorna].fill(u8::MAX);
        } else {
            let lo = f64::from(minimum[csatorna]);
            let tartomany = f64::from(maximum[csatorna] - minimum[csatorna]);
            for (index, ertek) in lut[csatorna].iter_mut().enumerate() {
                let skala = (((index as f64 - lo) / tartomany) * 255.0 + 0.5)
                    .floor()
                    .clamp(0.0, 255.0);
                *ertek = skala as u8;
            }
        }
    }

    image::RgbImage::from_fn(szelesseg, magassag, |x, y| {
        let pixel = kep.get_pixel(x, y);
        image::Rgb([
            lut[0][usize::from(pixel[0])],
            lut[1][usize::from(pixel[1])],
            lut[2][usize::from(pixel[2])],
        ])
    })
}

fn pontminta_racs(kep: &image::RgbImage, szelesseg: u32, magassag: u32) -> Vec<[u8; 3]> {
    let lepes_x = kep.width() as f64 / f64::from(szelesseg);
    let lepes_y = kep.height() as f64 / f64::from(magassag);
    let oszlopok = oszlop_indexek(szelesseg, lepes_x);
    let sorok = sor_indexek(magassag, lepes_y);
    let mut minta = Vec::with_capacity((szelesseg * magassag) as usize);
    for sor in sorok {
        for oszlop in &oszlopok {
            minta.push(
                if *oszlop < kep.width() && sor < kep.height() {
                    kep.get_pixel(*oszlop, sor).0
                } else {
                    [0; 3]
                },
            );
        }
    }
    minta
}

fn oszlop_indexek(darab: u32, lepes: f64) -> Vec<u32> {
    let lepes = lepes as f32;
    let fix_lepes = (f64::from(lepes) * 65_536.0).floor() as u64;
    let kezdo = ((0.5 * f64::from(lepes)) as f32 * 65_536.0_f32).floor() as u64;
    (0..darab)
        .map(|index| ((kezdo + u64::from(index) * fix_lepes) >> 16) as u32)
        .collect()
}

fn sor_indexek(darab: u32, lepes: f64) -> Vec<u32> {
    let lepes = f64::from(lepes as f32);
    (0..darab)
        .map(|index| {
            let koord = ((f64::from(index) + 0.5) * lepes) as f32;
            ((f64::from(koord) * 65_536.0).floor() as u64 >> 16) as u32
        })
        .collect()
}

pub(super) fn apply_curves(kep: &image::RgbImage) -> image::RgbImage {
    let master_second = spline_second_derivatives(&SIXTIES_MASTER);
    let red_second = spline_second_derivatives(&SIXTIES_RED);
    let green_second = spline_second_derivatives(&SIXTIES_GREEN);
    let blue_second = spline_second_derivatives(&SIXTIES_BLUE);
    let gorbek = [
        (&SIXTIES_RED, &red_second),
        (&SIXTIES_GREEN, &green_second),
        (&SIXTIES_BLUE, &blue_second),
    ];
    let mut lut = [[0_u8; 256]; 3];
    for (csatorna, tabula) in lut.iter_mut().enumerate() {
        for (szin, cel) in tabula.iter_mut().enumerate() {
            let master = evaluate_spline(&SIXTIES_MASTER, &master_second, szin as f64) as f32;
            let ertek = evaluate_spline(gorbek[csatorna].0, gorbek[csatorna].1, f64::from(master));
            *cel = (ertek + 0.5).trunc().clamp(0.0, 255.0) as u8;
        }
    }
    image::RgbImage::from_fn(kep.width(), kep.height(), |x, y| {
        let pixel = kep.get_pixel(x, y);
        image::Rgb([
            lut[0][usize::from(pixel[0])],
            lut[1][usize::from(pixel[1])],
            lut[2][usize::from(pixel[2])],
        ])
    })
}

fn spline_second_derivatives(points: &[(f64, f64)]) -> Vec<f64> {
    let mut second = vec![0.0; points.len()];
    let mut scratch = vec![0.0; points.len()];
    for index in 1..points.len() - 1 {
        let sigma = (points[index].0 - points[index - 1].0)
            / (points[index + 1].0 - points[index - 1].0);
        let pivot = sigma * second[index - 1] + 2.0;
        second[index] = (sigma - 1.0) / pivot;
        let slope_diff = (points[index + 1].1 - points[index].1)
            / (points[index + 1].0 - points[index].0)
            - (points[index].1 - points[index - 1].1)
                / (points[index].0 - points[index - 1].0);
        scratch[index] =
            (6.0 * slope_diff / (points[index + 1].0 - points[index - 1].0)
                - sigma * scratch[index - 1])
                / pivot;
    }
    for index in (1..points.len() - 1).rev() {
        second[index] = second[index] * second[index + 1] + scratch[index];
    }
    second
}

fn evaluate_spline(points: &[(f64, f64)], second: &[f64], x: f64) -> f64 {
    let felso = points
        .partition_point(|pont| pont.0 <= x)
        .clamp(1, points.len() - 1);
    let also = felso - 1;
    let szelesseg = points[felso].0 - points[also].0;
    let bal = (points[felso].0 - x) / szelesseg;
    let jobb = (x - points[also].0) / szelesseg;
    bal * points[also].1
        + jobb * points[felso].1
        + ((bal * bal * bal - bal) * second[also]
            + (jobb * jobb * jobb - jobb) * second[felso])
            * szelesseg
            * szelesseg
            / 6.0
}

fn apply_noise(kep: &image::RgbImage) -> image::RgbImage {
    let reteg =
        zaj_reteg(kep.width(), kep.height(), 5, 235.0, 255.0, true, 7).unwrap_or_default();
    let mut zajos = image::RgbImage::new(kep.width(), kep.height());
    for (pixel, zaj) in zajos.pixels_mut().zip(reteg) {
        *pixel = image::Rgb(zaj);
    }
    let multiply = image::RgbImage::from_fn(kep.width(), kep.height(), |x, y| {
        let alap = kep.get_pixel(x, y);
        let felso = zajos.get_pixel(x, y);
        image::Rgb([
            (u16::from(alap[0]) * u16::from(felso[0]) / 255) as u8,
            (u16::from(alap[1]) * u16::from(felso[1]) / 255) as u8,
            (u16::from(alap[2]) * u16::from(felso[2]) / 255) as u8,
        ])
    });
    alpha_blend(kep, &multiply, 0.6)
}

// A natív zajréteg a PicasaPy szerint: képpontonként egy húzás, sorfolytonosan.
// Szürke ágban a teljes húzás, színes ágban a húzás bájtjai adják az értéket a tartományban,
// a tartomány vége 255-re vágva. A csatorna maszk bitje tartja meg a csatornát,
// a letiltott csatorna nulla. Hibás tartomány esetén nincs réteg.
pub(super) fn zaj_reteg(
    szelesseg: u32,
    magassag: u32,
    mag: u32,
    also: f64,
    felso: f64,
    szurke: bool,
    csatornak: u8,
) -> Option<Vec<[u8; 3]>> {
    let also = (also.trunc() as i64).min(255);
    let felso = (felso.trunc() as i64).min(255);
    if also < 0 || felso < also {
        return None;
    }
    let tartomany = (felso - also + 1) as u32;
    let huzasok = mt19937(mag, (szelesseg * magassag) as usize);
    Some(
        huzasok
            .iter()
            .map(|huzas| {
                let ertekek = if szurke {
                    [huzas % tartomany + also as u32; 3]
                } else {
                    let bajtok = huzas.to_le_bytes();
                    [2, 1, 0].map(|index| u32::from(bajtok[index]) % tartomany + also as u32)
                };
                std::array::from_fn(|csatorna| {
                    if csatornak & (1 << csatorna) == 0 {
                        0
                    } else {
                        ertekek[csatorna] as u8
                    }
                })
            })
            .collect(),
    )
}

pub(super) fn mt19937(seed: u32, darab: usize) -> Vec<u32> {
    let mut allapot = vec![0_u32; MT_MERET];
    allapot[0] = seed;
    for index in 1..MT_MERET {
        let elozo = allapot[index - 1];
        allapot[index] = MT_SZORZO
            .wrapping_mul(elozo ^ (elozo >> 30))
            .wrapping_add(index as u32);
    }

    let mut kimenet = Vec::with_capacity(darab);
    let mut index = MT_MERET;
    for _ in 0..darab {
        if index >= MT_MERET {
            for hely in 0..MT_MERET {
                let y = (allapot[hely] & 0x8000_0000)
                    | (allapot[(hely + 1) % MT_MERET] & 0x7fff_ffff);
                let mut ertek = allapot[(hely + 397) % MT_MERET] ^ (y >> 1);
                if y & 1 != 0 {
                    ertek ^= MT_MASZK;
                }
                allapot[hely] = ertek;
            }
            index = 0;
        }
        let mut ertek = allapot[index];
        index += 1;
        ertek ^= ertek >> 11;
        ertek ^= (ertek << 7) & 0x9d2c_5680;
        ertek ^= (ertek << 15) & 0xefc6_0000;
        ertek ^= ertek >> 18;
        kimenet.push(ertek);
    }
    kimenet
}

fn alpha_blend(alap: &image::RgbImage, felso: &image::RgbImage, alfa: f64) -> image::RgbImage {
    let alfa = (alfa as f32).clamp(0.0, 1.0);
    if alfa.to_bits().abs_diff(1.0_f32.to_bits()) < 8 {
        return felso.clone();
    }
    if alfa.to_bits().abs_diff(0.0_f32.to_bits()) < 8 {
        return alap.clone();
    }
    let mut suly = (alfa * 256.0_f32).trunc() as i32;
    if suly > 0 {
        suly -= 1;
    }
    image::RgbImage::from_fn(alap.width(), alap.height(), |x, y| {
        let also_pixel = alap.get_pixel(x, y);
        let felso_pixel = felso.get_pixel(x, y);
        let utolso_paratlan = alap.width() % 2 == 1 && x == alap.width() - 1;
        let mut csatornak = [0_u8; 3];
        for csatorna in 0..3 {
            let also = i32::from(also_pixel[csatorna]);
            let felso = i32::from(felso_pixel[csatorna]);
            let ertek = if utolso_paratlan {
                felso + (((also - felso) * suly) >> 8)
            } else {
                (also * (255 - suly) + felso * suly) >> 8
            };
            csatornak[csatorna] = ertek as u8;
        }
        image::Rgb(csatornak)
    })
}

fn round_corners(kep: &image::RgbImage, color: [u8; 3]) -> image::RgbImage {
    let radius = (f64::from(kep.width().min(kep.height())) / 14.0).round_ties_even() as u32;
    let radius = radius.min(kep.width() / 2).min(kep.height() / 2);
    if radius == 0 {
        return kep.clone();
    }
    let w = i64::from(kep.width());
    let h = i64::from(kep.height());
    let r = i64::from(radius);
    let r2 = r * r;
    image::RgbImage::from_fn(kep.width(), kep.height(), |x, y| {
        let x = i64::from(x);
        let y = i64::from(y);
        let belul = x >= r && x <= w - r || y >= r && y <= h - r;
        let korok = [(r, r), (w - r, r), (r, h - r), (w - r, h - r)];
        if belul
            || korok
                .iter()
                .any(|(cx, cy)| (x - cx) * (x - cx) + (y - cy) * (y - cy) <= r2)
        {
            *kep.get_pixel(x as u32, y as u32)
        } else {
            image::Rgb(color)
        }
    })
}

#[cfg(test)]
mod tesztek {
    use super::alkalmaz;

    fn bemenet() -> image::RgbImage {
        let pixelek = [
            [0, 40, 255],
            [25, 80, 190],
            [50, 120, 120],
            [100, 200, 0],
            [150, 20, 160],
            [255, 220, 255],
        ];
        image::RgbImage::from_raw(
            3,
            2,
            pixelek.into_iter().flatten().collect(),
        )
        .unwrap_or_default()
    }

    fn rgb_hex(hex: &str) -> image::RgbImage {
        let bytes = hex.as_bytes();
        let mut pixelek = Vec::with_capacity(bytes.len() / 2);
        for index in (0..bytes.len()).step_by(2) {
            let par = std::str::from_utf8(&bytes[index..index + 2]).unwrap_or("00");
            pixelek.push(u8::from_str_radix(par, 16).unwrap_or_default());
        }
        image::RgbImage::from_raw(3, 2, pixelek).unwrap_or_default()
    }

    // A táblázat PicasaPy 0740144f `parse_filters` + `apply_filters` kimenete.
    // Előállító parancs:
    // `mkdir -p .tmp/picasapy-0740144f && git -C "$PICAPY_SRC" archive 0740144f | tar -x -C .tmp/picasapy-0740144f && PYTHONPATH=.tmp/picasapy-0740144f/src "$PICAPY_PYTHON" -c 'import numpy as np; from picasapy.ini.filters import parse_filters; from picasapy.render.chain import apply_filters; kep=np.array([[[0,40,255],[25,80,190],[50,120,120]],[[100,200,0],[150,20,160],[255,220,255]]],dtype=np.uint8); print([(lanc,apply_filters(kep,parse_filters(lanc)).image.tobytes().hex()) for lanc in ["Sixties=1;","Sixties=1,0,00ffffff,0;","Sixties=1,50,00aabbcc,0;","Sixties=1,-50,00ffffff,0;","Sixties=1,150,00ffffff,0;"]])'`.
    const ELVART_KIMENETEK: &[(&str, &str)] = &[
        ("Sixties=1;", "2d22fa3b418d38746a6ac7069d1467ffdcff"),
        (
            "Sixties=1,0,00ffffff,0;",
            "3a21fb453e825067356dc808a01559ffe0ff",
        ),
        (
            "Sixties=1,50,00aabbcc,0;",
            "1c24fc2e469f416f5668c7039a147cffdeff",
        ),
        (
            "Sixties=1,-50,00ffffff,0;",
            "3a21fb453e825067356dc808a01559ffe0ff",
        ),
        (
            "Sixties=1,150,00ffffff,0;",
            "0028ff1950be32787864c8009614a0ffdcff",
        ),
    ];

    // A térbeli minták PicasaPy teljes láncából származnak, eltérő képméretekkel.
    type TerbeliPixel = (u32, u32, [u8; 3]);
    const TERBELI_ELVARASOK: &[(&str, u32, u32, &[TerbeliPixel])] = &[
        (
            "paratlan",
            29,
            21,
            &[
                (0, 0, [255, 255, 255]),
                (1, 0, [255, 255, 255]),
                (2, 0, [52, 18, 9]),
                (3, 0, [57, 19, 11]),
                (2, 2, [54, 29, 12]),
                (14, 10, [127, 104, 60]),
                (28, 0, [255, 255, 255]),
                (28, 20, [223, 232, 166]),
            ],
        ),
        (
            "paros",
            28,
            21,
            &[
                (0, 0, [255, 255, 255]),
                (2, 0, [52, 18, 9]),
                (3, 0, [57, 19, 11]),
                (25, 0, [230, 47, 67]),
                (27, 0, [255, 255, 255]),
                (26, 2, [229, 60, 78]),
                (27, 20, [242, 222, 228]),
                (14, 10, [133, 106, 62]),
            ],
        ),
        (
            "1xN",
            1,
            15,
            &[
                (0, 0, [12, 4, 1]),
                (0, 1, [14, 13, 5]),
                (0, 7, [33, 71, 28]),
                (0, 14, [62, 145, 84]),
            ],
        ),
    ];

    #[test]
    fn sixties_lanc_kimenetek_megegyeznek_a_picasapy_tablaval() {
        let kep = bemenet();
        for (lanc, hex) in ELVART_KIMENETEK {
            let eredmeny = crate::alkalmaz_szigoruan(lanc, &kep);
            assert_eq!(eredmeny, Ok(rgb_hex(hex)), "Lánc: {lanc}");
        }
    }

    #[test]
    fn sixties_terbeli_kimenetei_paratlan_paros_es_1xn_kepeken_egyeznek() {
        for (nev, szelesseg, magassag, mintak) in TERBELI_ELVARASOK {
            let kep = image::RgbImage::from_fn(*szelesseg, *magassag, |x, y| {
                let voros = u8::try_from((x * 7 + y) % 256).unwrap_or_default();
                let zold = u8::try_from((y * 9 + x * 2) % 256).unwrap_or_default();
                let kek = u8::try_from(((x + y) * 3) % 256).unwrap_or_default();
                image::Rgb([voros, zold, kek])
            });
            let futas = crate::alkalmaz_szigoruan("Sixties=1;", &kep);
            assert!(futas.is_ok(), "Hibás feldolgozás, méret: {nev}");
            let eredmeny = futas.unwrap_or_default();
            for &(x, y, elvart) in *mintak {
                assert_eq!(eredmeny.get_pixel(x, y).0, elvart, "Méret: {nev}, pont: ({x},{y})");
            }
        }
    }

    #[test]
    fn sixties_hianyzo_parametereknel_a_picasapy_alapertekeit_hasznalja() {
        let kep = bemenet();
        let alap = alkalmaz(&kep, &[]);
        let kifejtett = alkalmaz(
            &kep,
            &[
                "20".to_owned(),
                "00ffffff".to_owned(),
                "1".to_owned(),
            ],
        );

        assert_eq!(alap, kifejtett);
        assert_ne!(alap, Ok(kep));
    }

    #[test]
    fn sixties_ures_es_nem_szam_fade_hibat_ad() {
        let kep = bemenet();
        for fade in ["", "hibas"] {
            assert!(alkalmaz(&kep, &[fade.to_owned()]).is_err(), "Fade: {fade}");
        }
    }

    #[test]
    fn sixties_ures_szinnel_hibat_ad() {
        let kep = bemenet();
        assert!(alkalmaz(&kep, &["20".to_owned(), "".to_owned()]).is_err());
    }

    #[test]
    fn sixties_nem_veges_fade_es_jelolo_alaperteket_hasznal() {
        let kep = image::RgbImage::from_fn(28, 28, |x, y| {
            let voros = u8::try_from(x).unwrap_or_default();
            let zold = u8::try_from(y).unwrap_or_default();
            let kek = u8::try_from(x + y).unwrap_or_default();
            image::Rgb([voros, zold, kek])
        });
        let alap = crate::alkalmaz("Sixties=1;", &kep);
        let nem_veges = crate::alkalmaz("Sixties=1,nan,00ffffff,nem-szam;", &kep);

        assert_eq!(nem_veges, alap);
        assert_ne!(alap, Ok(kep));
    }
}
