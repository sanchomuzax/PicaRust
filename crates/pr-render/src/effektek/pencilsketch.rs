pub const NEV: &str = "pencilsketch";
pub const LANC_NEV: &str = "PencilSketch";

const SUGAR_KUSZOB: u64 = 1000;
const ELMOSAS_MINOSEGE: usize = 3;

#[cfg(test)]
#[path = "pencilsketch/tabla.rs"]
mod tabla_ellenorzes;

/// A PicasaPy PencilSketch teljes effektláncát futtatja RGB-képen.
///
/// A lánc szürkít, AutoFixet alkalmaz, az invertált szürkét elhomályosítja,
/// hozzáadja az alaphoz, Overlay keverést és újabb AutoFixet végez, majd
/// mestergörbét és Fade keverést alkalmaz.
pub fn alkalmaz(
    kep: &image::RgbImage,
    parameterek: &[String],
) -> Result<image::RgbImage, crate::Hiba> {
    let sugar = mezo(parameterek, 0, 2.0)?.max(1.3);
    let kontraszt = mezo(parameterek, 1, 100.0)?;
    let fade = mezo(parameterek, 2, 0.0)?;
    if kep.width() == 0 || kep.height() == 0 {
        return Ok(kep.clone());
    }

    let szurke = autofix(&bw_tint(kep));
    let invertalt = image::RgbImage::from_fn(kep.width(), kep.height(), |x, y| {
        let pixel = szurke.get_pixel(x, y);
        image::Rgb([255 - pixel[0], 255 - pixel[1], 255 - pixel[2]])
    });
    let elmosott = nativ_elmosas(&invertalt, sugar);
    let osszeadott = image::RgbImage::from_fn(kep.width(), kep.height(), |x, y| {
        let alap = szurke.get_pixel(x, y);
        let elmosas = elmosott.get_pixel(x, y);
        image::Rgb(std::array::from_fn(|csatorna| {
            alap[csatorna].saturating_add(elmosas[csatorna])
        }))
    });
    let atfedett = image::RgbImage::from_fn(kep.width(), kep.height(), |x, y| {
        let also = szurke.get_pixel(x, y);
        let felso = osszeadott.get_pixel(x, y);
        image::Rgb(std::array::from_fn(|csatorna| {
            overlay(felso[csatorna], also[csatorna])
        }))
    });
    let javitott = autofix(&atfedett);
    let gorbe = mestergorbe_tabla(kontraszt);
    let gorbezett = image::RgbImage::from_fn(kep.width(), kep.height(), |x, y| {
        let pixel = javitott.get_pixel(x, y);
        image::Rgb([
            gorbe[usize::from(pixel[0])],
            gorbe[usize::from(pixel[1])],
            gorbe[usize::from(pixel[2])],
        ])
    });
    Ok(fade_keveres(kep, &gorbezett, fade))
}

fn mezo(parameterek: &[String], index: usize, alap: f64) -> Result<f64, crate::Hiba> {
    let Some(nyers) = parameterek.get(index) else {
        return Ok(alap);
    };
    let ertek = python_float(nyers).map_err(|()| crate::Hiba::HibasParameter {
        effekt: NEV.to_owned(),
        ok: nyers.clone(),
    })?;
    Ok(if ertek.is_finite() { ertek } else { alap })
}

fn python_float(nyers: &str) -> Result<f64, ()> {
    let tiszta = nyers.trim();
    let byteok = tiszta.as_bytes();
    if byteok.iter().enumerate().any(|(index, byte)| {
        *byte == b'_'
            && (index == 0
                || index + 1 == byteok.len()
                || !byteok[index - 1].is_ascii_digit()
                || !byteok[index + 1].is_ascii_digit())
    }) {
        return Err(());
    }
    tiszta.replace('_', "").parse::<f64>().map_err(|_| ())
}

fn bw_tint(kep: &image::RgbImage) -> image::RgbImage {
    image::RgbImage::from_fn(kep.width(), kep.height(), |x, y| {
        let pixel = kep.get_pixel(x, y);
        let osszeg = ((632 * i32::from(pixel[0])) >> 9)
            + ((1248 * i32::from(pixel[1])) >> 9)
            + ((168 * i32::from(pixel[2])) >> 9);
        let szurke = ((osszeg + 2) >> 2).clamp(0, 255) as u8;
        image::Rgb([szurke; 3])
    })
}

fn autofix_mintapont(kep: &image::RgbImage, x: u32, y: u32) -> [u8; 3] {
    if x < kep.width() && y < kep.height() {
        kep.get_pixel(x, y).0
    } else {
        [0; 3]
    }
}

fn autofix(kep: &image::RgbImage) -> image::RgbImage {
    let pixelek = u64::from(kep.width()) * u64::from(kep.height());
    let mut minimum = [u8::MAX; 3];
    let mut maximum = [u8::MIN; 3];
    if pixelek <= SUGAR_KUSZOB {
        for pixel in kep.pixels() {
            for csatorna in 0..3 {
                minimum[csatorna] = minimum[csatorna].min(pixel[csatorna]);
                maximum[csatorna] = maximum[csatorna].max(pixel[csatorna]);
            }
        }
    } else {
        let arany = (SUGAR_KUSZOB as f64 / pixelek as f64) as f32;
        let lepes = f64::from(arany.sqrt());
        let minta_szelesseg = ((f64::from(kep.width()) * lepes + 0.5) as u32).max(1);
        let minta_magassag = ((f64::from(kep.height()) * lepes + 0.5) as u32).max(1);
        let oszlopok = minta_oszlopok(kep.width(), minta_szelesseg);
        let sorok = minta_sorok(kep.height(), minta_magassag);
        for y in sorok {
            for x in &oszlopok {
                let minta = autofix_mintapont(kep, *x, y);
                for csatorna in 0..3 {
                    minimum[csatorna] = minimum[csatorna].min(minta[csatorna]);
                    maximum[csatorna] = maximum[csatorna].max(minta[csatorna]);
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
    let kezdo = ((0.5_f32 * lepes) * 65_536.0_f32).floor() as u64;
    (0..darab)
        .map(|index| ((kezdo + u64::from(index) * fix_lepes) >> 16) as u32)
        .collect()
}

fn minta_sorok(magassag: u32, darab: u32) -> Vec<u32> {
    let lepes = f64::from((f64::from(magassag) / f64::from(darab)) as f32);
    (0..darab)
        .map(|index| {
            let koordinata = ((f64::from(index) + 0.5) * lepes) as f32;
            ((f64::from(koordinata) * 65_536.0).floor() as u64 >> 16) as u32
        })
        .collect()
}

#[derive(Clone, Copy)]
struct BlurEgyutthatok {
    felso_kitevő: u32,
    sugar_minta: usize,
    szelso_suly: u32,
    oszto: u32,
}

fn nativ_elmosas(kep: &image::RgbImage, sugar: f64) -> image::RgbImage {
    let szelesseg = kep.width() as usize;
    let magassag = kep.height() as usize;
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
        let also_elert = if also_zart { sugar >= also } else { sugar > also };
        if also_elert && sugar < felso {
            return felso;
        }
    }
    sugar
}

fn vagott_sugar(sugar: f32, tengelyhossz: usize) -> f32 {
    let sugar = if sugar > 0.0 { sugar } else { 0.0 };
    sugar.min(253.0).min(tengelyhossz as f32 * 0.5)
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
    if tengelyhossz == 0 {
        return eredmeny;
    }

    let vonalak = if vizszintes { magassag } else { szelesseg };
    let sugar = egyutthatok.sugar_minta as isize;
    let belso_suly = u64::from(1_u32 << egyutthatok.felso_kitevő);
    let szelso_suly = u64::from(egyutthatok.szelso_suly);
    let oszto = u64::from(egyutthatok.oszto);

    for vonal in 0..vonalak {
        let pixel_index = |pozicio: usize| {
            if vizszintes {
                vonal * szelesseg + pozicio
            } else {
                pozicio * szelesseg + vonal
            }
        };
        let vagott_index = |pozicio: isize| pozicio.clamp(0, tengelyhossz as isize - 1) as usize;
        let mut ablakosszeg = [0_u64; 3];
        for eltolás in -sugar..=sugar {
            let minta = pixelek[pixel_index(vagott_index(eltolás))];
            for (osszeg, csatorna) in ablakosszeg.iter_mut().zip(minta) {
                *osszeg += u64::from(csatorna);
            }
        }

        for pozicio in 0..tengelyhossz {
            if pozicio > 0 {
                let pozicio = pozicio as isize;
                let kimenő = pixelek[pixel_index(vagott_index(pozicio - 1 - sugar))];
                let bejövő = pixelek[pixel_index(vagott_index(pozicio + sugar))];
                for ((osszeg, regi), uj) in ablakosszeg.iter_mut().zip(kimenő).zip(bejövő) {
                    *osszeg -= u64::from(regi);
                    *osszeg += u64::from(uj);
                }
            }
            let pozicio = pozicio as isize;
            let bal = pixelek[pixel_index(vagott_index(pozicio - sugar))];
            let jobb = pixelek[pixel_index(vagott_index(pozicio + sugar))];
            let index = pixel_index(pozicio as usize);
            eredmeny[index] = std::array::from_fn(|csatorna| {
                let vegpontok = u64::from(bal[csatorna]) + u64::from(jobb[csatorna]);
                let belso_osszeg = ablakosszeg[csatorna] - vegpontok;
                ((belso_osszeg * belso_suly + vegpontok * szelso_suly) / oszto) as u8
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

fn mestergorbe_tabla(kontraszt: f64) -> [u8; 256] {
    let kozep = 227.0 - kontraszt * 2.0;
    let pontok = [(0.0, 0.0), (127.0, kozep), (255.0, 255.0)];
    let masodik = spline_masodik_derivaltak(&pontok);
    std::array::from_fn(|bemenet| {
        let master = spline_ertek(&pontok, &masodik, bemenet as f64) as f32;
        let ertek = f64::from(master);
        if ertek.is_nan() {
            0
        } else {
            (ertek + 0.5).trunc().clamp(0.0, 255.0) as u8
        }
    })
}

fn spline_masodik_derivaltak(pontok: &[(f64, f64); 3]) -> [f64; 3] {
    let mut masodik = [0.0_f64; 3];
    let mut seged = [0.0_f64; 3];
    for index in 1..2 {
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
    for index in (1..2).rev() {
        masodik[index] = masodik[index] * masodik[index + 1] + seged[index];
    }
    masodik
}

fn spline_ertek(pontok: &[(f64, f64); 3], masodik: &[f64; 3], x: f64) -> f64 {
    let felso = if x < pontok[1].0 { 1 } else { 2 };
    let also = felso - 1;
    let tavolsag = pontok[felso].0 - pontok[also].0;
    let bal = (pontok[felso].0 - x) / tavolsag;
    let jobb = (x - pontok[also].0) / tavolsag;
    bal * pontok[also].1
        + jobb * pontok[felso].1
        + ((bal.powi(3) - bal) * masodik[also]
            + (jobb.powi(3) - jobb) * masodik[felso])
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
        let also = alap.get_pixel(x, y);
        let felso = reteg.get_pixel(x, y);
        let utolso_paratlan = alap.width() % 2 == 1 && x + 1 == alap.width();
        image::Rgb(std::array::from_fn(|csatorna| {
            let also = i32::from(also[csatorna]);
            let felso = i32::from(felso[csatorna]);
            if utolso_paratlan {
                (felso + (((also - felso) * suly) >> 8)) as u8
            } else {
                ((also * (255 - suly) + felso * suly) >> 8) as u8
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

    struct MeresiSor {
        nev: &'static str,
        szelesseg: u32,
        magassag: u32,
        lanc: &'static str,
        konstans_szin: Option<[u8; 3]>,
        indexek: &'static [usize],
        elvart: &'static [[u8; 3]],
    }

    // Előállító parancs a PicasaPy 0740144f gyökeréből, teljes lánccal:
    // PYTHONPATH=src python3 - <<'PY'
    // import numpy as np
    // from picasapy.ini.filters import parse_filters
    // from picasapy.render.chain import apply_filters
    // esetek = [
    //   ("alap",5,3,"PencilSketch=1;",None),
    //   ("also",5,3,"PencilSketch=1,-2,0,0;",None),
    //   ("sugar",5,3,"PencilSketch=1,2.05,100,0;",None),
    //   ("x5",5,3,"PencilSketch=1,2,100.25,0;",None),
    //   ("fade",5,3,"PencilSketch=1,3.5,50.25,25.5;",None),
    //   ("fade50",5,3,"PencilSketch=1,2,100,50;",None),
    //   ("fade150",5,3,"PencilSketch=1,2,100,150;",None),
    //   ("tul",5,3,"PencilSketch=1,2,300,-20;",None),
    //   ("nem_veges",5,3,"PencilSketch=1,nan,inf,-inf;",None),
    //   ("oszlop",1,7,"PencilSketch=1,5.13,50.25,50;",None),
    //   ("allando",3,2,"PencilSketch=1,2,100,35;",(39,127,201)),
    //   ("hatar",40,25,"PencilSketch=1,2,100,0;",None),
    //   ("minta",41,25,"PencilSketch=1,2,100,0;",None),
    //   ("nagy_sugar",601,1,"PencilSketch=1,300,100,0;",None),
    // ]
    // for nev,w,h,lanc,szin in esetek:
    //   y,x=np.indices((h,w),dtype=np.uint32)
    //   kep=np.stack(((x*41+y*23+19)%256,(x*13+y*67+83)%256,
    //                 (x*97+y*31+7)%256),axis=-1).astype(np.uint8)
    //   if szin is not None: kep[:]=szin
    //   out=apply_filters(kep,parse_filters(lanc)).image
    //   print(nev,out.reshape(-1,3).tolist())
    // PY
    const MERESI_TABLA: &[MeresiSor] = &[
        MeresiSor {
            nev: "alap",
            szelesseg: 5,
            magassag: 3,
            lanc: "PencilSketch=1;",
            konstans_szin: None,
            indexek: &[],
            elvart: &[
                [8, 8, 8], [111, 111, 111], [195, 195, 195], [163, 163, 163], [253, 253, 253],
                [161, 161, 161], [253, 253, 253], [253, 253, 253], [253, 253, 253], [255, 255, 255],
                [253, 253, 253], [253, 253, 253], [253, 253, 253], [0, 0, 0], [72, 72, 72],
            ],
        },
        MeresiSor {
            nev: "also_radius_es_kontraszt",
            szelesseg: 5,
            magassag: 3,
            lanc: "PencilSketch=1,-2,0,0;",
            konstans_szin: None,
            indexek: &[],
            elvart: &[
                [232, 232, 232], [255, 255, 255], [255, 255, 255], [255, 255, 255], [255, 255, 255],
                [255, 255, 255], [255, 255, 255], [255, 255, 255], [255, 255, 255], [255, 255, 255],
                [255, 255, 255], [255, 255, 255], [255, 255, 255], [0, 0, 0], [255, 255, 255],
            ],
        },
        MeresiSor {
            nev: "sugar_kerekitesi_hatar",
            szelesseg: 5,
            magassag: 3,
            lanc: "PencilSketch=1,2.05,100,0;",
            konstans_szin: None,
            indexek: &[],
            elvart: &[
                [7, 7, 7], [111, 111, 111], [197, 197, 197], [163, 163, 163], [253, 253, 253],
                [159, 159, 159], [253, 253, 253], [253, 253, 253], [253, 253, 253], [255, 255, 255],
                [253, 253, 253], [253, 253, 253], [253, 253, 253], [0, 0, 0], [71, 71, 71],
            ],
        },
        MeresiSor {
            nev: "fel_kerekitesi_x5",
            szelesseg: 5,
            magassag: 3,
            lanc: "PencilSketch=1,2,100.25,0;",
            konstans_szin: None,
            indexek: &[],
            elvart: &[
                [7, 7, 7], [111, 111, 111], [194, 194, 194], [163, 163, 163], [253, 253, 253],
                [161, 161, 161], [253, 253, 253], [253, 253, 253], [253, 253, 253], [255, 255, 255],
                [253, 253, 253], [253, 253, 253], [253, 253, 253], [0, 0, 0], [72, 72, 72],
            ],
        },
        MeresiSor {
            nev: "parameterek_es_fade",
            szelesseg: 5,
            magassag: 3,
            lanc: "PencilSketch=1,3.5,50.25,25.5;",
            konstans_szin: None,
            indexek: &[],
            elvart: &[
                [75, 91, 71], [150, 159, 161], [194, 196, 220], [195, 190, 169], [201, 166, 169],
                [164, 192, 163], [208, 229, 222], [219, 232, 247], [230, 236, 206], [218, 215, 192],
                [204, 243, 205], [214, 246, 230], [225, 250, 189], [48, 0, 26], [210, 50, 189],
            ],
        },
        MeresiSor {
            nev: "fade_fele_es_paratlan_szel",
            szelesseg: 5,
            magassag: 3,
            lanc: "PencilSketch=1,2,100,50;",
            konstans_szin: None,
            indexek: &[],
            elvart: &[
                [13, 45, 7], [85, 103, 107], [147, 151, 197], [151, 141, 101], [218, 194, 196],
                [100, 154, 98], [167, 207, 193], [187, 213, 241], [208, 220, 162], [230, 228, 212],
                [158, 234, 160], [178, 240, 208], [199, 247, 129], [94, 0, 52], [149, 42, 135],
            ],
        },
        MeresiSor {
            nev: "fade_felsokorlat",
            szelesseg: 5,
            magassag: 3,
            lanc: "PencilSketch=1,2,100,150;",
            konstans_szin: None,
            indexek: &[],
            elvart: &[
                [19, 83, 7], [60, 96, 104], [101, 109, 201], [142, 122, 42], [183, 135, 139],
                [42, 150, 38], [83, 163, 135], [124, 176, 232], [165, 189, 73], [206, 202, 170],
                [65, 217, 69], [106, 230, 166], [147, 243, 7], [188, 0, 104], [229, 13, 201],
            ],
        },
        MeresiSor {
            nev: "kontraszt_tartomanyon_kivul",
            szelesseg: 5,
            magassag: 3,
            lanc: "PencilSketch=1,2,300,-20;",
            konstans_szin: None,
            indexek: &[],
            elvart: &[
                [0, 0, 0], [0, 0, 0], [65, 65, 65], [0, 0, 0], [248, 248, 248],
                [0, 0, 0], [248, 248, 248], [248, 248, 248], [248, 248, 248], [255, 255, 255],
                [248, 248, 248], [248, 248, 248], [248, 248, 248], [0, 0, 0], [0, 0, 0],
            ],
        },
        MeresiSor {
            nev: "nem_veges_parameterek_alaperteke",
            szelesseg: 5,
            magassag: 3,
            lanc: "PencilSketch=1,nan,inf,-inf;",
            konstans_szin: None,
            indexek: &[],
            elvart: &[
                [8, 8, 8], [111, 111, 111], [195, 195, 195], [163, 163, 163], [253, 253, 253],
                [161, 161, 161], [253, 253, 253], [253, 253, 253], [253, 253, 253], [255, 255, 255],
                [253, 253, 253], [253, 253, 253], [253, 253, 253], [0, 0, 0], [72, 72, 72],
            ],
        },
        MeresiSor {
            nev: "egypixeles_oszlop_paros_magassaggal",
            szelesseg: 1,
            magassag: 7,
            lanc: "PencilSketch=1,5.13,50.25,50;",
            konstans_szin: None,
            indexek: &[],
            elvart: &[
                [72, 104, 66], [148, 202, 146], [160, 235, 162], [43, 13, 49], [147, 139, 157],
                [194, 208, 208], [206, 242, 224],
            ],
        },
        MeresiSor {
            nev: "allando_szinu_kep",
            szelesseg: 3,
            magassag: 2,
            lanc: "PencilSketch=1,2,100,35;",
            konstans_szin: Some([39, 127, 201]),
            indexek: &[],
            elvart: &[
                [178, 209, 235], [178, 209, 235], [115, 172, 220],
                [178, 209, 235], [178, 209, 235], [115, 172, 220],
            ],
        },
        MeresiSor {
            nev: "autofix_hatar_1000",
            szelesseg: 40,
            magassag: 25,
            lanc: "PencilSketch=1,2,100,0;",
            konstans_szin: None,
            indexek: &[0, 1, 500, 999, 960, 39],
            elvart: &[
                [90, 90, 90], [163, 163, 163], [210, 210, 210], [253, 253, 253],
                [253, 253, 253], [210, 210, 210],
            ],
        },
        MeresiSor {
            nev: "autofix_minta_1025",
            szelesseg: 41,
            magassag: 25,
            lanc: "PencilSketch=1,2,100,0;",
            konstans_szin: None,
            indexek: &[0, 1, 512, 1024, 62, 40, 984],
            elvart: &[
                [90, 90, 90], [163, 163, 163], [210, 210, 210], [253, 253, 253],
                [253, 253, 253], [190, 190, 190], [253, 253, 253],
            ],
        },
        MeresiSor {
            nev: "nagy_sugar_es_1x601",
            szelesseg: 601,
            magassag: 1,
            lanc: "PencilSketch=1,300,100,0;",
            konstans_szin: None,
            indexek: &[0, 1, 50, 150, 300, 450, 599, 600],
            elvart: &[
                [77, 77, 77], [184, 184, 184], [253, 253, 253], [253, 253, 253],
                [207, 207, 207], [8, 8, 8], [253, 253, 253], [253, 253, 253],
            ],
        },
    ];

    fn forraskep(szelesseg: u32, magassag: u32, konstans: Option<[u8; 3]>) -> RgbImage {
        if let Some(szin) = konstans {
            return RgbImage::from_pixel(szelesseg, magassag, Rgb(szin));
        }
        RgbImage::from_fn(szelesseg, magassag, |x, y| {
            let x = x as u64;
            let y = y as u64;
            Rgb([
                ((x * 41 + y * 23 + 19) % 256) as u8,
                ((x * 13 + y * 67 + 83) % 256) as u8,
                ((x * 97 + y * 31 + 7) % 256) as u8,
            ])
        })
    }

    #[test]
    fn picasapy_teljes_lanc_meresi_tabla_bitre_egyezik() -> Result<(), crate::Hiba> {
        for sor in MERESI_TABLA {
            let kep = forraskep(sor.szelesseg, sor.magassag, sor.konstans_szin);
            let eredmeny = crate::alkalmaz(sor.lanc, &kep)?;
            assert_eq!(eredmeny.dimensions(), kep.dimensions(), "{}", sor.nev);
            let indexek: Vec<usize> = if sor.indexek.is_empty() {
                (0..kep.pixels().len()).collect()
            } else {
                sor.indexek.to_vec()
            };
            assert_eq!(sor.elvart.len(), indexek.len(), "{}: táblaméret", sor.nev);
            for (index, vart) in indexek.iter().zip(sor.elvart) {
                let x = (*index as u32) % sor.szelesseg;
                let y = (*index as u32) / sor.szelesseg;
                assert_eq!(eredmeny.get_pixel(x, y), &Rgb(*vart), "{}: ({x}, {y})", sor.nev);
            }
        }
        Ok(())
    }

    #[test]
    fn overlay_128_a_picasapy_felso_agat_hasznalja() {
        assert_eq!(super::overlay(128, 255), 254);
    }

    #[test]
    fn hianyzo_ures_nem_szam_es_nem_veges_parameterek_kezelese() -> Result<(), crate::Hiba> {
        let kep = forraskep(5, 3, None);
        let alap = super::alkalmaz(&kep, &[])?;
        let teljes_alap = super::alkalmaz(&kep, &["2".into(), "100".into(), "0".into()])?;
        assert_eq!(alap, teljes_alap);
        assert_eq!(alap.get_pixel(0, 0), &Rgb([8, 8, 8]));

        for (index, hibas) in ["", "nem-szam"].into_iter().enumerate() {
            let mut parameterek = vec!["2".into(), "100".into(), "0".into()];
            parameterek[index] = hibas.into();
            assert!(matches!(
                super::alkalmaz(&kep, &parameterek),
                Err(crate::Hiba::HibasParameter { effekt, .. }) if effekt == "pencilsketch"
            ));
        }

        let nem_veges = super::alkalmaz(&kep, &["nan".into(), "inf".into(), "-inf".into()])?;
        assert_eq!(nem_veges, alap);
        let also_vagas = super::alkalmaz(&kep, &["-2".into(), "0".into(), "0".into()])?;
        let also_hatar = super::alkalmaz(&kep, &["1.3".into(), "0".into(), "0".into()])?;
        assert_eq!(also_vagas, also_hatar);
        assert_eq!(also_vagas.get_pixel(0, 0), &Rgb([232, 232, 232]));
        Ok(())
    }
}
