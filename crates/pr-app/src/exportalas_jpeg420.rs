//! Baseline 4:2:0 JPEG-kódoló optimalizált Huffman-táblákkal az export EXIF-bélyegképéhez
//! (#787), a PicasaPy `exif_belyegkep.py` (`cv2.IMWRITE_JPEG_SAMPLING_FACTOR_420`,
//! `IMWRITE_JPEG_OPTIMIZE=1`) beállításai szerint.

use std::f64::consts::{FRAC_1_SQRT_2, PI};

use image::RgbImage;

use crate::exportalas::{ALAP_TABLAK, ATLOS};

#[derive(Clone, Copy)]
struct HuffmanKod {
    kod: u16,
    hossz: u8,
}

struct HuffmanTabla {
    bitek: [u8; 16],
    ertekek: Vec<u8>,
    kodok: [HuffmanKod; 256],
}

/// A kép JPEG-kódolása 4:2:0 mintavételezéssel, IJG-táblákkal és optimalizált Huffman-kódokkal.
pub(super) fn kodol_420(kep: &RgbImage, minoseg: u8) -> Option<Vec<u8>> {
    let (szel, mag) = kep.dimensions();
    let (szel_u16, mag_u16) = (u16::try_from(szel).ok()?, u16::try_from(mag).ok()?);
    if szel == 0 || mag == 0 {
        return None;
    }
    let lum_qt = meretezett_tabla(&ALAP_TABLAK[0], minoseg);
    let kro_qt = meretezett_tabla(&ALAP_TABLAK[1], minoseg);
    let dct_mag = dct_mag_matrix();

    let mcu_szel = szel.div_ceil(16);
    let mcu_mag = mag.div_ceil(16);
    let blokk_db = (mcu_szel * mcu_mag * 6) as usize;
    let mut blokkok: Vec<[i16; 64]> = Vec::with_capacity(blokk_db);

    for my in 0..mcu_mag {
        for mx in 0..mcu_szel {
            let x0 = mx * 16;
            let y0 = my * 16;
            for &(dx, dy) in &[(0u32, 0u32), (8, 0), (0, 8), (8, 8)] {
                let mut y_blokk = [0.0f64; 64];
                for py in 0..8u32 {
                    for px in 0..8u32 {
                        let rgb = mintavetelezes(kep, x0 + dx + px, y0 + dy + py);
                        let y = 0.299 * f64::from(rgb[0])
                            + 0.587 * f64::from(rgb[1])
                            + 0.114 * f64::from(rgb[2])
                            - 128.0;
                        y_blokk[(py * 8 + px) as usize] = y.clamp(-128.0, 127.0);
                    }
                }
                blokkok.push(kvantalt_cikcakk(&y_blokk, &lum_qt, &dct_mag));
            }

            let mut cb_blokk = [0.0f64; 64];
            let mut cr_blokk = [0.0f64; 64];
            for cy in 0..8u32 {
                for cx in 0..8u32 {
                    let bx = x0 + cx * 2;
                    let by = y0 + cy * 2;
                    let mut sum = [0.0f64; 3];
                    for oy in 0..2u32 {
                        for ox in 0..2u32 {
                            let rgb = mintavetelezes(kep, bx + ox, by + oy);
                            for c in 0..3 {
                                sum[c] += f64::from(rgb[c]);
                            }
                        }
                    }
                    let (r, g, b) = (sum[0] * 0.25, sum[1] * 0.25, sum[2] * 0.25);
                    let cb = -0.168_736 * r - 0.331_264 * g + 0.5 * b;
                    let cr = 0.5 * r - 0.418_688 * g - 0.081_312 * b;
                    let idx = (cy * 8 + cx) as usize;
                    cb_blokk[idx] = cb.clamp(-128.0, 127.0);
                    cr_blokk[idx] = cr.clamp(-128.0, 127.0);
                }
            }
            blokkok.push(kvantalt_cikcakk(&cb_blokk, &kro_qt, &dct_mag));
            blokkok.push(kvantalt_cikcakk(&cr_blokk, &kro_qt, &dct_mag));
        }
    }

    let mut dc_gyak = [[0u32; 256]; 2];
    let mut ac_gyak = [[0u32; 256]; 2];
    let mut elozo_dc = [0i16; 3];
    for (i, blokk) in blokkok.iter().enumerate() {
        let mcu_pos = i % 6;
        let (komp, tabla_id) = match mcu_pos {
            0..=3 => (0, 0),
            4 => (1, 1),
            _ => (2, 1),
        };
        szamol_blokk(
            blokk,
            &mut elozo_dc[komp],
            &mut dc_gyak[tabla_id],
            &mut ac_gyak[tabla_id],
        );
    }

    let dc0 = optimalis_huffman(&dc_gyak[0]);
    let ac0 = optimalis_huffman(&ac_gyak[0]);
    let dc1 = optimalis_huffman(&dc_gyak[1]);
    let ac1 = optimalis_huffman(&ac_gyak[1]);

    let mut ki = Vec::with_capacity(4096);
    // SOI + APP0 (JFIF 1.01, egység 0, 1:1)
    ki.extend_from_slice(&[
        0xFF, 0xD8, 0xFF, 0xE0, 0x00, 0x10, b'J', b'F', b'I', b'F', 0x00, 0x01, 0x01, 0x00, 0x00,
        0x01, 0x00, 0x01, 0x00, 0x00,
    ]);
    ir_dqt(&mut ki, 0, &lum_qt);
    ir_dqt(&mut ki, 1, &kro_qt);
    // SOF0: 4:2:0
    ki.extend_from_slice(&[0xFF, 0xC0, 0x00, 0x11, 0x08]);
    ki.extend_from_slice(&mag_u16.to_be_bytes());
    ki.extend_from_slice(&szel_u16.to_be_bytes());
    ki.extend_from_slice(&[0x03, 0x01, 0x22, 0x00, 0x02, 0x11, 0x01, 0x03, 0x11, 0x01]);
    ir_dht(&mut ki, 0x00, &dc0);
    ir_dht(&mut ki, 0x10, &ac0);
    ir_dht(&mut ki, 0x01, &dc1);
    ir_dht(&mut ki, 0x11, &ac1);
    // SOS
    ki.extend_from_slice(&[
        0xFF, 0xDA, 0x00, 0x0C, 0x03, 0x01, 0x00, 0x02, 0x11, 0x03, 0x11, 0x00, 0x3F, 0x00,
    ]);

    let mut bit_iro = BitIro::uj(&mut ki);
    let mut elozo_dc = [0i16; 3];
    for (i, blokk) in blokkok.iter().enumerate() {
        let mcu_pos = i % 6;
        let (komp, dc, ac) = match mcu_pos {
            0..=3 => (0, &dc0, &ac0),
            4 => (1, &dc1, &ac1),
            _ => (2, &dc1, &ac1),
        };
        ir_blokk(&mut bit_iro, blokk, &mut elozo_dc[komp], dc, ac);
    }
    bit_iro.lezar();
    ki.extend_from_slice(&[0xFF, 0xD9]);
    Some(ki)
}

fn mintavetelezes(kep: &RgbImage, x: u32, y: u32) -> [u8; 3] {
    let cx = x.min(kep.width() - 1);
    let cy = y.min(kep.height() - 1);
    kep.get_pixel(cx, cy).0
}

fn meretezett_tabla(alap: &[u8; 64], minoseg: u8) -> [u8; 64] {
    let q = u32::from(minoseg.clamp(1, 100));
    let mertek = if q < 50 { 5000 / q } else { 200 - q * 2 };
    let mut ki = [0u8; 64];
    for i in 0..64 {
        let ert = (u32::from(alap[i]) * mertek + 50) / 100;
        ki[i] = ert.clamp(1, 255) as u8;
    }
    ki
}

fn dct_mag_matrix() -> [[f64; 8]; 8] {
    let mut m = [[0.0f64; 8]; 8];
    for (u, sor) in m.iter_mut().enumerate() {
        let alpha = if u == 0 { FRAC_1_SQRT_2 } else { 1.0 };
        for (x, cella) in sor.iter_mut().enumerate() {
            *cella = alpha * 0.5 * ((2 * x + 1) as f64 * u as f64 * PI / 16.0).cos();
        }
    }
    m
}

fn kvantalt_cikcakk(blokk: &[f64; 64], qt: &[u8; 64], dct_mag: &[[f64; 8]; 8]) -> [i16; 64] {
    let mut tmp = [[0.0f64; 8]; 8];
    for y in 0..8 {
        for u in 0..8 {
            let mut s = 0.0;
            for x in 0..8 {
                s += blokk[y * 8 + x] * dct_mag[u][x];
            }
            tmp[y][u] = s;
        }
    }
    let mut dct = [0.0f64; 64];
    for v in 0..8 {
        for u in 0..8 {
            let mut s = 0.0;
            for y in 0..8 {
                s += tmp[y][u] * dct_mag[v][y];
            }
            dct[v * 8 + u] = s;
        }
    }
    let mut ki = [0i16; 64];
    for k in 0..64 {
        let idx = ATLOS[k];
        ki[k] = (dct[idx] / f64::from(qt[idx])).round() as i16;
    }
    ki
}

fn kategoria(val: i16) -> u8 {
    if val == 0 {
        0
    } else {
        (16 - val.unsigned_abs().leading_zeros()) as u8
    }
}

fn szamol_blokk(
    blokk: &[i16; 64],
    elozo_dc: &mut i16,
    dc_gyak: &mut [u32; 256],
    ac_gyak: &mut [u32; 256],
) {
    let diff = blokk[0] - *elozo_dc;
    *elozo_dc = blokk[0];
    dc_gyak[usize::from(kategoria(diff))] += 1;

    let utolso = (1..64).rfind(|&k| blokk[k] != 0).unwrap_or(0);
    let mut nullak = 0u8;
    for &egyutthato in &blokk[1..=utolso] {
        if egyutthato == 0 {
            nullak += 1;
        } else {
            while nullak >= 16 {
                ac_gyak[0xF0] += 1;
                nullak -= 16;
            }
            ac_gyak[usize::from((nullak << 4) | kategoria(egyutthato))] += 1;
            nullak = 0;
        }
    }
    if utolso < 63 {
        ac_gyak[0x00] += 1;
    }
}

fn optimalis_huffman(gyak: &[u32; 256]) -> HuffmanTabla {
    let mut f = [0u64; 257];
    let mut ossz = 0u64;
    for i in 0..256 {
        f[i] = u64::from(gyak[i]);
        ossz += f[i];
    }
    if ossz == 0 {
        f[0] = 1;
    }
    f[256] = 1;

    let mut meret = [0u8; 257];
    let mut kovetkezo = [-1i16; 257];

    loop {
        let mut c1 = None;
        for (i, &ert) in f.iter().enumerate() {
            if ert > 0 && c1.is_none_or(|m| ert <= f[m]) {
                c1 = Some(i);
            }
        }
        let Some(c1) = c1 else {
            break;
        };
        let mut c2 = None;
        for (i, &ert) in f.iter().enumerate() {
            if i != c1 && ert > 0 && c2.is_none_or(|m| ert <= f[m]) {
                c2 = Some(i);
            }
        }
        let Some(c2) = c2 else {
            break;
        };
        f[c1] += f[c2];
        f[c2] = 0;
        let mut p = c1 as i16;
        loop {
            meret[p as usize] += 1;
            if kovetkezo[p as usize] < 0 {
                break;
            }
            p = kovetkezo[p as usize];
        }
        kovetkezo[p as usize] = c2 as i16;
        let mut q = c2 as i16;
        loop {
            meret[q as usize] += 1;
            if kovetkezo[q as usize] < 0 {
                break;
            }
            q = kovetkezo[q as usize];
        }
    }

    let mut nyers_bitek = [0u8; 33];
    for &m in &meret {
        if m > 0 {
            let idx = usize::from(m).min(32);
            nyers_bitek[idx] += 1;
        }
    }
    for i in (17..=32).rev() {
        while nyers_bitek[i] > 0 {
            let mut j = i - 2;
            while nyers_bitek[j] == 0 {
                j -= 1;
            }
            nyers_bitek[i] -= 2;
            nyers_bitek[i - 1] += 1;
            nyers_bitek[j + 1] += 2;
            nyers_bitek[j] -= 1;
        }
    }
    let mut i = 16;
    while i > 0 && nyers_bitek[i] == 0 {
        i -= 1;
    }
    if i > 0 {
        nyers_bitek[i] -= 1;
    }

    let mut bitek = [0u8; 16];
    bitek.copy_from_slice(&nyers_bitek[1..=16]);
    let mut ertekek: Vec<u8> = (0u8..=255).filter(|&s| meret[usize::from(s)] > 0).collect();
    ertekek.sort_by_key(|&s| (meret[usize::from(s)], s));

    let mut kodok = [HuffmanKod { kod: 0, hossz: 0 }; 256];
    let mut kod = 0u16;
    let mut idx = 0usize;
    for (h_idx, &db) in bitek.iter().enumerate() {
        let hossz = (h_idx + 1) as u8;
        for _ in 0..db {
            if let Some(&sym) = ertekek.get(idx) {
                kodok[usize::from(sym)] = HuffmanKod { kod, hossz };
                idx += 1;
            }
            kod += 1;
        }
        kod <<= 1;
    }
    HuffmanTabla {
        bitek,
        ertekek,
        kodok,
    }
}

fn ir_dqt(ki: &mut Vec<u8>, id: u8, qt: &[u8; 64]) {
    ki.extend_from_slice(&[0xFF, 0xDB, 0x00, 0x43, id]);
    for &idx in &ATLOS {
        ki.push(qt[idx]);
    }
}

fn ir_dht(ki: &mut Vec<u8>, tc_th: u8, tabla: &HuffmanTabla) {
    let hossz = 3 + 16 + tabla.ertekek.len();
    ki.extend_from_slice(&[0xFF, 0xC4]);
    ki.extend_from_slice(&(hossz as u16).to_be_bytes());
    ki.push(tc_th);
    ki.extend_from_slice(&tabla.bitek);
    ki.extend_from_slice(&tabla.ertekek);
}

struct BitIro<'a> {
    ki: &'a mut Vec<u8>,
    puffer: u32,
    bitek: u8,
}

impl<'a> BitIro<'a> {
    fn uj(ki: &'a mut Vec<u8>) -> Self {
        Self {
            ki,
            puffer: 0,
            bitek: 0,
        }
    }

    fn ir(&mut self, ertek: u16, hossz: u8) {
        if hossz == 0 {
            return;
        }
        let maszk = (1u32 << hossz) - 1;
        self.puffer = (self.puffer << hossz) | (u32::from(ertek) & maszk);
        self.bitek += hossz;
        while self.bitek >= 8 {
            self.bitek -= 8;
            let b = (self.puffer >> self.bitek) as u8;
            self.ki.push(b);
            if b == 0xFF {
                self.ki.push(0x00);
            }
        }
    }

    fn ir_ertek(&mut self, sym: HuffmanKod, egyutthato: i16, kat: u8) {
        self.ir(sym.kod, sym.hossz);
        if kat > 0 {
            let bit_ertek = if egyutthato >= 0 {
                egyutthato as u16
            } else {
                (egyutthato - 1) as u16
            };
            self.ir(bit_ertek, kat);
        }
    }

    fn lezar(&mut self) {
        if self.bitek > 0 {
            let maradek = 8 - self.bitek;
            self.ir((1u16 << maradek) - 1, maradek);
        }
    }
}

fn ir_blokk(
    iro: &mut BitIro<'_>,
    blokk: &[i16; 64],
    elozo_dc: &mut i16,
    dc: &HuffmanTabla,
    ac: &HuffmanTabla,
) {
    let diff = blokk[0] - *elozo_dc;
    *elozo_dc = blokk[0];
    let kat = kategoria(diff);
    iro.ir_ertek(dc.kodok[usize::from(kat)], diff, kat);

    let utolso = (1..64).rfind(|&k| blokk[k] != 0).unwrap_or(0);
    let mut nullak = 0u8;
    for &egyutthato in &blokk[1..=utolso] {
        if egyutthato == 0 {
            nullak += 1;
        } else {
            while nullak >= 16 {
                let zrl = ac.kodok[0xF0];
                iro.ir(zrl.kod, zrl.hossz);
                nullak -= 16;
            }
            let kat = kategoria(egyutthato);
            let sym = usize::from((nullak << 4) | kat);
            iro.ir_ertek(ac.kodok[sym], egyutthato, kat);
            nullak = 0;
        }
    }
    if utolso < 63 {
        let eob = ac.kodok[0x00];
        iro.ir(eob.kod, eob.hossz);
    }
}
