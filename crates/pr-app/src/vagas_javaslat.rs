//! A Vágás panel három automatikus javaslata (#552), a PicasaPy `render/crop_suggest.py` szerint.
//!
//! A modul tiszta: képet és normált arc-téglalapokat kap, normált téglalapokat ad. A képletek és
//! a műveletek sorrendje a PicasaPy-é, hogy a javaslatok ugyanazt a téglalapot adják.

use crate::szerkeszto_vagas::VagasKeret;
use image::RgbImage;

/// A panelen látható javaslatok száma.
const JAVASLAT_DARAB: usize = 3;
/// Szoros arcvágás: az arcok befoglalója köré tett ráhagyás a befoglaló kisebbik méretének
/// ekkora hányada.
const ARC_SZOROS_RAHAGYAS: f64 = 0.55;
/// Kompozíció az arcok köré: a kép megtartott hányada.
const KOMPOZICIO_MEGTARTAS: f64 = 0.72;
const HARMAD: f64 = 1.0 / 3.0;
/// A tartalomalapú stratégiák (variancia, horizont, szín) ablaka a kép megtartott hányadában.
const TARTALOM_MEGTARTAS: f64 = 0.75;
/// Az elemzés rácsának hosszabbik éle képpontban.
const ELEMZES_EL: f64 = 128.0;

/// A javaslat stratégiája; a kulcs a PicasaPy `CropSuggestion.key` értéke.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Strategia {
    ArcSzoros,
    ArcKompozicio,
    Variancia,
    Horizont,
    VorosZold,
}

impl Strategia {
    /// A PicasaPy kulcsa; csak a próbák vetik össze a PicasaPy futásának sorrendjével.
    #[cfg(test)]
    pub(crate) fn kulcs(self) -> &'static str {
        match self {
            Self::ArcSzoros => "faces_tight",
            Self::ArcKompozicio => "faces_compose",
            Self::Variancia => "variance",
            Self::Horizont => "horizon",
            Self::VorosZold => "red_green",
        }
    }
}

/// Egy javaslat: a stratégia és a javasolt normált téglalap.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct Javaslat {
    pub(crate) strategia: Strategia,
    pub(crate) keret: VagasKeret,
}

/// A képbe csúsztatott (nem vágott) téglalap: a kért méret megmarad, így az arány sem torzul.
fn beszoritott(bal: f64, felso: f64, szel: f64, mag: f64) -> VagasKeret {
    let szel = szel.clamp(1e-3, 1.0);
    let mag = mag.clamp(1e-3, 1.0);
    let bal = bal.clamp(0.0, 1.0 - szel);
    let felso = felso.clamp(0.0, 1.0 - mag);
    VagasKeret {
        bal,
        felso,
        jobb: bal + szel,
        also: felso + mag,
    }
}

/// A vágás relatív szélessége és magassága a kért képaránynál; arány nélkül négyzetes (a kép
/// arányát tartó) ablak.
fn meret_aranyhoz(megtartas: f64, kep_arany: f64, arany: Option<f64>) -> (f64, f64) {
    let Some(arany) = arany else {
        return (megtartas, megtartas);
    };
    let viszony = arany / kep_arany;
    if viszony >= 1.0 {
        (megtartas, megtartas / viszony)
    } else {
        (megtartas * viszony, megtartas)
    }
}

/// Az arc-téglalapok együttes befoglalója: `[bal, felső, jobb, alsó]`.
fn arcok_hatara(arcok: &[[f64; 4]]) -> Option<[f64; 4]> {
    let elso = arcok.first()?;
    let hatar = arcok.iter().fold(*elso, |h, arc| {
        [
            h[0].min(arc[0]),
            h[1].min(arc[1]),
            h[2].max(arc[2]),
            h[3].max(arc[3]),
        ]
    });
    (hatar[2] > hatar[0] && hatar[3] > hatar[1]).then_some(hatar)
}

/// Szoros vágás az arcokra: a befoglaló köré ráhagyás, majd a kért arányra növelve.
fn arc_szoros(arcok: &[[f64; 4]], kep_arany: f64, arany: Option<f64>) -> Option<VagasKeret> {
    let [bal, felso, jobb, also] = arcok_hatara(arcok)?;
    let rahagyas = (jobb - bal).min(also - felso) * ARC_SZOROS_RAHAGYAS;
    let (bal, felso) = (bal - rahagyas, felso - rahagyas);
    let (jobb, also) = (jobb + rahagyas, also + rahagyas);
    let (mut szel, mut mag) = (jobb - bal, also - felso);
    if let Some(arany) = arany {
        let viszony = arany / kep_arany;
        // a befoglalót növeljük a kért arányra: arcot sosem vágunk le
        if szel / mag < viszony {
            szel = mag * viszony;
        } else {
            mag = szel / viszony;
        }
    }
    let kozep_x = (bal + jobb) / 2.0;
    let kozep_y = (felso + also) / 2.0;
    Some(beszoritott(
        kozep_x - szel / 2.0,
        kozep_y - mag / 2.0,
        szel,
        mag,
    ))
}

/// Kompozíció az arcok köré: vízszintesen középre, függőlegesen a felső harmadolóra igazítva.
fn arc_kompozicio(arcok: &[[f64; 4]], kep_arany: f64, arany: Option<f64>) -> Option<VagasKeret> {
    let [bal, felso, jobb, also] = arcok_hatara(arcok)?;
    let kozep_x = (bal + jobb) / 2.0;
    let kozep_y = (felso + also) / 2.0;
    let (szel, mag) = meret_aranyhoz(KOMPOZICIO_MEGTARTAS, kep_arany, arany);
    Some(beszoritott(
        kozep_x - szel / 2.0,
        kozep_y - mag * HARMAD,
        szel,
        mag,
    ))
}

/// A legnagyobb összsúlyú, adott relatív méretű ablak a súlytérképen (integrálképpel).
fn legjobb_ablak(suly: &[f64], sorok: usize, oszlopok: usize, szel: f64, mag: f64) -> VagasKeret {
    let ablak_szel = ((szel * oszlopok as f64).round_ties_even() as usize).clamp(1, oszlopok);
    let ablak_mag = ((mag * sorok as f64).round_ties_even() as usize).clamp(1, sorok);
    if ablak_szel >= oszlopok && ablak_mag >= sorok {
        return beszoritott(0.0, 0.0, szel, mag);
    }
    let lepcso = oszlopok + 1;
    let mut integral = vec![0.0_f64; (sorok + 1) * lepcso];
    for y in 0..sorok {
        let mut sor_osszeg = 0.0_f64;
        for x in 0..oszlopok {
            sor_osszeg += suly[y * oszlopok + x];
            integral[(y + 1) * lepcso + x + 1] = integral[y * lepcso + x + 1] + sor_osszeg;
        }
    }
    let mut legjobb = f64::NEG_INFINITY;
    let (mut legjobb_x, mut legjobb_y) = (0_usize, 0_usize);
    for y in 0..=(sorok - ablak_mag) {
        for x in 0..=(oszlopok - ablak_szel) {
            let (y2, x2) = (y + ablak_mag, x + ablak_szel);
            let osszeg =
                integral[y2 * lepcso + x2] - integral[y * lepcso + x2] - integral[y2 * lepcso + x]
                    + integral[y * lepcso + x];
            if osszeg > legjobb {
                legjobb = osszeg;
                legjobb_x = x;
                legjobb_y = y;
            }
        }
    }
    beszoritott(
        legjobb_x as f64 / oszlopok as f64,
        legjobb_y as f64 / sorok as f64,
        szel,
        mag,
    )
}

/// Az OpenCV `INTER_AREA` kicsinyítésének súlytáblája egy tengelyen: célindexenként
/// `(forrásindex, súly)` párok (a `computeResizeAreaTab` szerint).
fn terulet_tabla(forras: usize, cel: usize) -> Vec<Vec<(usize, f64)>> {
    let skala = forras as f64 / cel as f64;
    (0..cel)
        .map(|dx| {
            let f1 = dx as f64 * skala;
            let f2 = f1 + skala;
            let cella = skala.min(forras as f64 - f1);
            let s2 = (f2.floor() as usize).min(forras - 1);
            let s1 = (f1.ceil() as usize).min(s2);
            let mut sulyok = Vec::new();
            if s1 as f64 - f1 > 1e-3 {
                sulyok.push((s1 - 1, (s1 as f64 - f1) / cella));
            }
            sulyok.extend((s1..s2).map(|s| (s, 1.0 / cella)));
            if f2 - s2 as f64 > 1e-3 {
                sulyok.push((s2, (f2 - s2 as f64).min(1.0).min(cella) / cella));
            }
            sulyok
        })
        .collect()
}

/// Területátlagoló kicsinyítés (OpenCV `INTER_AREA`), csatornánként kerekítve.
fn kicsinyit(kep: &RgbImage, uj_szel: u32, uj_mag: u32) -> RgbImage {
    let (szel, mag) = (kep.width() as usize, kep.height() as usize);
    let (uj_sz, uj_m) = (uj_szel as usize, uj_mag as usize);
    let (tabla_x, tabla_y) = (terulet_tabla(szel, uj_sz), terulet_tabla(mag, uj_m));
    // az egész arányú 2x és 4x kicsinyítést az OpenCV egész számmal, felfelé kerekítve végzi
    let felfele_kerekit = szel % uj_sz == 0
        && mag % uj_m == 0
        && szel / uj_sz == mag / uj_m
        && matches!(szel / uj_sz, 2 | 4);
    let nyers = kep.as_raw();
    let mut kimenet = RgbImage::new(uj_szel, uj_mag);
    for (y, sor_tabla) in tabla_y.iter().enumerate() {
        for (x, oszlop_tabla) in tabla_x.iter().enumerate() {
            let mut csatorna = [0.0_f64; 3];
            for &(sy, sulyy) in sor_tabla {
                for &(sx, sulyx) in oszlop_tabla {
                    let index = (sy * szel + sx) * 3;
                    for (c, osszeg) in csatorna.iter_mut().enumerate() {
                        *osszeg += f64::from(nyers[index + c]) * sulyx * sulyy;
                    }
                }
            }
            let kerekitett = csatorna.map(|ertek| {
                let kerek = if felfele_kerekit {
                    (ertek + 0.5).floor()
                } else {
                    ertek.round_ties_even()
                };
                kerek.clamp(0.0, 255.0) as u8
            });
            kimenet.put_pixel(x as u32, y as u32, image::Rgb(kerekitett));
        }
    }
    kimenet
}

/// A kép az elemzés rácsára kicsinyítve (legfeljebb `ELEMZES_EL` hosszú él), vagy változatlanul.
fn elemzesi_kep(kep: &RgbImage) -> RgbImage {
    let (szel, mag) = kep.dimensions();
    let skala = ELEMZES_EL / f64::from(szel.max(mag));
    if skala >= 1.0 {
        return kep.clone();
    }
    let uj_szel = ((f64::from(szel) * skala) as u32).max(1);
    let uj_mag = ((f64::from(mag) * skala) as u32).max(1);
    kicsinyit(kep, uj_szel, uj_mag)
}

/// Szürke árnyalat az OpenCV `RGB2GRAY` rögzített pontos képletével.
fn szurke(kep: &RgbImage) -> Vec<f64> {
    kep.pixels()
        .map(|p| {
            let (r, g, b) = (u32::from(p[0]), u32::from(p[1]), u32::from(p[2]));
            f64::from((r * 4899 + g * 9617 + b * 1868 + (1 << 13)) >> 14)
        })
        .collect()
}

/// Tükrözés a szélső képpont megismétlése nélkül (OpenCV `BORDER_REFLECT_101`).
fn tukrozott(index: isize, darab: usize) -> usize {
    let n = darab as isize;
    if n == 1 {
        return 0;
    }
    let mut i = index;
    if i < 0 {
        i = -i;
    }
    if i >= n {
        i = 2 * (n - 1) - i;
    }
    i as usize
}

/// A 3x3-as Sobel-operátor két iránya; az elsőben vízszintes, a másodikban függőleges a derivált.
fn sobel(szurke: &[f64], sorok: usize, oszlopok: usize) -> (Vec<f64>, Vec<f64>) {
    const SULY: [f64; 3] = [1.0, 2.0, 1.0];
    let ertek =
        |y: isize, x: isize| szurke[tukrozott(y, sorok) * oszlopok + tukrozott(x, oszlopok)];
    let mut dx = vec![0.0_f64; sorok * oszlopok];
    let mut dy = vec![0.0_f64; sorok * oszlopok];
    for y in 0..sorok {
        for x in 0..oszlopok {
            let (yi, xi) = (y as isize, x as isize);
            let mut vizszintes = 0.0;
            let mut fuggoleges = 0.0;
            for (k, suly) in SULY.iter().enumerate() {
                let d = k as isize - 1;
                vizszintes += suly * (ertek(yi + d, xi + 1) - ertek(yi + d, xi - 1));
                fuggoleges += suly * (ertek(yi + 1, xi + d) - ertek(yi - 1, xi + d));
            }
            dx[y * oszlopok + x] = vizszintes;
            dy[y * oszlopok + x] = fuggoleges;
        }
    }
    (dx, dy)
}

/// A legrészletgazdagabb terület: a gradiens abszolút értékének legnagyobb összegű ablaka.
fn variancia(kicsi: &RgbImage, kep_arany: f64, arany: Option<f64>) -> VagasKeret {
    let (oszlopok, sorok) = (kicsi.width() as usize, kicsi.height() as usize);
    let (dx, dy) = sobel(&szurke(kicsi), sorok, oszlopok);
    let reszlet: Vec<f64> = dx.iter().zip(&dy).map(|(x, y)| x.abs() + y.abs()).collect();
    let (szel, mag) = meret_aranyhoz(TARTALOM_MEGTARTAS, kep_arany, arany);
    legjobb_ablak(&reszlet, sorok, oszlopok, szel, mag)
}

/// Vágás a horizontvonal mentén: a legerősebb vízszintes él sora a közelebbi harmadolóra kerül.
fn horizont(kicsi: &RgbImage, kep_arany: f64, arany: Option<f64>) -> VagasKeret {
    let (oszlopok, sorok) = (kicsi.width() as usize, kicsi.height() as usize);
    let (_, dy) = sobel(&szurke(kicsi), sorok, oszlopok);
    let mut legjobb_sor = 0_usize;
    let mut legjobb = f64::NEG_INFINITY;
    for y in 0..sorok {
        let osszeg: f64 = dy[y * oszlopok..(y + 1) * oszlopok]
            .iter()
            .map(|v| v.abs())
            .sum();
        if osszeg > legjobb {
            legjobb = osszeg;
            legjobb_sor = y;
        }
    }
    let horizont = legjobb_sor as f64 / sorok.saturating_sub(1).max(1) as f64;
    let (szel, mag) = meret_aranyhoz(TARTALOM_MEGTARTAS, kep_arany, arany);
    let cel = if horizont < 0.5 { HARMAD } else { 1.0 - HARMAD };
    beszoritott(0.5 - szel / 2.0, horizont - mag * cel, szel, mag)
}

/// A szín-domináns terület: a piros és a zöld csatorna többlete a másik kettő átlagához képest.
fn voros_zold(kicsi: &RgbImage, kep_arany: f64, arany: Option<f64>) -> VagasKeret {
    let (oszlopok, sorok) = (kicsi.width() as usize, kicsi.height() as usize);
    let suly: Vec<f64> = kicsi
        .pixels()
        .map(|p| {
            let (r, g, b) = (f64::from(p[0]), f64::from(p[1]), f64::from(p[2]));
            (r - (g + b) / 2.0).max(0.0) + (g - (r + b) / 2.0).max(0.0)
        })
        .collect();
    let (szel, mag) = meret_aranyhoz(TARTALOM_MEGTARTAS, kep_arany, arany);
    legjobb_ablak(&suly, sorok, oszlopok, szel, mag)
}

/// A három javaslat a PicasaPy-val azonos sorrendben: arccal szoros arcvágás, kompozíció az arcok
/// köré és variancia; arc nélkül variancia, horizont és szín. `arany <= 0` a forráskép arányát
/// tartja. Túl kicsi képre nincs javaslat.
pub(crate) fn vagas_javaslatok(kep: &RgbImage, arcok: &[[f64; 4]], arany: f64) -> Vec<Javaslat> {
    let (szel, mag) = kep.dimensions();
    if szel < 2 || mag < 2 {
        return Vec::new();
    }
    let kep_arany = f64::from(szel) / f64::from(mag);
    let arany = (arany.is_finite() && arany > 0.0).then_some(arany);
    let kicsi = elemzesi_kep(kep);
    let javaslat = |strategia, keret| Javaslat { strategia, keret };
    let mut lista = Vec::with_capacity(JAVASLAT_DARAB);
    if let Some(szoros) = arc_szoros(arcok, kep_arany, arany) {
        lista.push(javaslat(Strategia::ArcSzoros, szoros));
        if let Some(kompozicio) = arc_kompozicio(arcok, kep_arany, arany) {
            lista.push(javaslat(Strategia::ArcKompozicio, kompozicio));
        }
        lista.push(javaslat(
            Strategia::Variancia,
            variancia(&kicsi, kep_arany, arany),
        ));
    } else {
        lista.push(javaslat(
            Strategia::Variancia,
            variancia(&kicsi, kep_arany, arany),
        ));
        lista.push(javaslat(
            Strategia::Horizont,
            horizont(&kicsi, kep_arany, arany),
        ));
        lista.push(javaslat(
            Strategia::VorosZold,
            voros_zold(&kicsi, kep_arany, arany),
        ));
    }
    lista.truncate(JAVASLAT_DARAB);
    lista
}

#[cfg(test)]
#[path = "vagas_javaslat_tesztek.rs"]
mod tesztek;
