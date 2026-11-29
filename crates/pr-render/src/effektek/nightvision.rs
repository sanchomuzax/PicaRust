pub const NEV: &str = "nightvision";
pub const LANC_NEV: &str = "NightVision";

const AUTOFIX_MINTA_KUSZOB: u64 = 1000;
const MT_MERET: usize = 624;
const MT_SZORZO: u32 = 1_664_525;
const MT_MASZK: u32 = 0x9908_b0df;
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
    let brightness = szam_parameter(parameterek, 0, 0.0)?;
    let contrast = szam_parameter(parameterek, 1, 0.0)?;
    let fade = szam_parameter(parameterek, 2, 0.0)?;
    if kep.width() == 0 || kep.height() == 0 {
        return Ok(kep.clone());
    }

    let fixed = autofix(kep);
    let mapped = gradient_map(&fixed);
    let glowed = crate::alkalmaz_szigoruan(
        "Vignette=1,46.666666666666664,1.5,0,00000000;",
        &mapped,
    )?;
    let noised = apply_noise(&glowed);
    let matrixed = simple_color_matrix(&noised, brightness, contrast);
    Ok(alpha_blend(kep, &matrixed, fade))
}

fn szam_parameter(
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
        Err(_) => Err(crate::Hiba::HibasParameter {
            effekt: NEV.to_owned(),
            ok: nyers.clone(),
        }),
    }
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
        let arany = (AUTOFIX_MINTA_KUSZOB as f64 / pixelek as f64) as f32;
        let skala = f64::from(arany.sqrt());
        let minta_szelesseg = ((f64::from(kep.width()) * skala + 0.5) as u32).max(1);
        let minta_magassag = ((f64::from(kep.height()) * skala + 0.5) as u32).max(1);
        let oszlopok = minta_oszlopok(kep.width(), minta_szelesseg);
        let sorok = minta_sorok(kep.height(), minta_magassag);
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

fn gradient_map(kep: &image::RgbImage) -> image::RgbImage {
    let mut lut = [[0_u8; 3]; 256];
    for (index, pixel) in lut.iter_mut().enumerate() {
        let suly = ((255.0 - index as f64) / 255.0) as f32;
        for (csatorna, also, felso) in [(0, 0_i32, 0x57_i32), (1, 0, 0xcc), (2, 0, 0x29)] {
            let ertek = f64::from(felso) + f64::from(suly) * f64::from(also - felso);
            pixel[csatorna] = (ertek + 0.5).trunc().clamp(0.0, 255.0) as u8;
        }
    }
    image::RgbImage::from_fn(kep.width(), kep.height(), |x, y| {
        image::Rgb(lut[usize::from(kep.get_pixel(x, y)[0])])
    })
}

fn apply_noise(kep: &image::RgbImage) -> image::RgbImage {
    let random = mt19937(30, (u64::from(kep.width()) * u64::from(kep.height())) as usize);
    let mut zajos = image::RgbImage::new(kep.width(), kep.height());
    for (index, pixel) in zajos.pixels_mut().enumerate() {
        let byte = random[index].to_le_bytes();
        *pixel = image::Rgb([byte[2] % 181, byte[1] % 181, byte[0] % 181]);
    }
    kever_blend_mod(kep, &zajos, 0.2)
}

fn kever_blend_mod(alap: &image::RgbImage, zaj: &image::RgbImage, alfa: f32) -> image::RgbImage {
    let suly = ((alfa * 256.0) as i32 - 1).max(0);
    image::RgbImage::from_fn(alap.width(), alap.height(), |x, y| {
        let base = alap.get_pixel(x, y).0;
        let random = zaj.get_pixel(x, y).0;
        image::Rgb(std::array::from_fn(|csatorna| {
            let felso = base[csatorna].max(random[csatorna]);
            let veg = if x == alap.width() - 1 && alap.width() % 2 == 1 {
                i32::from(felso)
                    + (((i32::from(base[csatorna]) - i32::from(felso)) * suly) >> 8)
            } else {
                (i32::from(base[csatorna]) * (255 - suly) + i32::from(felso) * suly) >> 8
            };
            veg.clamp(0, 255) as u8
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

fn simple_color_matrix(kep: &image::RgbImage, brightness: f64, contrast: f64) -> image::RgbImage {
    let mut matrix = azonossag();
    if contrast != 0.0 || brightness != 0.0 {
        if let Some(kontraszt) = kontraszt_matrix(contrast) {
            matrix = szorzas_x87(matrix, kontraszt);
        }
        matrix = szorzas_x87(matrix, fenyero_matrix(brightness));
    }
    alkalmaz_matrixot(kep, &matrix)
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

fn kontraszt_matrix(contrast: f64) -> Option<[[f32; 4]; 4]> {
    let k = 1.0 + kontraszt_gorbe(contrast.clamp(-100.0, 100.0));
    if (k - 1.0).abs() < 1e-6 {
        return None;
    }
    let mut eredmeny = azonossag();
    for (sor, elem) in eredmeny.iter_mut().enumerate().take(3) {
        elem[sor] = k as f32;
        elem[3] = ((1.0 - k) * 127.0 * 0.5) as f32;
    }
    Some(eredmeny)
}

fn fenyero_matrix(brightness: f64) -> [[f32; 4]; 4] {
    let mut eredmeny = azonossag();
    for elem in eredmeny.iter_mut().take(3) {
        elem[3] = brightness.clamp(-100.0, 100.0) as f32;
    }
    eredmeny
}

fn azonossag() -> [[f32; 4]; 4] {
    let mut eredmeny = [[0.0; 4]; 4];
    for (index, sor) in eredmeny.iter_mut().enumerate() {
        sor[index] = 1.0;
    }
    eredmeny
}

fn szorzas_x87(elso: [[f32; 4]; 4], masodik: [[f32; 4]; 4]) -> [[f32; 4]; 4] {
    let mut eredmeny = [[0.0; 4]; 4];
    for sor in 0..4 {
        for oszlop in 0..4 {
            let mut osszeg = 0.0_f32;
            for index in 0..4 {
                osszeg = (f64::from(osszeg)
                    + f64::from(elso[sor][index]) * f64::from(masodik[index][oszlop]))
                    as f32;
            }
            eredmeny[sor][oszlop] = osszeg;
        }
    }
    eredmeny
}

fn alkalmaz_matrixot(kep: &image::RgbImage, matrix: &[[f32; 4]; 4]) -> image::RgbImage {
    let mut coeff = [[0_i64; 3]; 3];
    let mut bias = [0_i64; 3];
    for sor in 0..3 {
        for oszlop in 0..3 {
            let scaled = f64::from(matrix[sor][oszlop]) * 2048.0;
            coeff[sor][oszlop] = (scaled + if scaled < 0.0 { -0.5 } else { 0.5 }).trunc() as i64;
        }
        let scaled = f64::from(matrix[sor][3]) * 4.0;
        bias[sor] = (scaled + if scaled < 0.0 { -0.5 } else { 0.5 }).trunc() as i64 + 2;
    }

    image::RgbImage::from_fn(kep.width(), kep.height(), |x, y| {
        let bemenet = kep.get_pixel(x, y).0;
        image::Rgb(std::array::from_fn(|sor| {
            let mut osszeg = bias[sor];
            for oszlop in 0..3 {
                osszeg += (coeff[sor][oszlop] * i64::from(bemenet[oszlop])) >> 9;
            }
            (osszeg >> 2).clamp(0, 255) as u8
        }))
    })
}

fn alpha_blend(alap: &image::RgbImage, felso: &image::RgbImage, fade: f64) -> image::RgbImage {
    let alfa = (1.0 - fade / 100.0).clamp(0.0, 1.0) as f32;
    if alfa.to_bits().abs_diff(1.0_f32.to_bits()) < 8 {
        return felso.clone();
    }
    if alfa.to_bits().abs_diff(0.0_f32.to_bits()) < 8 {
        return alap.clone();
    }
    let suly = ((alfa * 256.0) as i32 - 1).max(0);
    image::RgbImage::from_fn(alap.width(), alap.height(), |x, y| {
        let base = alap.get_pixel(x, y).0;
        let top = felso.get_pixel(x, y).0;
        image::Rgb(std::array::from_fn(|csatorna| {
            let veg = if x == alap.width() - 1 && alap.width() % 2 == 1 {
                i32::from(top[csatorna])
                    + (((i32::from(base[csatorna]) - i32::from(top[csatorna])) * suly) >> 8)
            } else {
                (i32::from(base[csatorna]) * (255 - suly)
                    + i32::from(top[csatorna]) * suly)
                    >> 8
            };
            veg.clamp(0, 255) as u8
        }))
    })
}

// PicasaPy 0740144f teljes lánca: apply_filters(kep, tuple(parse_filters(lanc))).
// Előállító parancs a PicasaPy forrás-repójából:
// git -C "$PICASAPY_REPO" archive 0740144f550d87ebb29e5e62cfdb70683f141ad2 src/picasapy | tar -x -C .tmp/nightvision-ref
// PYTHONPATH=.tmp/nightvision-ref/src PYTHONDONTWRITEBYTECODE=1 python3 - <<'PY'
// from pathlib import Path
// import numpy as np
// from picasapy.ini.filters import parse_filters
// from picasapy.render.chain import apply_filters
// from picasapy.render.glimmer_tone import apply_nightvision
// p=Path("crates/pr-render/src/effektek/nightvision.rs").read_text()
// s=p.split('\nconst PICASAPY_PIXELTABLA: &str = r#"',1)[1].split('"#;',1)[0]
// def kep(w,h,kind):
//   if kind in ("", "linear"):
//     yy,xx=np.indices((h,w),dtype=np.uint64)
//     return np.stack(((31*xx+19*yy+7)%256,(13*xx+47*yy+41)%256,(71*xx+23*yy+3)%256),axis=-1).astype(np.uint8)
//   state=102; a=np.empty((h,w,3),dtype=np.uint8)
//   for y in range(h):
//     for x in range(w):
//       for c in range(3):
//         state^=(state<<13)&0xffffffff; state&=0xffffffff; state^=state>>17
//         state^=(state<<5)&0xffffffff; state&=0xffffffff; a[y,x,c]=64+state%128
//   if kind=="rng1040": a[3,1]=[0,0,0]
//   if kind=="rng113_dark": a[1,28]=[0,0,0]
//   if kind=="rng13_bright": a[39,0]=[255,255,255]
//   return a
// for row in s.splitlines():
//   if not row.startswith(("chain|","direct|")): continue
//   fields=row.split("|"); mode,name,chain,w,h,x,y,_=fields[:8]; kind=fields[8] if len(fields)>8 else "linear"
//   w,h,x,y=map(int,(w,h,x,y)); a=kep(w,h,kind)
//   if mode=="chain": c=apply_filters(a,tuple(parse_filters(chain))).image[y,x]
//   else:
//     params=chain.split("=",1)[1].removesuffix(";").split(",")[1:]
//     c=apply_nightvision(a,*map(float,params))[y,x]
//   print(f"{mode}|{name}|{chain}|{w}|{h}|{x}|{y}|{c[0]:02x}{c[1]:02x}{c[2]:02x}|{kind}")
// PY
#[cfg(test)]
const PICASAPY_PIXELTABLA: &str = r#"
chain|small_default|NightVision=1;|4|3|0|0|140212
chain|small_default|NightVision=1;|4|3|1|0|13300b
chain|small_default|NightVision=1;|4|3|2|0|286018
chain|small_default|NightVision=1;|4|3|3|0|41901c
chain|small_default|NightVision=1;|4|3|0|1|0c261b
chain|small_default|NightVision=1;|4|3|1|1|295f17
chain|small_default|NightVision=1;|4|3|2|1|3f7d18
chain|small_default|NightVision=1;|4|3|3|1|49ad37
chain|small_default|NightVision=1;|4|3|0|2|254618
chain|small_default|NightVision=1;|4|3|1|2|2d781e
chain|small_default|NightVision=1;|4|3|2|2|429b24
chain|small_default|NightVision=1;|4|3|3|2|56cb3d
chain|small_half|NightVision=1,12.5,25.5,50.5;|4|3|0|0|0e140a
chain|small_half|NightVision=1,12.5,25.5,50.5;|4|3|1|0|1d382a
chain|small_half|NightVision=1,12.5,25.5,50.5;|4|3|2|0|3a5e56
chain|small_half|NightVision=1,12.5,25.5,50.5;|4|3|3|0|5b847d
chain|small_half|NightVision=1,12.5,25.5,50.5;|4|3|0|1|12431c
chain|small_half|NightVision=1,12.5,25.5,50.5;|4|3|1|1|356f3d
chain|small_half|NightVision=1,12.5,25.5,50.5;|4|3|2|1|538962
chain|small_half|NightVision=1,12.5,25.5,50.5;|4|3|3|1|69af9b
chain|small_half|NightVision=1,12.5,25.5,50.5;|4|3|0|2|2c7026
chain|small_half|NightVision=1,12.5,25.5,50.5;|4|3|1|2|41974e
chain|small_half|NightVision=1,12.5,25.5,50.5;|4|3|2|2|5fb575
chain|small_half|NightVision=1,12.5,25.5,50.5;|4|3|3|2|7cd428
chain|small_max|NightVision=1,200,-200,0;|4|3|0|0|404040
chain|small_max|NightVision=1,200,-200,0;|4|3|3|0|404040
chain|small_max|NightVision=1,200,-200,0;|4|3|0|2|404040
chain|small_max|NightVision=1,200,-200,0;|4|3|3|2|404040
chain|small_max|NightVision=1,200,-200,0;|4|3|2|1|404040
chain|small_min|NightVision=1,-200,200,-50;|4|3|0|0|000000
chain|small_min|NightVision=1,-200,200,-50;|4|3|3|0|000000
chain|small_min|NightVision=1,-200,200,-50;|4|3|0|2|000000
chain|small_min|NightVision=1,-200,200,-50;|4|3|3|2|00ff00
chain|small_min|NightVision=1,-200,200,-50;|4|3|2|1|000000
chain|small_nonfinite|NightVision=1,nan,inf,-inf;|4|3|0|0|140212
chain|small_nonfinite|NightVision=1,nan,inf,-inf;|4|3|3|0|41901c
chain|small_nonfinite|NightVision=1,nan,inf,-inf;|4|3|0|2|254618
chain|small_nonfinite|NightVision=1,nan,inf,-inf;|4|3|3|2|56cb3d
chain|small_nonfinite|NightVision=1,nan,inf,-inf;|4|3|2|1|3f7d18
direct|missing_contrast|NightVision=1,12.5;|4|3|0|0|210f1f
direct|missing_contrast|NightVision=1,12.5;|4|3|1|0|203d18
direct|missing_contrast|NightVision=1,12.5;|4|3|2|0|356d25
direct|missing_contrast|NightVision=1,12.5;|4|3|3|0|4e9d29
direct|missing_contrast|NightVision=1,12.5;|4|3|0|1|193328
direct|missing_contrast|NightVision=1,12.5;|4|3|1|1|366c24
direct|missing_contrast|NightVision=1,12.5;|4|3|2|1|4c8a25
direct|missing_contrast|NightVision=1,12.5;|4|3|3|1|56ba44
direct|missing_contrast|NightVision=1,12.5;|4|3|0|2|325325
direct|missing_contrast|NightVision=1,12.5;|4|3|1|2|3a852b
direct|missing_contrast|NightVision=1,12.5;|4|3|2|2|4fa831
direct|missing_contrast|NightVision=1,12.5;|4|3|3|2|63d84a
direct|missing_fade|NightVision=1,12.5,25.5;|4|3|0|0|160013
direct|missing_fade|NightVision=1,12.5,25.5;|4|3|1|0|143c0a
direct|missing_fade|NightVision=1,12.5,25.5;|4|3|2|0|317c1b
direct|missing_fade|NightVision=1,12.5,25.5;|4|3|3|0|53bd21
direct|missing_fade|NightVision=1,12.5,25.5;|4|3|0|1|0b2e1f
direct|missing_fade|NightVision=1,12.5,25.5;|4|3|1|1|327b1a
direct|missing_fade|NightVision=1,12.5,25.5;|4|3|2|1|50a41b
direct|missing_fade|NightVision=1,12.5,25.5;|4|3|3|1|5de445
direct|missing_fade|NightVision=1,12.5,25.5;|4|3|0|2|2d591b
direct|missing_fade|NightVision=1,12.5,25.5;|4|3|1|2|389d23
direct|missing_fade|NightVision=1,12.5,25.5;|4|3|2|2|54cc2b
direct|missing_fade|NightVision=1,12.5,25.5;|4|3|3|2|6fff4d
chain|single_pixel|NightVision=1;|1|1|0|0|66cc55
chain|one_column|NightVision=1;|1|13|0|0|55094d
chain|one_column|NightVision=1;|1|13|0|1|0f270c
chain|one_column|NightVision=1;|1|13|0|6|532f07
chain|one_column|NightVision=1;|1|13|0|11|200875
chain|one_column|NightVision=1;|1|13|0|12|826d1a
chain|one_row|NightVision=1,12.5,25.5,50.5;|5|1|0|0|0e140a
chain|one_row|NightVision=1,12.5,25.5,50.5;|5|1|1|0|182c27
chain|one_row|NightVision=1,12.5,25.5,50.5;|5|1|2|0|2e4152
chain|one_row|NightVision=1,12.5,25.5,50.5;|5|1|3|0|4b5775
chain|one_row|NightVision=1,12.5,25.5,50.5;|5|1|4|0|515e4f
chain|pixel_limit|NightVision=1;|40|25|0|0|140212
chain|pixel_limit|NightVision=1;|40|25|1|0|030903
chain|pixel_limit|NightVision=1;|40|25|39|0|090f08
chain|pixel_limit|NightVision=1;|40|25|20|12|21451c
chain|pixel_limit|NightVision=1;|40|25|0|24|191d02
chain|pixel_limit|NightVision=1;|40|25|39|24|15201e
chain|pixel_limit|NightVision=1;|40|25|17|18|1f5a21
chain|pixel_limit|NightVision=1;|40|25|31|5|091825
chain|over_limit|NightVision=1;|40|26|0|0|140212
chain|over_limit|NightVision=1;|40|26|1|0|030903
chain|over_limit|NightVision=1;|40|26|39|0|090f08
chain|over_limit|NightVision=1;|40|26|20|13|236014
chain|over_limit|NightVision=1;|40|26|0|25|0a0d05
chain|over_limit|NightVision=1;|40|26|39|25|0e0d0b
chain|over_limit|NightVision=1;|40|26|17|18|215d21
chain|over_limit|NightVision=1;|40|26|31|5|091825
chain|large|NightVision=1,25.5,-12.5,33.5;|113|79|0|0|22221f
chain|large|NightVision=1,25.5,-12.5,33.5;|113|79|1|0|222b2e
chain|large|NightVision=1,25.5,-12.5,33.5;|113|79|112|0|74c11a
chain|large|NightVision=1,25.5,-12.5,33.5;|113|79|56|39|74772a
chain|large|NightVision=1,25.5,-12.5,33.5;|113|79|0|78|5a4e1c
chain|large|NightVision=1,25.5,-12.5,33.5;|113|79|112|78|5f321e
chain|large|NightVision=1,25.5,-12.5,33.5;|113|79|15|23|625238
chain|large|NightVision=1,25.5,-12.5,33.5;|113|79|89|61|3d822c
chain|large|NightVision=1,25.5,-12.5,33.5;|113|79|57|3|304e28
chain|large|NightVision=1,25.5,-12.5,33.5;|113|79|32|76|526967
chain|fade_9999|NightVision=1,25.5,-12.5,99.99;|5|1|4|0|396073|linear
chain|fade_99999999|NightVision=1,25.5,-12.5,99.999999;|5|1|4|0|396073|linear
chain|fade_100|NightVision=1,25.5,-12.5,100;|5|1|4|0|835d1f|linear
chain|fade_1000001|NightVision=1,25.5,-12.5,100.0001;|5|1|4|0|835d1f|linear
chain|contrast_00001|NightVision=1,25,0.0001,0;|4|3|0|0|2d1b2b|linear
chain|contrast_00001|NightVision=1,25,0.0001,0;|4|3|3|2|6fe456|linear
chain|brightness_nan|NightVision=1,nan,25.5,10;|4|3|0|0|050402|linear
chain|brightness_nan|NightVision=1,nan,25.5,10;|4|3|3|2|62f336|linear
chain|contrast_inf|NightVision=1,12.5,inf,10;|4|3|0|0|1e111c|linear
chain|contrast_inf|NightVision=1,12.5,inf,10;|4|3|3|2|66d242|linear
chain|fade_1e999|NightVision=1,12.5,25.5,1e999;|4|3|0|0|160013|linear
chain|fade_1e999|NightVision=1,12.5,25.5,1e999;|4|3|3|2|6fff4d|linear
chain|random1040|NightVision=1,25.5,-12.5,33.5;|1040|7|0|0|554e5b|rng1040
chain|random1040|NightVision=1,25.5,-12.5,33.5;|1040|7|1039|0|35313e|rng1040
chain|random1040|NightVision=1,25.5,-12.5,33.5;|1040|7|0|6|3d4d46|rng1040
chain|random1040|NightVision=1,25.5,-12.5,33.5;|1040|7|1039|6|545345|rng1040
chain|random1040|NightVision=1,25.5,-12.5,33.5;|1040|7|520|3|33403d|rng1040
chain|random113|NightVision=1,25.5,-12.5,33.5;|113|79|0|0|554e5b|rng113_dark
chain|random113|NightVision=1,25.5,-12.5,33.5;|113|79|112|0|4bab3c|rng113_dark
chain|random113|NightVision=1,25.5,-12.5,33.5;|113|79|0|78|356448|rng113_dark
chain|random113|NightVision=1,25.5,-12.5,33.5;|113|79|112|78|82794f|rng113_dark
chain|random113|NightVision=1,25.5,-12.5,33.5;|113|79|56|39|629e61|rng113_dark
chain|random113|NightVision=1,25.5,-12.5,33.5;|113|79|6|0|485837|rng113_dark
chain|random113|NightVision=1,25.5,-12.5,33.5;|113|79|28|1|1d1f23|rng113_dark
chain|random13|NightVision=1,25.5,-12.5,33.5;|13|78|0|0|554e5b|rng13_bright
chain|random13|NightVision=1,25.5,-12.5,33.5;|13|78|12|0|695c61|rng13_bright
chain|random13|NightVision=1,25.5,-12.5,33.5;|13|78|0|77|4c4740|rng13_bright
chain|random13|NightVision=1,25.5,-12.5,33.5;|13|78|12|77|a55484|rng13_bright
chain|random13|NightVision=1,25.5,-12.5,33.5;|13|78|5|4|2d453a|rng13_bright
chain|random13|NightVision=1,25.5,-12.5,33.5;|13|78|7|4|313e43|rng13_bright
chain|random13|NightVision=1,25.5,-12.5,33.5;|13|78|0|39|77846d|rng13_bright
chain|random13|NightVision=1,25.5,-12.5,33.5;|13|78|6|38|4e473f|rng13_bright
"#;

#[cfg(test)]
mod tesztek {
    use super::PICASAPY_PIXELTABLA;
    use crate::Hiba;
    use image::{Rgb, RgbImage};
    use std::collections::HashMap;

    fn bemenet(szelesseg: u32, magassag: u32) -> RgbImage {
        RgbImage::from_fn(szelesseg, magassag, |x, y| {
            let x = u64::from(x);
            let y = u64::from(y);
            Rgb([
                ((31 * x + 19 * y + 7) % 256) as u8,
                ((13 * x + 47 * y + 41) % 256) as u8,
                ((71 * x + 23 * y + 3) % 256) as u8,
            ])
        })
    }

    fn bemenet_minta(szelesseg: u32, magassag: u32, tipus: &str) -> RgbImage {
        if tipus.is_empty() || tipus == "linear" {
            return bemenet(szelesseg, magassag);
        }
        let kilogo = match tipus {
            "rng1040" => Some((1, 3, [0, 0, 0])),
            "rng113_dark" => Some((28, 1, [0, 0, 0])),
            "rng13_bright" => Some((0, 39, [u8::MAX; 3])),
            _ => None,
        };
        let mut allapot = 102_u32;
        RgbImage::from_fn(szelesseg, magassag, |x, y| {
            let veletlen = Rgb(std::array::from_fn(|_| {
                allapot ^= allapot.wrapping_shl(13);
                allapot ^= allapot >> 17;
                allapot ^= allapot.wrapping_shl(5);
                64 + (allapot % 128) as u8
            }));
            kilogo
                .filter(|(kilogo_x, kilogo_y, _)| x == *kilogo_x && y == *kilogo_y)
                .map(|(_, _, szin)| Rgb(szin))
                .unwrap_or(veletlen)
        })
    }

    fn rgb(hex: &str) -> [u8; 3] {
        std::array::from_fn(|csatorna| {
            let kezdet = csatorna * 2;
            u8::from_str_radix(&hex[kezdet..kezdet + 2], 16).unwrap_or_default()
        })
    }

    #[test]
    fn teljes_lanc_es_kezi_parameterek_egyeznek_a_futtatott_picasapy_tabla_pixeleivel() {
        let mut kimenetek = HashMap::<String, RgbImage>::new();
        for sor in PICASAPY_PIXELTABLA.lines().filter(|sor| !sor.is_empty()) {
            let mezok: Vec<_> = sor.split('|').collect();
            assert!(
                mezok.len() == 8 || mezok.len() == 9,
                "Hibás NightVision táblasor: {sor}"
            );
            let mezo = |index| mezok.get(index).copied().unwrap_or_default();
            let modul = mezo(0);
            let eset = mezo(1);
            let lanc = mezo(2);
            let szelesseg = mezo(3);
            let magassag = mezo(4);
            let x = mezo(5);
            let y = mezo(6);
            let hex = mezo(7);
            let bemenet_tipus = mezo(8);
            let szelesseg = szelesseg.parse::<u32>().unwrap_or_default();
            let magassag = magassag.parse::<u32>().unwrap_or_default();
            let x = x.parse::<u32>().unwrap_or_default();
            let y = y.parse::<u32>().unwrap_or_default();
            let kimenet = kimenetek.entry(eset.to_owned()).or_insert_with(|| {
                let kep = bemenet_minta(szelesseg, magassag, bemenet_tipus);
                let eredmeny = if modul == "chain" {
                    crate::alkalmaz_szigoruan(lanc, &kep)
                } else {
                    let parameterek = lanc
                        .strip_prefix("NightVision=1")
                        .and_then(|ertek| ertek.strip_suffix(';'))
                        .unwrap_or_default()
                        .strip_prefix(',')
                        .map(|ertek| ertek.split(',').map(str::to_owned).collect::<Vec<_>>())
                        .unwrap_or_default();
                    super::alkalmaz(&kep, &parameterek)
                };
                assert!(eredmeny.is_ok(), "{eset}: {eredmeny:?}");
                eredmeny.unwrap_or(kep)
            });
            assert_eq!(
                kimenet.get_pixel(x, y).0,
                rgb(hex),
                "{eset}, lánc {lanc}, ({x}, {y})"
            );
        }
    }

    #[test]
    fn ures_es_nem_szamszeru_ertek_hibat_ad_a_feldolgozonel() {
        let kep = bemenet(4, 3);
        for index in 0..3 {
            for nyers in ["", "nem-szam"] {
                let mut parameterek = vec!["0".to_owned(); 3];
                parameterek[index] = nyers.to_owned();
                assert_eq!(
                    super::alkalmaz(&kep, &parameterek),
                    Err(Hiba::HibasParameter {
                        effekt: "nightvision".to_owned(),
                        ok: nyers.to_owned(),
                    }),
                    "paraméter index: {index}, érték: {nyers:?}"
                );
            }
        }
    }

    #[test]
    fn nem_veges_ertekek_a_hianyzo_parameterek_alapertekeit_hasznaljak() {
        let kep = bemenet(4, 3);
        let eredmeny = super::alkalmaz(
            &kep,
            &["nan".to_owned(), "inf".to_owned(), "-inf".to_owned()],
        );
        assert!(eredmeny.is_ok(), "{eredmeny:?}");
        assert_eq!(eredmeny.unwrap_or_default().get_pixel(0, 0).0, [20, 2, 18]);
    }

    #[test]
    fn tartomanyon_kivuli_ertekek_a_picasapy_mukodesi_tartomanyara_vagodnak() {
        let kep = bemenet(4, 3);
        let felso = super::alkalmaz(
            &kep,
            &["200".to_owned(), "-200".to_owned(), "0".to_owned()],
        );
        assert!(felso.is_ok(), "{felso:?}");
        assert_eq!(felso.unwrap_or_default().get_pixel(0, 0).0, [64, 64, 64]);

        let also = super::alkalmaz(
            &kep,
            &["-200".to_owned(), "200".to_owned(), "-50".to_owned()],
        );
        assert!(also.is_ok(), "{also:?}");
        assert_eq!(also.unwrap_or_default().get_pixel(3, 2).0, [0, 255, 0]);
    }

    #[test]
    fn kis_kontrasztnal_a_picasapy_korai_none_ag_marad_ervenyes() {
        assert!(super::kontraszt_matrix(0.0001).is_none());
    }

    #[test]
    fn az_auto_fix_mintaracs_kepernyon_kivuli_agat_feketen_tartja() {
        let forras = include_str!("nightvision.rs");
        let fekete_tartalek = forras
            .split_once("if *x < kep.width() && y < kep.height()")
            .map(|(_, utan)| {
                utan.split_once("};")
                    .map(|(ag, _)| ag.contains("else") && ag.contains("[0; 3]"))
                    .unwrap_or(false)
            })
            .unwrap_or(false);
        assert!(fekete_tartalek, "A képen kívüli minta fekete ága hiányzik");
    }

    #[test]
    fn ures_kepek_maradnak_ures_es_egy_pixel_eset_sem_panikol() {
        for (szelesseg, magassag) in [(0, 0), (0, 5), (5, 0)] {
            let kep = RgbImage::new(szelesseg, magassag);
            let eredmeny = super::alkalmaz(&kep, &[]);
            assert!(eredmeny.is_ok(), "{szelesseg}x{magassag}: {eredmeny:?}");
            assert_eq!(eredmeny.unwrap_or_default(), kep);
        }

        let egy_pixel = bemenet(1, 1);
        let eredmeny = super::alkalmaz(&egy_pixel, &[]);
        assert!(eredmeny.is_ok(), "{eredmeny:?}");
        assert_eq!(eredmeny.unwrap_or_default().get_pixel(0, 0).0, [102, 204, 85]);
    }
}
