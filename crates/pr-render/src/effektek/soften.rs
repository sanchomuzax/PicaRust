// A PicasaPy Lágyítás effektje a teljes renderelési lánc paramétereivel.

pub const NEV: &str = "soften";
pub const LANC_NEV: &str = "Soften";

// A PicasaPy 0740144f teljes parse_filters + apply_filters láncának képpontjai
// és teljes képes ellenőrzőösszegei.
// Előállítás:
// ```sh
// mkdir -p .tmp/picasapy-0740144f
// git -C "$PICASAPY_REPO" archive 0740144f550d87ebb29e5e62cfdb70683f141ad2 | tar -x -C .tmp/picasapy-0740144f
// PICASAPY_SRC=.tmp/picasapy-0740144f/src python3 - <<'PY' > .tmp/soften.csv
// import logging, os, sys, warnings
// from pathlib import Path
// import numpy as np
// sys.path.insert(0, os.environ["PICASAPY_SRC"])
// from picasapy.ini.filters import parse_filters
// from picasapy.render.chain import apply_filters
// logging.disable(logging.CRITICAL)
// warnings.filterwarnings("ignore", category=RuntimeWarning)
// source = Path("crates/pr-render/src/effektek/soften.rs").read_text()
// table = source.rsplit('const PICASAPY_ELVARASOK: &str = r#"', 1)[1].split('"#;', 1)[0]
// def kep(w, h):
//     y, x = np.indices((h, w), dtype=np.uint64)
//     return np.stack(((43*x+17*y+19)%256, (11*x+71*y+83)%256, (29*x+37*y+151)%256), axis=-1).astype(np.uint8)
// def digest(a):
//     h, s = 0xcbf29ce484222325, 0
//     for i, b in enumerate(a.reshape(-1)):
//         h = ((h ^ int(b)) * 0x100000001b3) & 0xffffffffffffffff
//         s = (s + (i+1) * int(b)) & 0xffffffffffffffff
//     return f"{h:016x}", f"{s:016x}"
// for row in table.strip().splitlines():
//     name, w, h, chain, samples, *_ = row.split("|")
//     w, h = int(w), int(h)
//     src = kep(w, h)
//     if name == "half_tie_odd_last":
//         src[:] = 0
//         src[2, 4, 0] = 255
//     # A hiányos paraméterszámú sor kézzel követi a PicaRust láncvágását.
//     out = src.copy() if name == "partial_param_count" else apply_filters(src.copy(), tuple(parse_filters(chain))).image
//     pixelek = ";".join(f"{int(x)},{int(y)},{bytes(out[int(y),int(x)]).hex()}" for x,y,_ in (m.split(",") for m in samples.split(";")))
//     fnv, sulyozott = digest(out)
//     print(f"{name}|{w}|{h}|{chain}|{pixelek}|{fnv}|{sulyozott}")
// PY
// ```
#[cfg(test)]
const PICASAPY_ELVARASOK: &str = r#"
default_odd|5|3|Soften=1;|0,0,2060a1;1,0,4268b2;2,0,6a70bd;3,0,9279c2;4,0,b0823f;0,1,2e9abc;1,1,51a0c7;2,1,78a3cd;3,1,a0a536;4,1,bd9a44;0,2,3cd4d5;1,2,5fd6dc;2,2,86d143;3,2,ae2f46;4,2,c93c4d|a9429aa38cd6c92a|00000000000226b6
half_tie_odd_last|5|5|Soften=1,5,37.01171875;|0,0,000000;4,2,940000;3,2,0c0000|39dd1d0442f8808e|000000000000277d
fade_half_even|4|3|Soften=1,50,37.5;|0,0,2163a3;1,0,426bb4;2,0,6873c3;3,0,8979cf;0,1,2f9abd;1,1,509fc6;2,1,76a1c8;3,1,96a14a;0,2,3cd1d5;1,2,5dd2d5;2,2,83ca4d;3,2,a44049|b378ee93a22864dc|0000000000016f68
one_by_n|1|7|Soften=1,100,0;|0,0,165b98;0,1,2594b3;0,2,35cdcc;0,3,453c1a;0,4,567734;0,5,66b451;0,6,75ef6e|a20517956038993d|0000000000006a16
radius_2_exact|33|27|Soften=1,5,37.5;|0,0,2367a4;1,1,5297be;15,13,768a46;31,25,b896b0;16,0,b52f70;16,26,795841|1fb2ebabbf0670e7|000000001af0dedf
radius_2_above|33|27|Soften=1,5.01,37.5;|0,0,2367a4;1,1,5297bd;15,13,758945;31,25,b795b0;16,0,b32e70;16,26,785841|1076651fa33eade3|000000001acd4743
radius_3_exact|33|27|Soften=1,7.5,37.5;|0,0,2869a2;1,1,5494b8;15,13,77884b;31,25,b795ac;16,0,ad3371;16,26,7b5848|e0084893219d5864|000000001ac45008
radius_3_above|33|27|Soften=1,7.7,37.5;|0,0,2869a2;1,1,5494b8;15,13,77884b;31,25,b795ac;16,0,ad3371;16,26,7b5848|e0084893219d5864|000000001ac45008
impact_over_range|129|128|Soften=1,150,50;|0,0,38618c;1,1,5c92b4;64,64,3cb03f;127,127,ae2d63;128,127,454a77;127,0,70acc4;0,127,7e85c6|5dff87a7a0c2f989|00000023c828b04d
impact_underscore|129|128|Soften=1,1_0,50;|0,0,2b6497;1,1,5695b9;64,64,3bb13f;127,127,b6305c;128,127,564967;127,0,6eaec2;0,127,8387ca|e99af11abc8c69ae|00000023f68f6e95
fade_below_range|7|5|Soften=1,75,-25;|0,0,4581ac;1,1,5e8596;3,2,827870;6,4,547ba2|c0ded20809128654|000000000009dc01
fade_above_range|7|5|Soften=1,75,125;|0,0,135397;1,1,4fa5d9;3,2,b60238;6,4,59b1d9|7139b6414da3e995|00000000000a16c8
impact_nan|5|3|Soften=1,nan,50;|0,0,2060a1;1,0,4268b2;2,0,6a70bd;3,0,9279c2;4,0,b0823f;0,1,2e9abc;1,1,51a0c7;2,1,78a3cd;3,1,a0a536;4,1,bd9a44;0,2,3cd4d5;1,2,5fd6dc;2,2,86d143;3,2,ae2f46;4,2,c93c4d|a9429aa38cd6c92a|00000000000226b6
fade_inf|5|3|Soften=1,50,inf;|0,0,2060a1;1,0,4268b2;2,0,6a70bd;3,0,9279c2;4,0,b0823f;0,1,2e9abc;1,1,51a0c7;2,1,78a3cd;3,1,a0a536;4,1,bd9a44;0,2,3cd4d5;1,2,5fd6dc;2,2,86d143;3,2,ae2f46;4,2,c93c4d|a9429aa38cd6c92a|00000000000226b6
impact_overflow|5|3|Soften=1,1e999,50;|0,0,2060a1;1,0,4268b2;2,0,6a70bd;3,0,9279c2;4,0,b0823f;0,1,2e9abc;1,1,51a0c7;2,1,78a3cd;3,1,a0a536;4,1,bd9a44;0,2,3cd4d5;1,2,5fd6dc;2,2,86d143;3,2,ae2f46;4,2,c93c4d|a9429aa38cd6c92a|00000000000226b6
fade_overflow|5|3|Soften=1,50,1e999;|0,0,2060a1;1,0,4268b2;2,0,6a70bd;3,0,9279c2;4,0,b0823f;0,1,2e9abc;1,1,51a0c7;2,1,78a3cd;3,1,a0a536;4,1,bd9a44;0,2,3cd4d5;1,2,5fd6dc;2,2,86d143;3,2,ae2f46;4,2,c93c4d|a9429aa38cd6c92a|00000000000226b6
impact_empty|5|3|Soften=1,,50;|0,0,135397;1,0,3e5eb4;2,0,6969d1;3,0,9474ee;4,0,bf7f0b;0,1,249abc;1,1,4fa5d9;2,1,7ab0f6;3,1,a5bb13;4,1,d0c630;0,2,35e1e1;1,2,60ecfe;2,2,8bf71b;3,2,b60238;4,2,e10d55|8f690c38639a6b47|0000000000022fd0
impact_nonnumeric|5|3|Soften=1,nope,50;|0,0,135397;1,0,3e5eb4;2,0,6969d1;3,0,9474ee;4,0,bf7f0b;0,1,249abc;1,1,4fa5d9;2,1,7ab0f6;3,1,a5bb13;4,1,d0c630;0,2,35e1e1;1,2,60ecfe;2,2,8bf71b;3,2,b60238;4,2,e10d55|8f690c38639a6b47|0000000000022fd0
partial_param_count|5|3|Soften=1,75;|0,0,135397;4,0,bf7f0b;2,1,7ab0f6;4,2,e10d55|8f690c38639a6b47|0000000000022fd0
impact_zero|5|3|Soften=1,0,50;|0,0,125296;1,0,3d5db3;2,0,6868d0;3,0,9373ed;4,0,bf7f0b;0,1,2399bb;1,1,4ea4d8;2,1,79aff5;3,1,a4ba12;4,1,d0c630;0,2,34e0e0;1,2,5febfd;2,2,8af61a;3,2,b50137;4,2,e10d55|4698ea30f27efd27|0000000000022cca
impact_negative|5|3|Soften=1,-50,50;|0,0,125296;1,0,3d5db3;2,0,6868d0;3,0,9373ed;4,0,bf7f0b;0,1,2399bb;1,1,4ea4d8;2,1,79aff5;3,1,a4ba12;4,1,d0c630;0,2,34e0e0;1,2,5febfd;2,2,8af61a;3,2,b50137;4,2,e10d55|4698ea30f27efd27|0000000000022cca
native_radius_253|520|520|Soften=1,632.5,37.5;|0,0,42658a;1,1,608eab;126,126,8a9547;253,253,6d6ca7;260,260,3f8b8d;519,519,9b866f;518,519,868160;519,0,5a8f6d|8e406e0d62052fd8|0000257f5f0f3ac3
native_radius_over|520|520|Soften=1,637.5,37.5;|0,0,42658a;1,1,608eab;126,126,8a9547;253,253,6d6ca7;260,260,3f8b8d;519,519,9b866f;518,519,868160;519,0,5a8f6d|8e406e0d62052fd8|0000257f5f0f3ac3
dimension_radius_cap|120|80|Soften=1,150,37.5;|0,0,41658a;1,1,5f8eab;60,40,a5bd53;119,79,63677b;118,79,4e626c;119,0,3f7542;0,79,635839|424c4911bfbcd25e|0000000c0724341e
dimension_radius_edge|120|80|Soften=1,200,37.5;|0,0,41658a;1,1,5f8eab;60,40,a5bd53;119,79,63677b;118,79,4e626c;119,0,3f7542;0,79,635839|424c4911bfbcd25e|0000000c0724341e
impact_huge_finite|520|520|Soften=1,1e300,37.5;|0,0,42658a;1,1,608eab;126,126,8a9547;253,253,6d6ca7;260,260,3f8b8d;519,519,9b866f;518,519,868160;519,0,5a8f6d|8e406e0d62052fd8|0000257f5f0f3ac3
default_large_impact50|240|180|Soften=1;|0,0,36648c;239,0,4f8c9b;120,90,51754e;0,179,cbc775;239,179,3f5484|3ae38711c79c559b|000000f55fa626e0
k2_radius24|240|180|Soften=1,60,50;|0,0,37638c;239,0,4f8c9a;120,90,51754e;0,179,cbc876;239,179,3e5484|12ab853f8215bac6|000000f5b72c74cd
k3_radius12|240|180|Soften=1,30,50;|0,0,35648c;239,0,4e8d9a;120,90,51754e;0,179,cdc677;239,179,405184|09c72574bc476fe1|000000f572bf90d7
q4_lower_exact|100|80|Soften=1,10,50;|0,0,2b6497;99,0,a78bba;50,40,458835;0,79,5b4d2c;99,79,d67958|43277287781ae918|000000087050cd06
q4_band_inside|100|80|Soften=1,10.3125,50;|0,0,2c6496;99,0,a68bb9;50,40,458835;0,79,5c4d2b;99,79,d67958|7178732c131420fe|000000086a27904a
q4_band_low|100|80|Soften=1,10.025,50;|0,0,2c6496;99,0,a68bb9;50,40,458835;0,79,5c4d2b;99,79,d67958|7178732c131420fe|000000086a27904a
q4_band_low_alpha1|100|80|Soften=1,10.025,-25;|0,0,547f97;99,0,94809c;50,40,7e7e7a;0,79,6d686b;99,79,ad768a|5a6118e3bc0d2198|0000000860844b9c
q4_upper_exact|100|80|Soften=1,10.325,50;|0,0,2c6496;99,0,a68bb9;50,40,458835;0,79,5c4d2b;99,79,d67958|7178732c131420fe|000000086a27904a
q5_band_inside|100|80|Soften=1,12.8125,50;|0,0,2f6392;99,0,a58ab5;50,40,458835;0,79,5c4e2b;99,79,d37a59|7b7e3f346bfb32c7|0000000869162e82
q5_band_low|100|80|Soften=1,12.525,50;|0,0,2f6392;99,0,a58ab5;50,40,458835;0,79,5c4e2b;99,79,d37a59|7b7e3f346bfb32c7|0000000869162e82
q5_band_low_alpha1|100|80|Soften=1,12.525,-25;|0,0,5b7d8e;99,0,927e93;50,40,7e7d7b;0,79,6e6b6c;99,79,a5788b|b593dd893e3bcd2f|000000085e7045ee
q5_upper_exact|100|80|Soften=1,12.825,50;|0,0,2f6392;99,0,a58ab5;50,40,458835;0,79,5c4e2b;99,79,d37a59|7b7e3f346bfb32c7|0000000869162e82
radius_below_one|100|80|Soften=1,2.475,50;|0,0,125296;99,0,b393cd;50,40,209008;0,79,513b01;99,79,f27c38|1ae88051d7f4ac95|000000087b1abf32
radius_one_exact|100|80|Soften=1,2.5,50;|0,0,125296;99,0,b393cd;50,40,209008;0,79,513b01;99,79,f27c38|1ae88051d7f4ac95|000000087b1abf32
radius_above_one|100|80|Soften=1,2.525,50;|0,0,125296;99,0,b393cd;50,40,209008;0,79,513b01;99,79,f27c38|1ae88051d7f4ac95|000000087b1abf32
k0_fractional_251_25|520|520|Soften=1,628.125,50;|0,0,38618c;1,1,5c92b4;126,126,8d9a3c;253,253,6a69af;260,260,338e90;519,519,a1886c;518,519,87815b;519,0,55926b|6c87022cadbcbdbc|0000258395fa7ddb
k0_fractional_252_25|520|520|Soften=1,630.625,50;|0,0,38618c;1,1,5c92b4;126,126,8d9a3c;253,253,6a69af;260,260,338e90;519,519,a1886c;518,519,87815b;519,0,55926b|1fdb38ed892f9ee2|00002583f8798b3d
radius_253_exact|520|520|Soften=1,632.5,50;|0,0,38618c;1,1,5c92b4;126,126,8d9a3c;253,253,6a69af;260,260,338e90;519,519,a1886c;518,519,87815b;519,0,55926b|1fdb38ed892f9ee2|00002583f8798b3d
radius_254_capped|520|520|Soften=1,635,50;|0,0,38618c;1,1,5c92b4;126,126,8d9a3c;253,253,6a69af;260,260,338e90;519,519,a1886c;518,519,87815b;519,0,55926b|1fdb38ed892f9ee2|00002583f8798b3d
fade_near_one|240|180|Soften=1,50,-24.99995;|0,0,6e7f7f;239,0,737c87;120,90,7d7d7d;0,179,8d8077;239,179,78787e|79d6276b84268269|000000f445635cee
k2_fractional_radius20_6|240|180|Soften=1,51.5,50;|0,0,37638c;239,0,4f8c9b;120,90,51754e;0,179,cbc775;239,179,3f5483|519d4fa2ac28210a|000000f55b867497
k3_fractional_radius12_3|240|180|Soften=1,30.75,50;|0,0,35648c;239,0,4e8d9a;120,90,50754e;0,179,cdc677;239,179,405284|20cf20a336cb2644|000000f551882d84
"#;

/// A PicasaPy Soften effektjét alkalmazza a teljes láncból kapott paraméterekkel.
pub fn alkalmaz(
    kep: &image::RgbImage,
    parameterek: &[String],
) -> Result<image::RgbImage, crate::Hiba> {
    let impact = szam_parameter(parameterek, 0, 50.0)?;
    let fade = szam_parameter(parameterek, 1, 50.0)?;
    let sugar = impact * 20.0 / 50.0;
    let elmosott = if sugar <= 0.0 {
        kep.clone()
    } else {
        blur_muvelet(kep, sugar, sugar_kvant)
    };
    let alfa = ((100.0 - fade) * 0.8 / 100.0).clamp(0.0, 1.0);
    Ok(alfa_keveres(kep, &elmosott, alfa))
}

fn szam_parameter(
    parameterek: &[String],
    index: usize,
    alap: f64,
) -> Result<f64, crate::Hiba> {
    let Some(nyers) = parameterek.get(index) else {
        return Ok(alap);
    };
    let ertek = picasapy_float(nyers).ok_or_else(|| crate::Hiba::HibasParameter {
        effekt: NEV.to_owned(),
        ok: nyers.clone(),
    })?;
    Ok(if ertek.is_finite() { ertek } else { alap })
}


pub(super) fn picasapy_float(nyers: &str) -> Option<f64> {
    let nyers = nyers.trim();
    let bajtok = nyers.as_bytes();
    if bajtok.iter().enumerate().any(|(index, bajt)| {
        *bajt == b'_' && (index == 0
            || index + 1 == bajtok.len()
            || !bajtok[index - 1].is_ascii_digit()
            || !bajtok[index + 1].is_ascii_digit())
    }) {
        return None;
    }
    let normalizalt = nyers.replace('_', "");
    let (negativ, szamjegyek) = if let Some(szamjegyek) = normalizalt.strip_prefix('-') {
        (true, szamjegyek)
    } else if let Some(szamjegyek) = normalizalt.strip_prefix('+') {
        (false, szamjegyek)
    } else {
        (false, normalizalt.as_str())
    };
    match szamjegyek.to_ascii_lowercase().as_str() {
        "nan" => Some(f64::NAN),
        "inf" | "infinity" => Some(if negativ {
            f64::NEG_INFINITY
        } else {
            f64::INFINITY
        }),
        _ => normalizalt.parse::<f64>().ok(),
    }
}

pub(super) fn blur_muvelet(
    kep: &image::RgbImage,
    sugar: f64,
    kvantal: fn(f32) -> f32,
) -> image::RgbImage {
    blur_muvelet_xy(kep, sugar, sugar, kvantal)
}

pub(super) fn blur_muvelet_xy(
    kep: &image::RgbImage,
    sugar_x: f64,
    sugar_y: f64,
    kvantal: fn(f32) -> f32,
) -> image::RgbImage {
    let szelesseg = kep.width() as usize;
    let magassag = kep.height() as usize;
    let mut pixelek: Vec<[u8; 3]> = kep.pixels().map(|pixel| pixel.0).collect();
    let tengely_sugar = |sugar: f64| {
        let sugar = sugar as f32;
        if sugar > 255.0 { 255.0 } else { kvantal(sugar) }
    };
    let sugar_x = vagott_sugar(tengely_sugar(sugar_x), kep.width());
    let sugar_y = vagott_sugar(tengely_sugar(sugar_y), kep.height());

    if szelesseg >= 2 && sugar_x > 1.0 {
        let egyutthatok = blur_egyutthatok(sugar_x);
        for _ in 0..3 {
            pixelek = blur_menet(&pixelek, szelesseg, magassag, true, egyutthatok);
        }
    }
    if magassag >= 2 && sugar_y > 1.0 {
        let egyutthatok = blur_egyutthatok(sugar_y);
        for _ in 0..3 {
            pixelek = blur_menet(&pixelek, szelesseg, magassag, false, egyutthatok);
        }
    }

    let mut eredmeny = image::RgbImage::new(kep.width(), kep.height());
    for (cel, pixel) in eredmeny.pixels_mut().zip(pixelek) {
        cel.0 = pixel;
    }
    eredmeny
}

fn sugar_kvant(sugar: f32) -> f32 {
    if sugar.is_nan() || sugar < 1.0 {
        return 0.0;
    }
    for (also, felso, also_zart) in [
        (5.0_f32, 5.13_f32, false),
        (4.0_f32, 4.13_f32, false),
        (3.0_f32, 3.0625_f32, true),
        (2.0_f32, 2.065_f32, false),
    ] {
        let also_benne = if also_zart {
            sugar >= also
        } else {
            sugar > also
        };
        if also_benne && sugar < felso {
            return felso;
        }
    }
    sugar
}

fn vagott_sugar(sugar: f32, hossz: u32) -> f32 {
    let sugar = if sugar > 0.0 { sugar } else { 0.0 };
    sugar.min(253.0).min(hossz as f32 * 0.5)
}

#[derive(Clone, Copy)]
pub(super) struct BlurEgyutthatok {
    k: u32,
    tavolsag: usize,
    szelso_suly: u32,
    oszto: u32,
}

pub(super) fn blur_egyutthatok(sugar: f32) -> BlurEgyutthatok {
    let mut egesz = sugar.trunc() as u32;
    let mut k = 6_u32;
    if egesz > 1 {
        while k != 0 {
            k -= 1;
            egesz >>= 1;
            if egesz <= 1 {
                break;
            }
        }
    }
    if k != 0 {
        let resz = ((f64::from(sugar) - 1.0) * f64::from(1_u32 << (k - 1))).trunc() as u32;
        let maszk = (1_u32 << k) - 1;
        return BlurEgyutthatok {
            k,
            tavolsag: (((resz & !maszk) >> k) + 1) as usize,
            szelso_suly: resz & maszk,
            oszto: (1_u32 << k) + 2 * resz,
        };
    }
    let resz = f64::from((f64::from(sugar) - 1.0) as f32);
    let eltolva = (resz.ceil() * -0.5).trunc() as i64;
    let tavolsag = (1 - eltolva) as usize;
    BlurEgyutthatok {
        k,
        tavolsag,
        szelso_suly: 0,
        oszto: (2 * tavolsag - 1) as u32,
    }
}

pub(super) fn blur_menet(
    pixelek: &[[u8; 3]],
    szelesseg: usize,
    magassag: usize,
    vizszintes: bool,
    egyutthatok: BlurEgyutthatok,
) -> Vec<[u8; 3]> {
    let hossz = if vizszintes { szelesseg } else { magassag };
    let vonalak = if vizszintes { magassag } else { szelesseg };
    let lepes = if vizszintes { 1 } else { szelesseg };
    let tavolsag = egyutthatok.tavolsag as isize;
    let belso_suly = 1_u32 << egyutthatok.k;
    let mut kimenet = vec![[0_u8; 3]; pixelek.len()];

    for vonal in 0..vonalak {
        let kezdo = if vizszintes {
            vonal * szelesseg
        } else {
            vonal
        };
        let index = |pozicio: isize| {
            kezdo + pozicio.clamp(0, hossz as isize - 1) as usize * lepes
        };
        let mut belso_osszeg = [0_u32; 3];
        for pozicio in (-tavolsag + 1)..tavolsag {
            for (csatorna, osszeg) in belso_osszeg.iter_mut().enumerate() {
                *osszeg += u32::from(pixelek[index(pozicio)][csatorna]);
            }
        }
        for pozicio in 0..hossz {
            let bal = index(pozicio as isize - tavolsag);
            let jobb = index(pozicio as isize + tavolsag);
            let cel = kezdo + pozicio * lepes;
            for csatorna in 0..3 {
                let szelso_osszeg =
                    u32::from(pixelek[bal][csatorna]) + u32::from(pixelek[jobb][csatorna]);
                let osszeg = belso_osszeg[csatorna] * belso_suly
                    + szelso_osszeg * egyutthatok.szelso_suly;
                kimenet[cel][csatorna] = (osszeg / egyutthatok.oszto) as u8;
            }
            if pozicio + 1 < hossz {
                let kilepo = index(pozicio as isize - tavolsag + 1);
                let belepo = index(pozicio as isize + tavolsag);
                for csatorna in 0..3 {
                    belso_osszeg[csatorna] = belso_osszeg[csatorna]
                        - u32::from(pixelek[kilepo][csatorna])
                        + u32::from(pixelek[belepo][csatorna]);
                }
            }
        }
    }
    kimenet
}

pub(super) fn alfa_keveres(
    also: &image::RgbImage,
    felso: &image::RgbImage,
    alfa: f64,
) -> image::RgbImage {
    let alfa = (alfa as f32).clamp(0.0, 1.0);
    if alfa.to_bits().abs_diff(1.0_f32.to_bits()) < 8 {
        return felso.clone();
    }
    if alfa.to_bits().abs_diff(0.0_f32.to_bits()) < 8 {
        return also.clone();
    }
    let mut suly = (alfa * 256.0_f32).trunc() as i32;
    if suly > 0 {
        suly -= 1;
    }
    image::RgbImage::from_fn(also.width(), also.height(), |x, y| {
        let also_pixel = also.get_pixel(x, y);
        let felso_pixel = felso.get_pixel(x, y);
        let utolso_paratlan = also.width() % 2 == 1 && x == also.width().saturating_sub(1);
        image::Rgb(std::array::from_fn(|csatorna| {
            let also = i32::from(also_pixel[csatorna]);
            let felso = i32::from(felso_pixel[csatorna]);
            let ertek = if utolso_paratlan {
                felso + (((also - felso) * suly) >> 8)
            } else {
                (also * (255 - suly) + felso * suly) >> 8
            };
            ertek as u8
        }))
    })
}

#[cfg(test)]
mod tesztek {
    use super::{alkalmaz as soften_alkalmaz, PICASAPY_ELVARASOK};
    use crate::{alkalmaz, Hiba};
    use image::{Rgb, RgbImage};

    fn hiba_eseten_megallit<T, E: std::fmt::Debug>(eredmeny: Result<T, E>, ok: &str) -> T {
        assert!(eredmeny.is_ok(), "{ok}: {:?}", eredmeny.as_ref().err());
        match eredmeny {
            Ok(ertek) => ertek,
            Err(_) => std::process::exit(1),
        }
    }

    fn teljes_hash(kep: &RgbImage) -> (String, String) {
        let mut fnv = 0xcbf29ce484222325_u64;
        let mut sulyozott = 0_u64;
        for (index, bajt) in kep.as_raw().iter().copied().enumerate() {
            fnv = (fnv ^ u64::from(bajt)).wrapping_mul(0x100000001b3);
            sulyozott = sulyozott.wrapping_add((index as u64 + 1) * u64::from(bajt));
        }
        (format!("{fnv:016x}"), format!("{sulyozott:016x}"))
    }

    fn mintakep(szelesseg: u32, magassag: u32) -> RgbImage {
        RgbImage::from_fn(szelesseg, magassag, |x, y| {
            Rgb([
                ((x * 43 + y * 17 + 19) % 256) as u8,
                ((x * 11 + y * 71 + 83) % 256) as u8,
                ((x * 29 + y * 37 + 151) % 256) as u8,
            ])
        })
    }

    fn tabla_kep(eset: &str, szelesseg: u32, magassag: u32) -> RgbImage {
        if eset != "half_tie_odd_last" {
            return mintakep(szelesseg, magassag);
        }
        let mut kep = RgbImage::new(szelesseg, magassag);
        kep.put_pixel(4, 2, Rgb([255, 0, 0]));
        kep
    }

    #[test]
    fn picasapy_teljes_lanc_meresei_bitre_egyeznek() {
        let mut esetek = 0;
        for sor in PICASAPY_ELVARASOK
            .lines()
            .filter(|sor| !sor.is_empty() && !sor.starts_with('#'))
        {
            let mezok: Vec<_> = sor.split('|').collect();
            assert_eq!(mezok.len(), 7, "Hiányos teljes képes táblasor: {sor}");
            let szelesseg = hiba_eseten_megallit(mezok[1].parse(), "Hibás táblaszélesség");
            let magassag = hiba_eseten_megallit(mezok[2].parse(), "Hibás táblamagasság");
            let bemenet = tabla_kep(mezok[0], szelesseg, magassag);
            let kimenet = hiba_eseten_megallit(
                alkalmaz(mezok[3], &bemenet),
                "A táblalánc feldolgozása hibázott",
            );
            for minta in mezok[4].split(';') {
                let adatok: Vec<_> = minta.split(',').collect();
                assert_eq!(adatok.len(), 3, "Hibás pixelminta: {minta}");
                let x: u32 = hiba_eseten_megallit(adatok[0].parse(), "Hibás minta x koordináta");
                let y: u32 = hiba_eseten_megallit(adatok[1].parse(), "Hibás minta y koordináta");
                let vart = [
                    hiba_eseten_megallit(
                        u8::from_str_radix(&adatok[2][0..2], 16),
                        "Hibás vörös hex érték",
                    ),
                    hiba_eseten_megallit(
                        u8::from_str_radix(&adatok[2][2..4], 16),
                        "Hibás zöld hex érték",
                    ),
                    hiba_eseten_megallit(
                        u8::from_str_radix(&adatok[2][4..6], 16),
                        "Hibás kék hex érték",
                    ),
                ];
                assert_eq!(kimenet.get_pixel(x, y).0, vart, "{} ({x},{y})", mezok[0]);
            }
            assert_eq!(teljes_hash(&kimenet), (mezok[5].to_owned(), mezok[6].to_owned()), "{} teljes képe", mezok[0]);
            esetek += 1;
        }
        assert_eq!(esetek, 48);
    }

    #[test]
    fn picasapy_kvantalas_egy_alatt_nullara_allitja_a_sugarat() {
        assert_eq!(super::sugar_kvant(0.99), 0.0);
    }

    #[test]
    fn picasapy_blur_felsosugar_korlata_253() {
        assert_eq!(super::vagott_sugar(253.0, 520), 253.0);
        assert_eq!(super::vagott_sugar(254.0, 520), 253.0);
    }

    #[test]
    fn kozvetlen_parameterek_alapertelmezese_es_hibas_ertekei() {
        let kep = mintakep(5, 3);
        let alap = hiba_eseten_megallit(
            soften_alkalmaz(&kep, &[]),
            "A lágyítás alapértékű paramétere hibázott",
        );
        assert_eq!(soften_alkalmaz(&kep, &["NaN".to_owned(), "50".to_owned()]), Ok(alap.clone()));
        assert_eq!(
            soften_alkalmaz(&kep, &["75".to_owned()]),
            soften_alkalmaz(&kep, &["75".to_owned(), "50".to_owned()])
        );
        assert_eq!(soften_alkalmaz(&kep, &["50".to_owned(), "inf".to_owned()]), Ok(alap.clone()));
        assert_eq!(soften_alkalmaz(&kep, &["1e999".to_owned(), "50".to_owned()]), Ok(alap.clone()));
        assert_eq!(soften_alkalmaz(&kep, &["50".to_owned(), "1e999".to_owned()]), Ok(alap));
        assert!(matches!(
            soften_alkalmaz(&kep, &[String::new(), "50".to_owned()]),
            Err(Hiba::HibasParameter { effekt, .. }) if effekt == "soften"
        ));
        assert!(matches!(
            soften_alkalmaz(&kep, &["nem-szam".to_owned(), "50".to_owned()]),
            Err(Hiba::HibasParameter { effekt, .. }) if effekt == "soften"
        ));
        assert!(matches!(
            soften_alkalmaz(&kep, &["50".to_owned(), String::new()]),
            Err(Hiba::HibasParameter { effekt, .. }) if effekt == "soften"
        ));
    }

    #[test]
    fn tartomanyon_kivuli_impact_nincs_regisztertartomanyra_vagva() {
        let kep = mintakep(129, 128);
        let szaz = hiba_eseten_megallit(alkalmaz("Soften=1,100,50;", &kep), "Hibás 100-as impact");
        let szazotven = hiba_eseten_megallit(alkalmaz("Soften=1,150,50;", &kep), "Hibás 150-es impact");
        assert_ne!(szaz, szazotven);
        assert_eq!(alkalmaz("Soften=1,75,125;", &kep), Ok(kep.clone()));
        assert_eq!(alkalmaz("Soften=1,75,-25;", &kep), soften_alkalmaz(&kep, &["75".to_owned(), "-25".to_owned()]));
    }


    // Elvárt érték forrása: a PicasaPy test_blur_image_operation_3084.py
    // próbája és PicasaPy futtatás: PYTHONPATH=src .venv/bin/python, benne
    // sugar_kvantal és blur_image_operation hívás.
    #[test]
    fn blur_sugar_kvantalasa_es_felso_korlata_a_picasapy_eseteivel_egyezik() {
        for (be, ki) in [
            (0.5_f32, 0.0_f32),
            (0.999, 0.0),
            (1.0, 1.0),
            (2.0, 2.0),
            (2.03, 2.065),
            (2.065, 2.065),
            (2.1, 2.1),
            (3.0, 3.0625),
            (3.05, 3.0625),
            (3.07, 3.07),
            (4.0, 4.0),
            (4.1, 4.13),
            (5.0, 5.0),
            (5.1, 5.13),
            (10.1, 10.1),
        ] {
            assert_eq!(super::sugar_kvant(be), ki, "sugár: {be}");
        }
        let kep = mintakep(30, 20);
        let eredeti = kep.clone();
        assert_eq!(
            super::blur_muvelet(&kep, 400.0, super::sugar_kvant),
            super::blur_muvelet(&kep, 255.0, super::sugar_kvant)
        );
        assert_eq!(kep, eredeti, "a bemenet nem változik");
    }

    // Elvárt érték forrása: PicasaPy futtatás, blur_image_operation hívás
    // eltérő vízszintes és függőleges sugárral, tengelyenkénti 255-ös
    // korláttal, a test_blur_image_operation_3084.py próbája szerint.
    #[test]
    fn blur_eltero_tengely_sugarak_es_255_korlat_a_picasapy_meresevel_egyezik() {
        let kep = mintakep(53, 37);
        let hash = |kep: &RgbImage| {
            kep.pixels().flat_map(|pixel| pixel.0).fold(
                0xcbf2_9ce4_8422_2325_u64,
                |hash, bajt| (hash ^ u64::from(bajt)).wrapping_mul(0x100_0000_01b3),
            )
        };
        let eltero = super::blur_muvelet_xy(&kep, 3.0, 6.5, super::sugar_kvant);
        assert_eq!(hash(&eltero), 0x41f1_f052_bfe8_77f7);
        assert_eq!(eltero.get_pixel(0, 0).0, [80, 122, 145]);
        assert_eq!(eltero.get_pixel(26, 18).0, [128, 126, 126]);
        assert_ne!(eltero, super::blur_muvelet(&kep, 3.0, super::sugar_kvant));
        assert_ne!(eltero, super::blur_muvelet(&kep, 6.5, super::sugar_kvant));
        for (nagy, korlatos, vart) in [
            ((400.0, 6.5), (255.0, 6.5), 0x2801_1d83_a097_5863_u64),
            ((3.0, 400.0), (3.0, 255.0), 0x17f8_1451_035b_cddf),
        ] {
            let vagott = super::blur_muvelet_xy(&kep, nagy.0, nagy.1, super::sugar_kvant);
            assert_eq!(
                vagott,
                super::blur_muvelet_xy(&kep, korlatos.0, korlatos.1, super::sugar_kvant)
            );
            assert_eq!(hash(&vagott), vart);
        }
    }

    // Elvárt érték forrása: a PicasaPy test_blur_image_operation_3084.py
    // próbája és PicasaPy futtatás ugyanazzal a képpel: a gyors menet és a
    // régi referencia menet bitre egyezik, a 255-ös korlát nagy képen is.
    #[test]
    fn blur_gyors_menet_a_referencia_menettel_es_a_255_korlat_nagy_kepen_egyezik() {
        fn referencia(
            pixelek: &[[u8; 3]],
            szelesseg: usize,
            magassag: usize,
            vizszintes: bool,
            egyutthatok: super::BlurEgyutthatok,
        ) -> Vec<[u8; 3]> {
            let hossz = if vizszintes { szelesseg } else { magassag } as isize;
            let tavolsag = egyutthatok.tavolsag as isize;
            let belso_suly = 1_u32 << egyutthatok.k;
            (0..pixelek.len())
                .map(|index| {
                    let (x, y) = ((index % szelesseg) as isize, (index / szelesseg) as isize);
                    let pozicio = if vizszintes { x } else { y };
                    let pixel = |eltolas: isize| {
                        let p = (pozicio + eltolas).clamp(0, hossz - 1);
                        if vizszintes {
                            pixelek[y as usize * szelesseg + p as usize]
                        } else {
                            pixelek[p as usize * szelesseg + x as usize]
                        }
                    };
                    std::array::from_fn(|csatorna| {
                        let belso: u32 = (-tavolsag + 1..tavolsag)
                            .map(|eltolas| u32::from(pixel(eltolas)[csatorna]))
                            .sum();
                        let szelso = u32::from(pixel(-tavolsag)[csatorna])
                            + u32::from(pixel(tavolsag)[csatorna]);
                        ((belso * belso_suly + szelso * egyutthatok.szelso_suly)
                            / egyutthatok.oszto) as u8
                    })
                })
                .collect()
        }
        let kep = mintakep(290, 61);
        let pixelek: Vec<[u8; 3]> = kep.pixels().map(|pixel| pixel.0).collect();
        for sugar in [1.01_f32, 1.5, 2.065, 3.0625, 4.7, 10.1, 33.3, 120.0, 252.0] {
            let egyutthatok = super::blur_egyutthatok(sugar);
            for vizszintes in [true, false] {
                assert_eq!(
                    super::blur_menet(&pixelek, 290, 61, vizszintes, egyutthatok),
                    referencia(&pixelek, 290, 61, vizszintes, egyutthatok),
                    "sugár: {sugar}, vízszintes: {vizszintes}"
                );
            }
        }
        let nagy = mintakep(700, 700);
        let hash = |kep: &RgbImage| {
            kep.pixels().flat_map(|pixel| pixel.0).fold(
                0xcbf2_9ce4_8422_2325_u64,
                |hash, bajt| (hash ^ u64::from(bajt)).wrapping_mul(0x100_0000_01b3),
            )
        };
        let korlatos = super::blur_muvelet(&nagy, 400.0, super::sugar_kvant);
        assert_eq!(korlatos, super::blur_muvelet(&nagy, 255.0, super::sugar_kvant));
        assert_eq!(hash(&korlatos), 0x2d47_74c6_2f64_c734);
        assert_ne!(korlatos, super::blur_muvelet(&nagy, 250.0, super::sugar_kvant));
    }
}
