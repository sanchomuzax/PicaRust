//! A Nézet menü megjelenítési módjai.
//!
//! Ezek csak a képernyőre hatnak: a mentett kép és a fájl nem változik.
//! A függvény képet kap és képet ad, lemezhez nem nyúl.

use image::{Rgb, RgbImage};

/// A megjelenítési módok, a PicasaPy azonosítóival.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MegjelenitesiMod {
    Normal,
    Automatikus,
    TizenhatBites,
    FeketeFeher,
    Lcd,
    LinearisGamma,
    MacGamma,
    Tulcsordulas,
    Projektor,
    Szepia,
}

impl MegjelenitesiMod {
    /// Minden mód, az elvárásfájl sorrendjében (a menü sorrendje a `menusor_tabla.rs`-ben áll).
    pub const OSSZES: [Self; 10] = [
        Self::Normal,
        Self::Automatikus,
        Self::TizenhatBites,
        Self::FeketeFeher,
        Self::Lcd,
        Self::LinearisGamma,
        Self::MacGamma,
        Self::Tulcsordulas,
        Self::Projektor,
        Self::Szepia,
    ];

    /// A PicasaPy azonosítója.
    pub fn azonosito(self) -> &'static str {
        match self {
            Self::Normal => "normal",
            Self::Automatikus => "auto",
            Self::TizenhatBites => "dither16",
            Self::FeketeFeher => "bw",
            Self::Lcd => "lcd",
            Self::LinearisGamma => "linear",
            Self::MacGamma => "mac",
            Self::Tulcsordulas => "overflow",
            Self::Projektor => "projector",
            Self::Szepia => "sepia",
        }
    }

    /// Mód a PicasaPy azonosítójából, ismeretlenre nincs érték.
    pub fn azonositobol(azonosito: &str) -> Option<Self> {
        Self::OSSZES
            .into_iter()
            .find(|mod_| mod_.azonosito() == azonosito)
    }

    /// Módosít-e képpontot ez a mód.
    pub fn keppontot_modosit(self) -> bool {
        !matches!(self, Self::Normal | Self::Automatikus)
    }
}

const TULCSORDULAS_JELOLO: [u8; 3] = [255, 127, 127];
const LCD_SZORZO: u32 = 246;
const PROJEKTOR_SZORZO: u32 = 220;
const SZEPIA_VILAGOSITO: u32 = 218;
const SZEPIA_KEVERO: [u32; 3] = [0x9b, 0x7d, 0x63];
const SZEMCSE_MAG: u32 = 0x80ae_2d6c;

const MAC_GAMMA_TABLA: [u8; 256] = [
    0, 5, 9, 11, 14, 16, 19, 21, 23, 25, 27, 29, 30, 32, 34, 36, 37, 39, 40, 42, 44, 45, 47, 48,
    49, 51, 52, 54, 55, 56, 58, 59, 60, 62, 63, 64, 66, 67, 68, 69, 71, 72, 73, 74, 75, 77, 78, 79,
    80, 81, 82, 84, 85, 86, 87, 88, 89, 90, 91, 92, 94, 95, 96, 97, 98, 99, 100, 101, 102, 103,
    104, 105, 106, 107, 108, 109, 110, 111, 112, 113, 114, 115, 116, 117, 118, 119, 120, 121, 122,
    123, 124, 125, 126, 127, 128, 129, 129, 130, 131, 132, 133, 134, 135, 136, 137, 138, 139, 140,
    140, 141, 142, 143, 144, 145, 146, 147, 148, 149, 149, 150, 151, 152, 153, 154, 155, 155, 156,
    157, 158, 159, 160, 161, 161, 162, 163, 164, 165, 166, 166, 167, 168, 169, 170, 171, 171, 172,
    173, 174, 175, 176, 176, 177, 178, 179, 180, 180, 181, 182, 183, 184, 184, 185, 186, 187, 188,
    188, 189, 190, 191, 192, 192, 193, 194, 195, 195, 196, 197, 198, 199, 199, 200, 201, 202, 202,
    203, 204, 205, 205, 206, 207, 208, 208, 209, 210, 211, 211, 212, 213, 214, 214, 215, 216, 217,
    217, 218, 219, 220, 220, 221, 222, 223, 223, 224, 225, 225, 226, 227, 228, 228, 229, 230, 231,
    231, 232, 233, 233, 234, 235, 236, 236, 237, 238, 238, 239, 240, 241, 241, 242, 243, 243, 244,
    245, 245, 246, 247, 248, 248, 249, 250, 250, 251, 252, 252, 253, 254, 255,
];

const LINEARIS_GAMMA_TABLA: [u8; 256] = [
    0, 21, 28, 34, 39, 43, 46, 50, 53, 56, 59, 61, 64, 66, 68, 70, 72, 74, 76, 78, 80, 82, 84, 85,
    87, 89, 90, 92, 93, 95, 96, 98, 99, 101, 102, 103, 105, 106, 107, 109, 110, 111, 112, 114, 115,
    116, 117, 118, 119, 120, 122, 123, 124, 125, 126, 127, 128, 129, 130, 131, 132, 133, 134, 135,
    136, 137, 138, 139, 140, 141, 142, 143, 144, 144, 145, 146, 147, 148, 149, 150, 151, 151, 152,
    153, 154, 155, 156, 156, 157, 158, 159, 160, 160, 161, 162, 163, 164, 164, 165, 166, 167, 167,
    168, 169, 170, 170, 171, 172, 173, 173, 174, 175, 175, 176, 177, 178, 178, 179, 180, 180, 181,
    182, 182, 183, 184, 184, 185, 186, 186, 187, 188, 188, 189, 190, 190, 191, 192, 192, 193, 194,
    194, 195, 195, 196, 197, 197, 198, 199, 199, 200, 200, 201, 202, 202, 203, 203, 204, 205, 205,
    206, 206, 207, 207, 208, 209, 209, 210, 210, 211, 212, 212, 213, 213, 214, 214, 215, 215, 216,
    217, 217, 218, 218, 219, 219, 220, 220, 221, 221, 222, 223, 223, 224, 224, 225, 225, 226, 226,
    227, 227, 228, 228, 229, 229, 230, 230, 231, 231, 232, 232, 233, 233, 234, 234, 235, 235, 236,
    236, 237, 237, 238, 238, 239, 239, 240, 240, 241, 241, 242, 242, 243, 243, 244, 244, 245, 245,
    246, 246, 247, 247, 248, 248, 249, 249, 249, 250, 250, 251, 251, 252, 252, 253, 253, 254, 254,
    255, 255,
];

fn fenyesseg(keppont: [u8; 3]) -> u32 {
    (77 * u32::from(keppont[0]) + 151 * u32::from(keppont[1]) + 28 * u32::from(keppont[2])) >> 8
}

fn szepia_keppont(keppont: [u8; 3]) -> [u8; 3] {
    let y = fenyesseg(keppont);
    let v1 = 255 - (((255 - y) * SZEPIA_VILAGOSITO) >> 8);
    let maszk = if v1 >= 128 { 0xff } else { 0 };
    let v2 = (v1 ^ maszk) * 2;
    let mut ki = [0u8; 3];
    for (hely, kevero) in ki.iter_mut().zip(SZEPIA_KEVERO) {
        *hely = (((v2 * (kevero ^ maszk)) >> 8) ^ maszk) as u8;
    }
    ki
}

struct Szemcse {
    allapot: [u32; 624],
    hely: usize,
}

impl Szemcse {
    fn uj() -> Self {
        let mut allapot = [0u32; 624];
        allapot[0] = SZEMCSE_MAG;
        for hely in 1..624 {
            let elozo = allapot[hely - 1];
            allapot[hely] = 0x0019_660d_u32
                .wrapping_mul(elozo ^ (elozo >> 30))
                .wrapping_add(hely as u32);
        }
        Self { allapot, hely: 624 }
    }

    fn ujratolt(&mut self) {
        for hely in 0..624 {
            let kovetkezo = if hely + 1 == 624 { 0 } else { hely + 1 };
            let tavoli = if hely + 397 >= 624 {
                hely + 397 - 624
            } else {
                hely + 397
            };
            let osszefuzes =
                (self.allapot[hely] & 0x8000_0000) | (self.allapot[kovetkezo] & 0x7fff_ffff);
            let mut ertek = self.allapot[tavoli] ^ (osszefuzes >> 1);
            if osszefuzes & 1 == 1 {
                ertek ^= 0x9908_b0df;
            }
            self.allapot[hely] = ertek;
        }
        self.hely = 0;
    }

    fn kovetkezo(&mut self) -> u32 {
        if self.hely == 624 {
            self.ujratolt();
        }
        let mut ertek = self.allapot[self.hely];
        self.hely += 1;
        ertek ^= ertek >> 11;
        ertek ^= (ertek & 0xff3a_58ad) << 7;
        ertek ^= (ertek & 0xffff_df8c) << 15;
        ertek ^= ertek >> 18;
        ertek
    }
}

/// A mód alkalmazása a megjelenítendő képre. A bemenet nem változik.
pub fn alkalmaz(kep: &RgbImage, mod_: MegjelenitesiMod) -> RgbImage {
    match mod_ {
        MegjelenitesiMod::Normal | MegjelenitesiMod::Automatikus => kep.clone(),
        MegjelenitesiMod::TizenhatBites => {
            let mut szemcse = Szemcse::uj();
            RgbImage::from_fn(kep.width(), kep.height(), |x, y| {
                let keppont = kep.get_pixel(x, y).0;
                let szo = szemcse.kovetkezo();
                Rgb([
                    keppont[0].saturating_add(((szo >> 16) & 0x07) as u8),
                    keppont[1].saturating_add(((szo >> 8) & 0x03) as u8),
                    keppont[2].saturating_add((szo & 0x07) as u8),
                ])
            })
        }
        MegjelenitesiMod::FeketeFeher => RgbImage::from_fn(kep.width(), kep.height(), |x, y| {
            let y = fenyesseg(kep.get_pixel(x, y).0) as u8;
            Rgb([y, y, y])
        }),
        MegjelenitesiMod::Lcd => sotetit(kep, LCD_SZORZO),
        MegjelenitesiMod::Projektor => sotetit(kep, PROJEKTOR_SZORZO),
        MegjelenitesiMod::LinearisGamma => tablat_alkalmaz(kep, &LINEARIS_GAMMA_TABLA),
        MegjelenitesiMod::MacGamma => tablat_alkalmaz(kep, &MAC_GAMMA_TABLA),
        MegjelenitesiMod::Tulcsordulas => RgbImage::from_fn(kep.width(), kep.height(), |x, y| {
            let keppont = kep.get_pixel(x, y).0;
            if keppont == [255, 255, 255] {
                Rgb(TULCSORDULAS_JELOLO)
            } else {
                Rgb(keppont)
            }
        }),
        MegjelenitesiMod::Szepia => RgbImage::from_fn(kep.width(), kep.height(), |x, y| {
            Rgb(szepia_keppont(kep.get_pixel(x, y).0))
        }),
    }
}

fn sotetit(kep: &RgbImage, szorzo: u32) -> RgbImage {
    let mut tabla = [0u8; 256];
    for (hely, ertek) in tabla.iter_mut().enumerate() {
        *ertek = ((hely as u32 * szorzo) >> 8) as u8;
    }
    tablat_alkalmaz(kep, &tabla)
}

fn tablat_alkalmaz(kep: &RgbImage, tabla: &[u8; 256]) -> RgbImage {
    RgbImage::from_fn(kep.width(), kep.height(), |x, y| {
        let keppont = kep.get_pixel(x, y).0;
        Rgb([
            tabla[usize::from(keppont[0])],
            tabla[usize::from(keppont[1])],
            tabla[usize::from(keppont[2])],
        ])
    })
}
