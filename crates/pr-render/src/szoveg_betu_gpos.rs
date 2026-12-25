//! Az OpenType `GPOS` tábla `kern` funkciójának (PairPos Format 1/2 és
//! Extension LookupType 9) memóriabeli olvasása (#751).

use super::{i16_be, sfnt_offsetek, sfnt_tabla, u16_be, u32_be};
use ab_glyph::{Font, GlyphId, PxScaleFont, ScaleFont};

/// Egy betűfájl `GPOS` táblájából kinyert vízszintes betűköz-táblák.
pub(crate) struct GposKern<'a> {
    gpos: &'a [u8],
    lookup_list_off: usize,
    lookup_indices: Vec<u16>,
}

impl<'a> GposKern<'a> {
    pub(crate) fn betolt(bytes: &'a [u8], subfont: u32) -> Option<Self> {
        let (_, sfnt_off) = sfnt_offsetek(bytes)
            .into_iter()
            .find(|(idx, _)| *idx == subfont)?;
        let gpos = sfnt_tabla(bytes, sfnt_off, b"GPOS")?;
        let script_list_off = u16_be(gpos, 4)? as usize;
        let feature_list_off = u16_be(gpos, 6)? as usize;
        let lookup_list_off = u16_be(gpos, 8)? as usize;
        let lookup_indices = kern_lookup_indexek(gpos, script_list_off, feature_list_off);
        if lookup_indices.is_empty() {
            return None;
        }
        Some(Self {
            gpos,
            lookup_list_off,
            lookup_indices,
        })
    }

    /// A `(g1, g2)` glifapár vízszintes előrelépés-módosítása betűegységben.
    pub(crate) fn igazitas(&self, g1: u16, g2: u16) -> i32 {
        let mut osszes = 0_i32;
        for &lookup_idx in &self.lookup_indices {
            osszes += self.lookup_ertek(lookup_idx, g1, g2);
        }
        osszes
    }

    fn lookup_ertek(&self, lookup_idx: u16, g1: u16, g2: u16) -> i32 {
        let count = u16_be(self.gpos, self.lookup_list_off).unwrap_or(0);
        if lookup_idx >= count {
            return 0;
        }
        let Some(rel_off) = u16_be(
            self.gpos,
            self.lookup_list_off + 2 + usize::from(lookup_idx) * 2,
        ) else {
            return 0;
        };
        let lookup_off = self.lookup_list_off + usize::from(rel_off);
        let Some(lookup_type) = u16_be(self.gpos, lookup_off) else {
            return 0;
        };
        let Some(sub_count) = u16_be(self.gpos, lookup_off + 4) else {
            return 0;
        };
        for i in 0..usize::from(sub_count) {
            let Some(sub_rel) = u16_be(self.gpos, lookup_off + 6 + i * 2) else {
                continue;
            };
            let mut sub_off = lookup_off + usize::from(sub_rel);
            let mut sub_type = lookup_type;
            if sub_type == 9 {
                let Some(ext_fmt) = u16_be(self.gpos, sub_off) else {
                    continue;
                };
                if ext_fmt != 1 {
                    continue;
                }
                let Some(ext_type) = u16_be(self.gpos, sub_off + 2) else {
                    continue;
                };
                let Some(ext_off) = u32_be(self.gpos, sub_off + 4) else {
                    continue;
                };
                sub_type = ext_type;
                let Some(cel) = sub_off.checked_add(ext_off as usize) else {
                    continue;
                };
                sub_off = cel;
            }
            if sub_type == 2 {
                if let Some(ertek) = pair_pos_ertek(self.gpos, sub_off, g1, g2) {
                    return ertek;
                }
            }
        }
        0
    }
}

/// Két szomszédos jel betűköze képpontban: a `GPOS` tábláé, ennek híján a régi `kern` tábláé. A
/// szerkesztő és a mentett felirat rajza is ezt használja, hogy a szélességük egyezzen (#751).
pub(crate) fn betukoz_px<F: Font>(
    font: &PxScaleFont<F>,
    gpos: Option<&GposKern<'_>>,
    px: f32,
    elozo: GlyphId,
    aktualis: GlyphId,
) -> f32 {
    if let Some(gpos) = gpos {
        let egyseg = font.font().units_per_em().unwrap_or(1000.0).max(1.0);
        return gpos.igazitas(elozo.0, aktualis.0) as f32 * px / egyseg;
    }
    font.kern(elozo, aktualis)
}

fn kern_lookup_indexek(gpos: &[u8], script_list_off: usize, feature_list_off: usize) -> Vec<u16> {
    let mut kern_feature_indices = Vec::new();
    let script_count = u16_be(gpos, script_list_off).unwrap_or(0) as usize;
    let mut latn_vagy_dflt_feature = Vec::new();
    for i in 0..script_count {
        let rec = script_list_off + 2 + i * 6;
        let Some(tag) = gpos.get(rec..rec + 4) else {
            break;
        };
        if tag != b"DFLT" && tag != b"latn" {
            continue;
        }
        let Some(s_rel) = u16_be(gpos, rec + 4) else {
            continue;
        };
        let s_off = script_list_off + usize::from(s_rel);
        let default_rel = u16_be(gpos, s_off).unwrap_or(0);
        if default_rel != 0 {
            lang_sys_features(
                gpos,
                s_off + usize::from(default_rel),
                &mut latn_vagy_dflt_feature,
            );
        } else {
            let lang_count = u16_be(gpos, s_off + 2).unwrap_or(0) as usize;
            for j in 0..lang_count {
                if let Some(l_rel) = u16_be(gpos, s_off + 4 + j * 6 + 4) {
                    lang_sys_features(
                        gpos,
                        s_off + usize::from(l_rel),
                        &mut latn_vagy_dflt_feature,
                    );
                }
            }
        }
    }

    let feature_count = u16_be(gpos, feature_list_off).unwrap_or(0) as usize;
    for f_idx in latn_vagy_dflt_feature {
        if usize::from(f_idx) < feature_count {
            let rec = feature_list_off + 2 + usize::from(f_idx) * 6;
            if gpos.get(rec..rec + 4) == Some(b"kern") {
                kern_feature_indices.push(f_idx);
            }
        }
    }
    if kern_feature_indices.is_empty() {
        for f_idx in 0..feature_count {
            let rec = feature_list_off + 2 + f_idx * 6;
            if gpos.get(rec..rec + 4) == Some(b"kern") {
                kern_feature_indices.push(f_idx as u16);
            }
        }
    }

    let mut lookups = Vec::new();
    for f_idx in kern_feature_indices {
        let rec = feature_list_off + 2 + usize::from(f_idx) * 6;
        let Some(f_rel) = u16_be(gpos, rec + 4) else {
            continue;
        };
        let f_off = feature_list_off + usize::from(f_rel);
        let l_count = u16_be(gpos, f_off + 2).unwrap_or(0) as usize;
        for k in 0..l_count {
            if let Some(l_idx) = u16_be(gpos, f_off + 4 + k * 2) {
                lookups.push(l_idx);
            }
        }
    }
    lookups.sort_unstable();
    lookups.dedup();
    lookups
}

fn lang_sys_features(gpos: &[u8], off: usize, ki: &mut Vec<u16>) {
    let req = u16_be(gpos, off + 2).unwrap_or(0xffff);
    if req != 0xffff {
        ki.push(req);
    }
    let count = u16_be(gpos, off + 4).unwrap_or(0) as usize;
    for i in 0..count {
        if let Some(idx) = u16_be(gpos, off + 6 + i * 2) {
            ki.push(idx);
        }
    }
}

fn value_record_meret(fmt: u16) -> usize {
    ((fmt & 0x00ff).count_ones() as usize) * 2
}

fn value_record_x_advance(gpos: &[u8], off: usize, fmt: u16) -> i32 {
    if fmt & 0x0004 == 0 {
        return 0;
    }
    let szo_index = (fmt & 0x0003).count_ones() as usize;
    i32::from(i16_be(gpos, off + szo_index * 2).unwrap_or(0))
}

fn coverage_index(gpos: &[u8], cov_off: usize, gid: u16) -> Option<usize> {
    let fmt = u16_be(gpos, cov_off)?;
    let db = u16_be(gpos, cov_off + 2)? as usize;
    match fmt {
        1 => {
            let mut bal = 0_usize;
            let mut jobb = db;
            while bal < jobb {
                let kozep = bal + (jobb - bal) / 2;
                let g = u16_be(gpos, cov_off + 4 + kozep * 2)?;
                match g.cmp(&gid) {
                    std::cmp::Ordering::Less => bal = kozep + 1,
                    std::cmp::Ordering::Greater => jobb = kozep,
                    std::cmp::Ordering::Equal => return Some(kozep),
                }
            }
            None
        }
        2 => {
            let mut bal = 0_usize;
            let mut jobb = db;
            while bal < jobb {
                let kozep = bal + (jobb - bal) / 2;
                let rec = cov_off + 4 + kozep * 6;
                let start = u16_be(gpos, rec)?;
                let end = u16_be(gpos, rec + 2)?;
                if gid < start {
                    jobb = kozep;
                } else if gid > end {
                    bal = kozep + 1;
                } else {
                    let start_idx = u16_be(gpos, rec + 4)? as usize;
                    return Some(start_idx + usize::from(gid - start));
                }
            }
            None
        }
        _ => None,
    }
}

fn class_def(gpos: &[u8], cd_off: usize, gid: u16) -> u16 {
    let Some(fmt) = u16_be(gpos, cd_off) else {
        return 0;
    };
    match fmt {
        1 => {
            let Some(start) = u16_be(gpos, cd_off + 2) else {
                return 0;
            };
            let Some(count) = u16_be(gpos, cd_off + 4) else {
                return 0;
            };
            if gid >= start && gid - start < count {
                u16_be(gpos, cd_off + 6 + usize::from(gid - start) * 2).unwrap_or(0)
            } else {
                0
            }
        }
        2 => {
            let count = u16_be(gpos, cd_off + 2).unwrap_or(0) as usize;
            let mut bal = 0_usize;
            let mut jobb = count;
            while bal < jobb {
                let kozep = bal + (jobb - bal) / 2;
                let rec = cd_off + 4 + kozep * 6;
                let (Some(start), Some(end), Some(cls)) = (
                    u16_be(gpos, rec),
                    u16_be(gpos, rec + 2),
                    u16_be(gpos, rec + 4),
                ) else {
                    return 0;
                };
                if gid < start {
                    jobb = kozep;
                } else if gid > end {
                    bal = kozep + 1;
                } else {
                    return cls;
                }
            }
            0
        }
        _ => 0,
    }
}

fn pair_pos_ertek(gpos: &[u8], sub_off: usize, g1: u16, g2: u16) -> Option<i32> {
    let fmt = u16_be(gpos, sub_off)?;
    let cov_rel = u16_be(gpos, sub_off + 2)? as usize;
    let vf1 = u16_be(gpos, sub_off + 4)?;
    let vf2 = u16_be(gpos, sub_off + 6)?;
    let v1_sz = value_record_meret(vf1);
    let v2_sz = value_record_meret(vf2);
    let cov_idx = coverage_index(gpos, sub_off + cov_rel, g1)?;
    match fmt {
        1 => {
            let pair_set_count = u16_be(gpos, sub_off + 8)? as usize;
            if cov_idx >= pair_set_count {
                return None;
            }
            let ps_rel = u16_be(gpos, sub_off + 10 + cov_idx * 2)? as usize;
            let ps_off = sub_off + ps_rel;
            let pv_count = u16_be(gpos, ps_off)? as usize;
            let rec_sz = 2 + v1_sz + v2_sz;
            let mut bal = 0_usize;
            let mut jobb = pv_count;
            while bal < jobb {
                let kozep = bal + (jobb - bal) / 2;
                let rec = ps_off + 2 + kozep * rec_sz;
                let second = u16_be(gpos, rec)?;
                match second.cmp(&g2) {
                    std::cmp::Ordering::Less => bal = kozep + 1,
                    std::cmp::Ordering::Greater => jobb = kozep,
                    std::cmp::Ordering::Equal => {
                        let a1 = value_record_x_advance(gpos, rec + 2, vf1);
                        let a2 = value_record_x_advance(gpos, rec + 2 + v1_sz, vf2);
                        return Some(a1 + a2);
                    }
                }
            }
            None
        }
        2 => {
            let cd1_rel = u16_be(gpos, sub_off + 8)? as usize;
            let cd2_rel = u16_be(gpos, sub_off + 10)? as usize;
            let c1_count = u16_be(gpos, sub_off + 12)? as usize;
            let c2_count = u16_be(gpos, sub_off + 14)? as usize;
            let c1 = class_def(gpos, sub_off + cd1_rel, g1) as usize;
            let c2 = class_def(gpos, sub_off + cd2_rel, g2) as usize;
            if c1 >= c1_count || c2 >= c2_count {
                return None;
            }
            let rec_sz = v1_sz + v2_sz;
            let rec = sub_off + 16 + (c1 * c2_count + c2) * rec_sz;
            if rec + rec_sz > gpos.len() {
                return None;
            }
            let a1 = value_record_x_advance(gpos, rec, vf1);
            let a2 = value_record_x_advance(gpos, rec + v1_sz, vf2);
            Some(a1 + a2)
        }
        _ => None,
    }
}
