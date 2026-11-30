/// A PicasaPy Árnyék és kiemelés effektje.
pub const NEV: &str = "shadow";
pub const LANC_NEV: &str = "shadow";

const ALAP_SUGAR: f64 = 0.0;
const ALAP_ARNYEK: f64 = 0.0;
const ALAP_KIEMELES: f64 = 0.0;
const SZAZALEK_SZORZO: f64 = 256.0;
const MAX_SULY: i32 = 0x500;
const ELMOSASI_MENETEK: usize = 3;
const FELSZINT: i32 = 0x400;
const FEHERPONT: i32 = 0x800;
const PARABOLA_TELJES: i32 = 0x100000;

// A mérési tábla előállítása a PicasaPy 0740144f teljes láncával:
// A forrás átmeneti másolata a munkafa `.tmp/picasapy-0740144f` könyvtárába kerül.
// ```sh
// mkdir -p .tmp/picasapy-0740144f
// git -C "$PICASAPY_ROOT" archive --format=tar 0740144f550d87ebb29e5e62cfdb70683f141ad2 src/picasapy | tar -xf - -C .tmp/picasapy-0740144f
// PYTHONPATH=.tmp/picasapy-0740144f/src PYTHONDONTWRITEBYTECODE=1 python3 - <<'PY'
// import logging
// import numpy as np
// from picasapy.ini.filters import parse_filters
// from picasapy.render.chain import apply_filters
// logging.disable(logging.CRITICAL)
// def kep(minta, w, h):
//     if minta == "shadow_clamp":
//         return np.array([[[128,0,0]]], dtype=np.uint8).reshape(h,w,3)
//     if minta == "highlight_clamp":
//         return np.array([[[255,255,10]]], dtype=np.uint8).reshape(h,w,3)
//     if minta == "gate_contrasts":
//         a = np.zeros((h,w,3), dtype=np.uint8)
//         a[:,:5] = 240
//         a[3,2] = 40
//         a[:,6:] = 0
//         a[3,8] = 230
//         return a
//     y, x = np.indices((h, w), dtype=np.uint32)
//     a = np.stack(((67*x+29*y+11)%256,(17*x+83*y+37)%256,(113*x+41*y+73)%256), axis=-1).astype(np.uint8)
//     if minta == "rounding":
//         a = np.array([[[4,12,22],[40,80,120],[255,20,1],[80,0,0],[0,160,0]],[[1,1,1],[20,40,50],[100,90,80],[255,255,255],[0,204,0]],[[90,90,90],[12,20,30],[0,0,0],[200,180,150],[30,10,100]]], dtype=np.uint8)
//     elif minta == "luma_edges":
//         a = np.array([[0,0,0],[127,0,0],[255,0,0],[0,204,0],[0,204,1],[0,203,2],[0,203,3],[0,203,4],[0,203,5],[0,203,6],[255,255,255],[128,128,128],[100,100,100],[20,20,20],[30,10,100]], dtype=np.uint8).reshape(h,w,3)
//     return a
// def meret(a):
//     f, s = 0xcbf29ce484222325, 0
//     for i, b in enumerate(a.reshape(-1)):
//         f = ((f ^ int(b))*0x100000001b3) & 0xffffffffffffffff
//         s = (s + (i+1)*int(b)) & 0xffffffffffffffff
//     return f"{f:016x}", f"{s:016x}"
// esetek = [("no_params",5,3,"shadow=1;","pattern"),("partial_one",5,3,"shadow=1,0.5;","pattern"),("empty_radius",5,3,"shadow=1,,0.5,0.5;","pattern"),("empty_shadow",5,3,"shadow=1,0.5,,0.5;","pattern"),("zero_highlight",5,3,"shadow=1,0.5,0.5,0;","pattern"),("trailing_empty",5,3,"shadow=1,0.5,0.5,0.5,;","pattern"),("clamp_high_low",5,3,"shadow=1,0.5,2,-1;","pattern"),("clamp_low_high",5,3,"shadow=1,0.5,-1,2;","pattern"),("round_128_5",5,3,"shadow=1,0,0.501953125,0;","rounding"),("round_129_5",5,3,"shadow=1,0,0.505859375,0;","rounding"),("highlight_round_129_5",5,3,"shadow=1,0,0,0.505859375;","rounding"),("low_weight_tie",5,3,"shadow=1,0,0.001953125,0;","rounding"),("radius_negative",5,3,"shadow=1,-2,0.75,0.75;","pattern"),("radius_unclamped",5,3,"shadow=1,2.5,0.75,0.75;","pattern"),("radius_nan",5,3,"shadow=1,nan,0.75,0.75;","pattern"),("radius_inf",5,3,"shadow=1,inf,0.75,0.75;","pattern"),("shadow_nan",5,3,"shadow=1,0.5,nan,0.75;","pattern"),("shadow_inf",5,3,"shadow=1,0.5,inf,0.75;","pattern"),("shadow_negative_inf",5,3,"shadow=1,0.5,-inf,0.75;","pattern"),("highlight_inf",5,3,"shadow=1,0.5,0.75,inf;","pattern"),("invalid_radius",5,3,"shadow=1,nope,0.75,0.75;","pattern"),("invalid_shadow",5,3,"shadow=1,0.5,nope,0.75;","pattern"),("invalid_highlight",5,3,"shadow=1,0.5,0.75,nope;","pattern"),("overarity",5,3,"shadow=1,0.5,0.5,0.5,0.25;","pattern"),("luma_edges",5,3,"shadow=1,0.75,0.5,0.5;","luma_edges"),("one_by_n",1,7,"shadow=1,1.5,0.75,0.5;","pattern"),("large_multipass",1100,300,"shadow=1,3.5,0.75,0.625;","pattern")]
// esetek += [("gate_contrasts",11,7,"shadow=1,1.5,1,1;","gate_contrasts")]
// esetek += [("shadow_weight_one",5,3,"shadow=1,0,0.00390625,0;","pattern"),("highlight_weight_one",5,3,"shadow=1,0,0,0.00390625;","pattern")]
// esetek += [("lower_clamp_shadow",1,1,"shadow=1,0,-1,0;","shadow_clamp"),("lower_clamp_highlight",1,1,"shadow=1,0,0,-1;","highlight_clamp")]
// for nev,w,h,lanc,minta in esetek:
//     be = kep(minta,w,h); ki, kihagyott = apply_filters(be.copy(),parse_filters(lanc)); ki = np.asarray(ki,dtype=np.uint8)
//     pix = ki.tobytes().hex() if w*h <= 35 else "-"
//     pontok = {(2,3),(8,3),(1,3),(9,3)} if minta == "gate_contrasts" else {(0,0),(1,1),(w//2,h//2),(w-1,h-1),(w-1,0),(0,h-1),(w//3,h//2),(w*2//3,h//3)}
//     xy = "-" if w*h <= 35 else ";".join(f"{x},{y},{bytes(ki[y,x]).hex()}" for x,y in sorted(pontok))
//     print(f"{nev}|{w}|{h}|{lanc}|{minta}|{int(bool(kihagyott))}|{pix}|{meret(ki)[0]}|{meret(ki)[1]}|{xy}")
// PY
// ```
// A kis kimenetek minden bájtja szerepel; a nagy kimenethez teljes képhash és
// széleken, valamint belül mintavett képpontok tartoznak. A részleges és hibás
// tagok sorai is szerepelnek. A PicaRust a részleges paraméterszámú tagot
// `lanc.rs` szerint elvágja.
#[cfg(test)]
const PICASAPY_ELVARASOK: &str = r#"
no_params|5|3|shadow=1;|pattern|0|0b25494e36ba91472bd4589c17690d2878726b89e3ae9a54f1abc534bc3645cb9b88dc0ccbed7d0efeee510f5f|cfe97b6b12df3fdb|00000000000213de|-
partial_one|5|3|shadow=1,0.5;|pattern|0|0b25494e36ba91472bd4589c17690d2878726b89e3ae9a54f1abc534bc3645cb9b88dc0ccbed7d0efeee510f5f|cfe97b6b12df3fdb|00000000000213de|-
empty_radius|5|3|shadow=1,,0.5,0.5;|pattern|0|0e3161573cd19d4d2ed4589c1a770e297d766a89e3ac9850ef9cbb34bc3639c8957cd900bce85600feeb69137b|a13825f00d062263|0000000000020b91|-
empty_shadow|5|3|shadow=1,0.5,,0.5;|pattern|0|0b25494e36ba91472bd4589c17690d2878726b89e3ae9a54f1abc534bc3645cb9b88dc0ccbed7d0efeee510f5f|cfe97b6b12df3fdb|00000000000213de|-
zero_highlight|5|3|shadow=1,0.5,0.5,0;|pattern|0|0c28505339c6974a2dd4589c186e0d297c766b89e3ae9a54f1abc534bc3645cb9b88dc0ccbed7d0efeee550f63|2a5ae63089748956|0000000000021708|-
trailing_empty|5|3|shadow=1,0.5,0.5,0.5,;|pattern|0|0c28505339c6974a2dd4589c186e0d297c766b89e3ae9a54f1abc534bc3645cb9b88dc0ccbed7d0efeee550f63|2a5ae63089748956|0000000000021708|-
clamp_high_low|5|3|shadow=1,0.5,2,-1;|pattern|0|0d2c58583dd29f4d2fd4589c19740e2b817a6b89e3ae9a54f1abc534bc3645cb9b88dc0ccbed7d0efeee591069|f84d6b4753a8e52b|0000000000021b0e|-
clamp_low_high|5|3|shadow=1,0.5,-1,2;|pattern|0|0b25494e36ba91472bd4589c17690d2878726b89e3ae9a54f1abc534bc3645cb9b88dc0ccbed7d0efeee510f5f|cfe97b6b12df3fdb|00000000000213de|-
round_128_5|5|3|shadow=1,0,0.501953125,0;|rounding|0|05111f2d5a87ff160170000000a6000101011a34426a5f55ffffff00cc00606060101c2a000000c8b496290d89|2431d96459caa659|0000000000014b10|-
round_129_5|5|3|shadow=1,0,0.505859375,0;|rounding|0|05111f2d5a87ff160171000000a6000101011a35426a5f55ffffff00cc00606060111c2a000000c8b496290d8a|97ff2da0f1e8f0d1|0000000000014b7d|-
highlight_round_129_5|5|3|shadow=1,0,0,0.505859375;|rounding|0|040c16285078ff140150000000a000010101142832645a50ffffff00cc005a5a5a0c141e000000c1aa881e0a64|dfcaf87b493ec2ac|0000000000013119|-
low_weight_tie|5|3|shadow=1,0,0.001953125,0;|rounding|0|040c16285078ff140150000000a000010101142832645a50ffffff00cc005a5a5a0c141e000000c8b4961e0a64|6eeb77e5dba03e55|0000000000013617|-
radius_negative|5|3|shadow=1,-2,0.75,0.75;|pattern|0|10376d5c40dca35030d4589c1b7f0f2a7f796a88e3ab974eee94b533bc3533c69176d700b4e54300feea751589|b44a0f46e10051c9|00000000000208d8|-
radius_unclamped|5|3|shadow=1,2.5,0.75,0.75;|pattern|0|0d2c58583dd4a14f30d4589c1a770e2b827b6b89e3ae9a54f1abc534bc3645cb9b88dc0ccbed7d0efeee5f1170|3f8b58d9d8c017a6|0000000000021e04|-
radius_nan|5|3|shadow=1,nan,0.75,0.75;|pattern|0|10376d5c40dca35030d4589c1b7f0f2a7f796a88e3ab974eee94b533bc3533c69176d700b4e54300feea751589|b44a0f46e10051c9|00000000000208d8|-
radius_inf|5|3|shadow=1,inf,0.75,0.75;|pattern|0|10376d6848f9bb5b37d4589c1f8e1130918a6b89e3ae9a54f1abc534bc3645cb9b88dc0ccbed7d0efeee77168c|f569d13b4028ca9b|0000000000022ee3|-
shadow_nan|5|3|shadow=1,0.5,nan,0.75;|pattern|1|0b25494e36ba91472bd4589c17690d2878726b89e3ae9a54f1abc534bc3645cb9b88dc0ccbed7d0efeee510f5f|cfe97b6b12df3fdb|00000000000213de|-
shadow_inf|5|3|shadow=1,0.5,inf,0.75;|pattern|0|0d2c58583dd29f4d2fd4589c19740e2b817a6b89e3ae9a54f1abc534bc3645cb9b88dc0ccbed7d0efeee591069|f84d6b4753a8e52b|0000000000021b0e|-
shadow_negative_inf|5|3|shadow=1,0.5,-inf,0.75;|pattern|0|0b25494e36ba91472bd4589c17690d2878726b89e3ae9a54f1abc534bc3645cb9b88dc0ccbed7d0efeee510f5f|cfe97b6b12df3fdb|00000000000213de|-
highlight_inf|5|3|shadow=1,0.5,0.75,inf;|pattern|0|0c2a54553bcc9b4b2ed4589c18710e2a7f786b89e3ae9a54f1abc534bc3645cb9b88dc0ccbed7d0efeee571066|573f2dcd863a4682|0000000000021924|-
invalid_radius|5|3|shadow=1,nope,0.75,0.75;|pattern|1|0b25494e36ba91472bd4589c17690d2878726b89e3ae9a54f1abc534bc3645cb9b88dc0ccbed7d0efeee510f5f|cfe97b6b12df3fdb|00000000000213de|-
invalid_shadow|5|3|shadow=1,0.5,nope,0.75;|pattern|1|0b25494e36ba91472bd4589c17690d2878726b89e3ae9a54f1abc534bc3645cb9b88dc0ccbed7d0efeee510f5f|cfe97b6b12df3fdb|00000000000213de|-
invalid_highlight|5|3|shadow=1,0.5,0.75,nope;|pattern|1|0b25494e36ba91472bd4589c17690d2878726b89e3ae9a54f1abc534bc3645cb9b88dc0ccbed7d0efeee510f5f|cfe97b6b12df3fdb|00000000000213de|-
overarity|5|3|shadow=1,0.5,0.5,0.5,0.25;|pattern|1|0b25494e36ba91472bd4589c17690d2878726b89e3ae9a54f1abc534bc3645cb9b88dc0ccbed7d0efeee510f5f|cfe97b6b12df3fdb|00000000000213de|-
luma_edges|5|3|shadow=1,0.75,0.5,0.5;|luma_edges|0|000000920000ff000000cc0000cc0100cb0200cb0300cb0400cb0500cb06ffffff808080696969161616210b71|88fa38edc4356adb|000000000001632b|-
one_by_n|1|7|shadow=1,1.5,0.75,0.5;|pattern|0|0d2e5b2b837d45cb9b7022e07f71ed9cc416ce1946|f1a1e3145e6f87e7|0000000000006f77|-
large_multipass|1100|300|shadow=1,3.5,0.75,0.625;|pattern|0|-|f18e1ef69a46d9f0|00003901b1447791|0,0,0c2950;0,299,ee162c;1,1,6b89e3;366,150,d515df;550,150,fb4d15;733,100,373fde;1099,0,ac2064;1099,299,8e1148
gate_contrasts|11|7|shadow=1,1.5,1,1;|gate_contrasts|0|-|69fa8daaf6c72fde|000000000028ee70|1,3,ebebeb;2,3,282828;8,3,e6e6e6;9,3,000000
shadow_weight_one|5|3|shadow=1,0,0.00390625,0;|pattern|0|0b25494e36ba91472bd4589c17690d2878726b89e3ae9a54f1abc534bc3645cb9b88dc0ccbed7d0efeee510f5f|cfe97b6b12df3fdb|00000000000213de|-
highlight_weight_one|5|3|shadow=1,0,0,0.00390625;|pattern|0|0b25494e36ba91472bd4589c17690d2878726b89e3ae9a54f1abc534bc3645cb9b88dc0ccbed7d0efeee510f5f|cfe97b6b12df3fdb|00000000000213de|-
lower_clamp_shadow|1|1|shadow=1,0,-1,0;|shadow_clamp|0|800000|2e0a921ae00e8537|0000000000000080|-
lower_clamp_highlight|1|1|shadow=1,0,0,-1;|highlight_clamp|0|ffff0a|f998011be47b576b|000000000000031b|-
"#;

pub fn alkalmaz(
    kep: &image::RgbImage,
    parameterek: &[String],
) -> Result<image::RgbImage, crate::Hiba> {
    let sugar = szam_parameter(parameterek, 0, ALAP_SUGAR)?;
    let arnyek = szam_parameter(parameterek, 1, ALAP_ARNYEK)?;
    let kiemeles = szam_parameter(parameterek, 2, ALAP_KIEMELES)?;
    let arnyek_suly = szazalek_suly(arnyek, parameterek.get(1))?;
    let kiemeles_suly = szazalek_suly(kiemeles, parameterek.get(2))?;

    if arnyek_suly < 1 && kiemeles_suly < 1 {
        return Ok(kep.clone());
    }

    let mut elmosott = kep.clone();
    for _ in 0..ELMOSASI_MENETEK {
        super::_effekt_glow::elmosas(&mut elmosott, sugar);
    }

    let mut eredmeny = kep.clone();
    for (x, y, forras) in kep.enumerate_pixels() {
        let forras_vilagossag = vilagossag(forras);
        let elmosott_vilagossag = vilagossag(elmosott.get_pixel(x, y));
        if arnyek_suly >= 1
            && forras_vilagossag < FELSZINT
            && elmosott_vilagossag < FELSZINT
        {
            let parabola = (PARABOLA_TELJES - forras_vilagossag * forras_vilagossag) >> 10;
            let helyi_suly = ((FELSZINT - elmosott_vilagossag) * arnyek_suly) >> 8;
            let kapu = (parabola * helyi_suly) >> 12;
            eredmeny.put_pixel(
                x,
                y,
                image::Rgb(std::array::from_fn(|csatorna| {
                    let ertek = i32::from(forras[csatorna]);
                    (ertek + ((kapu * ertek) >> 8)).clamp(0, 255) as u8
                })),
            );
        } else if kiemeles_suly > 0
            && forras_vilagossag > FELSZINT
            && elmosott_vilagossag > FELSZINT
        {
            let tavolsag = FEHERPONT - forras_vilagossag;
            let parabola = (PARABOLA_TELJES - tavolsag * tavolsag) >> 10;
            let helyi_suly = ((elmosott_vilagossag - FELSZINT) * kiemeles_suly) >> 8;
            let kapu = (parabola * helyi_suly) >> 12;
            eredmeny.put_pixel(
                x,
                y,
                image::Rgb(std::array::from_fn(|csatorna| {
                    let ertek = i32::from(forras[csatorna]);
                    (ertek - (((255 - ertek) * kapu) >> 8)).clamp(0, 255) as u8
                })),
            );
        }
    }
    Ok(eredmeny)
}

fn szam_parameter(
    parameterek: &[String],
    index: usize,
    alap: f64,
) -> Result<f64, crate::Hiba> {
    let Some(nyers) = parameterek.get(index) else {
        return Ok(alap);
    };
    if nyers.trim().is_empty() {
        return Ok(alap);
    }
    super::_effekt_hdr::picasapy_float(nyers).ok_or_else(|| parameter_hiba(nyers))
}

fn szazalek_suly(
    ertek: f64,
    nyers: Option<&String>,
) -> Result<i32, crate::Hiba> {
    if ertek.is_nan() {
        return Err(parameter_hiba(nyers.map_or("nan", String::as_str)));
    }
    let vagott = ertek.clamp(0.0, 1.0);
    let suly = (vagott * SZAZALEK_SZORZO).round_ties_even() as i32;
    Ok(suly.clamp(0, MAX_SULY))
}

fn vilagossag(pixel: &image::Rgb<u8>) -> i32 {
    2 * i32::from(pixel[0]) + 5 * i32::from(pixel[1]) + i32::from(pixel[2]) + 4
}

fn parameter_hiba(ok: &str) -> crate::Hiba {
    crate::Hiba::HibasParameter {
        effekt: NEV.to_owned(),
        ok: ok.to_owned(),
    }
}

#[cfg(test)]
mod tesztek {
    use super::{alkalmaz, PICASAPY_ELVARASOK};
    use image::{Rgb, RgbImage};

    fn hex_nibble(bajt: u8) -> u8 {
        match bajt {
            b'0'..=b'9' => bajt - b'0',
            b'a'..=b'f' => bajt - b'a' + 10,
            b'A'..=b'F' => bajt - b'A' + 10,
            _ => 0,
        }
    }

    fn hex(adat: &str) -> Vec<u8> {
        adat.as_bytes()
            .chunks(2)
            .map(|par| {
                let also = par.get(1).copied().map(hex_nibble).unwrap_or_default();
                (hex_nibble(par[0]) << 4) | also
            })
            .collect()
    }

    fn meres_sor(nev: &str) -> Vec<&'static str> {
        PICASAPY_ELVARASOK
            .lines()
            .filter(|sor| !sor.is_empty())
            .map(|sor| sor.split('|').collect::<Vec<_>>())
            .find(|mezok| mezok.first().copied() == Some(nev))
            .unwrap_or_default()
    }

    fn szam(szoveg: &str) -> u32 {
        szoveg.parse::<u32>().unwrap_or_default()
    }

    fn rgb_kep(szelesseg: u32, magassag: u32, pixelek: Vec<u8>) -> RgbImage {
        RgbImage::from_raw(szelesseg, magassag, pixelek).unwrap_or_default()
    }

    fn kep(minta: &str, szelesseg: u32, magassag: u32) -> RgbImage {
        let pixelek: Vec<u8> = if minta == "shadow_clamp" {
            vec![128, 0, 0]
        } else if minta == "highlight_clamp" {
            vec![255, 255, 10]
        } else if minta == "rounding" {
            [
                [4, 12, 22], [40, 80, 120], [255, 20, 1], [80, 0, 0], [0, 160, 0],
                [1, 1, 1], [20, 40, 50], [100, 90, 80], [255, 255, 255], [0, 204, 0],
                [90, 90, 90], [12, 20, 30], [0, 0, 0], [200, 180, 150], [30, 10, 100],
            ]
            .into_iter()
            .flatten()
            .collect()
        } else if minta == "luma_edges" {
            [
                [0, 0, 0], [127, 0, 0], [255, 0, 0], [0, 204, 0], [0, 204, 1],
                [0, 203, 2], [0, 203, 3], [0, 203, 4], [0, 203, 5], [0, 203, 6],
                [255, 255, 255], [128, 128, 128], [100, 100, 100], [20, 20, 20], [30, 10, 100],
            ]
            .into_iter()
            .flatten()
            .collect()
        } else if minta == "gate_contrasts" {
            let mut pixelek = Vec::with_capacity((szelesseg * magassag * 3) as usize);
            for y in 0..magassag {
                for x in 0..szelesseg {
                    let mut pixel = if x < 5 { [240, 240, 240] } else { [0, 0, 0] };
                    if (x, y) == (2, 3) {
                        pixel = [40, 40, 40];
                    } else if (x, y) == (8, 3) {
                        pixel = [230, 230, 230];
                    }
                    pixelek.extend_from_slice(&pixel);
                }
            }
            pixelek
        } else {
            let mut pixelek = Vec::with_capacity((szelesseg * magassag * 3) as usize);
            for y in 0..magassag {
                for x in 0..szelesseg {
                    pixelek.extend_from_slice(&[
                        ((67 * x + 29 * y + 11) % 256) as u8,
                        ((17 * x + 83 * y + 37) % 256) as u8,
                        ((113 * x + 41 * y + 73) % 256) as u8,
                    ]);
                }
            }
            pixelek
        };
        rgb_kep(szelesseg, magassag, pixelek)
    }

    fn hash(kep: &RgbImage) -> (u64, u64) {
        let mut fnv = 0xcbf29ce484222325_u64;
        let mut sulyozott = 0_u64;
        for (index, bajt) in kep.as_raw().iter().copied().enumerate() {
            fnv = (fnv ^ u64::from(bajt)).wrapping_mul(0x100000001b3);
            sulyozott = sulyozott.wrapping_add((index as u64 + 1) * u64::from(bajt));
        }
        (fnv, sulyozott)
    }

    #[test]
    fn shadow_picasapy_teljes_lanc_meresi_tablaja_egyezik() {
        for sor in PICASAPY_ELVARASOK.lines().filter(|sor| !sor.is_empty()) {
            let mezok: Vec<_> = sor.split('|').collect();
            let nev = mezok[0];
            let szelesseg = szam(mezok[1]);
            let magassag = szam(mezok[2]);
            let bemenet = kep(mezok[4], szelesseg, magassag);
            let eredmeny = crate::alkalmaz(mezok[3], &bemenet)
                .unwrap_or_else(|_| RgbImage::new(szelesseg, magassag));
            assert_eq!(eredmeny.dimensions(), bemenet.dimensions(), "{nev}: méret");

            if mezok[6] != "-" {
                assert_eq!(eredmeny.as_raw(), &hex(mezok[6]), "{nev}: teljes képponttábla");
            }
            let (fnv, sulyozott) = hash(&eredmeny);
            assert_eq!(format!("{fnv:016x}"), mezok[7], "{nev}: FNV-képösszeg");
            assert_eq!(format!("{sulyozott:016x}"), mezok[8], "{nev}: súlyozott képösszeg");

            if mezok[9] != "-" {
                for pont in mezok[9].split(';') {
                    let mut adatok = pont.split(',');
                    let x = szam(adatok.next().unwrap_or_default());
                    let y = szam(adatok.next().unwrap_or_default());
                    let vart = hex(adatok.next().unwrap_or_default());
                    assert_eq!(eredmeny.get_pixel(x, y).0.as_slice(), vart, "{nev}: ({x},{y})");
                }
            }
        }
    }

    #[test]
    fn shadow_ures_es_hianyzo_csuszka_alapertelmezesei_megfelelnek_a_meresnek() {
        let alap = kep("pattern", 5, 3);
        let alap_parameterek: Vec<String> = Vec::new();
        assert_eq!(alkalmaz(&alap, &alap_parameterek), Ok(alap.clone()));

        let ures_sugar = vec![String::new(), "0.5".to_owned(), "0.5".to_owned()];
        let meres = meres_sor("empty_radius");
        assert_eq!(alkalmaz(&alap, &ures_sugar), Ok(rgb_kep(5, 3, hex(meres[6]))));

        let hianyzo_kiemeles = vec!["0.5".to_owned(), "0.5".to_owned()];
        let meres = meres_sor("zero_highlight");
        assert_eq!(alkalmaz(&alap, &hianyzo_kiemeles), Ok(rgb_kep(5, 3, hex(meres[6]))));

        let ures_arnyek = vec!["0.5".to_owned(), String::new(), "0.5".to_owned()];
        let meres = meres_sor("empty_shadow");
        assert_eq!(alkalmaz(&alap, &ures_arnyek), Ok(rgb_kep(5, 3, hex(meres[6]))));
    }

    #[test]
    fn shadow_nem_szam_parametere_hibat_ad_es_a_lanc_kihagyja() {
        let kep = RgbImage::from_pixel(1, 1, Rgb([81, 139, 204]));
        for parameterek in [
            vec!["nope".to_owned(), "0.5".to_owned(), "0.5".to_owned()],
            vec!["0.5".to_owned(), "nope".to_owned(), "0.5".to_owned()],
            vec!["0.5".to_owned(), "0.5".to_owned(), "nope".to_owned()],
        ] {
            assert!(matches!(alkalmaz(&kep, &parameterek), Err(crate::Hiba::HibasParameter { .. })));
        }
        assert_eq!(crate::alkalmaz("shadow=1,0.5,nope,0.5;", &kep), Ok(kep));
    }
}
