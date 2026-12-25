//! A mentett felirat rajzolása a képbe (#724), a PicasaPy `render/text_overlay.py` szabályaival:
//! körvonal a tárolt érték nyolcszorosa, üres belső csak körvonal módban. A felirat helye az
//! eredeti Picasáé (#843, `szoveg_horgony.rs`): a tárolt pont a doboz bal felső sarka.
use crate::lanc::szoveg::SzovegBlokk;
use crate::szoveg_betu_ttf::{betukoz_px, GposKern};
use crate::szoveg_horgony::{befoglalo, sor_bal, sortavolsag};
use crate::szoveg_rajzolo::alahuzas_hanyadok;
use ab_glyph::{point, Font, FontRef, Glyph, GlyphId, PxScale, PxScaleFont, ScaleFont};
use image::RgbImage;
use std::panic::{catch_unwind, AssertUnwindSafe};
use std::sync::Arc;
const BETUK: [&[u8]; 6] = [
    include_bytes!("../../pr-app/ui/fonts/LiberationSans-Regular.ttf"),
    include_bytes!("../../pr-app/ui/fonts/LiberationSans-Bold.ttf"),
    include_bytes!("../../pr-app/ui/fonts/LiberationSans-Italic.ttf"),
    include_bytes!("../../pr-app/ui/fonts/LiberationSans-BoldItalic.ttf"),
    include_bytes!("../../pr-app/ui/fonts/OpenSans-Regular.ttf"),
    include_bytes!("../../pr-app/ui/fonts/OpenSans-Bold.ttf"),
];
/// Egy betűfájl bájtjai: beépített, vagy amit a hívó a lemezről beolvasott.
pub enum BetuBajtok {
    Statikus(&'static [u8]),
    Tarolt(Arc<Vec<u8>>),
}
impl BetuBajtok {
    pub fn as_slice(&self) -> &[u8] {
        match self {
            Self::Statikus(b) => b,
            Self::Tarolt(b) => b.as_slice(),
        }
    }
}
/// A rajzoláshoz választott betű: a fájl, azon belül a betű sorszáma és a hiányzó stílus pótlása.
pub struct ValasztottBetu {
    pub bajtok: BetuBajtok,
    pub subfont: u32,
    pub szintetikus_felkover: bool,
    pub szintetikus_dolt: bool,
}
/// A blokk betűje a hívótól (#815); `None`: a beépített rajzol.
pub type BetuFeloldo<'a> = &'a dyn Fn(&SzovegBlokk) -> Option<ValasztottBetu>;

/// A beépített betű: az Open Sans, minden más névre a Liberation Sans. Dőlt Open Sans nincs.
pub fn beepitett_bajtok(csalad: &str, felkover: bool, dolt: bool) -> &'static [u8] {
    let ny = (csalad == "Open Sans") as usize;
    BETUK[ny * 4 + (1 - ny) * 2 * dolt as usize + felkover as usize]
}
/// A beépített betű a rajzolónak átadható alakban.
pub fn beepitett_betu(csalad: &str, felkover: bool, dolt: bool) -> ValasztottBetu {
    ValasztottBetu {
        bajtok: BetuBajtok::Statikus(beepitett_bajtok(csalad, felkover, dolt)),
        subfont: 0,
        szintetikus_felkover: false,
        szintetikus_dolt: dolt && csalad == "Open Sans",
    }
}
/// A blokkok feliratát a képre rajzolja; hibás blokk nem rajzolódik.
pub fn felirat_rajzolas(kep: &RgbImage, blokkok: &[SzovegBlokk]) -> RgbImage {
    felirat_rajzolas_leptekkel(kep, blokkok, 1.0)
}
/// Mint a `felirat_rajzolas`, de a körvonal képpontban a tárolt érték `korvonal_leptek`-szerese
/// (#814). A betűméret a képmagassághoz mért, a körvonal viszont a szerkesztő előnézetének 8
/// képpontjához, ezért a nagyobb vászonra a hívó adja meg az arányt.
pub fn felirat_rajzolas_leptekkel(
    kep: &RgbImage,
    blokkok: &[SzovegBlokk],
    korvonal_leptek: f32,
) -> RgbImage {
    felirat_rajzolas_betukkel(kep, blokkok, korvonal_leptek, &|_| None)
}
/// Mint a `felirat_rajzolas_leptekkel`, de a blokk betűjét a `feloldo` adja (#815), mert a csomag
/// nem nyúl a lemezhez. Ahol nem ad, vagy a fájl nem olvasható betűnek, a beépített rajzol.
pub fn felirat_rajzolas_betukkel(
    kep: &RgbImage,
    blokkok: &[SzovegBlokk],
    korvonal_leptek: f32,
    feloldo: BetuFeloldo,
) -> RgbImage {
    catch_unwind(AssertUnwindSafe(|| {
        let mut ered = kep.clone();
        blokkok.iter().for_each(|b| {
            let betu = feloldo(b)
                .filter(|v| arc(v).is_some())
                .unwrap_or_else(|| beepitett_betu(b.rajzolt_betutipus(), b.felkover(), b.dolt()));
            blokk_rajzolasa(&mut ered, b, &betu, korvonal_leptek)
        });
        ered
    }))
    .unwrap_or_else(|_| kep.clone())
}
fn arc(v: &ValasztottBetu) -> Option<FontRef<'_>> {
    FontRef::try_from_slice_and_index(v.bajtok.as_slice(), v.subfont).ok()
}
type Betu<'a> = PxScaleFont<FontRef<'a>>;
/// A betűméret em-méret, ahogy a PicasaPy `pixelSize`-a.
fn meretezve(betu: FontRef<'_>, meret: f32) -> Betu<'_> {
    let em = betu.units_per_em().unwrap_or(2048.0);
    let sk = meret * (betu.ascent_unscaled() - betu.descent_unscaled()) / em;
    betu.into_scaled(PxScale::from(sk))
}
/// A választott betű és a hiányzó jelei pótlására a beépített, mint a szerkesztő rajzában.
struct Keszlet<'a> {
    fo: Betu<'a>,
    tartalek: Betu<'a>,
    fo_gpos: Option<GposKern<'a>>,
    tartalek_gpos: Option<GposKern<'a>>,
    meret: f32,
}
impl<'a> Keszlet<'a> {
    fn jel(&self, jel: char) -> (&Betu<'a>, GlyphId) {
        let id = self.fo.glyph_id(jel);
        let potlo = self.tartalek.glyph_id(jel);
        if id.0 == 0 && potlo.0 != 0 {
            (&self.tartalek, potlo)
        } else {
            (&self.fo, id)
        }
    }
    /// A sor jelei a vízszintes helyükkel, és a sor szélessége.
    fn sor(&self, sor: &str) -> (Vec<(&Betu<'a>, GlyphId, f32)>, f32) {
        let mut jelek: Vec<(&Betu<'a>, GlyphId, f32)> = Vec::new();
        let mut x = 0.0f32;
        for jel in sor.chars() {
            let (betu, id) = self.jel(jel);
            // alávágás csak azonos betűn belül
            if let Some((elozo, e, _)) = jelek.last() {
                if std::ptr::eq(*elozo, betu) {
                    let gpos = if std::ptr::eq(betu, &self.fo) {
                        self.fo_gpos.as_ref()
                    } else {
                        self.tartalek_gpos.as_ref()
                    };
                    x += betukoz_px(betu, gpos, self.meret, *e, id);
                }
            }
            jelek.push((betu, id, x));
            x += betu.h_advance(id);
        }
        (jelek, x)
    }
}
type Maszk = (Vec<f32>, usize, usize, f32, f32);
fn fedettseg(
    b: &SzovegBlokk,
    valasztott: &ValasztottBetu,
    meret: f32,
    margo: usize,
) -> Option<Maszk> {
    let keszlet = Keszlet {
        fo: meretezve(arc(valasztott)?, meret),
        tartalek: meretezve(FontRef::try_from_slice(BETUK[0]).ok()?, meret),
        fo_gpos: GposKern::betolt(valasztott.bajtok.as_slice(), valasztott.subfont),
        tartalek_gpos: GposKern::betolt(BETUK[0], 0),
        meret,
    };
    let m = &keszlet.fo;
    // a hiányzó félkövért a jelek eltolt második rajza pótolja, mint a szerkesztőben
    let vastagitas = if valasztott.szintetikus_felkover {
        (meret * 0.045).max(0.8)
    } else {
        0.0
    };
    let sor_szel = |sor: &str| {
        let szel = keszlet.sor(sor).1;
        szel + if szel > 0.0 { vastagitas } else { 0.0 }
    };
    // A PicasaPy a kocsi-vissza jelre hibázik, ezért kivesszük, a sorvég marad.
    let tartalom: String = b.tartalom.chars().filter(|j| *j != '\r').collect();
    let ss: Vec<&str> = tartalom.split('\n').collect();
    let szel = ss.iter().map(|s| sor_szel(s)).fold(0.0f32, f32::max);
    // az aláhúzás helye és vastagsága a betű saját adata, mint a szerkesztőben
    let (al_le, al_vastag) = alahuzas_hanyadok(valasztott.bajtok.as_slice(), valasztott.subfont);
    // A sorok távolsága a betűméret, ahogy az eredeti Picasa mutatja (#843).
    let sm = sortavolsag(f64::from(meret)) as f32;
    let mag = m.height() + sm * (ss.len() - 1) as f32;
    if !szel.is_finite() || !mag.is_finite() || szel <= 0.0 {
        return None;
    }
    let (ds, dm) = (
        szel.ceil() as usize + 2 * margo,
        mag.ceil() as usize + 2 * margo,
    );
    if ds.checked_mul(dm).is_none_or(|db| db > 64_000_000) {
        return None;
    }
    let mut mm = vec![0.0f32; ds * dm];
    for (index, sor) in ss.iter().enumerate() {
        let s2 = sor_szel(sor);
        let k = margo as f32 + sor_bal(b.igazitas(), f64::from(szel), f64::from(s2)) as f32;
        let a = margo as f32 + m.ascent() + index as f32 * sm;
        let eltolasok = [Some(0.0), (vastagitas > 0.0).then_some(vastagitas)];
        for (betu, id, x) in keszlet.sor(sor).0 {
            for eltolas in eltolasok.iter().flatten() {
                let kep = Glyph {
                    id,
                    scale: betu.scale(),
                    position: point(k + x + eltolas, a),
                };
                let Some(kv) = betu.outline_glyph(kep) else {
                    continue;
                };
                let h = kv.px_bounds();
                kv.draw(|gx, gy, fedett| {
                    let (px, py) = (h.min.x as i32 + gx as i32, h.min.y as i32 + gy as i32);
                    if (0..ds as i32).contains(&px) && (0..dm as i32).contains(&py) {
                        let hely = py as usize * ds + px as usize;
                        mm[hely] = mm[hely].max(fedett);
                    }
                });
            }
        }
        if b.alahuzott() && s2 > 0.0 {
            let fedett = |kezd: f32, hossz: f32, p: usize| {
                ((kezd + hossz).min(p as f32 + 1.0) - kezd.max(p as f32)).clamp(0.0, 1.0)
            };
            let (y0, vast) = (a + meret * al_le as f32, meret * al_vastag as f32);
            for py in y0.floor() as usize..((y0 + vast).ceil() as usize).min(dm) {
                for px in k.floor() as usize..((k + s2).ceil() as usize).min(ds) {
                    let hely = py * ds + px;
                    mm[hely] = mm[hely].max(fedett(k, s2, px) * fedett(y0, vast, py));
                }
            }
        }
    }
    Some((mm, ds, dm, szel, mag))
}
fn tagitas(m: &[f32], szel: usize, mag: usize, s: f32) -> Vec<f32> {
    let l = s.ceil() as i32;
    (0..mag as i32)
        .flat_map(|y| (0..szel as i32).map(move |x| (x, y)))
        .map(|(x, y)| {
            (-l..=l)
                .flat_map(|dy| (-l..=l).map(move |dx| (dx, dy)))
                .filter_map(|(dx, dy)| {
                    let (sx, sy, tav) = (x + dx, y + dy, ((dx * dx + dy * dy) as f32).sqrt());
                    (tav <= s + 1.0
                        && (0..szel as i32).contains(&sx)
                        && (0..mag as i32).contains(&sy))
                    .then(|| {
                        m[sy as usize * szel + sx as usize]
                            * (1.0 - (tav - s).max(0.0)).clamp(0.0, 1.0)
                    })
                })
                .fold(0.0f32, f32::max)
        })
        .collect()
}
fn szukites(m: &[f32], szel: usize, mag: usize, s: f32) -> Vec<f32> {
    let ford: Vec<f32> = m.iter().map(|e| 1.0 - e).collect();
    tagitas(&ford, szel, mag, s)
        .iter()
        .map(|e| 1.0 - e)
        .collect()
}
fn minta(m: &[f32], szel: usize, mag: usize, x: f32, y: f32) -> f32 {
    let e = |px: i32, py: i32| {
        if (0..szel as i32).contains(&px) && (0..mag as i32).contains(&py) {
            m[py as usize * szel + px as usize]
        } else {
            0.0
        }
    };
    let (x0, y0) = (x.floor() as i32, y.floor() as i32);
    let (fx, fy) = (x - x0 as f32, y - y0 as f32);
    e(x0, y0) * (1.0 - fx) * (1.0 - fy)
        + e(x0 + 1, y0) * fx * (1.0 - fy)
        + e(x0, y0 + 1) * (1.0 - fx) * fy
        + e(x0 + 1, y0 + 1) * fx * fy
}
fn szin(argb: u32) -> [f32; 3] {
    [16, 8, 0].map(|e| ((argb >> e) & 0xff) as f32)
}
fn blokk_rajzolasa(
    kep: &mut RgbImage,
    b: &SzovegBlokk,
    valasztott: &ValasztottBetu,
    korvonal_leptek: f32,
) {
    let (ks, km) = (kep.width() as f32, kep.height() as f32);
    let veges = |e: f64| {
        if e.is_finite() {
            e.clamp(0.0, 1.0)
        } else {
            0.0
        }
    };
    let alfa = veges(b.atlatszosag) as f32;
    let meret = (b.meret * km as f64).round();
    if b.tartalom.is_empty()
        || alfa <= 0.0
        || !(1.0..=8192.0).contains(&meret)
        || [b.x, b.y].iter().any(|e| !e.is_finite() || e.abs() > 10.0)
        || ![b.meret, b.forgatas].iter().all(|e| e.is_finite())
    {
        return;
    }
    let meret = meret as f32;
    // Körvonal képpontban (`_outline_px`), kívül a fele látszik.
    let vast = ((veges(b.korvonal_vastagsag) * 8.0).round() as f32 * korvonal_leptek).round();
    let csak = b.elrendezes & 0xff == 1;
    if csak && vast <= 0.0 {
        return;
    }
    let s = vast / 2.0;
    let margo = s.ceil() as usize + (meret * 0.4).ceil() as usize + 2;
    let Some((m, ds, dm, _, mag)) = fedettseg(b, valasztott, meret, margo) else {
        return;
    };
    let kv = if vast > 0.0 {
        let tg = tagitas(&m, ds, dm, s);
        if csak {
            let bel = szukites(&m, ds, dm, s);
            tg.iter()
                .zip(&bel)
                .map(|(k, bent)| (k - bent).clamp(0.0, 1.0))
                .collect()
        } else {
            tg
        }
    } else {
        vec![0.0; m.len()]
    };
    let (fs, ks2) = (szin(b.kitolto_argb), szin(b.korvonal_argb));
    // A mentett pont a doboz bal felső sarka, a felirat e körül fordul (#843).
    let pont = ((b.x as f32 * ks).round(), (b.y as f32 * km).round());
    let (sin, cos) = (b.forgatas.sin() as f32, b.forgatas.cos() as f32);
    // a ráhagyással együtt mintavételezett maszk elfordított befoglalója a ponthoz képest
    let r = margo as f64;
    let (x_min, y_min, x_max, y_max) =
        befoglalo((-r, -r, ds as f64 - r, dm as f64 - r), b.forgatas);
    let tart = |k: f32, tol: f64, ig: f64, m: f32| {
        let hatar = |v: f64| v.clamp(0.0, f64::from(m)) as i32;
        (
            hatar((f64::from(k) + tol).floor()),
            hatar((f64::from(k) + ig).ceil() + 1.0),
        )
    };
    let ((x0, x1), (y0, y1)) = (
        tart(pont.0, x_min, x_max, ks),
        tart(pont.1, y_min, y_max, km),
    );
    for py in y0..y1 {
        for px in x0..x1 {
            let (dx, dy) = (px as f32 - pont.0, py as f32 - pont.1);
            let mut hx = dx * cos + dy * sin;
            let hy = -dx * sin + dy * cos;
            if valasztott.szintetikus_dolt {
                // Soronként az alapvonalhoz mérve nyírás, nem a teljes magassághoz.
                let sorok = b.tartalom.matches('\n').count() as f32 + 1.0;
                let sor_mag = mag / sorok;
                hx -= (sor_mag - hy.rem_euclid(sor_mag)) * 0.18;
            }
            let (mx, my) = (hx + margo as f32, hy + margo as f32);
            let kf = minta(&kv, ds, dm, mx, my) * alfa;
            let ff = (!csak) as u8 as f32 * minta(&m, ds, dm, mx, my) * alfa;
            if kf <= 0.0 && ff <= 0.0 {
                continue;
            }
            for (pont, (k, f)) in kep
                .get_pixel_mut(px as u32, py as u32)
                .0
                .iter_mut()
                .zip(ks2.iter().zip(&fs))
            {
                let e = *pont as f32 * (1.0 - kf) + k * kf;
                *pont = (e * (1.0 - ff) + f * ff).round().clamp(0.0, 255.0) as u8;
            }
        }
    }
}
#[cfg(test)]
mod tesztek {
    use super::*;
    use image::Rgb;
    fn f() -> RgbImage {
        RgbImage::from_pixel(400, 300, Rgb([0, 0, 0]))
    }
    fn sp(k: &RgbImage) -> (f32, f32) {
        let (x, y, db) = k
            .enumerate_pixels()
            .filter(|(_, _, p)| p[0] > 128)
            .fold((0.0, 0.0, 0.0), |(x, y, db), (px, py, _)| {
                (x + px as f32, y + py as f32, db + 1.0)
            });
        (x / db, y / db)
    }
    fn rajz(tartalom: &str, betu: Option<(&'static [u8], bool, bool)>) -> RgbImage {
        let mut blokk = SzovegBlokk::uj(tartalom.to_owned(), 0.1, 0.1);
        blokk.meret = 0.3;
        felirat_rajzolas_betukkel(&f(), &[blokk], 1.0, &|_| {
            betu.map(|(bajtok, felkover, dolt)| ValasztottBetu {
                bajtok: BetuBajtok::Statikus(bajtok),
                subfont: 0,
                szintetikus_felkover: felkover,
                szintetikus_dolt: dolt,
            })
        })
    }
    fn festek(kep: &RgbImage) -> u64 {
        kep.pixels().map(|p| u64::from(p[0])).sum()
    }

    #[test]
    fn tdd815_a_feloldott_betuvel_rajzol_hibas_betunel_a_beepitettel() {
        let beepitett = rajz("III", None);
        assert!(rajz("III", Some((BETUK[5], false, false))) != beepitett);
        assert!(rajz("III", Some((b"nem betu", false, false))) == beepitett);
    }

    #[test]
    fn tdd815_a_hianyzo_stilus_potlasa() {
        let sima = rajz("III", Some((BETUK[0], false, false)));
        let felkover = rajz("III", Some((BETUK[0], true, false)));
        let dolt = rajz("III", Some((BETUK[0], false, true)));
        assert!(festek(&felkover) > festek(&sima) * 11 / 10, "nem vastagabb");
        assert!(dolt != sima, "nem dőlt");
    }

    #[test]
    fn tdd815_a_hianyzo_jel_a_beepitettbol_jon() {
        // az Open Sansban nincs nyíl: a helyén a Liberation Sans nyila, nem üres négyzet
        let nyil = rajz("\u{2192}", Some((BETUK[4], false, false)));
        let hianyzo = rajz("\u{e000}", Some((BETUK[4], false, false)));
        assert!(nyil != hianyzo && nyil != f(), "a nyíl helyén üres négyzet");
    }

    #[test]
    fn a_picasapy_merce_esetei_724() -> Result<(), String> {
        let kep_be = |nev: &str| {
            let ut = concat!(env!("CARGO_MANIFEST_DIR"), "/tests/szoveg_rajz/");
            image::open(format!("{ut}{nev}.png"))
                .map(|k| k.to_rgb8())
                .map_err(|h| format!("{nev}: {h}"))
        };
        let ut = concat!(env!("CARGO_MANIFEST_DIR"), "/tests/szoveg_rajz/");
        let h = kep_be("hatter")?;
        let sorok =
            std::fs::read_to_string(format!("{ut}esetek.tsv")).map_err(|h| h.to_string())?;
        for sor in sorok.lines().skip(1) {
            let m: Vec<&str> = sor.split('\t').collect();
            let n = |i: usize| m[i].parse::<f64>().map_err(|h| format!("{sor}: {h}"));
            let sz = |i: usize| {
                m[i].split(',').try_fold(0xffu32, |a, v| {
                    v.parse::<u32>()
                        .map(|v| (a << 8) | v)
                        .map_err(|h| format!("{sor}: {h}"))
                })
            };
            let mut b = SzovegBlokk::uj(m[1].replace("\\n", "\n"), n(2)?, n(3)?);
            (b.meret, b.forgatas, b.atlatszosag) = (n(4)? / 360.0, n(5)?, n(14)?);
            (b.kitolto_argb, b.korvonal_argb, b.korvonal_vastagsag) = (sz(6)?, sz(7)?, n(8)? / 8.0);
            b.suly = if m[10] == "1" { 700 } else { 400 };
            b.jelzok = ((m[11] == "1") as u32 * 0x8) | (m[12] == "1") as u32;
            b.elrendezes = ([0, 1, 2][match m[13] {
                "center" => 1,
                "right" => 2,
                _ => 0,
            }] << 8)
                | (m[9] != "1") as u32;
            let b = picasapy_helyere(b, h.dimensions())?;
            let kep = felirat_rajzolas(&h, &[b]);
            let v = kep_be(m[0])?;
            // Mérés a felirat befoglaló területén, nem a teljes felületen.
            let (mut x0, mut y0, mut x1, mut y1, mut d) = (u32::MAX, u32::MAX, 0, 0, 0usize);
            for (x, y, p) in kep.enumerate_pixels() {
                if p != h.get_pixel(x, y) || v.get_pixel(x, y) != h.get_pixel(x, y) {
                    (x0, y0, x1, y1) = (x0.min(x), y0.min(y), x1.max(x), y1.max(y));
                }
                d +=
                    (0..3).any(|c| (p[c] as i32 - v.get_pixel(x, y)[c] as i32).abs() > 64) as usize;
            }
            let t = ((x1 - x0 + 1) * (y1 - y0 + 1)) as usize;
            println!(
                "{} befoglalo={}x{} d={d}/{t} arany={:.4}",
                m[0],
                x1 - x0 + 1,
                y1 - y0 + 1,
                d as f32 / t as f32
            );
            // a sorköz az eredeti Picasáé (1 em, #843), a PicasaPy-é 0,98 em: a többsoros
            // mércén a második sor egy képponttal lejjebb áll, ott 8% a határ
            let hatar = if m[1].contains("\\n") { 8 } else { 5 };
            assert!(d * 100 <= t * hatar, "{} d={d}/{t}", m[0]);
        }
        Ok(())
    }
    /// A PicasaPy az `x`, `y` pontot álló feliratnál az igazítás horgonyának, elforgatva a
    /// befoglaló bal felső sarkának veszi; nálunk (#843) a doboz bal felső sarka. A két rajz
    /// összevetéséhez a pont átszámítva kerül a rajzolóba, a doboz a PicasaPy helyén áll.
    fn picasapy_helyere(b: SzovegBlokk, (ks, km): (u32, u32)) -> Result<SzovegBlokk, String> {
        let (ks, km) = (f64::from(ks), f64::from(km));
        let betu = beepitett_betu(b.rajzolt_betutipus(), b.felkover(), b.dolt());
        let meret = (b.meret * km).round() as f32;
        let (_, _, _, szel, mag) = fedettseg(&b, &betu, meret, 40).ok_or("nincs maszk")?;
        let (szel, mag) = (f64::from(szel), f64::from(mag));
        let (hx, hy) = (b.x * ks, b.y * km);
        let (x, y) = if b.forgatas == 0.0 {
            (hx - [0.0, szel / 2.0, szel][b.igazitas() as usize % 3], hy)
        } else {
            let (x0, y0, _, _) = befoglalo((0.0, 0.0, szel, mag), b.forgatas);
            (hx - x0, hy - y0)
        };
        Ok(SzovegBlokk {
            x: x / ks,
            y: y / km,
            ..b
        })
    }
    /// A legnagyobb és a legkisebb érték különbsége; üres sornál nulla.
    fn kiterjedes(ertekek: impl Iterator<Item = u32> + Clone) -> u32 {
        let min = ertekek.clone().min().unwrap_or(0);
        ertekek.max().unwrap_or(0) - min
    }
    #[test]
    fn forgatott_felirat_fuggolegesen_all_724() {
        let mut b = SzovegBlokk::uj("Felirat".to_owned(), 0.4, 0.1);
        b.forgatas = std::f64::consts::FRAC_PI_2;
        b.kitolto_argb = 0xffff_0000;
        let kep = felirat_rajzolas(&f(), &[b]);
        let p: Vec<(u32, u32)> = kep
            .enumerate_pixels()
            .filter(|(_, _, p)| p[0] > 128)
            .map(|(x, y, _)| (x, y))
            .collect();
        let szel = kiterjedes(p.iter().map(|p| p.0));
        let mag = kiterjedes(p.iter().map(|p| p.1));
        assert!(mag > szel, "szel={szel} mag={mag}");
        let kk: Vec<RgbImage> = [0, 1, 2]
            .iter()
            .map(|i| {
                let mut b = SzovegBlokk::uj("Felirat".to_owned(), 0.3, 0.3);
                (b.meret, b.forgatas, b.elrendezes) = (48.0 / 360.0, 0.5, i << 8);
                felirat_rajzolas(&f(), &[b])
            })
            .collect();
        let (x0, y0) = sp(&kk[0]);
        for kep in &kk[1..] {
            let (x, y) = sp(kep);
            assert!(
                (x - x0).abs() < 3.0 && (y - y0).abs() < 3.0,
                "{x},{y} vs {x0},{y0}"
            );
        }
    }
    #[test]
    fn a_korvonal_leptek_csak_a_korvonalat_szelesiti_814() {
        let mut b = SzovegBlokk::uj("Felirat".to_owned(), 0.2, 0.2);
        (b.meret, b.korvonal_vastagsag, b.korvonal_argb) = (48.0 / 360.0, 1.0, 0xffff_0000);
        b.kitolto_argb = 0xff00_ff00;
        let blokkok = [b];
        let egyszeres = felirat_rajzolas(&f(), &blokkok);
        assert_eq!(felirat_rajzolas_leptekkel(&f(), &blokkok, 1.0), egyszeres);
        let db = |k: &RgbImage, c: usize| k.pixels().filter(|p| p[c] > 128).count();
        let dupla = felirat_rajzolas_leptekkel(&f(), &blokkok, 2.0);
        assert!(db(&dupla, 0) > db(&egyszeres, 0) * 3 / 2, "körvonal");
        assert_eq!(db(&dupla, 1), db(&egyszeres, 1), "kitöltés");
    }
    #[test]
    fn hibas_bemenet_nem_rajzol_724() {
        for (meret, x, y, forg) in [
            (f64::INFINITY, 0.1, 0.1, 0.0),
            (f64::NAN, 0.1, 0.1, 0.0),
            (1e30, 0.1, 0.1, 0.0),
            (0.1, f64::NAN, 0.1, 0.0),
            (0.1, 0.1, f64::INFINITY, 0.0),
            (0.1, 0.1, 0.1, f64::NAN),
            (-1.0, 0.1, 0.1, 0.0),
        ] {
            let mut b = SzovegBlokk::uj("Felirat".to_owned(), x, y);
            (b.meret, b.forgatas) = (meret, forg);
            assert_eq!(felirat_rajzolas(&f(), &[b]), f());
        }
        let mut b = SzovegBlokk::uj("Felirat".to_owned(), 0.1, 0.1);
        b.atlatszosag = f64::NAN;
        assert_eq!(felirat_rajzolas(&f(), &[b]), f());
        // Open Sans betűvel rajzol, az alfabájt nem számít: a várt kép az
        // alfabájtban eltérő, egyébként azonos blokk képe.
        let mut b = SzovegBlokk::uj("Felirat".to_owned(), 0.1, 0.1);
        b.betutipus = "Open Sans".to_owned();
        b.kitolto_argb = 0x00ff_0000;
        let mut vart = b.clone();
        vart.kitolto_argb = 0xffff_0000;
        assert_eq!(
            felirat_rajzolas(&f(), &[b]),
            felirat_rajzolas(&f(), &[vart])
        );
    }
}
