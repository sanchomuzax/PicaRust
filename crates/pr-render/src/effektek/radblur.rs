// A PicasaPy teljes láncában mért Lágy fókusz effekt.

pub const NEV: &str = "radblur";
pub const LANC_NEV: &str = "radblur";

const SUGARAS_TABLA_MERET: usize = 1024;
const ELMOSAS_SZELESSEG_ARANY: f64 = 0.01;
const ELMOSAS_EPSZILON: f64 = 0.001;
const ELMOSAS_ALAP: f64 = 0.1;
const FIXPONT_ELTOLAS: i32 = 7;
const EGYUTTHATO_OSZTO: i32 = 65_536;
const EGYUTTHATO_SKALA: f64 = 32_767.0;
const I64_FELSO_HATAR: f64 = 9_223_372_036_854_775_808.0;

#[derive(Clone, Copy)]
struct Beallitas {
    x: f64,
    y: f64,
    meret: f64,
    mennyiseg: f64,
}

pub fn alkalmaz(
    kep: &image::RgbImage,
    parameterek: &[String],
) -> Result<image::RgbImage, crate::Hiba> {
    if kep.width() == 0 || kep.height() == 0 {
        return Ok(kep.clone());
    }

    let beallitas = beallitas(parameterek)?;
    let elmosott = elmosas(kep, beallitas.mennyiseg);
    sugaras_keveres(kep, &elmosott, beallitas, parameterek)
}

fn beallitas(parameterek: &[String]) -> Result<Beallitas, crate::Hiba> {
    let x = szam_param(parameterek, 0, 0.5, NEV, "érvénytelen koordináta")?;
    let y = szam_param(parameterek, 1, 0.5, NEV, "érvénytelen koordináta")?;
    if !x.is_finite() {
        return Err(hibas_parameter(
            NEV,
            parameterek.first(),
            "érvénytelen koordináta",
        ));
    }
    if !y.is_finite() {
        return Err(hibas_parameter(
            NEV,
            parameterek.get(1),
            "érvénytelen koordináta",
        ));
    }
    Ok(Beallitas {
        x,
        y,
        meret: csuszka_vagasa(szam_param(
            parameterek,
            2,
            0.0,
            NEV,
            "érvénytelen koordináta",
        )?),
        mennyiseg: csuszka_vagasa(szam_param(
            parameterek,
            3,
            0.0,
            NEV,
            "érvénytelen koordináta",
        )?),
    })
}

pub(super) fn szam_param(
    parameterek: &[String],
    index: usize,
    alap: f64,
    effekt: &str,
    hianyzo_uzenet: &str,
) -> Result<f64, crate::Hiba> {
    let Some(nyers) = parameterek.get(index) else {
        return Ok(alap);
    };
    nyers
        .trim()
        .parse::<f64>()
        .map_err(|_| hibas_parameter(effekt, Some(nyers), hianyzo_uzenet))
}

pub(super) fn ellenoriz_fokuszpont(
    x: f64,
    y: f64,
    parameterek: &[String],
    effekt: &str,
) -> Result<(), crate::Hiba> {
    if !x.is_finite() || !(0.0..=1.0).contains(&x) {
        return Err(hibas_parameter(effekt, parameterek.first(), "érvénytelen paraméter"));
    }
    if !y.is_finite() || !(0.0..=1.0).contains(&y) {
        return Err(hibas_parameter(effekt, parameterek.get(1), "érvénytelen paraméter"));
    }
    Ok(())
}

fn csuszka_vagasa(ertek: f64) -> f64 {
    ertek.clamp(-1.0, 1.0)
}

pub(super) fn hibas_parameter(
    effekt: &str,
    nyers: Option<&String>,
    hianyzo_uzenet: &str,
) -> crate::Hiba {
    crate::Hiba::HibasParameter {
        effekt: effekt.to_owned(),
        ok: nyers
            .map(|ertek| ertek.trim().to_owned())
            .unwrap_or_else(|| hianyzo_uzenet.to_owned()),
    }
}

fn kozepkoordinata(
    meret: u32,
    arany: f64,
    nyers: Option<&String>,
) -> Result<i64, crate::Hiba> {
    let koordinata = (f64::from(meret) * arany).round_ties_even();
    if !koordinata.is_finite()
        || koordinata < i64::MIN as f64
        || koordinata >= I64_FELSO_HATAR
    {
        return Err(hibas_parameter(
            NEV,
            nyers,
            "érvénytelen koordináta",
        ));
    }
    Ok(koordinata as i64)
}

fn elmosas(kep: &image::RgbImage, mennyiseg: f64) -> image::RgbImage {
    let (szelesseg, magassag) = kep.dimensions();
    let sugar = f64::from(szelesseg) * ELMOSAS_SZELESSEG_ARANY * (mennyiseg + 1.0)
        + ELMOSAS_EPSZILON;
    let mut pixelek: Vec<[u8; 3]> = kep.pixels().map(|pixel| pixel.0).collect();
    if sugar > 0.0 {
        let egyutthato = elmoso_egyutthato(sugar);
        elmos_tengely(&mut pixelek, szelesseg, magassag, true, egyutthato);
        elmos_tengely(&mut pixelek, szelesseg, magassag, false, egyutthato);
    }

    let mut eredmeny = image::RgbImage::new(szelesseg, magassag);
    for (cel, pixel) in eredmeny.pixels_mut().zip(pixelek) {
        *cel = image::Rgb(pixel);
    }
    eredmeny
}

fn elmoso_egyutthato(sugar: f64) -> i32 {
    ((1.0 - ELMOSAS_ALAP.powf(1.0 / sugar)) * EGYUTTHATO_SKALA).trunc() as i32
}

fn elmos_tengely(
    pixelek: &mut [[u8; 3]],
    szelesseg: u32,
    magassag: u32,
    vizszintes: bool,
    egyutthato: i32,
) {
    let hossz = (if vizszintes { szelesseg } else { magassag }) as usize;
    let sorok = (if vizszintes { magassag } else { szelesseg }) as usize;
    for sor in 0..sorok {
        let elso = pozicio(sor, 0, szelesseg as usize, vizszintes);
        let mut allapot = pixelek[elso].map(|ertek| i32::from(ertek) << FIXPONT_ELTOLAS);
        for lepes in 0..hossz {
            let index = pozicio(sor, lepes, szelesseg as usize, vizszintes);
            for (csatorna, allapot) in allapot.iter_mut().enumerate() {
                let bemenet = i32::from(pixelek[index][csatorna]) << FIXPONT_ELTOLAS;
                *allapot += ((bemenet - *allapot) * egyutthato).div_euclid(EGYUTTHATO_OSZTO);
                pixelek[index][csatorna] = (*allapot >> FIXPONT_ELTOLAS) as u8;
            }
        }

        let utolso = pozicio(sor, hossz - 1, szelesseg as usize, vizszintes);
        allapot = pixelek[utolso].map(|ertek| i32::from(ertek) << FIXPONT_ELTOLAS);
        for lepes in (0..hossz).rev() {
            let index = pozicio(sor, lepes, szelesseg as usize, vizszintes);
            for (csatorna, allapot) in allapot.iter_mut().enumerate() {
                let bemenet = i32::from(pixelek[index][csatorna]) << FIXPONT_ELTOLAS;
                *allapot += ((bemenet - *allapot) * egyutthato).div_euclid(EGYUTTHATO_OSZTO);
                pixelek[index][csatorna] = (*allapot >> FIXPONT_ELTOLAS) as u8;
            }
        }
    }
}

fn pozicio(sor: usize, lepes: usize, szelesseg: usize, vizszintes: bool) -> usize {
    if vizszintes {
        sor * szelesseg + lepes
    } else {
        lepes * szelesseg + sor
    }
}

fn sugaras_keveres(
    eredeti: &image::RgbImage,
    elmosott: &image::RgbImage,
    beallitas: Beallitas,
    parameterek: &[String],
) -> Result<image::RgbImage, crate::Hiba> {
    let (szelesseg, magassag) = eredeti.dimensions();
    let kozep_x = kozepkoordinata(szelesseg, beallitas.x, parameterek.first())?;
    let kozep_y = kozepkoordinata(magassag, beallitas.y, parameterek.get(1))?;
    let (tabla, eltolás) = sugartabla(szelesseg, magassag, beallitas.meret);
    let mut kimenet = image::RgbImage::new(szelesseg, magassag);

    for y in 0..magassag {
        for x in 0..szelesseg {
            let dx = i64::from(x).wrapping_sub(kozep_x);
            let dy = i64::from(y).wrapping_sub(kozep_y);
            let tavolsagnegyzet = dx
                .wrapping_mul(dx)
                .wrapping_add(dy.wrapping_mul(dy));
            let index = tavolsagnegyzet >> eltolás;
            let alap = elmosott.get_pixel(x, y);
            let cel = kimenet.get_pixel_mut(x, y);
            if index >= SUGARAS_TABLA_MERET as i64 {
                *cel = *alap;
                continue;
            }

            let kozep = eredeti.get_pixel(x, y);
            let suly = tabla[index.clamp(0, SUGARAS_TABLA_MERET as i64 - 1) as usize];
            for csatorna in 0..3 {
                let delta = i64::from(kozep[csatorna]) - i64::from(alap[csatorna]);
                let keveres = delta.wrapping_mul(suly).div_euclid(256);
                let ertek = i64::from(alap[csatorna])
                    .wrapping_add(keveres)
                    .clamp(0, 255) as u8;
                cel[csatorna] = ertek;
            }
        }
    }
    Ok(kimenet)
}

fn sugartabla(szelesseg: u32, magassag: u32, meret: f64) -> (Vec<i64>, u32) {
    if meret.is_nan() {
        // A NaN size sor az aarch64-en futtatott PicasaPy-mérésből származik;
        // x86-on a NumPy eltérő viselkedése miatt is ezt a mért sort tartjuk.
        return (vec![0; SUGARAS_TABLA_MERET], 0);
    }
    let sugar = f64::from(szelesseg.min(magassag)) / 2.0 * (meret + 1.0);
    let mut sugar_negyzet = sugar * sugar;
    let mut eltolás = 0;
    while sugar_negyzet > SUGARAS_TABLA_MERET as f64 {
        sugar_negyzet *= 0.5;
        eltolás += 1;
    }

    let oszto = sugar_negyzet.max(1e-9);
    let span = 1.0_f64.max(1e-9);
    let tabla = (0..SUGARAS_TABLA_MERET)
        .map(|lepes| {
            let normalizalt = ((lepes as f64 / SUGARAS_TABLA_MERET as f64)
                * (SUGARAS_TABLA_MERET as f64 / oszto))
                .sqrt();
            let szel = (0.5 + (normalizalt - 0.5) / span).clamp(0.0, 1.0);
            let belso = 1.0 - szel;
            ((3.0 - 2.0 * belso) * belso * belso * 255.0).trunc() as i64
        })
        .collect();
    (tabla, eltolás)
}

#[cfg(test)]
mod tesztek {
    use image::{Rgb, RgbImage};

    // PicasaPy 0740144f teljes parse_filters + apply_filters táblája.
    // Előállítás:
    // ```sh
    // mkdir -p .tmp/picasapy-0740144f
    // git -C "$PICASAPY_REPO" archive 0740144f550d87ebb29e5e62cfdb70683f141ad2 | tar -x -C .tmp/picasapy-0740144f
    // PYTHONPATH=.tmp/picasapy-0740144f/src PYTHONDONTWRITEBYTECODE=1 python3 - <<'PY' > .tmp/radblur.txt
    // import logging, warnings
    // import numpy as np
    // from picasapy.ini.filters import parse_filters
    // from picasapy.render.chain import apply_filters
    // logging.disable(logging.CRITICAL); warnings.filterwarnings("ignore")
    // cases = [("default_odd_5x3",5,3,"radblur=1;"), ("round_tie_even_8x5",8,5,"radblur=1,0.3125,0.5,0.5,0.5;"),
    // ("one_by_n_1x7",1,7,"radblur=1,0.5,0.5,0.5,0.5;"), ("center_outside_7x5",7,5,"radblur=1,-0.25,1.25,0.5,0.5;"),
    // ("clamp_high_5x3",5,3,"radblur=1,0.5,0.5,2,2;"), ("clamp_low_5x3",5,3,"radblur=1,0.5,0.5,-2,-2;"),
    // ("empty_x_5x3",5,3,"radblur=1,,0.5,0.5,0.5;"), ("nonnumeric_amount_5x3",5,3,"radblur=1,0.5,0.5,0.5,nope;"),
    // ("amount_nan_5x3",5,3,"radblur=1,0.5,0.5,0.5,nan;"), ("size_nan_5x3",5,3,"radblur=1,0.5,0.5,nan,0.5;"),
    // ("x_nan_5x3",5,3,"radblur=1,nan,0.5,0.5,0.5;"), ("y_inf_5x3",5,3,"radblur=1,0.5,inf,0.5,0.5;"),
    // ("size_inf_5x3",5,3,"radblur=1,0.5,0.5,inf,0.5;"), ("amount_inf_5x3",5,3,"radblur=1,0.5,0.5,0.5,inf;"),
    // ("large_boundary_1100x300",1100,300,"radblur=1,0.5,0.5,1,0.5;"),
    // ("x_7e8_5x3",5,3,"radblur=1,700000000,0.5,0,0;"), ("x_1e13_5x3",5,3,"radblur=1,1e13,0.5,0,0;"),
    // ("x_1e300_5x3",5,3,"radblur=1,1e300,0.5,0,0;"), ("x_neg_1e13_5x3",5,3,"radblur=1,-1e13,0.5,0,0;"),
    // ("x_neg_1e300_5x3",5,3,"radblur=1,-1e300,0.5,0,0;"), ("y_7e8_5x3",5,3,"radblur=1,0.5,700000000,0,0;"),
    // ("y_neg_7e8_5x3",5,3,"radblur=1,0.5,-700000000,0,0;"), ("y_1e13_5x3",5,3,"radblur=1,0.5,1e13,0,0;"),
    // ("y_1e300_5x3",5,3,"radblur=1,0.5,1e300,0,0;"), ("x_pos_2pow63_1x3",1,3,"radblur=1,9223372036854775808,0.5,0,0;"),
    // ("x_neg_2pow63_1x3",1,3,"radblur=1,-9223372036854775808,0.5,0,0;"), ("xy_neg_1p8e18_5x3",5,3,"radblur=1,-1.8e18,-1.8e18,0,0;"),
    // ("default_x_6x3",6,3,"radblur=1;"), ("trim_space_5x3",5,3,"radblur=1, 0.5 ,0.5,0,0;"),
    // ("size_exact_1024_64x64",64,64,"radblur=1,0.5,0.5,0,0;")]
    // def kep(w,h):
    //     y,x=np.indices((h,w),dtype=np.uint32)
    //     return np.stack(((43*x+17*y+19)%256,(11*x+71*y+83)%256,(29*x+37*y+151)%256),axis=-1).astype(np.uint8)
    // def hashok(a):
    //     f,s=0xcbf29ce484222325,0
    //     for i,b in enumerate(a.reshape(-1)): f=((f^int(b))*0x100000001b3)&0xffffffffffffffff; s=(s+(i+1)*int(b))&0xffffffffffffffff
    //     return f"{f:016x}",f"{s:016x}"
    // for n,w,h,c in cases:
    //     a=kep(w,h); b,skipped=apply_filters(a.copy(),tuple(parse_filters(c)))
    //     if "radblur" in skipped: print(f"{n}|{w}|{h}|{c}|ERROR||"); continue
    //     ps=[(x,y) for y in range(h) for x in range(w)] if w*h<=40 else ([(0,0),(32,0),(31,0),(32,1),(32,32),(63,32),(63,63)] if w==64 else [(0,0),(1099,299),(912,150),(912,156),(913,150),(188,150),(550,150),(550,0)])
    //     p=";".join(f"{x},{y},{bytes(a[y,x]).hex()},{bytes(b[y,x]).hex()}" for x,y in ps)
    //     print(f"{n}|{w}|{h}|{c}|{'|'.join(hashok(b))}|{p}")
    // PY
    // ```
    const PICASAPY_ELVARASOK: &str = r#"
default_odd_5x3|5|3|radblur=1;|e122c0569f2c96ad|0000000000021a41|0,0,135397,3375a9;1,0,3e5eb4,4d78ac;2,0,6969d1,6c7ba3;3,0,9474ee,89798c;4,0,bf7f0b,9d7a66;0,1,249abc,3a91b3;1,1,4fa5d9,5392af;2,1,7ab0f6,7498b0;3,1,a5bb13,908477;4,1,d0c630,a4815e;0,2,35e1e1,41a7ba;1,2,60ecfe,5cb5c3;2,2,8bf71b,8af61b;3,2,b60238,9e5860;4,2,e10d55,ab6c5d
round_tie_even_8x5|8|5|radblur=1,0.3125,0.5,0.5,0.5;|fc63dde3b9bf63dc|00000000000d5cb5|0,0,135397,2f699c;1,0,3e5eb4,486ba7;2,0,6969d1,6a71b3;3,0,9474ee,8a78ab;4,0,bf7f0b,988052;5,0,ea8a28,898957;6,0,159545,60905e;7,0,40a062,599667;0,1,249abc,348aa6;1,1,4fa5d9,519ac5;2,1,7ab0f6,78a8e3;3,1,a5bb13,9ca833;4,1,d0c630,a89c50;5,1,fbd14d,8a9062;6,1,26dc6a,61926f;7,1,51e787,5d977a;0,2,35e1e1,40b0b1;1,2,60ecfe,60dae9;2,2,8bf71b,8af61b;3,2,b60238,ae1541;4,2,e10d55,b04161;5,2,0c1872,656574;6,2,37238f,5c7285;7,2,622eac,5e7791;0,3,462806,4e533e;1,3,713323,6e4638;2,3,9c3e40,974647;3,3,c7495d,b45461;4,3,f2547a,ab6378;5,3,1d5f97,637188;6,3,486ab4,5d789a;7,3,7375d1,637ea7;0,4,576f2b,596f4d;1,4,827a48,757656;2,4,ad8565,957d66;3,4,d89082,a67f78;4,4,039b9f,637f87;5,4,2ea6bc,5f8396;6,4,59b1d9,5d89aa;7,4,84bcf6,658fb8
one_by_n_1x7|1|7|radblur=1,0.5,0.5,0.5,0.5;|47a93b3dc00f3011|0000000000006448|0,0,135397,1d6b99;0,1,249abc,28849c;0,2,35e1e1,36928f;0,3,462806,457a59;0,4,576f2b,566f2b;0,5,68b650,5fac56;0,6,79fd75,68c760
center_outside_7x5|7|5|radblur=1,-0.25,1.25,0.5,0.5;|0e11957db1d78536|000000000009db8a|0,0,135397,356d9d;1,0,3e5eb4,4e73a1;2,0,6969d1,6b789c;3,0,9474ee,857b87;4,0,bf7f0b,94805e;5,0,ea8a28,8c8654;6,0,159545,688c56;0,1,249abc,3e829b;1,1,4fa5d9,57869c;2,1,7ab0f6,72878f;3,1,a5bb13,8a8376;4,1,d0c630,938460;5,1,fbd14d,85895f;6,1,26dc6a,678e65;0,2,35e1e1,49898b;1,2,60ecfe,61898a;2,2,8bf71b,798379;3,2,b60238,8c706d;4,2,e10d55,8a6a69;5,2,0c1872,6f6c70;6,2,37238f,5c6f79;0,3,462806,526b5c;1,3,713323,6a7065;2,3,9c3e40,807067;3,3,c7495d,8e6b6b;4,3,f2547a,836b74;5,3,1d5f97,657081;6,3,486ab4,59748d;0,4,576f2b,596f4d;1,4,827a48,6f745d;2,4,ad8565,827767;3,4,d89082,8a7772;4,4,039b9f,737a80;5,4,2ea6bc,5c8090;6,4,59b1d9,56859d
clamp_high_5x3|5|3|radblur=1,0.5,0.5,2,2;|b1fe693a02f7de6e|000000000002222a|0,0,135397,3274a8;1,0,3e5eb4,4a73ad;2,0,6969d1,6b76ae;3,0,9474ee,8a789b;4,0,bf7f0b,9d7a65;0,1,249abc,3692b4;1,1,4fa5d9,519cc5;2,1,7ab0f6,78a7dd;3,1,a5bb13,9ba141;4,1,d0c630,ab8c56;0,2,35e1e1,3db5c4;1,2,60ecfe,5ed8e9;2,2,8bf71b,8af61b;3,2,b60238,ad2146;4,2,e10d55,b8535a
clamp_low_5x3|5|3|radblur=1,0.5,0.5,-2,-2;|270527d1a0322669|0000000000021866|0,0,135397,3375a9;1,0,3e5eb4,4d78ac;2,0,6969d1,6c7ba3;3,0,9474ee,89798c;4,0,bf7f0b,9d7a66;0,1,249abc,3a91b3;1,1,4fa5d9,5492af;2,1,7ab0f6,739099;3,1,a5bb13,908478;4,1,d0c630,a4815e;0,2,35e1e1,41a7ba;1,2,60ecfe,5ba3af;2,2,8bf71b,8af61b;3,2,b60238,97776f;4,2,e10d55,ab6c5d
empty_x_5x3|5|3|radblur=1,,0.5,0.5,0.5;|ERROR||
nonnumeric_amount_5x3|5|3|radblur=1,0.5,0.5,0.5,nope;|ERROR||
amount_nan_5x3|5|3|radblur=1,0.5,0.5,0.5,nan;|8f690c38639a6b47|0000000000022fd0|0,0,135397,135397;1,0,3e5eb4,3e5eb4;2,0,6969d1,6969d1;3,0,9474ee,9474ee;4,0,bf7f0b,bf7f0b;0,1,249abc,249abc;1,1,4fa5d9,4fa5d9;2,1,7ab0f6,7ab0f6;3,1,a5bb13,a5bb13;4,1,d0c630,d0c630;0,2,35e1e1,35e1e1;1,2,60ecfe,60ecfe;2,2,8bf71b,8bf71b;3,2,b60238,b60238;4,2,e10d55,e10d55
size_nan_5x3|5|3|radblur=1,0.5,0.5,nan,0.5;|0bd78de0e5b875b1|0000000000021933|0,0,135397,3375a9;1,0,3e5eb4,4d78ac;2,0,6969d1,6c7ba3;3,0,9474ee,89798c;4,0,bf7f0b,9d7a66;0,1,249abc,3a91b3;1,1,4fa5d9,5492af;2,1,7ab0f6,739099;3,1,a5bb13,908478;4,1,d0c630,a4815e;0,2,35e1e1,41a7ba;1,2,60ecfe,5ba3af;2,2,8bf71b,7a978c;3,2,b60238,97776f;4,2,e10d55,ab6c5d
x_nan_5x3|5|3|radblur=1,nan,0.5,0.5,0.5;|ERROR||
y_inf_5x3|5|3|radblur=1,0.5,inf,0.5,0.5;|ERROR||
size_inf_5x3|5|3|radblur=1,0.5,0.5,inf,0.5;|b1fe693a02f7de6e|000000000002222a|0,0,135397,3274a8;1,0,3e5eb4,4a73ad;2,0,6969d1,6b76ae;3,0,9474ee,8a789b;4,0,bf7f0b,9d7a65;0,1,249abc,3692b4;1,1,4fa5d9,519cc5;2,1,7ab0f6,78a7dd;3,1,a5bb13,9ba141;4,1,d0c630,ab8c56;0,2,35e1e1,3db5c4;1,2,60ecfe,5ed8e9;2,2,8bf71b,8af61b;3,2,b60238,ad2146;4,2,e10d55,b8535a
amount_inf_5x3|5|3|radblur=1,0.5,0.5,0.5,inf;|9a1303ce93f59ce8|0000000000021dd4|0,0,135397,3375a9;1,0,3e5eb4,4d78ac;2,0,6969d1,6b7aa4;3,0,9474ee,89798c;4,0,bf7f0b,9d7a66;0,1,249abc,3a91b3;1,1,4fa5d9,5297bb;2,1,7ab0f6,77a2ce;3,1,a5bb13,969458;4,1,d0c630,a4815e;0,2,35e1e1,40a8bb;1,2,60ecfe,5dcddc;2,2,8bf71b,8af61b;3,2,b60238,a8334f;4,2,e10d55,ac695c
large_boundary_1100x300|1100|300|radblur=1,0.5,0.5,1,0.5;|ac7a27af6802089e|000037ef4315e945|0,0,135397,5e7684;1099,299,87794d,7e7e7e;912,150,391d95,7d7d7d;912,156,9fc773,7d7d7d;913,150,6428b2,7d7d7d;188,150,9d0191,7d7d7d;550,150,6b8f93,6b8e92;550,0,75f5e5,7bb8b0
x_7e8_5x3|5|3|radblur=1,700000000,0.5,0,0;|9eca3cb757462dd1|0000000000022d4b|0,0,135397,135397;1,0,3e5eb4,3e5eb3;2,0,6969d1,6969d0;3,0,9474ee,9374ed;4,0,bf7f0b,be7e0b;0,1,249abc,2499bb;1,1,4fa5d9,4fa4d8;2,1,7ab0f6,79aff5;3,1,a5bb13,a4ba13;4,1,d0c630,cfc530;0,2,35e1e1,35e0e0;1,2,60ecfe,5febfd;2,2,8bf71b,8af61b;3,2,b60238,b50238;4,2,e10d55,e00d55
x_1e13_5x3|5|3|radblur=1,1e13,0.5,0,0;|9eca3cb757462dd1|0000000000022d4b|0,0,135397,135397;1,0,3e5eb4,3e5eb3;2,0,6969d1,6969d0;3,0,9474ee,9374ed;4,0,bf7f0b,be7e0b;0,1,249abc,2499bb;1,1,4fa5d9,4fa4d8;2,1,7ab0f6,79aff5;3,1,a5bb13,a4ba13;4,1,d0c630,cfc530;0,2,35e1e1,35e0e0;1,2,60ecfe,5febfd;2,2,8bf71b,8af61b;3,2,b60238,b50238;4,2,e10d55,e00d55
x_1e300_5x3|5|3|radblur=1,1e300,0.5,0,0;|ERROR||
x_neg_1e13_5x3|5|3|radblur=1,-1e13,0.5,0,0;|9eca3cb757462dd1|0000000000022d4b|0,0,135397,135397;1,0,3e5eb4,3e5eb3;2,0,6969d1,6969d0;3,0,9474ee,9374ed;4,0,bf7f0b,be7e0b;0,1,249abc,2499bb;1,1,4fa5d9,4fa4d8;2,1,7ab0f6,79aff5;3,1,a5bb13,a4ba13;4,1,d0c630,cfc530;0,2,35e1e1,35e0e0;1,2,60ecfe,5febfd;2,2,8bf71b,8af61b;3,2,b60238,b50238;4,2,e10d55,e00d55
x_neg_1e300_5x3|5|3|radblur=1,-1e300,0.5,0,0;|ERROR||
y_7e8_5x3|5|3|radblur=1,0.5,700000000,0,0;|0bd78de0e5b875b1|0000000000021933|0,0,135397,3375a9;1,0,3e5eb4,4d78ac;2,0,6969d1,6c7ba3;3,0,9474ee,89798c;4,0,bf7f0b,9d7a66;0,1,249abc,3a91b3;1,1,4fa5d9,5492af;2,1,7ab0f6,739099;3,1,a5bb13,908478;4,1,d0c630,a4815e;0,2,35e1e1,41a7ba;1,2,60ecfe,5ba3af;2,2,8bf71b,7a978c;3,2,b60238,97776f;4,2,e10d55,ab6c5d
y_neg_7e8_5x3|5|3|radblur=1,0.5,-700000000,0,0;|0bd78de0e5b875b1|0000000000021933|0,0,135397,3375a9;1,0,3e5eb4,4d78ac;2,0,6969d1,6c7ba3;3,0,9474ee,89798c;4,0,bf7f0b,9d7a66;0,1,249abc,3a91b3;1,1,4fa5d9,5492af;2,1,7ab0f6,739099;3,1,a5bb13,908478;4,1,d0c630,a4815e;0,2,35e1e1,41a7ba;1,2,60ecfe,5ba3af;2,2,8bf71b,7a978c;3,2,b60238,97776f;4,2,e10d55,ab6c5d
y_1e13_5x3|5|3|radblur=1,0.5,1e13,0,0;|9eca3cb757462dd1|0000000000022d4b|0,0,135397,135397;1,0,3e5eb4,3e5eb3;2,0,6969d1,6969d0;3,0,9474ee,9374ed;4,0,bf7f0b,be7e0b;0,1,249abc,2499bb;1,1,4fa5d9,4fa4d8;2,1,7ab0f6,79aff5;3,1,a5bb13,a4ba13;4,1,d0c630,cfc530;0,2,35e1e1,35e0e0;1,2,60ecfe,5febfd;2,2,8bf71b,8af61b;3,2,b60238,b50238;4,2,e10d55,e00d55
y_1e300_5x3|5|3|radblur=1,0.5,1e300,0,0;|ERROR||
x_pos_2pow63_1x3|1|3|radblur=1,9223372036854775808,0.5,0,0;|ERROR||
x_neg_2pow63_1x3|1|3|radblur=1,-9223372036854775808,0.5,0,0;|6ae1b56befed9c03|0000000000001adb|0,0,135397,1a71a7;0,1,249abc,2190b7;0,2,35e1e1,34e0e0
xy_neg_1p8e18_5x3|5|3|radblur=1,-1.8e18,-1.8e18,0,0;|26692a30dae5b014|00000000000217ce|0,0,135397,135397;1,0,3e5eb4,4d78ac;2,0,6969d1,6c7ba3;3,0,9474ee,89798c;4,0,bf7f0b,9d7a66;0,1,249abc,3a91b3;1,1,4fa5d9,5492af;2,1,7ab0f6,739099;3,1,a5bb13,908478;4,1,d0c630,a4815e;0,2,35e1e1,35e0e0;1,2,60ecfe,5febfd;2,2,8bf71b,8af61b;3,2,b60238,b50238;4,2,e10d55,e00d55
default_x_6x3|6|3|radblur=1;|138084a4cc6271e7|000000000002d20b|0,0,135397,3475a8;1,0,3e5eb4,4f79aa;2,0,6969d1,6f7ca0;3,0,9474ee,8f7a86;4,0,bf7f0b,a97d59;5,0,ea8a28,b7814f;0,1,249abc,3b91b2;1,1,4fa5d9,5593ae;2,1,7ab0f6,749097;3,1,a5bb13,96925b;4,1,d0c630,a88257;5,1,fbd14d,ae8453;0,2,35e1e1,41a7b9;1,2,60ecfe,5aa3af;2,2,8bf71b,7caf6e;3,2,b60238,b50238;4,2,e10d55,b05158;5,2,0c1872,956759
trim_space_5x3|5|3|radblur=1, 0.5 ,0.5,0,0;|e122c0569f2c96ad|0000000000021a41|0,0,135397,3375a9;1,0,3e5eb4,4d78ac;2,0,6969d1,6c7ba3;3,0,9474ee,89798c;4,0,bf7f0b,9d7a66;0,1,249abc,3a91b3;1,1,4fa5d9,5392af;2,1,7ab0f6,7498b0;3,1,a5bb13,908477;4,1,d0c630,a4815e;0,2,35e1e1,41a7ba;1,2,60ecfe,5cb5c3;2,2,8bf71b,8af61b;3,2,b60238,9e5860;4,2,e10d55,ab6c5d
size_exact_1024_64x64|64|64|radblur=1,0.5,0.5,0,0;|150a94fedbe57d49|00000002352e19d2|0,0,135397,376f9d;32,0,73b337,7ea168;31,0,48a81a,6e9e6d;32,1,84fa5c,80926f;32,32,9393d7,9292d6;63,32,c8e85a,9c8d6c;63,63,d781d5,9f749a
"#;

    fn kep(szelesseg: u32, magassag: u32) -> RgbImage {
        RgbImage::from_fn(szelesseg, magassag, |x, y| {
            Rgb([
                ((43 * x + 17 * y + 19) % 256) as u8,
                ((11 * x + 71 * y + 83) % 256) as u8,
                ((29 * x + 37 * y + 151) % 256) as u8,
            ])
        })
    }

    fn ellenorzo(kep: &RgbImage) -> (u64, u64) {
        let mut fnv = 0xcbf29ce484222325_u64;
        let mut sulyozott = 0_u64;
        for (index, byte) in kep.as_raw().iter().enumerate() {
            fnv = (fnv ^ u64::from(*byte)).wrapping_mul(0x100000001b3);
            sulyozott = sulyozott.wrapping_add((index as u64 + 1) * u64::from(*byte));
        }
        (fnv, sulyozott)
    }

    fn pixel_hex(pixel: &Rgb<u8>) -> String {
        format!("{:02x}{:02x}{:02x}", pixel[0], pixel[1], pixel[2])
    }

    #[test]
    fn picasapy_teljes_lanc_meresi_tabla_egyezik() {
        for sor in PICASAPY_ELVARASOK.trim().lines() {
            let mut mezok = sor.split('|');
            let nev = mezok.next().unwrap_or_default();
            let szelesseg = mezok.next().unwrap_or_default().parse::<u32>().unwrap_or_default();
            let magassag = mezok.next().unwrap_or_default().parse::<u32>().unwrap_or_default();
            let lanc = mezok.next().unwrap_or_default();
            let vart_fnv = mezok.next().unwrap_or_default();
            let vart_sulyozott = mezok.next().unwrap_or_default();
            let mintak = mezok.next().unwrap_or_default();
            let bemenet = kep(szelesseg, magassag);
            if vart_fnv == "ERROR" {
                assert!(
                    crate::alkalmaz_szigoruan(lanc, &bemenet).is_err(),
                    "{nev}: a PicasaPy kihagyta a hibás lépést"
                );
                continue;
            }
            let eredmeny = crate::alkalmaz(lanc, &bemenet);
            assert!(eredmeny.is_ok(), "{nev}: a lánc hibát adott");
            let Some(eredmeny) = eredmeny.ok() else {
                continue;
            };
            let (fnv, sulyozott) = ellenorzo(&eredmeny);
            assert_eq!(format!("{fnv:016x}"), vart_fnv, "{nev}: FNV-1a");
            assert_eq!(format!("{sulyozott:016x}"), vart_sulyozott, "{nev}: súlyozott összeg");

            for minta in mintak.split(';') {
                let mut mezo = minta.split(',');
                let x = mezo.next().unwrap_or_default().parse::<u32>().unwrap_or_default();
                let y = mezo.next().unwrap_or_default().parse::<u32>().unwrap_or_default();
                let bemeneti_hex = mezo.next().unwrap_or_default();
                let kimeneti_hex = mezo.next().unwrap_or_default();
                assert_eq!(pixel_hex(bemenet.get_pixel(x, y)), bemeneti_hex, "{nev}: bemenet ({x},{y})");
                assert_eq!(pixel_hex(eredmeny.get_pixel(x, y)), kimeneti_hex, "{nev}: kimenet ({x},{y})");
            }
        }
    }

    #[test]
    fn reszleges_parameterszamnal_a_picarust_lanc_elvagja_a_folytatast() {
        let bemenet = kep(5, 3);
        for lanc in [
            "radblur=1,0.5;Invert=1;",
            "radblur=1,0.5,0.5,0.5,0.5,0.5;Invert=1;",
        ] {
            assert!(crate::lanc::ertelmez(lanc).elvagva.is_some(), "{lanc}");
            assert_eq!(crate::alkalmaz(lanc, &bemenet), Ok(bemenet.clone()), "{lanc}");
        }
    }

    #[test]
    fn minden_ures_keperet_meret_valtozatlan_marad() {
        for (szelesseg, magassag) in [(0, 0), (0, 5), (5, 0), (1, 1)] {
            let bemenet = RgbImage::new(szelesseg, magassag);
            assert_eq!(super::alkalmaz(&bemenet, &[]), Ok(bemenet));
        }
    }
}
