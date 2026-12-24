//! A kijelölt felirat alsó rétege és forgatófogantyúja (#725) a PicasaPy
//! `PhotoViewerPhotoArea.qml` rajza szerint. A felület szoftveres
//! megjelenítője nem forgat, ezért az elforgatott elemek képként készülnek.
//! A csomag nem végez lemezműveletet.

use crate::szoveg_keret::{kijeloles_fedes, KIJELOLES};
use image::{Rgba, RgbaImage};

/// A fogantyú 180 képpontos rétege, egy-egy képpont ráhagyással.
const FOGANTYU_OLDAL: u32 = 182;
const KORONG_SUGAR: f64 = 66.0;
const MAX_OLDAL: f64 = 4096.0;
const KORONG_SZIN: [f64; 3] = [85.0, 90.0, 100.0];
const VILAGOS: [f64; 3] = [245.0, 247.0, 250.0];
const FEHER: [f64; 3] = [255.0, 255.0, 255.0];
const NARANCS: [f64; 3] = [240.0, 90.0, 30.0];
const ARNYEK: [f64; 3] = [0.0, 0.0, 0.0];

/// Előszorzott alfájú képpont, amelyre rétegek festhetők.
#[derive(Clone, Copy, Default)]
struct Pont([f64; 4]);

impl Pont {
    fn ra(self, szin: [f64; 3], fedes: f64) -> Self {
        let a = fedes.clamp(0.0, 1.0);
        let marad = 1.0 - a;
        let p = self.0;
        Self([
            szin[0] * a + p[0] * marad,
            szin[1] * a + p[1] * marad,
            szin[2] * a + p[2] * marad,
            a + p[3] * marad,
        ])
    }

    fn rgba(self) -> Rgba<u8> {
        let [r, g, b, a] = self.0;
        let bajt = |c: f64| c.round().clamp(0.0, 255.0) as u8;
        if a <= 0.0 {
            Rgba([0, 0, 0, 0])
        } else {
            Rgba([bajt(r / a), bajt(g / a), bajt(b / a), bajt(a * 255.0)])
        }
    }
}

/// Egy `fel_vastag` félszélességű vonalszakasz fedése a pontban.
fn vonal(p: (f64, f64), a: (f64, f64), b: (f64, f64), fel_vastag: f64) -> f64 {
    let (dx, dy) = (b.0 - a.0, b.1 - a.1);
    let t = (((p.0 - a.0) * dx + (p.1 - a.1) * dy) / (dx * dx + dy * dy)).clamp(0.0, 1.0);
    let tav = (p.0 - a.0 - t * dx).hypot(p.1 - a.1 - t * dy);
    (fel_vastag + 0.5 - tav).clamp(0.0, 1.0)
}

/// A forgatókorong: áttetsző tárcsa 24 osztással, mindig álló helyzetben.
fn korong(mut pont: Pont, dx: f64, dy: f64) -> Pont {
    let r = dx.hypot(dy);
    pont = pont.ra(KORONG_SZIN, 0.75 * (KORONG_SUGAR + 0.5 - r).clamp(0.0, 1.0));
    if !(49.0..=57.0).contains(&r) {
        return pont;
    }
    let fedes = (0..24)
        .map(|i| {
            let (s, c) = (f64::from(i) * std::f64::consts::TAU / 24.0).sin_cos();
            vonal((dx, dy), (c * 50.0, s * 50.0), (c * 56.0, s * 56.0), 0.5)
        })
        .fold(0.0_f64, f64::max);
    pont.ra(VILAGOS, fedes)
}

/// A kijelölés rétege a felirat alatt: kék keret 6 képponttal a `szel` x `mag`
/// szöveg körül (a felirattal fordul), rajta az álló forgatókorong. A kép
/// közepe a felirat közepe.
pub fn szoveg_kijeloles(szel: f64, mag: f64, forgatas: f64) -> RgbaImage {
    // egész méret: a kép oldalának párossága így követi a dobozét, és a
    // vonal egy képpontsorra esik
    let (szel, mag) = (szel.round().max(0.0), mag.round().max(0.0));
    let (sin, cos) = forgatas.sin_cos();
    // a korong kétképpontos lépésben bővít, hogy a közép a rácson ne mozduljon
    let oldal = |v: f64| {
        let n = ((v - 1e-3).ceil() + 2.0).clamp(1.0, MAX_OLDAL) as u32;
        n + FOGANTYU_OLDAL.saturating_sub(n).div_ceil(2) * 2
    };
    let (bovitett_szel, bovitett_mag) = (szel + 12.0, mag + 12.0);
    let w = oldal(bovitett_szel * cos.abs() + bovitett_mag * sin.abs());
    let h = oldal(bovitett_szel * sin.abs() + bovitett_mag * cos.abs());
    RgbaImage::from_fn(w, h, |x, y| {
        let dx = f64::from(x) + 0.5 - f64::from(w) / 2.0;
        let dy = f64::from(y) + 0.5 - f64::from(h) / 2.0;
        let (u, v) = (dx * cos + dy * sin, dy * cos - dx * sin);
        let keret = Pont::default().ra(KIJELOLES, kijeloles_fedes(u, v, szel, mag));
        korong(keret, dx, dy).rgba()
    })
}

/// A forgatófogantyú a felirat közepe köré: rövid vonal, nyílhegy, fehér gomb
/// narancs közepű ponttal, 81 képpontra a középtől a `forgatas` irányában.
pub fn szoveg_fogantyu(forgatas: f64) -> RgbaImage {
    let (sin, cos) = forgatas.sin_cos();
    let kozep = f64::from(FOGANTYU_OLDAL) / 2.0;
    RgbaImage::from_fn(FOGANTYU_OLDAL, FOGANTYU_OLDAL, |x, y| {
        let dx = f64::from(x) + 0.5 - kozep;
        let dy = f64::from(y) + 0.5 - kozep;
        let (u, v) = (dx * cos + dy * sin, dy * cos - dx * sin);
        if !(56.0..=90.0).contains(&u) || v.abs() > 10.0 {
            return Rgba([0, 0, 0, 0]);
        }
        // a nyílhegy három oldalától mért előjeles távolság
        let ferde = (-(u - 58.0) * 0.6 + v.abs() * 0.8).max(u - 66.0);
        let gomb = (u - 81.0).hypot(v);
        let arnyek = (u - 82.0).hypot(v - 1.0);
        Pont::default()
            .ra(VILAGOS, vonal((u, v), (66.0, 0.0), (76.5, 0.0), 0.75))
            .ra(VILAGOS, 0.5 - ferde)
            .ra(ARNYEK, 0.38 * ((4.75 + 1.5 - arnyek) / 3.0).clamp(0.0, 1.0))
            .ra(VILAGOS, 4.75 + 0.5 - gomb)
            .ra(FEHER, 1.0 - (gomb - 4.75).abs())
            .ra(NARANCS, 2.1 + 0.5 - gomb)
            .rgba()
    })
}

#[cfg(test)]
mod tesztek {
    use super::*;

    #[test]
    fn tdd725_a_fogantyu_narancs_pontja_a_forgatassal_egyutt_fordul() {
        let allo = szoveg_fogantyu(0.0);
        assert_eq!(allo.get_pixel(172, 91).0, [240, 90, 30, 255]);
        let fordult = szoveg_fogantyu(std::f64::consts::FRAC_PI_2);
        assert_eq!(fordult.get_pixel(90, 172).0, [240, 90, 30, 255]);
        assert_eq!(fordult.get_pixel(172, 91).0[3], 0);
    }

    #[test]
    fn tdd725_a_kijeloles_egy_keppontos_vonala_forgatva_is_eles() {
        // 251,00003 és az `f32` derékszög: egyik sem kenheti két sorba a vonalat
        // a vizsgált oszlop és a kihagyott sorok a korongot elkerülik
        let esetek = [
            (0.0, 80, 0),
            (f64::from(std::f32::consts::FRAC_PI_2), 30, 70),
        ];
        for (forgatas, balra, kihagyva) in esetek {
            let kep = szoveg_kijeloles(251.000_03, 76.0, forgatas);
            let (w, h) = kep.dimensions();
            assert_eq!(kep.get_pixel(w / 2, h / 2).0, [85, 90, 100, 191]);
            let oszlop: Vec<[u8; 4]> = (0..h / 2 - kihagyva)
                .map(|y| kep.get_pixel(w / 2 - balra, y).0)
                .collect();
            let kek = oszlop.iter().filter(|p| **p == [74, 144, 226, 255]).count();
            let felig = oszlop.iter().filter(|p| p[3] > 0 && p[3] < 255).count();
            assert_eq!((kek, felig), (1, 0), "{forgatas}");
        }
    }
}
