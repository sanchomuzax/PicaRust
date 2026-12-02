/// A PicasaPy `MuseumMatte` effekt.
pub const NEV: &str = "museummatte";
pub const LANC_NEV: &str = "MuseumMatte";

const KIMENET_FORRAS_SZORZO: u64 = 128;
const KIMENET_ABSZOLUT_PLAFON: u64 = 256_000_000;
const KIMENET_NAGY_FORRAS_SZORZO: u64 = 4;

pub fn alkalmaz(
    kep: &image::RgbImage,
    parameterek: &[String],
) -> Result<image::RgbImage, crate::Hiba> {
    let (szelesseg, magassag) = kep.dimensions();
    if szelesseg == 0 || magassag == 0 {
        return Ok(kep.clone());
    }

    let kulso_vastagsag = skalazott_vastagsag(szam_parameter(parameterek, 0, 25.0)?)?;
    let belso_vastagsag = skalazott_vastagsag(szam_parameter(parameterek, 1, 40.0)?)?;
    let kulso_szin = szin_parameter(parameterek, 2, [0x1a, 0x0e, 0x03])?;
    let belso_szin = szin_parameter(parameterek, 3, [0xf0, 0xea, 0xe4])?;
    let eredeti_legnagyobb = szelesseg.max(magassag);

    let belso_ragyogas = if crate::alpha_allapot() == 0 {
        ures_alfa_ragyogas(kep)
    } else {
        belso_ragyogassal(kep, eredeti_legnagyobb, 0.7)?
    };
    let belso_keret = gyuru(&belso_ragyogas, belso_vastagsag, belso_szin)?;
    let kulso_ragyogas = belso_ragyogassal(&belso_keret, eredeti_legnagyobb, 0.6)?;
    gyuru(&kulso_ragyogas, kulso_vastagsag, kulso_szin)
}

fn ures_alfa_ragyogas(kep: &image::RgbImage) -> image::RgbImage {
    // Ures alfaallapotnal az elso fekete ragyogas teljes fedessel fut (255 - 178 = 77).
    image::RgbImage::from_fn(kep.width(), kep.height(), |x, y| {
        let pixel = kep.get_pixel(x, y).0;
        image::Rgb(std::array::from_fn(|csatorna| {
            ((u16::from(pixel[csatorna]) * 77) >> 8) as u8
        }))
    })
}

fn belso_ragyogassal(
    kep: &image::RgbImage,
    eredeti_legnagyobb: u32,
    alfa: f32,
) -> Result<image::RgbImage, crate::Hiba> {
    // A MuseumMatte mindkét ragyogását az eredeti méretből számolja, még a
    // belső gyűrű után is. A Vignette kernelje ugyanezt a blur-láncot futtatja.
    let blur = 2.0 * f64::from(eredeti_legnagyobb) / f64::from(kep.width().max(kep.height()));
    let lanc = format!("Vignette=1,{blur:.17},1.3,0,00000000;");
    let teljes_ragyogas = crate::alkalmaz_szigoruan(&lanc, kep)?;
    let keveresi_suly = (f64::from(alfa) * 256.0).trunc() as u32 - 1;

    Ok(image::RgbImage::from_fn(
        kep.width(),
        kep.height(),
        |x, y| {
            let eredeti = kep.get_pixel(x, y).0;
            let ragyogas = teljes_ragyogas.get_pixel(x, y).0;
            image::Rgb(std::array::from_fn(|csatorna| {
                let alul = u32::from(eredeti[csatorna]) * (255 - keveresi_suly);
                let felul = u32::from(ragyogas[csatorna]) * keveresi_suly;
                ((alul + felul) >> 8) as u8
            }))
        },
    ))
}

fn gyuru(
    kep: &image::RgbImage,
    vastagsag: u32,
    szin: [u8; 3],
) -> Result<image::RgbImage, crate::Hiba> {
    if vastagsag == 0 {
        return Ok(kep.clone());
    }

    let ket_vastagsag = vastagsag
        .checked_mul(2)
        .ok_or_else(|| hiba("a paszpartu vastagsága túl nagy"))?;
    let kimeneti_szelesseg = kep
        .width()
        .checked_add(ket_vastagsag)
        .ok_or_else(|| hiba("a paszpartu kimeneti szélessége túl nagy"))?;
    let kimeneti_magassag = kep
        .height()
        .checked_add(ket_vastagsag)
        .ok_or_else(|| hiba("a paszpartu kimeneti magassága túl nagy"))?;
    meret_ellenorzese(kep, kimeneti_szelesseg, kimeneti_magassag)?;

    let mut kimenet = image::RgbImage::from_pixel(
        kimeneti_szelesseg,
        kimeneti_magassag,
        image::Rgb(szin),
    );
    for (x, y, pixel) in kep.enumerate_pixels() {
        kimenet.put_pixel(x + vastagsag, y + vastagsag, *pixel);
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
    let ertek = nyers.trim().parse::<f64>().map_err(|_| hiba(nyers))?;
    Ok(if ertek.is_finite() { ertek } else { alap })
}

fn skalazott_vastagsag(vastagsag: f64) -> Result<u32, crate::Hiba> {
    let csonkitott = vastagsag.trunc();
    if csonkitott <= 0.0 {
        return Ok(0);
    }
    if csonkitott > f64::from(u32::MAX) {
        return Err(hiba("a paszpartu vastagsága túl nagy"));
    }
    Ok(csonkitott as u32)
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

    let hossz = szoveg.len().min(8);
    let mut mezo = [b'0'; 8];
    mezo[8 - hossz..].copy_from_slice(&szoveg.as_bytes()[..hossz]);
    Ok([
        hex_bajt(mezo[2], mezo[3]),
        hex_bajt(mezo[4], mezo[5]),
        hex_bajt(mezo[6], mezo[7]),
    ])
}

fn hex_bajt(felso: u8, also: u8) -> u8 {
    hex_jegy(felso) * 16 + hex_jegy(also)
}

fn hex_jegy(jegy: u8) -> u8 {
    match jegy {
        b'0'..=b'9' => jegy - b'0',
        b'a'..=b'f' => jegy - b'a' + 10,
        b'A'..=b'F' => jegy - b'A' + 10,
        _ => 0,
    }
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
        return Err(hiba("a paszpartu kimenete túllépi a biztonságos méretet"));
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
    use crate::Hiba;
    use image::{Rgb, RgbImage};

    // A tábla PicasaPy 0740144f teljes renderláncából készül; a két #36
    // arity-cut sort a parancs külön hozzáfűzi a PicaRust-lánc szabályaként.
    // ```text
    // mkdir -p .tmp/picasapy-0740144f
    // # A PICAPY_SRC a helyi PicasaPy repóra mutat.
    // git -C "$PICAPY_SRC" archive 0740144f550d87ebb29e5e62cfdb70683f141ad2 src/picasapy | tar -x -C .tmp/picasapy-0740144f
    // PYTHONDONTWRITEBYTECODE=1 PYTHONPATH=.tmp/picasapy-0740144f/src /usr/bin/python3 - <<'PY' > .tmp/museummatte.csv
    // import logging
    // import sys
    // logging.disable(logging.ERROR)
    // import numpy as np
    // from picasapy.ini.filters import parse_filters
    // from picasapy.render.chain import apply_filters
    // esetek = [("default_odd_rect",9,7,"MuseumMatte=1;",25,40,False),
    //           ("default_even_rect",12,8,"MuseumMatte=1;",25,40,False),
    //           ("one_by_n",1,7,"MuseumMatte=1,1,0,00000000,00ffffff;",1,0,False),
    //           ("half_truncated_short_color",9,6,"MuseumMatte=1,4.5,3.5,ff,ff000000;",4,3,False),
    //           ("long_color",7,5,"MuseumMatte=1,3,2,000000ffff,ff00aa55;",3,2,False),
    //           ("negative_and_overrange",256,192,"MuseumMatte=1,-2,101,00ff0000,0000ff;",0,101,False),
    //           ("nan_inf_defaults",256,192,"MuseumMatte=1,nan,inf,001a0e03,00f0eae4;",25,40,False),
    //           ("empty_color_skipped",9,7,"MuseumMatte=1,2,3,,00ffffff;",0,0,False),
    //           ("invalid_color_skipped",9,7,"MuseumMatte=1,2,3,zz,00ffffff;",0,0,False),
    //           ("invalid_number_skipped",9,7,"MuseumMatte=1,not-a-number,3,00000000,00ffffff;",0,0,False),
    //           ("pixel_cap_boundary_ok",1,1,"MuseumMatte=1,5,0,00000000,00ffffff;",5,0,False),
    //           ("pixel_cap_boundary_reject",1,1,"MuseumMatte=1,6,0,00000000,00ffffff;",6,0,False),
    //           ("large_downsampled",3500,3500,"MuseumMatte=1,3,2,001a0e03,00f0eae4;",3,2,True)]
    // alpha_esetek = [("alpha_blur",9,7,"blur=1,0.5;MuseumMatte=1,3,2,00112233,00ffeedd;",3,2,False),
    //                 ("alpha_dir_brite",9,7,"dir_brite=1,0.5,-0.25;MuseumMatte=1,3,2,00112233,00ffeedd;",3,2,False),
    //                 ("alpha_dir_sharp",9,7,"dir_sharp=1,0.5,-0.25;MuseumMatte=1,4,3,00aabbcc,00445566;",4,3,False),
    //                 ("alpha_dir_sat",9,7,"dir_sat=1,0.5,-0.25;MuseumMatte=1,3,2,00112233,00ffeedd;",3,2,False),
    //                 ("alpha_shadow",9,7,"shadow=1,0.5,0.5,0.5;MuseumMatte=1,3,2,00112233,00ffeedd;",3,2,False),
    //                 ("alpha_restored_by_warm",9,7,"blur=1,0.5;warm=1;MuseumMatte=1,3,2,00112233,00ffeedd;",3,2,False)]
    // def bemeneti_kep(w,h):
    //     kep=np.empty((h,w,3),dtype=np.uint8)
    //     for y in range(h):
    //         for x in range(w): kep[y,x]=[(67*x+29*y+11)%256,(17*x+83*y+37)%256,(113*x+41*y+73)%256]
    //     return kep
    // def elvart_sor(eset):
    //     nev,w,h,lanc,kulso,belso,racs=eset
    //     report=apply_filters(bemeneti_kep(w,h),tuple(parse_filters(lanc))); out=report.image
    //     oh,ow=out.shape[:2]
    //     if racs:
    //         pontok={(round(i*(ow-1)/8),round(j*(oh-1)/8)) for i in range(9) for j in range(9)}
    //         off=kulso+belso; pontok.update({(off,off),(off+w-1,off+h-1),(off+w//2,off+h//2),(ow//2,0),(0,oh//2)})
    //     elif report.skipped: pontok={(0,0),(w-1,0),(0,h-1),(w-1,h-1),(w//2,h//2)}
    //     else:
    //         off=kulso+belso
    //         pontok={(0,0),(ow-1,0),(0,oh-1),(ow-1,oh-1),(ow//2,0),(0,oh//2),(ow//2,oh//2),(off,off),(off+w-1,off+h-1),(off+w//2,off+h//2),(max(0,off-1),max(0,off-1)),(min(ow-1,off+w),min(oh-1,off+h))}
    //     pontok=sorted((x,y) for x,y in pontok if 0<=x<ow and 0<=y<oh)
    //     mintak=';'.join(f'{x},{y},{out[y,x,0]:02x}{out[y,x,1]:02x}{out[y,x,2]:02x}' for x,y in pontok)
    //     return f'@{nev}|{w}|{h}|{lanc}|{ow}|{oh}|{int(bool(report.skipped))}|{mintak}'
    // sorok=[elvart_sor(eset) for eset in esetek]
    // sorok.append('@partial_parameters|9|7|MuseumMatte=1,2;|9|7|2|PicaRust arity cut: identity')
    // sorok.append('@extra_parameters|9|7|MuseumMatte=1,2,3,4,5,6;|9|7|2|PicaRust arity cut: identity')
    // sorok.extend(elvart_sor(eset) for eset in alpha_esetek)
    // sys.stdout.write("\n"+"\n".join(sorok)+"\n")
    // PY
    // ```
    // A két arity-cut sor PicaRust #36 láncszabálya, nem PicasaPy-mérés.
    // A következő két sor nem PicasaPy-mérés: a PicaRust #36 láncszabályát
    // rögzíti hiányos és többlet-paraméterszámú lépésre.
    const PICASAPY_ELVARASOK: &str = r#"
@default_odd_rect|9|7|MuseumMatte=1;|139|137|0|0,0,1a0e03;0,68,1a0e03;0,136,1a0e03;64,64,efe9e3;65,65,092347;69,0,1a0e03;69,68,6c6086;73,71,cf9dc5;74,72,efe9e3;138,0,1a0e03;138,136,1a0e03
@default_even_rect|12|8|MuseumMatte=1;|142|138|0|0,0,1a0e03;0,69,1a0e03;0,137,1a0e03;64,64,efe9e3;65,65,092347;71,0,1a0e03;71,69,0fd591;76,72,b52341;77,73,efe9e3;141,0,1a0e03;141,137,1a0e03
@one_by_n|1|7|MuseumMatte=1,1,0,00000000,00ffffff;|3|9|0|0,0,000000;0,4,000000;0,8,000000;1,0,000000;1,1,092347;1,4,601cc2;1,7,b7153d;2,0,000000;2,8,000000
@half_truncated_short_color|9|6|MuseumMatte=1,4.5,3.5,ff,ff000000;|23|20|0|0,0,0000ff;0,10,0000ff;0,19,0000ff;6,6,000000;7,7,092347;11,0,0000ff;11,10,6c6086;15,12,b24a9c;16,13,000000;22,0,0000ff;22,19,0000ff
@long_color|7|5|MuseumMatte=1,3,2,000000ffff,ff00aa55;|17|15|0|0,0,0000ff;0,7,0000ff;0,14,0000ff;4,4,00a954;5,5,092347;8,0,0000ff;8,7,0cfcec;11,9,0fd591;12,10,00a954;16,0,0000ff;16,14,0000ff
@negative_and_overrange|256|192|MuseumMatte=1,-2,101,00ff0000,0000ff;|458|394|0|0,0,00008c;0,197,0000b9;0,393,00008c;100,100,0000fe;101,101,031021;229,0,0000b9;229,197,69c327;356,292,310033;357,293,0000fe;457,0,00008c;457,393,00008c
@nan_inf_defaults|256|192|MuseumMatte=1,nan,inf,001a0e03,00f0eae4;|386|322|0|0,0,1a0e03;0,161,1a0e03;0,321,1a0e03;64,64,efe9e3;65,65,031021;193,0,1a0e03;193,161,69c327;320,256,310033;321,257,efe9e3;385,0,1a0e03;385,321,1a0e03
@empty_color_skipped|9|7|MuseumMatte=1,2,3,,00ffffff;|9|7|1|0,0,0b2549;0,6,b9173f;4,3,6e6288;8,0,23add1;8,6,d19fc7
@invalid_color_skipped|9|7|MuseumMatte=1,2,3,zz,00ffffff;|9|7|1|0,0,0b2549;0,6,b9173f;4,3,6e6288;8,0,23add1;8,6,d19fc7
@invalid_number_skipped|9|7|MuseumMatte=1,not-a-number,3,00000000,00ffffff;|9|7|1|0,0,0b2549;0,6,b9173f;4,3,6e6288;8,0,23add1;8,6,d19fc7
@pixel_cap_boundary_ok|1|1|MuseumMatte=1,5,0,00000000,00ffffff;|11|11|0|0,0,000000;0,5,000000;0,10,000000;4,4,000000;5,0,000000;5,5,092347;6,6,000000;10,0,000000;10,10,000000
@pixel_cap_boundary_reject|1|1|MuseumMatte=1,6,0,00000000,00ffffff;|1|1|1|0,0,0b2549
@large_downsampled|3500|3500|MuseumMatte=1,3,2,001a0e03,00f0eae4;|3510|3510|0|0,0,1a0e03;0,439,1a0e03;0,877,1a0e03;0,1316,1a0e03;0,1754,1a0e03;0,1755,1a0e03;0,2193,1a0e03;0,2632,1a0e03;0,3070,1a0e03;0,3509,1a0e03;5,5,01050a;439,0,1a0e03;439,439,c9ab5b;439,877,67ad81;439,1316,2202d0;439,1754,c004f6;439,2193,7b5945;439,2632,36ae94;439,3070,d4b0ba;439,3509,1a0e03;877,0,1a0e03;877,439,6bc1b1;877,877,09c3d7;877,1316,c41826;877,1754,621a4c;877,2193,1d6f9b;877,2632,d8c4ea;877,3070,76c610;877,3509,1a0e03;1316,0,1a0e03;1316,439,50e878;1316,877,eeea9e;1316,1316,a93fed;1316,1754,474113;1316,2193,029662;1316,2632,bdebb1;1316,3070,5bedd7;1316,3509,1a0e03;1754,0,1a0e03;1754,439,f200ce;1754,877,9000f4;1754,1316,4b5543;1754,1754,e95769;1754,2193,a4acb8;1754,2632,5f0107;1754,3070,fd032d;1754,3509,1a0e03;1755,0,1a0e03;1755,1755,49bb03;2193,0,1a0e03;2193,439,d72595;2193,877,7527bb;2193,1316,307c0a;2193,1754,ce7e30;2193,2193,89d37f;2193,2632,4428ce;2193,3070,e22af4;2193,3509,1a0e03;2632,0,1a0e03;2632,439,bc4c5c;2632,877,5a4e82;2632,1316,15a3d1;2632,1754,b3a5f7;2632,2193,6efa46;2632,2632,294f95;2632,3070,c751bb;2632,3509,1a0e03;3070,0,1a0e03;3070,439,5e62b2;3070,877,fc64d8;3070,1316,b7b927;3070,1754,55bb4d;3070,2193,10109c;3070,2632,cb65eb;3070,3070,696711;3070,3509,1a0e03;3504,3504,062605;3509,0,1a0e03;3509,439,1a0e03;3509,877,1a0e03;3509,1316,1a0e03;3509,1754,1a0e03;3509,2193,1a0e03;3509,2632,1a0e03;3509,3070,1a0e03;3509,3509,1a0e03
@partial_parameters|9|7|MuseumMatte=1,2;|9|7|2|PicaRust arity cut: identity
@extra_parameters|9|7|MuseumMatte=1,2,3,4,5,6;|9|7|2|PicaRust arity cut: identity
@alpha_blur|9|7|blur=1,0.5;MuseumMatte=1,3,2,00112233,00ffeedd;|19|17|0|0,0,112233;0,8,112233;0,16,112233;4,4,feeddc;5,5,051219;9,0,112233;9,8,201c27;13,11,3b2736;14,12,feeddc;18,0,112233;18,16,112233
@alpha_dir_brite|9|7|dir_brite=1,0.5,-0.25;MuseumMatte=1,3,2,00112233,00ffeedd;|19|17|0|0,0,112233;0,8,112233;0,16,112233;4,4,feeddc;5,5,010812;9,0,112233;9,8,201c27;13,11,3f323c;14,12,feeddc;18,0,112233;18,16,112233
@alpha_dir_sharp|9|7|dir_sharp=1,0.5,-0.25;MuseumMatte=1,4,3,00aabbcc,00445566;|23|21|0|0,0,aabbcc;0,10,aabbcc;0,20,aabbcc;6,6,435465;7,7,00030f;11,0,aabbcc;11,10,1d172a;15,13,4b374b;16,14,435465;22,0,aabbcc;22,20,aabbcc
@alpha_dir_sat|9|7|dir_sat=1,0.5,-0.25;MuseumMatte=1,3,2,00112233,00ffeedd;|19|17|0|0,0,112233;0,8,112233;0,16,112233;4,4,feeddc;5,5,030913;9,0,112233;9,8,201c27;13,11,3e2d3b;14,12,feeddc;18,0,112233;18,16,112233
@alpha_shadow|9|7|shadow=1,0.5,0.5,0.5;MuseumMatte=1,3,2,00112233,00ffeedd;|19|17|0|0,0,112233;0,8,112233;0,16,112233;4,4,feeddc;5,5,020b17;9,0,112233;9,8,201c28;13,11,3d2e3a;14,12,feeddc;18,0,112233;18,16,112233
@alpha_restored_by_warm|9|7|blur=1,0.5;warm=1;MuseumMatte=1,3,2,00112233,00ffeedd;|19|17|0|0,0,112233;0,8,112233;0,16,112233;4,4,feeddc;5,5,193c3c;9,0,112233;9,8,7a5866;13,11,c0739a;14,12,feeddc;18,0,112233;18,16,112233
"#;

    fn bemeneti_kep(szelesseg: u32, magassag: u32) -> RgbImage {
        RgbImage::from_fn(szelesseg, magassag, |x, y| {
            Rgb([
                ((67 * x + 29 * y + 11) % 256) as u8,
                ((17 * x + 83 * y + 37) % 256) as u8,
                ((113 * x + 41 * y + 73) % 256) as u8,
            ])
        })
    }

    fn hex_pixel(szoveg: &str) -> [u8; 3] {
        std::array::from_fn(|index| {
            u8::from_str_radix(&szoveg[index * 2..index * 2 + 2], 16).unwrap_or(0)
        })
    }

    #[test]
    fn picasapy_teljes_lanc_meresi_mintai_egyeznek() {
        for sor in PICASAPY_ELVARASOK
            .lines()
            .filter(|sor| !sor.is_empty() && !sor.starts_with('#'))
        {
            let mezok: Vec<_> = sor.trim_start_matches('@').split('|').collect();
            assert_eq!(mezok.len(), 8, "hibás táblasor: {sor}");
            let nev = mezok[0];
            let szelesseg = mezok[1].parse::<u32>().unwrap_or(u32::MAX);
            let magassag = mezok[2].parse::<u32>().unwrap_or(u32::MAX);
            let vart_szelesseg = mezok[4].parse::<u32>().unwrap_or(u32::MAX);
            let vart_magassag = mezok[5].parse::<u32>().unwrap_or(u32::MAX);
            let kep = bemeneti_kep(szelesseg, magassag);
            let eredmeny = crate::alkalmaz(mezok[3], &kep);
            assert!(eredmeny.is_ok(), "{nev}: {eredmeny:?}");
            let eredmeny = eredmeny.unwrap_or_else(|_| RgbImage::new(0, 0));
            assert_eq!(eredmeny.dimensions(), (vart_szelesseg, vart_magassag), "{nev}: méret");
            if mezok[6] == "2" {
                assert_eq!(eredmeny, kep, "{nev}: a lánc csonkolása után változott a kép");
                assert!(
                    crate::alkalmaz_szigoruan(mezok[3], &kep).is_err(),
                    "{nev}: a szigorú láncalkalmazás nem jelezte a csonkolást"
                );
                continue;
            }
            for minta in mezok[7].split(';') {
                let mut adatok = minta.split(',');
                let x = adatok.next().unwrap_or("").parse::<u32>().unwrap_or(u32::MAX);
                let y = adatok.next().unwrap_or("").parse::<u32>().unwrap_or(u32::MAX);
                let vart = hex_pixel(adatok.next().unwrap_or(""));
                assert_eq!(eredmeny.get_pixel(x, y).0, vart, "{nev}: eltérő pixel ({x},{y})");
            }
        }
    }

    #[test]
    fn hianyzo_ures_nem_szam_es_nem_veges_parameterek() {
        let kep = bemeneti_kep(256, 192);
        let alap = alkalmaz(&kep, &[]);
        assert_eq!(alap, alkalmaz(&kep, &["25".to_owned(), "40".to_owned(), "001a0e03".to_owned(), "00f0eae4".to_owned()]));
        assert_eq!(alkalmaz(&kep, &["nan".to_owned(), "inf".to_owned(), "001a0e03".to_owned(), "00f0eae4".to_owned()]), alap);
        assert!(matches!(alkalmaz(&kep, &[String::new()]), Err(Hiba::HibasParameter { .. })));
        assert!(matches!(alkalmaz(&kep, &["nem-szam".to_owned()]), Err(Hiba::HibasParameter { .. })));
        assert!(matches!(alkalmaz(&kep, &["2".to_owned(), "3".to_owned(), String::new()]), Err(Hiba::HibasParameter { .. })));
        assert!(matches!(alkalmaz(&kep, &["2".to_owned(), "3".to_owned(), "zz".to_owned()]), Err(Hiba::HibasParameter { .. })));
    }

    #[test]
    fn museummatte_szigoru_lancban_is_megkapja_a_nullas_alfaallapotot() {
        let kep = bemeneti_kep(9, 7);
        let lanc = "blur=1,0.5;MuseumMatte=1,3,2,00112233,00ffeedd;";
        let egyben = crate::alkalmaz_szigoruan(lanc, &kep);
        assert!(egyben.is_ok(), "a teljes lánc hibát adott: {egyben:?}");
        let Ok(egyben) = egyben else { return };
        let elmosott = crate::alkalmaz_szigoruan("blur=1,0.5;", &kep);
        assert!(elmosott.is_ok(), "az elmosás hibát adott: {elmosott:?}");
        let Ok(elmosott) = elmosott else { return };
        let kulon = crate::alkalmaz_szigoruan("MuseumMatte=1,3,2,00112233,00ffeedd;", &elmosott);
        assert!(
            kulon.is_ok(),
            "a külön Múzeumi paszpartu lépés hibát adott: {kulon:?}"
        );
        let Ok(kulon) = kulon else { return };
        assert_ne!(egyben, kulon);
        let megengedo = crate::alkalmaz(lanc, &kep);
        assert!(megengedo.is_ok(), "a megengedő lánc hibát adott: {megengedo:?}");
        let Ok(megengedo) = megengedo else { return };
        assert_eq!(egyben, megengedo);
    }
}
