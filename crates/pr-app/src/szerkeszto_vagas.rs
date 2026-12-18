//! A szerkesztő Vágás és Kiegyenesítés eszközének tiszta segédei (#552).

use pr_render::lanc::ertelmez;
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

fn crop64_lepes(lepes: &str) -> bool {
    lepes
        .strip_suffix(';')
        .unwrap_or(lepes)
        .split_once('=')
        .is_some_and(|(nev, _)| nev.trim().eq_ignore_ascii_case("crop64"))
}

/// A láncból eltávolítja a `crop64` lépéseket a vágás előtti előnézet és a javaslatok kedvéért.
pub(crate) fn vagatlan_lanc(lanc: &str) -> String {
    lanc.split_inclusive(';')
        .filter(|lepes| !crop64_lepes(lepes))
        .collect()
}

/// Igaz, ha a lánc utolsó rekordja `crop64` (helyben frissíthető új vágásnál).
pub(crate) fn vegi_crop_frissitheto(lanc: &str) -> bool {
    lanc.split_inclusive(';')
        .rev()
        .find(|lepes| !lepes.trim().is_empty())
        .is_some_and(crop64_lepes)
}

/// Frissíti az utolsó `crop64` lépést, vagy újat fűz a lánc végére.
/// A második visszatérési érték jelzi, hogy helyben frissült-e meglévő végrekord.
pub(crate) fn lanc_vagassal(lanc: &str, hex: &str) -> (String, bool) {
    let lepesek: Vec<_> = lanc.split_inclusive(';').collect();
    let utolso_ertelmes = lepesek.iter().rposition(|lepes| !lepes.trim().is_empty());
    if let Some(index) = utolso_ertelmes.filter(|&index| crop64_lepes(lepesek[index])) {
        let kimenet = lepesek
            .iter()
            .enumerate()
            .map(|(i, lepes)| {
                if i == index {
                    format!("crop64=1,{hex};")
                } else {
                    (*lepes).to_owned()
                }
            })
            .collect();
        (kimenet, true)
    } else {
        let elvalaszto = if lanc.trim_end().is_empty() || lanc.trim_end().ends_with(';') {
            ""
        } else {
            ";"
        };
        (format!("{lanc}{elvalaszto}crop64=1,{hex};"), false)
    }
}

/// Eltávolítja a lánc végéről a `crop64` rekordot, ha az áll az utolsó helyen.
pub(crate) fn lanc_utolso_vagas_nelkul(lanc: &str) -> Option<String> {
    let lepesek: Vec<_> = lanc.split_inclusive(';').collect();
    let index = lepesek.iter().rposition(|lepes| !lepes.trim().is_empty())?;
    crop64_lepes(lepesek[index]).then(|| {
        lepesek
            .iter()
            .enumerate()
            .filter(|(i, _)| *i != index)
            .map(|(_, lepes)| *lepes)
            .collect()
    })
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
