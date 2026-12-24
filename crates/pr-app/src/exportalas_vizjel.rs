//! Vízjel rajzolása az exportált képre a PicasaPy `export/export_jpeg.py` szerint (#785).
//!
//! A szabályok az eredeti Picasa `0x0045c4b0` függvényéből és a PicaPy
//! `_apply_watermark` ágából származnak:
//! - 32 képpontnál alacsonyabb magasságú képre nem kerül vízjel;
//! - betűméret = `max(12, max(szélesség, magasság) / 50)` képpont;
//! - margó = betűméret a jobb és alsó szélen (`anchor = "rd"`);
//! - szín: átlátszatlan fehér `(255, 255, 255)` él-simítással;
//! - betűkészlet: az Arial félkövér (600-as) megfelelője a rendszerből
//!   (`arialbd.ttf`, `LiberationSans-Bold.ttf`, `DejaVuSans-Bold.ttf`),
//!   majd normál visszalépés, végső tartalékként a beágyazott Liberation Sans.

use image::RgbImage;
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::OnceLock;

const VIZJEL_MIN_MAGASSAG: u32 = 32;
const VIZJEL_MIN_BETUMERET: u32 = 12;
const VIZJEL_MERET_OSZTO: u32 = 50;
const BEAGYAZOTT_TARTALEK_BETU: &[u8] = include_bytes!("../ui/fonts/LiberationSans-Regular.ttf");

const FELKOVER_JELOLTEK: &[&str] = &[
    "arialbd.ttf",
    "liberationsans-bold.ttf",
    "dejavusans-bold.ttf",
];
const NORMAL_JELOLTEK: &[&str] = &["arial.ttf", "liberationsans-regular.ttf", "dejavusans.ttf"];

static BETU_ADAT: OnceLock<Vec<u8>> = OnceLock::new();

/// A vízjel betűmérete képpontban (`max(12, max(szélesség, magasság) / 50)`).
pub(crate) fn betumeret_px(szelesseg: u32, magassag: u32) -> u32 {
    (szelesseg.max(magassag) / VIZJEL_MERET_OSZTO).max(VIZJEL_MIN_BETUMERET)
}

/// A vízjel ráégetése a kép jobb alsó sarkába. Üres vagy `None` szövegnél, illetve
/// 32 képpontnál alacsonyabb képen változatlanul hagyja a képet.
pub(crate) fn alkalmaz(kep: &mut RgbImage, szoveg: Option<&str>) {
    let Some(szoveg) = szoveg.filter(|s| !s.is_empty()) else {
        return;
    };
    let (szelesseg, magassag) = kep.dimensions();
    if magassag < VIZJEL_MIN_MAGASSAG || szelesseg == 0 {
        return;
    }
    let bajtok = BETU_ADAT.get_or_init(betolt_betukeszlet);
    let Some(betu) = TrueTypeBetu::beolvas(bajtok) else {
        return;
    };
    let meret = betumeret_px(szelesseg, magassag);
    betu.rajzol_jobb_also(kep, szoveg, meret);
}

fn betolt_betukeszlet() -> Vec<u8> {
    let konyvtarak = betukonyvtarak();
    if let Some(ut) = keres_jeloltet(&konyvtarak, FELKOVER_JELOLTEK)
        .or_else(|| keres_jeloltet(&konyvtarak, NORMAL_JELOLTEK))
    {
        if let Ok(bajtok) = std::fs::read(ut) {
            if TrueTypeBetu::beolvas(&bajtok).is_some() {
                return bajtok;
            }
        }
    }
    BEAGYAZOTT_TARTALEK_BETU.to_vec()
}

fn betukonyvtarak() -> Vec<PathBuf> {
    let mut utak = vec![
        PathBuf::from("C:/Windows/Fonts"),
        PathBuf::from("/usr/share/fonts"),
        PathBuf::from("/usr/local/share/fonts"),
        PathBuf::from("/Library/Fonts"),
        PathBuf::from("/System/Library/Fonts"),
    ];
    if let Some(home) = std::env::var_os("HOME") {
        let h = PathBuf::from(home);
        utak.push(h.join(".fonts"));
        utak.push(h.join(".local/share/fonts"));
    }
    if let Some(windir) = std::env::var_os("WINDIR") {
        utak.push(PathBuf::from(windir).join("Fonts"));
    }
    utak
}

fn keres_jeloltet(gyokerek: &[PathBuf], jeloltek: &[&str]) -> Option<PathBuf> {
    let mut legjobb: Option<(usize, PathBuf)> = None;
    for gyoker in gyokerek {
        if !gyoker.is_dir() {
            continue;
        }
        bejar_mappat(gyoker, jeloltek, &mut legjobb, 0);
        if legjobb.as_ref().is_some_and(|(rang, _)| *rang == 0) {
            return legjobb.map(|(_, ut)| ut);
        }
    }
    legjobb.map(|(_, ut)| ut)
}

fn bejar_mappat(
    mappa: &Path,
    jeloltek: &[&str],
    legjobb: &mut Option<(usize, PathBuf)>,
    melyseg: usize,
) {
    if melyseg > 8 {
        return;
    }
    let Ok(bejegyzesek) = std::fs::read_dir(mappa) else {
        return;
    };
    for elem in bejegyzesek.flatten() {
        let ut = elem.path();
        if ut.is_dir() {
            bejar_mappat(&ut, jeloltek, legjobb, melyseg + 1);
            if legjobb.as_ref().is_some_and(|(rang, _)| *rang == 0) {
                return;
            }
            continue;
        }
        let Some(nev) = ut.file_name().and_then(|n| n.to_str()) else {
            continue;
        };
        let kisbetus = nev.to_ascii_lowercase();
        if let Some(rang) = jeloltek.iter().position(|j| *j == kisbetus) {
            if legjobb.as_ref().is_none_or(|(eddigi, _)| rang < *eddigi) {
                *legjobb = Some((rang, ut));
                if rang == 0 {
                    return;
                }
            }
        }
    }
}

fn u16_be(b: &[u8], hely: usize) -> Option<u16> {
    let s: [u8; 2] = b.get(hely..hely + 2)?.try_into().ok()?;
    Some(u16::from_be_bytes(s))
}

fn i16_be(b: &[u8], hely: usize) -> Option<i16> {
    let s: [u8; 2] = b.get(hely..hely + 2)?.try_into().ok()?;
    Some(i16::from_be_bytes(s))
}

fn u32_be(b: &[u8], hely: usize) -> Option<u32> {
    let s: [u8; 4] = b.get(hely..hely + 4)?.try_into().ok()?;
    Some(u32::from_be_bytes(s))
}

struct TrueTypeBetu<'a> {
    units_per_em: u16,
    loca_hosszu: bool,
    num_glyphs: u16,
    hhea_descent: i16,
    cap_height: Option<i16>,
    num_h_metrics: u16,
    hmtx: &'a [u8],
    cmap_al: &'a [u8],
    cmap_format: u16,
    loca: &'a [u8],
    glyf: &'a [u8],
    kern_parok: Option<&'a [u8]>,
    kern_db: usize,
}

#[derive(Clone, Copy)]
struct Pont {
    x: f64,
    y: f64,
    gorbe_rajta: bool,
}

#[derive(Clone, Copy)]
struct Szakasz {
    x0: f64,
    y0: f64,
    x1: f64,
    y1: f64,
}

impl<'a> TrueTypeBetu<'a> {
    fn beolvas(bajtok: &'a [u8]) -> Option<Self> {
        let tabla_db = usize::from(u16_be(bajtok, 4)?);
        let mut tablak: HashMap<[u8; 4], &'a [u8]> = HashMap::new();
        for i in 0..tabla_db {
            let off = 12 + i * 16;
            let tag: [u8; 4] = bajtok.get(off..off + 4)?.try_into().ok()?;
            let kezdet = usize::try_from(u32_be(bajtok, off + 8)?).ok()?;
            let hossz = usize::try_from(u32_be(bajtok, off + 12)?).ok()?;
            let szelet = bajtok.get(kezdet..kezdet.checked_add(hossz)?)?;
            tablak.insert(tag, szelet);
        }
        let head = tablak.get(b"head")?;
        let maxp = tablak.get(b"maxp")?;
        let hhea = tablak.get(b"hhea")?;
        let hmtx = tablak.get(b"hmtx")?;
        let cmap = tablak.get(b"cmap")?;
        let loca = tablak.get(b"loca")?;
        let glyf = tablak.get(b"glyf")?;
        let units_per_em = u16_be(head, 18)?;
        if units_per_em == 0 {
            return None;
        }
        let loca_hosszu = i16_be(head, 50)? != 0;
        let num_glyphs = u16_be(maxp, 4)?;
        let hhea_descent = i16_be(hhea, 6)?;
        let num_h_metrics = u16_be(hhea, 34)?;
        if num_h_metrics == 0 {
            return None;
        }
        let (cmap_al, cmap_format) = valassz_cmap(cmap)?;
        let (kern_parok, kern_db) = tablak
            .get(b"kern")
            .and_then(|k| keres_kern0(k))
            .map_or((None, 0), |(p, db)| (Some(p), db));
        let cap_height = tablak
            .get(b"OS/2")
            .and_then(|os2| i16_be(os2, 88))
            .filter(|&c| c > 0);
        Some(Self {
            units_per_em,
            loca_hosszu,
            num_glyphs,
            hhea_descent,
            cap_height,
            num_h_metrics,
            hmtx,
            cmap_al,
            cmap_format,
            loca,
            glyf,
            kern_parok,
            kern_db,
        })
    }

    fn glif_azonosito(&self, ch: char) -> u16 {
        let kod = u32::from(ch);
        match self.cmap_format {
            12 => cmap_format12(self.cmap_al, kod).unwrap_or(0),
            4 => u16::try_from(kod)
                .ok()
                .and_then(|k| cmap_format4(self.cmap_al, k))
                .unwrap_or(0),
            _ => 0,
        }
    }

    fn advance(&self, glif: u16) -> u16 {
        let idx = usize::from(glif.min(self.num_h_metrics - 1));
        u16_be(self.hmtx, idx * 4).unwrap_or(0)
    }

    fn kern(&self, bal: u16, jobb: u16) -> i16 {
        let Some(parok) = self.kern_parok else {
            return 0;
        };
        let cel = (u32::from(bal) << 16) | u32::from(jobb);
        let mut lo = 0;
        let mut hi = self.kern_db;
        while lo < hi {
            let mid = lo + (hi - lo) / 2;
            let Some(kulcs) = u32_be(parok, mid * 6) else {
                return 0;
            };
            match kulcs.cmp(&cel) {
                std::cmp::Ordering::Less => lo = mid + 1,
                std::cmp::Ordering::Greater => hi = mid,
                std::cmp::Ordering::Equal => return i16_be(parok, mid * 6 + 4).unwrap_or(0),
            }
        }
        0
    }

    fn glif_konturok(&self, glif: u16, melyseg: usize, ki: &mut Vec<Vec<Pont>>) {
        if melyseg > 8 || glif >= self.num_glyphs {
            return;
        }
        let Some((kezdet, veg)) = self.loca_tartomany(glif) else {
            return;
        };
        if kezdet >= veg {
            return;
        }
        let Some(g) = self.glyf.get(kezdet..veg) else {
            return;
        };
        let Some(kontur_db) = i16_be(g, 0) else {
            return;
        };
        if kontur_db >= 0 {
            egyszeru_konturok(g, kontur_db as usize, ki);
        } else {
            self.osszetett_konturok(g, melyseg, ki);
        }
    }

    fn loca_tartomany(&self, glif: u16) -> Option<(usize, usize)> {
        let idx = usize::from(glif);
        if self.loca_hosszu {
            let a = usize::try_from(u32_be(self.loca, idx * 4)?).ok()?;
            let b = usize::try_from(u32_be(self.loca, (idx + 1) * 4)?).ok()?;
            Some((a, b))
        } else {
            let a = usize::from(u16_be(self.loca, idx * 2)?) * 2;
            let b = usize::from(u16_be(self.loca, (idx + 1) * 2)?) * 2;
            Some((a, b))
        }
    }

    fn osszetett_konturok(&self, g: &[u8], melyseg: usize, ki: &mut Vec<Vec<Pont>>) {
        let mut hely = 10;
        while let Some(flags) = u16_be(g, hely) {
            let Some(al_glif) = u16_be(g, hely + 2) else {
                break;
            };
            hely += 4;
            let (dx, dy) = if flags & 0x0001 != 0 {
                let Some(a) = i16_be(g, hely) else { break };
                let Some(b) = i16_be(g, hely + 2) else { break };
                hely += 4;
                if flags & 0x0002 != 0 {
                    (f64::from(a), f64::from(b))
                } else {
                    (0.0, 0.0)
                }
            } else {
                let Some(a) = g.get(hely).map(|v| f64::from(*v as i8)) else {
                    break;
                };
                let Some(b) = g.get(hely + 1).map(|v| f64::from(*v as i8)) else {
                    break;
                };
                hely += 2;
                if flags & 0x0002 != 0 {
                    (a, b)
                } else {
                    (0.0, 0.0)
                }
            };
            let (mut xx, mut xy, mut yx, mut yy) = (1.0, 0.0, 0.0, 1.0);
            if flags & 0x0008 != 0 {
                let Some(s) = i16_be(g, hely) else { break };
                hely += 2;
                let sf = f64::from(s) / 16384.0;
                xx = sf;
                yy = sf;
            } else if flags & 0x0040 != 0 {
                let Some(sx) = i16_be(g, hely) else { break };
                let Some(sy) = i16_be(g, hely + 2) else { break };
                hely += 4;
                xx = f64::from(sx) / 16384.0;
                yy = f64::from(sy) / 16384.0;
            } else if flags & 0x0080 != 0 {
                let Some(a) = i16_be(g, hely) else { break };
                let Some(b) = i16_be(g, hely + 2) else { break };
                let Some(c) = i16_be(g, hely + 4) else { break };
                let Some(d) = i16_be(g, hely + 6) else { break };
                hely += 8;
                xx = f64::from(a) / 16384.0;
                xy = f64::from(b) / 16384.0;
                yx = f64::from(c) / 16384.0;
                yy = f64::from(d) / 16384.0;
            }
            let mut al_konturok = Vec::new();
            self.glif_konturok(al_glif, melyseg + 1, &mut al_konturok);
            for mut kontur in al_konturok {
                for p in &mut kontur {
                    let nx = p.x * xx + p.y * yx + dx;
                    let ny = p.x * xy + p.y * yy + dy;
                    p.x = nx;
                    p.y = ny;
                }
                ki.push(kontur);
            }
            if flags & 0x0020 == 0 {
                break;
            }
        }
    }

    fn rajzol_jobb_also(&self, kep: &mut RgbImage, szoveg: &str, meret_px: u32) {
        let (kep_szel, kep_mag) = kep.dimensions();
        let sk_x = f64::from(meret_px) / f64::from(self.units_per_em);
        let sk_y = self.cap_height.map_or(sk_x, |cap| {
            let nyers = f64::from(cap) * sk_x;
            let cel = if meret_px <= 24 {
                nyers.ceil()
            } else {
                nyers.round()
            };
            cel / f64::from(cap)
        });
        let descent = ((-f64::from(self.hhea_descent)) * sk_x).ceil() as i32;
        let horgony_x = f64::from(kep_szel) - f64::from(meret_px);
        let horgony_y = f64::from(kep_mag) - f64::from(meret_px);
        let alapvonal_y = horgony_y - f64::from(descent);

        let mut glifek = Vec::new();
        let mut ossz_advance = 0.0_f64;
        let mut elozo: Option<u16> = None;
        for ch in szoveg.chars() {
            let g = self.glif_azonosito(ch);
            if let Some(el) = elozo {
                ossz_advance += f64::from(self.kern(el, g)) * sk_x;
            }
            glifek.push((g, ossz_advance));
            ossz_advance += f64::from(self.advance(g)) * sk_x;
            elozo = Some(g);
        }
        let kezdo_x = horgony_x - ossz_advance.round();

        let mut szakaszok = Vec::new();
        let mut konturok = Vec::new();
        for (g, rel_x) in glifek {
            konturok.clear();
            self.glif_konturok(g, 0, &mut konturok);
            let gx = (kezdo_x + rel_x).round();
            for kontur in &konturok {
                konturbol_szakaszok(kontur, gx, alapvonal_y, sk_x, sk_y, &mut szakaszok);
            }
        }
        if szakaszok.is_empty() {
            return;
        }
        raszterizal_feher(kep, &szakaszok);
    }
}

fn valassz_cmap(cmap: &[u8]) -> Option<(&[u8], u16)> {
    let db = usize::from(u16_be(cmap, 2)?);
    let mut legjobb: Option<(u8, &[u8], u16)> = None;
    for i in 0..db {
        let off = 4 + i * 8;
        let plat = u16_be(cmap, off)?;
        let enc = u16_be(cmap, off + 2)?;
        let al_off = usize::try_from(u32_be(cmap, off + 4)?).ok()?;
        let al = cmap.get(al_off..)?;
        let fmt = u16_be(al, 0)?;
        let rang = match (plat, enc, fmt) {
            (3, 10, 12) => 4,
            (0, 4, 12) => 3,
            (3, 1, 4) => 2,
            (0, _, 4) => 1,
            _ => continue,
        };
        if legjobb.is_none_or(|(r, _, _)| rang > r) {
            legjobb = Some((rang, al, fmt));
        }
    }
    legjobb.map(|(_, al, fmt)| (al, fmt))
}

fn cmap_format12(al: &[u8], kod: u32) -> Option<u16> {
    let db = usize::try_from(u32_be(al, 12)?).ok()?;
    let mut lo = 0;
    let mut hi = db;
    while lo < hi {
        let mid = lo + (hi - lo) / 2;
        let off = 16 + mid * 12;
        let start = u32_be(al, off)?;
        let end = u32_be(al, off + 4)?;
        if kod < start {
            hi = mid;
        } else if kod > end {
            lo = mid + 1;
        } else {
            let start_g = u32_be(al, off + 8)?;
            return u16::try_from(start_g + (kod - start)).ok();
        }
    }
    None
}

fn cmap_format4(al: &[u8], kod: u16) -> Option<u16> {
    let seg_db = usize::from(u16_be(al, 6)?) / 2;
    let end_off = 14;
    let start_off = end_off + seg_db * 2 + 2;
    let delta_off = start_off + seg_db * 2;
    let range_off = delta_off + seg_db * 2;
    for i in 0..seg_db {
        let end = u16_be(al, end_off + i * 2)?;
        if kod > end {
            continue;
        }
        let start = u16_be(al, start_off + i * 2)?;
        if kod < start {
            return None;
        }
        let delta = i16_be(al, delta_off + i * 2)?;
        let ro = u16_be(al, range_off + i * 2)?;
        let g = if ro == 0 {
            (i32::from(kod) + i32::from(delta)) as u16
        } else {
            let mut_hely = range_off + i * 2 + usize::from(ro) + usize::from(kod - start) * 2;
            let raw = u16_be(al, mut_hely)?;
            if raw == 0 {
                0
            } else {
                (i32::from(raw) + i32::from(delta)) as u16
            }
        };
        return Some(g);
    }
    None
}

fn keres_kern0(kern: &[u8]) -> Option<(&[u8], usize)> {
    if u16_be(kern, 0)? != 0 {
        return None;
    }
    let db = usize::from(u16_be(kern, 2)?);
    let mut off = 4;
    for _ in 0..db {
        let hossz = usize::from(u16_be(kern, off + 2)?);
        let cov = u16_be(kern, off + 4)?;
        let formatum = cov >> 8;
        let vizszintes = cov & 1 != 0;
        if formatum == 0 && vizszintes {
            let n_par = usize::from(u16_be(kern, off + 6)?);
            let parok = kern.get(off + 14..off + 14 + n_par * 6)?;
            return Some((parok, n_par));
        }
        off += hossz;
    }
    None
}

fn egyszeru_konturok(g: &[u8], kontur_db: usize, ki: &mut Vec<Vec<Pont>>) {
    if kontur_db == 0 {
        return;
    }
    let mut vegek = Vec::with_capacity(kontur_db);
    for i in 0..kontur_db {
        let Some(v) = u16_be(g, 10 + i * 2) else {
            return;
        };
        vegek.push(usize::from(v));
    }
    let Some(&utolso) = vegek.last() else {
        return;
    };
    let pont_db = utolso + 1;
    let inst_off = 10 + kontur_db * 2;
    let Some(inst_hossz) = u16_be(g, inst_off) else {
        return;
    };
    let mut hely = inst_off + 2 + usize::from(inst_hossz);
    let mut flagek = Vec::with_capacity(pont_db);
    while flagek.len() < pont_db {
        let Some(&f) = g.get(hely) else { return };
        hely += 1;
        flagek.push(f);
        if f & 0x08 != 0 {
            let Some(&ism) = g.get(hely) else { return };
            hely += 1;
            for _ in 0..ism {
                if flagek.len() < pont_db {
                    flagek.push(f);
                }
            }
        }
    }
    let Some(xs) = koordinatak(&flagek, g, &mut hely, 0x02, 0x10) else {
        return;
    };
    let Some(ys) = koordinatak(&flagek, g, &mut hely, 0x04, 0x20) else {
        return;
    };
    let mut elozo = 0;
    for veg in vegek {
        if veg < elozo || veg >= pont_db {
            return;
        }
        let mut kontur = Vec::with_capacity(veg - elozo + 1);
        for i in elozo..=veg {
            kontur.push(Pont {
                x: f64::from(xs[i]),
                y: f64::from(ys[i]),
                gorbe_rajta: flagek[i] & 0x01 != 0,
            });
        }
        ki.push(kontur);
        elozo = veg + 1;
    }
}

fn koordinatak(
    flagek: &[u8],
    g: &[u8],
    hely: &mut usize,
    rovid: u8,
    azonos: u8,
) -> Option<Vec<i32>> {
    let mut ki = Vec::with_capacity(flagek.len());
    let mut akkum: i32 = 0;
    for &f in flagek {
        let delta = if f & rovid != 0 {
            let v = *g.get(*hely)?;
            *hely += 1;
            if f & azonos != 0 {
                i32::from(v)
            } else {
                -i32::from(v)
            }
        } else if f & azonos != 0 {
            0
        } else {
            let v = i16_be(g, *hely)?;
            *hely += 2;
            i32::from(v)
        };
        akkum += delta;
        ki.push(akkum);
    }
    Some(ki)
}

fn konturbol_szakaszok(
    kontur: &[Pont],
    ox: f64,
    oy: f64,
    sk_x: f64,
    sk_y: f64,
    ki: &mut Vec<Szakasz>,
) {
    let n = kontur.len();
    if n < 2 {
        return;
    }
    let konv = |p: Pont| (ox + p.x * sk_x, oy - p.y * sk_y, p.gorbe_rajta);
    let elso = konv(kontur[0]);
    let utolso = konv(kontur[n - 1]);
    let (mut cur_x, mut cur_y, kezd_idx) = if elso.2 {
        (elso.0, elso.1, 1)
    } else if utolso.2 {
        (utolso.0, utolso.1, 0)
    } else {
        ((elso.0 + utolso.0) * 0.5, (elso.1 + utolso.1) * 0.5, 0)
    };
    let (start_x, start_y) = (cur_x, cur_y);
    let mut i = kezd_idx;
    let mut lepesek = 0;
    while lepesek < n {
        let p = konv(kontur[i % n]);
        if p.2 {
            ki.push(Szakasz {
                x0: cur_x,
                y0: cur_y,
                x1: p.0,
                y1: p.1,
            });
            cur_x = p.0;
            cur_y = p.1;
            i += 1;
            lepesek += 1;
        } else {
            let kov = konv(kontur[(i + 1) % n]);
            let (end_x, end_y, ugras) = if kov.2 {
                (kov.0, kov.1, 2)
            } else {
                ((p.0 + kov.0) * 0.5, (p.1 + kov.1) * 0.5, 1)
            };
            bont_kvadratikus(cur_x, cur_y, p.0, p.1, end_x, end_y, ki);
            cur_x = end_x;
            cur_y = end_y;
            i += ugras;
            lepesek += ugras;
        }
    }
    if (cur_x - start_x).abs() > 1e-6 || (cur_y - start_y).abs() > 1e-6 {
        ki.push(Szakasz {
            x0: cur_x,
            y0: cur_y,
            x1: start_x,
            y1: start_y,
        });
    }
}

fn bont_kvadratikus(x0: f64, y0: f64, cx: f64, cy: f64, x1: f64, y1: f64, ki: &mut Vec<Szakasz>) {
    let elteres = ((x0 - 2.0 * cx + x1).hypot(y0 - 2.0 * cy + y1)) * 0.5;
    let n = (elteres * 4.0).sqrt().ceil().clamp(2.0, 24.0) as usize;
    let mut px = x0;
    let mut py = y0;
    for k in 1..=n {
        let t = k as f64 / n as f64;
        let u = 1.0 - t;
        let nx = u * u * x0 + 2.0 * u * t * cx + t * t * x1;
        let ny = u * u * y0 + 2.0 * u * t * cy + t * t * y1;
        ki.push(Szakasz {
            x0: px,
            y0: py,
            x1: nx,
            y1: ny,
        });
        px = nx;
        py = ny;
    }
}

fn raszterizal_feher(kep: &mut RgbImage, szakaszok: &[Szakasz]) {
    let (szel, mag) = kep.dimensions();
    let (mut min_x, mut max_x) = (f64::INFINITY, f64::NEG_INFINITY);
    let (mut min_y, mut max_y) = (f64::INFINITY, f64::NEG_INFINITY);
    for s in szakaszok {
        min_x = min_x.min(s.x0).min(s.x1);
        max_x = max_x.max(s.x0).max(s.x1);
        min_y = min_y.min(s.y0).min(s.y1);
        max_y = max_y.max(s.y0).max(s.y1);
    }
    let x0 = (min_x.floor() as i32).max(0) as u32;
    let x1 = (max_x.ceil() as i32).min(szel as i32 - 1);
    let y0 = (min_y.floor() as i32).max(0) as u32;
    let y1 = (max_y.ceil() as i32).min(mag as i32 - 1);
    if x1 < x0 as i32 || y1 < y0 as i32 {
        return;
    }
    let (x1, y1) = (x1 as u32, y1 as u32);
    let sor_szel = (x1 - x0 + 1) as usize;
    let mut fedett = vec![0.0_f64; sor_szel];
    let mut metszetek: Vec<(f64, i32)> = Vec::new();
    const AL_SAVOK: usize = 16;

    for py in y0..=y1 {
        fedett.fill(0.0);
        for sav in 0..AL_SAVOK {
            let y = f64::from(py) + (sav as f64 + 0.5) / AL_SAVOK as f64;
            metszetek.clear();
            for s in szakaszok {
                let (ya, yb, xa, xb, irany) = if s.y0 <= s.y1 {
                    (s.y0, s.y1, s.x0, s.x1, 1)
                } else {
                    (s.y1, s.y0, s.x1, s.x0, -1)
                };
                if y >= ya && y < yb {
                    let t = (y - ya) / (yb - ya);
                    metszetek.push((xa + t * (xb - xa), irany));
                }
            }
            metszetek.sort_by(|a, b| a.0.total_cmp(&b.0));
            let mut kanyar = 0i32;
            let mut szakasz_kezd = 0.0_f64;
            for &(mx, irany) in &metszetek {
                let elozo = kanyar;
                kanyar += irany;
                if elozo == 0 && kanyar != 0 {
                    szakasz_kezd = mx;
                } else if elozo != 0 && kanyar == 0 {
                    let bal = szakasz_kezd.max(f64::from(x0));
                    let jobb = mx.min(f64::from(x1 + 1));
                    if jobb > bal {
                        let px_tol = (bal.floor() as u32).max(x0);
                        let px_ig = ((jobb.ceil() as i32 - 1).max(0) as u32).min(x1);
                        for px in px_tol..=px_ig {
                            let atfedes = jobb.min(f64::from(px + 1)) - bal.max(f64::from(px));
                            if atfedes > 0.0 {
                                fedett[(px - x0) as usize] += atfedes / AL_SAVOK as f64;
                            }
                        }
                    }
                }
            }
        }
        for (i, &alfa) in fedett.iter().enumerate() {
            if alfa <= 0.0 {
                continue;
            }
            let a = alfa.clamp(0.0, 1.0);
            let px = x0 + i as u32;
            let p = kep.get_pixel_mut(px, py);
            for cs in &mut p.0 {
                let uj = f64::from(*cs) * (1.0 - a) + 255.0 * a;
                *cs = uj.round().clamp(0.0, 255.0) as u8;
            }
        }
    }
}

#[cfg(test)]
#[path = "exportalas_vizjel_tesztek.rs"]
mod tesztek;
