/// A PicasaPy `Polaroid` effekt.
pub const NEV: &str = "polaroid";
pub const LANC_NEV: &str = "Polaroid";

const KERET_SZIN: [u8; 3] = [255, 255, 255];
const ALAP_HATTER_SZIN: [u8; 3] = [0xe2, 0xe2, 0xe2];
const ARNYEK_TAVOLSAG: f64 = 3.0;
const ARNYEK_ELMOSAS: f64 = 8.0;
const ARNYEK_MINOSEG: usize = 3;
const ARNYEK_SULYOK: [u32; 9] = [4, 8, 8, 8, 8, 8, 8, 8, 4];
const ARNYEK_OSZTO: u32 = 64;
const KIMENET_FORRAS_SZORZO: u64 = 128;
const KIMENET_ABSZOLUT_PLAFON: u64 = 256_000_000;
const KIMENET_NAGY_FORRAS_SZORZO: u64 = 4;

pub fn alkalmaz(
    kep: &image::RgbImage,
    parameterek: &[String],
) -> Result<image::RgbImage, crate::Hiba> {
    let (forras_szelesseg, forras_magassag) = kep.dimensions();
    if forras_szelesseg == 0 || forras_magassag == 0 {
        return Ok(kep.clone());
    }

    let forgatas = parameter(parameterek, 0, 5.0)?;
    let hatter_szin = szin_parameter(parameterek, 1, ALAP_HATTER_SZIN)?;
    let vagasi_meret = forras_szelesseg.min(forras_magassag);
    let oldalso = kerekites_picasa(f64::from(vagasi_meret) * 0.0645);
    let felso = kerekites_picasa(f64::from(vagasi_meret) * 0.0968);
    let also = kerekites_picasa(f64::from(vagasi_meret) * 0.258);
    let keret_szelesseg = vagasi_meret
        .checked_add(oldalso.checked_mul(2).ok_or_else(|| hiba("a keret túl nagy"))?)
        .ok_or_else(|| hiba("a keret túl nagy"))?;
    let keret_magassag = vagasi_meret
        .checked_add(felso)
        .and_then(|meret| meret.checked_add(also))
        .ok_or_else(|| hiba("a keret túl nagy"))?;

    let sugar = forgatas.to_radians();
    let (sin, cos) = sugar.sin_cos();
    let arnyek_szog = 90.0 - forgatas;
    let (arnyek_dx, arnyek_dy, pads) = arnyek_margo(arnyek_szog);
    let arnyek_szelesseg = keret_szelesseg
        .checked_add(pads.0)
        .and_then(|meret| meret.checked_add(pads.2))
        .ok_or_else(|| hiba("az árnyék kimenete túl nagy"))?;
    let arnyek_magassag = keret_magassag
        .checked_add(pads.1)
        .and_then(|meret| meret.checked_add(pads.3))
        .ok_or_else(|| hiba("az árnyék kimenete túl nagy"))?;
    let kimeneti_szelesseg = egesz_meret(
        (f64::from(arnyek_szelesseg) * cos.abs() + f64::from(arnyek_magassag) * sin.abs())
            .floor(),
    )?;
    let kimeneti_magassag = egesz_meret(
        (f64::from(arnyek_szelesseg) * sin.abs() + f64::from(arnyek_magassag) * cos.abs())
            .floor(),
    )?;
    meret_ellenorzese(kep, kimeneti_szelesseg, kimeneti_magassag)?;

    let vagas_bal = (forras_szelesseg - vagasi_meret) / 2;
    let vagas_fent = (forras_magassag - vagasi_meret) / 2;
    let mut keretezett = image::RgbImage::from_pixel(
        keret_szelesseg,
        keret_magassag,
        image::Rgb(KERET_SZIN),
    );
    for y in 0..vagasi_meret {
        for x in 0..vagasi_meret {
            keretezett.put_pixel(
                x + oldalso,
                y + felso,
                *kep.get_pixel(x + vagas_bal, y + vagas_fent),
            );
        }
    }

    let lyuk = (crate::alpha_allapot() == 0).then_some((oldalso, felso, vagasi_meret));
    let arnyekolt =
        arnyek_kompozitalasa(&keretezett, hatter_szin, arnyek_dx, arnyek_dy, pads, lyuk)?;
    forgatott_kimenet(
        &arnyekolt,
        forgatas,
        hatter_szin,
        kimeneti_szelesseg,
        kimeneti_magassag,
    )
}

fn parameter(
    parameterek: &[String],
    index: usize,
    alap: f64,
) -> Result<f64, crate::Hiba> {
    let Some(nyers) = parameterek.get(index) else {
        return Ok(alap);
    };
    let ertek = nyers.trim().parse::<f64>().map_err(|_| hiba(nyers))?;
    Ok(if ertek.is_finite() { ertek } else { alap })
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
        return Err(hiba(nyers));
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

fn kerekites_picasa(ertek: f64) -> u32 {
    ertek
        .round_ties_even()
        .clamp(0.0, f64::from(u32::MAX)) as u32
}

fn egesz_meret(ertek: f64) -> Result<u32, crate::Hiba> {
    if !ertek.is_finite() || !(0.0..=f64::from(u32::MAX)).contains(&ertek) {
        return Err(hiba("a kimeneti méret túl nagy"));
    }
    Ok(ertek as u32)
}

fn arnyek_margo(szog: f64) -> (i64, i64, (u32, u32, u32, u32)) {
    let radián = szog.to_radians();
    let dx = ((radián.cos() + 6.7e-6) * ARNYEK_TAVOLSAG + 0.001825).floor() as i64;
    let dy = ((radián.sin() + 6.7e-6) * ARNYEK_TAVOLSAG + 0.001825).floor() as i64;
    let margo = (ARNYEK_ELMOSAS * 1.3501).ceil() as u32;
    let bal = (i64::from(margo) - dx).max(0) as u32;
    let fent = (i64::from(margo) - dy).max(0) as u32;
    let jobb = (i64::from(margo) + dx).max(0) as u32;
    let lent = (i64::from(margo) + dy).max(0) as u32;
    (dx, dy, (bal, fent, jobb, lent))
}

fn belso_kepterulet(x: u32, y: u32, lyuk: Option<(u32, u32, u32)>) -> bool {
    lyuk.is_some_and(|(bal, fent, meret)| {
        x >= bal && x < bal + meret && y >= fent && y < fent + meret
    })
}

fn arnyek_kompozitalasa(
    kep: &image::RgbImage,
    hatter_szin: [u8; 3],
    dx: i64,
    dy: i64,
    pads: (u32, u32, u32, u32),
    lyuk: Option<(u32, u32, u32)>,
) -> Result<image::RgbImage, crate::Hiba> {
    let (bal, fent, jobb, lent) = pads;
    let szelesseg = kep
        .width()
        .checked_add(bal)
        .and_then(|meret| meret.checked_add(jobb))
        .ok_or_else(|| hiba("az árnyék kimenete túl nagy"))?;
    let magassag = kep
        .height()
        .checked_add(fent)
        .and_then(|meret| meret.checked_add(lent))
        .ok_or_else(|| hiba("az árnyék kimenete túl nagy"))?;
    meret_ellenorzese(kep, szelesseg, magassag)?;

    let mut alfa = vec![0; (u64::from(szelesseg) * u64::from(magassag)) as usize];
    let cel_x = i64::from(bal) + dx;
    let cel_y = i64::from(fent) + dy;
    if cel_x < 0 || cel_y < 0 {
        return Err(hiba("az árnyék eltolása túl nagy"));
    }
    for y in 0..kep.height() {
        for x in 0..kep.width() {
            if belso_kepterulet(x, y, lyuk) {
                continue;
            }
            let index = (cel_y as u32 + y) as usize * szelesseg as usize
                + (cel_x as u32 + x) as usize;
            alfa[index] = 102;
        }
    }
    let alfa = nativ_elmosas(alfa, szelesseg, magassag);
    let mut kimenet = image::RgbImage::from_fn(szelesseg, magassag, |x, y| {
        let index = y as usize * szelesseg as usize + x as usize;
        let fedes = u32::from(alfa[index]);
        image::Rgb(std::array::from_fn(|csatorna| {
            ((u32::from(hatter_szin[csatorna]) * (255 - fedes)) / 255) as u8
        }))
    });
    for y in 0..kep.height() {
        for x in 0..kep.width() {
            if belso_kepterulet(x, y, lyuk) {
                continue;
            }
            kimenet.put_pixel(x + bal, y + fent, *kep.get_pixel(x, y));
        }
    }
    Ok(kimenet)
}

fn nativ_elmosas(mut alfa: Vec<u8>, szelesseg: u32, magassag: u32) -> Vec<u8> {
    if szelesseg >= 2 && ARNYEK_ELMOSAS.min(f64::from(szelesseg) / 2.0) > 1.0 {
        for _ in 0..ARNYEK_MINOSEG {
            alfa = elmoso_menet(&alfa, szelesseg, magassag, true);
        }
    }
    if magassag >= 2 && ARNYEK_ELMOSAS.min(f64::from(magassag) / 2.0) > 1.0 {
        for _ in 0..ARNYEK_MINOSEG {
            alfa = elmoso_menet(&alfa, szelesseg, magassag, false);
        }
    }
    alfa
}

fn elmoso_menet(forras: &[u8], szelesseg: u32, magassag: u32, vizszintes: bool) -> Vec<u8> {
    let mut kimenet = vec![0; forras.len()];
    for y in 0..magassag {
        for x in 0..szelesseg {
            let mut osszeg = 0_u32;
            for (index, sullyal) in ARNYEK_SULYOK.iter().enumerate() {
                let eltolas = index as i32 - 4;
                let (forras_x, forras_y) = if vizszintes {
                    ((x as i32 + eltolas).clamp(0, szelesseg as i32 - 1) as u32, y)
                } else {
                    (x, (y as i32 + eltolas).clamp(0, magassag as i32 - 1) as u32)
                };
                let pixel = forras[forras_y as usize * szelesseg as usize + forras_x as usize];
                osszeg += u32::from(pixel) * sullyal;
            }
            kimenet[y as usize * szelesseg as usize + x as usize] = (osszeg / ARNYEK_OSZTO) as u8;
        }
    }
    kimenet
}

fn forgatott_kimenet(
    kep: &image::RgbImage,
    fok: f64,
    hatter_szin: [u8; 3],
    cel_szelesseg: u32,
    cel_magassag: u32,
) -> Result<image::RgbImage, crate::Hiba> {
    let (forras_szelesseg, forras_magassag) = kep.dimensions();
    let radián = fok.to_radians();
    let (sin, cos) = radián.sin_cos();
    let m2 = f64::from(forras_szelesseg) / 2.0
        - cos * f64::from(cel_szelesseg) / 2.0
        - sin * f64::from(cel_magassag) / 2.0;
    let m5 = f64::from(forras_magassag) / 2.0
        + sin * f64::from(cel_szelesseg) / 2.0
        - cos * f64::from(cel_magassag) / 2.0;
    Ok(fixpontos_bilinearis(
        kep,
        [cos, sin, m2, -sin, cos, m5],
        cel_szelesseg,
        cel_magassag,
        hatter_szin,
    ))
}

pub(super) fn fixpontos_bilinearis(
    kep: &image::RgbImage,
    matrix: [f64; 6],
    cel_szelesseg: u32,
    cel_magassag: u32,
    hatter_szin: [u8; 3],
) -> image::RgbImage {
    let (forras_szelesseg, forras_magassag) = kep.dimensions();
    let [m0, m1, m2, m3, m4, m5] = matrix;
    let du = (m0 * 65_536.0).round_ties_even() as i64;
    let dv = (m3 * 65_536.0).round_ties_even() as i64;
    let mut kimenet =
        image::RgbImage::from_pixel(cel_szelesseg, cel_magassag, image::Rgb(hatter_szin));

    for y in 0..cel_magassag {
        let sor = f64::from(y) + 0.5;
        let u0 = ((m0 * 0.5 + m1 * sor + m2) * 65_536.0).round_ties_even() as i64 - 32_767;
        let v0 = ((m3 * 0.5 + m4 * sor + m5) * 65_536.0).round_ties_even() as i64 - 32_767;
        for x in 0..cel_szelesseg {
            let u = u0 + i64::from(x) * du;
            let v = v0 + i64::from(x) * dv;
            let ix = u >> 16;
            let iy = v >> 16;
            if ix < -1
                || ix > i64::from(forras_szelesseg) - 1
                || iy < -1
                || iy > i64::from(forras_magassag) - 1
            {
                continue;
            }

            let x0 = ix.clamp(0, i64::from(forras_szelesseg) - 1) as u32;
            let x1 = (ix + 1).clamp(0, i64::from(forras_szelesseg) - 1) as u32;
            let y0 = iy.clamp(0, i64::from(forras_magassag) - 1) as u32;
            let y1 = (iy + 1).clamp(0, i64::from(forras_magassag) - 1) as u32;
            let fx = ((u >> 8) & 0xff) as u32;
            let fy = ((v >> 8) & 0xff) as u32;
            let felso_a = kep.get_pixel(x0, y0).0;
            let felso_b = kep.get_pixel(x1, y0).0;
            let also_a = kep.get_pixel(x0, y1).0;
            let also_b = kep.get_pixel(x1, y1).0;
            let pixel = std::array::from_fn(|csatorna| {
                let felso = (u32::from(felso_a[csatorna]) * (256 - fx)
                    + u32::from(felso_b[csatorna]) * fx)
                    >> 8;
                let also = (u32::from(also_a[csatorna]) * (256 - fx)
                    + u32::from(also_b[csatorna]) * fx)
                    >> 8;
                ((felso * (256 - fy) + also * fy) >> 8) as u8
            });
            kimenet.put_pixel(x, y, image::Rgb(pixel));
        }
    }
    kimenet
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
        return Err(hiba("a Polaroid kimenete túllépi a biztonságos méretet"));
    }
    Ok(())
}

fn hiba(ok: impl Into<String>) -> crate::Hiba {
    crate::Hiba::HibasParameter {
        effekt: NEV.to_owned(),
        ok: ok.into(),
    }
}

#[cfg(test)]
mod tesztek {
    use super::alkalmaz;
    use crate::{alkalmaz as alkalmaz_lancban, Hiba};

    // A teljes táblát a PicasaPy 0740144f550d87ebb29e5e62cfdb70683f141ad2
    // renderlánca állítja elő egy futtatókóddal, az alfa-0 eseteket is beleértve.
    // ```text
    // mkdir -p .tmp/picasapy-0740144f
    // # A PICAPY_SRC a helyi PicasaPy repóra mutat.
    // git -C "$PICAPY_SRC" archive 0740144f550d87ebb29e5e62cfdb70683f141ad2 | tar -x -C .tmp/picasapy-0740144f
    // PYTHONDONTWRITEBYTECODE=1 PYTHONPATH=.tmp/picasapy-0740144f/src /usr/bin/python3 - <<'PY' > .tmp/polaroid.csv
    // import sys
    // import logging
    // import numpy as np
    // from picasapy.ini.filters import parse_filters
    // from picasapy.render.chain import apply_filters
    // logging.disable(logging.CRITICAL)
    // esetek = [
    //     ('odd_default', 9, 7, 'Polaroid=1;', 'quarters'),
    //     ('even_negative', 8, 6, 'Polaroid=1,-2.5,00e2e2e2;', 'quarters'),
    //     ('rotate_outside_range', 7, 13, 'Polaroid=1,90,00ff0000;', 'quarters'),
    //     ('thin_1xn', 1, 8, 'Polaroid=1,-10,0000ff;', 'quarters'),
    //     ('empty_rotate', 4, 3, 'Polaroid=1,,ffffff;', 'quarters'),
    //     ('nonnumeric_rotate', 4, 3, 'Polaroid=1,abc,ffffff;', 'quarters'),
    //     ('ties_even_250', 250, 250, 'Polaroid=1;', 'sixths'),
    //     ('rotate_135', 17, 13, 'Polaroid=1,135,00e2e2e2;', 'sixths'),
    //     ('rotate_180', 17, 13, 'Polaroid=1,180,00e2e2e2;', 'sixths'),
    //     ('rotate_neg180', 17, 13, 'Polaroid=1,-180,00e2e2e2;', 'sixths'),
    //     ('rotate_270', 17, 13, 'Polaroid=1,270,00e2e2e2;', 'sixths'),
    //     ('rotate_360', 17, 13, 'Polaroid=1,360,00e2e2e2;', 'sixths'),
    //     ('pixel_limit_3x3', 3, 3, 'Polaroid=1,45,00e2e2e2;', 'sixths'),
    //     ('short_color', 9, 7, 'Polaroid=1,5,ff;', 'sixths'),
    //     ('long_color', 9, 7, 'Polaroid=1,5,123456789abc;', 'sixths'),
    //     ('empty_color', 9, 7, 'Polaroid=1,5,;', 'sixths'),
    //     ('nonhex_color', 9, 7, 'Polaroid=1,5,gg;', 'sixths'),
    //     ('alpha_blur', 9, 7, 'blur=1,0.5;Polaroid=1,17.5,12345678;', 'sixths'),
    //     ('alpha_dir_brite', 9, 7, 'dir_brite=1,0.5,-0.25;Polaroid=1,17.5,12345678;', 'sixths'),
    //     ('alpha_dir_sharp', 9, 7, 'dir_sharp=1,0.5,-0.25;Polaroid=1,-12.5,abcdef;', 'sixths'),
    //     ('alpha_dir_sat', 9, 7, 'dir_sat=1,0.5,-0.25;Polaroid=1,7.5,00336699;', 'sixths'),
    //     ('alpha_shadow', 9, 7, 'shadow=1,0.5,0.5,0.5;Polaroid=1,17.5,12345678;', 'sixths'),
    //     ('alpha_restored_by_warm', 9, 7, 'blur=1,0.5;warm=1;Polaroid=1,17.5,12345678;', 'sixths'),
    //     ('alpha_blur_large', 16, 16, 'blur=1,0.5;Polaroid=1,17.5,12345678;', 'sixths'),
    // ]
    // sorok=[]
    // for nev,w,h,lanc,racs in esetek:
    //     kep=np.empty((h,w,3),dtype=np.uint8)
    //     for y in range(h):
    //         for x in range(w): kep[y,x]=[(67*x+29*y+11)%256,(17*x+83*y+37)%256,(113*x+41*y+73)%256]
    //     eredmeny=apply_filters(kep.copy(),tuple(parse_filters(lanc))); k=eredmeny.image
    //     if racs=="quarters":
    //         xs=sorted({0,k.shape[1]//4,k.shape[1]//2,3*k.shape[1]//4,k.shape[1]-1})
    //         ys=sorted({0,k.shape[0]//4,k.shape[0]//2,3*k.shape[0]//4,k.shape[0]-1})
    //     else:
    //         xs=sorted({i*(k.shape[1]-1)//5 for i in range(6)})
    //         ys=sorted({i*(k.shape[0]-1)//5 for i in range(6)})
    //     sorok.append(f"@{nev}|{w}|{h}|{lanc}|{k.shape[1]}|{k.shape[0]}")
    //     sorok.append(" "+";".join(f"{x},{y},{k[y,x,0]:02x}{k[y,x,1]:02x}{k[y,x,2]:02x}" for y in ys for x in xs))
    // sys.stdout.write("\n"+"\n".join(sorok)+"\n")
    // PY
    // ```
    const PICASAPY_MINTAK: &str = r#"
@odd_default|9|7|Polaroid=1;|31|34
 0,0,e2e2e2;7,0,e2e2e2;15,0,e2e2e2;23,0,e2e2e2;30,0,e2e2e2;0,8,e2e2e2;7,8,e0e0e0;15,8,d7d7d7;23,8,e0e0e0;30,8,e2e2e2;0,17,e2e2e2;7,17,d9d9d9;15,17,bb5a07;23,17,dadada;30,17,e2e2e2;0,25,e2e2e2;7,25,e0e0e0;15,25,d7d7d7;23,25,e0e0e0;30,25,e2e2e2;0,33,e2e2e2;7,33,e2e2e2;15,33,e2e2e2;23,33,e2e2e2;30,33,e2e2e2
@even_negative|8|6|Polaroid=1,-2.5,00e2e2e2;|29|32
 0,0,e2e2e2;7,0,e2e2e2;14,0,e2e2e2;21,0,e2e2e2;28,0,e2e2e2;0,8,e2e2e2;7,8,dedede;14,8,d7d7d7;21,8,dfdfdf;28,8,e2e2e2;0,16,e2e2e2;7,16,d8d8d8;14,16,9ff6d8;21,16,d8d8d8;28,16,e2e2e2;0,24,e2e2e2;7,24,e0e0e0;14,24,dadada;21,24,e0e0e0;28,24,e2e2e2;0,31,e2e2e2;7,31,e2e2e2;14,31,e2e2e2;21,31,e2e2e2;28,31,e2e2e2
@rotate_outside_range|7|13|Polaroid=1,90,00ff0000;|32|29
 0,0,ff0000;8,0,ff0000;16,0,ff0000;24,0,ff0000;31,0,ff0000;0,7,ff0000;8,7,fb0000;16,7,f20000;24,7,fc0000;31,7,ff0000;0,14,ff0000;8,14,f00000;16,14,4b7de5;24,14,f40000;31,14,ff0000;0,21,ff0000;8,21,fb0000;16,21,f20000;24,21,fc0000;31,21,ff0000;0,28,ff0000;8,28,ff0000;16,28,ff0000;24,28,ff0000;31,28,ff0000
@thin_1xn|1|8|Polaroid=1,-10,0000ff;|1|8
 0,0,0b2549;0,2,45cb9b;0,4,7f71ed;0,6,b9173f;0,7,d66a68
@empty_rotate|4|3|Polaroid=1,,ffffff;|4|3
 0,0,0b2549;1,0,4e36ba;2,0,91472b;3,0,d4589c;0,1,287872;1,1,6b89e3;2,1,ae9a54;3,1,f1abc5;0,2,45cb9b;1,2,88dc0c;2,2,cbed7d;3,2,0efeee
@nonnumeric_rotate|4|3|Polaroid=1,abc,ffffff;|4|3
 0,0,0b2549;1,0,4e36ba;2,0,91472b;3,0,d4589c;0,1,287872;1,1,6b89e3;2,1,ae9a54;3,1,f1abc5;0,2,45cb9b;1,2,88dc0c;2,2,cbed7d;3,2,0efeee
@ties_even_250|250|250|Polaroid=1;|334|385
 0,0,e2e2e2;66,0,e2e2e2;133,0,e2e2e2;199,0,e2e2e2;266,0,e2e2e2;333,0,e2e2e2;0,76,e2e2e2;66,76,4643ab;133,76,388077;199,76,a3e591;266,76,718a94;333,76,e2e2e2;0,153,e2e2e2;66,153,b74634;133,153,86d1b7;199,153,9a516d;266,153,abda57;333,153,e2e2e2;0,230,e2e2e2;66,230,70976f;133,230,882186;199,230,87a274;266,230,557d96;333,230,e2e2e2;0,307,e2e2e2;66,307,ffffff;133,307,ffffff;199,307,ffffff;266,307,ffffff;333,307,e2e2e2;0,384,e2e2e2;66,384,e2e2e2;133,384,e2e2e2;199,384,e2e2e2;266,384,e2e2e2;333,384,e2e2e2
@rotate_135|17|13|Polaroid=1,135,00e2e2e2;|53|53
 0,0,e2e2e2;10,0,e2e2e2;20,0,e2e2e2;31,0,e2e2e2;41,0,e2e2e2;52,0,e2e2e2;0,10,e2e2e2;10,10,e2e2e2;20,10,e0e0e0;31,10,e1e1e1;41,10,e2e2e2;52,10,e2e2e2;0,20,e2e2e2;10,20,e0e0e0;20,20,7ed7cd;31,20,27d0cb;41,20,e1e1e1;52,20,e2e2e2;0,31,e2e2e2;10,31,e1e1e1;20,31,b9b9b9;31,31,adadad;41,31,dedede;52,31,e2e2e2;0,41,e2e2e2;10,41,e2e2e2;20,41,e1e1e1;31,41,dedede;41,41,e2e2e2;52,41,e2e2e2;0,52,e2e2e2;10,52,e2e2e2;20,52,e2e2e2;31,52,e2e2e2;41,52,e2e2e2;52,52,e2e2e2
@rotate_180|17|13|Polaroid=1,180,00e2e2e2;|37|39
 0,0,e2e2e2;7,0,e2e2e2;14,0,e2e2e2;21,0,e2e2e2;28,0,e2e2e2;36,0,e2e2e2;0,7,e2e2e2;7,7,dfdfdf;14,7,d4d4d4;21,7,d3d3d3;28,7,dedede;36,7,e2e2e2;0,15,e2e2e2;7,15,d3d3d3;14,15,1789dd;21,15,4212c6;28,15,cecece;36,15,e2e2e2;0,22,e2e2e2;7,22,d2d2d2;14,22,4c44be;21,22,77cda7;28,22,cdcdcd;36,22,e2e2e2;0,30,e2e2e2;7,30,dedede;14,30,cfcfcf;21,30,cdcdcd;28,30,dcdcdc;36,30,e2e2e2;0,38,e2e2e2;7,38,e2e2e2;14,38,e2e2e2;21,38,e2e2e2;28,38,e2e2e2;36,38,e2e2e2
@rotate_neg180|17|13|Polaroid=1,-180,00e2e2e2;|37|39
 0,0,e2e2e2;7,0,e2e2e2;14,0,e2e2e2;21,0,e2e2e2;28,0,e2e2e2;36,0,e2e2e2;0,7,e2e2e2;7,7,dfdfdf;14,7,d4d4d4;21,7,d3d3d3;28,7,dedede;36,7,e2e2e2;0,15,e2e2e2;7,15,d3d3d3;14,15,1789dd;21,15,4212c6;28,15,cecece;36,15,e2e2e2;0,22,e2e2e2;7,22,d2d2d2;14,22,4c44be;21,22,77cda7;28,22,cdcdcd;36,22,e2e2e2;0,30,e2e2e2;7,30,dedede;14,30,cfcfcf;21,30,cdcdcd;28,30,dcdcdc;36,30,e2e2e2;0,38,e2e2e2;7,38,e2e2e2;14,38,e2e2e2;21,38,e2e2e2;28,38,e2e2e2;36,38,e2e2e2
@rotate_270|17|13|Polaroid=1,270,00e2e2e2;|39|37
 0,0,e2e2e2;7,0,e2e2e2;15,0,e2e2e2;22,0,e2e2e2;30,0,e2e2e2;38,0,e2e2e2;0,7,e2e2e2;7,7,dfdfdf;15,7,d3d3d3;22,7,d2d2d2;30,7,dedede;38,7,e2e2e2;0,14,e2e2e2;7,14,d4d4d4;15,14,bdb7bd;22,14,88fcdc;30,14,cfcfcf;38,14,e2e2e2;0,21,e2e2e2;7,21,d3d3d3;15,21,e840a6;22,21,b385c5;30,21,cdcdcd;38,21,e2e2e2;0,28,e2e2e2;7,28,dedede;15,28,cecece;22,28,cdcdcd;30,28,dcdcdc;38,28,e2e2e2;0,36,e2e2e2;7,36,e2e2e2;15,36,e2e2e2;22,36,e2e2e2;30,36,e2e2e2;38,36,e2e2e2
@rotate_360|17|13|Polaroid=1,360,00e2e2e2;|37|39
 0,0,e2e2e2;7,0,e2e2e2;14,0,e2e2e2;21,0,e2e2e2;28,0,e2e2e2;36,0,e2e2e2;0,7,e2e2e2;7,7,dfdfdf;14,7,d4d4d4;21,7,d3d3d3;28,7,dedede;36,7,e2e2e2;0,15,e2e2e2;7,15,d3d3d3;14,15,c55b03;21,15,9ad21a;28,15,cecece;36,15,e2e2e2;0,22,e2e2e2;7,22,d2d2d2;14,22,ffffff;21,22,ffffff;28,22,cdcdcd;36,22,e2e2e2;0,30,e2e2e2;7,30,dedede;14,30,cfcfcf;21,30,cdcdcd;28,30,dcdcdc;36,30,e2e2e2;0,38,e2e2e2;7,38,e2e2e2;14,38,e2e2e2;21,38,e2e2e2;28,38,e2e2e2;36,38,e2e2e2
@pixel_limit_3x3|3|3|Polaroid=1,45,00e2e2e2;|3|3
 0,0,0b2549;1,0,4e36ba;2,0,91472b;0,1,287872;1,1,6b89e3;2,1,ae9a54;0,2,45cb9b;1,2,88dc0c;2,2,cbed7d
@short_color|9|7|Polaroid=1,5,ff;|31|34
 0,0,0000ff;6,0,0000ff;12,0,0000ff;18,0,0000ff;24,0,0000ff;30,0,0000ff;0,6,0000ff;6,6,0000ff;12,6,0000fb;18,6,0000fb;24,6,0000ff;30,6,0000ff;0,13,0000ff;6,13,0000fb;12,13,647853;18,13,796783;24,13,0000f9;30,13,0000ff;0,19,0000ff;6,19,0000fa;12,19,bfbff7;18,19,cbcbf8;24,19,0000fa;30,19,0000ff;0,26,0000ff;6,26,0000fe;12,26,0000f8;18,26,0000f8;24,26,0000fe;30,26,0000ff;0,33,0000ff;6,33,0000ff;12,33,0000ff;18,33,0000ff;24,33,0000ff;30,33,0000ff
@long_color|9|7|Polaroid=1,5,123456789abc;|31|34
 0,0,345678;6,0,345678;12,0,345678;18,0,345678;24,0,345678;30,0,345678;0,6,345678;6,6,345678;12,6,325375;18,6,335476;24,6,345678;30,6,345678;0,13,345678;6,13,335476;12,13,728f2f;18,13,796783;24,13,325375;30,13,345678;0,19,345678;6,19,325375;12,19,cad2d9;18,19,d4dae0;24,19,325475;30,19,345678;0,26,345678;6,26,335577;12,26,325374;18,26,325274;24,26,335577;30,26,345678;0,33,345678;6,33,345678;12,33,345678;18,33,345678;24,33,345678;30,33,345678
@empty_color|9|7|Polaroid=1,5,;|9|7
 0,0,0b2549;1,0,4e36ba;3,0,d4589c;4,0,17690d;6,0,9d8bef;8,0,23add1;0,1,287872;1,1,6b89e3;3,1,f1abc5;4,1,34bc36;6,1,bade18;8,1,4000fa;0,2,45cb9b;1,2,88dc0c;3,2,0efeee;4,2,510f5f;6,2,d73141;8,2,5d5323;0,3,621ec4;1,3,a52f35;3,3,2b5117;4,3,6e6288;6,3,f4846a;8,3,7aa64c;0,4,7f71ed;1,4,c2825e;3,4,48a440;4,4,8bb5b1;6,4,11d793;8,4,97f975;0,6,b9173f;1,6,fc28b0;3,6,824a92;4,6,c55b03;6,6,4b7de5;8,6,d19fc7
@nonhex_color|9|7|Polaroid=1,5,gg;|9|7
 0,0,0b2549;1,0,4e36ba;3,0,d4589c;4,0,17690d;6,0,9d8bef;8,0,23add1;0,1,287872;1,1,6b89e3;3,1,f1abc5;4,1,34bc36;6,1,bade18;8,1,4000fa;0,2,45cb9b;1,2,88dc0c;3,2,0efeee;4,2,510f5f;6,2,d73141;8,2,5d5323;0,3,621ec4;1,3,a52f35;3,3,2b5117;4,3,6e6288;6,3,f4846a;8,3,7aa64c;0,4,7f71ed;1,4,c2825e;3,4,48a440;4,4,8bb5b1;6,4,11d793;8,4,97f975;0,6,b9173f;1,6,fc28b0;3,6,824a92;4,6,c55b03;6,6,4b7de5;8,6,d19fc7
@alpha_blur|9|7|blur=1,0.5;Polaroid=1,17.5,12345678;|37|39
 0,0,345678;7,0,345678;14,0,345678;21,0,345678;28,0,345678;36,0,345678;0,7,345678;7,7,345678;14,7,345678;21,7,335577;28,7,345678;36,7,345678;0,15,345678;7,15,345678;14,15,335476;21,15,325375;28,15,345678;36,15,345678;0,22,345678;7,22,345678;14,22,325273;21,22,627b95;28,22,345678;36,22,345678;0,30,345678;7,30,345678;14,30,335577;21,30,335577;28,30,345678;36,30,345678;0,38,345678;7,38,345678;14,38,345678;21,38,345678;28,38,345678;36,38,345678
@alpha_dir_brite|9|7|dir_brite=1,0.5,-0.25;Polaroid=1,17.5,12345678;|37|39
 0,0,345678;7,0,345678;14,0,345678;21,0,345678;28,0,345678;36,0,345678;0,7,345678;7,7,345678;14,7,345678;21,7,335577;28,7,345678;36,7,345678;0,15,345678;7,15,345678;14,15,335476;21,15,325375;28,15,345678;36,15,345678;0,22,345678;7,22,345678;14,22,325273;21,22,627b95;28,22,345678;36,22,345678;0,30,345678;7,30,345678;14,30,335577;21,30,335577;28,30,345678;36,30,345678;0,38,345678;7,38,345678;14,38,345678;21,38,345678;28,38,345678;36,38,345678
@alpha_dir_sharp|9|7|dir_sharp=1,0.5,-0.25;Polaroid=1,-12.5,abcdef;|35|37
 0,0,abcdef;6,0,abcdef;13,0,abcdef;20,0,abcdef;27,0,abcdef;34,0,abcdef;0,7,abcdef;6,7,abcdef;13,7,aaccee;20,7,aaccee;27,7,abcdef;34,7,abcdef;0,14,abcdef;6,14,abcdef;13,14,a7c8ea;20,14,a6c8e9;27,14,abcdef;34,14,abcdef;0,21,abcdef;6,21,abcdef;13,21,a6c7e8;20,21,a4c5e6;27,21,abcdef;34,21,abcdef;0,28,abcdef;6,28,abcdef;13,28,a9cbed;20,28,a8c9eb;27,28,abcdef;34,28,abcdef;0,36,abcdef;6,36,abcdef;13,36,abcdef;20,36,abcdef;27,36,abcdef;34,36,abcdef
@alpha_dir_sat|9|7|dir_sat=1,0.5,-0.25;Polaroid=1,7.5,00336699;|32|35
 0,0,336699;6,0,336699;12,0,336699;18,0,336699;24,0,336699;31,0,336699;0,6,336699;6,6,336699;12,6,326598;18,6,326598;24,6,336699;31,6,336699;0,13,336699;6,13,336699;12,13,326496;18,13,316395;24,13,326598;31,13,336699;0,20,336699;6,20,326598;12,20,3e6c99;18,20,e1e8ef;24,20,326598;31,20,336699;0,27,336699;6,27,336699;12,27,326496;18,27,326497;24,27,336699;31,27,336699;0,34,336699;6,34,336699;12,34,336699;18,34,336699;24,34,336699;31,34,336699
@alpha_shadow|9|7|shadow=1,0.5,0.5,0.5;Polaroid=1,17.5,12345678;|37|39
 0,0,345678;7,0,345678;14,0,345678;21,0,345678;28,0,345678;36,0,345678;0,7,345678;7,7,345678;14,7,345678;21,7,335577;28,7,345678;36,7,345678;0,15,345678;7,15,345678;14,15,335476;21,15,325375;28,15,345678;36,15,345678;0,22,345678;7,22,345678;14,22,325273;21,22,627b95;28,22,345678;36,22,345678;0,30,345678;7,30,345678;14,30,335577;21,30,335577;28,30,345678;36,30,345678;0,38,345678;7,38,345678;14,38,345678;21,38,345678;28,38,345678;36,38,345678
@alpha_restored_by_warm|9|7|blur=1,0.5;warm=1;Polaroid=1,17.5,12345678;|37|39
 0,0,345678;7,0,345678;14,0,345678;21,0,345678;28,0,345678;36,0,345678;0,7,345678;7,7,345678;14,7,335577;21,7,335577;28,7,345678;36,7,345678;0,15,345678;7,15,345678;14,15,2f4e6d;21,15,9ea94f;28,15,335476;36,15,345678;0,22,345678;7,22,335577;14,22,2d4b6a;21,22,5f758c;28,22,335577;36,22,345678;0,30,345678;7,30,345678;14,30,335577;21,30,335476;28,30,345678;36,30,345678;0,38,345678;7,38,345678;14,38,345678;21,38,345678;28,38,345678;36,38,345678
@alpha_blur_large|16|16|blur=1,0.5;Polaroid=1,17.5,12345678;|51|53
 0,0,345678;10,0,345678;20,0,345678;30,0,345678;40,0,345678;50,0,345678;0,10,345678;10,10,345678;20,10,325375;30,10,325475;40,10,345678;50,10,345678;0,20,345678;10,20,335577;20,20,315272;30,20,305070;40,20,325475;50,20,345678;0,31,345678;10,31,325374;20,31,ffffff;30,31,305070;40,31,335577;50,31,345678;0,41,345678;10,41,335577;20,41,315272;30,41,315171;40,41,345678;50,41,345678;0,52,345678;10,52,345678;20,52,345678;30,52,345678;40,52,345678;50,52,345678
"#;

    fn bemeneti_kep(szelesseg: u32, magassag: u32) -> image::RgbImage {
        image::RgbImage::from_fn(szelesseg, magassag, |x, y| {
            image::Rgb([
                ((67 * x + 29 * y + 11) % 256) as u8,
                ((17 * x + 83 * y + 37) % 256) as u8,
                ((113 * x + 41 * y + 73) % 256) as u8,
            ])
        })
    }

    fn hex_pixel(hex: &str) -> [u8; 3] {
        std::array::from_fn(|index| {
            u8::from_str_radix(&hex[index * 2..index * 2 + 2], 16).unwrap_or(0)
        })
    }

    #[test]
    fn picasapy_teljes_lancabol_mert_pixelek_egyeznek() {
        let sorok: Vec<_> = PICASAPY_MINTAK.trim().lines().collect();
        for index in (0..sorok.len()).step_by(2) {
            let fejlec: Vec<_> = sorok[index].trim().trim_start_matches('@').split('|').collect();
            let nev = fejlec[0];
            let szelesseg = fejlec[1].parse::<u32>().unwrap_or(u32::MAX);
            let magassag = fejlec[2].parse::<u32>().unwrap_or(u32::MAX);
            let lanc = fejlec[3];
            let kimeneti_meret = (
                fejlec[4].parse::<u32>().unwrap_or(u32::MAX),
                fejlec[5].parse::<u32>().unwrap_or(u32::MAX),
            );
            let kep = bemeneti_kep(szelesseg, magassag);
            let eredmeny = alkalmaz_lancban(lanc, &kep);
            assert!(eredmeny.is_ok(), "{nev}: {eredmeny:?}");
            let eredmeny = eredmeny.unwrap_or_else(|_| image::RgbImage::new(0, 0));
            assert_eq!(eredmeny.dimensions(), kimeneti_meret, "{nev}: kimeneti méret");
            for minta in sorok[index + 1].trim().split(';') {
                let mut mezok = minta.split(',');
                let x = mezok.next().unwrap_or("").parse::<u32>().unwrap_or(u32::MAX);
                let y = mezok.next().unwrap_or("").parse::<u32>().unwrap_or(u32::MAX);
                let vart = hex_pixel(mezok.next().unwrap_or(""));
                assert_eq!(eredmeny.get_pixel(x, y).0, vart, "{nev}: pixel ({x}, {y})");
            }
        }
    }

    #[test]
    fn hianyzo_parameterekhez_a_picasapy_alapertekeit_hasznalja() {
        let kep = bemeneti_kep(9, 7);
        let eredmeny = alkalmaz(&kep, &[]);
        assert!(eredmeny.is_ok(), "{eredmeny:?}");
        assert_eq!(eredmeny.unwrap_or_else(|_| image::RgbImage::new(0, 0)).dimensions(), (31, 34));
    }

    #[test]
    fn ures_es_nem_szamszeru_erteknel_hibat_ad_es_a_lanc_kihagyja() {
        let kep = bemeneti_kep(4, 3);
        for ertek in ["", "abc"] {
            let parameterek = vec![ertek.to_owned(), "ffffff".to_owned()];
            assert!(matches!(alkalmaz(&kep, &parameterek), Err(Hiba::HibasParameter { .. })));
            assert_eq!(alkalmaz_lancban(&format!("Polaroid=1,{ertek},ffffff;"), &kep), Ok(kep.clone()));
        }
    }

    #[test]
    fn nem_veges_forgatasnal_az_alapertelmezett_erteket_hasznalja() {
        let kep = bemeneti_kep(9, 7);
        let alap = alkalmaz(&kep, &[]);
        assert!(alap.is_ok(), "{alap:?}");
        let alap = alap.unwrap_or_else(|_| image::RgbImage::new(0, 0));
        for ertek in ["nan", "inf", "1e999"] {
            let parameterek = vec![ertek.to_owned(), "00e2e2e2".to_owned()];
            assert_eq!(alkalmaz(&kep, &parameterek), Ok(alap.clone()), "{ertek}");
        }
    }

    #[test]
    fn ures_es_nem_hex_szin_parametert_elutasit() {
        let kep = bemeneti_kep(9, 7);
        for ertek in ["", "gg"] {
            let parameterek = vec!["5".to_owned(), ertek.to_owned()];
            assert!(
                matches!(alkalmaz(&kep, &parameterek), Err(Hiba::HibasParameter { .. })),
                "szín: {ertek:?}"
            );
        }
    }

    #[test]
    fn polaroid_szigoru_lancban_is_megkapja_a_nullas_alfaallapotot() {
        let kep = bemeneti_kep(9, 7);
        let lanc = "blur=1,0.5;Polaroid=1,17.5,12345678;";
        let egyben = crate::alkalmaz_szigoruan(lanc, &kep);
        assert!(egyben.is_ok(), "a teljes lánc hibát adott: {egyben:?}");
        let Ok(egyben) = egyben else { return };
        let elmosott = crate::alkalmaz_szigoruan("blur=1,0.5;", &kep);
        assert!(elmosott.is_ok(), "az elmosás hibát adott: {elmosott:?}");
        let Ok(elmosott) = elmosott else { return };
        let kulon = crate::alkalmaz_szigoruan("Polaroid=1,17.5,12345678;", &elmosott);
        assert!(
            kulon.is_ok(),
            "a külön Polaroid-lépés hibát adott: {kulon:?}"
        );
        let Ok(kulon) = kulon else { return };
        assert_ne!(egyben, kulon);
        let megengedo = alkalmaz_lancban(lanc, &kep);
        assert!(megengedo.is_ok(), "a megengedő lánc hibát adott: {megengedo:?}");
        let Ok(megengedo) = megengedo else { return };
        assert_eq!(egyben, megengedo);
    }

}
