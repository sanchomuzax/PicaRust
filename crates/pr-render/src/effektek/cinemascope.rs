/// A PicasaPy `Cinemascope` effekt.
pub const NEV: &str = "cinemascope";
pub const LANC_NEV: &str = "Cinemascope";

const AUTOFIX_MINTA_KUSZOB: u64 = 1000;
const MT_MERET: usize = 624;
const MT_SZORZO: u32 = 1_664_525;
const MT_MASZK: u32 = 0x9908_b0df;
const CINEMA_MASTER: [(f64, f64); 5] = [
    (0.0, 0.0),
    (29.0, 19.0),
    (110.0, 150.0),
    (233.0, 245.0),
    (255.0, 255.0),
];
const CINEMA_RED: [(f64, f64); 3] = [(0.0, 0.0), (111.0, 141.0), (255.0, 255.0)];
const CINEMA_BLUE: [(f64, f64); 3] = [(0.0, 0.0), (136.0, 121.0), (255.0, 255.0)];
const CINEMA_GREEN: [(f64, f64); 2] = [(0.0, 0.0), (255.0, 255.0)];
type Gorbe<'a> = (&'a [(f64, f64)], &'a [f64]);

pub fn alkalmaz(
    kep: &image::RgbImage,
    parameterek: &[String],
) -> Result<image::RgbImage, crate::Hiba> {
    if kep.width() == 0 || kep.height() == 0 {
        return Ok(kep.clone());
    }

    let letterbox = letterbox_jelolo(parameterek);
    let crop_height = if letterbox {
        kerekites_picasa(f64::from(kep.width()) / 1.7).min(kep.height())
    } else {
        kep.height()
    };
    let crop_top = (kep.height() - crop_height) / 2;
    let resized_height = if letterbox {
        kerekites_picasa(f64::from(crop_height) * 0.95).max(1)
    } else {
        crop_height
    };
    let cropped = image::RgbImage::from_fn(kep.width(), crop_height, |x, y| {
        *kep.get_pixel(x, y + crop_top)
    });
    let resized = resize_vertical_box(&cropped, resized_height);
    let fixed = autofix(&resized);
    let matrixed = apply_saturation(&fixed);
    let curved = apply_curves(&matrixed);
    let noised = apply_noise(&curved);

    if !letterbox {
        return Ok(noised);
    }
    let bar = kerekites_picasa(f64::from(crop_height) * 0.15);
    let output_height = resized_height.saturating_add(bar.saturating_mul(2));
    let mut output = image::RgbImage::from_pixel(kep.width(), output_height, image::Rgb([0, 0, 0]));
    for y in 0..resized_height {
        for x in 0..kep.width() {
            output.put_pixel(x, y + bar, *noised.get_pixel(x, y));
        }
    }
    Ok(output)
}

fn letterbox_jelolo(parameterek: &[String]) -> bool {
    parameterek
        .first()
        .and_then(|nyers| nyers.trim().parse::<f64>().ok())
        != Some(0.0)
}

fn kerekites_picasa(ertek: f64) -> u32 {
    let also = ertek.floor();
    let tort = ertek - also;
    let kerekitett = if tort < 0.5 {
        also
    } else if tort > 0.5 || (also as u64) % 2 == 1 {
        also + 1.0
    } else {
        also
    };
    kerekitett.clamp(0.0, f64::from(u32::MAX)) as u32
}

fn resize_vertical_box(kep: &image::RgbImage, magassag: u32) -> image::RgbImage {
    if kep.height() == magassag {
        return kep.clone();
    }
    let cel_forras = magassag as f32 / kep.height() as f32;
    let forras_cel = 1.0_f32 / cel_forras;
    // a forrássorok és a súlyaik csak a kimeneti sortól függnek: soronként egyszer készülnek,
    // nem képpontonként (#658); a képpontok számolása változatlan
    let sorsulyok: Vec<Vec<(u32, i64)>> = (0..magassag)
        .map(|y| {
            let kozep = (y as f32 + 0.5_f32) * forras_cel;
            let mut forras_sorok: Vec<u32> = (0..kep.height())
                .filter(|forras_y| {
                    let tap_kozep = *forras_y as f32 + 0.5_f32;
                    let tavolsag = (tap_kozep - kozep) * cel_forras;
                    tavolsag.abs() < 0.5_f32
                })
                .collect();
            if forras_sorok.is_empty() {
                forras_sorok.push((kozep as u32).min(kep.height() - 1));
            }
            let resz = 16_383_i64 / forras_sorok.len() as i64;
            let maradek = 16_383_i64 - resz * forras_sorok.len() as i64;
            let cel = (kozep.trunc() as u32)
                .clamp(*forras_sorok.first().unwrap_or(&0), *forras_sorok.last().unwrap_or(&0));
            forras_sorok
                .iter()
                .map(|forras_y| (*forras_y, resz + i64::from(*forras_y == cel) * maradek))
                .collect()
        })
        .collect();
    image::RgbImage::from_fn(kep.width(), magassag, |x, y| {
        let kerekitese = if x < (kep.width() & !3) { 255 } else { 0 };
        let sulyok = sorsulyok.get(y as usize).map_or(&[][..], Vec::as_slice);
        image::Rgb(std::array::from_fn(|csatorna| {
            let osszeg = sulyok
                .iter()
                .map(|(forras_y, suly)| {
                    i64::from(kep.get_pixel(x, *forras_y)[csatorna]) * suly
                })
                .sum::<i64>();
            ((osszeg + kerekitese) >> 14).clamp(0, 255) as u8
        }))
    })
}

fn autofix(kep: &image::RgbImage) -> image::RgbImage {
    let pixelek = u64::from(kep.width()) * u64::from(kep.height());
    let mut minimum = [u8::MAX; 3];
    let mut maximum = [u8::MIN; 3];
    if pixelek <= AUTOFIX_MINTA_KUSZOB {
        for pixel in kep.pixels() {
            for csatorna in 0..3 {
                minimum[csatorna] = minimum[csatorna].min(pixel[csatorna]);
                maximum[csatorna] = maximum[csatorna].max(pixel[csatorna]);
            }
        }
    } else {
        let (minta_w, minta_h) = autofix_minta_meret(kep.width(), kep.height(), pixelek);
        let oszlopok = minta_oszlopok(kep.width(), minta_w);
        let sorok = minta_sorok(kep.height(), minta_h);
        for y in sorok {
            for x in &oszlopok {
                let pixel = if *x < kep.width() && y < kep.height() {
                    kep.get_pixel(*x, y).0
                } else {
                    [0; 3]
                };
                for csatorna in 0..3 {
                    minimum[csatorna] = minimum[csatorna].min(pixel[csatorna]);
                    maximum[csatorna] = maximum[csatorna].max(pixel[csatorna]);
                }
            }
        }
    }

    image::RgbImage::from_fn(kep.width(), kep.height(), |x, y| {
        let pixel = kep.get_pixel(x, y);
        image::Rgb(std::array::from_fn(|csatorna| {
            if minimum[csatorna] == maximum[csatorna] {
                u8::MAX
            } else {
                let also = f64::from(minimum[csatorna]);
                let tartomany = f64::from(maximum[csatorna] - minimum[csatorna]);
                (((f64::from(pixel[csatorna]) - also) / tartomany) * 255.0 + 0.5)
                    .floor()
                    .clamp(0.0, 255.0) as u8
            }
        }))
    })
}

fn autofix_minta_meret(szelesseg: u32, magassag: u32, pixelek: u64) -> (u32, u32) {
    let arany = (AUTOFIX_MINTA_KUSZOB as f64 / pixelek as f64) as f32;
    let skala = f64::from(arany.sqrt());
    (
        ((f64::from(szelesseg) * skala + 0.5) as u32).max(1),
        ((f64::from(magassag) * skala + 0.5) as u32).max(1),
    )
}

fn minta_oszlopok(szelesseg: u32, darab: u32) -> Vec<u32> {
    let lepes = (f64::from(szelesseg) / f64::from(darab)) as f32;
    let fix_lepes = (f64::from(lepes) * 65_536.0).floor() as u64;
    let kezdo = ((0.5 * f64::from(lepes)) as f32 * 65_536.0_f32).floor() as u64;
    (0..darab)
        .map(|index| ((kezdo + u64::from(index) * fix_lepes) >> 16) as u32)
        .collect()
}

fn minta_sorok(magassag: u32, darab: u32) -> Vec<u32> {
    let lepes = f64::from((f64::from(magassag) / f64::from(darab)) as f32);
    (0..darab)
        .map(|index| {
            let koord = ((f64::from(index) + 0.5) * lepes) as f32;
            ((f64::from(koord) * 65_536.0).floor() as u64 >> 16) as u32
        })
        .collect()
}

fn apply_saturation(kep: &image::RgbImage) -> image::RgbImage {
    let k = 0.75_f64;
    let w = 1.0 - k;
    let red_w = w * 0.3086;
    let green_w = w * 0.6094;
    let blue_w = w * 0.0820;
    let matrix = [
        [(k + red_w) as f32, green_w as f32, blue_w as f32],
        [red_w as f32, (k + green_w) as f32, blue_w as f32],
        [red_w as f32, green_w as f32, (k + blue_w) as f32],
    ];
    let coefficients = matrix.map(|row| {
        row.map(|value| {
            let scaled = f64::from(value) * 2048.0;
            (scaled + if scaled < 0.0 { -0.5 } else { 0.5 }).trunc() as i64
        })
    });

    image::RgbImage::from_fn(kep.width(), kep.height(), |x, y| {
        let source = kep.get_pixel(x, y);
        image::Rgb(std::array::from_fn(|sor| {
            let mut osszeg = 2_i64;
            for oszlop in 0..3 {
                osszeg += (coefficients[sor][oszlop] * i64::from(source[oszlop])) >> 9;
            }
            (osszeg >> 2).clamp(0, 255) as u8
        }))
    })
}

fn apply_curves(kep: &image::RgbImage) -> image::RgbImage {
    let master_second = spline_second_derivatives(&CINEMA_MASTER);
    let red_second = spline_second_derivatives(&CINEMA_RED);
    let green_second = spline_second_derivatives(&CINEMA_GREEN);
    let blue_second = spline_second_derivatives(&CINEMA_BLUE);
    let channel_curves: [Gorbe<'_>; 3] = [
        (&CINEMA_RED, &red_second),
        (&CINEMA_GREEN, &green_second),
        (&CINEMA_BLUE, &blue_second),
    ];
    let master_values: Vec<f32> = (0..256)
        .map(|input| evaluate_spline(&CINEMA_MASTER, &master_second, input as f64) as f32)
        .collect();
    let mut tables = [[0_u8; 256]; 3];
    for (table, (points, second)) in tables.iter_mut().zip(channel_curves) {
        for (output, master) in table.iter_mut().zip(&master_values) {
            let value = evaluate_spline(points, second, f64::from(*master));
            *output = (value + 0.5).trunc().clamp(0.0, 255.0) as u8;
        }
    }
    image::RgbImage::from_fn(kep.width(), kep.height(), |x, y| {
        let pixel = kep.get_pixel(x, y);
        image::Rgb([
            tables[0][usize::from(pixel[0])],
            tables[1][usize::from(pixel[1])],
            tables[2][usize::from(pixel[2])],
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
    let upper = points
        .partition_point(|point| point.0 <= x)
        .clamp(1, points.len() - 1);
    let lower = upper - 1;
    let width = points[upper].0 - points[lower].0;
    let left = (points[upper].0 - x) / width;
    let right = (x - points[lower].0) / width;
    left * points[lower].1
        + right * points[upper].1
        + ((left * left * left - left) * second[lower]
            + (right * right * right - right) * second[upper])
            * width
            * width
            / 6.0
}

fn apply_noise(kep: &image::RgbImage) -> image::RgbImage {
    let random = mt19937(0, (kep.width() * kep.height()) as usize);
    image::RgbImage::from_fn(kep.width(), kep.height(), |x, y| {
        let index = (y * kep.width() + x) as usize;
        let zaj = 225 + (random[index] % 21) as u16;
        let pixel = kep.get_pixel(x, y);
        image::Rgb(std::array::from_fn(|channel| {
            (u16::from(pixel[channel]) * zaj / 255) as u8
        }))
    })
}

fn mt19937(seed: u32, darab: usize) -> Vec<u32> {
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

#[cfg(test)]
mod tesztek {
    use image::{Rgb, RgbImage};

    // PicasaPy 0740144f teljes láncának futtatásából származó képpontok.
    // Előállító parancs: a PicasaPy 0740144f gyökerében futtatott
    // `.venv/bin/python "$PICARUST_WT/.tmp/cinemascope_elvaras_gen.py"`.
    const TELJES_LANC_ELVARASOK: &str = r#"
hianyzik|9|7|M|9|7|0|0|000000
hianyzik|9|7|M|9|7|4|3|d3cd33
hianyzik|9|7|M|9|7|8|6|000000
ures|9|7|E|9|7|0|0|000000
ures|9|7|E|9|7|4|3|d3cd33
ures|9|7|E|9|7|8|6|000000
nem_szam|9|7|abc|9|7|0|0|000000
nem_szam|9|7|abc|9|7|4|3|d3cd33
nem_szam|9|7|abc|9|7|8|6|000000
kikapcsolt|9|7|0|9|7|0|0|070d01
kikapcsolt|9|7|0|9|7|4|3|ddd733
kikapcsolt|9|7|0|9|7|8|6|9a862e
bekapcsolt_paros|8|5|1|8|7|0|0|000000
bekapcsolt_paros|8|5|1|8|7|4|3|cab21c
bekapcsolt_paros|8|5|1|8|7|7|6|000000
atmeretez_paratlan|21|27|1|21|15|0|0|000000
atmeretez_paratlan|21|27|1|21|15|10|7|38bed3
atmeretez_paratlan|21|27|1|21|15|20|14|000000
atmeretez_paros|22|29|1|22|16|0|0|000000
atmeretez_paros|22|29|1|22|16|11|8|7f2339
atmeretez_paros|22|29|1|22|16|21|15|000000
tartomanyon_felul|7|9|2|7|6|0|0|000000
tartomanyon_felul|7|9|2|7|6|3|3|d8e4e3
tartomanyon_felul|7|9|2|7|6|6|5|000000
tartomanyon_alul_1xn|1|9|-1|1|1|0|0|e1e1e1
"#;

    fn kep(szelesseg: u32, magassag: u32) -> RgbImage {
        RgbImage::from_fn(szelesseg, magassag, |x, y| {
            Rgb([
                ((x * 31 + y * 17 + 13) % 256) as u8,
                ((x * 7 + y * 47 + 29) % 256) as u8,
                ((x * 61 + y * 11 + 3) % 256) as u8,
            ])
        })
    }

    #[test]
    fn cinemascope_teljes_lanc_picasapy_tabla_szerinti_pixeleket_ad() -> Result<(), String> {
        for sor in TELJES_LANC_ELVARASOK.lines().filter(|sor| !sor.is_empty()) {
            let mezok: Vec<_> = sor.split('|').collect();
            assert_eq!(mezok.len(), 9, "Hibás elvárássor: {sor}");
            let [azon, bemenet_w, bemenet_h, param, kimenet_w, kimenet_h, x, y, rgb] =
                mezok.as_slice()
            else {
                return Err(format!("Hibás elvárássor: {sor}"));
            };
            let bemenet_w: u32 = bemenet_w
                .parse()
                .map_err(|hiba| format!("Hibás szélesség a(z) {sor} sorban: {hiba}"))?;
            let bemenet_h: u32 = bemenet_h
                .parse()
                .map_err(|hiba| format!("Hibás magasság a(z) {sor} sorban: {hiba}"))?;
            let kimenet_w: u32 = kimenet_w
                .parse()
                .map_err(|hiba| format!("Hibás kimeneti szélesség a(z) {sor} sorban: {hiba}"))?;
            let kimenet_h: u32 = kimenet_h
                .parse()
                .map_err(|hiba| format!("Hibás kimeneti magasság a(z) {sor} sorban: {hiba}"))?;
            let lanc = match *param {
                "M" => "Cinemascope=1;".to_owned(),
                "E" => "Cinemascope=1,;".to_owned(),
                ertek => format!("Cinemascope=1,{ertek};"),
            };
            let eredmeny = crate::alkalmaz(&lanc, &kep(bemenet_w, bemenet_h))
                .map_err(|hiba| format!("{azon}: {hiba}"))?;
            assert_eq!(
                eredmeny.dimensions(),
                (kimenet_w, kimenet_h),
                "{azon}: {lanc}"
            );
            let x: u32 = x
                .parse()
                .map_err(|hiba| format!("Hibás oszlop a(z) {sor} sorban: {hiba}"))?;
            let y: u32 = y
                .parse()
                .map_err(|hiba| format!("Hibás sorszám a(z) {sor} sorban: {hiba}"))?;
            let vart = [
                u8::from_str_radix(&rgb[0..2], 16)
                    .map_err(|hiba| format!("Hibás vörös hex érték a(z) {sor} sorban: {hiba}"))?,
                u8::from_str_radix(&rgb[2..4], 16)
                    .map_err(|hiba| format!("Hibás zöld hex érték a(z) {sor} sorban: {hiba}"))?,
                u8::from_str_radix(&rgb[4..6], 16)
                    .map_err(|hiba| format!("Hibás kék hex érték a(z) {sor} sorban: {hiba}"))?,
            ];
            assert_eq!(eredmeny.get_pixel(x, y).0, vart, "{azon}: {lanc} ({x},{y})");
        }
        Ok(())
    }

    #[test]
    fn cinemascope_parameterezes_az_ures_hibas_es_kilogo_jeloloket_is_fedi() -> Result<(), String> {
        let bemenet = kep(9, 7);
        let bekapcsolt = crate::alkalmaz("Cinemascope=1;", &bemenet)
            .map_err(|hiba| format!("Hibás alapérték: {hiba}"))?;

        for lanc in [
            "Cinemascope=1,;",
            "Cinemascope=1,abc;",
            "Cinemascope=1,2;",
            "Cinemascope=1,-1;",
        ] {
            assert_eq!(
                crate::alkalmaz(lanc, &bemenet),
                Ok(bekapcsolt.clone()),
                "{lanc}"
            );
        }
        assert_ne!(
            crate::alkalmaz("Cinemascope=1,0;", &bemenet),
            Ok(bekapcsolt)
        );
        Ok(())
    }

    #[test]
    fn cinemascope_a_ket_rogzitett_picasapy_keppontjait_adja() -> Result<(), String> {
        let gyoker = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../elvarasok");
        for stem in ["alakzatok", "borton"] {
            let bemenet_ut = gyoker.join(format!("effekt/bemenet/{stem}.png"));
            let elvart_ut = gyoker.join(format!("effekt/cinemascope/alap__{stem}.png"));
            let bemenet = image::open(&bemenet_ut)
                .map_err(|hiba| format!("Nem olvasható a {}: {hiba}", bemenet_ut.display()))?
                .to_rgb8();
            let elvart = image::open(&elvart_ut)
                .map_err(|hiba| format!("Nem olvasható a {}: {hiba}", elvart_ut.display()))?
                .to_rgb8();
            let eredmeny = crate::alkalmaz("Cinemascope=1;", &bemenet)
                .map_err(|hiba| format!("{stem}: {hiba}"))?;
            assert_eq!(eredmeny.dimensions(), elvart.dimensions(), "{stem}");

            let eltero_pixelek = eredmeny
                .pixels()
                .zip(elvart.pixels())
                .filter(|(kapott, vart)| kapott != vart)
                .count();
            let elsok: Vec<_> = eredmeny
                .pixels()
                .zip(elvart.pixels())
                .enumerate()
                .filter_map(|(index, (kapott, vart))| {
                    (kapott != vart).then_some((
                        index as u32 % eredmeny.width(),
                        index as u32 / eredmeny.width(),
                        kapott.0,
                        vart.0,
                    ))
                })
                .take(8)
                .collect();
            assert_eq!(eltero_pixelek, 0, "{stem}: első eltérések: {elsok:?}");
        }
        Ok(())
    }
}
