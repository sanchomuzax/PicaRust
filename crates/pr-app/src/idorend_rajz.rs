//! Az Időrend jelenete: ovális fotóháttér, alsó sáv, vezetőpontok és a ferde kártyakötegek a
//! PicasaPy `TimelinePanel.qml` és `timeline_background.py` mértékeivel. A Slint szoftveres
//! megjelenítője nem tud elforgatni, ezért a képpontokat itt számoljuk, a memóriában lévő
//! bélyegképekből.

use slint::{Image, Rgb8Pixel, SharedPixelBuffer};

use super::geometria::{
    kartya_alfa, koteg_eltolas, vezeto_pontok, Pont, KARTYA_MAGAS, KARTYA_SZELES, LAP_MAGAS,
};

pub(super) type Keppontok = SharedPixelBuffer<Rgb8Pixel>;

/// Egy kártya a jeleneten: a helye és a köteg képei (ami még nem érkezett meg, az `None`).
pub(super) struct Kartya {
    pub index: usize,
    pub hely: Pont,
    pub kepek: Vec<Option<Keppontok>>,
}

const ALAP_SZURKE: [u8; 3] = [138, 138, 138];
const OVALIS_SZIN: [u8; 3] = [52, 57, 68];
const OVALIS_FEDES: f32 = 179.0 / 255.0;
const OVALIS_KOZEP: (f32, f32) = (432.0 / 640.0, 150.0 / 480.0);
const OVALIS_SUGAR: (f32, f32) = (366.0 / 640.0, 202.0 / 480.0);
/// Az alsó sáv mért függőleges menete: sor a 480-ból és szürkeszint.
const SAV: [(f32, f32); 11] = [
    (400.0, 138.0),
    (402.0, 184.0),
    (408.0, 211.0),
    (414.0, 201.0),
    (420.0, 196.0),
    (426.0, 189.0),
    (432.0, 173.0),
    (438.0, 154.0),
    (444.0, 166.0),
    (450.0, 186.0),
    (480.0, 186.0),
];
/// A bal oldali halvány ív és az alsó sáv keretének színe és vastagsága (a szélesség arányában).
const IV_SZIN: [u8; 3] = [153, 153, 153];
const IV_VASTAGSAG: f32 = 8.0 / 640.0;
/// Az ív mért pontjai a 640x480-as lapon.
const IV_PONTOK: [(f32, f32); 7] = [
    (14.0, 170.0),
    (16.0, 222.0),
    (30.0, 258.0),
    (60.0, 303.0),
    (120.0, 345.0),
    (200.0, 375.0),
    (232.0, 382.0),
];
const VEZETO_SZIN: [u8; 3] = [0x17, 0x22, 0x39];
const VEZETO_ELTOLAS: f32 = 4.4;
const VEZETO_SUGAR: f32 = 2.3;
const ARNYEK_FEDES: f32 = 0x55 as f32 / 255.0;
const KERET_SZIN: [u8; 3] = [0xee; 3];
const SZEGELY_SZIN: [u8; 3] = [0x55; 3];
const HELYORZO_SZIN: [u8; 3] = [0x77; 3];

struct Vaszon<'a> {
    szel: usize,
    mag: usize,
    pontok: &'a mut [Rgb8Pixel],
}

/// Forgatott téglalap a vásznon, képpontban.
#[derive(Clone, Copy)]
struct Lap {
    kozep: (f32, f32),
    fel: (f32, f32),
    /// A forgatás koszinusza és szinusza (pozitív szög: óramutató szerint).
    irany: (f32, f32),
}

impl Lap {
    /// A lap saját koordinátáiban adott eltolás a vásznon.
    fn eltolva(self, (x, y): (f32, f32)) -> Self {
        let (cos, sin) = self.irany;
        Self {
            kozep: (
                self.kozep.0 + x * cos - y * sin,
                self.kozep.1 + x * sin + y * cos,
            ),
            ..self
        }
    }

    fn beljebb(self, margo: f32) -> Self {
        Self {
            fel: ((self.fel.0 - margo).max(0.0), (self.fel.1 - margo).max(0.0)),
            ..self
        }
    }
}

fn kever(alap: u8, szin: u8, fedes: f32) -> u8 {
    (f32::from(alap) + (f32::from(szin) - f32::from(alap)) * fedes).round() as u8
}

impl Vaszon<'_> {
    fn pont(&mut self, index: usize, szin: [u8; 3], fedes: f32) {
        if let Some(p) = self.pontok.get_mut(index) {
            p.r = kever(p.r, szin[0], fedes);
            p.g = kever(p.g, szin[1], fedes);
            p.b = kever(p.b, szin[2], fedes);
        }
    }

    /// A forgatott lap kitöltése élsimítással; a `szin` a lap saját koordinátáiból ad színt.
    fn lap(&mut self, lap: Lap, fedes: f32, szin: impl Fn(f32, f32) -> [u8; 3]) {
        let (cos, sin) = lap.irany;
        let kiter = (
            lap.fel.0 * cos.abs() + lap.fel.1 * sin.abs() + 1.0,
            lap.fel.0 * sin.abs() + lap.fel.1 * cos.abs() + 1.0,
        );
        let sav = |kozep: f32, fel: f32, vege: usize| {
            ((kozep - fel).floor().max(0.0) as usize)
                ..((kozep + fel).ceil().max(0.0) as usize).min(vege)
        };
        for y in sav(lap.kozep.1, kiter.1, self.mag) {
            for x in sav(lap.kozep.0, kiter.0, self.szel) {
                let (dx, dy) = (x as f32 + 0.5 - lap.kozep.0, y as f32 + 0.5 - lap.kozep.1);
                let (u, v) = (dx * cos + dy * sin, dy * cos - dx * sin);
                let takaras = (lap.fel.0 - u.abs() + 0.5).clamp(0.0, 1.0)
                    * (lap.fel.1 - v.abs() + 0.5).clamp(0.0, 1.0);
                if takaras > 0.0 {
                    self.pont(y * self.szel + x, szin(u, v), fedes * takaras);
                }
            }
        }
    }

    /// Élsimított korong.
    fn kor(&mut self, (kx, ky): (f32, f32), sugar: f32, szin: [u8; 3]) {
        let sav = |kozep: f32, vege: usize| {
            ((kozep - sugar - 1.0).floor().max(0.0) as usize)
                ..((kozep + sugar + 1.0).ceil().max(0.0) as usize).min(vege)
        };
        for y in sav(ky, self.mag) {
            for x in sav(kx, self.szel) {
                let tavolsag = (x as f32 + 0.5 - kx).hypot(y as f32 + 0.5 - ky);
                let takaras = (sugar - tavolsag + 0.5).clamp(0.0, 1.0);
                if takaras > 0.0 {
                    self.pont(y * self.szel + x, szin, takaras);
                }
            }
        }
    }
}

/// Bilineáris mintavétel a kép `(x, y)` képpontjából.
fn mintavetel(kep: &Keppontok, x: f32, y: f32) -> [u8; 3] {
    let (szel, mag) = (kep.width() as usize, kep.height() as usize);
    if szel == 0 || mag == 0 {
        return HELYORZO_SZIN;
    }
    let x = (x - 0.5).clamp(0.0, (szel - 1) as f32);
    let y = (y - 0.5).clamp(0.0, (mag - 1) as f32);
    let (x0, y0) = (x as usize, y as usize);
    let (x1, y1) = ((x0 + 1).min(szel - 1), (y0 + 1).min(mag - 1));
    let (fx, fy) = (x - x0 as f32, y - y0 as f32);
    let pontok = kep.as_slice();
    let olvas = |x: usize, y: usize| {
        let p = pontok[y * szel + x];
        [p.r, p.g, p.b]
    };
    let (a, b, c, d) = (olvas(x0, y0), olvas(x1, y0), olvas(x0, y1), olvas(x1, y1));
    std::array::from_fn(|i| kever(kever(a[i], b[i], fx), kever(c[i], d[i], fx), fy))
}

/// Aránytartó, a `fel` méretű területet kitöltő, középre vágott mintavétel.
fn kitolto(kep: &Keppontok, fel: (f32, f32), u: f32, v: f32) -> [u8; 3] {
    let (szel, mag) = (kep.width() as f32, kep.height() as f32);
    let nagyitas = (2.0 * fel.0 / szel.max(1.0))
        .max(2.0 * fel.1 / mag.max(1.0))
        .max(f32::EPSILON);
    mintavetel(kep, szel / 2.0 + u / nagyitas, mag / 2.0 + v / nagyitas)
}

/// A háttérfotó szürkítése: zöld csatorna, teljes tartományra húzva, 3-as gammával, majd az
/// ovális sötétítésével keverve. A táblát a zöld érték címzi.
fn hatter_tabla(kep: &Keppontok) -> [Rgb8Pixel; 256] {
    let zold = || kep.as_slice().iter().map(|p| p.g);
    let (also, felso) = (zold().min().unwrap_or(0), zold().max().unwrap_or(255));
    std::array::from_fn(|i| {
        let ertek = i as f32;
        let nyujtott = if felso > also {
            ((ertek - f32::from(also)) / f32::from(felso - also)).clamp(0.0, 1.0)
        } else {
            ertek / 255.0
        };
        sotetitett((255.0 * nyujtott.powf(1.0 / 3.0)).round() as u8)
    })
}

fn sotetitett(szurke: u8) -> Rgb8Pixel {
    let szin = OVALIS_SZIN.map(|szin| kever(szurke, szin, OVALIS_FEDES));
    Rgb8Pixel::new(szin[0], szin[1], szin[2])
}

/// Egy tengely mintahelyei a kitöltő nagyításhoz: két szomszédos forrásindex és a második
/// súlya 0..=256 között. Egész aritmetika, mert a háttér a lap minden képpontját érinti.
fn tengely(cel: usize, forras: usize, nagyitas: f32) -> Vec<(usize, usize, u32)> {
    let utolso = forras.saturating_sub(1);
    (0..cel)
        .map(|i| {
            let hely = (i as f32 + 0.5 - cel as f32 / 2.0) / nagyitas + forras as f32 / 2.0 - 0.5;
            let hely = hely.clamp(0.0, utolso as f32);
            let elso = hely as usize;
            let suly = ((hely - elso as f32) * 256.0) as u32;
            (elso, (elso + 1).min(utolso), suly)
        })
        .collect()
}

fn sav_szurke(sor: f32) -> u8 {
    let mut elozo = SAV[0];
    for kovetkezo in SAV {
        if sor <= kovetkezo.0 {
            let arany = (sor - elozo.0) / (kovetkezo.0 - elozo.0).max(1.0);
            return kever(elozo.1 as u8, kovetkezo.1 as u8, arany.clamp(0.0, 1.0));
        }
        elozo = kovetkezo;
    }
    elozo.1 as u8
}

/// Az oválison kívül átlátszatlan szürke; a fotó csak az oválison át, sötétítve látszik.
fn hatter(vaszon: &mut Vaszon<'_>, foto: Option<&Keppontok>) {
    let (szel, mag) = (vaszon.szel, vaszon.mag);
    let (kx, ky) = (OVALIS_KOZEP.0 * szel as f32, OVALIS_KOZEP.1 * mag as f32);
    let (rx, ry) = (OVALIS_SUGAR.0 * szel as f32, OVALIS_SUGAR.1 * mag as f32);
    let foto = foto
        .filter(|kep| kep.width() > 0 && kep.height() > 0)
        .map(|kep| {
            let (fsz, fm) = (kep.width() as usize, kep.height() as usize);
            let nagyitas = (szel as f32 / fsz as f32).max(mag as f32 / fm as f32);
            let oszlopok = tengely(szel, fsz, nagyitas);
            let sorok = tengely(mag, fm, nagyitas);
            (kep.as_slice(), fsz, hatter_tabla(kep), oszlopok, sorok)
        });
    let alap = Rgb8Pixel::new(ALAP_SZURKE[0], ALAP_SZURKE[1], ALAP_SZURKE[2]);
    let ures_ovalis = sotetitett(ALAP_SZURKE[0]);

    for (y, sor) in vaszon.pontok.chunks_exact_mut(szel).enumerate() {
        sor.fill(alap);
        let ny = (y as f32 + 0.5 - ky) / ry;
        if ny.abs() > 1.0 {
            continue;
        }
        let fel = rx * (1.0 - ny * ny).sqrt();
        let tol = (kx - fel - 0.5).ceil().max(0.0) as usize;
        let ig = (((kx + fel - 0.5).floor() + 1.0).max(0.0) as usize).min(szel);
        let Some(belul) = sor.get_mut(tol..ig) else {
            continue;
        };
        let Some((kep, fsz, tabla, oszlopok, sorok)) = &foto else {
            belul.fill(ures_ovalis);
            continue;
        };
        let (y0, y1, fy) = sorok[y];
        for (pont, &(x0, x1, fx)) in belul.iter_mut().zip(&oszlopok[tol..ig]) {
            let zold = |x: usize, y: usize| u32::from(kep[y * fsz + x].g);
            let fent = zold(x0, y0) * (256 - fx) + zold(x1, y0) * fx;
            let lent = zold(x0, y1) * (256 - fx) + zold(x1, y1) * fx;
            *pont = tabla[((fent * (256 - fy) + lent * fy) >> 16) as usize];
        }
    }
    iv(vaszon);
    also_sav(vaszon);
}

/// A mért pontokon átmenő sima (Catmull-Rom) ív az oválison kívül.
fn iv(vaszon: &mut Vaszon<'_>) {
    let (szel, mag) = (vaszon.szel as f32, vaszon.mag as f32);
    let pontok = IV_PONTOK.map(|(x, y)| (x / 640.0 * szel, y / 480.0 * mag));
    let sugar = (IV_VASTAGSAG * szel).max(1.0) / 2.0;
    for i in 0..pontok.len() - 1 {
        let (p0, p1) = (pontok[i.saturating_sub(1)], pontok[i]);
        let (p2, p3) = (pontok[i + 1], pontok[(i + 2).min(pontok.len() - 1)]);
        let c1 = (p1.0 + (p2.0 - p0.0) / 6.0, p1.1 + (p2.1 - p0.1) / 6.0);
        let c2 = (p2.0 - (p3.0 - p1.0) / 6.0, p2.1 - (p3.1 - p1.1) / 6.0);
        // félsugárnyi lépésekkel a korongok összefüggő vonallá érnek
        let lepesek = ((p2.0 - p1.0).hypot(p2.1 - p1.1) / (sugar / 2.0)).ceil() as usize;
        for lepes in 0..=lepesek {
            let t = lepes as f32 / lepesek.max(1) as f32;
            let u = 1.0 - t;
            let sulyok = [u * u * u, 3.0 * u * u * t, 3.0 * u * t * t, t * t * t];
            let (x, y) = sulyok
                .into_iter()
                .zip([p1, c1, c2, p2])
                .fold((0.0, 0.0), |(x, y), (suly, p)| {
                    (x + suly * p.0, y + suly * p.1)
                });
            let nx = (x - OVALIS_KOZEP.0 * szel) / (OVALIS_SUGAR.0 * szel);
            let ny = (y - OVALIS_KOZEP.1 * mag) / (OVALIS_SUGAR.1 * mag);
            if nx * nx + ny * ny > 1.0 {
                vaszon.kor((x, y), sugar, IV_SZIN);
            }
        }
    }
}

/// Az átlátszatlan alsó sáv a mért menettel; a PicasaPy az ív tollával keretezi is.
fn also_sav(vaszon: &mut Vaszon<'_>) {
    let (szel, mag) = (vaszon.szel, vaszon.mag);
    let teteje = SAV[0].0 / LAP_MAGAS as f32 * mag as f32;
    let fel = (IV_VASTAGSAG * szel as f32).max(1.0) / 2.0;
    for (y, sor) in vaszon.pontok.chunks_exact_mut(szel).enumerate() {
        let kozep = y as f32 + 0.5;
        if kozep < teteje - fel {
            continue;
        }
        let keret = Rgb8Pixel::new(IV_SZIN[0], IV_SZIN[1], IV_SZIN[2]);
        if kozep < teteje + fel || kozep > mag as f32 - fel {
            sor.fill(keret);
            continue;
        }
        let szurke = sav_szurke(kozep * LAP_MAGAS as f32 / mag as f32);
        sor.fill(Rgb8Pixel::new(szurke, szurke, szurke));
        let oldal = (fel.round() as usize).min(szel / 2);
        sor[..oldal].fill(keret);
        sor[szel - oldal..].fill(keret);
    }
}

/// A kártya kötegének `kep`. képe: középpont, fél méretek és ferdeség képpontban.
fn kotegelem(kartya: &Kartya, kep: usize, szel: f32, mag: f32) -> Lap {
    let egyseg = mag / LAP_MAGAS as f32;
    let (w, h) = (
        (KARTYA_SZELES * kartya.hely.w) as f32 * egyseg,
        (KARTYA_MAGAS * kartya.hely.w) as f32 * egyseg,
    );
    let (ex, ey) = koteg_eltolas(kartya.index, kep);
    let szog: f32 = if kep.is_multiple_of(2) { -7.0 } else { 5.0 };
    let (sin, cos) = szog.to_radians().sin_cos();
    Lap {
        kozep: (
            kartya.hely.x as f32 * szel + ex as f32 * w,
            kartya.hely.y as f32 * mag + ey as f32 * h,
        ),
        fel: (w / 2.0, h / 2.0),
        irany: (cos, sin),
    }
}

fn kartya_rajza(vaszon: &mut Vaszon<'_>, kartya: &Kartya) {
    let (szel, mag) = (vaszon.szel as f32, vaszon.mag as f32);
    let egyseg = mag / LAP_MAGAS as f32;
    let w = kartya.hely.w as f32;
    let fedes = f32::from(kartya_alfa(kartya.hely.w)) / 256.0;
    for (sorszam, kep) in kartya.kepek.iter().enumerate() {
        let lap = kotegelem(kartya, sorszam, szel, mag);
        let arnyek = lap.eltolva((4.0 * w * egyseg, 5.0 * w * egyseg));
        vaszon.lap(arnyek, fedes * ARNYEK_FEDES, |_, _| [0, 0, 0]);
        vaszon.lap(lap, fedes, |_, _| SZEGELY_SZIN);
        vaszon.lap(lap.beljebb(1.0), fedes, |_, _| KERET_SZIN);
        let belso = lap.beljebb(3.0 * w * egyseg);
        vaszon.lap(belso, fedes, |u, v| {
            kep.as_ref()
                .map_or(HELYORZO_SZIN, |kep| kitolto(kep, belso.fel, u, v))
        });
    }
}

fn vaszon_a(puffer: &mut Keppontok) -> Vaszon<'_> {
    Vaszon {
        szel: puffer.width() as usize,
        mag: puffer.height() as usize,
        pontok: puffer.make_mut_slice(),
    }
}

/// A háttér kulcsa: az ablak mérete, a kártya, és hogy a fotója megérkezett-e.
type Hatterkulcs = ((u32, u32), usize, bool);

/// Az utóbbi két háttér; a mozgás képkockái nem számolják újra.
#[derive(Default)]
pub(super) struct Hatterek(Vec<(Hatterkulcs, Keppontok)>);

impl Hatterek {
    pub(super) fn kep(
        &mut self,
        meret: (u32, u32),
        kartya: usize,
        foto: Option<&Keppontok>,
    ) -> Keppontok {
        let kulcs = (meret, kartya, foto.is_some());
        if let Some((_, kep)) = self.0.iter().find(|(k, _)| *k == kulcs) {
            return kep.clone();
        }
        let mut puffer = Keppontok::new(meret.0.max(1), meret.1.max(1));
        hatter(&mut vaszon_a(&mut puffer), foto);
        if self.0.len() >= 2 {
            self.0.remove(0);
        }
        self.0.push((kulcs, puffer.clone()));
        puffer
    }
}

/// A PicasaPy két háttérrétege a szürke alapon: az előző (255-a)/256, az új a/256 fedéssel,
/// ahol a = alfa - 1.
pub(super) fn athatas(elozo: &Keppontok, uj: &Keppontok, alfa: u16) -> Keppontok {
    let a = u32::from(alfa.saturating_sub(1).min(255));
    let (uj_suly, elozo_suly) = (a * 256, (255 - a) * (256 - a));
    let alap_suly = 65_536 - uj_suly - elozo_suly;
    let kevert = |uj: u8, elozo: u8, alap: u8| {
        let osszeg =
            u32::from(uj) * uj_suly + u32::from(elozo) * elozo_suly + u32::from(alap) * alap_suly;
        ((osszeg + 32_768) >> 16) as u8
    };
    let mut puffer = uj.clone();
    for (p, e) in puffer.make_mut_slice().iter_mut().zip(elozo.as_slice()) {
        p.r = kevert(p.r, e.r, ALAP_SZURKE[0]);
        p.g = kevert(p.g, e.g, ALAP_SZURKE[1]);
        p.b = kevert(p.b, e.b, ALAP_SZURKE[2]);
    }
    puffer
}

/// A teljes jelenet a kész háttérre. A kártyák hátulról előre jönnek; a `fokusz` a
/// kiválasztott kártya rögzített helye, odáig fut a vezetőpontsor.
pub(super) fn jelenet(mut puffer: Keppontok, kartyak: &[Kartya], fokusz: Pont) -> Image {
    let mut vaszon = vaszon_a(&mut puffer);
    let egyseg = vaszon.mag as f32 / LAP_MAGAS as f32;
    let lap_szel = vaszon.szel as f32 / egyseg;
    for (x, y) in vezeto_pontok(f64::from(lap_szel), fokusz) {
        let kozep = (
            (x as f32 + VEZETO_ELTOLAS) * egyseg,
            (y as f32 + VEZETO_ELTOLAS) * egyseg,
        );
        vaszon.kor(kozep, VEZETO_SUGAR * egyseg, VEZETO_SZIN);
    }
    for kartya in kartyak {
        kartya_rajza(&mut vaszon, kartya);
    }
    Image::from_rgb8(puffer)
}

/// A lap egységeiben adott hely alatti legfelső kártya. A `kartyak` hátulról előre jön.
pub(super) fn talalat(
    kartyak: &[(usize, Pont, usize)],
    lap_szel: f32,
    (x, y): (f32, f32),
) -> Option<usize> {
    let lap_mag = LAP_MAGAS as f32;
    kartyak
        .iter()
        .rev()
        .find(|&&(index, hely, kepek)| {
            let kartya = Kartya {
                index,
                hely,
                kepek: Vec::new(),
            };
            (0..kepek).any(|kep| {
                let lap = kotegelem(&kartya, kep, lap_szel, lap_mag);
                let (cos, sin) = lap.irany;
                let (dx, dy) = (x - lap.kozep.0, y - lap.kozep.1);
                (dx * cos + dy * sin).abs() <= lap.fel.0 && (dy * cos - dx * sin).abs() <= lap.fel.1
            })
        })
        .map(|&(index, _, _)| index)
}

#[cfg(test)]
mod tesztek {
    use super::*;

    #[test]
    fn a_hatter_tabla_lepes_sora_es_az_ovalis_alfa_egyezik_a_picasapyval_6577_1115() {
        // Két színű minta: a zöld csatorna dominál (nem piros és nem átlag).
        let mut buf = SharedPixelBuffer::<Rgb8Pixel>::new(4, 1);
        buf.make_mut_slice().copy_from_slice(&[
            Rgb8Pixel::new(255, 20, 0),
            Rgb8Pixel::new(100, 60, 200),
            Rgb8Pixel::new(50, 140, 255),
            Rgb8Pixel::new(0, 220, 10),
        ]);
        let tabla = hatter_tabla(&buf);

        // Alsó (20) -> 0 (gamma 0 -> 0 -> sötétített(0)), felső (220) -> 255 (gamma 1 -> 255).
        assert_eq!(tabla[20], sotetitett(0));
        assert_eq!(tabla[220], sotetitett(255));
        assert!(tabla[120].r > tabla[20].r && tabla[120].r < tabla[220].r);
        for par in tabla.windows(2) {
            assert!(par[0].r <= par[1].r && par[0].g <= par[1].g && par[0].b <= par[1].b);
        }

        // Ovális alfa és sötétítés a vásznon: kívül ALAP_SZURKE, középen sötétített ovális.
        assert!((OVALIS_FEDES - 179.0 / 255.0).abs() < 1e-6);
        let mut adatok = vec![Rgb8Pixel::new(0, 0, 0); 64 * 48];
        let mut vaszon = Vaszon {
            szel: 64,
            mag: 48,
            pontok: &mut adatok,
        };
        hatter(&mut vaszon, Some(&buf));

        assert_eq!(
            vaszon.pontok[0],
            Rgb8Pixel::new(ALAP_SZURKE[0], ALAP_SZURKE[1], ALAP_SZURKE[2])
        );
        let kx = (OVALIS_KOZEP.0 * 64.0) as usize;
        let ky = (OVALIS_KOZEP.1 * 48.0) as usize;
        let belso = vaszon.pontok[ky * 64 + kx];
        assert_ne!(
            belso,
            Rgb8Pixel::new(ALAP_SZURKE[0], ALAP_SZURKE[1], ALAP_SZURKE[2])
        );
        assert!(belso.b >= belso.r);
    }
}
