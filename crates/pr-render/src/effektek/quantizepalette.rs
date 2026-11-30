// A PicasaPy Poszterizálás effektje a teljes renderelési lánc paramétereivel.

// A táblát a PicasaPy 0740144f teljes parse_filters + apply_filters lánca adja.
// Futtatás a PicaRust gyökeréből, a PicasaPy forrásmunkafa elérhető helyével:
// mkdir -p .tmp/picasapy-0740144f
// git -C "$PICASAPY_REPO" archive --format=tar 0740144f550d87ebb29e5e62cfdb70683f141ad2 src/picasapy | tar -xf - -C .tmp/picasapy-0740144f
// PYTHONPATH=.tmp/picasapy-0740144f/src python3 - <<'PY' > .tmp/quantizepalette-elvaras.csv
// import logging
// import numpy as np
// from picasapy.ini.filters import parse_filters
// from picasapy.render.chain import apply_filters
// logging.disable(logging.CRITICAL)
// def kep(name, w, h):
//     helyettesito = [
//         [1, 2, 4, 3, 5, 6, 7], [2, 3, 5, 0, 7, 5, 4],
//         [3, 1, 6, 0, 7, 4, 5], [2, 1, 5, 0, 7, 4, 6],
//         [1, 5, 6, 0, 7, 2, 3], [4, 1, 3, 0, 7, 6, 2],
//         [2, 4, 3, 7, 0, 5, 1], [6, 5, 3, 4, 2, 1, 0],
//     ]
//     if name.startswith("helyettesito_"):
//         _, index, pozicio = name.split("_")
//         index, pozicio = int(index), int(pozicio)
//         a = helyettesito[index][pozicio]
//         b = helyettesito[index][pozicio + 1]
//         kep = np.empty((h, w, 3), dtype=np.uint8)
//         y, x = np.indices((h, w))
//         minta = ((x % 4) == 2) & ((y % 4) == 2)
//         egyik = ((x < w // 2) & minta) | ~minta
//         kep[:] = szin_octans(a)
//         kep[minta & (x >= w // 2)] = szin_octans(b)
//         kep[0, 0] = szin_octans(index)
//         return kep
//     if name in ("steps_3_missing", "steps_4_missing"):
//         kep = np.empty((h, w, 3), dtype=np.uint8)
//         y, x = np.indices((h, w))
//         minta = ((x % 4) == 2) & ((y % 4) == 2)
//         kep[:] = szin_octans(1)
//         kep[minta & (x >= w // 2)] = szin_octans(2)
//         kep[0, 0] = szin_octans(0)
//         return kep
//     if name == "steps_2_single_root_multishade":
//         y, x = np.indices((h, w), dtype=np.uint64)
//         kep = np.stack((128 + ((17*x + 19*y + 7) % 128),
//                         (11*x + 23*y + 31) % 128,
//                         (29*x + 13*y + 53) % 128), axis=-1).astype(np.uint8)
//         lepes_x = np.float32(float(w) / 50.0)
//         fix_x = int(np.floor(float(lepes_x) * 65536))
//         kezdo_x = int(np.floor(float(np.float32(0.5 * float(lepes_x))) * 65536))
//         minta_x = {((kezdo_x + i * fix_x) >> 16) for i in range(50)}
//         minta_y = {int(np.floor(float(np.float32((i + 0.5) * float(lepes_x))) * 65536)) >> 16 for i in range(50)}
//         cel_x, cel_y = next((x, y) for y in range(h) for x in range(w)
//                             if x not in minta_x or y not in minta_y)
//         kep[cel_y, cel_x] = szin_octans(3)
//         return kep
//     if name == "steps_2_special":
//         a = np.empty((h, w, 3), dtype=np.uint8)
//         a[:, :w//2] = [0, 0, 255]
//         a[:, w//2:] = [0, 255, 0]
//         a[1, 0] = [0, 0, 0]
//         return a
//     y, x = np.indices((h, w), dtype=np.uint64)
//     if name.startswith("steps_range"):
//         xy = x*y
//         return np.stack(((37*x+71*y+17*(xy%251)+13)%256, (19*x+43*y+23*(xy%239)+101)%256, (61*x+11*y+29*(xy%233)+47)%256), axis=-1).astype(np.uint8)
//     return np.stack(((43*x+17*y+19)%256, (11*x+71*y+83)%256, (29*x+37*y+151)%256), axis=-1).astype(np.uint8)
// def szin_octans(index):
//     return np.array([192 if index & 4 else 64,
//                      192 if index & 2 else 64,
//                      192 if index & 1 else 64], dtype=np.uint8)
// def digest(a):
//     h, s = 0xcbf29ce484222325, 0
//     for i, b in enumerate(a.reshape(-1)):
//         h = ((h ^ int(b)) * 0x100000001b3) & 0xffffffffffffffff
//         s = (s + (i+1) * int(b)) & 0xffffffffffffffff
//     return f'{h:016x}', f'{s:016x}'
// def coords(name, w, h):
//     if w*h <= 15:
//         return [(x, y) for y in range(h) for x in range(w)]
//     if w*h <= 100:
//         raw = [(0,0), (w-1,0), (0,h-1), (w-1,h-1), (w//2,h//2)]
//     else:
//         raw = [(0,0), (1,1), (w//2,h//2), (w-1,h-1), (w-1,0), (0,h-1)]
//     if name == "steps_2_special":
//         raw.append((0,1))
//     return list(dict.fromkeys((min(x,w-1), min(y,h-1)) for x,y in raw))
// cases = [
//     ('default_odd',5,3,'QuantizePalette=1;',True),
//     ('default_even',4,6,'QuantizePalette=1;',True),
//     ('steps_2_special',80,96,'QuantizePalette=1,2,91,0;',True),
//     ('custom_all',17,11,'QuantizePalette=1,19,40,50;',True),
//     ('steps_range_half_4_5',257,193,'QuantizePalette=1,4.5,80,0;',True),
//     ('steps_range_half_5_5',257,193,'QuantizePalette=1,5.5,80,0;',True),
//     ('fade_half_37_5',9,7,'QuantizePalette=1,8,80,37.5;',True),
//     ('steps_min_below',80,64,'QuantizePalette=1,1,80,0;',True),
//     ('steps_range_max',257,193,'QuantizePalette=1,30,80,0;',True),
//     ('steps_range_above_max',257,193,'QuantizePalette=1,100,80,0;',True),
//     ('smoothing_below_100',9,7,'QuantizePalette=1,8,99.999,0;',True),
//     ('smoothing_sigma_below_one',49,37,'QuantizePalette=1,8,91.001,0;',True),
//     ('smoothing_sigma_above_one',49,37,'QuantizePalette=1,8,90.999,0;',True),
//     ('smoothing_first_nonzero_weight',49,37,'QuantizePalette=1,8,90.6875,0;',True),
//     ('smoothing_below_first_weight',49,37,'QuantizePalette=1,8,90.6876,0;',True),
//     ('smoothing_sigma_equal_one',49,37,'QuantizePalette=1,8,91,0;',True),
//     ('smoothing_over_range',9,7,'QuantizePalette=1,8,150,0;',True),
//     ('smoothing_radius_dimension_cap',33,27,'QuantizePalette=1,8,-2429,0;',True),
//     ('fade_zero',9,7,'QuantizePalette=1,8,80,0;',True),
//     ('fade_100',9,7,'QuantizePalette=1,8,80,100;',True),
//     ('fade_below_range',9,7,'QuantizePalette=1,8,80,-25;',True),
//     ('fade_above_range',9,7,'QuantizePalette=1,8,80,125;',True),
//     ('steps_empty',9,7,'QuantizePalette=1,,80,0;',True),
//     ('smoothing_empty',9,7,'QuantizePalette=1,8,,0;',True),
//     ('fade_trailing_empty',9,7,'QuantizePalette=1,8,80,;',True),
//     ('steps_nonnumeric',9,7,'QuantizePalette=1,blue,80,0;',True),
//     ('smoothing_nonnumeric',9,7,'QuantizePalette=1,8,nope,0;',True),
//     ('fade_nonnumeric',9,7,'QuantizePalette=1,8,80,nope;',True),
//     ('steps_nonfinite_nan',9,7,'QuantizePalette=1,nan,80,0;',True),
//     ('smoothing_nonfinite_inf',9,7,'QuantizePalette=1,8,inf,0;',True),
//     ('fade_nonfinite_overflow',9,7,'QuantizePalette=1,8,80,1e999;',True),
//     ('too_few_fields_picarust_cut',9,7,'QuantizePalette=1,8,80;',False),
//     ('too_many_fields_picarust_cut',9,7,'QuantizePalette=1,8,80,0,6;',False),
//     ('sample_width_49',49,13,'QuantizePalette=1,8,80,0;',True),
//     ('sample_width_50',50,13,'QuantizePalette=1,8,80,0;',True),
//     ('sample_width_51',51,13,'QuantizePalette=1,8,80,0;',True),
//     ('one_by_n',1,17,'QuantizePalette=1,8,20,25;',True),
//     ('n_by_one',17,1,'QuantizePalette=1,8,20,25;',True),
//     ('large_odd_non_square',1500,1001,'QuantizePalette=1,8,80,0;',True),
//     ('radius_253_large',520,520,'QuantizePalette=1,8,-2429,0;',True),
//     ('radius_above_253_large',520,520,'QuantizePalette=1,8,-2439,0;',True),
//     ('steps_3_missing',200,200,'QuantizePalette=1,3,91,0;',True),
//     ('steps_4_missing',200,200,'QuantizePalette=1,4,91,0;',True),
//     ('steps_2_single_root_multishade',40,60,'QuantizePalette=1,2,91,0;',True),
//     ('sample_rounding_4x4',4,4,'QuantizePalette=1,8,91,0;',True),
//     ('sample_width_f32_84',84,84,'QuantizePalette=1,8,91,0;',True),
//     ('sample_width_f32_156',156,156,'QuantizePalette=1,8,91,0;',True),
//     ('sample_width_f32_168',168,168,'QuantizePalette=1,8,91,0;',True),
//     ('sample_width_f32_212',212,212,'QuantizePalette=1,8,91,0;',True),
//     ('blur_band_2_lower',257,193,'QuantizePalette=1,8,81,0;',True),
//     ('blur_band_2_inside',257,193,'QuantizePalette=1,8,80.875,0;',True),
//     ('blur_band_2_upper',257,193,'QuantizePalette=1,8,80.35,0;',True),
//     ('blur_band_3_lower',257,193,'QuantizePalette=1,8,71,0;',True),
//     ('blur_band_3_inside',257,193,'QuantizePalette=1,8,70.875,0;',True),
//     ('blur_band_3_upper',257,193,'QuantizePalette=1,8,70.375,0;',True),
//     ('blur_band_4_lower',257,193,'QuantizePalette=1,8,61,0;',True),
//     ('blur_band_4_inside',257,193,'QuantizePalette=1,8,60.875,0;',True),
//     ('blur_band_4_upper',257,193,'QuantizePalette=1,8,59.7,0;',True),
//     ('blur_band_5_lower',257,193,'QuantizePalette=1,8,51,0;',True),
//     ('blur_band_5_inside',257,193,'QuantizePalette=1,8,50.875,0;',True),
//     ('blur_band_5_upper',257,193,'QuantizePalette=1,8,49.7,0;',True),
// ]
// helyettesito = [
//     [1, 2, 4, 3, 5, 6, 7], [2, 3, 5, 0, 7, 5, 4],
//     [3, 1, 6, 0, 7, 4, 5], [2, 1, 5, 0, 7, 4, 6],
//     [1, 5, 6, 0, 7, 2, 3], [4, 1, 3, 0, 7, 6, 2],
//     [2, 4, 3, 7, 0, 5, 1], [6, 5, 3, 4, 2, 1, 0],
// ]
// cases.extend((f'helyettesito_{i}_{p}', 200, 200, 'QuantizePalette=1,2,91,0;', True)
//               for i in range(8) for p in range(6))
// for name,w,h,lanc,valid in cases:
//     src = kep(name,w,h)
//     ops = tuple(parse_filters(lanc)) if valid else ()
//     report = apply_filters(src.copy(), ops)
//     out = report.image
//     pixels = ';'.join(f'{x},{y},{bytes(out[y,x]).hex()}' for x,y in coords(name,w,h))
//     fnv, weighted = digest(out)
//     print(f'{name}|{w}|{h}|{lanc}|{pixels}|{fnv}|{weighted}|{",".join(report.skipped)}')
// PY
pub const NEV: &str = "quantizepalette";
pub const LANC_NEV: &str = "QuantizePalette";

const MINTA_OLDAL: usize = 50;
const MELYSEG: u8 = 4;
const BEJARAS: [usize; 8] = [3, 1, 2, 5, 4, 6, 0, 7];
const HELYETTESITO: [[usize; 7]; 8] = [
    [1, 2, 4, 3, 5, 6, 7],
    [2, 3, 5, 0, 7, 5, 4],
    [3, 1, 6, 0, 7, 4, 5],
    [2, 1, 5, 0, 7, 4, 6],
    [1, 5, 6, 0, 7, 2, 3],
    [4, 1, 3, 0, 7, 6, 2],
    [2, 4, 3, 7, 0, 5, 1],
    [6, 5, 3, 4, 2, 1, 0],
];

pub fn alkalmaz(
    kep: &image::RgbImage,
    parameterek: &[String],
) -> Result<image::RgbImage, crate::Hiba> {
    if kep.width() == 0 || kep.height() == 0 {
        return Ok(kep.clone());
    }

    let steps = szam_parameter(parameterek, 0, 8.0)?.trunc() as usize;
    let smoothing = szam_parameter(parameterek, 1, 80.0)?;
    let fade = szam_parameter(parameterek, 2, 0.0)?;
    let blur_sugar = (100.0 - smoothing) / 10.0 + 0.1;
    let elmosott = super::_effekt_soften::blur_muvelet(
        kep,
        blur_sugar,
        super::_effekt_hdr::sugar_kvantal,
    );
    let kvantalt = kvantal(&elmosott, steps.max(2));
    let alfa = (1.0 - fade / 100.0).clamp(0.0, 1.0);
    Ok(super::_effekt_soften::alfa_keveres(kep, &kvantalt, alfa))
}

fn szam_parameter(
    parameterek: &[String],
    index: usize,
    alap: f64,
) -> Result<f64, crate::Hiba> {
    let Some(nyers) = parameterek.get(index) else {
        return Ok(alap);
    };
    let ertek = super::_effekt_soften::picasapy_float(nyers).ok_or_else(|| {
        crate::Hiba::HibasParameter {
            effekt: NEV.to_owned(),
            ok: nyers.clone(),
        }
    })?;
    Ok(if ertek.is_finite() { ertek } else { alap })
}

fn kvantal(kep: &image::RgbImage, steps: usize) -> image::RgbImage {
    let minta = mintakep(kep);
    let mut gyoker = Csomopont::uj(0, MELYSEG, steps == 2);
    for oszlop in 0..MINTA_OLDAL {
        for sor in 0..MINTA_OLDAL {
            gyoker.beszur(minta[sor * MINTA_OLDAL + oszlop]);
        }
    }
    gyoker.redukal(if steps == 2 { 2 } else { steps.saturating_sub(1) });

    let paletta: [[u8; 3]; 256] = std::array::from_fn(|index| {
        gyoker.keres([
            (index as u8) & 0xe0,
            (((index as u8) & 0x1c) << 3),
            ((index as u8) & 0x03) << 6,
        ])
    });
    image::RgbImage::from_fn(kep.width(), kep.height(), |x, y| {
        let pixel = kep.get_pixel(x, y).0;
        let index = usize::from(
            (pixel[0] & 0xe0) | ((pixel[1] >> 3) & 0x1c) | (pixel[2] >> 6),
        );
        image::Rgb(paletta[index])
    })
}

fn mintakep(kep: &image::RgbImage) -> Vec<[u8; 3]> {
    let lepes = (f64::from(kep.width()) / MINTA_OLDAL as f64) as f32;
    let oszlopok = oszlop_indexek(lepes);
    let sorok = sor_indexek(lepes);
    let reciprok = 1.0_f32 / lepes;
    let sorhatar = ((kep.height() as f32) * reciprok).floor() as usize;
    let sorhatar = sorhatar.min(MINTA_OLDAL);
    let mut minta = vec![[0_u8; 3]; MINTA_OLDAL * MINTA_OLDAL];
    for (sor, y) in sorok.into_iter().enumerate().take(sorhatar) {
        if y >= kep.height() {
            continue;
        }
        for (oszlop, x) in oszlopok.iter().copied().enumerate() {
            if x < kep.width() {
                minta[sor * MINTA_OLDAL + oszlop] = kep.get_pixel(x, y).0;
            }
        }
    }
    minta
}

fn oszlop_indexek(lepes: f32) -> [u32; MINTA_OLDAL] {
    const FIX: f64 = 65_536.0;
    let fix_lepes = (f64::from(lepes) * FIX).floor() as i64;
    let kezdo_float = (0.5 * f64::from(lepes)) as f32;
    let kezdo = (f64::from(kezdo_float) * FIX).floor() as i64;
    std::array::from_fn(|index| ((kezdo + index as i64 * fix_lepes) >> 16) as u32)
}

fn sor_indexek(lepes: f32) -> [u32; MINTA_OLDAL] {
    const FIX: f64 = 65_536.0;
    std::array::from_fn(|index| {
        let koordinata = ((index as f64 + 0.5) * f64::from(lepes)) as f32;
        ((f64::from(koordinata) * FIX).floor() as i64 >> 16) as u32
    })
}

struct Csomopont {
    szint: u8,
    keret: u8,
    gyerekek: [Option<Box<Csomopont>>; 8],
    osszeg: [u32; 3],
    darab: u32,
    sajat: Option<[u8; 3]>,
    helyettesit: bool,
}

impl Csomopont {
    fn uj(szint: u8, keret: u8, helyettesit: bool) -> Self {
        Self {
            szint,
            keret,
            gyerekek: std::array::from_fn(|_| None),
            osszeg: [0; 3],
            darab: 0,
            sajat: None,
            helyettesit,
        }
    }

    fn beszur(&mut self, szin: [u8; 3]) {
        for (osszeg, csatorna) in self.osszeg.iter_mut().zip(szin) {
            *osszeg += u32::from(csatorna);
        }
        self.darab += 1;
        if self.keret <= 1 {
            return;
        }
        if self.darab == 1 {
            self.sajat = Some(szin);
            return;
        }
        if let Some(elso) = self.sajat.take() {
            self.leszall(elso);
        }
        self.leszall(szin);
    }

    fn leszall(&mut self, szin: [u8; 3]) {
        let index = szin_index(szin, self.szint);
        let gyermek = self.gyerekek[index]
            .get_or_insert_with(|| Box::new(Self::uj(self.szint + 1, self.keret - 1, false)));
        gyermek.beszur(szin);
    }

    fn redukal(&mut self, keretszam: usize) {
        if keretszam <= 1 {
            self.gyerekek = std::array::from_fn(|_| None);
            self.sajat = None;
            return;
        }
        let mut meglevok = 0;
        for index in BEJARAS {
            if self.gyerekek[index].is_some() {
                meglevok += 1;
            }
        }
        if meglevok == 0 {
            return;
        }

        let mut maradek = keretszam;
        for index in BEJARAS {
            if self.gyerekek[index].is_none() {
                continue;
            }
            let kvota = maradek / meglevok;
            if kvota == 0 {
                self.gyerekek[index] = None;
            } else {
                if let Some(gyermek) = self.gyerekek[index].as_mut() {
                    gyermek.redukal(kvota);
                }
                maradek -= kvota;
            }
            meglevok -= 1;
        }
    }

    fn atlag(&self) -> [u8; 3] {
        if self.darab == 0 {
            return [0; 3];
        }
        self.osszeg
            .map(|osszeg| (osszeg / self.darab).min(u32::from(u8::MAX)) as u8)
    }

    fn keres(&self, szin: [u8; 3]) -> [u8; 3] {
        if let Some(sajat) = self.sajat {
            return sajat;
        }
        if self.gyerekek.iter().all(Option::is_none) {
            return self.atlag();
        }
        let index = szin_index(szin, self.szint);
        if let Some(gyermek) = self.gyerekek[index].as_ref() {
            return gyermek.keres(szin);
        }
        if self.helyettesit {
            for testver in HELYETTESITO[index] {
                if let Some(gyermek) = self.gyerekek[testver].as_ref() {
                    return gyermek.keres(szin);
                }
            }
        }
        self.atlag()
    }
}

fn szin_index(szin: [u8; 3], szint: u8) -> usize {
    let bit = 7 - szint;
    (usize::from((szin[0] >> bit) & 1) << 2)
        | (usize::from((szin[1] >> bit) & 1) << 1)
        | usize::from((szin[2] >> bit) & 1)
}

#[cfg(test)]
mod tesztek {
    use super::{alkalmaz, LANC_NEV, NEV};
    use crate::{alkalmaz as alkalmaz_lanc, Hiba};
    use image::{Rgb, RgbImage};

    const TESZT_HELYETTESITO: [[usize; 7]; 8] = [
        [1, 2, 4, 3, 5, 6, 7],
        [2, 3, 5, 0, 7, 5, 4],
        [3, 1, 6, 0, 7, 4, 5],
        [2, 1, 5, 0, 7, 4, 6],
        [1, 5, 6, 0, 7, 2, 3],
        [4, 1, 3, 0, 7, 6, 2],
        [2, 4, 3, 7, 0, 5, 1],
        [6, 5, 3, 4, 2, 1, 0],
    ];

    const PICASAPY_ELVARASOK: &str = r#"
default_odd|5|3|QuantizePalette=1;|0,0,4d79af;1,0,4d79af;2,0,4d79af;3,0,8a9082;4,0,a38564;0,1,55a8b3;1,1,55a8b3;2,1,55a8b3;3,1,a38564;4,1,b26c4e;0,2,55a8b3;1,2,55a8b3;2,2,8a9082;3,2,b26c4e;4,2,b26c4e|fe3b1428c8822d88|0000000000021c41|
default_even|4|6|QuantizePalette=1;|0,0,347db3;3,0,8d8086;0,5,688265;3,5,858275;2,3,9e7962|84dd448ff98fabf7|000000000004f6b1|
steps_2_special|80|96|QuantizePalette=1,2,91,0;|0,0,0000ff;1,1,0000ff;40,48,00ff00;79,95,00ff00;79,0,00ff00;0,95,0000ff;0,1,0000ff|f5f6452422d56725|0000000540d7e200|
custom_all|17|11|QuantizePalette=1,19,40,50;|0,0,38678f;1,1,5b90ad;8,5,9d445a;16,10,70a7ad;16,0,a43c6e;0,10,a1473e|d158ad705188294d|00000000012c68ff|
steps_range_half_4_5|257|193|QuantizePalette=1,4.5,80,0;|0,0,5b5c5c;1,1,5b5c5c;128,96,8a8970;256,192,5b5c5c;256,0,5b5c5c;0,192,5b5c5c|2b45710e96538a30|000000e4d7331ffe|
steps_range_half_5_5|257|193|QuantizePalette=1,5.5,80,0;|0,0,5b5c5c;1,1,5b5c5c;128,96,8a8970;256,192,5b5c5c;256,0,5b5c5c;0,192,5b5c5c|0fd147562262b924|000000eeeaa845c4|
fade_half_37_5|9|7|QuantizePalette=1,8,80,37.5;|0,0,446996;8,0,679e88;0,6,86b36c;8,6,b95e60;4,3,b6646d|318e662fa38389f3|0000000000218621|
steps_min_below|80|64|QuantizePalette=1,1,80,0;|0,0,272c28;1,1,272c28;40,32,918790;79,63,272c28;79,0,272c28;0,63,272c28|e61baf8912b00368|00000001af1aa6ab|
steps_range_max|257|193|QuantizePalette=1,30,80,0;|0,0,5a8757;1,1,718a59;128,96,8a8958;256,192,718a8c;256,0,71718c;0,192,728a72|e82fdff1aa97cb74|00000137108e9003|
steps_range_above_max|257|193|QuantizePalette=1,100,80,0;|0,0,5a8757;1,1,718a59;128,96,8a8958;256,192,558a8b;256,0,73738b;0,192,728a72|c277c9cbcd202a31|000001335237815d|
smoothing_below_100|9|7|QuantizePalette=1,8,99.999,0;|0,0,414eb4;8,0,4bbb63;0,6,4bbb63;8,6,bb3c43;4,3,bb3c43|e7fb8b1dd9b1c6b9|00000000001dd9af|
smoothing_sigma_below_one|49|37|QuantizePalette=1,8,91.001,0;|0,0,3f42bf;1,1,5d5e5e;24,18,3f42bf;48,36,bd3c40;48,0,101010;0,36,3f42bf|d07cbc7d57b9ed61|00000000648fafdb|
smoothing_sigma_above_one|49|37|QuantizePalette=1,8,90.999,0;|0,0,3f42bf;1,1,5d5e5e;24,18,3f42bf;48,36,bd3c40;48,0,101010;0,36,3f42bf|d07cbc7d57b9ed61|00000000648fafdb|
smoothing_first_nonzero_weight|49|37|QuantizePalette=1,8,90.6875,0;|0,0,4346b7;1,1,5c5c5c;24,18,4346b7;48,36,b74346;48,0,121312;0,36,4346b7|80b44572c48a49aa|0000000062453938|
smoothing_below_first_weight|49|37|QuantizePalette=1,8,90.6876,0;|0,0,3f42bf;1,1,5d5e5e;24,18,3f42bf;48,36,bd3c40;48,0,101010;0,36,3f42bf|d07cbc7d57b9ed61|00000000648fafdb|
smoothing_sigma_equal_one|49|37|QuantizePalette=1,8,91,0;|0,0,3f42bf;1,1,5d5e5e;24,18,3f42bf;48,36,bd3c40;48,0,101010;0,36,3f42bf|d07cbc7d57b9ed61|00000000648fafdb|
smoothing_over_range|9|7|QuantizePalette=1,8,150,0;|0,0,414eb4;8,0,4bbb63;0,6,4bbb63;8,6,bb3c43;4,3,bb3c43|e7fb8b1dd9b1c6b9|00000000001dd9af|
smoothing_radius_dimension_cap|33|27|QuantizePalette=1,8,-2429,0;|0,0,73807d;1,1,73807d;16,13,7c7d7c;32,26,7a8485;32,0,838178;0,26,838178|3461601fee4b0036|000000001ac1e1fe|
fade_zero|9|7|QuantizePalette=1,8,80,0;|0,0,637797;8,0,628998;0,6,8f8868;8,6,946f66;4,3,946f66|044446fc7a5cdd54|0000000000210c0a|
fade_100|9|7|QuantizePalette=1,8,80,100;|0,0,135397;8,0,6bab7f;0,6,79fd75;8,6,d1555d;4,3,f2547a|82d51a68f105e21b|000000000022e500|
fade_below_range|9|7|QuantizePalette=1,8,80,-25;|0,0,637797;8,0,628998;0,6,8f8868;8,6,946f66;4,3,946f66|044446fc7a5cdd54|0000000000210c0a|
fade_above_range|9|7|QuantizePalette=1,8,80,125;|0,0,135397;8,0,6bab7f;0,6,79fd75;8,6,d1555d;4,3,f2547a|82d51a68f105e21b|000000000022e500|
steps_empty|9|7|QuantizePalette=1,,80,0;|0,0,135397;8,0,6bab7f;0,6,79fd75;8,6,d1555d;4,3,f2547a|82d51a68f105e21b|000000000022e500|QuantizePalette
smoothing_empty|9|7|QuantizePalette=1,8,,0;|0,0,135397;8,0,6bab7f;0,6,79fd75;8,6,d1555d;4,3,f2547a|82d51a68f105e21b|000000000022e500|QuantizePalette
fade_trailing_empty|9|7|QuantizePalette=1,8,80,;|0,0,135397;8,0,6bab7f;0,6,79fd75;8,6,d1555d;4,3,f2547a|82d51a68f105e21b|000000000022e500|QuantizePalette
steps_nonnumeric|9|7|QuantizePalette=1,blue,80,0;|0,0,135397;8,0,6bab7f;0,6,79fd75;8,6,d1555d;4,3,f2547a|82d51a68f105e21b|000000000022e500|QuantizePalette
smoothing_nonnumeric|9|7|QuantizePalette=1,8,nope,0;|0,0,135397;8,0,6bab7f;0,6,79fd75;8,6,d1555d;4,3,f2547a|82d51a68f105e21b|000000000022e500|QuantizePalette
fade_nonnumeric|9|7|QuantizePalette=1,8,80,nope;|0,0,135397;8,0,6bab7f;0,6,79fd75;8,6,d1555d;4,3,f2547a|82d51a68f105e21b|000000000022e500|QuantizePalette
steps_nonfinite_nan|9|7|QuantizePalette=1,nan,80,0;|0,0,637797;8,0,628998;0,6,8f8868;8,6,946f66;4,3,946f66|044446fc7a5cdd54|0000000000210c0a|
smoothing_nonfinite_inf|9|7|QuantizePalette=1,8,inf,0;|0,0,637797;8,0,628998;0,6,8f8868;8,6,946f66;4,3,946f66|044446fc7a5cdd54|0000000000210c0a|
fade_nonfinite_overflow|9|7|QuantizePalette=1,8,80,1e999;|0,0,637797;8,0,628998;0,6,8f8868;8,6,946f66;4,3,946f66|044446fc7a5cdd54|0000000000210c0a|
too_few_fields_picarust_cut|9|7|QuantizePalette=1,8,80;|0,0,135397;8,0,6bab7f;0,6,79fd75;8,6,d1555d;4,3,f2547a|82d51a68f105e21b|000000000022e500|
too_many_fields_picarust_cut|9|7|QuantizePalette=1,8,80,0,6;|0,0,135397;8,0,6bab7f;0,6,79fd75;8,6,d1555d;4,3,f2547a|82d51a68f105e21b|000000000022e500|
sample_width_49|49|13|QuantizePalette=1,8,80,0;|0,0,697491;1,1,202020;24,6,040404;48,12,938a91;48,0,688a68;0,12,908569|f3d72d7b4c0c1057|000000000aef622b|
sample_width_50|50|13|QuantizePalette=1,8,80,0;|0,0,697491;1,1,202020;25,6,917368;49,12,202020;49,0,688a68;0,12,928567|046e832666dea2ee|000000000b7b2e83|
sample_width_51|51|13|QuantizePalette=1,8,80,0;|0,0,6a7590;1,1,1e1e1d;25,6,917569;50,12,1e1e1d;50,0,698968;0,12,908567|9f86faece71f0199|000000000bcca5b4|
one_by_n|1|17|QuantizePalette=1,8,20,25;|0,0,1c5c91;0,16,28afcd;0,8,8186af|211552aaf2060999|000000000002858e|
n_by_one|17|1|QuantizePalette=1,8,20,25;|0,0,49698e;16,0,b32a6a;8,0,76a07d|726c9b079487caf0|000000000002aea8|
large_odd_non_square|1500|1001|QuantizePalette=1,8,80,0;|0,0,6b788e;1,1,525352;750,500,525352;1499,1000,6b788e;1499,0,90856a;0,1000,90856a|864c4432d0a789a2|0003d979ad7e6f5e|
radius_253_large|520|520|QuantizePalette=1,8,-2429,0;|0,0,7b7c7c;1,1,7b7c7c;260,260,7b7c7c;519,519,807d7a;519,0,76807a;0,519,7b7c7c|4d8fcf2a2ecbe4f8|00002506ed9b1636|
radius_above_253_large|520|520|QuantizePalette=1,8,-2439,0;|0,0,7b7c7c;1,1,7b7c7c;260,260,7b7c7c;519,519,807d7a;519,0,76807a;0,519,7b7c7c|4d8fcf2a2ecbe4f8|00002506ed9b1636|
steps_3_missing|200|200|QuantizePalette=1,3,91,0;|0,0,408080;1,1,4040c0;100,100,4040c0;199,199,4040c0;199,0,4040c0;0,199,4040c0|4dbbba7dd4668c25|000000b2d10b56c0|
steps_4_missing|200|200|QuantizePalette=1,4,91,0;|0,0,408080;1,1,4040c0;100,100,4040c0;199,199,4040c0;199,0,4040c0;0,199,4040c0|4dbbba7dd4668c25|000000b2d10b56c0|
steps_2_single_root_multishade|40|60|QuantizePalette=1,2,91,0;|0,0,a01e1f;1,1,bf3f3f;20,30,bf3f3f;39,59,bf3f3f;39,0,bf3f3f;0,59,bf3f3f|20021e35ce577fb8|00000000a3810417|
sample_rounding_4x4|4|4|QuantizePalette=1,8,91,0;|0,0,3e5eb4;3,0,9474ee;0,3,462806;3,3,b22f47;2,2,98d917|ef965ed29b86658f|00000000000205cb|
sample_width_f32_84|84|84|QuantizePalette=1,8,91,0;|0,0,4641be;1,1,7d7f7f;42,42,c7bd40;83,83,b4bebf;83,0,7d7f7f;0,83,c640bf|8ff6721b220648c3|00000006763e4b5f|
sample_width_f32_156|156|156|QuantizePalette=1,8,91,0;|0,0,3e3fc2;1,1,7f7f7f;78,78,3e3fc2;155,155,7f7f7f;155,0,40be40;0,155,3e3fc2|0732aed668d78f8b|0000004d3a791c7a|
sample_width_f32_168|168|168|QuantizePalette=1,8,91,0;|0,0,373fc0;1,1,7f7f7f;84,84,c83f3f;167,167,7f7f7f;167,0,7f7f7f;0,167,7f7f7f|f8f67e4926c0da9c|00000067ce7555a3|
sample_width_f32_212|212|212|QuantizePalette=1,8,91,0;|0,0,413ebd;1,1,7f7f7f;106,106,c13fc1;211,211,bbc0bd;211,0,bd3f41;0,211,41c03f|0bbd36a20f71651d|0000010737c7309a|
blur_band_2_lower|257|193|QuantizePalette=1,8,81,0;|0,0,6b7892;1,1,5d5d5d;128,96,917891;256,192,92786c;256,0,6b7892;0,192,92786c|91e373018b116369|0000011f0775b747|
blur_band_2_inside|257|193|QuantizePalette=1,8,80.875,0;|0,0,6b7890;1,1,5c5d5c;128,96,8f788f;256,192,90786b;256,0,6b7890;0,192,90786b|0457f4ba8c779e02|00000119f3644053|
blur_band_2_upper|257|193|QuantizePalette=1,8,80.35,0;|0,0,6b7890;1,1,5c5d5c;128,96,8f788f;256,192,90786b;256,0,6b7890;0,192,90786b|0457f4ba8c779e02|00000119f3644053|
blur_band_3_lower|257|193|QuantizePalette=1,8,71,0;|0,0,5c5c5c;1,1,5c5c5c;128,96,887b88;256,192,887b72;256,0,737b88;0,192,887b72|7486af476b118fb2|000001123be5053f|
blur_band_3_inside|257|193|QuantizePalette=1,8,70.875,0;|0,0,5c5c5c;1,1,5c5c5c;128,96,887b88;256,192,887b72;256,0,737b88;0,192,887b72|7486af476b118fb2|000001123be5053f|
blur_band_3_upper|257|193|QuantizePalette=1,8,70.375,0;|0,0,5c5c5c;1,1,5c5c5c;128,96,887b88;256,192,887b72;256,0,737b88;0,192,887b72|7486af476b118fb2|000001123be5053f|
blur_band_4_lower|257|193|QuantizePalette=1,8,61,0;|0,0,7c7c81;1,1,5d5d5d;128,96,7c7c81;256,192,817d7c;256,0,7c7c81;0,192,817d7c|d5be67e7d29e2969|00000103a5ffea9a|
blur_band_4_inside|257|193|QuantizePalette=1,8,60.875,0;|0,0,7b7c80;1,1,7b7c80;128,96,7b7c80;256,192,807c7c;256,0,7b7c80;0,192,807c7c|59dfb1542f95cbf6|000000f59ff15bf4|
blur_band_4_upper|257|193|QuantizePalette=1,8,59.7,0;|0,0,7b7c80;1,1,7b7c80;128,96,7b7c80;256,192,807c7c;256,0,7b7c80;0,192,807c7c|59dfb1542f95cbf6|000000f59ff15bf4|
blur_band_5_lower|257|193|QuantizePalette=1,8,51,0;|0,0,7c7c80;1,1,7c7c80;128,96,7c7c80;256,192,807d7d;256,0,7c7c80;0,192,807d7d|f3b560af0f1b58ff|000000fc0bbf2975|
blur_band_5_inside|257|193|QuantizePalette=1,8,50.875,0;|0,0,7b7a80;1,1,7b7a80;128,96,595959;256,192,827c7c;256,0,7b7a80;0,192,827c7c|025a8c539ef08bdb|000000f03d73a8ec|
blur_band_5_upper|257|193|QuantizePalette=1,8,49.7,0;|0,0,7b7a80;1,1,7b7a80;128,96,595959;256,192,827c7c;256,0,7b7a80;0,192,827c7c|025a8c539ef08bdb|000000f03d73a8ec|
helyettesito_0_0|200|200|QuantizePalette=1,2,91,0;|0,0,4040c0;1,1,4040c0;100,100,4040c0;199,199,4040c0;199,0,4040c0;0,199,4040c0|f3d74f7de41e6225|000000b2d10b5700|
helyettesito_0_1|200|200|QuantizePalette=1,2,91,0;|0,0,40c040;1,1,40c040;100,100,40c040;199,199,40c040;199,0,40c040;0,199,40c040|a74e9deb99be6225|000000b2d0bd3700|
helyettesito_0_2|200|200|QuantizePalette=1,2,91,0;|0,0,c04040;1,1,c04040;100,100,c04040;199,199,c04040;199,0,c04040;0,199,c04040|cf7d6ae8e04c3925|000000b510fa4e00|
helyettesito_0_3|200|200|QuantizePalette=1,2,91,0;|0,0,40c0c0;1,1,40c0c0;100,100,40c0c0;199,199,40c0c0;199,0,40c0c0;0,199,40c0c0|adcbbdae750be225|000000fa57be6700|
helyettesito_0_4|200|200|QuantizePalette=1,2,91,0;|0,0,c040c0;1,1,c040c0;100,100,c040c0;199,199,c040c0;199,0,c040c0;0,199,c040c0|809c704426c1e225|000000fa57704700|
helyettesito_0_5|200|200|QuantizePalette=1,2,91,0;|0,0,c0c040;1,1,c0c040;100,100,c0c040;199,199,c0c040;199,0,c0c040;0,199,c0c040|abfed37483599725|000000fc97aaed00|
helyettesito_1_0|200|200|QuantizePalette=1,2,91,0;|0,0,40c040;1,1,40c040;100,100,40c040;199,199,40c040;199,0,40c040;0,199,40c040|7d2f178d12fd8925|000000b51145fd00|
helyettesito_1_1|200|200|QuantizePalette=1,2,91,0;|0,0,40c0c0;1,1,40c0c0;100,100,40c0c0;199,199,40c0c0;199,0,40c0c0;0,199,40c0c0|adcbbdae750be225|000000fa57be6700|
helyettesito_1_2|200|200|QuantizePalette=1,2,91,0;|0,0,c040c0;1,1,c040c0;100,100,c040c0;199,199,c040c0;199,0,c040c0;0,199,c040c0|f17ede522fa66225|000000f5d66af000|
helyettesito_1_3|200|200|QuantizePalette=1,2,91,0;|0,0,404040;1,1,404040;100,100,404040;199,199,404040;199,0,404040;0,199,404040|7d30a471b5a30325|000000720b984400|
helyettesito_1_4|200|200|QuantizePalette=1,2,91,0;|0,0,c040c0;1,1,c0c0c0;100,100,c0c0c0;199,199,c0c0c0;199,0,c0c0c0;0,199,c0c0c0|266061e5f34d61a5|0000013f9da1e300|
helyettesito_1_5|200|200|QuantizePalette=1,2,91,0;|0,0,c040c0;1,1,c040c0;100,100,c040c0;199,199,c040c0;199,0,c040c0;0,199,c040c0|f76063dea05d6d25|000000f816ec6300|
helyettesito_2_0|200|200|QuantizePalette=1,2,91,0;|0,0,40c0c0;1,1,40c0c0;100,100,40c0c0;199,199,40c0c0;199,0,40c0c0;0,199,40c0c0|0f78b0fffd522325|000000f8173cf400|
helyettesito_2_1|200|200|QuantizePalette=1,2,91,0;|0,0,4040c0;1,1,4040c0;100,100,4040c0;199,199,4040c0;199,0,4040c0;0,199,4040c0|a5ca9bdff872c125|000000b5118cca00|
helyettesito_2_2|200|200|QuantizePalette=1,2,91,0;|0,0,c0c040;1,1,c0c040;100,100,c0c040;199,199,c0c040;199,0,c0c040;0,199,c0c040|03ddd85d58fbe225|000000f5d61f4100|
helyettesito_2_3|200|200|QuantizePalette=1,2,91,0;|0,0,404040;1,1,404040;100,100,404040;199,199,404040;199,0,404040;0,199,404040|7d30a471b5a30325|000000720b984400|
helyettesito_2_4|200|200|QuantizePalette=1,2,91,0;|0,0,c0c0c0;1,1,c0c0c0;100,100,c0c0c0;199,199,c0c0c0;199,0,c0c0c0;0,199,c0c0c0|bd68e7f8fd96e225|0000013d5d1b8f00|
helyettesito_2_5|200|200|QuantizePalette=1,2,91,0;|0,0,c04040;1,1,c04040;100,100,c04040;199,199,c04040;199,0,c04040;0,199,c04040|b107c1055749bf25|000000b510f7dd00|
helyettesito_3_0|200|200|QuantizePalette=1,2,91,0;|0,0,40c040;1,1,40c040;100,100,40c040;199,199,40c040;199,0,40c040;0,199,40c040|dda8bf0e22b8e225|000000b2d0c21900|
helyettesito_3_1|200|200|QuantizePalette=1,2,91,0;|0,0,4040c0;1,1,4040c0;100,100,4040c0;199,199,4040c0;199,0,4040c0;0,199,4040c0|7d59c99f56c9f125|000000b5118f3b00|
helyettesito_3_2|200|200|QuantizePalette=1,2,91,0;|0,0,c040c0;1,1,c040c0;100,100,c040c0;199,199,c040c0;199,0,c040c0;0,199,c040c0|f17ede522fa66225|000000f5d66af000|
helyettesito_3_3|200|200|QuantizePalette=1,2,91,0;|0,0,404040;1,1,404040;100,100,404040;199,199,404040;199,0,404040;0,199,404040|7d30a471b5a30325|000000720b984400|
helyettesito_3_4|200|200|QuantizePalette=1,2,91,0;|0,0,c0c0c0;1,1,c0c0c0;100,100,c0c0c0;199,199,c0c0c0;199,0,c0c0c0;0,199,c0c0c0|bd68e7f8fd96e225|0000013d5d1b8f00|
helyettesito_3_5|200|200|QuantizePalette=1,2,91,0;|0,0,c04040;1,1,c04040;100,100,c04040;199,199,c04040;199,0,c04040;0,199,c04040|d9789345f8f28f25|000000b510f56c00|
helyettesito_4_0|200|200|QuantizePalette=1,2,91,0;|0,0,4040c0;1,1,4040c0;100,100,4040c0;199,199,4040c0;199,0,4040c0;0,199,4040c0|7d59c99f56c9f125|000000b5118f3b00|
helyettesito_4_1|200|200|QuantizePalette=1,2,91,0;|0,0,c040c0;1,1,c040c0;100,100,c040c0;199,199,c040c0;199,0,c040c0;0,199,c040c0|809c704426c1e225|000000fa57704700|
helyettesito_4_2|200|200|QuantizePalette=1,2,91,0;|0,0,c0c040;1,1,c0c040;100,100,c0c040;199,199,c0c040;199,0,c0c040;0,199,c0c040|03ddd85d58fbe225|000000f5d61f4100|
helyettesito_4_3|200|200|QuantizePalette=1,2,91,0;|0,0,404040;1,1,404040;100,100,404040;199,199,404040;199,0,404040;0,199,404040|7d30a471b5a30325|000000720b984400|
helyettesito_4_4|200|200|QuantizePalette=1,2,91,0;|0,0,c0c0c0;1,1,c0c0c0;100,100,c0c0c0;199,199,c0c0c0;199,0,c0c0c0;0,199,c0c0c0|2e4b5607067b6225|0000013d5d1e0000|
helyettesito_4_5|200|200|QuantizePalette=1,2,91,0;|0,0,40c040;1,1,40c040;100,100,40c040;199,199,40c040;199,0,40c040;0,199,40c040|7d2f178d12fd8925|000000b51145fd00|
helyettesito_5_0|200|200|QuantizePalette=1,2,91,0;|0,0,c04040;1,1,c04040;100,100,c04040;199,199,c04040;199,0,c04040;0,199,c04040|181cc5974515e225|000000b2d0766a00|
helyettesito_5_1|200|200|QuantizePalette=1,2,91,0;|0,0,4040c0;1,1,4040c0;100,100,4040c0;199,199,4040c0;199,0,4040c0;0,199,4040c0|9bcf7382dfcc6b25|000000b51191ac00|
helyettesito_5_2|200|200|QuantizePalette=1,2,91,0;|0,0,40c0c0;1,1,40c0c0;100,100,40c0c0;199,199,40c0c0;199,0,40c0c0;0,199,40c0c0|e425ded0fe066225|000000f5d6b69f00|
helyettesito_5_3|200|200|QuantizePalette=1,2,91,0;|0,0,404040;1,1,404040;100,100,404040;199,199,404040;199,0,404040;0,199,404040|7d30a471b5a30325|000000720b984400|
helyettesito_5_4|200|200|QuantizePalette=1,2,91,0;|0,0,c0c0c0;1,1,c0c0c0;100,100,c0c0c0;199,199,c0c0c0;199,0,c0c0c0;0,199,c0c0c0|f818ef3bc5c17125|0000013f9d9f7300|
helyettesito_5_5|200|200|QuantizePalette=1,2,91,0;|0,0,c0c040;1,1,c0c040;100,100,c0c040;199,199,c0c040;199,0,c0c040;0,199,c0c040|a203ab176ab34125|000000f816a32500|
helyettesito_6_0|200|200|QuantizePalette=1,2,91,0;|0,0,40c040;1,1,40c040;100,100,40c040;199,199,40c040;199,0,40c040;0,199,40c040|a74e9deb99be6225|000000b2d0bd3700|
helyettesito_6_1|200|200|QuantizePalette=1,2,91,0;|0,0,c04040;1,1,c04040;100,100,c04040;199,199,c04040;199,0,c04040;0,199,c04040|cf7d6ae8e04c3925|000000b510fa4e00|
helyettesito_6_2|200|200|QuantizePalette=1,2,91,0;|0,0,40c0c0;1,1,40c0c0;100,100,40c0c0;199,199,40c0c0;199,0,40c0c0;0,199,40c0c0|f103071c744fa925|000000fc98424b00|
helyettesito_6_3|200|200|QuantizePalette=1,2,91,0;|0,0,c0c0c0;1,1,c0c0c0;100,100,c0c0c0;199,199,c0c0c0;199,0,c0c0c0;0,199,c0c0c0|168e991f4ec3eb25|0000013b1c9a1c00|
helyettesito_6_4|200|200|QuantizePalette=1,2,91,0;|0,0,404040;1,1,404040;100,100,404040;199,199,404040;199,0,404040;0,199,404040|c02ab7b99e616225|0000006fcb146000|
helyettesito_6_5|200|200|QuantizePalette=1,2,91,0;|0,0,c040c0;1,1,c040c0;100,100,c040c0;199,199,c040c0;199,0,c040c0;0,199,c040c0|3e46e002cb08b725|000000f816f14500|
helyettesito_7_0|200|200|QuantizePalette=1,2,91,0;|0,0,c0c040;1,1,c0c040;100,100,c0c040;199,199,c0c040;199,0,c0c040;0,199,c0c040|cd83b73ad0016225|000000fa57270900|
helyettesito_7_1|200|200|QuantizePalette=1,2,91,0;|0,0,c040c0;1,1,c040c0;100,100,c040c0;199,199,c040c0;199,0,c040c0;0,199,c040c0|2c072b3daf906225|000000fa57752900|
helyettesito_7_2|200|200|QuantizePalette=1,2,91,0;|0,0,40c0c0;1,1,40c0c0;100,100,40c0c0;199,199,40c0c0;199,0,40c0c0;0,199,40c0c0|c89234dbd2a6d925|000000f817381200|
helyettesito_7_3|200|200|QuantizePalette=1,2,91,0;|0,0,c04040;1,1,c04040;100,100,c04040;199,199,c04040;199,0,c04040;0,199,c04040|52a51282c4ffe225|000000b2d073f900|
helyettesito_7_4|200|200|QuantizePalette=1,2,91,0;|0,0,40c040;1,1,40c040;100,100,40c040;199,199,40c040;199,0,40c040;0,199,40c040|dda8bf0e22b8e225|000000b2d0c21900|
helyettesito_7_5|200|200|QuantizePalette=1,2,91,0;|0,0,4040c0;1,1,4040c0;100,100,4040c0;199,199,4040c0;199,0,4040c0;0,199,4040c0|c44045c381753b25|000000b090877300|
"#;

    fn tesztkep(szelesseg: u32, magassag: u32, nev: &str) -> RgbImage {
        if let Some((index, pozicio)) = nev
            .strip_prefix("helyettesito_")
            .and_then(|resz| resz.split_once('_'))
            .and_then(|(index, pozicio)| Some((index.parse::<usize>().ok()?, pozicio.parse::<usize>().ok()?)))
        {
            let egyik = TESZT_HELYETTESITO[index][pozicio];
            let masik = TESZT_HELYETTESITO[index][pozicio + 1];
            let mut kep = RgbImage::from_pixel(szelesseg, magassag, Rgb(szin_octans(egyik)));
            for y in (2..magassag).step_by(4) {
                for x in (2..szelesseg).step_by(4) {
                    if x >= szelesseg / 2 && y % 4 == 2 {
                        kep.put_pixel(x, y, Rgb(szin_octans(masik)));
                    }
                }
            }
            kep.put_pixel(0, 0, Rgb(szin_octans(index)));
            return kep;
        }
        if nev == "steps_3_missing" || nev == "steps_4_missing" {
            let mut kep = RgbImage::from_pixel(szelesseg, magassag, Rgb(szin_octans(1)));
            for y in (2..magassag).step_by(4) {
                for x in (2..szelesseg).step_by(4) {
                    if x >= szelesseg / 2 {
                        kep.put_pixel(x, y, Rgb(szin_octans(2)));
                    }
                }
            }
            kep.put_pixel(0, 0, Rgb(szin_octans(0)));
            return kep;
        }
        if nev == "steps_2_single_root_multishade" {
            let mut kep = RgbImage::from_fn(szelesseg, magassag, |x, y| {
                let x = u64::from(x);
                let y = u64::from(y);
                Rgb([
                    128 + ((17 * x + 19 * y + 7) % 128) as u8,
                    ((11 * x + 23 * y + 31) % 128) as u8,
                    ((29 * x + 13 * y + 53) % 128) as u8,
                ])
            });
            kep.put_pixel(0, 40, Rgb(szin_octans(3)));
            return kep;
        }
        RgbImage::from_fn(szelesseg, magassag, |x, y| {
            if nev == "steps_2_special" {
                if x == 0 && y == 1 {
                    Rgb([0, 0, 0])
                } else if x < szelesseg / 2 {
                    Rgb([0, 0, 255])
                } else {
                    Rgb([0, 255, 0])
                }
            } else {
                let x = u64::from(x);
                let y = u64::from(y);
                if nev.starts_with("steps_range") {
                    let xy = x * y;
                    Rgb([
                        ((37 * x + 71 * y + 17 * (xy % 251) + 13) % 256) as u8,
                        ((19 * x + 43 * y + 23 * (xy % 239) + 101) % 256) as u8,
                        ((61 * x + 11 * y + 29 * (xy % 233) + 47) % 256) as u8,
                    ])
                } else {
                    Rgb([
                        ((43 * x + 17 * y + 19) % 256) as u8,
                        ((11 * x + 71 * y + 83) % 256) as u8,
                        ((29 * x + 37 * y + 151) % 256) as u8,
                    ])
                }
            }
        })
    }

    fn szin_octans(index: usize) -> [u8; 3] {
        [
            if index & 4 == 0 { 64 } else { 192 },
            if index & 2 == 0 { 64 } else { 192 },
            if index & 1 == 0 { 64 } else { 192 },
        ]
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

    fn u8_hex(harom_bajt: &str) -> [u8; 3] {
        let bajt = |index| {
            u8::from_str_radix(&harom_bajt[index..index + 2], 16).unwrap_or_default()
        };
        [bajt(0), bajt(2), bajt(4)]
    }

    #[test]
    fn effektnev_a_picasapy_pontos_lancnevet_hasznalja() {
        assert_eq!(NEV, "quantizepalette");
        assert_eq!(LANC_NEV, "QuantizePalette");
        assert_eq!(NEV, LANC_NEV.to_ascii_lowercase());
    }

    #[test]
    fn picasapy_teljes_lanc_mind_az_ot_rogzitett_esete_bitre_egyezik() {
        let esetek: [(&str, &[u8], &[u8]); 5] = [
            (
                "QuantizePalette=1;",
                include_bytes!("../../../../elvarasok/effekt/bemenet/borton.png"),
                include_bytes!("../../../../elvarasok/effekt/quantizepalette/alap__borton.png"),
            ),
            (
                "QuantizePalette=1;",
                include_bytes!("../../../../elvarasok/effekt/bemenet/szinatmenet.png"),
                include_bytes!("../../../../elvarasok/effekt/quantizepalette/alap__szinatmenet.png"),
            ),
            (
                "QuantizePalette=1,19,40,50;",
                include_bytes!("../../../../elvarasok/effekt/bemenet/alakzatok.png"),
                include_bytes!("../../../../elvarasok/effekt/quantizepalette/nem_alap__alakzatok.png"),
            ),
            (
                "QuantizePalette=1,19,40,50;",
                include_bytes!("../../../../elvarasok/effekt/bemenet/borton.png"),
                include_bytes!("../../../../elvarasok/effekt/quantizepalette/nem_alap__borton.png"),
            ),
            (
                "QuantizePalette=1,19,40,50;",
                include_bytes!("../../../../elvarasok/effekt/bemenet/szinatmenet.png"),
                include_bytes!("../../../../elvarasok/effekt/quantizepalette/nem_alap__szinatmenet.png"),
            ),
        ];

        for (lanc, bemenet, elvart) in esetek {
            let bemenet = image::load_from_memory(bemenet)
                .map(|kep| kep.to_rgb8())
                .unwrap_or_default();
            let elvart = image::load_from_memory(elvart)
                .map(|kep| kep.to_rgb8())
                .unwrap_or_default();
            let kapott = alkalmaz_lanc(lanc, &bemenet).unwrap_or_default();
            let elteresek: Vec<_> = kapott
                .enumerate_pixels()
                .filter_map(|(x, y, pixel)| (pixel != elvart.get_pixel(x, y)).then_some((x, y)))
                .collect();
            assert!(
                elteresek.is_empty(),
                "{lanc}: {} eltérő képpont, első helyek: {:?}",
                elteresek.len(),
                &elteresek[..elteresek.len().min(12)]
            );
        }
    }

    #[test]
    fn picasapy_teljes_lanc_tablaja_minden_parametert_es_pixelt_egyeztet() {
        let mut esetek = 0;
        for sor in PICASAPY_ELVARASOK.lines().filter(|sor| !sor.is_empty()) {
            let mezok: Vec<_> = sor.split('|').collect();
            assert_eq!(mezok.len(), 8, "hibás táblasor: {sor}");
            let szelesseg = mezok[1].parse().unwrap_or_default();
            let magassag = mezok[2].parse().unwrap_or_default();
            let bemenet = tesztkep(szelesseg, magassag, mezok[0]);
            let kimenet = alkalmaz_lanc(mezok[3], &bemenet).unwrap_or_default();
            for minta in mezok[4].split(';') {
                let minta: Vec<_> = minta.split(',').collect();
                assert_eq!(minta.len(), 3, "hibás pixelminta: {minta:?}");
                let x = minta[0].parse().unwrap_or_default();
                let y = minta[1].parse().unwrap_or_default();
                assert_eq!(
                    kimenet.get_pixel(x, y).0,
                    u8_hex(minta[2]),
                    "{} ({x},{y})",
                    mezok[0]
                );
            }
            assert_eq!(teljes_hash(&kimenet), (mezok[5].into(), mezok[6].into()), "{}", mezok[0]);
            if !mezok[7].is_empty() || mezok[0].contains("picarust_cut") {
                assert_eq!(kimenet, bemenet, "{}", mezok[0]);
            }
            esetek += 1;
        }
        assert_eq!(esetek, 109, "A referencia-tábla esetszáma megváltozott");
    }

    #[test]
    fn parameterhiany_ures_es_ervenytelen_szoveg_kezelese() {
        let kep = tesztkep(17, 11, "parameter");
        let alap = alkalmaz(&kep, &[]).unwrap_or_default();
        for parameterek in [&[][..], &["8"][..], &["8", "80"][..], &["8", "80", "0"][..]] {
            let parameterek: Vec<_> = parameterek.iter().map(|ertek| (*ertek).to_owned()).collect();
            assert_eq!(alkalmaz(&kep, &parameterek), Ok(alap.clone()));
        }

        for (mezo, hibas) in [(0, ""), (1, "nincs"), (2, "") ] {
            let mut parameterek = vec!["8".to_owned(), "80".to_owned(), "0".to_owned()];
            parameterek[mezo] = hibas.to_owned();
            assert!(matches!(
                alkalmaz(&kep, &parameterek),
                Err(Hiba::HibasParameter { ref effekt, .. }) if effekt == NEV
            ));
        }

        for (mezo, nem_veges) in [(0, "nan"), (1, "inf"), (2, "1e999")] {
            let mut parameterek = vec!["8".to_owned(), "80".to_owned(), "0".to_owned()];
            parameterek[mezo] = nem_veges.to_owned();
            assert_eq!(alkalmaz(&kep, &parameterek), Ok(alap.clone()));
        }
    }

    #[test]
    fn picasapy_blur_sugarainak_kvantalo_hatarai_egyeznek() {
        let esetek = [
            (f32::NAN, 0.0),
            (0.9999, 0.0),
            (1.0, 1.0),
            (2.0, 2.0),
            (2.0001, 2.065),
            (2.0645, 2.065),
            (2.065, 2.065),
            (2.066, 2.066),
            (3.0, 3.0625),
            (3.062, 3.0625),
            (3.0625, 3.0625),
            (3.07, 3.07),
            (4.0, 4.0),
            (4.0001, 4.13),
            (4.1295, 4.13),
            (4.13, 4.13),
            (5.0, 5.0),
            (5.0001, 5.13),
            (5.1295, 5.13),
            (5.13, 5.13),
        ];
        for (bemenet, elvart) in esetek {
            assert_eq!(
                crate::effektek::_effekt_hdr::sugar_kvantal(bemenet),
                elvart,
                "{bemenet}"
            );
        }
    }

    #[test]
    fn ures_es_egypixeles_kepeken_nem_panikol() {
        for (szelesseg, magassag) in [(0, 0), (0, 5), (5, 0), (1, 1)] {
            let bemenet = RgbImage::new(szelesseg, magassag);
            assert_eq!(alkalmaz(&bemenet, &[]), Ok(bemenet));
        }
    }

    #[test]
    fn oktree_az_elso_beszurt_szin_atlagat_tarolja() {
        let mut csomopont = super::Csomopont::uj(0, 2, false);
        csomopont.beszur([17, 83, 201]);
        assert_eq!(csomopont.sajat, Some([17, 83, 201]));
        assert_eq!(csomopont.darab, 1);
    }
}
