pub const NEV: &str = "twotone";
pub const LANC_NEV: &str = "TwoTone";

const ALAP_FEKETE: [u8; 3] = [0, 68, 136];
const ALAP_FEHER: [u8; 3] = [255, 255, 0];
const KONTRASZT_TABLA: [f64; 101] = [
    0.00, 0.01, 0.02, 0.04, 0.05, 0.06, 0.07, 0.08, 0.10, 0.11, 0.12, 0.14, 0.15, 0.16,
    0.17, 0.18, 0.20, 0.21, 0.22, 0.24, 0.25, 0.27, 0.28, 0.30, 0.32, 0.34, 0.36, 0.38,
    0.40, 0.42, 0.44, 0.46, 0.48, 0.50, 0.53, 0.56, 0.59, 0.62, 0.65, 0.68, 0.71, 0.74,
    0.77, 0.80, 0.83, 0.86, 0.89, 0.92, 0.95, 0.98, 1.00, 1.06, 1.12, 1.18, 1.24, 1.30,
    1.36, 1.42, 1.48, 1.54, 1.60, 1.66, 1.72, 1.78, 1.84, 1.90, 1.96, 2.00, 2.12, 2.25,
    2.37, 2.50, 2.62, 2.75, 2.87, 3.00, 3.20, 3.40, 3.60, 3.80, 4.00, 4.30, 4.70, 4.90,
    5.00, 5.50, 6.00, 6.50, 6.80, 7.00, 7.30, 7.50, 7.80, 8.00, 8.40, 8.70, 9.00, 9.40,
    9.60, 9.80, 10.00,
];

pub fn alkalmaz(
    kep: &image::RgbImage,
    parameterek: &[String],
) -> Result<image::RgbImage, crate::Hiba> {
    let brightness = parameter(parameterek, 0, 0.0)?;
    let contrast = parameter(parameterek, 1, 20.0)?;
    let fade = parameter(parameterek, 2, 0.0)?;
    let black = szin(parameterek, 3, ALAP_FEKETE)?;
    let white = szin(parameterek, 4, ALAP_FEHER)?;

    let (coefficients, bias) = szurke_parameterek(brightness, contrast);
    let mut mapped = image::RgbImage::new(kep.width(), kep.height());
    for (x, y, pixel) in mapped.enumerate_pixels_mut() {
        let gray = szurke(kep.get_pixel(x, y).0, coefficients, bias);
        *pixel = image::Rgb(szin_atmenet(gray, black, white));
    }
    Ok(fade_keveres(kep, &mapped, fade))
}

fn parameter(parameterek: &[String], index: usize, alap: f64) -> Result<f64, crate::Hiba> {
    let Some(nyers) = parameterek.get(index) else {
        return Ok(alap);
    };
    match nyers.trim().parse::<f64>() {
        Ok(ertek) if ertek.is_finite() => Ok(ertek),
        Ok(_) => Ok(alap),
        Err(_) => Err(hibas_parameter(nyers)),
    }
}

fn szin(parameterek: &[String], index: usize, alap: [u8; 3]) -> Result<[u8; 3], crate::Hiba> {
    let Some(nyers) = parameterek.get(index) else {
        return Ok(alap);
    };
    let mezo = nyers.trim().as_bytes();
    if mezo.is_empty() || !mezo.iter().all(u8::is_ascii_hexdigit) {
        return Err(hibas_parameter(nyers));
    }

    let mut kitoltott = [b'0'; 8];
    if mezo.len() >= kitoltott.len() {
        let hossz = kitoltott.len();
        kitoltott.copy_from_slice(&mezo[..hossz]);
    } else {
        let kezdet = kitoltott.len() - mezo.len();
        kitoltott[kezdet..].copy_from_slice(mezo);
    }
    Ok([
        hex_bajt(kitoltott[2], kitoltott[3]),
        hex_bajt(kitoltott[4], kitoltott[5]),
        hex_bajt(kitoltott[6], kitoltott[7]),
    ])
}

fn hex_bajt(felso: u8, also: u8) -> u8 {
    (hex_ertek(felso) << 4) | hex_ertek(also)
}

fn hex_ertek(karakter: u8) -> u8 {
    match karakter {
        b'0'..=b'9' => karakter - b'0',
        b'a'..=b'f' => karakter - b'a' + 10,
        b'A'..=b'F' => karakter - b'A' + 10,
        _ => 0,
    }
}

fn hibas_parameter(ok: &str) -> crate::Hiba {
    crate::Hiba::HibasParameter {
        effekt: NEV.to_owned(),
        ok: ok.to_owned(),
    }
}

fn szurke_parameterek(brightness: f64, contrast: f64) -> ([i64; 3], i64) {
    let brightness = brightness.clamp(-100.0, 100.0);
    let contrast = contrast.clamp(-100.0, 100.0);
    let k = 1.0 + kontraszt_gorbe(contrast);
    let offset = (((k + 1.0) * 127.5 * brightness) / 100.0 + (127.5 - k * 127.5)) as f32;

    (
        [fixpont_egyutthato(k as f32), 0, 0],
        fixpont_bias(offset),
    )
}

fn szurke(pixel: [u8; 3], coefficients: [i64; 3], bias: i64) -> u8 {
    let mut osszeg = bias;
    for index in 0..3 {
        osszeg += (i64::from(pixel[index]) * coefficients[index]) >> 9;
    }
    (osszeg >> 2).clamp(0, 255) as u8
}

fn fixpont_egyutthato(ertek: f32) -> i64 {
    let scaled = f64::from(ertek) * 2048.0;
    (scaled + if scaled < 0.0 { -0.5 } else { 0.5 }).trunc() as i64
}

fn fixpont_bias(ertek: f32) -> i64 {
    let scaled = f64::from(ertek) * 4.0;
    (scaled + if scaled < 0.0 { -0.5 } else { 0.5 }).trunc() as i64 + 2
}

fn kontraszt_gorbe(contrast: f64) -> f64 {
    if contrast == 0.0 {
        return 0.0;
    }
    if contrast < 0.0 {
        return contrast / 100.0;
    }
    if contrast >= 100.0 {
        return KONTRASZT_TABLA[100];
    }
    let index = contrast as usize;
    let tort = contrast - index as f64;
    if tort < 1e-9 {
        KONTRASZT_TABLA[index]
    } else {
        (1.0 - tort) * KONTRASZT_TABLA[index] + tort * KONTRASZT_TABLA[index + 1]
    }
}

fn szin_atmenet(gray: u8, black: [u8; 3], white: [u8; 3]) -> [u8; 3] {
    let arany = (f32::from(gray) / 255.0) as f64;
    std::array::from_fn(|index| {
        let ertek = f64::from(black[index])
            + arany * (f64::from(white[index]) - f64::from(black[index]));
        ertek.round_ties_even().clamp(0.0, 255.0) as u8
    })
}

fn fade_keveres(
    eredeti: &image::RgbImage,
    szinezett: &image::RgbImage,
    fade: f64,
) -> image::RgbImage {
    let alfa = (1.0 - fade / 100.0).clamp(0.0, 1.0);
    if kozel(alfa, 1.0) {
        return szinezett.clone();
    }
    if kozel(alfa, 0.0) {
        return eredeti.clone();
    }

    let mut suly = ((alfa as f32) * 256.0_f32) as i32;
    if suly > 0 {
        suly -= 1;
    }
    let utolso_sima = eredeti.width() % 2 == 1;
    let mut eredmeny = image::RgbImage::new(eredeti.width(), eredeti.height());
    for (x, y, pixel) in eredmeny.enumerate_pixels_mut() {
        let alap = eredeti.get_pixel(x, y).0;
        let felso = szinezett.get_pixel(x, y).0;
        let skalarsor_vege = utolso_sima && x == eredeti.width() - 1;
        let mut kimenet = [0_u8; 3];
        for csatorna in 0..3 {
            let alap = i32::from(alap[csatorna]);
            let felso = i32::from(felso[csatorna]);
            let ertek = if skalarsor_vege {
                felso + (((alap - felso) * suly) >> 8)
            } else {
                (alap * (255 - suly) + felso * suly) >> 8
            };
            kimenet[csatorna] = ertek as u8;
        }
        *pixel = image::Rgb(kimenet);
    }
    eredmeny
}

fn kozel(ertek: f64, cel: f32) -> bool {
    (ertek as f32).to_bits().abs_diff(cel.to_bits()) < 8
}

#[cfg(test)]
mod tesztek {
    use super::{alkalmaz, NEV};
    use crate::Hiba;
    use image::{Rgb, RgbImage};

    const BEMENET: [[u8; 3]; 7] = [
        [0, 0, 0],
        [1, 1, 1],
        [32, 128, 255],
        [81, 139, 204],
        [127, 128, 129],
        [200, 80, 20],
        [255, 255, 255],
    ];

    // PicasaPy 0740144f550d87ebb29e5e62cfdb70683f141ad2 teljes lánca,
    // parse_filters + apply_filters.
    // Előállító:
    // git -C "$PICAPY_SRC" archive 0740144f550d87ebb29e5e62cfdb70683f141ad2 src/picasapy | tar -x -C .tmp/twotone-picasapy
    // PYTHONPATH=.tmp/twotone-picasapy/src python3 -c 'import numpy as n; from picasapy.ini.filters import parse_filters as p; from picasapy.render.chain import apply_filters as a; x=n.array([[0,0,0],[1,1,1],[32,128,255],[81,139,204],[127,128,129],[200,80,20],[255,255,255]],dtype=n.uint8)[None,:,:]; cs=["TwoTone=1;","TwoTone=1,47.5,60,50,00004488,00ffff00;","TwoTone=1,140,60,50,00004488,00ffff00;","TwoTone=1,0,160,50,00004488,00ffff00;","TwoTone=1,0,20,125,00004488,00ffff00;","TwoTone=1,-120,20,-25,00004488,00ffff00;","TwoTone=1,nan,20,0,00004488,00ffff00;","TwoTone=1,25,45,35,00335577,00eecc11;","TwoTone=1,-95,0,0,00000000,00ffffff;"]; [print(c,a(x,p(c))[0].tolist()) for c in cs]'
    const PICASAPY_TABLA: &[(&str, [[u8; 3]; 7])] = &[
        (
            "alap",
            [
                [0, 68, 136],
                [0, 68, 136],
                [8, 74, 132],
                [69, 119, 99],
                [127, 161, 68],
                [218, 228, 20],
                [255, 255, 0],
            ],
        ),
        (
            "nem_alap_47_5_60_50",
            [
                [6, 38, 63],
                [8, 40, 63],
                [64, 132, 169],
                [152, 185, 109],
                [190, 190, 64],
                [226, 166, 10],
                [255, 255, 126],
            ],
        ),
        (
            "brightness_140",
            [
                [126, 126, 0],
                [127, 127, 0],
                [142, 190, 127],
                [167, 196, 102],
                [190, 190, 64],
                [226, 166, 10],
                [255, 255, 126],
            ],
        ),
        (
            "contrast_160",
            [
                [0, 33, 67],
                [0, 34, 67],
                [16, 97, 194],
                [40, 103, 169],
                [124, 141, 99],
                [226, 166, 10],
                [255, 255, 126],
            ],
        ),
        (
            "fade_125",
            [
                [0, 0, 0],
                [1, 1, 1],
                [32, 128, 255],
                [81, 139, 204],
                [127, 128, 129],
                [200, 80, 20],
                [255, 255, 255],
            ],
        ),
        (
            "brightness_-120_fade_-25",
            [[0, 68, 136]; 7],
        ),
        (
            "non_finite_brightness_uses_default",
            [
                [0, 68, 136],
                [0, 68, 136],
                [8, 74, 132],
                [69, 119, 99],
                [127, 161, 68],
                [218, 228, 20],
                [255, 255, 0],
            ],
        ),
        (
            "egyedi_szinpar",
            [
                [32, 54, 76],
                [33, 55, 77],
                [63, 112, 156],
                [123, 143, 114],
                [180, 165, 65],
                [223, 159, 17],
                [248, 236, 170],
            ],
        ),
        (
            "teljesen_fekete_feher",
            [[0, 0, 0], [0, 0, 0], [0, 0, 0], [0, 0, 0], [0, 0, 0], [0, 0, 0], [13, 13, 13]],
        ),
    ];

    // PicasaPy 0740144f550d87ebb29e5e62cfdb70683f141ad2 teljes lánca,
    // 256 szürke képponton, fekete és fehér végszínnel.
    // Előállító:
    // git -C "$PICAPY_SRC" archive 0740144f550d87ebb29e5e62cfdb70683f141ad2 src/picasapy | tar -x -C .tmp/twotone-picasapy
    // PYTHONPATH=.tmp/twotone-picasapy/src python3 -c 'import numpy as n; from picasapy.ini.filters import parse_filters as p; from picasapy.render.chain import apply_filters as a; x=n.repeat(n.arange(256,dtype=n.uint8)[None,:,None],3,axis=2); cs=["TwoTone=1,0,-15,0,00000000,00ffffff;","TwoTone=1,0,4,0,00000000,00ffffff;","TwoTone=1,0,12,0,00000000,00ffffff;","TwoTone=1,0,47.5,0,00000000,00ffffff;","TwoTone=1,0,-47.5,0,00000000,00ffffff;"]; [print(c,bytes(a(x,p(c))[0][0,:,0]).hex()) for c in cs]'
    const SZURKE_PICASAPY_TABLA: &[(&str, &str, &str)] = &[
        ("kontraszt_-15", "TwoTone=1,0,-15,0,00000000,00ffffff;", concat!(
            "13141516171818191a1b1c1d1d1e1f2021222323242526272829292a2b2c2d2e",
            "2e2f30313233343435363738393a3a3b3c3d3e3f3f4041424344454546474849",
            "4a4b4b4c4d4e4f5050515253545556565758595a5b5c5c5d5e5f606161626364",
            "6566676768696a6b6c6d6d6e6f7071727273747576777878797a7b7c7d7e7e7f",
            "8081828383848586878889898a8b8c8d8e8f8f90919293949495969798999a9a",
            "9b9c9d9e9fa0a0a1a2a3a4a5a5a6a7a8a9aaababacadaeafb0b1b1b2b3b4b5b6",
            "b6b7b8b9babbbcbcbdbebfc0c1c2c2c3c4c5c6c7c7c8c9cacbcccdcdcecfd0d1",
            "d2d3d3d4d5d6d7d8d8d9dadbdcdddededfe0e1e2e3e4e4e5e6e7e8e9e9eaebec",
        )),
        ("kontraszt_4", "TwoTone=1,0,4,0,00000000,00ffffff;", concat!(
            "000000000000000102030405060708090a0b0c0d0e101112131415161718191a",
            "1b1c1d1e1f2021222325262728292a2b2c2d2e2f3031323334353637383a3b3c",
            "3d3e3f404142434445464748494a4b4c4d4f505152535455565758595a5b5c5d",
            "5e5f6061626465666768696a6b6c6d6e6f7071727374757677797a7b7c7d7e7f",
            "808182838485868788898a8b8c8e8f909192939495969798999a9b9c9d9e9fa0",
            "a1a3a4a5a6a7a8a9aaabacadaeafb0b1b2b3b4b5b6b8b9babbbcbdbebfc0c1c2",
            "c3c4c5c6c7c8c9cacbcdcecfd0d1d2d3d4d5d6d7d8d9dadbdcdddedfe0e2e3e4",
            "e5e6e7e8e9eaebecedeeeff0f1f2f3f4f5f7f8f9fafbfcfdfeffffffffffffff",
        )),
        ("kontraszt_12", "TwoTone=1,0,12,0,00000000,00ffffff;", concat!(
            "00000000000000000000000000000000000001030405060708090b0c0d0e0f10",
            "121314151617181a1b1c1d1e1f20222324252627292a2b2c2d2e2f3132333435",
            "3637393a3b3c3d3e4041424344454648494a4b4c4d4e5051525354555758595a",
            "5b5c5d5f6061626364656768696a6b6c6e6f7071727374767778797a7b7c7e7f",
            "8081828385868788898a8b8d8e8f9091929395969798999a9c9d9e9fa0a1a2a4",
            "a5a6a7a8a9aaacadaeafb0b1b3b4b5b6b7b8b9bbbcbdbebfc0c1c3c4c5c6c7c8",
            "cacbcccdcecfd0d2d3d4d5d6d7d8dadbdcdddedfe1e2e3e4e5e6e7e9eaebeced",
            "eeeff1f2f3f4f5f6f8f9fafbfcfdfeffffffffffffffffffffffffffffffffff",
        )),
        ("kontraszt_47_5", "TwoTone=1,0,47.5,0,00000000,00ffffff;", concat!(
            "0000000000000000000000000000000000000000000000000000000000000000",
            "0000000000000000000000000000000000000000000000000000000000000103",
            "0507080a0c0e10121416181a1c1e2022242527292b2d2f31333537393b3d3f41",
            "434446484a4c4e50525456585a5c5e6061636567696b6d6f71737577797b7d7f",
            "80828486888a8c8e90929496989a9c9d9fa1a3a5a7a9abadafb1b3b5b7b9babc",
            "bec0c2c4c6c8caccced0d2d4d6d8d9dbdddfe1e3e5e7e9ebedeff1f3f5f6f8fa",
            "fcfeffffffffffffffffffffffffffffffffffffffffffffffffffffffffffff",
            "ffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffff",
        )),
        ("kontraszt_-47_5", "TwoTone=1,0,-47.5,0,00000000,00ffffff;", concat!(
            "3d3d3e3e3f3f404041414242434344444545464647484849494a4a4b4b4c4c4d",
            "4d4e4e4f4f505051515253535454555556565757585859595a5a5b5b5c5d5d5e",
            "5e5f5f606061616262636364646565666667686869696a6a6b6b6c6c6d6d6e6e",
            "6f6f707071727273737474757576767777787879797a7a7b7b7c7d7d7e7e7f7f",
            "808081818282838384848585868787888889898a8a8b8b8c8c8d8d8e8e8f8f90",
            "9091929293939494959596969797989899999a9a9b9c9c9d9d9e9e9f9fa0a0a1",
            "a1a2a2a3a3a4a4a5a5a6a7a7a8a8a9a9aaaaababacacadadaeaeafafb0b1b1b2",
            "b2b3b3b4b4b5b5b6b6b7b7b8b8b9b9bababbbcbcbdbdbebebfbfc0c0c1c1c2c2",
        )),
    ];

    fn kep(pixelek: [[u8; 3]; 7]) -> RgbImage {
        RgbImage::from_fn(7, 1, |x, _| Rgb(pixelek[x as usize]))
    }

    fn szurke_atmenet() -> RgbImage {
        RgbImage::from_fn(256, 1, |x, _| Rgb([x as u8; 3]))
    }

    fn vart_szurke_atmenet(hex: &str) -> RgbImage {
        assert_eq!(hex.len(), 512, "A PicasaPy-tábla 256 bájtos legyen");
        assert!(
            hex.bytes().all(|karakter| karakter.is_ascii_hexdigit()),
            "A PicasaPy-tábla érvényes hexadecimális adat legyen"
        );
        RgbImage::from_fn(256, 1, |x, _| {
            let kezdet = x as usize * 2;
            let bajtok = hex.as_bytes();
            let szurke = super::hex_bajt(bajtok[kezdet], bajtok[kezdet + 1]);
            Rgb([szurke; 3])
        })
    }

    fn teljes_lanc(lanc: &str) -> Result<RgbImage, Hiba> {
        crate::alkalmaz(lanc, &kep(BEMENET))
    }

    #[test]
    fn picasapy_teljes_lanc_tablaja_bitre_egyezik() {
        let lancok = [
            "TwoTone=1;",
            "TwoTone=1,47.5,60,50,00004488,00ffff00;",
            "TwoTone=1,140,60,50,00004488,00ffff00;",
            "TwoTone=1,0,160,50,00004488,00ffff00;",
            "TwoTone=1,0,20,125,00004488,00ffff00;",
            "TwoTone=1,-120,20,-25,00004488,00ffff00;",
            "TwoTone=1,nan,20,0,00004488,00ffff00;",
            "TwoTone=1,25,45,35,00335577,00eecc11;",
            "TwoTone=1,-95,0,0,00000000,00ffffff;",
        ];

        assert_eq!(PICASAPY_TABLA.len(), lancok.len(), "Minden lánchoz kell elvárás");
        for ((azonosito, vart), lanc) in PICASAPY_TABLA.iter().zip(lancok) {
            let kapott = teljes_lanc(lanc);
            assert_eq!(kapott, Ok(kep(*vart)), "Eltérő PicasaPy eset: {azonosito}");
        }
    }

    #[test]
    fn kozvetlen_hivasban_a_hianyzo_ures_es_nem_szamszeru_parameterek_kezelese() {
        let eredeti = kep(BEMENET);
        let alap = kep(PICASAPY_TABLA[0].1);
        assert_eq!(teljes_lanc("TwoTone=1;"), Ok(alap.clone()));

        // A hiányos, de nem üres lánclistát a PicaRust láncolvasója elvágja,
        // így az effekt alapértékei csak közvetlen hívásnál érvényesülnek.
        assert_eq!(teljes_lanc("TwoTone=1,0,20,0;"), Ok(eredeti.clone()));
        assert_eq!(alkalmaz(&eredeti, &[]), Ok(alap.clone()));
        assert_eq!(
            alkalmaz(&eredeti, &["0", "20", "0"].map(str::to_owned)),
            Ok(alap)
        );

        for (nyers, lanc_szoveg) in [
            ("", "TwoTone=1,,20,0,00004488,00ffff00;"),
            (
                "nem_szam",
                "TwoTone=1,nem_szam,20,0,00004488,00ffff00;",
            ),
        ] {
            let parameterek = [nyers, "20", "0", "00004488", "00ffff00"].map(str::to_owned);
            assert!(matches!(
                alkalmaz(&eredeti, &parameterek),
                Err(Hiba::HibasParameter { ref effekt, .. }) if effekt == NEV
            ));
            assert_eq!(crate::alkalmaz(lanc_szoveg, &eredeti), Ok(eredeti.clone()));
        }
    }

    #[test]
    fn picasapy_teljes_lanc_szurkeatmenete_bitre_egyezik() {
        let szurke = szurke_atmenet();
        for (azonosito, lanc, vart_hex) in SZURKE_PICASAPY_TABLA {
            assert_eq!(
                crate::alkalmaz(lanc, &szurke),
                Ok(vart_szurke_atmenet(vart_hex)),
                "Eltérő PicasaPy szürke színátmenet: {azonosito}"
            );
        }
    }

    #[test]
    fn hibas_szinek_eseten_a_lanc_kihagyja_az_effektet() {
        let eredeti = kep(BEMENET);
        let parameterek = ["0", "20", "0", "nem_hex", "00ffffff"]
            .map(str::to_owned);

        assert!(matches!(
            alkalmaz(&eredeti, &parameterek),
            Err(Hiba::HibasParameter { ref effekt, .. }) if effekt == NEV
        ));
        assert_eq!(
            crate::alkalmaz("TwoTone=1,0,20,0,nem_hex,00ffffff;", &eredeti),
            Ok(eredeti)
        );
    }
}
