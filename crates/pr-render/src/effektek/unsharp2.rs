// A PicasaPy unsharp2 effektjének teljes láncból mért képpontjai.
//
// Az `unsharp2` a láncban az `unsharp` kezelőjét használja. A chain_report
// előbb a csúszka [0..3] tartományára vág, az effekt pedig ezen belül a
// teljes erősséget használja. Ezért az unsharp.rs 1-es felső korlátja itt nem
// használható közvetlenül.
//
// Előállítás a PicasaPy 0740144f550d87ebb29e5e62cfdb70683f141ad2 forrásából.
// A `PICASAPY_SOURCE` egy helyi PicasaPy checkoutot jelöl, alapértelmezése a
// szomszédos `PicasaPy-wt-6233` mappa. A parancs nem olvassa ezt a fájlt.
//
// ```sh
// mkdir -p .tmp/picasapy-0740144f
// git -C "${PICASAPY_SOURCE:-../PicasaPy-wt-6233}" archive 0740144f550d87ebb29e5e62cfdb70683f141ad2 src/picasapy | tar -x -C .tmp/picasapy-0740144f
// PYTHONPATH=.tmp/picasapy-0740144f/src PYTHONDONTWRITEBYTECODE=1 python3 - <<'PY'
// import logging
// import warnings
// import numpy as np
// from picasapy.ini.filters import parse_filters
// from picasapy.render.chain import apply_filters
// logging.disable(logging.CRITICAL)
// warnings.filterwarnings('ignore')
// esetek = [
//     ('odd_9x7',9,7,'unsharp2=1;'), ('odd_9x7',9,7,'unsharp2=1,0.0;'),
//     ('odd_9x7',9,7,'unsharp2=1,0.3;'), ('odd_9x7',9,7,'unsharp2=1,0.6;'),
//     ('odd_9x7',9,7,'unsharp2=1,1.0;'), ('odd_9x7',9,7,'unsharp2=1,1.5;'),
//     ('odd_9x7',9,7,'unsharp2=1,1.8;'), ('odd_9x7',9,7,'unsharp2=1,3.0;'),
//     ('odd_9x7',9,7,'unsharp2=1,4.0;'), ('odd_9x7',9,7,'unsharp2=1,-0.5;'),
//     ('odd_9x7',9,7,'unsharp2=1,inf;'), ('odd_9x7',9,7,'unsharp2=1,-inf;'),
//     ('odd_9x7',9,7,'unsharp2=1,nan;'), ('odd_9x7',9,7,'unsharp2=1,1e999;'),
//     ('odd_9x7',9,7,'unsharp2=1,0.5,;'), ('odd_9x7',9,7,'unsharp2=1,0.5,,;'),
//     ('odd_9x7',9,7,'unsharp2=1,0.5,x;'), ('odd_9x7',9,7,'unsharp2=1,;'),
//     ('odd_9x7',9,7,'unsharp2=1, 0.5 ;'), ('odd_9x7',9,7,'unsharp2=1,0.0019;'),
//     ('odd_9x7',9,7,'unsharp2=1,0.001953125;'), ('odd_9x7',9,7,'unsharp2=1,0.0029296875;'),
//     ('odd_9x7',9,7,'unsharp2=1,0.00390625;'), ('even_8x6',8,6,'unsharp2=1,0.3;'),
//     ('non_square_15x3',15,3,'unsharp2=1,0.7;'), ('one_by_n_1x11',1,11,'unsharp2=1,0.5;'),
//     ('n_by_one_13x1',13,1,'unsharp2=1,0.5;'), ('saturated',12,10,'unsharp2=1,3.0;'),
//     ('tie',11,9,'unsharp2=1,0.6;'), ('large_64x48',64,48,'unsharp2=1,1.5;'),
//     ('large_256x192',256,192,'unsharp2=1,0.6;'),
//     ('half_tie',7,7,'unsharp2=1,0.001953125;'), ('half_tie',7,7,'unsharp2=1,0.0029296875;'),
//     ('half_tie',7,7,'unsharp2=1,0.00390625;'), ('half_tie',7,7,'unsharp2=1,0.005859375;'),
//     ('lcg_seed7',16,16,'unsharp2=1;'), ('lcg_seed36',16,16,'unsharp2=1;'),
// ]
// bitre_esetek = [
//     ('half_tie',7,7,'unsharp2=1,0.0029296875;'),
//     ('half_tie',7,7,'unsharp2=1,0.00390625;'),
//     ('odd_9x7',9,7,'unsharp2=1,0.0029296875;'),
//     ('odd_9x7',9,7,'unsharp2=1,0.00390625;'),
//     ('odd_9x7',9,7,'unsharp2=1,1.8;'),
// ]
// def forras(w, h, nev):
//     if nev == 'saturated':
//         kep = np.zeros((h, w, 3), dtype=np.uint8)
//         kep[h//4:3*h//4, w//4:3*w//4] = 255
//         return kep
//     if nev == 'tie':
//         y, x = np.indices((h, w), dtype=np.uint64)
//         return np.stack(((x*13+y*7)%256, (x*17+y*31)%256, (x*23+y*11)%256), axis=-1).astype(np.uint8)
//     if nev == 'half_tie':
//         kep = np.zeros((h, w, 3), dtype=np.uint8); kep[h//2,w//2] = [200,180,160]
//         return kep
//     if nev.startswith('lcg_seed'):
//         allapot = int(nev.removeprefix('lcg_seed'))
//         kep = np.zeros((h, w, 3), dtype=np.uint8)
//         for y in range(h):
//             for x in range(w):
//                 for c in range(3):
//                     allapot = (allapot*6364136223846793005+1442695040888963407)&0xffffffffffffffff
//                     kep[y,x,c] = (allapot >> 33) & 255
//         return kep
//     y, x = np.indices((h, w), dtype=np.uint64)
//     return np.stack(((67*x+29*y+11)%256, (17*x+83*y+37)%256, (113*x+41*y+73)%256), axis=-1).astype(np.uint8)
// def lenyomat(kep):
//     fnv, suly = 0xcbf29ce484222325, 0
//     for i, b in enumerate(kep.reshape(-1)):
//         fnv = ((fnv ^ int(b))*0x100000001b3)&0xffffffffffffffff
//         suly = (suly+(i+1)*int(b))&0xffffffffffffffff
//     return f'{fnv:016x}', f'{suly:016x}'
// def mer(kivalasztott):
//     eredmenyek = {}
//     for nev, w, h, lanc in kivalasztott:
//         bemenet = forras(w, h, nev)
//         kimenet = apply_filters(bemenet.copy(), tuple(parse_filters(lanc))).image
//         eredmenyek[(nev,w,h,lanc)] = kimenet
//     return eredmenyek
// kimert = mer(esetek)
// tablazat = []
// for nev, w, h, lanc in esetek:
//     kimenet = kimert[(nev,w,h,lanc)]
//     if nev == 'half_tie':
//         pontok = [(0,0),(6,0),(3,2),(2,3),(3,3),(0,6),(6,6)]
//     else:
//         pontok = sorted({(0,0),(w-1,0),(0,h-1),(w-1,h-1),(w//2,h//2),(w//4,h//4),(3*w//4,3*h//4)}, key=lambda p:(p[1],p[0]))
//     minta = ';'.join(f'{x},{y},{bytes(kimenet[y,x]).hex()}' for x,y in pontok)
//     tablazat.append(f'{nev}|{w}|{h}|{lanc}|{minta}|{"|".join(lenyomat(kimenet))}')
// bitre = []
// for nev, w, h, lanc in bitre_esetek:
//     kimenet = kimert[(nev,w,h,lanc)]
//     bitre.append(f'{nev}|{w}|{h}|{lanc}|{kimenet.tobytes().hex()}')
// def rust_konstans(nev, sorok):
//     print(f'#[cfg(test)]\nconst {nev}: &str = r#"')
//     print('\n'.join(sorok))
//     print('"#;\n')
// rust_konstans('PICASAPY_ELVARASOK', tablazat)
// rust_konstans('PICASAPY_BITRE_ELVARASOK', bitre)
// PY
// ```
// A parancs a két teljes Rust-konstanst írja ki; a `BITRE` tábla sorai teljes
// kimeneti bájtokat tartalmaznak. Az eset- és bitre-lista itt önálló, nem a
// beágyazott táblából olvasódik vissza.

pub const NEV: &str = "unsharp2";
pub const LANC_NEV: &str = "unsharp2";

const ALAP_EROSSEG: f64 = 0.6;
const MAX_EROSSEG: f64 = 3.0;

pub fn alkalmaz(
    kep: &image::RgbImage,
    parameterek: &[String],
) -> Result<image::RgbImage, crate::Hiba> {
    let erosseg = hatas(parameterek)?;
    Ok(super::_effekt_unsharp::unsharp_alkalmaz(kep, erosseg))
}

fn hatas(parameterek: &[String]) -> Result<f64, crate::Hiba> {
    if parameterek.is_empty() {
        return Ok(ALAP_EROSSEG);
    }
    let ertekek = parameterek
        .iter()
        .map(|param| {
            let ertek = param
                .trim()
                .parse::<f64>()
                .map_err(|_| hibas_parameter(param.clone()))?;
            if ertek.is_nan() {
                return Err(hibas_parameter(param.clone()));
            }
            Ok(ertek)
        })
        .collect::<Result<Vec<_>, _>>()?;
    let erosseg = ertekek.first().copied().unwrap_or(ALAP_EROSSEG);
    Ok(erosseg.clamp(0.0, MAX_EROSSEG))
}

fn hibas_parameter(ok: String) -> crate::Hiba {
    crate::Hiba::HibasParameter {
        effekt: NEV.to_owned(),
        ok,
    }
}

#[cfg(test)]
const PICASAPY_ELVARASOK: &str = r#"
odd_9x7|9|7|unsharp2=1;|0,0,00000d;8,0,00daf7;2,1,cda11f;4,3,684b89;6,5,0000ff;0,6,b4001b;8,6,ffc6ff|b71afc345ceb15f8|000000000022f146
odd_9x7|9|7|unsharp2=1,0.0;|0,0,0b2549;8,0,23add1;2,1,ae9a54;4,3,6e6288;6,5,2e2abc;0,6,b9173f;8,6,d19fc7|5e6c1fc6ba244ea3|000000000022ccce
odd_9x7|9|7|unsharp2=1,0.3;|0,0,000b2b;8,0,00c3e4;2,1,bd9d39;4,3,6b5688;6,5,0c01e2;0,6,b6002d;8,6,eab2e8|8b815009cf210b09|000000000022c32d
odd_9x7|9|7|unsharp2=1,0.6;|0,0,00000d;8,0,00daf7;2,1,cda11f;4,3,684b89;6,5,0000ff;0,6,b4001b;8,6,ffc6ff|b71afc345ceb15f8|000000000022f146
odd_9x7|9|7|unsharp2=1,1.0;|0,0,000000;8,0,00f9ff;2,1,e2a600;4,3,643c8a;6,5,0000ff;0,6,b10003;8,6,ffe1ff|572fda56ac089554|0000000000232d79
odd_9x7|9|7|unsharp2=1,1.5;|0,0,000000;8,0,00ffff;2,1,fcac00;4,3,5f298b;6,5,0000ff;0,6,ad0000;8,6,ffffff|4841fdcc5f276d12|000000000023974d
odd_9x7|9|7|unsharp2=1,1.8;|0,0,000000;8,0,00ffff;2,1,ffaf00;4,3,5c1d8b;6,5,0000ff;0,6,aa0000;8,6,ffffff|a9f297894eeddba3|000000000023b078
odd_9x7|9|7|unsharp2=1,3.0;|0,0,000000;8,0,00ffff;2,1,ffbe00;4,3,50008e;6,5,0000ff;0,6,a10000;8,6,ffffff|90d7c677f5176bd1|0000000000241405
odd_9x7|9|7|unsharp2=1,4.0;|0,0,000000;8,0,00ffff;2,1,ffbe00;4,3,50008e;6,5,0000ff;0,6,a10000;8,6,ffffff|90d7c677f5176bd1|0000000000241405
odd_9x7|9|7|unsharp2=1,-0.5;|0,0,0b2549;8,0,23add1;2,1,ae9a54;4,3,6e6288;6,5,2e2abc;0,6,b9173f;8,6,d19fc7|5e6c1fc6ba244ea3|000000000022ccce
odd_9x7|9|7|unsharp2=1,inf;|0,0,000000;8,0,00ffff;2,1,ffbe00;4,3,50008e;6,5,0000ff;0,6,a10000;8,6,ffffff|90d7c677f5176bd1|0000000000241405
odd_9x7|9|7|unsharp2=1,-inf;|0,0,0b2549;8,0,23add1;2,1,ae9a54;4,3,6e6288;6,5,2e2abc;0,6,b9173f;8,6,d19fc7|5e6c1fc6ba244ea3|000000000022ccce
odd_9x7|9|7|unsharp2=1,nan;|0,0,0b2549;8,0,23add1;2,1,ae9a54;4,3,6e6288;6,5,2e2abc;0,6,b9173f;8,6,d19fc7|5e6c1fc6ba244ea3|000000000022ccce
odd_9x7|9|7|unsharp2=1,1e999;|0,0,000000;8,0,00ffff;2,1,ffbe00;4,3,50008e;6,5,0000ff;0,6,a10000;8,6,ffffff|90d7c677f5176bd1|0000000000241405
odd_9x7|9|7|unsharp2=1,0.5,;|0,0,0b2549;8,0,23add1;2,1,ae9a54;4,3,6e6288;6,5,2e2abc;0,6,b9173f;8,6,d19fc7|5e6c1fc6ba244ea3|000000000022ccce
odd_9x7|9|7|unsharp2=1,0.5,,;|0,0,0b2549;8,0,23add1;2,1,ae9a54;4,3,6e6288;6,5,2e2abc;0,6,b9173f;8,6,d19fc7|5e6c1fc6ba244ea3|000000000022ccce
odd_9x7|9|7|unsharp2=1,0.5,x;|0,0,0b2549;8,0,23add1;2,1,ae9a54;4,3,6e6288;6,5,2e2abc;0,6,b9173f;8,6,d19fc7|5e6c1fc6ba244ea3|000000000022ccce
odd_9x7|9|7|unsharp2=1,;|0,0,0b2549;8,0,23add1;2,1,ae9a54;4,3,6e6288;6,5,2e2abc;0,6,b9173f;8,6,d19fc7|5e6c1fc6ba244ea3|000000000022ccce
odd_9x7|9|7|unsharp2=1, 0.5 ;|0,0,000017;8,0,00d3f1;2,1,c8a028;4,3,694f89;6,5,0000fc;0,6,b50021;8,6,fbc0ff|656e8a9560bbe704|000000000022f47d
odd_9x7|9|7|unsharp2=1,0.0019;|0,0,0b2549;8,0,23add1;2,1,ae9a54;4,3,6e6288;6,5,2e2abc;0,6,b9173f;8,6,d19fc7|5e6c1fc6ba244ea3|000000000022ccce
odd_9x7|9|7|unsharp2=1,0.001953125;|0,0,0a2448;8,0,22add1;2,1,ae9a53;4,3,6d6188;6,5,2d29bc;0,6,b8163e;8,6,d19fc7|b314fcd6f2ad0884|000000000022ab4a
odd_9x7|9|7|unsharp2=1,0.0029296875;|0,0,0a2448;8,0,22add1;2,1,ae9a53;4,3,6d6188;6,5,2d29bc;0,6,b8163e;8,6,d19fc7|b314fcd6f2ad0884|000000000022ab4a
odd_9x7|9|7|unsharp2=1,0.00390625;|0,0,0a2448;8,0,22add1;2,1,ae9a53;4,3,6d6188;6,5,2d29bc;0,6,b8163e;8,6,d19fc7|b314fcd6f2ad0884|000000000022ab4a
even_8x6|8|6|unsharp2=1,0.3;|0,0,000b2b;7,0,ee924c;2,1,bd9d39;4,3,6b5688;6,4,00ffa5;0,5,99d500;7,5,811a15|ece6465918cbbe30|000000000014d15a
non_square_15x3|15|3|unsharp2=1,0.7;|0,0,000003;3,0,ff2bdc;14,0,cc0094;7,1,ffff8a;0,2,30f3cb;11,2,00a86d;14,2,fff6ff|90acba5e55556f41|000000000012aac8
one_by_n_1x11|1|11|unsharp2=1,0.5;|0,0,000238;0,2,45ff9b;0,5,9cff00;0,8,ffff91;0,10,2e7cf5|eb7611ec18d4fc0a|0000000000011ee6
n_by_one_13x1|13|1|unsharp2=1,0.5;|0,0,001e24;3,0,ff58db;6,0,a68bff;9,0,5ebe04;12,0,00f9bb|46dc88a596a7eda8|000000000001b3d6
saturated|12|10|unsharp2=1,3.0;|0,0,000000;11,0,000000;3,2,ffffff;6,5,ffffff;9,7,000000;0,9,000000;11,9,000000|754b8c0e97c172bf|000000000038e7df
tie|11|9|unsharp2=1,0.6;|0,0,000000;10,0,85a4ed;2,2,286044;5,4,5ded9f;8,6,923fff;0,8,36ff53;10,8,c5bc4f|0da2788914a54dbd|0000000000522d11
large_64x48|64|48|unsharp2=1,1.5;|0,0,000000;63,0,bb0300;16,12,b20000;32,24,000000;48,36,fd0000;0,47,3198ff;63,47,fff4ff|12b7c90b9d173653|0000000145797697
large_256x192|256|192|unsharp2=1,0.6;|0,0,00000d;255,0,e400ff;64,48,00ff00;128,96,65ff00;192,144,a59a00;0,191,a900ff;255,191,8b0048|756e308c14ab55d8|000001436ef694bb
half_tie|7|7|unsharp2=1,0.001953125;|0,0,000000;6,0,000000;3,2,000000;2,3,000000;3,3,c8b4a0;0,6,000000;6,6,000000|bede67f4a054539b|0000000000009bf0
half_tie|7|7|unsharp2=1,0.0029296875;|0,0,000000;6,0,000000;3,2,000000;2,3,000000;3,3,c8b4a0;0,6,000000;6,6,000000|bede67f4a054539b|0000000000009bf0
half_tie|7|7|unsharp2=1,0.00390625;|0,0,000000;6,0,000000;3,2,000000;2,3,000000;3,3,c9b5a1;0,6,000000;6,6,000000|d89067e9d87152a6|0000000000009cce
half_tie|7|7|unsharp2=1,0.005859375;|0,0,000000;6,0,000000;3,2,000000;2,3,000000;3,3,c9b5a1;0,6,000000;6,6,000000|d89067e9d87152a6|0000000000009cce
lcg_seed7|16|16|unsharp2=1;|0,0,501026;15,0,ff68f2;4,4,ccffc5;8,8,bb3cff;12,12,6b0bff;0,15,ec2706;15,15,9d5712|59a034a4e1b97b1a|00000000025cb060
lcg_seed36|16|16|unsharp2=1;|0,0,ff5e4c;15,0,d8097f;4,4,ffc500;8,8,85ffff;12,12,f50000;0,15,fff6ff;15,15,cf3d00|55634dd02ee328d5|000000000239d7cf
"#;

#[cfg(test)]
const PICASAPY_BITRE_ELVARASOK: &str = r#"
half_tie|7|7|unsharp2=1,0.0029296875;|000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000c8b4a0000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000
half_tie|7|7|unsharp2=1,0.00390625;|000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000c9b5a1000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000
odd_9x7|9|7|unsharp2=1,0.0029296875;|0a24484d35ba91462ad4579c16680c59797e9d8aefe09c5f22add12777716a89e3ae9a53f1abc533bc3576cda7bade17fdef883f00fa44cb9b88dc0bcbed7d0dfeee500e5e941fd0d730401941b25c5222611dc4a52e34e83fa62a50166d6188b172f9f484693695db7aa64b7e70edc2815d0493cf47a43f8bb5b1cec62110d79353e80397f9759bc415dfd58721e6f864f768a807daeb184a2d29bc703a2cb44b9eb8163efc27b03e3820824992c55b02076c734a7de58e8e55d19fc7
odd_9x7|9|7|unsharp2=1,0.00390625;|0a24484d35ba91462ad4579c16680c59797e9d8aefe09c5f22add12777716a89e3ae9a53f1abc533bc3576cda7bade17fdef883f00fa44cb9b88dc0bcbed7d0dfeee500e5e941fd0d730401941b25c5222611dc4a52e34e83fa62a50166d6188b172f9f484693695db7aa64b7e70edc2815d0493cf47a43f8bb5b1cec62110d79353e80397f9759bc415dfd58721e6f864f768a807daeb184a2d29bc703a2cb44b9eb8163efc27b03e3820824992c55b02076c734a7de58e8e55d19fc7
odd_9x7|9|7|unsharp2=1,1.8;|0000001400ff910000ff00ff0007001523979d3fffff9c0000ffff006d3f6093ffffaf00fffaff00ff0065ffffffff00ffff850000ff00fffc99ff00ffff8000ffff000000ad00ffff00000000ff4700000b00fff70000ff00ff0000005c1d8bff6bffff870800a6ffbed8003757ffff7e00009dff00ef00a4ffffffff0000fffb08ff00f4ffa766ff00ffff9100ffff4fff07ff00ffff00000000ff6d0000ff00ffaa0000ff00ff000000a500ffff5b0000bb5e06d6ffc3ef00ffffff
"#;

#[cfg(test)]
mod tesztek {
    use super::{alkalmaz, PICASAPY_BITRE_ELVARASOK, PICASAPY_ELVARASOK};
    use crate::Hiba;
    use image::{Rgb, RgbImage};

    fn forras(nev: &str, szelesseg: u32, magassag: u32) -> RgbImage {
        if nev == "saturated" {
            let mut kep = RgbImage::new(szelesseg, magassag);
            for y in (magassag / 4)..(3 * magassag / 4) {
                for x in (szelesseg / 4)..(3 * szelesseg / 4) {
                    kep.put_pixel(x, y, Rgb([255; 3]));
                }
            }
            return kep;
        }
        if nev == "tie" {
            return RgbImage::from_fn(szelesseg, magassag, |x, y| {
                let x = u64::from(x);
                let y = u64::from(y);
                Rgb([
                    ((x * 13 + y * 7) % 256) as u8,
                    ((x * 17 + y * 31) % 256) as u8,
                    ((x * 23 + y * 11) % 256) as u8,
                ])
            });
        }
        if nev == "half_tie" {
            let mut kep = RgbImage::new(szelesseg, magassag);
            kep.put_pixel(szelesseg / 2, magassag / 2, Rgb([200, 180, 160]));
            return kep;
        }
        if let Some(mag) = nev.strip_prefix("lcg_seed") {
            let mut allapot = mag.parse::<u64>().unwrap_or_default();
            let mut kep = RgbImage::new(szelesseg, magassag);
            for y in 0..magassag {
                for x in 0..szelesseg {
                    let mut csatornak = [0; 3];
                    for csatorna in &mut csatornak {
                        allapot = allapot
                            .wrapping_mul(6364136223846793005)
                            .wrapping_add(1442695040888963407);
                        *csatorna = (allapot >> 33) as u8;
                    }
                    kep.put_pixel(x, y, Rgb(csatornak));
                }
            }
            return kep;
        }
        RgbImage::from_fn(szelesseg, magassag, |x, y| {
            let x = u64::from(x);
            let y = u64::from(y);
            Rgb([
                ((67 * x + 29 * y + 11) % 256) as u8,
                ((17 * x + 83 * y + 37) % 256) as u8,
                ((113 * x + 41 * y + 73) % 256) as u8,
            ])
        })
    }

    fn rgb(hex: &str) -> Rgb<u8> {
        assert_eq!(hex.len(), 6, "Hibás RGB-hexa: {hex}");
        let mut csatornak = [0; 3];
        for (index, csatorna) in csatornak.iter_mut().enumerate() {
            let kezdet = index * 2;
            let ertek = u8::from_str_radix(&hex[kezdet..kezdet + 2], 16);
            assert!(ertek.is_ok(), "Hibás RGB-hexa: {hex}");
            *csatorna = ertek.unwrap_or_default();
        }
        Rgb(csatornak)
    }

    fn hex_bajtok(hex: &str) -> Vec<u8> {
        assert_eq!(hex.len() % 2, 0, "Páratlan hexabájtszám");
        (0..hex.len())
            .step_by(2)
            .map(|index| {
                let ertek = u8::from_str_radix(&hex[index..index + 2], 16);
                assert!(ertek.is_ok(), "Hibás hexabájt: {hex}");
                ertek.unwrap_or_default()
            })
            .collect()
    }

    fn mezo<'a>(mezok: &mut impl Iterator<Item = &'a str>, nev: &str) -> &'a str {
        let ertek = mezok.next();
        assert!(ertek.is_some(), "Hiányzó táblamező: {nev}");
        ertek.unwrap_or_default()
    }

    fn u32_mezo(szoveg: &str, nev: &str) -> u32 {
        let ertek = szoveg.parse::<u32>();
        assert!(ertek.is_ok(), "Hibás táblamező: {nev} ({szoveg})");
        ertek.unwrap_or_default()
    }

    fn parameter(ertekek: &[&str]) -> Vec<String> {
        ertekek.iter().map(|ertek| (*ertek).to_owned()).collect()
    }

    fn teljes_hash(kep: &RgbImage) -> (String, String) {
        let mut fnv = 0xcbf29ce484222325u64;
        let mut sulyozott = 0u64;
        for (index, byte) in kep.as_raw().iter().enumerate() {
            fnv = (fnv ^ u64::from(*byte)).wrapping_mul(0x100000001b3);
            sulyozott = sulyozott.wrapping_add((index as u64 + 1) * u64::from(*byte));
        }
        (format!("{fnv:016x}"), format!("{sulyozott:016x}"))
    }

    #[test]
    fn picasapy_teljes_lanc_elvarasai_egyeznek() {
        let bitre_sorok = PICASAPY_BITRE_ELVARASOK
            .lines()
            .filter(|sor| !sor.is_empty())
            .count();
        assert_eq!(bitre_sorok, 5, "a teljes lánc BITRE-esetei hiányosak");

        let mut darab = 0;
        for sor in PICASAPY_ELVARASOK.trim().lines() {
            let mut mezok = sor.splitn(7, '|');
            let nev = mezo(&mut mezok, "név");
            let szelesseg = u32_mezo(mezo(&mut mezok, "szélesség"), "szélesség");
            let magassag = u32_mezo(mezo(&mut mezok, "magasság"), "magasság");
            let lanc = mezo(&mut mezok, "lánc");
            let pontok = mezo(&mut mezok, "képpontok");
            let vart_fnv = mezo(&mut mezok, "FNV");
            let vart_sulyozott = mezo(&mut mezok, "súlyozott hash");
            let bemenet = forras(nev, szelesseg, magassag);
            let eredmeny = crate::alkalmaz(lanc, &bemenet);
            assert!(eredmeny.is_ok(), "{nev}: a lánc hibát adott: {eredmeny:?}");
            let eredmeny = eredmeny.unwrap_or_default();
            assert_eq!(eredmeny.dimensions(), bemenet.dimensions(), "{nev}");
            for pont in pontok.split(';') {
                let mut adatok = pont.split(',');
                let x = u32_mezo(mezo(&mut adatok, "x"), "x");
                let y = u32_mezo(mezo(&mut adatok, "y"), "y");
                let vart_kimenet = rgb(mezo(&mut adatok, "kimeneti RGB"));
                assert_eq!(eredmeny.get_pixel(x, y), &vart_kimenet, "{nev} ({x},{y})");
            }
            assert_eq!(
                teljes_hash(&eredmeny),
                (vart_fnv.to_owned(), vart_sulyozott.to_owned()),
                "{nev} teljes képe"
            );
            let szelesseg_szoveg = szelesseg.to_string();
            let magassag_szoveg = magassag.to_string();
            if let Some(bit_sor) = PICASAPY_BITRE_ELVARASOK.lines().find(|bit_sor| {
                let mut mezok = bit_sor.split('|');
                mezok.next() == Some(nev)
                    && mezok.next() == Some(szelesseg_szoveg.as_str())
                    && mezok.next() == Some(magassag_szoveg.as_str())
                    && mezok.next() == Some(lanc)
            }) {
                let vart = bit_sor.splitn(5, '|').nth(4).unwrap_or_default();
                assert_eq!(eredmeny.as_raw(), &hex_bajtok(vart), "{nev} teljes bájtsora");
            }
            darab += 1;
        }
        assert_eq!(darab, 37);
    }

    #[test]
    fn parameterek_hianya_uressege_hibaja_es_neve_a_picasapy_szerint_viselkedik() {
        let kep = forras("parameter", 9, 7);
        let alap = alkalmaz(&kep, &[]);
        assert_eq!(alap, crate::alkalmaz("unsharp2=1;", &kep));
        assert_ne!(alap, Ok(kep.clone()));

        assert!(matches!(
            alkalmaz(&kep, &parameter(&["0.5", "nan"])),
            Err(Hiba::HibasParameter { effekt, .. }) if effekt == "unsharp2"
        ));
        assert_eq!(
            alkalmaz(&kep, &parameter(&["0.5", " 0.8 "])),
            alkalmaz(&kep, &parameter(&["0.5"]))
        );

        let elso_kettos = alkalmaz(&kep, &parameter(&["0.2", "0.8"]));
        assert_eq!(elso_kettos, alkalmaz(&kep, &parameter(&["0.2"])));
        assert_ne!(elso_kettos, alkalmaz(&kep, &parameter(&["0.8"])));
        assert_eq!(
            alkalmaz(&kep, &parameter(&["  0.5  "])),
            alkalmaz(&kep, &parameter(&["0.5"]))
        );

        for ertekek in [
            &[""][..],
            &["nem-szam"][..],
            &["nan"][..],
            &["0.5", ""][..],
            &["0.5", "x"][..],
        ] {
            assert!(matches!(
                alkalmaz(&kep, &parameter(ertekek)),
                Err(Hiba::HibasParameter { effekt, .. }) if effekt == "unsharp2"
            ));
        }

        for lanc in [
            "unsharp2=1,;",
            "unsharp2=1,nem-szam;",
            "unsharp2=1,nan;",
            "unsharp2=1,0.5,;",
            "unsharp2=1,0.5,,;",
            "unsharp2=1,0.5,x;",
        ] {
            assert_eq!(crate::alkalmaz(lanc, &kep), Ok(kep.clone()), "{lanc}");
        }

        let tobb_parameter = crate::lanc::ertelmez("unsharp2=1,0.3,0.5;");
        assert!(tobb_parameter.lepesek.is_empty());
        assert!(tobb_parameter.elvagva.is_some());
        assert_eq!(crate::alkalmaz("unsharp2=1,0.3,0.5;", &kep), Ok(kep));
    }

    #[test]
    fn tartomanyok_es_nem_veges_parameterek_a_picasapy_szerint_viselkednek() {
        let kep = forras("tartomany", 9, 7);
        let nulla = crate::alkalmaz("unsharp2=1,0;", &kep);
        let harom = crate::alkalmaz("unsharp2=1,3;", &kep);
        assert_eq!(nulla, Ok(kep.clone()));
        assert_ne!(harom, Ok(kep.clone()));
        assert_eq!(crate::alkalmaz("unsharp2=1,-1;", &kep), nulla);
        assert_eq!(crate::alkalmaz("unsharp2=1,4;", &kep), harom);
        assert_eq!(crate::alkalmaz("unsharp2=1,inf;", &kep), harom);
        assert_eq!(crate::alkalmaz("unsharp2=1,-inf;", &kep), nulla);
        assert_eq!(crate::alkalmaz("unsharp2=1,1e999;", &kep), harom);
        assert_eq!(crate::alkalmaz("unsharp2=1,nan;", &kep), Ok(kep));
    }

    #[test]
    fn az_unsharp2_a_kozos_elesitesi_szamitast_hasznalja() {
        let kep = forras("kozos", 9, 7);
        assert_eq!(
            super::super::_effekt_unsharp::unsharp_alkalmaz(&kep, 1.5),
            crate::alkalmaz("unsharp2=1,1.5;", &kep).unwrap_or_default()
        );
    }
}
