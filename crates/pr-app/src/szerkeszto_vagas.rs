//! A szerkesztő Vágás és Kiegyenesítés eszközének tiszta segédei (#552).

use image::RgbImage;
use pr_render::lanc::{ertelmez, Lepes};
use std::path::Path;

const RECT64_SKALA: f64 = 65536.0;
const TILT_RADIAN_EGYSEGENKENT: f64 = 0.2;

/// Normált vágási téglalap `[0..1]` tartományban.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct VagasKeret {
    pub bal: f64,
    pub felso: f64,
    pub jobb: f64,
    pub also: f64,
}

impl VagasKeret {
    /// Szélesség normált egységben.
    pub(crate) fn szelesseg(self) -> f64 {
        (self.jobb - self.bal).max(0.0)
    }

    /// Magasság normált egységben.
    pub(crate) fn magassag(self) -> f64 {
        (self.also - self.felso).max(0.0)
    }
}

/// Vágási keret kódolása Picasa 16 jegyű hexadecimális rect64 karakterláncba.
pub(crate) fn rect64_kodol(keret: VagasKeret) -> Option<String> {
    let koordinatak = [keret.bal, keret.felso, keret.jobb, keret.also];
    if !koordinatak
        .iter()
        .all(|&c| c.is_finite() && (0.0..=1.0).contains(&c))
    {
        return None;
    }
    if keret.jobb <= keret.bal || keret.also <= keret.felso {
        return None;
    }
    let mut hex = String::with_capacity(16);
    for c in koordinatak {
        let nyers = (c * RECT64_SKALA).round_ties_even();
        let egesz = nyers.clamp(0.0, RECT64_SKALA - 1.0) as u16;
        hex.push_str(&format!("{egesz:04x}"));
    }
    Some(hex)
}

/// Picasa `rect64(...)`, nyers 16 jegyű hex vagy `1,<hex>` karakterlánc visszafejtése.
pub(crate) fn rect64_dekodol(ertek: &str) -> Option<VagasKeret> {
    let vagott = ertek.trim();
    let belso = vagott
        .strip_prefix("rect64(")
        .and_then(|s| s.strip_suffix(')'))
        .unwrap_or(vagott);
    let hex_resz = belso.split(',').next_back().unwrap_or(belso).trim();
    if hex_resz.is_empty()
        || hex_resz.len() > 16
        || !hex_resz.chars().all(|k| k.is_ascii_hexdigit())
    {
        return None;
    }
    let teljes = format!("{hex_resz:0>16}");
    let bal = f64::from(u16::from_str_radix(&teljes[0..4], 16).ok()?) / RECT64_SKALA;
    let felso = f64::from(u16::from_str_radix(&teljes[4..8], 16).ok()?) / RECT64_SKALA;
    let jobb = f64::from(u16::from_str_radix(&teljes[8..12], 16).ok()?) / RECT64_SKALA;
    let also = f64::from(u16::from_str_radix(&teljes[12..16], 16).ok()?) / RECT64_SKALA;
    if jobb <= bal || also <= felso {
        return None;
    }
    Some(VagasKeret {
        bal,
        felso,
        jobb,
        also,
    })
}

fn lepesek_szovegge<'a>(lepesek: impl Iterator<Item = &'a Lepes>) -> String {
    let mut kimenet = String::new();
    for lepes in lepesek {
        kimenet.push_str(&lepes.nev);
        kimenet.push('=');
        kimenet.push_str(&lepes.parameterek.join(","));
        kimenet.push(';');
    }
    kimenet
}

/// A láncból eltávolítja a `crop64` lépéseket a vágás előtti előnézet és a javaslatok kedvéért.
pub(crate) fn vagatlan_lanc(lanc: &str) -> String {
    let ertelmezett = ertelmez(lanc);
    lepesek_szovegge(
        ertelmezett
            .lepesek
            .iter()
            .filter(|lepes| lepes.nev != "crop64"),
    )
}

/// Igaz, ha a lánc utolsó rekordja `crop64` (helyben frissíthető új vágásnál).
pub(crate) fn vegi_crop_frissitheto(lanc: &str) -> bool {
    ertelmez(lanc)
        .lepesek
        .last()
        .is_some_and(|lepes| lepes.nev == "crop64")
}

/// Frissíti az utolsó `crop64` lépést, vagy újat fűz a lánc végére.
/// A második visszatérési érték jelzi, hogy helyben frissült-e meglévő végrekord.
pub(crate) fn lanc_vagassal(lanc: &str, hex: &str) -> (String, bool) {
    let mut lepesek = ertelmez(lanc).lepesek;
    let uj_lepes = Lepes {
        nev: "crop64".to_owned(),
        parameterek: vec!["1".to_owned(), hex.to_owned()],
    };
    let helyben = if lepesek.last().is_some_and(|l| l.nev == "crop64") {
        if let Some(utolso) = lepesek.last_mut() {
            *utolso = uj_lepes;
        }
        true
    } else {
        lepesek.push(uj_lepes);
        false
    };
    (lepesek_szovegge(lepesek.iter()), helyben)
}

/// Eltávolítja a lánc végéről a `crop64` rekordot, ha az áll az utolsó helyen.
pub(crate) fn lanc_utolso_vagas_nelkul(lanc: &str) -> Option<String> {
    let mut lepesek = ertelmez(lanc).lepesek;
    if !lepesek.last().is_some_and(|l| l.nev == "crop64") {
        return None;
    }
    lepesek.pop();
    Some(lepesek_szovegge(lepesek.iter()))
}

/// Kiolvassa a láncban szereplő `tilt` paramétereket (`[-1..1]` egységben).
pub(crate) fn tilt_szogek_lancbol(lanc: &str) -> Vec<f64> {
    ertelmez(lanc)
        .lepesek
        .into_iter()
        .filter(|lepes| lepes.nev == "tilt")
        .filter_map(|lepes| {
            let nyers = lepes.parameterek.first()?.trim().parse::<f64>().ok()?;
            nyers.is_finite().then_some(nyers.clamp(-1.0, 1.0))
        })
        .collect()
}

/// Összeállítja a `tilt` lépés láncbeli szövegét, ha az érték nem nulla.
pub(crate) fn tilt_lepes_szoveg(ertek: f64) -> Option<String> {
    if !ertek.is_finite() || ertek.abs() < 1e-6 {
        return None;
    }
    let korlatozott = ertek.clamp(-1.0, 1.0);
    Some(format!("tilt=1,{korlatozott:.6},0.000000;"))
}

fn tilt_skala(szelesseg: f64, magassag: f64, radian: f64) -> f64 {
    let (sin_a, cos_a) = radian.sin_cos();
    let fel_w = szelesseg / 2.0;
    let fel_h = magassag / 2.0;
    let mut skala = 1.0_f64;
    for sarok_y in [fel_h, -fel_h] {
        let x_r = cos_a * fel_w - sin_a * sarok_y;
        let y_r = sin_a * fel_w + cos_a * sarok_y;
        if x_r != 0.0 {
            skala = skala.min(fel_w / x_r.abs());
        }
        if y_r != 0.0 {
            skala = skala.min(fel_h / y_r.abs());
        }
    }
    skala
}

fn tilt_matrix_szamitas(szelesseg: u32, magassag: u32, szog_egyseg: f64) -> [f64; 6] {
    let w = f64::from(szelesseg);
    let h = f64::from(magassag);
    let radian = szog_egyseg.clamp(-1.0, 1.0) * TILT_RADIAN_EGYSEGENKENT;
    let skala = tilt_skala(w, h, radian);
    let (sin_a, cos_a) = radian.sin_cos();
    let cos_s = cos_a * skala;
    let sin_s = sin_a * skala;
    let kozep_x = w / 2.0;
    let kozep_y = h / 2.0;
    [
        cos_s,
        -sin_s,
        kozep_x - cos_s * kozep_x + sin_s * kozep_y,
        sin_s,
        cos_s,
        kozep_y - sin_s * kozep_x - cos_s * kozep_y,
    ]
}

/// Visszavetíti a kiegyenesített képtérben kijelölt vágást az eredeti forráskép terébe (#7415).
pub(crate) fn crop_tilt_utani_visszavetitese(
    keret: VagasKeret,
    forras_szel: u32,
    forras_mag: u32,
    tilt_szogek: &[f64],
) -> Option<VagasKeret> {
    if forras_szel == 0 || forras_mag == 0 || tilt_szogek.is_empty() {
        return None;
    }
    let w = f64::from(forras_szel);
    let h = f64::from(forras_mag);
    let x0 = keret.bal * w;
    let x1 = keret.jobb * w;
    let y0 = keret.felso * h;
    let y1 = keret.also * h;
    let drag_w = x1 - x0;
    let drag_h = y1 - y0;
    if drag_w <= 0.0 || drag_h <= 0.0 {
        return None;
    }
    let mut pontok = [(x0, y0), (x1, y0), (x0, y1), (x1, y1)];
    for &szog in tilt_szogek.iter().rev() {
        let m = tilt_matrix_szamitas(forras_szel, forras_mag, szog);
        for p in &mut pontok {
            let nx = m[0] * p.0 + m[1] * p.1 + m[2];
            let ny = m[3] * p.0 + m[4] * p.1 + m[5];
            *p = (nx, ny);
        }
    }
    let min_x = pontok.iter().map(|p| p.0).fold(f64::INFINITY, f64::min);
    let max_x = pontok.iter().map(|p| p.0).fold(f64::NEG_INFINITY, f64::max);
    let min_y = pontok.iter().map(|p| p.1).fold(f64::INFINITY, f64::min);
    let max_y = pontok.iter().map(|p| p.1).fold(f64::NEG_INFINITY, f64::max);
    let k = (max_y - min_y) / drag_h;
    let crop_w = w.min((drag_w * k).ceil());
    let crop_h = h.min((drag_h * k).ceil());
    let left = ((min_x + max_x - crop_w) / 2.0).clamp(0.0, (w - crop_w).max(0.0));
    let top = min_y.clamp(0.0, (h - crop_h).max(0.0));
    Some(VagasKeret {
        bal: left / w,
        felso: top / h,
        jobb: (left + crop_w) / w,
        also: (top + crop_h) / h,
    })
}

/// A `.picasa.ini` `faces=` kulcsából kiolvassa a normált arc-téglalapokat (`[bal, felső, jobb, alsó]`).
pub(crate) fn ini_arcok_olvasasa(ini_ut: &Path, fajlnev: &str) -> Vec<[f64; 4]> {
    let Ok(dok) = pr_ini::iras::betolt_vagy_ures(ini_ut) else {
        return Vec::new();
    };
    let Some(szakasz) = dok.section(fajlnev) else {
        return Vec::new();
    };
    let Some(ertek) = szakasz.get("faces") else {
        return Vec::new();
    };
    ertek
        .split(';')
        .filter_map(|elem| {
            let rect_str = elem.split(',').next()?.trim();
            let r = rect64_dekodol(rect_str)?;
            Some([r.bal, r.felso, r.jobb, r.also])
        })
        .collect()
}

fn clamp_keret(bal: f64, felso: f64, szelesseg: f64, magassag: f64) -> VagasKeret {
    let w = szelesseg.clamp(0.05, 1.0);
    let h = magassag.clamp(0.05, 1.0);
    let l = bal.clamp(0.0, (1.0 - w).max(0.0));
    let t = felso.clamp(0.0, (1.0 - h).max(0.0));
    VagasKeret {
        bal: l,
        felso: t,
        jobb: l + w,
        also: t + h,
    }
}

fn meret_aranyhoz(kep_arany: f64, arany: f64, skala: f64) -> (f64, f64) {
    if arany <= 0.0 {
        return (skala, skala);
    }
    let norm_arany = arany / kep_arany.max(1e-6);
    if norm_arany >= 1.0 {
        let w = skala;
        let h = w / norm_arany;
        if h <= 1.0 {
            (w, h)
        } else {
            (norm_arany.min(1.0), 1.0)
        }
    } else {
        let h = skala;
        let w = h * norm_arany;
        if w <= 1.0 {
            (w, h)
        } else {
            (1.0, (1.0 / norm_arany).min(1.0))
        }
    }
}

fn arany_kitoltes(
    bal: f64,
    felso: f64,
    szel: f64,
    mag: f64,
    kep_arany: f64,
    arany: f64,
) -> VagasKeret {
    if arany <= 0.0 {
        return clamp_keret(bal, felso, szel, mag);
    }
    let norm_arany = arany / kep_arany.max(1e-6);
    let cx = bal + szel / 2.0;
    let cy = felso + mag / 2.0;
    let (mut w, mut h) = if szel / mag.max(1e-6) > norm_arany {
        (szel, szel / norm_arany)
    } else {
        (mag * norm_arany, mag)
    };
    if w > 1.0 {
        w = 1.0;
        h = w / norm_arany;
    }
    if h > 1.0 {
        h = 1.0;
        w = h * norm_arany;
    }
    clamp_keret(cx - w / 2.0, cy - h / 2.0, w, h)
}

fn arcok_kozel(arcok: &[[f64; 4]], kep_arany: f64, arany: f64) -> Option<VagasKeret> {
    if arcok.is_empty() {
        return None;
    }
    let mut b = 1.0_f64;
    let mut f = 1.0_f64;
    let mut j = 0.0_f64;
    let mut a = 0.0_f64;
    for arc in arcok {
        b = b.min(arc[0]);
        f = f.min(arc[1]);
        j = j.max(arc[2]);
        a = a.max(arc[3]);
    }
    let aw = (j - b).max(0.05);
    let ah = (a - f).max(0.05);
    let l = (b - 0.35 * aw).max(0.0);
    let t = (f - 0.45 * ah).max(0.0);
    let r = (j + 0.35 * aw).min(1.0);
    let bt = (a + 0.45 * ah).min(1.0);
    Some(arany_kitoltes(l, t, r - l, bt - t, kep_arany, arany))
}

fn arcok_kompozicio(arcok: &[[f64; 4]], kep_arany: f64, arany: f64) -> Option<VagasKeret> {
    if arcok.is_empty() {
        return None;
    }
    let mut b = 1.0_f64;
    let mut f = 1.0_f64;
    let mut j = 0.0_f64;
    let mut a = 0.0_f64;
    for arc in arcok {
        b = b.min(arc[0]);
        f = f.min(arc[1]);
        j = j.max(arc[2]);
        a = a.max(arc[3]);
    }
    let (w, h) = meret_aranyhoz(kep_arany, arany, 0.72);
    let aw = j - b;
    let ah = a - f;
    let l = (b + aw / 2.0 - w * 0.5).clamp(0.0, (1.0 - w).max(0.0));
    let t = (f + ah / 2.0 - h / 3.0).clamp(0.0, (1.0 - h).max(0.0));
    Some(clamp_keret(l, t, w, h))
}

fn legjobb_ablak(sulyok: &[f64], sw: usize, sh: usize, width: f64, height: f64) -> VagasKeret {
    let win_w = (((width * sw as f64).round() as isize).clamp(1, sw as isize)) as usize;
    let win_h = (((height * sh as f64).round() as isize).clamp(1, sh as isize)) as usize;
    if win_w >= sw && win_h >= sh {
        return clamp_keret(0.0, 0.0, width, height);
    }
    let stride = sw + 1;
    let mut prefix = vec![0.0_f64; (sh + 1) * stride];
    for y in 0..sh {
        let mut sor_osszeg = 0.0_f64;
        for x in 0..sw {
            sor_osszeg += sulyok[y * sw + x];
            prefix[(y + 1) * stride + x + 1] = prefix[y * stride + x + 1] + sor_osszeg;
        }
    }
    let mut legjobb_osszeg = -1.0_f64;
    let mut legjobb_x = 0_usize;
    let mut legjobb_y = 0_usize;
    for y in 0..=(sh - win_h) {
        let y2 = y + win_h;
        for x in 0..=(sw - win_w) {
            let x2 = x + win_w;
            let osszeg =
                prefix[y2 * stride + x2] - prefix[y * stride + x2] - prefix[y2 * stride + x]
                    + prefix[y * stride + x];
            if osszeg > legjobb_osszeg {
                legjobb_osszeg = osszeg;
                legjobb_x = x;
                legjobb_y = y;
            }
        }
    }
    clamp_keret(
        legjobb_x as f64 / sw as f64,
        legjobb_y as f64 / sh as f64,
        width,
        height,
    )
}

fn sulyterkep_minta(kep: &RgbImage) -> (usize, usize, Vec<f64>, Vec<f64>, Vec<f64>) {
    let (kw, kh) = kep.dimensions();
    let max_dim = 96.0_f64;
    let lepes = (f64::from(kw.max(kh)) / max_dim).max(1.0);
    let sw = ((f64::from(kw) / lepes).floor() as usize).max(4);
    let sh = ((f64::from(kh) / lepes).floor() as usize).max(4);
    let mut szurke = vec![0.0_f64; sw * sh];
    let mut voros_zold = vec![0.0_f64; sw * sh];
    for y in 0..sh {
        let sy = ((y as f64 * f64::from(kh)) / sh as f64) as u32;
        for x in 0..sw {
            let sx = ((x as f64 * f64::from(kw)) / sw as f64) as u32;
            let p = kep.get_pixel(sx.min(kw - 1), sy.min(kh - 1));
            let r = f64::from(p[0]);
            let g = f64::from(p[1]);
            let b = f64::from(p[2]);
            szurke[y * sw + x] = 0.299 * r + 0.587 * g + 0.114 * b;
            voros_zold[y * sw + x] = (r - g).abs();
        }
    }
    let mut variancia = vec![0.0_f64; sw * sh];
    let mut horizont = vec![0.0_f64; sw * sh];
    for y in 0..sh {
        let felso_suly = 1.0 - ((y as f64 / sh as f64) - 0.35).abs() * 0.2;
        let ym = y.saturating_sub(1);
        let yp = (y + 1).min(sh - 1);
        for x in 0..sw {
            let xm = x.saturating_sub(1);
            let xp = (x + 1).min(sw - 1);
            let gx = (szurke[y * sw + xp] - szurke[y * sw + xm]).abs();
            let gy = (szurke[yp * sw + x] - szurke[ym * sw + x]).abs();
            let idx = y * sw + x;
            variancia[idx] = gx + gy;
            horizont[idx] = gy * felso_suly;
            voros_zold[idx] = voros_zold[idx] * 0.6 + variancia[idx] * 0.4;
        }
    }
    (sw, sh, variancia, horizont, voros_zold)
}

/// Három automatikus vágási javaslat generálása (arcok vagy képelemzés alapján).
pub(crate) fn vagas_javaslatok(kep: &RgbImage, arcok: &[[f64; 4]], arany: f64) -> Vec<VagasKeret> {
    let (kw, kh) = kep.dimensions();
    if kw == 0 || kh == 0 {
        return Vec::new();
    }
    let kep_arany = f64::from(kw) / f64::from(kh);
    let (sw, sh, variancia, horizont, voros_zold) = sulyterkep_minta(kep);
    let (vw, vh) = meret_aranyhoz(kep_arany, arany, 0.76);
    let var_keret = legjobb_ablak(&variancia, sw, sh, vw, vh);

    if let (Some(kozel), Some(komp)) = (
        arcok_kozel(arcok, kep_arany, arany),
        arcok_kompozicio(arcok, kep_arany, arany),
    ) {
        return vec![kozel, komp, var_keret];
    }

    let (hw, hh) = meret_aranyhoz(kep_arany, arany, 0.80);
    let hor_keret = legjobb_ablak(&horizont, sw, sh, hw, hh);
    let (rw, rh) = meret_aranyhoz(kep_arany, arany, 0.74);
    let rg_keret = legjobb_ablak(&voros_zold, sw, sh, rw, rh);
    vec![var_keret, hor_keret, rg_keret]
}
