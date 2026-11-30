pub const NEV: &str = "orton";
pub const LANC_NEV: &str = "Orton";

const BLOOM_ALAP: f64 = 25.0;
const FENYER_ALAP: f64 = 50.0;
const FADE_ALAP: f64 = 0.0;
const ELMOSAS_MINOSEGE: usize = 3;

/// A PicasaPy Orton-láncát alkalmazza RGB-képen.
///
/// A PicasaPy Orton paramétereire a lánc nem alkalmaz csúszkatartomány-vágást.
/// A natív elmosás a sugarat a kép méretéhez és saját felső korlátjához igazítja,
/// a Fade keverési súlya pedig 0 és 1 közé kerül.
pub fn alkalmaz(
    kep: &image::RgbImage,
    parameterek: &[String],
) -> Result<image::RgbImage, crate::Hiba> {
    let bloom = mezo(parameterek, 0, BLOOM_ALAP)?;
    let fenyer = mezo(parameterek, 1, FENYER_ALAP)?;
    let fade = mezo(parameterek, 2, FADE_ALAP)?;

    let elmosott = nativ_elmosas(kep, bloom);
    let gorbe = mestergorbe_tabla(fenyer);
    let mut eredmeny = image::RgbImage::new(kep.width(), kep.height());
    for (cel, (alap, elmosas)) in eredmeny
        .pixels_mut()
        .zip(kep.pixels().zip(elmosott.pixels()))
    {
        for csatorna in 0..3 {
            let kevert = overlay(alap[csatorna], elmosas[csatorna]);
            cel[csatorna] = gorbe[usize::from(kevert)];
        }
    }

    Ok(fade_keveres(kep, &eredmeny, fade))
}

fn mezo(parameterek: &[String], index: usize, alap: f64) -> Result<f64, crate::Hiba> {
    let Some(nyers) = parameterek.get(index) else {
        return Ok(alap);
    };
    let nyers = nyers.trim();
    let ertek = nyers
        .parse::<f64>()
        .map_err(|_| crate::Hiba::HibasParameter {
            effekt: NEV.to_owned(),
            ok: nyers.to_owned(),
        })?;
    Ok(if ertek.is_finite() { ertek } else { alap })
}

fn nativ_elmosas(kep: &image::RgbImage, sugar: f64) -> image::RgbImage {
    let szelesseg = kep.width() as usize;
    let magassag = kep.height() as usize;
    if szelesseg == 0 || magassag == 0 {
        return kep.clone();
    }

    let sugar = kvantal_sugar(sugar);
    let x_sugar = vagott_sugar(sugar, szelesseg);
    let y_sugar = vagott_sugar(sugar, magassag);
    let mut pixelek: Vec<[u8; 3]> = kep.pixels().map(|pixel| pixel.0).collect();

    if szelesseg >= 2 && x_sugar > 1.0 {
        let egyutthatok = sugar_egyutthatok(x_sugar);
        for _ in 0..ELMOSAS_MINOSEGE {
            pixelek = doboz_menet(&pixelek, szelesseg, magassag, true, egyutthatok);
        }
    }
    if magassag >= 2 && y_sugar > 1.0 {
        let egyutthatok = sugar_egyutthatok(y_sugar);
        for _ in 0..ELMOSAS_MINOSEGE {
            pixelek = doboz_menet(&pixelek, szelesseg, magassag, false, egyutthatok);
        }
    }

    let mut eredmeny = image::RgbImage::new(kep.width(), kep.height());
    for (cel, pixel) in eredmeny.pixels_mut().zip(pixelek) {
        *cel = image::Rgb(pixel);
    }
    eredmeny
}

fn kvantal_sugar(sugar: f64) -> f32 {
    let sugar = sugar as f32;
    if sugar > 255.0 {
        return 255.0;
    }
    if sugar.is_nan() || sugar < 1.0 {
        return 0.0;
    }
    for (also, felso, also_zart) in [
        (5.0_f32, 5.13_f32, false),
        (4.0, 4.13, false),
        (3.0, 3.0625, true),
        (2.0, 2.065, false),
    ] {
        if (if also_zart {
            sugar >= also
        } else {
            sugar > also
        }) && sugar < felso
        {
            return felso;
        }
    }
    sugar
}

fn vagott_sugar(sugar: f32, tengelyhossz: usize) -> f32 {
    let sugar = if sugar > 0.0 { sugar } else { 0.0 };
    sugar.min(253.0).min(tengelyhossz as f32 * 0.5)
}

#[derive(Clone, Copy)]
struct BlurEgyutthatok {
    felso_kitevő: u32,
    sugar_minta: usize,
    szelso_suly: u32,
    oszto: u32,
}

fn sugar_egyutthatok(sugar: f32) -> BlurEgyutthatok {
    let mut egesz_resz = sugar as i32;
    let mut kitevő = 6_u32;
    if egesz_resz > 1 {
        while kitevő != 0 {
            kitevő -= 1;
            egesz_resz >>= 1;
            if egesz_resz <= 1 {
                break;
            }
        }
    }

    if kitevő != 0 {
        let resz_szorzo = (1_u32 << (kitevő - 1)) as f64;
        let v = ((f64::from(sugar) - 1.0) * resz_szorzo).trunc() as u32;
        let maszk = (1_u32 << kitevő) - 1;
        let szelso_suly = v & maszk;
        let sugar_minta = (((v & !maszk) >> kitevő) + 1) as usize;
        return BlurEgyutthatok {
            felso_kitevő: kitevő,
            sugar_minta,
            szelso_suly,
            oszto: (1_u32 << kitevő) + 2 * v,
        };
    }

    let eltolva = f64::from((sugar - 1.0).ceil()) * -0.5;
    let egesz_eltolas = eltolva.trunc() as i32;
    let sugar_minta = (1 - egesz_eltolas) as usize;
    BlurEgyutthatok {
        felso_kitevő: 0,
        sugar_minta,
        szelso_suly: 0,
        oszto: (2 * sugar_minta - 1) as u32,
    }
}

fn doboz_menet(
    pixelek: &[[u8; 3]],
    szelesseg: usize,
    magassag: usize,
    vizszintes: bool,
    egyutthatok: BlurEgyutthatok,
) -> Vec<[u8; 3]> {
    let mut eredmeny = vec![[0_u8; 3]; pixelek.len()];
    let tengelyhossz = if vizszintes { szelesseg } else { magassag };
    let belso_suly = 1_u32 << egyutthatok.felso_kitevő;

    for y in 0..magassag {
        for x in 0..szelesseg {
            let index = y * szelesseg + x;
            let pozicio = if vizszintes { x } else { y };
            let mut osszegek = [0_u64; 3];
            for eltolás in -(egyutthatok.sugar_minta as isize)
                ..=(egyutthatok.sugar_minta as isize)
            {
                let tavolsag = eltolás.unsigned_abs();
                let suly = if tavolsag == egyutthatok.sugar_minta {
                    egyutthatok.szelso_suly
                } else {
                    belso_suly
                };
                let mintapozicio = (pozicio as isize + eltolás)
                    .clamp(0, tengelyhossz as isize - 1) as usize;
                let minta_index = if vizszintes {
                    y * szelesseg + mintapozicio
                } else {
                    mintapozicio * szelesseg + x
                };
                for (osszeg, csatorna) in osszegek.iter_mut().zip(pixelek[minta_index]) {
                    *osszeg += u64::from(csatorna) * u64::from(suly);
                }
            }
            eredmeny[index] = std::array::from_fn(|csatorna| {
                (osszegek[csatorna] / u64::from(egyutthatok.oszto)) as u8
            });
        }
    }
    eredmeny
}

fn overlay(alap: u8, reteg: u8) -> u8 {
    let alap = i32::from(alap);
    let reteg = i32::from(reteg);
    let eredmeny = if alap <= 127 {
        2 * alap * reteg / 255
    } else if alap == 255 && reteg == 255 {
        255
    } else {
        (65_024 - 2 * (255 - alap) * (255 - reteg)) / 255
    };
    eredmeny.clamp(0, 255) as u8
}

fn mestergorbe_tabla(fenyer: f64) -> [u8; 256] {
    let kozep = 128.0 + (fenyer - 50.0) * 75.0 / 50.0;
    let pontok = [(0.0, 0.0), (128.0, kozep), (255.0, 255.0)];
    let masodik = spline_masodik_derivaltak(&pontok);
    std::array::from_fn(|bemenet| {
        let master = spline_ertek(&pontok, &masodik, bemenet as f64, |ertek| ertek.powi(3)) as f32;
        let ertek = f64::from(master);
        if ertek.is_nan() {
            0
        } else {
            (ertek + 0.5).trunc().clamp(0.0, 255.0) as u8
        }
    })
}

pub(super) fn spline_masodik_derivaltak(pontok: &[(f64, f64)]) -> Vec<f64> {
    let mut masodik = vec![0.0_f64; pontok.len()];
    let mut seged = vec![0.0_f64; pontok.len()];
    for index in 1..pontok.len() - 1 {
        let sigma = (pontok[index].0 - pontok[index - 1].0)
            / (pontok[index + 1].0 - pontok[index - 1].0);
        let fordulo = sigma * masodik[index - 1] + 2.0;
        masodik[index] = (sigma - 1.0) / fordulo;
        let meredekseg = (pontok[index + 1].1 - pontok[index].1)
            / (pontok[index + 1].0 - pontok[index].0)
            - (pontok[index].1 - pontok[index - 1].1)
                / (pontok[index].0 - pontok[index - 1].0);
        seged[index] = (6.0 * meredekseg
            / (pontok[index + 1].0 - pontok[index - 1].0)
            - sigma * seged[index - 1])
            / fordulo;
    }
    for index in (1..pontok.len() - 1).rev() {
        masodik[index] = masodik[index] * masodik[index + 1] + seged[index];
    }
    masodik
}

pub(super) fn spline_ertek(
    pontok: &[(f64, f64)],
    masodik: &[f64],
    x: f64,
    hatvany: impl Fn(f64) -> f64,
) -> f64 {
    let felso = pontok
        .partition_point(|pont| pont.0 <= x)
        .clamp(1, pontok.len() - 1);
    let also = felso - 1;
    let tavolsag = pontok[felso].0 - pontok[also].0;
    let bal = (pontok[felso].0 - x) / tavolsag;
    let jobb = (x - pontok[also].0) / tavolsag;
    bal * pontok[also].1
        + jobb * pontok[felso].1
        + ((hatvany(bal) - bal) * masodik[also]
            + (hatvany(jobb) - jobb) * masodik[felso])
            * tavolsag
            * tavolsag
            / 6.0
}

fn fade_keveres(
    alap: &image::RgbImage,
    reteg: &image::RgbImage,
    fade: f64,
) -> image::RgbImage {
    let alfa = (1.0 - fade / 100.0).clamp(0.0, 1.0);
    if kozel(alfa, 1.0) {
        return reteg.clone();
    }
    if kozel(alfa, 0.0) {
        return alap.clone();
    }

    let mut suly = ((alfa as f32) * 256.0_f32).trunc() as i32;
    if suly > 0 {
        suly -= 1;
    }
    image::RgbImage::from_fn(alap.width(), alap.height(), |x, y| {
        let alap_pixel = alap.get_pixel(x, y);
        let reteg_pixel = reteg.get_pixel(x, y);
        let utolso_paratlan = alap.width() % 2 == 1 && x + 1 == alap.width();
        image::Rgb(std::array::from_fn(|csatorna| {
            let alap_ertek = i32::from(alap_pixel[csatorna]);
            let reteg_ertek = i32::from(reteg_pixel[csatorna]);
            if utolso_paratlan {
                (reteg_ertek + (((alap_ertek - reteg_ertek) * suly) >> 8)) as u8
            } else {
                ((alap_ertek * (255 - suly) + reteg_ertek * suly) >> 8) as u8
            }
        }))
    })
}

fn kozel(ertek: f64, cel: f32) -> bool {
    ((ertek as f32).to_bits()).abs_diff(cel.to_bits()) < 8
}

#[cfg(test)]
mod tesztek {
    use image::{Rgb, RgbImage};

    // Előállító parancs a PicasaPy 0740144f gyökeréből, a teljes renderlánccal:
    // PYTHONPATH=src python - <<'PY'
    // import numpy as np
    // from picasapy.ini.filters import parse_filters
    // from picasapy.render.chain import apply_filters
    // cases = [("paratlan_szeles_alap", 5, 3, "Orton=1;"),
    //          ("paros_szeles_nem_alap", 4, 3, "Orton=1,37.5,75,50;"),
    //          ("egyszeru_oszlop_paratlan_fade", 1, 7, "Orton=1,50,25,50;"),
    //          ("tartomanyon_kivuli_sor", 7, 1, "Orton=1,80,150,-20;")]
    // for nev, w, h, lanc in cases:
    //     y, x = np.indices((h, w), dtype=np.uint16)
    //     kep = np.stack(((x*41+y*23+19)%256, (x*13+y*67+83)%256,
    //                     (x*97+y*31+7)%256), axis=-1).astype(np.uint8)
    //     print(nev, apply_filters(kep.copy(), tuple(parse_filters(lanc))).image.reshape(-1, 3).tolist())
    // PY
    const MERESI_TABLA: [(&str, u32, u32, &str, &[u8]); 4] = [
        (
            "paratlan_szeles_alap",
            5,
            3,
            "Orton=1;",
            &[
                8, 76, 4, 35, 91, 77, 85, 110, 195, 153, 129, 40, 202, 144, 133, 22, 172, 25,
                57, 181, 109, 118, 188, 230, 184, 193, 72, 224, 202, 172, 41, 235, 49, 84, 240,
                145, 153, 245, 5, 209, 0, 101, 241, 9, 205,
            ],
        ),
        (
            "paros_szeles_nem_alap",
            4,
            3,
            "Orton=1,37.5,75,50;",
            &[
                14, 94, 5, 53, 109, 105, 106, 126, 209, 157, 141, 45, 35, 175, 35, 80, 186, 138,
                136, 194, 235, 183, 203, 77, 60, 229, 68, 109, 237, 172, 165, 245, 6, 204, 0, 103,
            ],
        ),
        (
            "egyszeru_oszlop_paratlan_fade",
            1,
            7,
            "Orton=1,50,25,50;",
            &[
                10, 65, 3, 25, 128, 22, 41, 207, 45, 61, 21, 73, 84, 80, 110, 112, 157, 153,
                141, 229, 191,
            ],
        ),
        (
            "tartomanyon_kivuli_sor",
            7,
            1,
            "Orton=1,80,150,-20;",
            &[
                22, 160, 8, 93, 192, 181, 196, 228, 255, 255, 255, 106, 255, 255, 255, 255, 255,
                255, 19, 255, 200,
            ],
        ),
    ];

    // A nagy sugarú és vektoros ágak táblája a PicasaPy teljes láncából készült.
    // Előállító parancs a PicasaPy 0740144f gyökeréből:
    // PYTHONPATH=src python3 - <<'PY'
    // import numpy as np
    // from picasapy.ini.filters import parse_filters
    // from picasapy.render.chain import apply_filters
    // p97 = [(0,0),(1,1),(48,30),(96,60),(96,30),(31,45)]
    // p301 = [(0,0),(1,0),(150,100),(300,200),(300,100),(150,200),(220,71)]
    // p601 = [(0,0),(1,0),(150,0),(300,0),(450,0),(599,0),(600,0)]
    // p601cap = [(16,0),(57,0),(62,0),(108,0),(150,0),(225,0),(261,0),(300,0),(450,0),(600,0)]
    // cases = [("bloom_2_5",97,61,"Orton=1,2.5,50,0;",p97),
    //          ("bloom_2_05",97,61,"Orton=1,2.05,50,0;",p97),
    //          ("bloom_3",97,61,"Orton=1,3,50,0;",p97),
    //          ("bloom_4_1",97,61,"Orton=1,4.1,50,0;",p97),
    //          ("bloom_5_1",97,61,"Orton=1,5.1,50,0;",p97),
    //          ("bloom_25",97,61,"Orton=1,25,50,0;",p97),
    //          ("nan_bloom_unclipped",97,61,"Orton=1,nan,50,0;",p97),
    //          ("bloom_64",301,201,"Orton=1,64,50,0;",p301),
    //          ("bloom_64_5",301,201,"Orton=1,64.5,50,0;",p301),
    //          ("bloom_130",301,201,"Orton=1,130,50,0;",p301),
    //          ("bloom_130_5",301,201,"Orton=1,130.5,50,0;",p301),
    //          ("bloom_253",601,1,"Orton=1,253,50,0;",p601),
    //          ("bloom_300",601,1,"Orton=1,300,50,0;",p601cap),
    //          ("odd_9x5_fade50",9,5,"Orton=1,25,50,50;",[(0,0),(7,2),(8,2),(7,4),(8,4),(4,2)]),
    //          ("overlay_white_white",3,3,"Orton=1,25,50,0;",[(0,0),(1,1),(2,2)])]
    // def source(w,h):
    //     y,x=np.indices((h,w),dtype=np.uint32)
    //     return np.stack(((x*41+y*23+19)%256,(x*13+y*67+83)%256,
    //                     (x*97+y*31+7)%256),axis=-1).astype(np.uint8)
    // def source_lcg(w,h):
    //     state=0
    //     values=[]
    //     for _ in range(w*h*3):
    //         state=(state*1664525+1013904223)&0xffffffff
    //         values.append(state>>24)
    //     return np.array(values,dtype=np.uint8).reshape(h,w,3)
    // for name,w,h,lanc,coords in cases:
    //     if name.startswith("overlay_"): image=np.full((h,w,3),255,dtype=np.uint8)
    //     elif name == "bloom_300": image=source_lcg(w,h)
    //     else: image=source(w,h)
    //     out=apply_filters(image.copy(),tuple(parse_filters(lanc))).image
    //     print(name,[(x,y,*map(int,out[y,x])) for x,y in coords])
    // PY
    type Mintapont = (u32, u32, [u8; 3]);
    type MertSor = (
        &'static str,
        u32,
        u32,
        &'static str,
        MintaBemenet,
        &'static [Mintapont],
    );

    #[derive(Clone, Copy)]
    enum MintaBemenet {
        Keplet,
        Feher,
        Veletlen,
    }

    const NAGY_SUGAR_MERESI_TABLA: &[MertSor] = &[
        (
            "bloom_2_5",
            97,
            61,
            "Orton=1,2.5,50,0;",
            MintaBemenet::Keplet,
            &[
                (0, 0, [8, 83, 4]),
                (1, 1, [60, 166, 110]),
                (48, 30, [110, 159, 219]),
                (96, 60, [228, 239, 168]),
                (96, 30, [33, 10, 8]),
                (31, 45, [19, 178, 60]),
            ],
        ),
        (
            "bloom_2_05",
            97,
            61,
            "Orton=1,2.05,50,0;",
            MintaBemenet::Keplet,
            &[
                (0, 0, [8, 80, 4]),
                (1, 1, [58, 169, 110]),
                (48, 30, [109, 161, 219]),
                (96, 60, [229, 240, 170]),
                (96, 30, [32, 10, 8]),
                (31, 45, [18, 181, 59]),
            ],
        ),
        (
            "bloom_3",
            97,
            61,
            "Orton=1,3,50,0;",
            MintaBemenet::Keplet,
            &[
                (0, 0, [9, 83, 4]),
                (1, 1, [61, 164, 110]),
                (48, 30, [111, 158, 218]),
                (96, 60, [226, 238, 168]),
                (96, 30, [34, 11, 8]),
                (31, 45, [19, 176, 60]),
            ],
        ),
        (
            "bloom_4_1",
            97,
            61,
            "Orton=1,4.1,50,0;",
            MintaBemenet::Keplet,
            &[
                (0, 0, [13, 81, 4]),
                (1, 1, [68, 161, 110]),
                (48, 30, [113, 157, 218]),
                (96, 60, [219, 236, 170]),
                (96, 30, [35, 11, 8]),
                (31, 45, [20, 173, 59]),
            ],
        ),
        (
            "bloom_5_1",
            97,
            61,
            "Orton=1,5.1,50,0;",
            MintaBemenet::Keplet,
            &[
                (0, 0, [14, 80, 5]),
                (1, 1, [69, 161, 110]),
                (48, 30, [114, 156, 218]),
                (96, 60, [217, 235, 170]),
                (96, 30, [35, 11, 8]),
                (31, 45, [20, 172, 59]),
            ],
        ),
        (
            "bloom_25_unclipped",
            97,
            61,
            "Orton=1,25,50,0;",
            MintaBemenet::Keplet,
            &[
                (0, 0, [16, 82, 6]),
                (1, 1, [74, 161, 121]),
                (48, 30, [114, 155, 215]),
                (96, 60, [217, 232, 170]),
                (96, 30, [36, 12, 8]),
                (31, 45, [20, 171, 56]),
            ],
        ),
        (
            "nan_bloom_unclipped",
            97,
            61,
            "Orton=1,nan,50,0;",
            MintaBemenet::Keplet,
            &[
                (0, 0, [16, 82, 6]),
                (1, 1, [74, 161, 121]),
                (48, 30, [114, 155, 215]),
                (96, 60, [217, 232, 170]),
                (96, 30, [36, 12, 8]),
                (31, 45, [20, 171, 56]),
            ],
        ),
        (
            "bloom_64",
            301,
            201,
            "Orton=1,64,50,0;",
            MintaBemenet::Keplet,
            &[
                (0, 0, [16, 79, 6]),
                (1, 0, [53, 91, 92]),
                (150, 100, [20, 28, 248]),
                (300, 200, [20, 232, 236]),
                (300, 100, [26, 185, 206]),
                (150, 200, [16, 71, 20]),
                (220, 71, [174, 19, 251]),
            ],
        ),
        (
            "bloom_64_5",
            301,
            201,
            "Orton=1,64.5,50,0;",
            MintaBemenet::Keplet,
            &[
                (0, 0, [16, 79, 6]),
                (1, 0, [53, 91, 92]),
                (150, 100, [20, 28, 248]),
                (300, 200, [20, 232, 236]),
                (300, 100, [26, 185, 206]),
                (150, 200, [16, 71, 20]),
                (220, 71, [175, 19, 251]),
            ],
        ),
        (
            "bloom_130",
            301,
            201,
            "Orton=1,130,50,0;",
            MintaBemenet::Keplet,
            &[
                (0, 0, [16, 78, 6]),
                (1, 0, [53, 90, 92]),
                (150, 100, [20, 28, 248]),
                (300, 200, [20, 232, 236]),
                (300, 100, [26, 185, 206]),
                (150, 200, [16, 71, 20]),
                (220, 71, [173, 19, 251]),
            ],
        ),
        (
            "bloom_130_5",
            301,
            201,
            "Orton=1,130.5,50,0;",
            MintaBemenet::Keplet,
            &[
                (0, 0, [16, 78, 6]),
                (1, 0, [53, 90, 92]),
                (150, 100, [20, 28, 248]),
                (300, 200, [20, 232, 236]),
                (300, 100, [26, 185, 206]),
                (150, 200, [16, 71, 20]),
                (220, 71, [173, 19, 251]),
            ],
        ),
        (
            "bloom_253",
            601,
            1,
            "Orton=1,253,50,0;",
            MintaBemenet::Keplet,
            &[
                (0, 0, [13, 72, 4]),
                (1, 0, [42, 84, 71]),
                (150, 0, [22, 240, 216]),
                (300, 0, [30, 141, 177]),
                (450, 0, [33, 47, 131]),
                (599, 0, [1, 201, 253]),
                (600, 0, [33, 212, 86]),
            ],
        ),
        (
            "bloom_300",
            601,
            1,
            "Orton=1,300,50,0;",
            MintaBemenet::Veletlen,
            &[
                (16, 0, [59, 122, 38]),
                (57, 0, [89, 137, 141]),
                (62, 0, [146, 191, 149]),
                (108, 0, [196, 152, 30]),
                (150, 0, [70, 139, 165]),
                (225, 0, [21, 206, 152]),
                (261, 0, [48, 145, 105]),
                (300, 0, [69, 62, 69]),
                (450, 0, [54, 158, 152]),
                (600, 0, [229, 26, 59]),
            ],
        ),
        (
            "odd_9x5_fade50",
            9,
            5,
            "Orton=1,25,50,50;",
            MintaBemenet::Keplet,
            &[
                (0, 0, [14, 82, 5]),
                (7, 2, [90, 52, 233]),
                (8, 2, [128, 67, 70]),
                (7, 4, [139, 187, 38]),
                (8, 4, [182, 202, 131]),
                (4, 2, [228, 12, 197]),
            ],
        ),
        (
            "overlay_white_white",
            3,
            3,
            "Orton=1,25,50,0;",
            MintaBemenet::Feher,
            &[
                (0, 0, [255, 255, 255]),
                (1, 1, [255, 255, 255]),
                (2, 2, [255, 255, 255]),
            ],
        ),
    ];

    fn bemenet(szelesseg: u32, magassag: u32) -> RgbImage {
        RgbImage::from_fn(szelesseg, magassag, |x, y| {
            Rgb([
                ((x * 41 + y * 23 + 19) % 256) as u8,
                ((x * 13 + y * 67 + 83) % 256) as u8,
                ((x * 97 + y * 31 + 7) % 256) as u8,
            ])
        })
    }

    fn meresi_bemenet(
        szelesseg: u32,
        magassag: u32,
        tipus: MintaBemenet,
    ) -> RgbImage {
        match tipus {
            MintaBemenet::Keplet => bemenet(szelesseg, magassag),
            MintaBemenet::Feher => {
                RgbImage::from_pixel(szelesseg, magassag, Rgb([255, 255, 255]))
            }
            MintaBemenet::Veletlen => {
                let mut allapot = 0_u32;
                RgbImage::from_fn(szelesseg, magassag, |_, _| {
                    Rgb(std::array::from_fn(|_| {
                        allapot = allapot
                            .wrapping_mul(1_664_525)
                            .wrapping_add(1_013_904_223);
                        (allapot >> 24) as u8
                    }))
                })
            }
        }
    }

    fn mert_kimenet(sor: &[u8], szelesseg: u32, magassag: u32) -> RgbImage {
        let kep = RgbImage::from_raw(szelesseg, magassag, sor.to_vec());
        assert!(kep.is_some(), "A mért kimenet bájtszáma egyezzen a képmérettel");
        kep.unwrap_or_else(|| RgbImage::new(szelesseg, magassag))
    }

    #[test]
    fn picasapy_teljes_lancabol_rogzitett_orton_pontmintak_bitre_egyeznek() {
        for (nev, szelesseg, magassag, lanc, vart) in MERESI_TABLA {
            let forras = bemenet(szelesseg, magassag);
            let eredmeny = crate::alkalmaz(lanc, &forras);
            assert!(eredmeny.is_ok(), "Az Orton-lépés sikeres legyen: {nev}");
            let eredmeny = eredmeny.unwrap_or_else(|_| forras.clone());
            assert_eq!(
                eredmeny,
                mert_kimenet(vart, szelesseg, magassag),
                "Eltérő PicasaPy-pontminta: {nev}"
            );
        }
    }

    #[test]
    fn nagy_sugaru_orton_pontok_a_picasapy_teljes_lancaval_bitre_egyeznek() {
        for &(nev, szelesseg, magassag, lanc, tipus, pontok) in NAGY_SUGAR_MERESI_TABLA {
            let forras = meresi_bemenet(szelesseg, magassag, tipus);
            let eredmeny = crate::alkalmaz(lanc, &forras);
            assert!(eredmeny.is_ok(), "Az Orton-lépés sikeres legyen: {nev}");
            let eredmeny = eredmeny.unwrap_or_else(|_| forras.clone());
            for &(x, y, vart) in pontok {
                assert_eq!(
                    *eredmeny.get_pixel(x, y),
                    Rgb(vart),
                    "Eltérő PicasaPy-pontminta: {nev}, ({x},{y})"
                );
            }
        }
    }

    #[test]
    fn hianyzo_mezo_alaperteket_nem_veges_mezo_helyettesito_alaperteket_hasznal() {
        let forras = bemenet(97, 61);
        let vart = bemenet(97, 61);
        let vart_lanc = crate::alkalmaz("Orton=1,25,50,0;", &vart)
            .unwrap_or_else(|_| vart.clone());

        for lanc in [
            "Orton=1;",
            "Orton=1,nan,50,0;",
            "Orton=1,25,inf,0;",
            "Orton=1,25,50,1e999;",
        ] {
            assert_eq!(
                crate::alkalmaz(lanc, &forras),
                Ok(vart_lanc.clone()),
                "Az alapérték nem egyezett ennél a láncnál: {lanc}"
            );
        }
    }

    #[test]
    fn ures_vagy_nem_szamszeru_mezo_eseten_a_lanc_kihagyja_az_effektet() {
        let forras = bemenet(5, 3);

        for lanc in ["Orton=1,,50,0;", "Orton=1,25,50,no-szam;"] {
            assert_eq!(crate::alkalmaz(lanc, &forras), Ok(forras.clone()));
        }
    }

    #[test]
    fn reszleges_vagy_folos_parameterszamnal_a_picarust_lanc_elvagja_a_lepest() {
        let forras = bemenet(5, 3);

        for lanc in ["Orton=1,25;", "Orton=1,25,50,0,1;"] {
            assert_eq!(crate::alkalmaz(lanc, &forras), Ok(forras.clone()));
        }
    }
}
