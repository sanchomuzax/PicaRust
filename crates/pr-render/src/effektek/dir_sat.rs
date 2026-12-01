// PicasaPy 0740144f mért teljes láncának pixel-összevetése.
// Újragenerálás a PicasaPy gyökeréből, a fájl alatti esetlistából:
// PICAPY_SRC=/path/to/PicasaPy
// mkdir -p .tmp/picasapy-0740144f && git -C "$PICAPY_SRC" archive 0740144f src/picasapy | tar -x -C .tmp/picasapy-0740144f && PYTHONPATH=.tmp/picasapy-0740144f/src "$PICAPY_SRC/.venv/bin/python" - <<'PY'
// A kimenet a MEROTABLA bájtjaival egyezik, a kihagyott esetekkel együtt.
// import csv
// import contextlib
// import io
// import sys
// import warnings
// import numpy as np
// from picasapy.ini.filters import parse_filters
// from picasapy.render.chain import apply_filters
// 
// CASES = [
//     ("alap", 5, 3, "dir_sat=1;", [(0, 1), (2, 1), (4, 1)], {}),
//     ("vizszintes", 5, 3, "dir_sat=1,0.5,0;", [(x, 1) for x in range(5)], {}),
//     ("fuggoleges", 4, 6, "dir_sat=1,0,-0.75;", [(1, y) for y in range(6)], {}),
//     ("atlos", 6, 4, "dir_sat=1,0.75,-0.25;", [(0, 0), (3, 1), (5, 3), (2, 2), (5, 0), (0, 3)], {}),
//     ("csuszka_hataron_tul", 7, 5, "dir_sat=1,2,-2;", [(0, 0), (1, 0), (3, 2), (5, 4), (6, 4)], {}),
//     ("csuszka_hatar", 5, 3, "dir_sat=1,1,-1;", [(0, 0), (4, 0), (0, 2), (4, 2)], {}),
//     ("egy_sor", 1, 7, "dir_sat=1,0,1;", [(0, y) for y in range(7)], {}),
//     ("egy_oszlop", 7, 1, "dir_sat=1,-1,0;", [(x, 0) for x in range(7)], {}),
//     ("nagy_nemnegyzet", 257, 131, "dir_sat=1,0.3333333333333333,0.6666666666666666;", [(0, 0), (1, 0), (127, 64), (128, 65), (255, 130), (256, 130), (256, 0), (0, 130)], {}),
//     ("kerekitesi_fel", 3, 3, "dir_sat=1,0.0078125,0;", [(0, 1), (2, 1)], {(0, 1): (255, 100, 6), (2, 1): (255, 100, 6)}),
//     ("suly_felpixel_csonkitas", 3, 3, "dir_sat=1,0.01171875,0;", [(0, 1), (2, 1)], {}),
//     ("szelso_szinek", 5, 3, "dir_sat=1,0.5,-0.5;", [(0, 0), (1, 0), (2, 1), (3, 2), (4, 2)], {(0, 0): (0, 0, 0), (1, 0): (255, 255, 255), (2, 1): (255, 0, 0), (3, 2): (0, 255, 0), (4, 2): (0, 0, 255)}),
//     ("ures_vizszintes", 5, 3, "dir_sat=1,,0.5;", [(0, 0), (2, 1)], {}),
//     ("nem_szam_fuggoleges", 5, 3, "dir_sat=1,0.5,rossz;", [(0, 0), (2, 1)], {}),
//     ("nan", 5, 3, "dir_sat=1,nan,0.5;", [(0, 0), (2, 1), (4, 2)], {}),
//     ("pozitiv_vegtelen", 5, 3, "dir_sat=1,inf,0.5;", [(0, 1), (4, 1)], {}),
//     ("negativ_vegtelen", 5, 3, "dir_sat=1,0.5,-inf;", [(2, 0), (2, 2)], {}),
//     ("numerikusan_vegtelen", 5, 3, "dir_sat=1,1e999,0.5;", [(0, 1), (4, 1)], {}),
//     ("zaro_ures_felesleges", 5, 3, "dir_sat=1,0.5,0.25,;", [(0, 0), (2, 1), (4, 2)], {}),
//     ("ures_utolso_csuszka", 5, 3, "dir_sat=1,0.5,;", [(0, 0), (2, 1)], {}),
//     ("tul_sok_param", 5, 3, "dir_sat=1,0.5,0.25,0.75;", [(0, 0), (2, 1)], {}),
//     ("osszeg_f32_paratlan", 7, 5, "dir_sat=1,0.1,0.7;", [(x, y) for y in range(5) for x in range(7)], {}),
//     ("osszeg_f32_paros", 8, 6, "dir_sat=1,0.1,0.7;", [(x, y) for y in range(6) for x in range(8)], {}),
//     ("szokozos_param", 7, 5, "dir_sat=1, 0.1 , 0.7 ;", [(x, y) for y in range(5) for x in range(7)], {}),
//     ("halmozott_rampa", 7, 5, "dir_sat=1,1,1;", [(x, y) for y in range(5) for x in range(7)], {}),
// ]
// 
// def kep(w, h, overrides):
//     a = np.empty((h, w, 3), dtype=np.uint8)
//     for y in range(h):
//         for x in range(w):
//             a[y, x] = ((x * 43 + y * 17 + 13) % 256,
//                        (x * 19 + y * 71 + 47) % 256,
//                        (x * 83 + y * 29 + 101) % 256)
//     if w and h:
//         a[0, 0] = (0, 0, 0)
//         a[-1, -1] = (255, 255, 255)
//     for (x, y), rgb in overrides.items():
//         a[y, x] = rgb
//     return a
// 
// writer = csv.writer(sys.stdout, delimiter="\t", lineterminator="\n")
// writer.writerow(("eset", "szelesseg", "magassag", "x", "y", "bemenet_rgb", "lanc", "kimenet_rgb", "allapot"))
// for nev, w, h, lanc, pontok, overrides in CASES:
//     bemenet = kep(w, h, overrides)
//     try:
//         with contextlib.redirect_stderr(io.StringIO()), warnings.catch_warnings():
//             warnings.simplefilter("ignore")
//             kimenet, kihagyott = apply_filters(bemenet, tuple(parse_filters(lanc)))
//         allapot = "kihagyva" if "dir_sat" in kihagyott else "futott"
//     except Exception as hiba:
//         kimenet = bemenet
//         allapot = f"hiba:{type(hiba).__name__}"
//     for x, y in pontok:
//         rgb = lambda p: "".join(f"{int(v):02x}" for v in p)
//         writer.writerow((nev, w, h, x, y, rgb(bemenet[y, x]), lanc, rgb(kimenet[y, x]), allapot))
// PY
//
// Az irányított effekt közös képpontonkénti rámpát használ.
// Minden paramétert a PicasaPy 0740144f teljes láncán mérünk.

pub const NEV: &str = "dir_sat";
pub const LANC_NEV: &str = "dir_sat";

const ALAPERTEK: f64 = 0.0;
const CSUSZKA_MINIMUM: f64 = -1.0;
const CSUSZKA_MAXIMUM: f64 = 1.0;
const LUMA_VOROS: i32 = 2;
const LUMA_ZOLD: i32 = 5;
const LUMA_KEK: i32 = 1;
const LUMA_ELTOLAS: u32 = 3;
const FIXPONT_ELTOLAS: u32 = 8;

pub fn alkalmaz(
    kep: &image::RgbImage,
    parameterek: &[String],
) -> Result<image::RgbImage, crate::Hiba> {
    let horizontal = super::_effekt_radtint::lebego(parameterek, 0, Some(ALAPERTEK), NEV)?;
    let vertical = super::_effekt_radtint::lebego(parameterek, 1, Some(ALAPERTEK), NEV)?;
    if kep.width() == 0 || kep.height() == 0 {
        return Ok(kep.clone());
    }

    let horizontal = horizontal.clamp(CSUSZKA_MINIMUM, CSUSZKA_MAXIMUM) as f32;
    let vertical = vertical.clamp(CSUSZKA_MINIMUM, CSUSZKA_MAXIMUM) as f32;
    let mut eredmeny = kep.clone();
    if horizontal.is_nan() || vertical.is_nan() {
        for pixel in eredmeny.pixels_mut() {
            *pixel = image::Rgb([0, 0, 0]);
        }
        return Ok(eredmeny);
    }

    let kozeppont_x = super::_effekt_dir_tint::kozeppont(kep.width(), 0.5, "x")?;
    let kozeppont_y = super::_effekt_dir_tint::kozeppont(kep.height(), 0.5, "y")?;
    let x_rampa = super::_effekt_dir_tint::tengelyrampa(kep.width(), horizontal, kozeppont_x);
    let y_rampa = super::_effekt_dir_tint::tengelyrampa(kep.height(), vertical, kozeppont_y);

    for (x, y, pixel) in eredmeny.enumerate_pixels_mut() {
        let suly = super::_effekt_dir_tint::tengelyrampa_suly(
            x_rampa[x as usize],
            y_rampa[y as usize],
        );
        let luma = (LUMA_VOROS * i32::from(pixel[0])
            + LUMA_ZOLD * i32::from(pixel[1])
            + LUMA_KEK * i32::from(pixel[2]))
            >> LUMA_ELTOLAS;

        for csatorna in &mut pixel.0 {
            let ertek = i32::from(*csatorna);
            let kulonbseg = ertek - luma;
            let kimenet = if suly < 0 {
                luma + ((kulonbseg * (suly + 256)) >> FIXPONT_ELTOLAS)
            } else {
                ertek + ((kulonbseg * suly) >> FIXPONT_ELTOLAS)
            };
            *csatorna = kimenet.clamp(0, 255) as u8;
        }
    }
    Ok(eredmeny)
}

#[cfg(test)]
mod tesztek {
    use super::alkalmaz;
    use crate::alkalmaz as alkalmaz_lanc;
    use image::{Rgb, RgbImage};

    const MEROTABLA: &str = r#"eset	szelesseg	magassag	x	y	bemenet_rgb	lanc	kimenet_rgb	allapot
alap	5	3	0	1	1e7682	dir_sat=1;	1e7682	futott
alap	5	3	2	1	749c28	dir_sat=1;	749c28	futott
alap	5	3	4	1	cac2ce	dir_sat=1;	cac2ce	futott
vizszintes	5	3	0	1	1e7682	dir_sat=1,0.5,0;	2e7079	futott
vizszintes	5	3	1	1	4989d5	dir_sat=1,0.5,0;	5088ca	futott
vizszintes	5	3	2	1	749c28	dir_sat=1,0.5,0;	749c28	futott
vizszintes	5	3	3	1	9faf7b	dir_sat=1,0.5,0;	9eb075	futott
vizszintes	5	3	4	1	cac2ce	dir_sat=1,0.5,0;	cbc1d0	futott
fuggoleges	4	6	1	0	3842b8	dir_sat=1,0,-0.75;	2f3ddf	futott
fuggoleges	4	6	1	1	4989d5	dir_sat=1,0,-0.75;	3a8ae9	futott
fuggoleges	4	6	1	2	5ad0f2	dir_sat=1,0,-0.75;	4ed3f9	futott
fuggoleges	4	6	1	3	6b170f	dir_sat=1,0,-0.75;	6b170f	futott
fuggoleges	4	6	1	4	7c5e2c	dir_sat=1,0,-0.75;	785e32	futott
fuggoleges	4	6	1	5	8da549	dir_sat=1,0,-0.75;	8ea05b	futott
atlos	6	4	0	0	000000	dir_sat=1,0.75,-0.25;	000000	futott
atlos	6	4	3	1	9faf7b	dir_sat=1,0.75,-0.25;	9eaf78	futott
atlos	6	4	5	3	ffffff	dir_sat=1,0.75,-0.25;	ffffff	futott
atlos	6	4	2	2	85e345	dir_sat=1,0.75,-0.25;	8bdd53	futott
atlos	6	4	5	0	e48e04	dir_sat=1,0.75,-0.25;	ff8c00	futott
atlos	6	4	0	3	4004bc	dir_sat=1,0.75,-0.25;	36147c	futott
csuszka_hataron_tul	7	5	0	0	000000	dir_sat=1,2,-2;	000000	futott
csuszka_hataron_tul	7	5	1	0	3842b8	dir_sat=1,2,-2;	3440c9	futott
csuszka_hataron_tul	7	5	3	2	b0f698	dir_sat=1,2,-2;	b0f698	futott
csuszka_hataron_tul	7	5	5	4	28aa78	dir_sat=1,2,-2;	36a379	futott
csuszka_hataron_tul	7	5	6	4	ffffff	dir_sat=1,2,-2;	ffffff	futott
csuszka_hatar	5	3	0	0	000000	dir_sat=1,1,-1;	000000	futott
csuszka_hatar	5	3	4	0	b97bb1	dir_sat=1,1,-1;	e165d1	futott
csuszka_hatar	5	3	0	2	2fbd9f	dir_sat=1,1,-1;	959595	futott
csuszka_hatar	5	3	4	2	ffffff	dir_sat=1,1,-1;	ffffff	futott
egy_sor	1	7	0	0	000000	dir_sat=1,0,1;	000000	futott
egy_sor	1	7	0	1	1e7682	dir_sat=1,0,1;	346f77	futott
egy_sor	1	7	0	2	2fbd9f	dir_sat=1,0,1;	3fb69d	futott
egy_sor	1	7	0	3	4004bc	dir_sat=1,0,1;	4004bc	futott
egy_sor	1	7	0	4	514bd9	dir_sat=1,0,1;	4e47ed	futott
egy_sor	1	7	0	5	6292f6	dir_sat=1,0,1;	5292ff	futott
egy_sor	1	7	0	6	ffffff	dir_sat=1,0,1;	ffffff	futott
egy_oszlop	7	1	0	0	000000	dir_sat=1,-1,0;	000000	futott
egy_oszlop	7	1	1	0	3842b8	dir_sat=1,-1,0;	303edb	futott
egy_oszlop	7	1	2	0	63550b	dir_sat=1,-1,0;	665500	futott
egy_oszlop	7	1	3	0	8e685e	dir_sat=1,-1,0;	8e685e	futott
egy_oszlop	7	1	4	0	b97bb1	dir_sat=1,-1,0;	b27eab	futott
egy_oszlop	7	1	5	0	e48e04	dir_sat=1,-1,0;	c88f33	futott
egy_oszlop	7	1	6	0	ffffff	dir_sat=1,-1,0;	ffffff	futott
nagy_nemnegyzet	257	131	0	0	000000	dir_sat=1,0.3333333333333333,0.6666666666666666;	000000	futott
nagy_nemnegyzet	257	131	1	0	3842b8	dir_sat=1,0.3333333333333333,0.6666666666666666;	424783	futott
nagy_nemnegyzet	257	131	127	64	a25cd2	dir_sat=1,0.3333333333333333,0.6666666666666666;	a15cd1	futott
nagy_nemnegyzet	257	131	128	65	deb642	dir_sat=1,0.3333333333333333,0.6666666666666666;	deb642	futott
nagy_nemnegyzet	257	131	255	130	842acc	dir_sat=1,0.3333333333333333,0.6666666666666666;	9b15ff	futott
nagy_nemnegyzet	257	131	256	130	ffffff	dir_sat=1,0.3333333333333333,0.6666666666666666;	ffffff	futott
nagy_nemnegyzet	257	131	256	0	0d2f65	dir_sat=1,0.3333333333333333,0.6666666666666666;	122e5b	futott
nagy_nemnegyzet	257	131	0	130	af3d1f	dir_sat=1,0.3333333333333333,0.6666666666666666;	bd3916	futott
kerekitesi_fel	3	3	0	1	ff6406	dir_sat=1,0.0078125,0;	fe6406	futott
kerekitesi_fel	3	3	2	1	ff6406	dir_sat=1,0.0078125,0;	ff6305	futott
suly_felpixel_csonkitas	3	3	0	1	1e7682	dir_sat=1,0.01171875,0;	1e7581	futott
suly_felpixel_csonkitas	3	3	2	1	749c28	dir_sat=1,0.01171875,0;	739c27	futott
szelso_szinek	5	3	0	0	000000	dir_sat=1,0.5,-0.5;	000000	futott
szelso_szinek	5	3	1	0	ffffff	dir_sat=1,0.5,-0.5;	ffffff	futott
szelso_szinek	5	3	2	1	ff0000	dir_sat=1,0.5,-0.5;	ff0000	futott
szelso_szinek	5	3	3	2	00ff00	dir_sat=1,0.5,-0.5;	13f313	futott
szelso_szinek	5	3	4	2	0000ff	dir_sat=1,0.5,-0.5;	0000ff	futott
ures_vizszintes	5	3	0	0	000000	dir_sat=1,,0.5;	000000	kihagyva
ures_vizszintes	5	3	2	1	749c28	dir_sat=1,,0.5;	749c28	kihagyva
nem_szam_fuggoleges	5	3	0	0	000000	dir_sat=1,0.5,rossz;	000000	kihagyva
nem_szam_fuggoleges	5	3	2	1	749c28	dir_sat=1,0.5,rossz;	749c28	kihagyva
nan	5	3	0	0	000000	dir_sat=1,nan,0.5;	000000	futott
nan	5	3	2	1	749c28	dir_sat=1,nan,0.5;	000000	futott
nan	5	3	4	2	ffffff	dir_sat=1,nan,0.5;	000000	futott
pozitiv_vegtelen	5	3	0	1	1e7682	dir_sat=1,inf,0.5;	3f6b71	futott
pozitiv_vegtelen	5	3	4	1	cac2ce	dir_sat=1,inf,0.5;	ccc0d2	futott
negativ_vegtelen	5	3	2	0	63550b	dir_sat=1,0.5,-inf;	6d5800	futott
negativ_vegtelen	5	3	2	2	85e345	dir_sat=1,0.5,-inf;	9ecd7e	futott
numerikusan_vegtelen	5	3	0	1	1e7682	dir_sat=1,1e999,0.5;	3f6b71	futott
numerikusan_vegtelen	5	3	4	1	cac2ce	dir_sat=1,1e999,0.5;	ccc0d2	futott
zaro_ures_felesleges	5	3	0	0	000000	dir_sat=1,0.5,0.25,;	000000	futott
zaro_ures_felesleges	5	3	2	1	749c28	dir_sat=1,0.5,0.25,;	749c28	futott
zaro_ures_felesleges	5	3	4	2	ffffff	dir_sat=1,0.5,0.25,;	ffffff	futott
ures_utolso_csuszka	5	3	0	0	000000	dir_sat=1,0.5,;	000000	kihagyva
ures_utolso_csuszka	5	3	2	1	749c28	dir_sat=1,0.5,;	749c28	kihagyva
tul_sok_param	5	3	0	0	000000	dir_sat=1,0.5,0.25,0.75;	000000	kihagyva
tul_sok_param	5	3	2	1	749c28	dir_sat=1,0.5,0.25,0.75;	749c28	kihagyva
osszeg_f32_paratlan	7	5	0	0	000000	dir_sat=1,0.1,0.7;	000000	futott
osszeg_f32_paratlan	7	5	1	0	3842b8	dir_sat=1,0.1,0.7;	40468f	futott
osszeg_f32_paratlan	7	5	2	0	63550b	dir_sat=1,0.1,0.7;	5b5223	futott
osszeg_f32_paratlan	7	5	3	0	8e685e	dir_sat=1,0.1,0.7;	836a64	futott
osszeg_f32_paratlan	7	5	4	0	b97bb1	dir_sat=1,0.1,0.7;	ab82a6	futott
osszeg_f32_paratlan	7	5	5	0	e48e04	dir_sat=1,0.1,0.7;	ca8f30	futott
osszeg_f32_paratlan	7	5	6	0	0fa157	dir_sat=1,0.1,0.7;	2c935f	futott
osszeg_f32_paratlan	7	5	0	1	1e7682	dir_sat=1,0.1,0.7;	2c717a	futott
osszeg_f32_paratlan	7	5	1	1	4989d5	dir_sat=1,0.1,0.7;	5487c3	futott
osszeg_f32_paratlan	7	5	2	1	749c28	dir_sat=1,0.1,0.7;	769739	futott
osszeg_f32_paratlan	7	5	3	1	9faf7b	dir_sat=1,0.1,0.7;	9fad82	futott
osszeg_f32_paratlan	7	5	4	1	cac2ce	dir_sat=1,0.1,0.7;	c9c2cc	futott
osszeg_f32_paratlan	7	5	5	1	f5d521	dir_sat=1,0.1,0.7;	eed238	futott
osszeg_f32_paratlan	7	5	6	1	20e874	dir_sat=1,0.1,0.7;	30e07a	futott
osszeg_f32_paratlan	7	5	0	2	2fbd9f	dir_sat=1,0.1,0.7;	33bb9e	futott
osszeg_f32_paratlan	7	5	1	2	5ad0f2	dir_sat=1,0.1,0.7;	5ccff0	futott
osszeg_f32_paratlan	7	5	2	2	85e345	dir_sat=1,0.1,0.7;	85e246	futott
osszeg_f32_paratlan	7	5	3	2	b0f698	dir_sat=1,0.1,0.7;	b0f698	futott
osszeg_f32_paratlan	7	5	4	2	db09eb	dir_sat=1,0.1,0.7;	dd07ed	futott
osszeg_f32_paratlan	7	5	5	2	061c3e	dir_sat=1,0.1,0.7;	051c3f	futott
osszeg_f32_paratlan	7	5	6	2	312f91	dir_sat=1,0.1,0.7;	302e95	futott
osszeg_f32_paratlan	7	5	0	3	4004bc	dir_sat=1,0.1,0.7;	4200cd	futott
osszeg_f32_paratlan	7	5	1	3	6b170f	dir_sat=1,0.1,0.7;	74140b	futott
osszeg_f32_paratlan	7	5	2	3	962a62	dir_sat=1,0.1,0.7;	a12465	futott
osszeg_f32_paratlan	7	5	3	3	c13db5	dir_sat=1,0.1,0.7;	cf34c1	futott
osszeg_f32_paratlan	7	5	4	3	ec5008	dir_sat=1,0.1,0.7;	ff4a00	futott
osszeg_f32_paratlan	7	5	5	3	17635b	dir_sat=1,0.1,0.7;	0b675d	futott
osszeg_f32_paratlan	7	5	6	3	4276ae	dir_sat=1,0.1,0.7;	3777bb	futott
osszeg_f32_paratlan	7	5	0	4	514bd9	dir_sat=1,0.1,0.7;	4d45fd	futott
osszeg_f32_paratlan	7	5	1	4	7c5e2c	dir_sat=1,0.1,0.7;	855d1b	futott
osszeg_f32_paratlan	7	5	2	4	a7717f	dir_sat=1,0.1,0.7;	b36c7e	futott
osszeg_f32_paratlan	7	5	3	4	d284d2	dir_sat=1,0.1,0.7;	e379e3	futott
osszeg_f32_paratlan	7	5	4	4	fd9725	dir_sat=1,0.1,0.7;	ff9300	futott
osszeg_f32_paratlan	7	5	5	4	28aa78	dir_sat=1,0.1,0.7;	05b873	futott
osszeg_f32_paratlan	7	5	6	4	ffffff	dir_sat=1,0.1,0.7;	ffffff	futott
osszeg_f32_paros	8	6	0	0	000000	dir_sat=1,0.1,0.7;	000000	futott
osszeg_f32_paros	8	6	1	0	3842b8	dir_sat=1,0.1,0.7;	40468f	futott
osszeg_f32_paros	8	6	2	0	63550b	dir_sat=1,0.1,0.7;	5b5224	futott
osszeg_f32_paros	8	6	3	0	8e685e	dir_sat=1,0.1,0.7;	836a64	futott
osszeg_f32_paros	8	6	4	0	b97bb1	dir_sat=1,0.1,0.7;	ab82a5	futott
osszeg_f32_paros	8	6	5	0	e48e04	dir_sat=1,0.1,0.7;	c88f33	futott
osszeg_f32_paros	8	6	6	0	0fa157	dir_sat=1,0.1,0.7;	2f9260	futott
osszeg_f32_paros	8	6	7	0	3ab4aa	dir_sat=1,0.1,0.7;	55aaa3	futott
osszeg_f32_paros	8	6	0	1	1e7682	dir_sat=1,0.1,0.7;	307078	futott
osszeg_f32_paros	8	6	1	1	4989d5	dir_sat=1,0.1,0.7;	5887be	futott
osszeg_f32_paros	8	6	2	1	749c28	dir_sat=1,0.1,0.7;	77953f	futott
osszeg_f32_paros	8	6	3	1	9faf7b	dir_sat=1,0.1,0.7;	a0ac84	futott
osszeg_f32_paros	8	6	4	1	cac2ce	dir_sat=1,0.1,0.7;	c8c2cb	futott
osszeg_f32_paros	8	6	5	1	f5d521	dir_sat=1,0.1,0.7;	ead145	futott
osszeg_f32_paros	8	6	6	1	20e874	dir_sat=1,0.1,0.7;	3bda7e	futott
osszeg_f32_paros	8	6	7	1	4bfbc7	dir_sat=1,0.1,0.7;	63f1c7	futott
osszeg_f32_paros	8	6	0	2	2fbd9f	dir_sat=1,0.1,0.7;	3fb69d	futott
osszeg_f32_paros	8	6	1	2	5ad0f2	dir_sat=1,0.1,0.7;	68cce8	futott
osszeg_f32_paros	8	6	2	2	85e345	dir_sat=1,0.1,0.7;	8cdc55	futott
osszeg_f32_paros	8	6	3	2	b0f698	dir_sat=1,0.1,0.7;	b5f2a0	futott
osszeg_f32_paros	8	6	4	2	db09eb	dir_sat=1,0.1,0.7;	cc12da	futott
osszeg_f32_paros	8	6	5	2	061c3e	dir_sat=1,0.1,0.7;	081b3a	futott
osszeg_f32_paros	8	6	6	2	312f91	dir_sat=1,0.1,0.7;	313089	futott
osszeg_f32_paros	8	6	7	2	5c42e4	dir_sat=1,0.1,0.7;	5c44d9	futott
osszeg_f32_paros	8	6	0	3	4004bc	dir_sat=1,0.1,0.7;	3e05b5	futott
osszeg_f32_paros	8	6	1	3	6b170f	dir_sat=1,0.1,0.7;	68170f	futott
osszeg_f32_paros	8	6	2	3	962a62	dir_sat=1,0.1,0.7;	942a61	futott
osszeg_f32_paros	8	6	3	3	c13db5	dir_sat=1,0.1,0.7;	c03db4	futott
osszeg_f32_paros	8	6	4	3	ec5008	dir_sat=1,0.1,0.7;	ec5008	futott
osszeg_f32_paros	8	6	5	3	17635b	dir_sat=1,0.1,0.7;	16635b	futott
osszeg_f32_paros	8	6	6	3	4276ae	dir_sat=1,0.1,0.7;	4076af	futott
osszeg_f32_paros	8	6	7	3	6d8901	dir_sat=1,0.1,0.7;	6c8900	futott
osszeg_f32_paros	8	6	0	4	514bd9	dir_sat=1,0.1,0.7;	5049e1	futott
osszeg_f32_paros	8	6	1	4	7c5e2c	dir_sat=1,0.1,0.7;	7e5d28	futott
osszeg_f32_paros	8	6	2	4	a7717f	dir_sat=1,0.1,0.7;	aa6f7e	futott
osszeg_f32_paros	8	6	3	4	d284d2	dir_sat=1,0.1,0.7;	d681d6	futott
osszeg_f32_paros	8	6	4	4	fd9725	dir_sat=1,0.1,0.7;	ff9516	futott
osszeg_f32_paros	8	6	5	4	28aa78	dir_sat=1,0.1,0.7;	1caf76	futott
osszeg_f32_paros	8	6	6	4	53bdcb	dir_sat=1,0.1,0.7;	47c0d0	futott
osszeg_f32_paros	8	6	7	4	7ed01e	dir_sat=1,0.1,0.7;	78d609	futott
osszeg_f32_paros	8	6	0	5	6292f6	dir_sat=1,0.1,0.7;	5992ff	futott
osszeg_f32_paros	8	6	1	5	8da549	dir_sat=1,0.1,0.7;	8ba83a	futott
osszeg_f32_paros	8	6	2	5	b8b89c	dir_sat=1,0.1,0.7;	b8b897	futott
osszeg_f32_paros	8	6	3	5	e3cbef	dir_sat=1,0.1,0.7;	e6c8f4	futott
osszeg_f32_paros	8	6	4	5	0ede42	dir_sat=1,0.1,0.7;	00ee2e	futott
osszeg_f32_paros	8	6	5	5	39f195	dir_sat=1,0.1,0.7;	1aff8c	futott
osszeg_f32_paros	8	6	6	5	6404e8	dir_sat=1,0.1,0.7;	6f00ff	futott
osszeg_f32_paros	8	6	7	5	ffffff	dir_sat=1,0.1,0.7;	ffffff	futott
szokozos_param	7	5	0	0	000000	dir_sat=1, 0.1 , 0.7 ;	000000	futott
szokozos_param	7	5	1	0	3842b8	dir_sat=1, 0.1 , 0.7 ;	40468f	futott
szokozos_param	7	5	2	0	63550b	dir_sat=1, 0.1 , 0.7 ;	5b5223	futott
szokozos_param	7	5	3	0	8e685e	dir_sat=1, 0.1 , 0.7 ;	836a64	futott
szokozos_param	7	5	4	0	b97bb1	dir_sat=1, 0.1 , 0.7 ;	ab82a6	futott
szokozos_param	7	5	5	0	e48e04	dir_sat=1, 0.1 , 0.7 ;	ca8f30	futott
szokozos_param	7	5	6	0	0fa157	dir_sat=1, 0.1 , 0.7 ;	2c935f	futott
szokozos_param	7	5	0	1	1e7682	dir_sat=1, 0.1 , 0.7 ;	2c717a	futott
szokozos_param	7	5	1	1	4989d5	dir_sat=1, 0.1 , 0.7 ;	5487c3	futott
szokozos_param	7	5	2	1	749c28	dir_sat=1, 0.1 , 0.7 ;	769739	futott
szokozos_param	7	5	3	1	9faf7b	dir_sat=1, 0.1 , 0.7 ;	9fad82	futott
szokozos_param	7	5	4	1	cac2ce	dir_sat=1, 0.1 , 0.7 ;	c9c2cc	futott
szokozos_param	7	5	5	1	f5d521	dir_sat=1, 0.1 , 0.7 ;	eed238	futott
szokozos_param	7	5	6	1	20e874	dir_sat=1, 0.1 , 0.7 ;	30e07a	futott
szokozos_param	7	5	0	2	2fbd9f	dir_sat=1, 0.1 , 0.7 ;	33bb9e	futott
szokozos_param	7	5	1	2	5ad0f2	dir_sat=1, 0.1 , 0.7 ;	5ccff0	futott
szokozos_param	7	5	2	2	85e345	dir_sat=1, 0.1 , 0.7 ;	85e246	futott
szokozos_param	7	5	3	2	b0f698	dir_sat=1, 0.1 , 0.7 ;	b0f698	futott
szokozos_param	7	5	4	2	db09eb	dir_sat=1, 0.1 , 0.7 ;	dd07ed	futott
szokozos_param	7	5	5	2	061c3e	dir_sat=1, 0.1 , 0.7 ;	051c3f	futott
szokozos_param	7	5	6	2	312f91	dir_sat=1, 0.1 , 0.7 ;	302e95	futott
szokozos_param	7	5	0	3	4004bc	dir_sat=1, 0.1 , 0.7 ;	4200cd	futott
szokozos_param	7	5	1	3	6b170f	dir_sat=1, 0.1 , 0.7 ;	74140b	futott
szokozos_param	7	5	2	3	962a62	dir_sat=1, 0.1 , 0.7 ;	a12465	futott
szokozos_param	7	5	3	3	c13db5	dir_sat=1, 0.1 , 0.7 ;	cf34c1	futott
szokozos_param	7	5	4	3	ec5008	dir_sat=1, 0.1 , 0.7 ;	ff4a00	futott
szokozos_param	7	5	5	3	17635b	dir_sat=1, 0.1 , 0.7 ;	0b675d	futott
szokozos_param	7	5	6	3	4276ae	dir_sat=1, 0.1 , 0.7 ;	3777bb	futott
szokozos_param	7	5	0	4	514bd9	dir_sat=1, 0.1 , 0.7 ;	4d45fd	futott
szokozos_param	7	5	1	4	7c5e2c	dir_sat=1, 0.1 , 0.7 ;	855d1b	futott
szokozos_param	7	5	2	4	a7717f	dir_sat=1, 0.1 , 0.7 ;	b36c7e	futott
szokozos_param	7	5	3	4	d284d2	dir_sat=1, 0.1 , 0.7 ;	e379e3	futott
szokozos_param	7	5	4	4	fd9725	dir_sat=1, 0.1 , 0.7 ;	ff9300	futott
szokozos_param	7	5	5	4	28aa78	dir_sat=1, 0.1 , 0.7 ;	05b873	futott
szokozos_param	7	5	6	4	ffffff	dir_sat=1, 0.1 , 0.7 ;	ffffff	futott
halmozott_rampa	7	5	0	0	000000	dir_sat=1,1,1;	000000	futott
halmozott_rampa	7	5	1	0	3842b8	dir_sat=1,1,1;	4a4b5f	futott
halmozott_rampa	7	5	2	0	63550b	dir_sat=1,1,1;	555138	futott
halmozott_rampa	7	5	3	0	8e685e	dir_sat=1,1,1;	7f6b66	futott
halmozott_rampa	7	5	4	0	b97bb1	dir_sat=1,1,1;	ab82a6	futott
halmozott_rampa	7	5	5	0	e48e04	dir_sat=1,1,1;	d68e1b	futott
halmozott_rampa	7	5	6	0	0fa157	dir_sat=1,1,1;	0fa157	futott
halmozott_rampa	7	5	0	1	1e7682	dir_sat=1,1,1;	506669	futott
halmozott_rampa	7	5	1	1	4989d5	dir_sat=1,1,1;	6a84a4	futott
halmozott_rampa	7	5	2	1	749c28	dir_sat=1,1,1;	7a914d	futott
halmozott_rampa	7	5	3	1	9faf7b	dir_sat=1,1,1;	a0ac85	futott
halmozott_rampa	7	5	4	1	cac2ce	dir_sat=1,1,1;	c9c2cd	futott
halmozott_rampa	7	5	5	1	f5d521	dir_sat=1,1,1;	f8d613	futott
halmozott_rampa	7	5	6	1	20e874	dir_sat=1,1,1;	00f867	futott
halmozott_rampa	7	5	0	2	2fbd9f	dir_sat=1,1,1;	62a99a	futott
halmozott_rampa	7	5	1	2	5ad0f2	dir_sat=1,1,1;	78c7de	futott
halmozott_rampa	7	5	2	2	85e345	dir_sat=1,1,1;	8ddb57	futott
halmozott_rampa	7	5	3	2	b0f698	dir_sat=1,1,1;	b0f698	futott
halmozott_rampa	7	5	4	2	db09eb	dir_sat=1,1,1;	f000ff	futott
halmozott_rampa	7	5	5	2	061c3e	dir_sat=1,1,1;	001c49	futott
halmozott_rampa	7	5	6	2	312f91	dir_sat=1,1,1;	2c29bc	futott
halmozott_rampa	7	5	0	3	4004bc	dir_sat=1,1,1;	3a0d97	futott
halmozott_rampa	7	5	1	3	6b170f	dir_sat=1,1,1;	651811	futott
halmozott_rampa	7	5	2	3	962a62	dir_sat=1,1,1;	9c2763	futott
halmozott_rampa	7	5	3	3	c13db5	dir_sat=1,1,1;	d631c7	futott
halmozott_rampa	7	5	4	3	ec5008	dir_sat=1,1,1;	ff4300	futott
halmozott_rampa	7	5	5	3	17635b	dir_sat=1,1,1;	006e61	futott
halmozott_rampa	7	5	6	3	4276ae	dir_sat=1,1,1;	1f7adc	futott
halmozott_rampa	7	5	0	4	514bd9	dir_sat=1,1,1;	514bd9	futott
halmozott_rampa	7	5	1	4	7c5e2c	dir_sat=1,1,1;	805d23	futott
halmozott_rampa	7	5	2	4	a7717f	dir_sat=1,1,1;	b36c7e	futott
halmozott_rampa	7	5	3	4	d284d2	dir_sat=1,1,1;	ea75ea	futott
halmozott_rampa	7	5	4	4	fd9725	dir_sat=1,1,1;	ff8f00	futott
halmozott_rampa	7	5	5	4	28aa78	dir_sat=1,1,1;	00ca6e	futott
halmozott_rampa	7	5	6	4	ffffff	dir_sat=1,1,1;	ffffff	futott
"#;

    fn szin(hex: &str) -> Rgb<u8> {
        assert_eq!(hex.len(), 6, "Hibás RGB érték: {hex}");
        let parse = |kezdet, veg| {
            let eredmeny = u8::from_str_radix(&hex[kezdet..veg], 16);
            assert!(eredmeny.is_ok(), "Hibás RGB érték: {hex}");
            eredmeny.unwrap_or_default()
        };
        Rgb([parse(0, 2), parse(2, 4), parse(4, 6)])
    }

    fn tesztkep(szelesseg: u32, magassag: u32) -> RgbImage {
        let mut kep = RgbImage::from_fn(szelesseg, magassag, |x, y| {
            Rgb([
                ((x * 43 + y * 17 + 13) % 256) as u8,
                ((x * 19 + y * 71 + 47) % 256) as u8,
                ((x * 83 + y * 29 + 101) % 256) as u8,
            ])
        });
        if szelesseg > 0 && magassag > 0 {
            kep.put_pixel(0, 0, Rgb([0, 0, 0]));
            kep.put_pixel(szelesseg - 1, magassag - 1, Rgb([255, 255, 255]));
        }
        kep
    }

    fn szam<T: std::str::FromStr + Default>(mezo: &str, eset: &str) -> T
    where
        T::Err: std::fmt::Debug,
    {
        let eredmeny = mezo.parse();
        assert!(eredmeny.is_ok(), "{eset}: hibás mező {mezo}");
        eredmeny.unwrap_or_default()
    }

    fn rgb_hex(pixel: Rgb<u8>) -> String {
        format!("{:02x}{:02x}{:02x}", pixel[0], pixel[1], pixel[2])
    }

    #[test]
    fn dir_sat_teljes_lanc_merotablaja_egyezik() {
        let mut futott = 0;
        let mut esetek = std::collections::BTreeSet::new();
        for sor in MEROTABLA.lines().skip(1) {
            let mezok: Vec<_> = sor.split('\t').collect();
            assert_eq!(mezok.len(), 9, "Hibás mérőtábla-sor: {sor}");
            esetek.insert(mezok[0]);
            let eset = mezok[0];
            let szelesseg = szam::<u32>(mezok[1], eset);
            let magassag = szam::<u32>(mezok[2], eset);
            let x = szam::<u32>(mezok[3], eset);
            let y = szam::<u32>(mezok[4], eset);
            let bemenet = szin(mezok[5]);
            let lanc = mezok[6];
            let vart = mezok[7];
            let allapot = mezok[8];
            assert!(matches!(allapot, "futott" | "kihagyva"), "Ismeretlen állapot: {allapot}");

            let mut kep = tesztkep(szelesseg, magassag);
            kep.put_pixel(x, y, bemenet);
            let eredmeny = alkalmaz_lanc(lanc, &kep);
            assert!(eredmeny.is_ok(), "{eset}: {lanc}: {eredmeny:?}");
            let eredmeny = eredmeny.unwrap_or_else(|_| kep.clone());
            let kapott = rgb_hex(*eredmeny.get_pixel(x, y));
            assert_eq!(kapott, vart, "{eset}: {lanc}, PicasaPy állapot: {allapot}");
            futott += 1;
        }
        assert!(futott >= 70, "Túl kevés képpont szerepel: {futott}");
        for eset in [
            "osszeg_f32_paratlan",
            "osszeg_f32_paros",
            "szokozos_param",
            "halmozott_rampa",
        ] {
            assert!(esetek.contains(eset), "Hiányzó mérőtábla-eset: {eset}");
        }
    }

    #[test]
    fn dir_sat_hianyos_vagy_felesleges_arity_elvagja_a_lancot() {
        let kep = RgbImage::from_pixel(1, 1, Rgb([81, 139, 204]));

        for lanc in [
            "dir_sat=1,0.5;Invert=1;",
            "dir_sat=1,0.5,0.25,0.75;Invert=1;",
        ] {
            assert_eq!(alkalmaz_lanc(lanc, &kep), Ok(kep.clone()), "{lanc}");
        }
    }

    #[test]
    fn dir_sat_parameterek_hianyzo_ures_es_hibas_mezoi() {
        let kep = RgbImage::from_pixel(3, 3, Rgb([81, 139, 204]));

        assert_eq!(alkalmaz(&kep, &[]), Ok(kep.clone()));
        let vizszintes = vec!["0.5".to_owned()];
        assert_eq!(
            alkalmaz(&kep, &vizszintes),
            alkalmaz_lanc("dir_sat=1,0.5,0;", &kep)
        );
        assert!(alkalmaz(&kep, &["".to_owned(), "0.5".to_owned()]).is_err());
        assert!(alkalmaz(&kep, &["rossz".to_owned(), "0.5".to_owned()]).is_err());
    }
}
