//! Memóriában lévő TrueType/OpenType állományok tábláinak beolvasása (#751).
//! A csomag nem végez lemezműveletet.

#[path = "szoveg_betu_gpos.rs"]
mod gpos;
pub(crate) use gpos::{betukoz_px, GposKern};

/// Egy TTF/TTC állományban talált betűváltozat alapadatai.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct BetuAdat {
    pub csalad: String,
    pub felkover: bool,
    pub dolt: bool,
    pub subfont: u32,
    /// Az `OS/2` súlyosztály (100-900); tábla nélkül 400, félkövérnél 700.
    pub suly: u16,
    /// Az `OS/2` szélességosztály (1-9); tábla nélkül 5 (normál).
    pub szelesseg: u16,
    /// Igaz a régi (1-es azonosítójú) családnéven feljegyzett másolatra: a
    /// Windowson mentett "Segoe UI Light" jellegű nevek ezen oldódnak fel.
    pub alnev: bool,
}

pub(super) fn u16_be(b: &[u8], off: usize) -> Option<u16> {
    let s = b.get(off..off.checked_add(2)?)?;
    Some(u16::from_be_bytes([s[0], s[1]]))
}

pub(super) fn i16_be(b: &[u8], off: usize) -> Option<i16> {
    u16_be(b, off).map(|v| v as i16)
}

pub(super) fn u32_be(b: &[u8], off: usize) -> Option<u32> {
    let s = b.get(off..off.checked_add(4)?)?;
    Some(u32::from_be_bytes([s[0], s[1], s[2], s[3]]))
}

pub(super) fn sfnt_offsetek(bytes: &[u8]) -> Vec<(u32, usize)> {
    if bytes.get(0..4) == Some(b"ttcf") {
        let Some(db) = u32_be(bytes, 8) else {
            return Vec::new();
        };
        let mut ki = Vec::new();
        for i in 0..db.min(128) {
            if let Some(off) = u32_be(bytes, 12 + (i as usize) * 4) {
                ki.push((i, off as usize));
            }
        }
        ki
    } else if bytes.len() >= 12 {
        vec![(0, 0)]
    } else {
        Vec::new()
    }
}

pub(super) fn sfnt_tabla<'a>(bytes: &'a [u8], sfnt_off: usize, tag: &[u8; 4]) -> Option<&'a [u8]> {
    let db = u16_be(bytes, sfnt_off.checked_add(4)?)? as usize;
    let tabla_kezdet = sfnt_off.checked_add(12)?;
    for i in 0..db {
        let rec = tabla_kezdet.checked_add(i * 16)?;
        if bytes.get(rec..rec + 4)? == tag {
            let off = u32_be(bytes, rec + 8)? as usize;
            let len = u32_be(bytes, rec + 12)? as usize;
            return bytes.get(off..off.checked_add(len)?);
        }
    }
    None
}

fn nev_szoveg(name: &[u8], cel_id: u16) -> Option<String> {
    let db = u16_be(name, 2)? as usize;
    let tar_off = u16_be(name, 4)? as usize;
    let mut legjobb: Option<(u8, String)> = None;
    for i in 0..db {
        let rec = 6 + i * 12;
        let plat = u16_be(name, rec)?;
        let enc = u16_be(name, rec + 2)?;
        let lang = u16_be(name, rec + 4)?;
        let id = u16_be(name, rec + 6)?;
        if id != cel_id {
            continue;
        }
        let len = u16_be(name, rec + 8)? as usize;
        let off = tar_off.checked_add(u16_be(name, rec + 10)? as usize)?;
        let nyers = name.get(off..off.checked_add(len)?)?;
        let (prioritas, szoveg) = if plat == 3 && (enc == 1 || enc == 10) {
            let p = if lang == 0x0409 { 4 } else { 3 };
            (p, utf16be_szoveg(nyers))
        } else if plat == 0 {
            (2, utf16be_szoveg(nyers))
        } else if plat == 1 && enc == 0 {
            let s: String = nyers.iter().map(|&b| char::from(b)).collect();
            (1, Some(s))
        } else {
            (0, None)
        };
        if let Some(s) = szoveg {
            let s = s.trim().to_owned();
            if !s.is_empty() && legjobb.as_ref().is_none_or(|(lp, _)| prioritas > *lp) {
                legjobb = Some((prioritas, s));
            }
        }
    }
    legjobb.map(|(_, s)| s)
}

fn utf16be_szoveg(nyers: &[u8]) -> Option<String> {
    if !nyers.len().is_multiple_of(2) {
        return None;
    }
    let egysegek: Vec<u16> = nyers
        .as_chunks::<2>()
        .0
        .iter()
        .map(|p| u16::from_be_bytes(*p))
        .collect();
    String::from_utf16(&egysegek).ok()
}

/// A betűfájlban lévő összes használható betűcsalád-változat.
pub fn ttf_betuk_adat(bytes: &[u8]) -> Vec<BetuAdat> {
    let mut eredmeny = Vec::new();
    for (subfont, sfnt_off) in sfnt_offsetek(bytes) {
        let Some(head) = sfnt_tabla(bytes, sfnt_off, b"head") else {
            continue;
        };
        let Some(name) = sfnt_tabla(bytes, sfnt_off, b"name") else {
            continue;
        };
        let van_kontur = (sfnt_tabla(bytes, sfnt_off, b"loca").is_some()
            && sfnt_tabla(bytes, sfnt_off, b"glyf").is_some())
            || sfnt_tabla(bytes, sfnt_off, b"CFF ").is_some()
            || sfnt_tabla(bytes, sfnt_off, b"CFF2").is_some();
        let van_minden = sfnt_tabla(bytes, sfnt_off, b"maxp").is_some()
            && sfnt_tabla(bytes, sfnt_off, b"hhea").is_some()
            && sfnt_tabla(bytes, sfnt_off, b"hmtx").is_some()
            && sfnt_tabla(bytes, sfnt_off, b"cmap").is_some()
            && van_kontur;
        if !van_minden {
            continue;
        }
        let csalad = nev_szoveg(name, 16).or_else(|| nev_szoveg(name, 1));
        let Some(csalad) = csalad else {
            continue;
        };
        let alcsalad = nev_szoveg(name, 17)
            .or_else(|| nev_szoveg(name, 2))
            .unwrap_or_default()
            .to_ascii_lowercase();
        let mac_style = u16_be(head, 44).unwrap_or(0);
        let os2 = sfnt_tabla(bytes, sfnt_off, b"OS/2");
        let os2_sel = os2.and_then(|t| u16_be(t, 62)).unwrap_or(0);
        let os2_suly = os2.and_then(|t| u16_be(t, 4)).filter(|s| *s > 0);
        // A félig félkövér változat nem foglalhatja el a félkövér helyét.
        let felig = alcsalad.contains("semi") || alcsalad.contains("demi");
        let felkover = !felig
            && ((os2_sel & 0x20 != 0)
                || (mac_style & 0x01 != 0)
                || os2_suly.is_some_and(|s| s >= 700)
                || alcsalad.contains("bold"));
        let suly = os2_suly.unwrap_or(if felkover { 700 } else { 400 });
        let szelesseg = os2
            .and_then(|t| u16_be(t, 6))
            .filter(|s| *s > 0)
            .unwrap_or(5);
        let dolt = (os2_sel & 0x01 != 0)
            || (mac_style & 0x02 != 0)
            || alcsalad.contains("italic")
            || alcsalad.contains("oblique");
        eredmeny.push(BetuAdat {
            csalad,
            felkover,
            dolt,
            subfont,
            suly,
            szelesseg,
            alnev: false,
        });
        let regi = nev_szoveg(name, 1).filter(|_| nev_szoveg(name, 16).is_some());
        let tipografiai = eredmeny.last().map(|a| a.csalad.clone());
        if let Some(regi) = regi.filter(|regi| Some(regi) != tipografiai.as_ref()) {
            let regi_stilus = nev_szoveg(name, 2).unwrap_or_default().to_ascii_lowercase();
            eredmeny.push(BetuAdat {
                csalad: regi,
                felkover: regi_stilus.contains("bold"),
                dolt: dolt || regi_stilus.contains("italic"),
                subfont,
                suly,
                szelesseg,
                alnev: true,
            });
        }
    }
    eredmeny
}

pub(crate) struct TtfForras<'a> {
    head: &'a [u8],
    maxp: &'a [u8],
    hhea: &'a [u8],
    hmtx: &'a [u8],
    loca: &'a [u8],
    glyf: &'a [u8],
    cmap: &'a [u8],
}

impl<'a> TtfForras<'a> {
    pub(crate) fn betolt(bytes: &'a [u8], subfont: u32) -> Option<Self> {
        let (_, sfnt_off) = sfnt_offsetek(bytes)
            .into_iter()
            .find(|(idx, _)| *idx == subfont)?;
        Some(Self {
            head: sfnt_tabla(bytes, sfnt_off, b"head")?,
            maxp: sfnt_tabla(bytes, sfnt_off, b"maxp")?,
            hhea: sfnt_tabla(bytes, sfnt_off, b"hhea")?,
            hmtx: sfnt_tabla(bytes, sfnt_off, b"hmtx")?,
            loca: sfnt_tabla(bytes, sfnt_off, b"loca")?,
            glyf: sfnt_tabla(bytes, sfnt_off, b"glyf")?,
            cmap: sfnt_tabla(bytes, sfnt_off, b"cmap")?,
        })
    }

    pub(crate) fn units_per_em(&self) -> u16 {
        u16_be(self.head, 18).unwrap_or(1000).max(1)
    }

    fn loca_long(&self) -> bool {
        i16_be(self.head, 50).unwrap_or(0) != 0
    }

    fn num_glyphs(&self) -> u16 {
        u16_be(self.maxp, 4).unwrap_or(0)
    }

    pub(crate) fn metrikak(&self) -> (i16, i16, i16, u16) {
        let asc = i16_be(self.hhea, 4).unwrap_or(800);
        let desc = i16_be(self.hhea, 6).unwrap_or(-200);
        let gap = i16_be(self.hhea, 8).unwrap_or(0);
        let h_metrics = u16_be(self.hhea, 34).unwrap_or(1).max(1);
        (asc, desc, gap, h_metrics)
    }

    pub(crate) fn elorelepes(&self, gid: u16, h_metrics: u16) -> u16 {
        let idx = gid.min(h_metrics.saturating_sub(1)) as usize;
        u16_be(self.hmtx, idx * 4).unwrap_or(0)
    }

    pub(crate) fn glifa_id(&self, ch: char) -> u16 {
        let cp = ch as u32;
        let db = u16_be(self.cmap, 2).unwrap_or(0) as usize;
        let mut legjobb: Option<(u8, &[u8])> = None;
        for i in 0..db {
            let rec = 4 + i * 8;
            let (Some(plat), Some(enc), Some(off)) = (
                u16_be(self.cmap, rec),
                u16_be(self.cmap, rec + 2),
                u32_be(self.cmap, rec + 4),
            ) else {
                continue;
            };
            let Some(sub) = self.cmap.get(off as usize..) else {
                continue;
            };
            let fmt = u16_be(sub, 0).unwrap_or(0);
            if fmt != 4 && fmt != 12 {
                continue;
            }
            let p = match (plat, enc, fmt) {
                (3, 10, 12) => 5,
                (0, 4, 12) => 4,
                (3, 1, 4) => 3,
                (0, 3, 4) => 2,
                _ => 1,
            };
            if legjobb.is_none_or(|(lp, _)| p > lp) {
                legjobb = Some((p, sub));
            }
        }
        let Some((_, sub)) = legjobb else {
            return 0;
        };
        let fmt = u16_be(sub, 0).unwrap_or(0);
        if fmt == 12 {
            let db = u32_be(sub, 12).unwrap_or(0) as usize;
            for i in 0..db {
                let rec = 16 + i * 12;
                let (Some(kezdet), Some(veg), Some(elso_gid)) =
                    (u32_be(sub, rec), u32_be(sub, rec + 4), u32_be(sub, rec + 8))
                else {
                    break;
                };
                if cp >= kezdet && cp <= veg {
                    return elso_gid.wrapping_add(cp - kezdet) as u16;
                }
            }
            return 0;
        }
        if fmt == 4 && cp <= u32::from(u16::MAX) {
            let cp16 = cp as u16;
            let seg_db = (u16_be(sub, 6).unwrap_or(0) / 2) as usize;
            let end_base = 14;
            let start_base = end_base + seg_db * 2 + 2;
            let delta_base = start_base + seg_db * 2;
            let range_base = delta_base + seg_db * 2;
            for i in 0..seg_db {
                let end_c = u16_be(sub, end_base + i * 2).unwrap_or(0xffff);
                if cp16 > end_c {
                    continue;
                }
                let start_c = u16_be(sub, start_base + i * 2).unwrap_or(0xffff);
                if cp16 < start_c {
                    break;
                }
                let delta = i16_be(sub, delta_base + i * 2).unwrap_or(0) as u16;
                let range_pos = range_base + i * 2;
                let range_off = u16_be(sub, range_pos).unwrap_or(0);
                if range_off == 0 {
                    return cp16.wrapping_add(delta);
                }
                let pos = range_pos + range_off as usize + 2 * usize::from(cp16 - start_c);
                let gid = u16_be(sub, pos).unwrap_or(0);
                return if gid == 0 { 0 } else { gid.wrapping_add(delta) };
            }
        }
        0
    }

    fn glifa_szelet(&self, gid: u16) -> Option<&'a [u8]> {
        if gid >= self.num_glyphs() {
            return None;
        }
        let g = gid as usize;
        let (kezdet, veg) = if self.loca_long() {
            (
                u32_be(self.loca, g * 4)? as usize,
                u32_be(self.loca, (g + 1) * 4)? as usize,
            )
        } else {
            (
                u16_be(self.loca, g * 2)? as usize * 2,
                u16_be(self.loca, (g + 1) * 2)? as usize * 2,
            )
        };
        if kezdet >= veg {
            return Some(&[]);
        }
        self.glyf.get(kezdet..veg)
    }

    pub(crate) fn konturok(&self, gid: u16, melyseg: u8, skala: f64) -> Vec<Vec<(f64, f64)>> {
        if melyseg > 8 {
            return Vec::new();
        }
        let Some(adat) = self.glifa_szelet(gid) else {
            return Vec::new();
        };
        if adat.is_empty() {
            return Vec::new();
        }
        let Some(kontur_db) = i16_be(adat, 0) else {
            return Vec::new();
        };
        if kontur_db >= 0 {
            egyszeru_konturok(adat, kontur_db as usize, skala)
        } else {
            self.osszetett_konturok(adat, melyseg, skala)
        }
    }

    fn osszetett_konturok(&self, adat: &[u8], melyseg: u8, skala: f64) -> Vec<Vec<(f64, f64)>> {
        let mut pos = 10_usize;
        let mut ki = Vec::new();
        while let (Some(jelzok), Some(gyerek)) = (u16_be(adat, pos), u16_be(adat, pos + 2)) {
            pos += 4;
            let (dx, dy) = if jelzok & 0x0001 != 0 {
                let x = i16_be(adat, pos).unwrap_or(0) as f64;
                let y = i16_be(adat, pos + 2).unwrap_or(0) as f64;
                pos += 4;
                if jelzok & 0x0002 != 0 {
                    (x, y)
                } else {
                    (0.0, 0.0)
                }
            } else {
                let x = adat.get(pos).copied().unwrap_or(0) as i8 as f64;
                let y = adat.get(pos + 1).copied().unwrap_or(0) as i8 as f64;
                pos += 2;
                if jelzok & 0x0002 != 0 {
                    (x, y)
                } else {
                    (0.0, 0.0)
                }
            };
            let (mut a, mut b, mut c, mut d) = (1.0_f64, 0.0_f64, 0.0_f64, 1.0_f64);
            if jelzok & 0x0008 != 0 {
                let s = i16_be(adat, pos).unwrap_or(0x4000) as f64 / 16384.0;
                pos += 2;
                a = s;
                d = s;
            } else if jelzok & 0x0040 != 0 {
                a = i16_be(adat, pos).unwrap_or(0x4000) as f64 / 16384.0;
                d = i16_be(adat, pos + 2).unwrap_or(0x4000) as f64 / 16384.0;
                pos += 4;
            } else if jelzok & 0x0080 != 0 {
                a = i16_be(adat, pos).unwrap_or(0x4000) as f64 / 16384.0;
                b = i16_be(adat, pos + 2).unwrap_or(0) as f64 / 16384.0;
                c = i16_be(adat, pos + 4).unwrap_or(0) as f64 / 16384.0;
                d = i16_be(adat, pos + 6).unwrap_or(0x4000) as f64 / 16384.0;
                pos += 8;
            }
            for mut kontur in self.konturok(gyerek, melyseg + 1, skala) {
                for (x, y) in &mut kontur {
                    // TrueType: a 2x2 mátrix sorrendje xscale, scale01,
                    // scale10, yscale; itt a, b, c, d.
                    let nx = a * *x + c * *y + dx;
                    let ny = b * *x + d * *y + dy;
                    *x = nx;
                    *y = ny;
                }
                ki.push(kontur);
            }
            if jelzok & 0x0020 == 0 {
                break;
            }
        }
        ki
    }
}

fn egyszeru_konturok(adat: &[u8], kontur_db: usize, skala: f64) -> Vec<Vec<(f64, f64)>> {
    if kontur_db == 0 {
        return Vec::new();
    }
    let mut vegek = Vec::with_capacity(kontur_db);
    let mut pos = 10_usize;
    for _ in 0..kontur_db {
        let Some(veg) = u16_be(adat, pos) else {
            return Vec::new();
        };
        vegek.push(veg as usize);
        pos += 2;
    }
    let pont_db = vegek.last().copied().unwrap_or(0) + 1;
    let Some(utasitas_len) = u16_be(adat, pos) else {
        return Vec::new();
    };
    pos += 2 + utasitas_len as usize;

    let mut jelzok = Vec::with_capacity(pont_db);
    while jelzok.len() < pont_db {
        let Some(&j) = adat.get(pos) else {
            return Vec::new();
        };
        pos += 1;
        jelzok.push(j);
        if j & 0x08 != 0 {
            let Some(&ismetles) = adat.get(pos) else {
                return Vec::new();
            };
            pos += 1;
            for _ in 0..ismetles {
                if jelzok.len() < pont_db {
                    jelzok.push(j);
                }
            }
        }
    }

    let mut xs = Vec::with_capacity(pont_db);
    let mut x = 0_i32;
    for &j in &jelzok {
        if j & 0x02 != 0 {
            let Some(&dx) = adat.get(pos) else {
                return Vec::new();
            };
            pos += 1;
            x += if j & 0x10 != 0 {
                i32::from(dx)
            } else {
                -i32::from(dx)
            };
        } else if j & 0x10 == 0 {
            let Some(dx) = i16_be(adat, pos) else {
                return Vec::new();
            };
            pos += 2;
            x += i32::from(dx);
        }
        xs.push(f64::from(x));
    }

    let mut ys = Vec::with_capacity(pont_db);
    let mut y = 0_i32;
    for &j in &jelzok {
        if j & 0x04 != 0 {
            let Some(&dy) = adat.get(pos) else {
                return Vec::new();
            };
            pos += 1;
            y += if j & 0x20 != 0 {
                i32::from(dy)
            } else {
                -i32::from(dy)
            };
        } else if j & 0x20 == 0 {
            let Some(dy) = i16_be(adat, pos) else {
                return Vec::new();
            };
            pos += 2;
            y += i32::from(dy);
        }
        ys.push(f64::from(y));
    }

    let mut ki = Vec::with_capacity(kontur_db);
    let mut kezdo = 0_usize;
    for veg in vegek {
        if veg < kezdo || veg >= pont_db {
            break;
        }
        let mut nyers = Vec::with_capacity(veg - kezdo + 1);
        for idx in kezdo..=veg {
            nyers.push((xs[idx], ys[idx], jelzok[idx] & 0x01 != 0));
        }
        ki.push(kontur_gorbe_kibontas(&nyers, skala));
        kezdo = veg + 1;
    }
    ki
}

fn kontur_gorbe_kibontas(pontok: &[(f64, f64, bool)], skala: f64) -> Vec<(f64, f64)> {
    let n = pontok.len();
    if n < 2 {
        return Vec::new();
    }
    let mut sima = Vec::with_capacity(n * 2);
    for i in 0..n {
        let p0 = pontok[i];
        let p1 = pontok[(i + 1) % n];
        if i == 0 && !p0.2 {
            let elozo = pontok[n - 1];
            let kezdo = if elozo.2 {
                (elozo.0, elozo.1)
            } else {
                ((elozo.0 + p0.0) * 0.5, (elozo.1 + p0.1) * 0.5)
            };
            sima.push((kezdo.0, kezdo.1, true));
        }
        sima.push(p0);
        if !p0.2 && !p1.2 {
            sima.push(((p0.0 + p1.0) * 0.5, (p0.1 + p1.1) * 0.5, true));
        }
    }
    if sima.len() < 2 {
        return Vec::new();
    }
    let mut ki = Vec::new();
    let mut idx = 0_usize;
    let m = sima.len();
    while idx < m {
        let p0 = sima[idx];
        let p1 = sima[(idx + 1) % m];
        if p1.2 {
            ki.push((p1.0, p1.1));
            idx += 1;
        } else {
            let p2 = sima[(idx + 2) % m];
            let tav = ((p1.0 - p0.0).hypot(p1.1 - p0.1) + (p2.0 - p1.0).hypot(p2.1 - p1.1)) * skala;
            let lepesek = (tav / 1.5).ceil().clamp(2.0, 14.0) as usize;
            for l in 1..=lepesek {
                let t = l as f64 / lepesek as f64;
                let u = 1.0 - t;
                let x = u * u * p0.0 + 2.0 * u * t * p1.0 + t * t * p2.0;
                let y = u * u * p0.1 + 2.0 * u * t * p1.1 + t * t * p2.1;
                ki.push((x, y));
            }
            idx += 2;
        }
    }
    ki
}

#[cfg(test)]
#[path = "szoveg_betu_tesztek.rs"]
mod tesztek;
#[cfg(test)]
#[path = "szoveg_betu_751_tesztek.rs"]
mod tesztek_751;
