// A PicasaPy Elhomályosítás effektje a teljes renderelési lánc küszöbével.

pub const NEV: &str = "blur";
pub const LANC_NEV: &str = "blur";

// A mért elvárások a PicasaPy 0740144f550d87ebb29e5e62cfdb70683f141ad2
// teljes parse_filters + apply_filters láncának kimenetei.
//
// Előállítás a PicasaPy 0740144f550d87ebb29e5e62cfdb70683f141ad2 teljes
// forrásfájából. A PICASAPY_ROOT változó mutasson erre a munkafára:
// mkdir -p .tmp/picasapy-0740144f
// git -C "$PICASAPY_ROOT" archive --format=tar 0740144f550d87ebb29e5e62cfdb70683f141ad2 src/picasapy | tar -xf - -C .tmp/picasapy-0740144f
// PYTHONPATH=.tmp/picasapy-0740144f/src python3 - <<'PY' > .tmp/blur-elvaras.csv
// import logging
// import sys
// import numpy as np
// from picasapy.ini.filters import parse_filters
// from picasapy.render.chain import apply_filters
//
// logging.disable(logging.CRITICAL)
//
// def kep(nev, w, h):
//     if nev == "rounding_tie":
//         a = np.zeros((h, w, 3), dtype=np.uint8)
//         a[1, 1, 0] = 8
//         return a
//     if nev in ("threshold_equal", "threshold_below"):
//         a = np.zeros((h, w, 3), dtype=np.uint8)
//         a[0, 1] = [3, 4, 0]
//         return a
//     if nev in ("vertical_threshold_equal", "vertical_threshold_below"):
//         a = np.zeros((h, w, 3), dtype=np.uint8)
//         a[1, 0] = [3, 4, 0]
//         return a
//     if nev == "f32_threshold_rounding":
//         a = np.zeros((h, w, 3), dtype=np.uint8)
//         a[0, 1] = [88, 0, 0]
//         return a
//     if nev == "closed_threshold_cap_candidate":
//         a = np.zeros((h, w, 3), dtype=np.uint8)
//         a[:, w // 2 + 1:] = 255
//         return a
//     if nev in ("pixel_limits", "closed_threshold_cap"):
//         a = np.zeros((h, w, 3), dtype=np.uint8)
//         a[:, w // 2:] = 255
//         a[h // 2, w // 2 - 1] = [254, 1, 255]
//         return a
//     if nev == "large_edge_noise":
//         y, x = np.indices((h, w), dtype=np.uint64)
//         a = np.stack((
//             (37 * x + 71 * y + 17 * (x * y % 251) + 13) % 256,
//             (19 * x + 43 * y + 23 * (x * y % 239) + 101) % 256,
//             (61 * x + 11 * y + 29 * (x * y % 233) + 47) % 256,
//         ), axis=-1).astype(np.uint8)
//         a[180:821, 500:751] = [4, 7, 9]
//         a[180:821, 751:1001] = [250, 247, 245]
//         return a
//     y, x = np.indices((h, w), dtype=np.uint64)
//     return np.stack(((7*x+3*y)%256, (2*x+11*y)%256, (5*x+5*y)%256), axis=-1).astype(np.uint8)
//
// def digest(a):
//     fnv, weighted = 0xcbf29ce484222325, 0
//     for i, b in enumerate(a.reshape(-1)):
//         fnv = ((fnv ^ int(b))*0x100000001b3)&0xffffffffffffffff
//         weighted = (weighted+(i+1)*int(b))&0xffffffffffffffff
//     return f"{fnv:016x}", f"{weighted:016x}"
//
// cases = [
//  ("default_odd",5,3,"blur=1;",True),
//  ("threshold_025_odd",5,3,"blur=1,0.25;",True),
//  ("threshold_01_nonsquare",33,27,"blur=1,0.1;",True),
//  ("threshold_025_nonsquare",33,27,"blur=1,0.25;",True),
//  ("threshold_05_nonsquare",33,27,"blur=1,0.5;",True),
//  ("threshold_2_nonsquare",33,27,"blur=1,2.0;",True),
//  ("threshold_2_large",257,193,"blur=1,2.0;",True),
//  ("one_by_n",1,13,"blur=1,0.5;",True),
//  ("rounding_tie",3,3,"blur=1,0.1;",True),
//  ("pixel_limits",6,4,"blur=1,0.1;",True),
//  ("threshold_equal",2,1,"blur=1,0.01953125;",True),
//  ("threshold_below",2,1,"blur=1,0.01953124;",True),
//  ("negative_threshold",33,27,"blur=1,-0.25;",True),
//  ("empty_parameter",5,3,"blur=1,;",True),
//  ("nonnumeric_parameter",5,3,"blur=1,nope;",True),
//  ("nan_parameter",5,3,"blur=1,nan;",True),
//  ("inf_parameter",5,3,"blur=1,inf;",True),
//  ("overflow_parameter",5,3,"blur=1,1e999;",True),
//  ("trailing_empty",33,27,"blur=1,0.25,;",True),
//  ("underscore_parameter",33,27,"blur=1,1_0;",True),
//  ("extra_parameter_count",5,3,"blur=1,0.25,0.5;",False),
//  ("vertical_threshold_equal",1,2,"blur=1,0.01953125;",True),
//  ("vertical_threshold_below",1,2,"blur=1,0.01953124;",True),
//  ("closed_threshold_cap",17,9,"blur=1,7.0;",True),
//  ("closed_threshold_cap_candidate",9,5,"blur=1,7.0;",True),
//  ("f32_threshold_rounding",2,1,"blur=1,0.34374999656213184;",True),
//  ("finite_f32_overflow",5,3,"blur=1,1e39;",True),
//  ("underscore_leading",5,3,"blur=1,_1;",True),
//  ("underscore_trailing",5,3,"blur=1,1_;",True),
//  ("underscore_double",5,3,"blur=1,1__0;",True),
//  ("whitespace_leading",33,27,"blur=1, 0.3;",True),
//  ("whitespace_trailing",33,27,"blur=1,0.3 ;",True),
//  ("large_edge_noise",1500,1001,"blur=1,2.0;",True),
// ]
// rows=[]
// for name,w,h,chain,valid in cases:
//     src=kep(name,w,h)
//     out=apply_filters(src.copy(), tuple(parse_filters(chain if valid else ""))).image
//     if w*h <= 35:
//         coords=[(x,y) for y in range(h) for x in range(w)]
//     else:
//         coords=[(0,0),(min(1,w-1),min(1,h-1)),(w//2,h//2),(w-1,h-1),(w-1,0),(0,h-1)]
//     samples=";".join(f"{x},{y},{bytes(out[y,x]).hex()}" for x,y in coords)
//     fnv,weighted=digest(out)
//     rows.append(f"{name}|{w}|{h}|{chain}|{samples}|{fnv}|{weighted}")
// sys.stdout.write("\n"+"\n".join(rows)+"\n")
// PY
//
// A hamis jelző csak a fölös paraméterszámú esetre vonatkozik: azt a PicaRust
// lanc.rs a mérce szabálya szerint már a PicasaPy hívása előtt elvágja.
#[cfg(test)]
const PICASAPY_ELVARASOK: &str = r#"
default_odd|5|3|blur=1;|0,0,080607;1,0,0d070a;2,0,0f080c;3,0,12090e;4,0,170a12;0,1,090d0a;1,1,0f0e0d;2,1,110f0f;3,1,141011;4,1,191115;0,2,0b140d;1,2,101510;2,2,131612;3,2,151714;4,2,1b1818|77d1a53ff548454f|0000000000004913
threshold_025_odd|5|3|blur=1,0.25;|0,0,080607;1,0,0d070a;2,0,0f080c;3,0,12090e;4,0,170a12;0,1,090d0a;1,1,0f0e0d;2,1,110f0f;3,1,141011;4,1,191115;0,2,0b140d;1,2,101510;2,2,131612;3,2,151714;4,2,1b1818|77d1a53ff548454f|0000000000004913
threshold_01_nonsquare|33|27|blur=1,0.1;|0,0,0a0c0a;1,1,111611;16,13,97af91;32,26,255219;32,0,dd49a0;0,26,531c85|0eaefa93bd33b339|000000001d190443
threshold_025_nonsquare|33|27|blur=1,0.25;|0,0,0a0c0a;1,1,1e261e;16,13,94a28b;32,26,255219;32,0,dd49a0;0,26,531c85|7a7fd60427cfb0f7|000000001cb3ed8c
threshold_05_nonsquare|33|27|blur=1,0.5;|0,0,0a0c0a;1,1,1e261e;16,13,94a28b;32,26,255219;32,0,dd49a0;0,26,531c85|7a7fd60427cfb0f7|000000001cb3ed8c
threshold_2_nonsquare|33|27|blur=1,2.0;|0,0,0a0c0a;1,1,1e261e;16,13,97a691;32,26,255219;32,0,dd49a0;0,26,523082|909749ecce1e1ab2|000000001dfdbe4c
threshold_2_large|257|193|blur=1,2.0;|0,0,0a0c0a;1,1,1e261e;128,96,a05c60;256,192,3734b7;256,0,7c4f5a;0,192,4437c0|40bab5a711028fd9|00000148ecb81a11
one_by_n|1|13|blur=1,0.5;|0,0,030b06;0,1,091f0e;0,2,0c2a13;0,3,0d3116;0,4,103a1a;0,5,0f3719;0,6,12421e;0,7,154d23;0,8,154a22;0,9,175326;0,10,195a29;0,11,1c652e;0,12,217937|7404413db9ea3061|0000000000009033
rounding_tie|3|3|blur=1,0.1;|0,0,010000;1,0,010000;2,0,010000;0,1,010000;1,1,020000;2,1,010000;0,2,010000;1,2,010000;2,2,010000|7aaeec8ced56a07d|0000000000000082
pixel_limits|6|4|blur=1,0.1;|0,0,000000;1,0,000000;2,0,000000;3,0,ffffff;4,0,ffffff;5,0,ffffff;0,1,000000;1,1,000000;2,1,000000;3,1,ffffff;4,1,ffffff;5,1,ffffff;0,2,000000;1,2,000000;2,2,fe01ff;3,2,ffffff;4,2,ffffff;5,2,ffffff;0,3,000000;1,3,000000;2,3,000000;3,3,ffffff;4,3,ffffff;5,3,ffffff|3b0a36e83c1c1cc7|00000000000615e5
threshold_equal|2|1|blur=1,0.01953125;|0,0,010100;1,0,020300|1953d7f1c2cdf5e6|000000000000001a
threshold_below|2|1|blur=1,0.01953124;|0,0,000000;1,0,030400|bddaf3fa1ad9e898|0000000000000020
negative_threshold|33|27|blur=1,-0.25;|0,0,0a0c0a;1,1,1e261e;16,13,94a28b;32,26,255219;32,0,dd49a0;0,26,531c85|7a7fd60427cfb0f7|000000001cb3ed8c
empty_parameter|5|3|blur=1,;|0,0,000000;1,0,070205;2,0,0e040a;3,0,15060f;4,0,1c0814;0,1,030b05;1,1,0a0d0a;2,1,110f0f;3,1,181114;4,1,1f1319;0,2,06160a;1,2,0d180f;2,2,141a14;3,2,1b1c19;4,2,221e1e|a8a226a62d02a522|0000000000004f47
nonnumeric_parameter|5|3|blur=1,nope;|0,0,000000;1,0,070205;2,0,0e040a;3,0,15060f;4,0,1c0814;0,1,030b05;1,1,0a0d0a;2,1,110f0f;3,1,181114;4,1,1f1319;0,2,06160a;1,2,0d180f;2,2,141a14;3,2,1b1c19;4,2,221e1e|a8a226a62d02a522|0000000000004f47
nan_parameter|5|3|blur=1,nan;|0,0,000000;1,0,070205;2,0,0e040a;3,0,15060f;4,0,1c0814;0,1,030b05;1,1,0a0d0a;2,1,110f0f;3,1,181114;4,1,1f1319;0,2,06160a;1,2,0d180f;2,2,141a14;3,2,1b1c19;4,2,221e1e|a8a226a62d02a522|0000000000004f47
inf_parameter|5|3|blur=1,inf;|0,0,000000;1,0,070205;2,0,0e040a;3,0,15060f;4,0,1c0814;0,1,030b05;1,1,0a0d0a;2,1,110f0f;3,1,181114;4,1,1f1319;0,2,06160a;1,2,0d180f;2,2,141a14;3,2,1b1c19;4,2,221e1e|a8a226a62d02a522|0000000000004f47
overflow_parameter|5|3|blur=1,1e999;|0,0,000000;1,0,070205;2,0,0e040a;3,0,15060f;4,0,1c0814;0,1,030b05;1,1,0a0d0a;2,1,110f0f;3,1,181114;4,1,1f1319;0,2,06160a;1,2,0d180f;2,2,141a14;3,2,1b1c19;4,2,221e1e|a8a226a62d02a522|0000000000004f47
trailing_empty|33|27|blur=1,0.25,;|0,0,0a0c0a;1,1,1e261e;16,13,94a28b;32,26,255219;32,0,dd49a0;0,26,531c85|7a7fd60427cfb0f7|000000001cb3ed8c
underscore_parameter|33|27|blur=1,1_0;|0,0,0a0c0a;1,1,1e261e;16,13,97a691;32,26,255219;32,0,dd49a0;0,26,523082|909749ecce1e1ab2|000000001dfdbe4c
extra_parameter_count|5|3|blur=1,0.25,0.5;|0,0,000000;1,0,070205;2,0,0e040a;3,0,15060f;4,0,1c0814;0,1,030b05;1,1,0a0d0a;2,1,110f0f;3,1,181114;4,1,1f1319;0,2,06160a;1,2,0d180f;2,2,141a14;3,2,1b1c19;4,2,221e1e|a8a226a62d02a522|0000000000004f47
vertical_threshold_equal|1|2|blur=1,0.01953125;|0,0,010100;0,1,020300|1953d7f1c2cdf5e6|000000000000001a
vertical_threshold_below|1|2|blur=1,0.01953124;|0,0,000000;0,1,030400|bddaf3fa1ad9e898|0000000000000020
closed_threshold_cap|17|9|blur=1,7.0;|0,0,000000;1,1,0f0f0f;8,4,938f93;16,8,ffffff;16,0,ffffff;0,8,000000|b5f2278df8eeeb28|0000000000e77d77
closed_threshold_cap_candidate|9|5|blur=1,7.0;|0,0,020202;1,1,090909;4,2,626262;8,4,f6f6f6;8,0,f6f6f6;0,4,020202|ad2fba28bc526a9f|0000000000113217
f32_threshold_rounding|2|1|blur=1,0.34374999656213184;|0,0,1b0000;1,0,3e0000|a40433f2fa49ea1c|0000000000000113
finite_f32_overflow|5|3|blur=1,1e39;|0,0,000000;1,0,070205;2,0,0e040a;3,0,15060f;4,0,1c0814;0,1,030b05;1,1,0a0d0a;2,1,110f0f;3,1,181114;4,1,1f1319;0,2,06160a;1,2,0d180f;2,2,141a14;3,2,1b1c19;4,2,221e1e|a8a226a62d02a522|0000000000004f47
underscore_leading|5|3|blur=1,_1;|0,0,000000;1,0,070205;2,0,0e040a;3,0,15060f;4,0,1c0814;0,1,030b05;1,1,0a0d0a;2,1,110f0f;3,1,181114;4,1,1f1319;0,2,06160a;1,2,0d180f;2,2,141a14;3,2,1b1c19;4,2,221e1e|a8a226a62d02a522|0000000000004f47
underscore_trailing|5|3|blur=1,1_;|0,0,000000;1,0,070205;2,0,0e040a;3,0,15060f;4,0,1c0814;0,1,030b05;1,1,0a0d0a;2,1,110f0f;3,1,181114;4,1,1f1319;0,2,06160a;1,2,0d180f;2,2,141a14;3,2,1b1c19;4,2,221e1e|a8a226a62d02a522|0000000000004f47
underscore_double|5|3|blur=1,1__0;|0,0,000000;1,0,070205;2,0,0e040a;3,0,15060f;4,0,1c0814;0,1,030b05;1,1,0a0d0a;2,1,110f0f;3,1,181114;4,1,1f1319;0,2,06160a;1,2,0d180f;2,2,141a14;3,2,1b1c19;4,2,221e1e|a8a226a62d02a522|0000000000004f47
whitespace_leading|33|27|blur=1, 0.3;|0,0,0a0c0a;1,1,1e261e;16,13,94a28b;32,26,255219;32,0,dd49a0;0,26,531c85|7a7fd60427cfb0f7|000000001cb3ed8c
whitespace_trailing|33|27|blur=1,0.3 ;|0,0,0a0c0a;1,1,1e261e;16,13,94a28b;32,26,255219;32,0,dd49a0;0,26,531c85|7a7fd60427cfb0f7|000000001cb3ed8c
large_edge_noise|1500|1001|blur=1,2.0;|0,0,648e69;1,1,8d8a79;750,500,707171;1499,1000,6a62a9;1499,0,978a82;0,1000,875d53|54978ce4cfe5bc30|0004980e0d572523
"#;

/// A PicasaPy Elhomályosítás effektet alkalmazza a teljes láncból kapott küszöbbel.
pub fn alkalmaz(
    kep: &image::RgbImage,
    parameterek: &[String],
) -> Result<image::RgbImage, crate::Hiba> {
    let kuszob = kuszob_parameter(parameterek)?;
    simit(kep, kuszob)
}

fn kuszob_parameter(parameterek: &[String]) -> Result<f32, crate::Hiba> {
    let Some(nyers) = parameterek.first() else {
        return Ok(0.1);
    };
    let Some(ertek) = picasapy_float(nyers) else {
        return Err(hibas_parameter(nyers));
    };
    let ertek = ertek as f32;
    if !ertek.is_finite() {
        return Err(hibas_parameter(nyers));
    }
    Ok(ertek)
}

fn hibas_parameter(nyers: &str) -> crate::Hiba {
    crate::Hiba::HibasParameter {
        effekt: NEV.to_owned(),
        ok: nyers.to_owned(),
    }
}

fn picasapy_float(nyers: &str) -> Option<f64> {
    let nyers = nyers.trim();
    let bajtok = nyers.as_bytes();
    if bajtok.iter().enumerate().any(|(index, bajt)| {
        *bajt == b'_'
            && (index == 0
                || index + 1 == bajtok.len()
                || !bajtok[index - 1].is_ascii_digit()
                || !bajtok[index + 1].is_ascii_digit())
    }) {
        return None;
    }
    let normalizalt = nyers.replace('_', "");
    let negativ = normalizalt.starts_with('-');
    let szamjegyek = normalizalt
        .strip_prefix('-')
        .or_else(|| normalizalt.strip_prefix('+'))
        .unwrap_or(&normalizalt);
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

fn simit(kep: &image::RgbImage, kuszob: f32) -> Result<image::RgbImage, crate::Hiba> {
    let szelesseg = kep.width() as usize;
    let magassag = kep.height() as usize;
    let racs_szelesseg = szelesseg
        .checked_add(1)
        .ok_or_else(|| hibas_parameter("túl nagy képméret"))?;
    let racs_magassag = magassag
        .checked_add(1)
        .ok_or_else(|| hibas_parameter("túl nagy képméret"))?;
    let racs_meret = racs_szelesseg
        .checked_mul(racs_magassag)
        .ok_or_else(|| hibas_parameter("túl nagy képméret"))?;
    let mut racs = Vec::new();
    if racs.try_reserve_exact(racs_meret).is_err() {
        return Err(hibas_parameter("túl nagy képméret"));
    }
    racs.resize(racs_meret, 0_u16);

    for y in 0..=magassag {
        racs[y * racs_szelesseg] |= VIZSZINTES_PEREM;
        racs[y * racs_szelesseg + szelesseg] |= VIZSZINTES_PEREM;
    }
    for x in 0..=szelesseg {
        racs[x] |= FUGGOLEGES_PEREM;
        racs[magassag * racs_szelesseg + x] |= FUGGOLEGES_PEREM;
    }

    let mut pixelek: Vec<[u8; 3]> = kep.pixels().map(|pixel| pixel.0).collect();
    let kuszob = kuszob_egesz(kuszob);
    for lepes in LEPTEKEK {
        falakat_jelol(&mut racs, &pixelek, szelesseg, magassag, lepes, kuszob);
        if lepes > 1 {
            falakat_terjeszt(&mut racs, racs_szelesseg, racs_magassag, lepes);
        }
        pixelek = simito_menet(&pixelek, &racs, szelesseg, magassag, lepes);
        pixelek = simito_menet(&pixelek, &racs, szelesseg, magassag, lepes);
    }

    let mut kimenet = image::RgbImage::new(kep.width(), kep.height());
    for (cel, pixel) in kimenet.pixels_mut().zip(pixelek) {
        *cel = image::Rgb(pixel);
    }
    Ok(kimenet)
}

const VIZSZINTES_PEREM: u16 = 0x5555;
const FUGGOLEGES_PEREM: u16 = 0xAAAA;
const LEPTEKEK: [usize; 3] = [1, 2, 4];

fn kuszob_egesz(kuszob: f32) -> u32 {
    // A legnagyobb színkülönbség 195075, a legnagyobb léptékosztó 16.
    // A küszöb nagyobb értékei minden léptéken ugyanazokat a falakat adják.
    const TELJESEN_ZART_KUSZOB: f64 = 3_121_200.0;
    let kuszob = f64::from(kuszob);
    let ertek = kuszob * kuszob * 65_536.0;
    if ertek >= TELJESEN_ZART_KUSZOB {
        TELJESEN_ZART_KUSZOB as u32
    } else {
        ertek.trunc() as u32
    }
}

fn falakat_jelol(
    racs: &mut [u16],
    kep: &[[u8; 3]],
    szelesseg: usize,
    magassag: usize,
    lepes: usize,
    kuszob: u32,
) {
    let racs_szelesseg = szelesseg + 1;
    let vizszintes_maszk = (((lepes * lepes) as u32 * u32::from(VIZSZINTES_PEREM)) & 0xFFFF) as u16;
    let fuggoleges_maszk = (((lepes * lepes) as u32 * u32::from(FUGGOLEGES_PEREM)) & 0xFFFF) as u16;
    let kuszob_lepes = kuszob / (lepes * lepes) as u32;

    for y in 0..magassag {
        for x in 0..szelesseg.saturating_sub(1) {
            let index = y * szelesseg + x;
            if szin_negyzetes_tav(&kep[index], &kep[index + 1]) > kuszob_lepes {
                racs[y * racs_szelesseg + x + 1] |= vizszintes_maszk;
            }
        }
    }
    for y in 0..magassag.saturating_sub(1) {
        for x in 0..szelesseg {
            let index = y * szelesseg + x;
            if szin_negyzetes_tav(&kep[index], &kep[index + szelesseg]) > kuszob_lepes {
                racs[(y + 1) * racs_szelesseg + x] |= fuggoleges_maszk;
            }
        }
    }
}

fn szin_negyzetes_tav(elso: &[u8; 3], masodik: &[u8; 3]) -> u32 {
    (0..3)
        .map(|csatorna| {
            let kulonbseg = i32::from(elso[csatorna]) - i32::from(masodik[csatorna]);
            (kulonbseg * kulonbseg) as u32
        })
        .sum()
}

fn falakat_terjeszt(racs: &mut [u16], szelesseg: usize, magassag: usize, lepes: usize) {
    const VIZSZINTES_PEREM_U32: u32 = 0x5555;
    const FUGGOLEGES_PEREM_U32: u32 = 0xAAAA;
    let vizszintes_maszk =
        (((lepes * lepes) as u32 * VIZSZINTES_PEREM_U32) & 0xFFFF) as u16;
    let fuggoleges_maszk =
        (((lepes * lepes) as u32 * FUGGOLEGES_PEREM_U32) & 0xFFFF) as u16;

    let eredeti: Vec<bool> = racs
        .iter()
        .map(|cella| cella & vizszintes_maszk != 0)
        .collect();
    let mut terjesztett = eredeti.clone();
    for y in 0..magassag {
        for x in 0..szelesseg {
            let index = y * szelesseg + x;
            if x < lepes || x >= szelesseg.saturating_sub(lepes) {
                terjesztett[index] = true;
            }
            for tavolsag in 1..lepes {
                if (x >= tavolsag && eredeti[index - tavolsag])
                    || (x + tavolsag < szelesseg && eredeti[index + tavolsag])
                {
                    terjesztett[index] = true;
                }
            }
        }
    }
    for (cella, jelolt) in racs.iter_mut().zip(terjesztett) {
        if jelolt {
            *cella |= vizszintes_maszk;
        }
    }

    let eredeti: Vec<bool> = racs
        .iter()
        .map(|cella| cella & fuggoleges_maszk != 0)
        .collect();
    let mut terjesztett = eredeti.clone();
    for y in 0..magassag {
        for x in 0..szelesseg {
            let index = y * szelesseg + x;
            if y < lepes || y >= magassag.saturating_sub(lepes) {
                terjesztett[index] = true;
            }
            for tavolsag in 1..lepes {
                if (y >= tavolsag && eredeti[index - tavolsag * szelesseg])
                    || (y + tavolsag < magassag && eredeti[index + tavolsag * szelesseg])
                {
                    terjesztett[index] = true;
                }
            }
        }
    }
    for (cella, jelolt) in racs.iter_mut().zip(terjesztett) {
        if jelolt {
            *cella |= fuggoleges_maszk;
        }
    }
}

fn simito_menet(
    kep: &[[u8; 3]],
    racs: &[u16],
    szelesseg: usize,
    magassag: usize,
    lepes: usize,
) -> Vec<[u8; 3]> {
    let racs_szelesseg = szelesseg + 1;
    let vizszintes_bit = (lepes * lepes) as u16;
    let fuggoleges_bit = (2 * lepes * lepes) as u16;
    let mut kimenet = Vec::with_capacity(kep.len());

    for y in 0..magassag {
        for x in 0..szelesseg {
            let index = y * szelesseg + x;
            let kozep = kep[index];
            let mut osszeg = [
                4 * u16::from(kozep[0]) + 8,
                4 * u16::from(kozep[1]) + 8,
                4 * u16::from(kozep[2]) + 8,
            ];
            let mut szomszedek = [index; 4];

            if x >= lepes {
                let fal_index = y * racs_szelesseg + x - lepes + 1;
                if racs[fal_index] & vizszintes_bit == 0 {
                    szomszedek[0] = index - lepes;
                }
            }
            if x + lepes < szelesseg {
                let fal_index = y * racs_szelesseg + x + lepes;
                if racs[fal_index] & vizszintes_bit == 0 {
                    szomszedek[1] = index + lepes;
                }
            }
            if y >= lepes {
                let fal_index = (y - lepes + 1) * racs_szelesseg + x;
                if racs[fal_index] & fuggoleges_bit == 0 {
                    szomszedek[2] = index - lepes * szelesseg;
                }
            }
            if y + lepes < magassag {
                let fal_index = (y + lepes) * racs_szelesseg + x;
                if racs[fal_index] & fuggoleges_bit == 0 {
                    szomszedek[3] = index + lepes * szelesseg;
                }
            }

            for szomszed_index in szomszedek {
                for csatorna in 0..3 {
                    osszeg[csatorna] += 3 * u16::from(kep[szomszed_index][csatorna]);
                }
            }
            kimenet.push([
                (osszeg[0] >> 4) as u8,
                (osszeg[1] >> 4) as u8,
                (osszeg[2] >> 4) as u8,
            ]);
        }
    }
    kimenet
}

#[cfg(test)]
mod tesztek {
    use super::{alkalmaz as blur_alkalmaz, PICASAPY_ELVARASOK};
    use crate::{alkalmaz, alkalmaz_szigoruan, Hiba};
    use image::{Rgb, RgbImage};

    fn tesztkep(nev: &str, szelesseg: u32, magassag: u32) -> RgbImage {
        let kep = RgbImage::from_fn(szelesseg, magassag, |x, y| {
            let x = u64::from(x);
            let y = u64::from(y);
            Rgb([
                ((7 * x + 3 * y) % 256) as u8,
                ((2 * x + 11 * y) % 256) as u8,
                ((5 * x + 5 * y) % 256) as u8,
            ])
        });
        if nev == "rounding_tie" {
            return RgbImage::from_fn(szelesseg, magassag, |x, y| {
                if x == 1 && y == 1 {
                    Rgb([8, 0, 0])
                } else {
                    Rgb([0, 0, 0])
                }
            });
        }
        if nev == "threshold_equal" || nev == "threshold_below" {
            return RgbImage::from_fn(szelesseg, magassag, |x, _| {
                if x == 1 {
                    Rgb([3, 4, 0])
                } else {
                    Rgb([0, 0, 0])
                }
            });
        }
        if nev == "vertical_threshold_equal" || nev == "vertical_threshold_below" {
            return RgbImage::from_fn(szelesseg, magassag, |_, y| {
                if y == 1 {
                    Rgb([3, 4, 0])
                } else {
                    Rgb([0, 0, 0])
                }
            });
        }
        if nev == "f32_threshold_rounding" {
            return RgbImage::from_fn(szelesseg, magassag, |x, _| {
                if x == 1 {
                    Rgb([88, 0, 0])
                } else {
                    Rgb([0, 0, 0])
                }
            });
        }
        if nev == "closed_threshold_cap_candidate" {
            return RgbImage::from_fn(szelesseg, magassag, |x, _| {
                if x > szelesseg / 2 {
                    Rgb([255, 255, 255])
                } else {
                    Rgb([0, 0, 0])
                }
            });
        }
        if nev == "pixel_limits" || nev == "closed_threshold_cap" {
            return RgbImage::from_fn(szelesseg, magassag, |x, y| {
                if x == szelesseg / 2 - 1 && y == magassag / 2 {
                    Rgb([254, 1, 255])
                } else if x >= szelesseg / 2 {
                    Rgb([255, 255, 255])
                } else {
                    Rgb([0, 0, 0])
                }
            });
        }
        if nev == "large_edge_noise" {
            return RgbImage::from_fn(szelesseg, magassag, |x, y| {
                let x = u64::from(x);
                let y = u64::from(y);
                let pix = if (180..821).contains(&y) && (500..751).contains(&x) {
                    [4, 7, 9]
                } else if (180..821).contains(&y) && (751..1001).contains(&x) {
                    [250, 247, 245]
                } else {
                    [
                        ((37 * x + 71 * y + 17 * (x * y % 251) + 13) % 256) as u8,
                        ((19 * x + 43 * y + 23 * (x * y % 239) + 101) % 256) as u8,
                        ((61 * x + 11 * y + 29 * (x * y % 233) + 47) % 256) as u8,
                    ]
                };
                Rgb(pix)
            });
        }
        kep
    }

    fn hiba_eseten_megallit<T: Default, E: std::fmt::Debug>(eredmeny: Result<T, E>, ok: &str) -> T {
        assert!(eredmeny.is_ok(), "{ok}: {:?}", eredmeny.as_ref().err());
        eredmeny.unwrap_or_default()
    }

    fn teljes_hash(kep: &RgbImage) -> (u64, u64) {
        let mut fnv = 0xcbf29ce484222325_u64;
        let mut sulyozott = 0_u64;
        for (index, bajt) in kep.as_raw().iter().enumerate() {
            fnv = (fnv ^ u64::from(*bajt)).wrapping_mul(0x100000001b3);
            sulyozott = sulyozott
                .wrapping_add((index as u64 + 1).wrapping_mul(u64::from(*bajt)));
        }
        (fnv, sulyozott)
    }

    fn hex_pixel(hex: &str) -> [u8; 3] {
        let voros = u8::from_str_radix(&hex[0..2], 16);
        let zold = u8::from_str_radix(&hex[2..4], 16);
        let kek = u8::from_str_radix(&hex[4..6], 16);
        [
            hiba_eseten_megallit(voros, "Hibás vörös elvárás"),
            hiba_eseten_megallit(zold, "Hibás zöld elvárás"),
            hiba_eseten_megallit(kek, "Hibás kék elvárás"),
        ]
    }

    fn hex_hash(hex: &str) -> u64 {
        hiba_eseten_megallit(u64::from_str_radix(hex, 16), "Hibás képhashelvárás")
    }

    #[test]
    fn teljes_lancbol_mert_keppontokkal_egyezik() {
        let mut esetszam = 0;
        for sor in PICASAPY_ELVARASOK.lines().filter(|sor| !sor.is_empty()) {
            let mezok: Vec<_> = sor.split('|').collect();
            assert_eq!(mezok.len(), 7, "Hibás tábla sor: {sor}");
            let szelesseg: u32 = hiba_eseten_megallit(mezok[1].parse(), "Hibás táblaszélesség");
            let magassag: u32 = hiba_eseten_megallit(mezok[2].parse(), "Hibás táblamagasság");
            let bemenet = tesztkep(mezok[0], szelesseg, magassag);
            let kimenet =
                hiba_eseten_megallit(alkalmaz(mezok[3], &bemenet), "A blur lánc hibát adott");
            assert_eq!(
                kimenet.dimensions(),
                bemenet.dimensions(),
                "{} képmérete",
                mezok[0]
            );

            let mintak: Vec<_> = mezok[4].split(';').collect();
            if szelesseg * magassag <= 35 {
                assert_eq!(
                    mintak.len(),
                    (szelesseg * magassag) as usize,
                    "{} minden képpontja",
                    mezok[0]
                );
            }
            for minta in mintak {
                let adatok: Vec<_> = minta.split(',').collect();
                assert_eq!(adatok.len(), 3, "Hibás pixelminta: {minta}");
                let x: u32 = hiba_eseten_megallit(adatok[0].parse(), "Hibás minta x koordináta");
                let y: u32 = hiba_eseten_megallit(adatok[1].parse(), "Hibás minta y koordináta");
                assert_eq!(
                    kimenet.get_pixel(x, y).0,
                    hex_pixel(adatok[2]),
                    "{} ({x},{y}) képpont",
                    mezok[0]
                );
            }
            let (fnv, sulyozott) = teljes_hash(&kimenet);
            assert_eq!(fnv, hex_hash(mezok[5]), "{} teljes kép FNV", mezok[0]);
            assert_eq!(
                sulyozott,
                hex_hash(mezok[6]),
                "{} teljes kép súlyozott hash",
                mezok[0]
            );
            esetszam += 1;
        }
        assert_eq!(esetszam, 33, "A PicasaPy összevető táblájának sorszáma eltér");
    }

    #[test]
    fn hianyzo_kuszobnel_a_picasapy_alaperteket_hasznalja() {
        let kep = tesztkep("threshold_01_nonsquare", 33, 27);
        let alap = hiba_eseten_megallit(
            blur_alkalmaz(&kep, &[]),
            "A hiányzó küszöb alapértéke nem futott le",
        );
        assert_eq!(
            alap,
            blur_alkalmaz(&kep, &["0.1".to_owned()]).unwrap_or_default()
        );
        assert!(alap != kep, "A hiányzó küszöb nem simított");
        assert_eq!(alkalmaz("blur=1;", &kep), Ok(alap));
    }

    #[test]
    fn ures_es_nem_szamszeru_kuszobnel_a_lanc_kihagyja_a_lepest() {
        let kep = tesztkep("threshold_01_nonsquare", 33, 27);
        assert!(
            hiba_eseten_megallit(
                blur_alkalmaz(&kep, &["0.1".to_owned()]),
                "Az alapküszöb nem futott le"
            ) != kep,
            "Az alapküszöb nem simított"
        );
        for nyers in ["", "nem_szam"] {
            assert_eq!(
                blur_alkalmaz(&kep, &[nyers.to_owned()]),
                Err(Hiba::HibasParameter {
                    effekt: "blur".to_owned(),
                    ok: nyers.to_owned(),
                })
            );
        }
        assert_eq!(alkalmaz("blur=1,;", &kep), Ok(kep.clone()));
        assert_eq!(alkalmaz("blur=1,nem_szam;", &kep), Ok(kep));
    }

    #[test]
    fn nem_veges_kuszobnel_a_lanc_kihagyja_a_lepest() {
        let kep = tesztkep("threshold_01_nonsquare", 33, 27);
        assert!(
            hiba_eseten_megallit(
                blur_alkalmaz(&kep, &["0.1".to_owned()]),
                "Az alapküszöb nem futott le"
            ) != kep,
            "Az alapküszöb nem simított"
        );
        for nyers in ["nan", "inf", "-inf", "1e999"] {
            assert!(matches!(
                blur_alkalmaz(&kep, &[nyers.to_owned()]),
                Err(Hiba::HibasParameter { .. })
            ));
            assert_eq!(alkalmaz(&format!("blur=1,{nyers};"), &kep), Ok(kep.clone()));
        }
    }

    #[test]
    fn a_kuszob_nincs_tartomanyra_vagva_es_az_elso_mezo_szamit() {
        let kep = tesztkep("threshold_01_nonsquare", 33, 27);
        let negyede = hiba_eseten_megallit(
            blur_alkalmaz(&kep, &["0.25".to_owned()]),
            "Hibás negyedküszöb",
        );
        let ketto =
            hiba_eseten_megallit(blur_alkalmaz(&kep, &["2.0".to_owned()]), "Hibás kettes küszöb");
        assert!(negyede != ketto, "A küszöbértékeket levágta");
        assert_eq!(blur_alkalmaz(&kep, &["-0.25".to_owned()]), Ok(negyede));
        assert_eq!(
            alkalmaz("blur=1,2.0;", &kep),
            blur_alkalmaz(&kep, &["2.0".to_owned()])
        );
    }

    #[test]
    fn felesleges_parameternel_a_lanc_elvagodik() {
        let kep = tesztkep("threshold_01_nonsquare", 33, 27);
        assert!(
            hiba_eseten_megallit(
                alkalmaz("blur=1,0.25;", &kep),
                "Az egyparaméteres blur nem futott le"
            ) != kep,
            "Az egyparaméteres blur nem simított"
        );
        assert_eq!(
            alkalmaz("blur=1,0.25,0.5;Invert=1;", &kep),
            Ok(kep.clone())
        );
        assert!(matches!(
            alkalmaz_szigoruan("blur=1,0.25,0.5;", &kep),
            Err(Hiba::HibasLanc(_))
        ));
    }
}
