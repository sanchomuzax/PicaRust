//! JPEG-fejlécolvasás és alapszintű (baseline) JPEG-kódolás egyedi kvantálási táblákkal
//! és választható színes mintavételezéssel (#786), a PicasaPy `export_jpeg.py`
//! és `export_settings.py` szerint.

use super::{ALAP_TABLAK, ATLOS};
use image::RgbImage;
use std::path::Path;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(super) enum Mintavetel {
    Y444,
    Y422,
    Y420,
}

impl Mintavetel {
    fn faktorok(self) -> (usize, usize) {
        match self {
            Self::Y444 => (1, 1),
            Self::Y422 => (2, 1),
            Self::Y420 => (2, 2),
        }
    }
}

pub(super) struct JpegParameterek {
    pub(super) mintavetel: Mintavetel,
    /// `(tabla_id, 64 cikcakk sorrendű kvantáló érték)`
    pub(super) tablak: Vec<(u8, [u16; 64])>,
    /// A kimeneti 3 komponens (Y, Cb, Cr) táblaindex-hozzárendelése.
    pub(super) komponens_tablak: [u8; 3],
}

/// Szabványos IJG kvantálási táblák a megadott minőségre (`1..=100`) és mintavételezésre.
pub(super) fn szabvanyos_parameterek(minoseg: u8, mintavetel: Mintavetel) -> JpegParameterek {
    let q = u32::from(minoseg.max(1));
    let mertek = if q < 50 { 5000 / q } else { 200 - q * 2 };
    let tabla = |sorszam: usize| -> [u16; 64] {
        let mut ki = [1u16; 64];
        for (hely, cel) in ki.iter_mut().enumerate() {
            let alap = u32::from(ALAP_TABLAK[sorszam][ATLOS[hely]]);
            *cel = ((alap * mertek + 50) / 100).clamp(1, 255) as u16;
        }
        ki
    };
    JpegParameterek {
        mintavetel,
        tablak: vec![(0, tabla(0)), (1, tabla(1))],
        komponens_tablak: [0, 1, 1],
    }
}

/// A forrás JPEG kvantálási táblái és mintavételezése, vagy `None` nem JPEG,
/// sérült vagy nem támogatott (pl. 4:4:0, 4:1:1) forrás esetén.
pub(super) fn forras_parameterek(forras: &Path) -> Option<JpegParameterek> {
    let bajtok = std::fs::read(forras).ok()?;
    forras_parameterek_bajtokbol(&bajtok)
}

fn forras_parameterek_bajtokbol(bajtok: &[u8]) -> Option<JpegParameterek> {
    if bajtok.get(..2)? != [0xFF, 0xD8] {
        return None;
    }
    let mut nyers_tablak: [Option<[u16; 64]>; 4] = [None, None, None, None];
    let mut sof: Option<(Mintavetel, [u8; 3])> = None;
    let mut hely = 2;
    while hely + 1 < bajtok.len() {
        if bajtok[hely] != 0xFF {
            return None;
        }
        while bajtok.get(hely + 1) == Some(&0xFF) {
            hely += 1;
        }
        let jel = *bajtok.get(hely + 1)?;
        if jel == 0xDA || jel == 0xD9 {
            break;
        }
        if jel == 0x01 || (0xD0..=0xD7).contains(&jel) {
            hely += 2;
            continue;
        }
        let hossz = usize::from(u16::from_be_bytes([
            *bajtok.get(hely + 2)?,
            *bajtok.get(hely + 3)?,
        ]));
        if hossz < 2 || hely + 2 + hossz > bajtok.len() {
            return None;
        }
        let torzs = &bajtok[hely + 4..hely + 2 + hossz];
        if jel == 0xDB {
            dqt_beolvas(torzs, &mut nyers_tablak)?;
        } else if matches!(jel, 0xC0..=0xC3 | 0xC5..=0xC7 | 0xC9..=0xCB | 0xCD..=0xCF) {
            sof = Some(sof_beolvas(torzs)?);
        }
        hely += 2 + hossz;
    }
    let (mintavetel, komponens_tablak) = sof?;
    for &tq in &komponens_tablak {
        nyers_tablak.get(usize::from(tq))?.as_ref()?;
    }
    let tablak: Vec<(u8, [u16; 64])> = nyers_tablak
        .into_iter()
        .enumerate()
        .filter_map(|(idx, t)| t.map(|tabla| (idx as u8, tabla)))
        .collect();
    if tablak.is_empty() {
        return None;
    }
    Some(JpegParameterek {
        mintavetel,
        tablak,
        komponens_tablak,
    })
}

fn dqt_beolvas(torzs: &[u8], tablak: &mut [Option<[u16; 64]>; 4]) -> Option<()> {
    let mut b = 0;
    while b < torzs.len() {
        let fej = *torzs.get(b)?;
        let pq = fej >> 4;
        let tq = usize::from(fej & 0x0F);
        if tq >= 4 {
            return None;
        }
        b += 1;
        let mut tabla = [0u16; 64];
        match pq {
            0 => {
                let forras = torzs.get(b..b + 64)?;
                for (cel, &ertek) in tabla.iter_mut().zip(forras) {
                    if ertek == 0 {
                        return None;
                    }
                    *cel = u16::from(ertek);
                }
                b += 64;
            }
            1 => {
                let forras = torzs.get(b..b + 128)?;
                for (cel, &par) in tabla.iter_mut().zip(forras.as_chunks::<2>().0) {
                    let ertek = u16::from_be_bytes(par);
                    if ertek == 0 {
                        return None;
                    }
                    *cel = ertek;
                }
                b += 128;
            }
            _ => return None,
        }
        tablak[tq] = Some(tabla);
    }
    Some(())
}

fn sof_beolvas(torzs: &[u8]) -> Option<(Mintavetel, [u8; 3])> {
    let n = usize::from(*torzs.get(5)?);
    if !matches!(n, 1 | 3 | 4) || torzs.len() < 6 + 3 * n {
        return None;
    }
    let y_hv = *torzs.get(7)?;
    let y_h = y_hv >> 4;
    let y_v = y_hv & 0x0F;
    for i in 1..n {
        if *torzs.get(7 + i * 3)? != 0x11 {
            return None;
        }
    }
    let mintavetel = match (y_h, y_v) {
        (1, 1) => Mintavetel::Y444,
        (2, 1) => Mintavetel::Y422,
        (2, 2) => Mintavetel::Y420,
        _ => return None,
    };
    let y_tq = *torzs.get(8)?;
    let komponens_tablak = if n == 1 {
        [y_tq, y_tq, y_tq]
    } else {
        [y_tq, *torzs.get(11)?, *torzs.get(14)?]
    };
    Some((mintavetel, komponens_tablak))
}

const STD_DC_LUM_HOSSZ: [u8; 16] = [0, 1, 5, 1, 1, 1, 1, 1, 1, 0, 0, 0, 0, 0, 0, 0];
const STD_DC_LUM_ERTEK: [u8; 12] = [0, 1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11];
const STD_DC_CHR_HOSSZ: [u8; 16] = [0, 3, 1, 1, 1, 1, 1, 1, 1, 1, 1, 0, 0, 0, 0, 0];
const STD_DC_CHR_ERTEK: [u8; 12] = [0, 1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11];
const STD_AC_LUM_HOSSZ: [u8; 16] = [0, 2, 1, 3, 3, 2, 4, 3, 5, 5, 4, 4, 0, 0, 1, 125];
const STD_AC_LUM_ERTEK: [u8; 162] = [
    0x01, 0x02, 0x03, 0x00, 0x04, 0x11, 0x05, 0x12, 0x21, 0x31, 0x41, 0x06, 0x13, 0x51, 0x61, 0x07,
    0x22, 0x71, 0x14, 0x32, 0x81, 0x91, 0xA1, 0x08, 0x23, 0x42, 0xB1, 0xC1, 0x15, 0x52, 0xD1, 0xF0,
    0x24, 0x33, 0x62, 0x72, 0x82, 0x09, 0x0A, 0x16, 0x17, 0x18, 0x19, 0x1A, 0x25, 0x26, 0x27, 0x28,
    0x29, 0x2A, 0x34, 0x35, 0x36, 0x37, 0x38, 0x39, 0x3A, 0x43, 0x44, 0x45, 0x46, 0x47, 0x48, 0x49,
    0x4A, 0x53, 0x54, 0x55, 0x56, 0x57, 0x58, 0x59, 0x5A, 0x63, 0x64, 0x65, 0x66, 0x67, 0x68, 0x69,
    0x6A, 0x73, 0x74, 0x75, 0x76, 0x77, 0x78, 0x79, 0x7A, 0x83, 0x84, 0x85, 0x86, 0x87, 0x88, 0x89,
    0x8A, 0x92, 0x93, 0x94, 0x95, 0x96, 0x97, 0x98, 0x99, 0x9A, 0xA2, 0xA3, 0xA4, 0xA5, 0xA6, 0xA7,
    0xA8, 0xA9, 0xAA, 0xB2, 0xB3, 0xB4, 0xB5, 0xB6, 0xB7, 0xB8, 0xB9, 0xBA, 0xC2, 0xC3, 0xC4, 0xC5,
    0xC6, 0xC7, 0xC8, 0xC9, 0xCA, 0xD2, 0xD3, 0xD4, 0xD5, 0xD6, 0xD7, 0xD8, 0xD9, 0xDA, 0xE1, 0xE2,
    0xE3, 0xE4, 0xE5, 0xE6, 0xE7, 0xE8, 0xE9, 0xEA, 0xF1, 0xF2, 0xF3, 0xF4, 0xF5, 0xF6, 0xF7, 0xF8,
    0xF9, 0xFA,
];
const STD_AC_CHR_HOSSZ: [u8; 16] = [0, 2, 1, 2, 4, 4, 3, 4, 7, 5, 4, 4, 0, 1, 2, 119];
const STD_AC_CHR_ERTEK: [u8; 162] = [
    0x00, 0x01, 0x02, 0x03, 0x11, 0x04, 0x05, 0x21, 0x31, 0x06, 0x12, 0x41, 0x51, 0x07, 0x61, 0x71,
    0x13, 0x22, 0x32, 0x81, 0x08, 0x14, 0x42, 0x91, 0xA1, 0xB1, 0xC1, 0x09, 0x23, 0x33, 0x52, 0xF0,
    0x15, 0x62, 0x72, 0xD1, 0x0A, 0x16, 0x24, 0x34, 0xE1, 0x25, 0xF1, 0x17, 0x18, 0x19, 0x1A, 0x26,
    0x27, 0x28, 0x29, 0x2A, 0x35, 0x36, 0x37, 0x38, 0x39, 0x3A, 0x43, 0x44, 0x45, 0x46, 0x47, 0x48,
    0x49, 0x4A, 0x53, 0x54, 0x55, 0x56, 0x57, 0x58, 0x59, 0x5A, 0x63, 0x64, 0x65, 0x66, 0x67, 0x68,
    0x69, 0x6A, 0x73, 0x74, 0x75, 0x76, 0x77, 0x78, 0x79, 0x7A, 0x82, 0x83, 0x84, 0x85, 0x86, 0x87,
    0x88, 0x89, 0x8A, 0x92, 0x93, 0x94, 0x95, 0x96, 0x97, 0x98, 0x99, 0x9A, 0xA2, 0xA3, 0xA4, 0xA5,
    0xA6, 0xA7, 0xA8, 0xA9, 0xAA, 0xB2, 0xB3, 0xB4, 0xB5, 0xB6, 0xB7, 0xB8, 0xB9, 0xBA, 0xC2, 0xC3,
    0xC4, 0xC5, 0xC6, 0xC7, 0xC8, 0xC9, 0xCA, 0xD2, 0xD3, 0xD4, 0xD5, 0xD6, 0xD7, 0xD8, 0xD9, 0xDA,
    0xE2, 0xE3, 0xE4, 0xE5, 0xE6, 0xE7, 0xE8, 0xE9, 0xEA, 0xF2, 0xF3, 0xF4, 0xF5, 0xF6, 0xF7, 0xF8,
    0xF9, 0xFA,
];

fn huff_tabla(hosszok: &[u8; 16], ertekek: &[u8]) -> [(u16, u8); 256] {
    let mut tabla = [(0u16, 0u8); 256];
    let mut kod = 0u16;
    let mut idx = 0usize;
    for (hossz_idx, &darab) in hosszok.iter().enumerate() {
        let hossz = (hossz_idx + 1) as u8;
        for _ in 0..darab {
            if let Some(&szimbolum) = ertekek.get(idx) {
                tabla[usize::from(szimbolum)] = (kod, hossz);
            }
            kod = kod.wrapping_add(1);
            idx += 1;
        }
        kod <<= 1;
    }
    tabla
}

fn dct_alap() -> [[f64; 8]; 8] {
    let mut alap = [[0.0; 8]; 8];
    let inv_sqrt2 = 1.0 / 2.0_f64.sqrt();
    for (u, sor) in alap.iter_mut().enumerate() {
        let cu = if u == 0 { inv_sqrt2 } else { 1.0 };
        for (x, ertek) in sor.iter_mut().enumerate() {
            let szog = ((2 * x + 1) * u) as f64 * std::f64::consts::PI / 16.0;
            *ertek = 0.5 * cu * szog.cos();
        }
    }
    alap
}

fn fdct(blokk: &[f64; 64], alap: &[[f64; 8]; 8]) -> [f64; 64] {
    let mut koztes = [0.0; 64];
    for sor in 0..8 {
        for oszlop in 0..8 {
            let mut osszeg = 0.0;
            for k in 0..8 {
                osszeg += (blokk[sor * 8 + k] - 128.0) * alap[oszlop][k];
            }
            koztes[sor * 8 + oszlop] = osszeg;
        }
    }
    let mut ki = [0.0; 64];
    for sor in 0..8 {
        for oszlop in 0..8 {
            let mut osszeg = 0.0;
            for k in 0..8 {
                osszeg += alap[sor][k] * koztes[k * 8 + oszlop];
            }
            ki[sor * 8 + oszlop] = osszeg;
        }
    }
    ki
}

struct BitIro<'a> {
    cel: &'a mut Vec<u8>,
    tarolo: u32,
    bitek: u8,
}

impl<'a> BitIro<'a> {
    fn uj(cel: &'a mut Vec<u8>) -> Self {
        Self {
            cel,
            tarolo: 0,
            bitek: 0,
        }
    }

    fn ir(&mut self, ertek: u16, hossz: u8) {
        for i in (0..hossz).rev() {
            self.tarolo = (self.tarolo << 1) | u32::from((ertek >> i) & 1);
            self.bitek += 1;
            if self.bitek == 8 {
                let bajt = self.tarolo as u8;
                self.cel.push(bajt);
                if bajt == 0xFF {
                    self.cel.push(0x00);
                }
                self.tarolo = 0;
                self.bitek = 0;
            }
        }
    }

    fn zar(mut self) {
        if self.bitek > 0 {
            let maradek = 8 - self.bitek;
            self.ir((1u16 << maradek) - 1, maradek);
        }
    }
}

fn bit_meret(v: i32) -> u8 {
    if v == 0 {
        0
    } else {
        (32 - v.abs().leading_zeros()) as u8
    }
}

fn ertek_bitek(v: i32, s: u8) -> u16 {
    if v > 0 {
        v as u16
    } else {
        (v + (1 << s) - 1) as u16
    }
}

fn blokk_kodol(
    blokk: &[f64; 64],
    alap: &[[f64; 8]; 8],
    prev_dc: i32,
    qtabla_zz: &[u16; 64],
    dc_huff: &[(u16, u8); 256],
    ac_huff: &[(u16, u8); 256],
    iro: &mut BitIro<'_>,
) -> i32 {
    let egyutthatok = fdct(blokk, alap);
    let mut q = [0i32; 64];
    for i in 0..64 {
        let nyers = (egyutthatok[ATLOS[i]] / f64::from(qtabla_zz[i])).round() as i32;
        q[i] = nyers.clamp(-1023, 1023);
    }
    let dc_kul = q[0] - prev_dc;
    let dc_s = bit_meret(dc_kul);
    let (dc_k, dc_h) = dc_huff[usize::from(dc_s)];
    iro.ir(dc_k, dc_h);
    if dc_s > 0 {
        iro.ir(ertek_bitek(dc_kul, dc_s), dc_s);
    }
    let mut nullak = 0u8;
    for &ertek in &q[1..] {
        if ertek == 0 {
            nullak += 1;
        } else {
            while nullak >= 16 {
                let (k, h) = ac_huff[0xF0];
                iro.ir(k, h);
                nullak -= 16;
            }
            let s = bit_meret(ertek);
            let rs = usize::from((nullak << 4) | s);
            let (k, h) = ac_huff[rs];
            iro.ir(k, h);
            iro.ir(ertek_bitek(ertek, s), s);
            nullak = 0;
        }
    }
    if nullak > 0 {
        let (k, h) = ac_huff[0x00];
        iro.ir(k, h);
    }
    q[0]
}

fn rgb_bol_ycbcr(kep: &RgbImage, x: usize, y: usize) -> (f64, f64, f64) {
    let px = kep.get_pixel(
        x.min(kep.width() as usize - 1) as u32,
        y.min(kep.height() as usize - 1) as u32,
    );
    let [r, g, b] = px.0.map(f64::from);
    let y_e = 0.299 * r + 0.587 * g + 0.114 * b;
    let cb = -0.168736 * r - 0.331264 * g + 0.5 * b + 128.0;
    let cr = 0.5 * r - 0.418688 * g - 0.081312 * b + 128.0;
    (y_e, cb, cr)
}

fn dht_ir(ki: &mut Vec<u8>, osztaly_id: u8, hosszok: &[u8; 16], ertekek: &[u8]) {
    let hossz = u16::try_from(3 + hosszok.len() + ertekek.len()).unwrap_or(0);
    ki.extend_from_slice(&[0xFF, 0xC4]);
    ki.extend_from_slice(&hossz.to_be_bytes());
    ki.push(osztaly_id);
    ki.extend_from_slice(hosszok);
    ki.extend_from_slice(ertekek);
}

fn tabla_keres(tablak: &[(u8, [u16; 64])], tq: u8) -> Result<&[u16; 64], String> {
    tablak
        .iter()
        .find(|(id, _)| *id == tq)
        .map(|(_, t)| t)
        .ok_or_else(|| format!("hiányzó kvantálási tábla: {tq}"))
}

/// Alapszintű JPEG-kódolás a megadott kvantálási táblákkal és mintavételezéssel.
pub(super) fn kodol(kep: &RgbImage, param: &JpegParameterek) -> Result<Vec<u8>, String> {
    let (szel, mag) = (kep.width(), kep.height());
    let szel16 = u16::try_from(szel)
        .ok()
        .filter(|&v| v > 0)
        .ok_or_else(|| format!("ervenytelen JPEG szelesseg: {szel}"))?;
    let mag16 = u16::try_from(mag)
        .ok()
        .filter(|&v| v > 0)
        .ok_or_else(|| format!("ervenytelen JPEG magassag: {mag}"))?;

    let q_y = tabla_keres(&param.tablak, param.komponens_tablak[0])?;
    let q_cb = tabla_keres(&param.tablak, param.komponens_tablak[1])?;
    let q_cr = tabla_keres(&param.tablak, param.komponens_tablak[2])?;

    let (yh, yv) = param.mintavetel.faktorok();
    let mut ki = Vec::with_capacity((szel as usize * mag as usize) / 2 + 1024);
    // SOI + JFIF APP0 (a metaadat-beszúrás az első APP0 szegmenst keresi)
    ki.extend_from_slice(&[
        0xFF, 0xD8, 0xFF, 0xE0, 0x00, 0x10, b'J', b'F', b'I', b'F', 0x00, 0x01, 0x01, 0x00, 0x00,
        0x01, 0x00, 0x01, 0x00, 0x00,
    ]);
    for (tq, tabla) in &param.tablak {
        let tizenhat = tabla.iter().any(|&v| v > 255);
        ki.extend_from_slice(&[0xFF, 0xDB]);
        if tizenhat {
            ki.extend_from_slice(&131u16.to_be_bytes());
            ki.push(0x10 | (*tq & 0x0F));
            for &v in tabla {
                ki.extend_from_slice(&v.to_be_bytes());
            }
        } else {
            ki.extend_from_slice(&67u16.to_be_bytes());
            ki.push(*tq & 0x0F);
            for &v in tabla {
                ki.push(v as u8);
            }
        }
    }
    ki.extend_from_slice(&[0xFF, 0xC0, 0x00, 0x11, 0x08]);
    ki.extend_from_slice(&mag16.to_be_bytes());
    ki.extend_from_slice(&szel16.to_be_bytes());
    ki.extend_from_slice(&[
        3,
        1,
        ((yh as u8) << 4) | (yv as u8),
        param.komponens_tablak[0],
        2,
        0x11,
        param.komponens_tablak[1],
        3,
        0x11,
        param.komponens_tablak[2],
    ]);
    dht_ir(&mut ki, 0x00, &STD_DC_LUM_HOSSZ, &STD_DC_LUM_ERTEK);
    dht_ir(&mut ki, 0x10, &STD_AC_LUM_HOSSZ, &STD_AC_LUM_ERTEK);
    dht_ir(&mut ki, 0x01, &STD_DC_CHR_HOSSZ, &STD_DC_CHR_ERTEK);
    dht_ir(&mut ki, 0x11, &STD_AC_CHR_HOSSZ, &STD_AC_CHR_ERTEK);
    ki.extend_from_slice(&[
        0xFF, 0xDA, 0x00, 0x0C, 3, 1, 0x00, 2, 0x11, 3, 0x11, 0x00, 0x3F, 0x00,
    ]);

    let dc_lum = huff_tabla(&STD_DC_LUM_HOSSZ, &STD_DC_LUM_ERTEK);
    let ac_lum = huff_tabla(&STD_AC_LUM_HOSSZ, &STD_AC_LUM_ERTEK);
    let dc_chr = huff_tabla(&STD_DC_CHR_HOSSZ, &STD_DC_CHR_ERTEK);
    let ac_chr = huff_tabla(&STD_AC_CHR_HOSSZ, &STD_AC_CHR_ERTEK);
    let alap = dct_alap();

    let mcu_w = 8 * yh;
    let mcu_h = 8 * yv;
    let pad_w = (szel as usize).div_ceil(mcu_w) * mcu_w;
    let pad_h = (mag as usize).div_ceil(mcu_h) * mcu_h;
    let mut prev = [0i32; 3];
    let mut iro = BitIro::uj(&mut ki);
    let mintak = f64::from((yh * yv) as u8);

    for my in (0..pad_h).step_by(mcu_h) {
        for mx in (0..pad_w).step_by(mcu_w) {
            for vy in 0..yv {
                for hx in 0..yh {
                    let mut y_blk = [0.0; 64];
                    for by in 0..8 {
                        for bx in 0..8 {
                            let (y_e, _, _) =
                                rgb_bol_ycbcr(kep, mx + hx * 8 + bx, my + vy * 8 + by);
                            y_blk[by * 8 + bx] = y_e;
                        }
                    }
                    prev[0] = blokk_kodol(&y_blk, &alap, prev[0], q_y, &dc_lum, &ac_lum, &mut iro);
                }
            }
            let mut cb_blk = [0.0; 64];
            let mut cr_blk = [0.0; 64];
            for by in 0..8 {
                for bx in 0..8 {
                    let mut cb_sum = 0.0;
                    let mut cr_sum = 0.0;
                    for dy in 0..yv {
                        for dx in 0..yh {
                            let (_, cb, cr) =
                                rgb_bol_ycbcr(kep, mx + bx * yh + dx, my + by * yv + dy);
                            cb_sum += cb;
                            cr_sum += cr;
                        }
                    }
                    cb_blk[by * 8 + bx] = cb_sum / mintak;
                    cr_blk[by * 8 + bx] = cr_sum / mintak;
                }
            }
            prev[1] = blokk_kodol(&cb_blk, &alap, prev[1], q_cb, &dc_chr, &ac_chr, &mut iro);
            prev[2] = blokk_kodol(&cr_blk, &alap, prev[2], q_cr, &dc_chr, &ac_chr, &mut iro);
        }
    }
    iro.zar();
    ki.extend_from_slice(&[0xFF, 0xD9]);
    Ok(ki)
}
