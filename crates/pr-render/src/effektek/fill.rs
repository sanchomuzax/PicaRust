pub const NEV: &str = "fill";
pub const LANC_NEV: &str = "fill";

pub fn alkalmaz(
    kep: &image::RgbImage,
    parameterek: &[String],
) -> Result<image::RgbImage, crate::Hiba> {
    let ertekek = parameterek
        .iter()
        .map(|nyers| szam(nyers).ok_or_else(|| hibas_parameter(nyers)))
        .collect::<Result<Vec<_>, _>>()?;
    let Some(ertek) = ertekek.first().copied() else {
        return Err(hibas_parameter(""));
    };
    let ertek = ertek.clamp(0.0, 1.0);
    Ok(alkalmaz_erosseget(kep, ertek))
}

fn szam(nyers: &str) -> Option<f64> {
    nyers.trim().parse().ok()
}

fn hibas_parameter(nyers: &str) -> crate::Hiba {
    crate::Hiba::HibasParameter {
        effekt: NEV.to_owned(),
        ok: nyers.to_owned(),
    }
}

pub(super) fn alkalmaz_erosseget(kep: &image::RgbImage, ertek: f64) -> image::RgbImage {
    if ertek == 0.0 {
        return kep.clone();
    }
    let lut = fill_lut(ertek);
    let mut eredmeny = kep.clone();
    for pixel in eredmeny.pixels_mut() {
        let [voros, zold, kek] = pixel.0;
        let vilagossag = (u16::from(kek) + 2 * u16::from(zold) + u16::from(voros)) >> 2;
        let sulya = 0xff00_i32 - i32::from(vilagossag) * 256;
        for csatorna in &mut pixel.0 {
            let bemenet = i32::from(*csatorna);
            let delta = lut[*csatorna as usize].wrapping_sub(bemenet);
            let keveresi_tag = delta.wrapping_mul(sulya) >> 16;
            *csatorna = bemenet.wrapping_add(keveresi_tag).clamp(0, 255) as u8;
        }
    }
    eredmeny
}

fn fill_lut(ertek: f64) -> [i32; 256] {
    if ertek.is_nan() {
        return [i32::MIN; 256];
    }
    let gamma = 1.0 / ((1.0 - ertek) * 0.7 + 0.3);
    let kitevo = 1.0 / (gamma * 0.7 + 0.3);
    std::array::from_fn(|szint| {
        let alap = (szint as f64 * gamma / 255.0).powf(kitevo);
        (255.0 * alap.min(256.0)).round_ties_even() as i32
    })
}

#[cfg(test)]
mod tesztek {
    use super::{alkalmaz, NEV};
    use image::{Rgb, RgbImage};

    // A beágyazott tábla a PicasaPy 0740144f teljes `parse_filters` + `apply_filters` láncából származik.
    // Előállítás a PicaRust gyökeréből; a parancs teljes kimenete a következő konstansokat adja.
    // ```sh
    // : "${PICASAPY_REPO:?Állítsd a PICASAPY_REPO változót egy helyi PicasaPy-klónra}"
    // mkdir -p .tmp/picasapy-fill
    // git -C "$PICASAPY_REPO" archive 0740144f550d87ebb29e5e62cfdb70683f141ad2 src/picasapy | tar -x -C .tmp/picasapy-fill
    // PYTHONDONTWRITEBYTECODE=1 PYTHONPATH=.tmp/picasapy-fill/src python3 - <<'PY' | sed 's/^/    /' > .tmp/picasapy-fill/table.rs
    // import logging
    // import warnings
    // import numpy as np
    // from picasapy.ini.filters import parse_filters
    // from picasapy.render.chain import apply_filters
    // 
    // logging.disable(logging.CRITICAL)
    // warnings.filterwarnings("ignore", category=RuntimeWarning)
    // pixels = np.array([[0,0,0],[1,1,1],[2,3,4],[4,0,0],[4,0,1],[10,20,30],[32,64,96],[81,139,204],[127,128,129],[200,80,20],[217,0,0],[255,0,0],[0,255,0],[0,0,255],[254,255,255],[255,255,255]], dtype=np.uint8)[None,:,:]
    // chains = [
    //     "fill=1,0.125;", "fill=1,0.41576904603375126;", "fill=1,0.5;",
    //     "fill=1,0.9;", "fill=1,1;", "fill=1,-0.5;", "fill=1,1.5;",
    //     "fill=1,nan;", "fill=1,NaN;", "fill=1,NAN;", "fill=1,+nan;",
    //     "fill=1,+NaN;", "fill=1,-nan;", "fill=1,-NaN;", "fill=1,inf;",
    //     "fill=1,INF;", "fill=1,Infinity;", "fill=1,infinity;", "fill=1,+inf;",
    //     "fill=1,+Infinity;", "fill=1,-inf;", "fill=1,-Infinity;",
    //     "fill=1,0.5,;", "fill=1, 0.5 ;", "fill=1,0.5,x;", "fill=1,0.125,0.5;",
    // ]
    // 
    // def print_pixels(image):
    //     print("        [")
    //     for start in range(0, len(image), 4):
    //         values = ", ".join(f"[{int(r)}, {int(g)}, {int(b)}]" for r, g, b in image[start:start + 4])
    //         print(f"            {values},")
    //     print("        ],")
    // 
    // print("const PICASAPY_TABLA: &[(&str, [[u8; 3]; 16])] = &[")
    // for chain in chains:
    //     image = apply_filters(pixels.copy(), tuple(parse_filters(chain))).image[0]
    //     print("    (")
    //     print('        "'+chain+'",')
    //     print_pixels(image)
    //     print("    ),")
    // print("];")
    // gray = np.arange(256, dtype=np.uint8)
    // gray = np.stack([gray, gray, gray], axis=-1)[None, :, :]
    // output = apply_filters(gray.copy(), tuple(parse_filters("fill=1,0.5;"))).image[0, :, 0]
    // print("const PICASAPY_SZURKE_05: [u8; 256] = [")
    // for start in range(0, 256, 16):
    //     print("    "+", ".join(str(int(value)) for value in output[start:start + 16])+",")
    // print("];")
    // tie = np.array([[[1,0,0]]], dtype=np.uint8)
    // tie_output = apply_filters(tie.copy(), tuple(parse_filters("fill=1,0.41576904603375126;"))).image[0, 0]
    // print("const PICASAPY_TIE: [u8; 3] = ["+", ".join(str(int(value)) for value in tie_output)+"];")
    // large = np.tile(np.stack([np.arange(256, dtype=np.uint8)] * 3, axis=-1), (768, 4, 1))
    // large_output = apply_filters(large.copy(), tuple(parse_filters("fill=1,0.5;"))).image
    // fnv = 0xcbf29ce484222325
    // weighted = 0
    // for index, value in enumerate(large_output.reshape(-1)):
    //     fnv = ((fnv ^ int(value)) * 0x100000001b3) & 0xffffffffffffffff
    //     weighted = (weighted + (index + 1) * int(value)) & 0xffffffffffffffff
    // print("const PICASAPY_NAGY_MERET: (u32, u32) = (1024, 768);")
    // print(f"const PICASAPY_NAGY_FNV: u64 = 0x{fnv:016x};")
    // print(f"const PICASAPY_NAGY_SULYOZOTT: u64 = 0x{weighted:016x};")
    // PY
    // cat .tmp/picasapy-fill/table.rs
    // ```
    const PIXEL_BEMENET: [[u8; 3]; 16] = [
            [0, 0, 0],
            [1, 1, 1],
            [2, 3, 4],
            [4, 0, 0],
            [4, 0, 1],
            [10, 20, 30],
            [32, 64, 96],
            [81, 139, 204],
            [127, 128, 129],
            [200, 80, 20],
            [217, 0, 0],
            [255, 0, 0],
            [0, 255, 0],
            [0, 0, 255],
            [254, 255, 255],
            [255, 255, 255],
        ];

    const PICASAPY_TABLA: &[(&str, [[u8; 3]; 16])] = &[
        (
            "fill=1,0.125;",
            [
                [0, 0, 0], [1, 1, 1], [2, 3, 5], [5, 0, 0],
                [5, 0, 1], [12, 25, 36], [37, 72, 107], [87, 147, 213],
                [135, 136, 137], [213, 88, 23], [234, 0, 0], [255, 0, 0],
                [0, 255, 0], [0, 0, 255], [254, 255, 255], [255, 255, 255],
            ],
        ),
        (
            "fill=1,0.41576904603375126;",
            [
                [0, 0, 0], [3, 3, 3], [7, 10, 12], [12, 0, 0],
                [12, 0, 3], [25, 43, 60], [57, 101, 140], [106, 169, 238],
                [160, 161, 162], [247, 114, 36], [255, 0, 0], [255, 0, 0],
                [0, 255, 0], [0, 0, 255], [254, 255, 255], [255, 255, 255],
            ],
        ),
        (
            "fill=1,0.5;",
            [
                [0, 0, 0], [5, 5, 5], [9, 13, 16], [16, 0, 0],
                [16, 0, 5], [31, 52, 70], [65, 111, 152], [112, 177, 245],
                [168, 169, 170], [255, 123, 41], [255, 0, 0], [255, 0, 0],
                [0, 255, 0], [0, 0, 255], [254, 255, 255], [255, 255, 255],
            ],
        ),
        (
            "fill=1,0.9;",
            [
                [0, 0, 0], [31, 31, 31], [43, 52, 59], [59, 0, 0],
                [59, 0, 31], [85, 117, 141], [124, 175, 216], [151, 213, 255],
                [208, 209, 210], [255, 178, 86], [255, 0, 0], [255, 0, 0],
                [0, 255, 0], [0, 0, 255], [254, 255, 255], [255, 255, 255],
            ],
        ),
        (
            "fill=1,1;",
            [
                [0, 0, 0], [48, 48, 48], [63, 73, 81], [82, 0, 0],
                [82, 0, 48], [109, 142, 166], [144, 193, 231], [161, 220, 255],
                [217, 218, 219], [255, 191, 103], [255, 0, 0], [255, 0, 0],
                [0, 255, 0], [0, 0, 255], [254, 255, 255], [255, 255, 255],
            ],
        ),
        (
            "fill=1,-0.5;",
            [
                [0, 0, 0], [1, 1, 1], [2, 3, 4], [4, 0, 0],
                [4, 0, 1], [10, 20, 30], [32, 64, 96], [81, 139, 204],
                [127, 128, 129], [200, 80, 20], [217, 0, 0], [255, 0, 0],
                [0, 255, 0], [0, 0, 255], [254, 255, 255], [255, 255, 255],
            ],
        ),
        (
            "fill=1,1.5;",
            [
                [0, 0, 0], [48, 48, 48], [63, 73, 81], [82, 0, 0],
                [82, 0, 48], [109, 142, 166], [144, 193, 231], [161, 220, 255],
                [217, 218, 219], [255, 191, 103], [255, 0, 0], [255, 0, 0],
                [0, 255, 0], [0, 0, 255], [254, 255, 255], [255, 255, 255],
            ],
        ),
        (
            "fill=1,nan;",
            [
                [0, 0, 0], [0, 0, 0], [0, 0, 0], [0, 0, 0],
                [0, 0, 0], [0, 1, 2], [8, 16, 24], [44, 76, 112],
                [63, 64, 65], [75, 30, 7], [46, 0, 0], [63, 0, 0],
                [0, 127, 0], [0, 0, 63], [253, 254, 254], [255, 255, 255],
            ],
        ),
        (
            "fill=1,NaN;",
            [
                [0, 0, 0], [0, 0, 0], [0, 0, 0], [0, 0, 0],
                [0, 0, 0], [0, 1, 2], [8, 16, 24], [44, 76, 112],
                [63, 64, 65], [75, 30, 7], [46, 0, 0], [63, 0, 0],
                [0, 127, 0], [0, 0, 63], [253, 254, 254], [255, 255, 255],
            ],
        ),
        (
            "fill=1,NAN;",
            [
                [0, 0, 0], [0, 0, 0], [0, 0, 0], [0, 0, 0],
                [0, 0, 0], [0, 1, 2], [8, 16, 24], [44, 76, 112],
                [63, 64, 65], [75, 30, 7], [46, 0, 0], [63, 0, 0],
                [0, 127, 0], [0, 0, 63], [253, 254, 254], [255, 255, 255],
            ],
        ),
        (
            "fill=1,+nan;",
            [
                [0, 0, 0], [0, 0, 0], [0, 0, 0], [0, 0, 0],
                [0, 0, 0], [0, 1, 2], [8, 16, 24], [44, 76, 112],
                [63, 64, 65], [75, 30, 7], [46, 0, 0], [63, 0, 0],
                [0, 127, 0], [0, 0, 63], [253, 254, 254], [255, 255, 255],
            ],
        ),
        (
            "fill=1,+NaN;",
            [
                [0, 0, 0], [0, 0, 0], [0, 0, 0], [0, 0, 0],
                [0, 0, 0], [0, 1, 2], [8, 16, 24], [44, 76, 112],
                [63, 64, 65], [75, 30, 7], [46, 0, 0], [63, 0, 0],
                [0, 127, 0], [0, 0, 63], [253, 254, 254], [255, 255, 255],
            ],
        ),
        (
            "fill=1,-nan;",
            [
                [0, 0, 0], [0, 0, 0], [0, 0, 0], [0, 0, 0],
                [0, 0, 0], [0, 1, 2], [8, 16, 24], [44, 76, 112],
                [63, 64, 65], [75, 30, 7], [46, 0, 0], [63, 0, 0],
                [0, 127, 0], [0, 0, 63], [253, 254, 254], [255, 255, 255],
            ],
        ),
        (
            "fill=1,-NaN;",
            [
                [0, 0, 0], [0, 0, 0], [0, 0, 0], [0, 0, 0],
                [0, 0, 0], [0, 1, 2], [8, 16, 24], [44, 76, 112],
                [63, 64, 65], [75, 30, 7], [46, 0, 0], [63, 0, 0],
                [0, 127, 0], [0, 0, 63], [253, 254, 254], [255, 255, 255],
            ],
        ),
        (
            "fill=1,inf;",
            [
                [0, 0, 0], [48, 48, 48], [63, 73, 81], [82, 0, 0],
                [82, 0, 48], [109, 142, 166], [144, 193, 231], [161, 220, 255],
                [217, 218, 219], [255, 191, 103], [255, 0, 0], [255, 0, 0],
                [0, 255, 0], [0, 0, 255], [254, 255, 255], [255, 255, 255],
            ],
        ),
        (
            "fill=1,INF;",
            [
                [0, 0, 0], [48, 48, 48], [63, 73, 81], [82, 0, 0],
                [82, 0, 48], [109, 142, 166], [144, 193, 231], [161, 220, 255],
                [217, 218, 219], [255, 191, 103], [255, 0, 0], [255, 0, 0],
                [0, 255, 0], [0, 0, 255], [254, 255, 255], [255, 255, 255],
            ],
        ),
        (
            "fill=1,Infinity;",
            [
                [0, 0, 0], [48, 48, 48], [63, 73, 81], [82, 0, 0],
                [82, 0, 48], [109, 142, 166], [144, 193, 231], [161, 220, 255],
                [217, 218, 219], [255, 191, 103], [255, 0, 0], [255, 0, 0],
                [0, 255, 0], [0, 0, 255], [254, 255, 255], [255, 255, 255],
            ],
        ),
        (
            "fill=1,infinity;",
            [
                [0, 0, 0], [48, 48, 48], [63, 73, 81], [82, 0, 0],
                [82, 0, 48], [109, 142, 166], [144, 193, 231], [161, 220, 255],
                [217, 218, 219], [255, 191, 103], [255, 0, 0], [255, 0, 0],
                [0, 255, 0], [0, 0, 255], [254, 255, 255], [255, 255, 255],
            ],
        ),
        (
            "fill=1,+inf;",
            [
                [0, 0, 0], [48, 48, 48], [63, 73, 81], [82, 0, 0],
                [82, 0, 48], [109, 142, 166], [144, 193, 231], [161, 220, 255],
                [217, 218, 219], [255, 191, 103], [255, 0, 0], [255, 0, 0],
                [0, 255, 0], [0, 0, 255], [254, 255, 255], [255, 255, 255],
            ],
        ),
        (
            "fill=1,+Infinity;",
            [
                [0, 0, 0], [48, 48, 48], [63, 73, 81], [82, 0, 0],
                [82, 0, 48], [109, 142, 166], [144, 193, 231], [161, 220, 255],
                [217, 218, 219], [255, 191, 103], [255, 0, 0], [255, 0, 0],
                [0, 255, 0], [0, 0, 255], [254, 255, 255], [255, 255, 255],
            ],
        ),
        (
            "fill=1,-inf;",
            [
                [0, 0, 0], [1, 1, 1], [2, 3, 4], [4, 0, 0],
                [4, 0, 1], [10, 20, 30], [32, 64, 96], [81, 139, 204],
                [127, 128, 129], [200, 80, 20], [217, 0, 0], [255, 0, 0],
                [0, 255, 0], [0, 0, 255], [254, 255, 255], [255, 255, 255],
            ],
        ),
        (
            "fill=1,-Infinity;",
            [
                [0, 0, 0], [1, 1, 1], [2, 3, 4], [4, 0, 0],
                [4, 0, 1], [10, 20, 30], [32, 64, 96], [81, 139, 204],
                [127, 128, 129], [200, 80, 20], [217, 0, 0], [255, 0, 0],
                [0, 255, 0], [0, 0, 255], [254, 255, 255], [255, 255, 255],
            ],
        ),
        (
            "fill=1,0.5,;",
            [
                [0, 0, 0], [1, 1, 1], [2, 3, 4], [4, 0, 0],
                [4, 0, 1], [10, 20, 30], [32, 64, 96], [81, 139, 204],
                [127, 128, 129], [200, 80, 20], [217, 0, 0], [255, 0, 0],
                [0, 255, 0], [0, 0, 255], [254, 255, 255], [255, 255, 255],
            ],
        ),
        (
            "fill=1, 0.5 ;",
            [
                [0, 0, 0], [5, 5, 5], [9, 13, 16], [16, 0, 0],
                [16, 0, 5], [31, 52, 70], [65, 111, 152], [112, 177, 245],
                [168, 169, 170], [255, 123, 41], [255, 0, 0], [255, 0, 0],
                [0, 255, 0], [0, 0, 255], [254, 255, 255], [255, 255, 255],
            ],
        ),
        (
            "fill=1,0.5,x;",
            [
                [0, 0, 0], [1, 1, 1], [2, 3, 4], [4, 0, 0],
                [4, 0, 1], [10, 20, 30], [32, 64, 96], [81, 139, 204],
                [127, 128, 129], [200, 80, 20], [217, 0, 0], [255, 0, 0],
                [0, 255, 0], [0, 0, 255], [254, 255, 255], [255, 255, 255],
            ],
        ),
        (
            "fill=1,0.125,0.5;",
            [
                [0, 0, 0], [1, 1, 1], [2, 3, 4], [4, 0, 0],
                [4, 0, 1], [10, 20, 30], [32, 64, 96], [81, 139, 204],
                [127, 128, 129], [200, 80, 20], [217, 0, 0], [255, 0, 0],
                [0, 255, 0], [0, 0, 255], [254, 255, 255], [255, 255, 255],
            ],
        ),
    ];
    const PICASAPY_SZURKE_05: [u8; 256] = [
        0, 5, 9, 13, 16, 19, 22, 25, 27, 30, 32, 34, 36, 38, 40, 43,
        44, 46, 48, 50, 52, 53, 55, 57, 59, 60, 61, 63, 65, 66, 68, 69,
        71, 72, 74, 75, 77, 78, 79, 81, 82, 83, 85, 86, 87, 89, 90, 91,
        93, 94, 95, 96, 97, 98, 100, 101, 102, 103, 104, 105, 107, 107, 109, 110,
        111, 112, 113, 114, 116, 116, 117, 119, 119, 121, 122, 122, 124, 124, 126, 127,
        127, 129, 129, 130, 132, 132, 133, 134, 135, 136, 137, 138, 139, 140, 141, 141,
        143, 143, 144, 145, 146, 147, 148, 149, 150, 150, 151, 152, 153, 154, 154, 156,
        156, 157, 158, 159, 159, 160, 161, 162, 163, 163, 164, 165, 166, 167, 167, 168,
        169, 170, 171, 171, 172, 173, 174, 174, 175, 176, 176, 177, 178, 179, 179, 180,
        181, 181, 183, 183, 184, 185, 185, 186, 187, 188, 188, 189, 190, 190, 191, 192,
        193, 193, 194, 194, 195, 196, 196, 197, 198, 199, 199, 200, 201, 201, 202, 203,
        203, 204, 205, 206, 206, 207, 207, 208, 209, 209, 210, 211, 211, 212, 213, 214,
        214, 215, 215, 216, 217, 217, 218, 219, 219, 220, 221, 221, 222, 223, 223, 224,
        225, 225, 226, 226, 227, 228, 228, 229, 230, 230, 231, 232, 232, 233, 233, 234,
        235, 235, 236, 237, 237, 238, 239, 239, 240, 241, 241, 242, 242, 243, 244, 244,
        245, 246, 246, 247, 248, 248, 249, 249, 250, 251, 251, 252, 253, 253, 254, 255,
    ];
    const PICASAPY_TIE: [u8; 3] = [3, 0, 0];
    const PICASAPY_NAGY_MERET: (u32, u32) = (1024, 768);
    const PICASAPY_NAGY_FNV: u64 = 0x131fd0494b5b4325;
    const PICASAPY_NAGY_SULYOZOTT: u64 = 0x000190dbb9526800;

    fn bemenet() -> RgbImage {
        RgbImage::from_fn(PIXEL_BEMENET.len() as u32, 1, |x, _| {
            Rgb(PIXEL_BEMENET[x as usize])
        })
    }

    #[test]
    fn teljes_lanc_parametertabla_egyezik_a_futtatott_picasapy_kimenettel() {
        for (lanc, pixelek) in PICASAPY_TABLA {
            let vart = RgbImage::from_fn(pixelek.len() as u32, 1, |x, _| {
                Rgb(pixelek[x as usize])
            });
            assert_eq!(crate::alkalmaz(lanc, &bemenet()), Ok(vart), "{lanc}");
        }
    }

    #[test]
    fn hianyzo_ures_es_nem_szam_erossegnel_a_lanc_kihagyja_a_lepest() {
        let kep = bemenet();
        for lanc in [
            "fill=1;",
            "fill=1,;",
            "fill=1,nem_szam;",
            "fill=1,0.5,;",
            "fill=1,0.5,x;",
        ] {
            assert_eq!(crate::alkalmaz(lanc, &kep), Ok(kep.clone()), "{lanc}");
        }
        for parameterek in [
            vec![],
            vec![String::new()],
            vec!["0.5".to_owned(), String::new()],
            vec!["0.5".to_owned(), "x".to_owned()],
            vec!["nem_szam".to_owned()],
        ] {
            assert!(matches!(
                alkalmaz(&kep, &parameterek),
                Err(crate::Hiba::HibasParameter { ref effekt, .. }) if effekt == NEV
            ));
        }
        let vart = RgbImage::from_fn(PIXEL_BEMENET.len() as u32, 1, |x, _| {
            Rgb(PICASAPY_TABLA[0].1[x as usize])
        });
        assert_eq!(
            alkalmaz(&bemenet(), &["0.125".to_owned(), "0.5".to_owned()]),
            Ok(vart)
        );
    }

    #[test]
    fn tartomanyon_kivuli_erteket_a_teljes_lanc_a_szelsore_vagja() {
        let kep = bemenet();
        assert_eq!(
            crate::alkalmaz("fill=1,-0.5;", &kep),
            crate::alkalmaz("fill=1,0;", &kep)
        );
        assert_eq!(
            crate::alkalmaz("fill=1,1.5;", &kep),
            crate::alkalmaz("fill=1,1;", &kep)
        );
    }

    #[test]
    fn kerekitesi_felerteknel_a_ties_even_eredmeny_egyezik_a_picasapy_lancaval() {
        let bemenet = RgbImage::from_pixel(1, 1, Rgb([1, 0, 0]));
        let vart = RgbImage::from_pixel(1, 1, Rgb(PICASAPY_TIE));

        assert_eq!(
            crate::alkalmaz("fill=1,0.41576904603375126;", &bemenet),
            Ok(vart)
        );
    }

    #[test]
    fn szeles_szurketartomany_picasapy_kimenete() {
        let bemenet = RgbImage::from_fn(256, 1, |x, _| Rgb([x as u8; 3]));
        let vart = RgbImage::from_fn(256, 1, |x, _| {
            let ertek = PICASAPY_SZURKE_05[x as usize];
            Rgb([ertek; 3])
        });
        assert_eq!(alkalmaz(&bemenet, &["0.5".to_owned()]), Ok(vart));
    }

    fn ellenorzoosszeg(kep: &RgbImage) -> (u64, u64) {
        let mut fnv = 0xcbf29ce484222325_u64;
        let mut sulyozott = 0_u64;
        for (index, byte) in kep.as_raw().iter().enumerate() {
            fnv = (fnv ^ u64::from(*byte)).wrapping_mul(0x100000001b3);
            sulyozott = sulyozott.wrapping_add((index as u64 + 1) * u64::from(*byte));
        }
        (fnv, sulyozott)
    }

    #[test]
    fn nagy_kepen_a_picasapy_teljes_lanc_ellenorzoosszege_egyezik() {
        let (szelesseg, magassag) = PICASAPY_NAGY_MERET;
        let bemenet = RgbImage::from_fn(szelesseg, magassag, |x, _| Rgb([x as u8; 3]));
        let eredmeny = match crate::alkalmaz("fill=1,0.5;", &bemenet) {
            Ok(eredmeny) => eredmeny,
            Err(_) => RgbImage::new(szelesseg, magassag),
        };
        assert_eq!(
            ellenorzoosszeg(&eredmeny),
            (PICASAPY_NAGY_FNV, PICASAPY_NAGY_SULYOZOTT)
        );
    }
}
