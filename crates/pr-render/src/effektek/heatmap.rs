pub const NEV: &str = "heatmap";
pub const LANC_NEV: &str = "HeatMap";

const ALLASEK: [(f32, f32, f32, f32); 5] = [
    (0.0, 240.0, 100.0, 50.0),
    (31.875, 240.0, 100.0, 100.0),
    (127.5, 120.0, 100.0, 100.0),
    (223.125, 0.0, 100.0, 100.0),
    (255.0, 0.0, 100.0, 50.0),
];

pub fn alkalmaz(
    kep: &image::RgbImage,
    parameterek: &[String],
) -> Result<image::RgbImage, crate::Hiba> {
    let hue = parameter(parameterek, 0, 0.0)?;
    let fade = parameter(parameterek, 1, 0.0)?;
    let szin_tabla = hoterkep_tabla(hue);
    let mut lekepzett = image::RgbImage::new(kep.width(), kep.height());
    for (x, y, pixel) in lekepzett.enumerate_pixels_mut() {
        *pixel = image::Rgb(szin_tabla[kep.get_pixel(x, y)[0] as usize]);
    }

    Ok(kever(kep, &lekepzett, fade))
}

fn parameter(parameterek: &[String], index: usize, alap: f64) -> Result<f64, crate::Hiba> {
    let Some(nyers) = parameterek.get(index) else {
        return Ok(alap);
    };
    match nyers.trim().parse::<f64>() {
        Ok(ertek) if ertek.is_finite() => Ok(ertek),
        Ok(_) => Ok(alap),
        Err(_) => Err(crate::Hiba::HibasParameter {
            effekt: NEV.to_owned(),
            ok: nyers.clone(),
        }),
    }
}

fn hoterkep_tabla(hue_eltolas: f64) -> [[u8; 3]; 256] {
    let mut eredmeny = [[0_u8; 3]; 256];
    let hue_eltolas = hue_eltolas as f32;
    for (index, pixel) in eredmeny.iter_mut().enumerate() {
        let x = index as f32;
        let felso = ALLASEK
            .iter()
            .position(|allomas| allomas.0 >= x)
            .unwrap_or(ALLASEK.len() - 1);
        let (hue, telitettseg, fenyero) = if felso == 0 {
            (ALLASEK[0].1, ALLASEK[0].2, ALLASEK[0].3)
        } else if ALLASEK[felso].0 == x {
            (
                ALLASEK[felso].1,
                ALLASEK[felso].2,
                ALLASEK[felso].3,
            )
        } else {
            let also = ALLASEK[felso - 1];
            let felso_allomas = ALLASEK[felso];
            let also_poz = f64::from(also.0);
            let felso_poz = f64::from(felso_allomas.0);
            let suly = ((felso_poz - f64::from(x)) / (felso_poz - also_poz)) as f32;
            let mut also_hue = f64::from(also.1);
            let mut felso_hue = f64::from(felso_allomas.1);
            if (also_hue - felso_hue).abs() > 180.0 {
                if also_hue < felso_hue {
                    also_hue += 360.0;
                } else {
                    felso_hue += 360.0;
                }
            }
            (
                (felso_hue + f64::from(suly) * (also_hue - felso_hue)) as f32,
                (f64::from(felso_allomas.2)
                    + f64::from(suly)
                        * (f64::from(also.2) - f64::from(felso_allomas.2)))
                    as f32,
                (f64::from(felso_allomas.3)
                    + f64::from(suly)
                        * (f64::from(also.3) - f64::from(felso_allomas.3)))
                    as f32,
            )
        };
        let hue = (hue + hue_eltolas).rem_euclid(360.0);
        let h6 = (hue / 360.0) * 6.0;
        let szektor = h6.trunc() as i32;
        let tort = h6 - szektor as f32;
        let telitettseg = telitettseg.clamp(0.0, 100.0) / 100.0;
        let fenyero = fenyero.clamp(0.0, 100.0) / 100.0;
        let telitettseg64 = f64::from(telitettseg);
        let fenyero64 = f64::from(fenyero);
        let tort64 = f64::from(tort);
        let p = (fenyero64 * (1.0 - telitettseg64)) as f32;
        let q = (fenyero64 * (1.0 - tort64 * telitettseg64)) as f32;
        let t = (fenyero64 * (1.0 - telitettseg64 * (1.0 - tort64))) as f32;
        let szinek = match szektor.rem_euclid(6) {
            0 => [fenyero, t, p],
            1 => [q, fenyero, p],
            2 => [p, fenyero, t],
            3 => [p, q, fenyero],
            4 => [t, p, fenyero],
            _ => [fenyero, p, q],
        };
        for (csatorna, ertek) in pixel.iter_mut().zip(szinek) {
            *csatorna = (f64::from(ertek) * 255.0).trunc().clamp(0.0, 255.0) as u8;
        }
    }
    eredmeny
}

fn kever(alap: &image::RgbImage, felso: &image::RgbImage, fade: f64) -> image::RgbImage {
    let alfa = (1.0 - fade / 100.0).clamp(0.0, 1.0);
    if kozel(alfa, 1.0) {
        return felso.clone();
    }
    if kozel(alfa, 0.0) {
        return alap.clone();
    }

    let mut suly = ((alfa as f32) * 256.0_f32) as i32;
    if suly > 0 {
        suly -= 1;
    }
    let utolso_sima = alap.width() % 2 == 1;
    let mut eredmeny = image::RgbImage::new(alap.width(), alap.height());
    for (x, y, pixel) in eredmeny.enumerate_pixels_mut() {
        let eredeti = alap.get_pixel(x, y).0;
        let szinezett = felso.get_pixel(x, y).0;
        let skalarsor_vege = utolso_sima && x == alap.width() - 1;
        let mut kimenet = [0_u8; 3];
        for csatorna in 0..3 {
            let eredeti = i32::from(eredeti[csatorna]);
            let szinezett = i32::from(szinezett[csatorna]);
            let ertek = if skalarsor_vege {
                szinezett + (((eredeti - szinezett) * suly) >> 8)
            } else {
                (eredeti * (255 - suly) + szinezett * suly) >> 8
            };
            kimenet[csatorna] = ertek as u8;
        }
        *pixel = image::Rgb(kimenet);
    }
    eredmeny
}

fn kozel(ertek: f64, cel: f32) -> bool {
    ((ertek as f32).to_bits()).abs_diff(cel.to_bits()) < 8
}

#[cfg(test)]
mod tesztek {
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

    // PicasaPy 0740144f teljes lánca, parse_filters + apply_filters.
    // Előállító:
    // mkdir -p .tmp/heatmap-picasapy && git -C "$PICAPY_SRC" archive 0740144f550d87ebb29e5e62cfdb70683f141ad2 src/picasapy | tar -x -C .tmp/heatmap-picasapy
    // PYTHONPATH=.tmp/heatmap-picasapy/src python3 -c 'import numpy as n; from picasapy.ini.filters import parse_filters as p; from picasapy.render.chain import apply_filters as a; x=n.array([[0,0,0],[1,1,1],[32,128,255],[81,139,204],[127,128,129],[200,80,20],[255,255,255]],dtype=n.uint8)[None,:,:]; cs=["HeatMap=1;","HeatMap=1,-180,0;","HeatMap=1,90,50;","HeatMap=1,37.5,33.3;","HeatMap=1,180,100;","HeatMap=1,270,25;","HeatMap=1,45,-25;","HeatMap=1,45,125;"]; [print(c,a(x,p(c))[0].tolist()) for c in cs]'
    const PICASAPY_TABLA: &[(&str, &str, [[u8; 3]; 7])] = &[
        (
            "alap",
            "HeatMap=1;",
            [
                [0, 0, 127],
                [0, 0, 131],
                [0, 0, 255],
                [0, 255, 247],
                [0, 255, 2],
                [255, 123, 0],
                [127, 0, 0],
            ],
        ),
        (
            "hue_-180_fade_0",
            "HeatMap=1,-180,0;",
            [
                [127, 127, 0],
                [131, 131, 0],
                [255, 254, 0],
                [255, 0, 7],
                [255, 0, 252],
                [0, 131, 255],
                [0, 127, 127],
            ],
        ),
        (
            "hue_90_fade_50",
            "HeatMap=1,90,50;",
            [
                [63, 0, 31],
                [65, 0, 32],
                [142, 64, 191],
                [100, 69, 228],
                [63, 125, 191],
                [101, 166, 10],
                [158, 190, 126],
            ],
        ),
        (
            "hue_37_5_fade_33_3",
            "HeatMap=1,37.5,33.3;",
            [
                [52, 0, 83],
                [54, 0, 86],
                [115, 43, 254],
                [27, 114, 236],
                [42, 211, 150],
                [217, 195, 6],
                [211, 195, 168],
            ],
        ),
        (
            "hue_180_fade_100",
            "HeatMap=1,180,100;",
            BEMENET,
        ),
        (
            "hue_270_fade_25",
            "HeatMap=1,270,25;",
            [
                [0, 94, 47],
                [0, 97, 48],
                [8, 222, 157],
                [120, 225, 51],
                [222, 128, 32],
                [236, 20, 195],
                [206, 190, 222],
            ],
        ),
        (
            "hue_45_fade_-25",
            "HeatMap=1,45,-25;",
            [
                [95, 0, 127],
                [98, 0, 131],
                [190, 0, 255],
                [0, 70, 255],
                [0, 255, 193],
                [195, 255, 0],
                [127, 95, 0],
            ],
        ),
        (
            "hue_45_fade_125",
            "HeatMap=1,45,125;",
            BEMENET,
        ),
    ];

    fn kep() -> RgbImage {
        RgbImage::from_fn(7, 1, |x, _| Rgb(BEMENET[x as usize]))
    }

    #[test]
    fn heatmap_teljes_lanc_kimenetet_a_picasapy_tabla_szerint_ad() {
        for (nev, lanc, vart) in PICASAPY_TABLA {
            let elvart = RgbImage::from_fn(7, 1, |x, _| Rgb(vart[x as usize]));
            assert_eq!(
                crate::alkalmaz_szigoruan(lanc, &kep()),
                Ok(elvart),
                "Eltérő PicasaPy-kimenet: {nev} ({lanc})"
            );
        }
    }

    #[test]
    fn heatmap_parameterei_a_picasapy_szerint_kezelodnek() {
        let kep = kep();
        let alap = super::alkalmaz(&kep, &[]);
        assert_eq!(
            alap,
            super::alkalmaz(&kep, &["0".to_owned(), "0".to_owned()])
        );
        assert_eq!(
            super::alkalmaz(&kep, &["90".to_owned()]),
            super::alkalmaz(&kep, &["90".to_owned(), "0".to_owned()])
        );

        for nyers in ["", "meleg"] {
            assert!(matches!(
                super::alkalmaz(&kep, &[nyers.to_owned()]),
                Err(crate::Hiba::HibasParameter { .. })
            ));
        }
        assert!(matches!(
            super::alkalmaz(&kep, &["90".to_owned(), "".to_owned()]),
            Err(crate::Hiba::HibasParameter { .. })
        ));
        for nyers in ["nan", "inf"] {
            assert_eq!(
                super::alkalmaz(&kep, &[nyers.to_owned()]),
                super::alkalmaz(&kep, &[])
            );
        }
    }
}
