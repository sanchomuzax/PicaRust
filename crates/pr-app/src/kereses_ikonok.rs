//! A keresősáv saját rajzú ikonjai (#355).
//!
//! A szoftveres megjelenítő egyetlen betűkészletből rajzol, tartalék nélkül (az Open Sansban
//! például nincs csillag), ezért az ikonok nem betűjelek. Fehér maszkok; a színt a felület adja.

use slint::{Image, Rgba8Pixel, SharedPixelBuffer};

/// A 14 képpontos ikonok és a 12 képpontos nagyító mérete.
const OLDAL: u32 = 14;
const NAGYITO_OLDAL: u32 = 12;
/// Képpontonként ennyiszer ennyi minta adja az élsimítást.
const MINTA: u32 = 4;

/// Az alakzatot a 0..1 oldalú négyzeten kérdezi le, és a fedettséget az alfába írja.
fn maszk(oldal: u32, benne: impl Fn(f32, f32) -> bool) -> Image {
    let mut puffer = SharedPixelBuffer::<Rgba8Pixel>::new(oldal, oldal);
    let finomsag = (oldal * MINTA) as f32;
    for (index, pont) in puffer.make_mut_slice().iter_mut().enumerate() {
        let (x, y) = (index as u32 % oldal, index as u32 / oldal);
        let talalat = (0..MINTA * MINTA)
            .filter(|minta| {
                let bal = (x * MINTA + minta % MINTA) as f32 + 0.5;
                let fent = (y * MINTA + minta / MINTA) as f32 + 0.5;
                benne(bal / finomsag, fent / finomsag)
            })
            .count() as u32;
        let alfa = (talalat * u32::from(u8::MAX) / (MINTA * MINTA)) as u8;
        *pont = Rgba8Pixel {
            r: u8::MAX,
            g: u8::MAX,
            b: u8::MAX,
            a: alfa,
        };
    }
    Image::from_rgba8(puffer)
}

fn tavolsag(x: f32, y: f32, kozep_x: f32, kozep_y: f32) -> f32 {
    (x - kozep_x).hypot(y - kozep_y)
}

/// Páros-páratlan szabály: a pont a sokszögön belül van-e.
fn sokszogben(sarkok: &[(f32, f32)], x: f32, y: f32) -> bool {
    let elozok = sarkok.iter().cycle().skip(sarkok.len().saturating_sub(1));
    sarkok
        .iter()
        .zip(elozok)
        .filter(|((ax, ay), (bx, by))| {
            (*ay > y) != (*by > y) && x < (bx - ax) * (y - ay) / (by - ay) + ax
        })
        .count()
        % 2
        == 1
}

pub(super) fn csillag() -> Image {
    let sarkok: Vec<(f32, f32)> = (0..10_u8)
        .map(|i| {
            let sugar = if i % 2 == 0 { 0.52 } else { 0.22 };
            let szog = f32::from(i) * std::f32::consts::PI / 5.0 - std::f32::consts::FRAC_PI_2;
            (0.5 + sugar * szog.cos(), 0.53 + sugar * szog.sin())
        })
        .collect();
    maszk(OLDAL, |x, y| sokszogben(&sarkok, x, y))
}

pub(super) fn arc() -> Image {
    maszk(OLDAL, |x, y| {
        let kozeptol = tavolsag(x, y, 0.5, 0.5);
        let korvonal = (0.40..=0.49).contains(&kozeptol);
        let szem = tavolsag(x, y, 0.35, 0.39) <= 0.08 || tavolsag(x, y, 0.65, 0.39) <= 0.08;
        let szaj = (0.20..=0.29).contains(&kozeptol) && y > 0.58;
        korvonal || szem || szaj
    })
}

pub(super) fn video() -> Image {
    let haromszog = [(0.22, 0.12), (0.90, 0.50), (0.22, 0.88)];
    maszk(OLDAL, |x, y| sokszogben(&haromszog, x, y))
}

pub(super) fn helyadat() -> Image {
    let csucs = [(0.2, 0.5125), (0.8, 0.5125), (0.5, 0.96875)];
    let kor_y = (8.2 - (5.4_f32.powi(2) - 4.8_f32.powi(2)).sqrt()) / 16.0;
    maszk(16, |x, y| {
        let px = x * 16.0;
        let py = y * 16.0;
        (tavolsag(px, py, 8.0, kor_y * 16.0) <= 5.4 && py <= 8.2) || sokszogben(&csucs, x, y)
    })
}

pub(crate) fn nagyito() -> Image {
    let nyel = [(0.56, 0.68), (0.68, 0.56), (0.97, 0.85), (0.85, 0.97)];
    maszk(NAGYITO_OLDAL, |x, y| {
        (0.25..=0.38).contains(&tavolsag(x, y, 0.40, 0.40)) || sokszogben(&nyel, x, y)
    })
}
