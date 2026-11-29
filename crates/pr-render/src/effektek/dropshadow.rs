/// A PicasaPy `DropShadow` effekt.
pub const NEV: &str = "dropshadow";
pub const LANC_NEV: &str = "DropShadow";

const ALAP_TAVOLSAG: f64 = 4.0;
const ALAP_SZOG: f64 = 90.0;
const ALAP_BLUR: f64 = 10.0;
const ALAP_FADE: f64 = 30.0;
const ELTOLAS_MEREDEK: f64 = 6.7e-6;
const ELTOLAS_OFFSET: f64 = 0.001_825;
const BLUR_KITERJEDES: f64 = 1.3501;
const KIMENET_FORRAS_SZORZO: u64 = 128;
const KIMENET_ABSZOLUT_PLAFON: u64 = 256_000_000;
const KIMENET_NAGY_FORRAS_SZORZO: u64 = 4;
type Eltolas = (i64, i64);
type Padok = (u32, u32, u32, u32);
type DropshadowGeometria = (f64, Eltolas, Padok);

pub fn alkalmaz(
    kep: &image::RgbImage,
    parameterek: &[String],
) -> Result<image::RgbImage, crate::Hiba> {
    let tavolsag = szam_parameter(parameterek, 0, ALAP_TAVOLSAG)?;
    let szog = szam_parameter(parameterek, 1, ALAP_SZOG)?;
    let blur = szam_parameter(parameterek, 2, ALAP_BLUR)?;
    let arnyek_szin = szin_parameter(parameterek, 3, [0, 0, 0])?;
    let hatter_szin = szin_parameter(parameterek, 4, [255, 255, 255])?;
    let fade = szam_parameter(parameterek, 5, ALAP_FADE)?;

    let (szelesseg, magassag) = kep.dimensions();
    if szelesseg == 0 || magassag == 0 {
        return Ok(kep.clone());
    }

    let (blur_px, (dx, dy), (bal, fent, jobb, lent)) =
        dropshadow_margo(tavolsag, szog, blur)?;
    let kimeneti_szelesseg = szelesseg
        .checked_add(bal)
        .and_then(|meret| meret.checked_add(jobb))
        .ok_or_else(|| parameter_hiba("a kimeneti szélesség túl nagy"))?;
    let kimeneti_magassag = magassag
        .checked_add(fent)
        .and_then(|meret| meret.checked_add(lent))
        .ok_or_else(|| parameter_hiba("a kimeneti magasság túl nagy"))?;
    meret_ellenorzese(kep, kimeneti_szelesseg, kimeneti_magassag)?;

    let mut alfa = vec![0; pixelek_szama(kimeneti_szelesseg, kimeneti_magassag)?];
    let shadow_alpha = fade_alfa(fade);
    let kep_bal = bal as i64;
    let kep_fent = fent as i64;
    let arnyek_bal = usize::try_from(kep_bal + dx)
        .map_err(|_| parameter_hiba("az árnyék vízszintes helye túl nagy"))?;
    let arnyek_fent = usize::try_from(kep_fent + dy)
        .map_err(|_| parameter_hiba("az árnyék függőleges helye túl nagy"))?;
    for y in 0..magassag as usize {
        let kezdet = (arnyek_fent + y) * kimeneti_szelesseg as usize + arnyek_bal;
        alfa[kezdet..kezdet + szelesseg as usize].fill(shadow_alpha);
    }

    blur_alfa(&mut alfa, kimeneti_szelesseg, kimeneti_magassag, blur_px);
    let mut kimenet = image::RgbImage::from_fn(
        kimeneti_szelesseg,
        kimeneti_magassag,
        |x, y| {
            let fedes = u32::from(alfa[y as usize * kimeneti_szelesseg as usize + x as usize]);
            image::Rgb(std::array::from_fn(|csatorna| {
                ((u32::from(arnyek_szin[csatorna]) * fedes
                    + u32::from(hatter_szin[csatorna]) * (255 - fedes))
                    / 255) as u8
            }))
        },
    );
    for (x, y, pixel) in kep.enumerate_pixels() {
        kimenet.put_pixel(x + bal, y + fent, *pixel);
    }
    Ok(kimenet)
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
        Err(_) => Err(parameter_hiba(nyers)),
    }
}

fn szin_parameter(
    parameterek: &[String],
    index: usize,
    alap: [u8; 3],
) -> Result<[u8; 3], crate::Hiba> {
    let Some(nyers) = parameterek.get(index) else {
        return Ok(alap);
    };
    let szoveg = nyers.trim();
    if szoveg.is_empty() || !szoveg.bytes().all(|bajt| bajt.is_ascii_hexdigit()) {
        return Err(parameter_hiba(nyers));
    }
    let forras = szoveg.as_bytes();
    let hossz = forras.len().min(8);
    let mut mezo = [b'0'; 8];
    mezo[8 - hossz..].copy_from_slice(&forras[..hossz]);
    Ok([
        hex_bajt(mezo[2], mezo[3]),
        hex_bajt(mezo[4], mezo[5]),
        hex_bajt(mezo[6], mezo[7]),
    ])
}

fn hex_bajt(elso: u8, masodik: u8) -> u8 {
    let nibble = |bajt: u8| match bajt {
        b'0'..=b'9' => bajt - b'0',
        b'a'..=b'f' => bajt - b'a' + 10,
        b'A'..=b'F' => bajt - b'A' + 10,
        _ => 0,
    };
    (nibble(elso) << 4) | nibble(masodik)
}

fn parameter_hiba(ok: &str) -> crate::Hiba {
    crate::Hiba::HibasParameter {
        effekt: NEV.to_owned(),
        ok: ok.to_owned(),
    }
}

fn dropshadow_margo(
    tavolsag: f64,
    szog: f64,
    blur: f64,
) -> Result<DropshadowGeometria, crate::Hiba> {
    let blur_px = blur.clamp(1.0, 255.0);
    let margo = (blur_px * BLUR_KITERJEDES).ceil();
    if !margo.is_finite() || margo > f64::from(u32::MAX) {
        return Err(parameter_hiba("az árnyék margója túl nagy"));
    }
    let (dx, dy) = arnyek_eltolas(tavolsag, szog)?;
    let margo = i128::from(margo as u32);
    let szelesseg = |oldal: i128| {
        u32::try_from(oldal.max(0)).map_err(|_| parameter_hiba("az árnyék margója túl nagy"))
    };
    Ok((
        blur_px,
        (dx, dy),
        (
            szelesseg(margo - i128::from(dx))?,
            szelesseg(margo - i128::from(dy))?,
            szelesseg(margo + i128::from(dx))?,
            szelesseg(margo + i128::from(dy))?,
        ),
    ))
}

fn arnyek_eltolas(tavolsag: f64, szog: f64) -> Result<(i64, i64), crate::Hiba> {
    let radians = szog.to_radians();
    let dx = ((radians.cos() + ELTOLAS_MEREDEK) * tavolsag + ELTOLAS_OFFSET).floor();
    let dy = ((radians.sin() + ELTOLAS_MEREDEK) * tavolsag + ELTOLAS_OFFSET).floor();
    if !dx.is_finite() || !dy.is_finite() || dx < i64::MIN as f64 || dx >= i64::MAX as f64 {
        return Err(parameter_hiba("az árnyék vízszintes eltolása túl nagy"));
    }
    if dy < i64::MIN as f64 || dy >= i64::MAX as f64 {
        return Err(parameter_hiba("az árnyék függőleges eltolása túl nagy"));
    }
    Ok((dx as i64, dy as i64))
}

fn fade_alfa(fade: f64) -> u8 {
    let alfa = (1.0 - fade / 100.0).clamp(0.0, 1.0) as f32;
    (f64::from(alfa) * 255.0).trunc() as u8
}

fn pixelek_szama(szelesseg: u32, magassag: u32) -> Result<usize, crate::Hiba> {
    usize::try_from(u64::from(szelesseg) * u64::from(magassag))
        .map_err(|_| parameter_hiba("a kimeneti kép túl nagy"))
}

fn meret_ellenorzese(
    kep: &image::RgbImage,
    szelesseg: u32,
    magassag: u32,
) -> Result<(), crate::Hiba> {
    let forras = u64::from(kep.width()) * u64::from(kep.height());
    let kimenet = u64::from(szelesseg) * u64::from(magassag);
    let plafon = forras
        .saturating_mul(KIMENET_FORRAS_SZORZO)
        .min(KIMENET_ABSZOLUT_PLAFON.max(forras.saturating_mul(KIMENET_NAGY_FORRAS_SZORZO)));
    if kimenet > plafon || kimenet.saturating_mul(3) > isize::MAX as u64 {
        return Err(parameter_hiba("az árnyék kimeneti képe túl nagy"));
    }
    Ok(())
}

fn blur_alfa(alfa: &mut [u8], szelesseg: u32, magassag: u32, blur_px: f64) {
    let sugar_x = vagott_sugar(blur_px, szelesseg);
    let sugar_y = vagott_sugar(blur_px, magassag);
    if szelesseg >= 2 && sugar_x > 1.0 {
        let egyutthatok = blur_egyutthatok(sugar_x);
        for _ in 0..3 {
            blur_menet(alfa, szelesseg, magassag, true, egyutthatok);
        }
    }
    if magassag >= 2 && sugar_y > 1.0 {
        let egyutthatok = blur_egyutthatok(sugar_y);
        for _ in 0..3 {
            blur_menet(alfa, szelesseg, magassag, false, egyutthatok);
        }
    }
}

fn vagott_sugar(sugar: f64, hossz: u32) -> f32 {
    let sugar = sugar as f32;
    if sugar.is_nan() || sugar <= 0.0 {
        return 0.0;
    }
    sugar.min(253.0).min(hossz as f32 * 0.5)
}

fn blur_egyutthatok(sugar: f32) -> (u32, usize, u32, u32) {
    let mut n = sugar.trunc() as u32;
    let mut k = 6_u32;
    if n > 1 {
        while k != 0 {
            k -= 1;
            n >>= 1;
            if n <= 1 {
                break;
            }
        }
    }
    if k != 0 {
        let v = ((f64::from(sugar) - 1.0) * f64::from(1_u32 << (k - 1))).trunc() as u32;
        let maszk = (1_u32 << k) - 1;
        let w = v & maszk;
        let h = ((v & !maszk) >> k) + 1;
        let oszto = (1_u32 << k) + 2 * v;
        (k, h as usize, w, oszto)
    } else {
        let r1 = f64::from((f64::from(sugar) - 1.0) as f32);
        let v = (r1.ceil() * -0.5).trunc() as i64;
        let h = (1 - v) as usize;
        (0, h, 0, (2 * h - 1) as u32)
    }
}

fn blur_menet(
    alfa: &mut [u8],
    szelesseg: u32,
    magassag: u32,
    vizszintes: bool,
    (k, h, w, oszto): (u32, usize, u32, u32),
) {
    let mut kimenet = vec![0; alfa.len()];
    let szeles = szelesseg as usize;
    let magas = magassag as usize;
    let belso_suly = 1_u32 << k;
    let feldolgoz = |kezdo: usize, lepes: usize, hossz: usize, forras: &[u8], cel: &mut [u8]| {
        let index = |pozicio: isize| -> usize {
            kezdo + pozicio.clamp(0, hossz as isize - 1) as usize * lepes
        };
        let mut belso_osszeg = 0_u32;
        for pozicio in -(h as isize) + 1..h as isize {
            belso_osszeg += u32::from(forras[index(pozicio)]);
        }
        for pozicio in 0..hossz {
            let bal = u32::from(forras[index(pozicio as isize - h as isize)]);
            let jobb = u32::from(forras[index(pozicio as isize + h as isize)]);
            let ertek =
                (belso_osszeg * belso_suly + (bal + jobb) * w) / oszto;
            cel[kezdo + pozicio * lepes] = ertek as u8;
            if pozicio + 1 < hossz {
                let kilepo = u32::from(forras[index(pozicio as isize - h as isize + 1)]);
                let belepo = u32::from(forras[index(pozicio as isize + h as isize)]);
                belso_osszeg = belso_osszeg - kilepo + belepo;
            }
        }
    };
    if vizszintes {
        for y in 0..magas {
            feldolgoz(y * szeles, 1, szeles, alfa, &mut kimenet);
        }
    } else {
        for x in 0..szeles {
            feldolgoz(x, szeles, magas, alfa, &mut kimenet);
        }
    }
    alfa.copy_from_slice(&kimenet);
}

#[cfg(test)]
mod tesztek {
    use image::{Rgb, RgbImage};

    // A tábla a PicasaPy 0740144f teljes parse_filters + apply_filters láncából készült.
    // Előállító parancs és futtatókód:
    // PYTHONPATH=.tmp/picasapy-0740144f/src /usr/bin/python3 - <<'PY' > .tmp/dropshadow.csv
    // import numpy as np
    // from picasapy.ini.filters import parse_filters
    // from picasapy.render.chain import apply_filters
    // from picasapy.render.glimmer_frame_ops import drop_shadow_padding
    // cases = [('odd_default',5,3,'DropShadow=1;'), ('even_custom',4,3,'DropShadow=1,2,45,3,00ff0000,00ffffff,50;'), ('one_by_n',1,5,'DropShadow=1,2,270,1.5,000000ff,00cccccc,0;'), ('range_behavior',3,2,'DropShadow=1,31,-1,-1,ff0000,eeeeee,101;'), ('k0_blur100',200,150,'DropShadow=1,2,45,100,00112233,ff345678,42;'), ('blur255',200,150,'DropShadow=1,2,45,255,00112233,ff345678,42;'), ('blur300',200,150,'DropShadow=1,2,45,300,00112233,ff345678,42;'), ('nf_distance_base',33,31,'DropShadow=1,4,45,3,00ff0000,00ffffff,50;'), ('nf_angle_base',33,31,'DropShadow=1,2,90,3,00ff0000,00ffffff,50;'), ('nf_blur_base',33,31,'DropShadow=1,2,45,10,00ff0000,00ffffff,50;'), ('nf_fade_base',33,31,'DropShadow=1,2,45,3,00ff0000,00ffffff,30;'), ('background_short',5,3,'DropShadow=1,2,45,3,000000,ffff,50;'), ('background_long',5,3,'DropShadow=1,2,45,3,000000,123456789abc,50;')]
    // for name,w,h,lanc in cases:
    //  src=np.empty((h,w,3),dtype=np.uint8)
    //  for y in range(h):
    //   for x in range(w): src[y,x]=[(67*x+29*y+11)%256,(17*x+83*y+37)%256,(113*x+41*y+73)%256]
    //  report=apply_filters(src.copy(),tuple(parse_filters(lanc))); assert not report.skipped; out=report.image
    //  params=parse_filters(lanc)[0].params[1:]; number=lambda i,d: float(params[i]) if len(params)>i else d
    //  _,_,(left,top,_,_)=drop_shadow_padding(number(0,4),number(1,90),number(2,10))
    //  coords=[(0,0),(out.shape[1]-1,out.shape[0]-1),(left,top),(left+w-1,top+h-1)]
    //  coords += [(left-1,top+min(1,h-1)),(left+min(w-1,w//2),top-1),(left+min(w-1,w//2),top+h),(left+min(w-1,w//2),top+h+int(min(number(2,10),2)))]
    //  coords=list(dict.fromkeys((x,y) for x,y in coords if 0<=x<out.shape[1] and 0<=y<out.shape[0]))
    //  print(f'{name}|{w}|{h}|{lanc}|{out.shape[1]}|{out.shape[0]}|'+';'.join(f'{x},{y},{",".join(str(int(c)) for c in out[y,x])}' for x,y in coords))
    // PY
    const PICASAPY_ELVARASOK: &str = r#"
odd_default|5|3|DropShadow=1;|33|31|0,0,255,255,255;32,30,255,255,255;14,10,11,37,73;18,12,81,15,95;13,11,247,247,247;16,9,248,248,248;16,13,243,243,243;16,15,242,242,242
even_custom|4|3|DropShadow=1,2,45,3,00ff0000,00ffffff,50;|14|13|0,0,255,255,255;13,12,255,255,255;4,4,11,37,73;7,6,14,254,238;3,5,255,245,245;6,3,255,240,240;6,7,255,195,195;6,9,255,240,240
one_by_n|1|5|DropShadow=1,2,270,1.5,000000ff,00cccccc,0;|7|11|0,0,204,204,204;6,10,204,204,204;3,5,11,37,73;3,9,127,113,237;2,6,160,160,215;3,4,127,127,223;3,10,204,204,204
range_behavior|3|2|DropShadow=1,31,-1,-1,ff0000,eeeeee,101;|35|6|0,0,238,238,238;34,5,238,238,238;0,3,11,37,73;2,4,174,154,84;1,2,238,238,238;1,5,238,238,238
k0_blur100|200|150|DropShadow=1,2,45,100,00112233,ff345678,42;|472|422|0,0,52,86,120;471,0,52,86,120;0,421,52,86,120;471,421,52,86,120;135,135,11,37,73;334,284,1,171,253;115,210,46,77,108;134,210,43,73,104;135,210,138,118,76;136,210,205,135,189;185,210,160,200,94;235,210,182,26,112;285,210,204,108,130;334,210,159,173,35;335,210,43,73,103;355,210,46,77,108;235,115,45,76,107;235,134,42,72,101;235,135,55,201,109;235,136,84,28,150;235,172,104,200,90;235,247,231,25,93;235,284,24,24,74;235,285,42,71,101;235,286,42,72,101;235,305,45,76,107
blur255|200|150|DropShadow=1,2,45,255,00112233,ff345678,42;|890|840|0,0,52,86,120;889,0,52,86,120;0,839,52,86,120;889,839,52,86,120;344,344,11,37,73;543,493,1,171,253;324,419,48,81,113;343,419,48,80,112;344,419,138,118,76;345,419,205,135,189;394,419,160,200,94;444,419,182,26,112;494,419,204,108,130;543,419,159,173,35;544,419,48,80,112;564,419,48,81,113;444,324,48,80,112;444,343,48,80,112;444,344,55,201,109;444,345,84,28,150;444,381,104,200,90;444,456,231,25,93;444,493,24,24,74;444,494,48,80,112;444,495,48,80,112;444,514,48,80,112
blur300|200|150|DropShadow=1,2,45,300,00112233,ff345678,42;|890|840|0,0,52,86,120;889,0,52,86,120;0,839,52,86,120;889,839,52,86,120;344,344,11,37,73;543,493,1,171,253;324,419,48,81,113;343,419,48,80,112;344,419,138,118,76;345,419,205,135,189;394,419,160,200,94;444,419,182,26,112;494,419,204,108,130;543,419,159,173,35;544,419,48,80,112;564,419,48,81,113;444,324,48,80,112;444,343,48,80,112;444,344,55,201,109;444,345,84,28,150;444,381,104,200,90;444,456,231,25,93;444,493,24,24,74;444,494,48,80,112;444,495,48,80,112;444,514,48,80,112
nf_distance_base|33|31|DropShadow=1,4,45,3,00ff0000,00ffffff,50;|43|41|0,0,255,255,255;42,0,255,255,255;0,40,255,255,255;42,40,255,255,255;3,3,11,37,73;35,33,209,255,55;2,18,255,251,251;3,18,190,2,176;4,18,1,19,33;11,18,214,138,56;19,18,238,18,192;27,18,6,154,72;35,18,30,34,208;36,18,255,148,148;19,2,255,251,251;19,3,59,53,89;19,4,88,136,130;19,10,6,122,120;19,26,214,170,8;19,33,161,239,39;19,34,255,148,148;19,35,255,176,176
nf_angle_base|33|31|DropShadow=1,2,90,3,00ff0000,00ffffff,50;|43|41|0,0,255,255,255;42,0,255,255,255;0,40,255,255,255;42,40,255,255,255;5,3,11,37,73;37,33,209,255,55;4,18,255,209,209;5,18,190,2,176;6,18,1,19,33;13,18,214,138,56;21,18,238,18,192;29,18,6,154,72;37,18,30,34,208;38,18,255,209,209;21,2,255,251,251;21,3,59,53,89;21,4,88,136,130;21,10,6,122,120;21,26,214,170,8;21,33,161,239,39;21,34,255,148,148;21,35,255,176,176
nf_blur_base|33|31|DropShadow=1,2,45,10,00ff0000,00ffffff,50;|61|59|0,0,255,255,255;60,0,255,255,255;0,58,255,255,255;60,58,255,255,255;13,13,11,37,73;45,43,209,255,55;12,28,255,208,208;13,28,190,2,176;14,28,1,19,33;21,28,214,138,56;29,28,238,18,192;37,28,6,154,72;45,28,30,34,208;46,28,255,189,189;29,12,255,207,207;29,13,59,53,89;29,14,88,136,130;29,20,6,122,120;29,36,214,170,8;29,43,161,239,39;29,44,255,188,188;29,45,255,198,198
nf_fade_base|33|31|DropShadow=1,2,45,3,00ff0000,00ffffff,30;|43|41|0,0,255,255,255;42,0,255,255,255;0,40,255,255,255;42,40,255,255,255;4,4,11,37,73;36,34,209,255,55;3,19,255,229,229;4,19,190,2,176;5,19,1,19,33;12,19,214,138,56;20,19,238,18,192;28,19,6,154,72;36,19,30,34,208;37,19,255,144,144;20,3,255,229,229;20,4,59,53,89;20,5,88,136,130;20,11,6,122,120;20,27,214,170,8;20,34,161,239,39;20,35,255,144,144;20,36,255,190,190
background_short|5|3|DropShadow=1,2,45,3,000000,ffff,50;|15|13|0,0,0,255,255;14,0,0,255,255;0,12,0,255,255;14,12,0,255,255;4,4,11,37,73;8,6,81,15,95;3,5,0,245,245;4,5,40,120,114;5,5,107,137,227;6,5,174,154,84;7,5,241,171,197;8,5,52,188,54;9,5,0,209,209;6,3,0,240,240;6,4,145,71,43;6,6,203,237,125;6,7,0,192,192;6,8,0,216,216
background_long|5|3|DropShadow=1,2,45,3,000000,123456789abc,50;|15|13|0,0,52,86,120;14,0,52,86,120;0,12,52,86,120;14,12,52,86,120;4,4,11,37,73;8,6,81,15,95;3,5,49,82,115;4,5,40,120,114;5,5,107,137,227;6,5,174,154,84;7,5,241,171,197;8,5,52,188,54;9,5,42,70,98;6,3,48,80,112;6,4,145,71,43;6,6,203,237,125;6,7,39,64,90;6,8,44,72,101
"#;

    // A PicasaPy teljes lánca a hibás lépést kihagyta; a kimenet minden sorban a bemenet.
    // Ugyanaz az előállító parancs, mint a fenti táblánál, `report.skipped` kiírásával.
    const PICASAPY_KIHAGYASOK: &str = r#"
bad_angle|16|16|DropShadow=1,4,not-a-number,10,000000,ffffff,30;|DropShadow
bad_blur|16|16|DropShadow=1,4,90,nope,000000,ffffff,30;|DropShadow
bad_fade|16|16|DropShadow=1,4,90,10,000000,ffffff,nope;|DropShadow
background_empty|16|16|DropShadow=1,4,90,10,000000,,30;|DropShadow
background_bad_hex|16|16|DropShadow=1,4,90,10,000000,zzzz,30;|DropShadow
pixel_cap|1|1|DropShadow=1,2,45,10,000000,ffffff,30;|DropShadow
large_offset|16|16|DropShadow=1,1e30,90,10,000000,ffffff,30;|DropShadow
"#;

    fn mintakep(szelesseg: u32, magassag: u32) -> RgbImage {
        RgbImage::from_fn(szelesseg, magassag, |x, y| {
            Rgb([
                ((67 * x + 29 * y + 11) % 256) as u8,
                ((17 * x + 83 * y + 37) % 256) as u8,
                ((113 * x + 41 * y + 73) % 256) as u8,
            ])
        })
    }

    fn parameterek(ertekek: &[&str]) -> Vec<String> {
        ertekek.iter().map(|ertek| (*ertek).to_owned()).collect()
    }

    #[test]
    fn dropshadow_teljes_picasapy_lanc_mert_pixelei_egyeznek() {
        for sor in PICASAPY_ELVARASOK
            .lines()
            .filter(|sor| !sor.is_empty() && !sor.starts_with('#'))
        {
            let mezok: Vec<_> = sor.split('|').collect();
            assert_eq!(mezok.len(), 7);
            let szelesseg: u32 = mezok[1].parse().unwrap_or_default();
            let magassag: u32 = mezok[2].parse().unwrap_or_default();
            let vart_szelesseg: u32 = mezok[4].parse().unwrap_or_default();
            let vart_magassag: u32 = mezok[5].parse().unwrap_or_default();
            let futas = crate::alkalmaz_szigoruan(mezok[3], &mintakep(szelesseg, magassag));
            assert!(futas.is_ok(), "a teljes effektlánc hibát adott: {futas:?}");
            let eredmeny = futas.unwrap_or_default();
            assert_eq!(
                eredmeny.dimensions(),
                (vart_szelesseg, vart_magassag),
                "kimeneti méret, eset: {}",
                mezok[0]
            );
            for pixel in mezok[6].split(';') {
                let adatok: Vec<u32> = pixel
                    .split(',')
                    .map(|adat| adat.parse().unwrap_or_default())
                    .collect();
                assert_eq!(adatok.len(), 5);
                assert_eq!(
                    eredmeny.get_pixel(adatok[0], adatok[1]).0,
                    [adatok[2] as u8, adatok[3] as u8, adatok[4] as u8],
                    "képpont, eset: {}, hely: {},{}",
                    mezok[0],
                    adatok[0],
                    adatok[1]
                );
            }
        }
    }

    #[test]
    fn dropshadow_nagy_blurnel_a_picasapy_sugarfelso_korlatat_hasznalja() {
        assert_eq!(super::vagott_sugar(255.0, 890), 253.0);
        assert_eq!(super::vagott_sugar(300.0, 890), 253.0);
    }

    #[test]
    fn dropshadow_hianyzo_parameterek_alapertelmezettek() {
        let bemenet = mintakep(5, 3);
        let alap_futas = super::alkalmaz(&bemenet, &[]);
        assert!(alap_futas.is_ok(), "az alapértékek hibát adtak: {alap_futas:?}");
        let eredmeny = alap_futas.unwrap_or_default();
        let explicit_futas = super::alkalmaz(
            &bemenet,
            &parameterek(&["4", "90", "10", "000000", "ffffff", "30"]),
        );
        assert!(
            explicit_futas.is_ok(),
            "a megadott alapértékek hibát adtak: {explicit_futas:?}"
        );
        let explicit = explicit_futas.unwrap_or_default();

        assert_eq!(eredmeny, explicit);
        assert_eq!(eredmeny.dimensions(), (33, 31));
        assert_eq!(eredmeny.get_pixel(14, 10).0, bemenet.get_pixel(0, 0).0);
    }

    #[test]
    fn dropshadow_ures_es_nem_szam_parameterek_hibat_adnak() {
        let bemenet = mintakep(2, 2);
        for ertek in ["", "nem-szam"] {
            assert!(matches!(
                super::alkalmaz(&bemenet, &parameterek(&[ertek])),
                Err(crate::Hiba::HibasParameter { .. })
            ));
        }
        assert!(matches!(
            super::alkalmaz(&bemenet, &parameterek(&["4", "90", "10", ""])),
            Err(crate::Hiba::HibasParameter { .. })
        ));
    }

    #[test]
    fn dropshadow_tartomanyon_kivuli_parameterek_picasapy_szerint_mukodnek() {
        let bemenet = mintakep(3, 2);
        let futas = super::alkalmaz(
            &bemenet,
            &parameterek(&["31", "-1", "-1", "ff0000", "eeeeee", "101"]),
        );
        assert!(futas.is_ok(), "a szélső paraméterek hibát adtak: {futas:?}");
        let eredmeny = futas.unwrap_or_default();

        assert_eq!(eredmeny.dimensions(), (35, 6));
        assert_eq!(eredmeny.get_pixel(0, 3).0, bemenet.get_pixel(0, 0).0);
        assert_eq!(eredmeny.get_pixel(2, 4).0, bemenet.get_pixel(2, 1).0);
    }

    #[test]
    fn dropshadow_nem_veges_szamok_a_picasapy_alaperteket_hasznaljak() {
        let bemenet = mintakep(33, 31);
        let alap_parameterek = parameterek(&["2", "45", "3", "00ff0000", "00ffffff", "50"]);

        for (index, alap) in [(0, "4"), (1, "90"), (2, "10"), (5, "30")] {
            let mut fallback = alap_parameterek.clone();
            fallback[index] = alap.to_owned();
            let elvart = super::alkalmaz(&bemenet, &fallback);
            assert!(elvart.is_ok(), "a PicasaPy-alapérték hibát adott: {elvart:?}");
            let elvart = elvart.unwrap_or_default();

            for ertek in ["nan", "inf", "1e999"] {
                let mut parameterek = alap_parameterek.clone();
                parameterek[index] = ertek.to_owned();
                let kimenet = super::alkalmaz(&bemenet, &parameterek);
                assert!(
                    matches!(kimenet, Ok(ref kep) if kep == &elvart),
                    "nem véges érték, mező: {index}, érték: {ertek}"
                );
            }
        }
    }

    #[test]
    fn dropshadow_hibas_szamok_es_hatter_szin_kihagyjak_a_lepest() {
        let esetek: Vec<_> = PICASAPY_KIHAGYASOK.lines().filter(|sor| !sor.is_empty()).collect();
        for sor in esetek {
            let mezok: Vec<_> = sor.split('|').collect();
            assert_eq!(mezok.len(), 5);
            let szelesseg: u32 = mezok[1].parse().unwrap_or_default();
            let magassag: u32 = mezok[2].parse().unwrap_or_default();
            let bemenet = mintakep(szelesseg, magassag);
            assert_eq!(mezok[4], "DropShadow");
            let futas = crate::alkalmaz(mezok[3], &bemenet);
            assert!(
                matches!(futas, Ok(ref kep) if kep == &bemenet),
                "kihagyott effekt kimenete, eset: {}",
                mezok[0]
            );
        }
    }
}
