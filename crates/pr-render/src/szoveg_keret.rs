//! A Szöveg eszköz szerkesztőkerete (#751) a PicasaPy
//! `PhotoViewerTextInput.qml` rajza szerint: háromsávos, lekerekített keret a
//! szövegdoboz körül, a dobozzal együtt forgatva. A csomag nem végez
//! lemezműveletet.

use image::{Rgba, RgbaImage};

/// A keret külső széle ennyivel van a szövegdoboz körül.
const RAHAGYAS: f64 = 32.0;
const SUGAR: f64 = 22.0;
const SOTET: [f64; 3] = [45.0, 45.0, 45.0];
const SZURKE: [f64; 3] = [172.0, 172.0, 172.0];
pub(crate) const KIJELOLES: [f64; 3] = [74.0, 144.0, 226.0];
const MAX_OLDAL: f64 = 4096.0;

/// Előjeles távolság egy origó közepű, lekerekített téglalaptól (belül negatív).
fn tavolsag(u: f64, v: f64, fel_szel: f64, fel_mag: f64, sugar: f64) -> f64 {
    let r = sugar.min(fel_szel).min(fel_mag).max(0.0);
    let qx = u.abs() - (fel_szel - r);
    let qy = v.abs() - (fel_mag - r);
    qx.max(0.0).hypot(qy.max(0.0)) + qx.max(qy).min(0.0) - r
}

/// A `melyseg` képpontnál kezdődő sáv átmenete (0 előtte, 1 utána).
fn atmenet(melyseg: f64, hatar: f64) -> f64 {
    (melyseg - hatar + 0.5).clamp(0.0, 1.0)
}

/// A keret színe és fedése a doboz saját (elforgatás előtti) koordinátájában.
fn keret_pont(u: f64, v: f64, szel: f64, mag: f64) -> ([f64; 3], f64) {
    let fel_szel = szel.max(0.0) / 2.0 + RAHAGYAS;
    let fel_mag = mag.max(0.0) / 2.0 + RAHAGYAS;
    let melyseg = -tavolsag(u, v, fel_szel, fel_mag, SUGAR);
    let fedes = atmenet(melyseg, 0.0) * (1.0 - atmenet(melyseg, 14.0));
    let (t1, t2) = (atmenet(melyseg, 3.0), atmenet(melyseg, 11.0));
    let mut szin = [0.0; 3];
    for (i, c) in szin.iter_mut().enumerate() {
        *c = SOTET[i] * (1.0 - t1) + SZURKE[i] * t1 * (1.0 - t2) + SOTET[i] * t2;
    }
    (szin, fedes)
}

/// Az egyképpontos kék kijelölőkeret fedése, 6 képponttal a doboz körül.
pub(crate) fn kijeloles_fedes(u: f64, v: f64, szel: f64, mag: f64) -> f64 {
    let m = -tavolsag(u, v, szel / 2.0 + 6.0, mag / 2.0 + 6.0, 0.0);
    atmenet(m, 0.0) * (1.0 - atmenet(m, 1.0))
}

/// A keret képe; a közepe a szövegdoboz közepe. `szel` és `mag` a szövegdoboz
/// mérete, `forgatas` radián, `kijelolo` a kijelölés egyképpontos kék kerete.
pub fn szoveg_keret(szel: f64, mag: f64, forgatas: f64, kijelolo: bool) -> RgbaImage {
    let (sin, cos) = forgatas.sin_cos();
    let (kulso_szel, kulso_mag) = (
        szel.max(0.0) + 2.0 * RAHAGYAS,
        mag.max(0.0) + 2.0 * RAHAGYAS,
    );
    // az ezredképpontnyi levonás a nem pontos derékszög (`f32`) miatt kell
    let oldal = |v: f64| ((v - 1e-3).ceil() + 2.0).clamp(1.0, MAX_OLDAL) as u32;
    let kep_szel = oldal(kulso_szel * cos.abs() + kulso_mag * sin.abs());
    let kep_mag = oldal(kulso_szel * sin.abs() + kulso_mag * cos.abs());
    RgbaImage::from_fn(kep_szel, kep_mag, |x, y| {
        let dx = f64::from(x) + 0.5 - f64::from(kep_szel) / 2.0;
        let dy = f64::from(y) + 0.5 - f64::from(kep_mag) / 2.0;
        let (u, v) = (dx * cos + dy * sin, dy * cos - dx * sin);
        let (mut szin, mut alfa) = keret_pont(u, v, szel, mag);
        if kijelolo && alfa <= 0.0 {
            alfa = kijeloles_fedes(u, v, szel, mag);
            szin = KIJELOLES;
        }
        let bajt = |c: f64| c.round().clamp(0.0, 255.0) as u8;
        Rgba([
            bajt(szin[0]),
            bajt(szin[1]),
            bajt(szin[2]),
            bajt(alfa * 255.0),
        ])
    })
}

#[cfg(test)]
mod tesztek {
    use super::*;

    #[test]
    fn tdd751_a_keret_harom_savja_a_picasapy_szerint() {
        // a PicasaPy-n mért 171x69-es doboz: a keret 235x133
        let kep = szoveg_keret(171.0, 69.0, 0.0, false);
        assert_eq!(kep.dimensions(), (237, 135));
        let sor = 67;
        for (x, vart) in [(2, 45), (5, 172), (10, 172), (13, 45)] {
            assert_eq!(kep.get_pixel(x, sor).0, [vart, vart, vart, 255], "{x}");
        }
        assert_eq!(kep.get_pixel(0, sor).0[3], 0, "a kereten kívül");
        assert_eq!(kep.get_pixel(17, sor).0[3], 0, "a kereten belül");
        assert_eq!(kep.get_pixel(1, 1).0[3], 0, "lekerekített sarok");
    }

    #[test]
    fn tdd751_a_forgatott_keret_a_dobozzal_fordul() {
        let kep = szoveg_keret(171.0, 69.0, std::f64::consts::FRAC_PI_2, true);
        assert_eq!(kep.dimensions(), (135, 237));
        assert_eq!(kep.get_pixel(67, 2).0, [45, 45, 45, 255]);
        // a kék keret 6 képponttal a doboz körül
        let kek = kep
            .pixels()
            .filter(|p| p.0[2] == 226 && p.0[3] > 127)
            .count();
        assert!(kek > 300, "{kek}");
    }
}
