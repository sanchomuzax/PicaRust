//! A Picasa Lanczos-4 magja és a bélyegkép kicsinyítésének útja.
//!
//! A súly betű szerint `sinc(pi x) * sinc(pi x / 4)`, a sugár 4. A kicsinyítés során a mag a forrásban
//! szélesebb lesz: a mérete a sugár az arány szerint nő, nagyítás esetén a sugár marad. Az OpenCV
//! azonos nevű magja rögzített 8 csapos, ezért nagy kicsinyítésnél más képet ad.
//!
//! A bélyegkép útja a PicasaPy `picasa_kicsinyites` függvényét követi: 2x alatti kicsinyítésnél
//! területi átlag fut, legalább 2x-nél előbb területi átlag készül, a cél a célméret kétszerese,
//! utána a pontosan 2:1 lépés rögzített, 16 csap magja felez. Az export útja nem ezt
//! használja, ott marad a területi átlag.

const SUGAR: f64 = 4.0;

/// A Lanczos-4 súly értéke.
pub fn lanczos4_suly(x: f64) -> f64 {
    let tav = x.abs();
    if tav >= SUGAR {
        return 0.0;
    }
    if tav == 0.0 {
        return 1.0;
    }
    let a = tav * std::f64::consts::PI;
    let b = tav * 0.25 * std::f64::consts::PI;
    (a.sin() / a) * (b.sin() / b)
}

/// Egy tengely helyei és súlyai minden cél képpontra.
fn tengely_sulyok(be: u32, ki: u32) -> Vec<Vec<(u32, f32)>> {
    let leptek = f64::from(ki) / f64::from(be);
    let skala = leptek.min(1.0);
    let szelesseg = SUGAR / skala;
    let csapok = (2.0 * szelesseg).ceil() as i64 + 2;
    (0..ki)
        .map(|cel| {
            let kozep = (f64::from(cel) + 0.5) / leptek - 0.5;
            let elso = (kozep - szelesseg + 0.5).floor() as i64;
            // A súlyok összegzése és az osztás f64-ben történik, a f32-re váltás csak utána jön,
            // ahogy a PicasaPy is számol.
            let nyers: Vec<(u32, f64)> = (0..csapok)
                .map(|csap| {
                    let hely = elso + csap;
                    let suly = lanczos4_suly((hely as f64 - kozep) * skala);
                    (hely.clamp(0, i64::from(be) - 1) as u32, suly)
                })
                .collect();
            let osszeg: f64 = nyers.iter().map(|(_, suly)| suly).sum();
            nyers
                .into_iter()
                .map(|(hely, suly)| {
                    let suly = if osszeg == 0.0 { suly } else { suly / osszeg };
                    (hely, suly as f32)
                })
                .collect()
        })
        .collect()
}

/// Nyers, vágatlan jel sorfolytonosan, képpontonként három csatorna.
///
/// Nulla célméret vagy üres forrás esetén nincs eredmény, ahogy a PicasaPy is hibát jelez
/// ilyenkor, fekete kép nem készül csendben.
pub fn lanczos4_kicsinyites_nyers(
    kep: &image::RgbImage,
    cel_szelesseg: u32,
    cel_magassag: u32,
) -> Option<Vec<f32>> {
    let (szelesseg, magassag) = kep.dimensions();
    if cel_szelesseg == 0 || cel_magassag == 0 || szelesseg == 0 || magassag == 0 {
        return None;
    }
    // Először a sorok mentén számolunk. Azonos méretnél a tengely kimarad, ahogy a PicasaPy is kihagyja, ezért itt
    // is változatlanul megy tovább.
    let mut koztes = vec![0.0f32; cel_magassag as usize * szelesseg as usize * 3];
    if cel_magassag == magassag {
        for (cel, forras) in koztes.iter_mut().zip(kep.as_raw()) {
            *cel = f32::from(*forras);
        }
    } else {
        let sor_sulyok = tengely_sulyok(magassag, cel_magassag);
        for (cel_sor, csapok) in sor_sulyok.iter().enumerate() {
            for (forras_sor, suly) in csapok {
                for x in 0..szelesseg {
                    let forras = kep.get_pixel(x, *forras_sor).0;
                    let alap = (cel_sor * szelesseg as usize + x as usize) * 3;
                    for csatorna in 0..3 {
                        koztes[alap + csatorna] += suly * f32::from(forras[csatorna]);
                    }
                }
            }
        }
    }
    // Az oszlopok mentén számolunk, azonos szélesség esetén kihagyva.
    if cel_szelesseg == szelesseg {
        return Some(koztes);
    }
    let oszlop_sulyok = tengely_sulyok(szelesseg, cel_szelesseg);
    let mut eredmeny = vec![0.0f32; cel_magassag as usize * cel_szelesseg as usize * 3];
    for sor in 0..cel_magassag as usize {
        for (cel_oszlop, csapok) in oszlop_sulyok.iter().enumerate() {
            let alap = (sor * cel_szelesseg as usize + cel_oszlop) * 3;
            for (forras_oszlop, suly) in csapok {
                let forras_alap = (sor * szelesseg as usize + *forras_oszlop as usize) * 3;
                for csatorna in 0..3 {
                    eredmeny[alap + csatorna] += suly * koztes[forras_alap + csatorna];
                }
            }
        }
    }
    Some(eredmeny)
}

/// Átméretezés a Lanczos-4 mag útján, 8 bites kimenettel.
///
/// A kerekítés párosra történik, ahogy a PicasaPy is kerekít. Nulla célméret vagy üres forrás
/// esetén nincs eredmény.
pub fn lanczos4_kicsinyites(
    kep: &image::RgbImage,
    cel_szelesseg: u32,
    cel_magassag: u32,
) -> Option<image::RgbImage> {
    let nyers = lanczos4_kicsinyites_nyers(kep, cel_szelesseg, cel_magassag)?;
    let bajtok: Vec<u8> = nyers
        .iter()
        .map(|ertek| ertek.round_ties_even().clamp(0.0, 255.0) as u8)
        .collect();
    image::RgbImage::from_raw(cel_szelesseg, cel_magassag, bajtok)
}

/// A pontosan 2:1 lépés rögzített, 16 csap magja: a súlyok összegzése és az osztás f64-ben
/// történik, a kész mag f32.
pub fn felezo_mag() -> [f32; 16] {
    let nyers: Vec<f64> = (-7..9)
        .map(|eltolas| lanczos4_suly((f64::from(eltolas) - 0.5) * 0.5))
        .collect();
    let osszeg: f64 = nyers.iter().sum();
    let mut mag = [0.0f32; 16];
    for (cel, suly) in mag.iter_mut().zip(&nyers) {
        *cel = (suly / osszeg) as f32;
    }
    mag
}

/// Pontosan 2:1 kicsinyítés a rögzített mag útján, a képen kívülre eső csap a szélső képpontot
/// veszi. Előbb az oszlopok, utána a sorok mentén számolunk, így egyezik a PicasaPy kimenetével.
fn felezes(kep: &image::RgbImage) -> image::RgbImage {
    let (szelesseg, magassag) = kep.dimensions();
    let (cel_szelesseg, cel_magassag) = (szelesseg / 2, magassag / 2);
    let mag = felezo_mag();
    let mut koztes = vec![0.0f32; magassag as usize * cel_szelesseg as usize * 3];
    for sor in 0..magassag {
        for cel_oszlop in 0..cel_szelesseg {
            let alap = (sor as usize * cel_szelesseg as usize + cel_oszlop as usize) * 3;
            for (csap, suly) in mag.iter().enumerate() {
                let forras_oszlop =
                    (2 * cel_oszlop as i64 - 7 + csap as i64).clamp(0, i64::from(szelesseg) - 1);
                let forras = kep.get_pixel(forras_oszlop as u32, sor).0;
                for csatorna in 0..3 {
                    koztes[alap + csatorna] += suly * f32::from(forras[csatorna]);
                }
            }
        }
    }
    let mut bajtok = vec![0u8; cel_magassag as usize * cel_szelesseg as usize * 3];
    for cel_sor in 0..cel_magassag {
        for oszlop in 0..cel_szelesseg {
            let alap = (cel_sor as usize * cel_szelesseg as usize + oszlop as usize) * 3;
            let mut osszeg = [0.0f32; 3];
            for (csap, suly) in mag.iter().enumerate() {
                let forras_sor =
                    (2 * cel_sor as i64 - 7 + csap as i64).clamp(0, i64::from(magassag) - 1);
                let forras_alap =
                    (forras_sor as usize * cel_szelesseg as usize + oszlop as usize) * 3;
                for csatorna in 0..3 {
                    osszeg[csatorna] += suly * koztes[forras_alap + csatorna];
                }
            }
            for csatorna in 0..3 {
                bajtok[alap + csatorna] =
                    osszeg[csatorna].round_ties_even().clamp(0.0, 255.0) as u8;
            }
        }
    }
    // A méret és a bájtok száma együtt készül, az eredmény mindig megvan.
    match image::RgbImage::from_raw(cel_szelesseg, cel_magassag, bajtok) {
        Some(kep) => kep,
        None => image::RgbImage::new(cel_szelesseg, cel_magassag),
    }
}

/// Egy tengely területi súlyai egész számokkal: a cél képpont a forrásból vett szakasza és a
/// forrás képpont átfedése, egész szám alakban adva. Így a számolás pontos tört, nem lebegőpontos.
fn tengely_terulet_sulyok(forras: u32, cel: u32) -> Vec<Vec<(u32, u64)>> {
    let (forras, cel) = (u64::from(forras), u64::from(cel));
    (0..cel)
        .map(|d| {
            let elso = d * forras / cel;
            let utolso = ((d + 1) * forras).div_ceil(cel).min(forras);
            (elso..utolso)
                .filter_map(|s| {
                    let bal = (d * forras).max(s * cel);
                    let jobb = ((d + 1) * forras).min((s + 1) * cel);
                    (jobb > bal).then_some((s as u32, jobb - bal))
                })
                .collect()
        })
        .collect()
}

/// A területi átlag átméretezése, ahogy a PicasaPy `INTER_AREA` ága: minden cél képpont a
/// forrásból vett területének átlaga, párosra kerekítve. Nulla célméret vagy üres forrás esetén nincs eredmény.
pub fn terulet_atmeretez(
    kep: &image::RgbImage,
    cel_szelesseg: u32,
    cel_magassag: u32,
) -> Option<image::RgbImage> {
    let (szelesseg, magassag) = kep.dimensions();
    if cel_szelesseg == 0 || cel_magassag == 0 || szelesseg == 0 || magassag == 0 {
        return None;
    }
    let x_sulyok = tengely_terulet_sulyok(szelesseg, cel_szelesseg);
    let y_sulyok = tengely_terulet_sulyok(magassag, cel_magassag);
    // A súlyok összege tengelyenként a forrásméret, ezért az osztás alapja a két forrásméret szorzata.
    let oszto = u64::from(szelesseg) * u64::from(magassag);
    // az OpenCV a pontosan kétszeres lépésnél a felet felfelé kerekíti, máskor párosra
    let felet_fel = szelesseg == cel_szelesseg * 2 && magassag == cel_magassag * 2;
    let mut bajtok = Vec::with_capacity(cel_szelesseg as usize * cel_magassag as usize * 3);
    for ry in &y_sulyok {
        for rx in &x_sulyok {
            let mut osszeg = [0u64; 3];
            for &(sy, wy) in ry {
                for &(sx, wx) in rx {
                    let forras = kep.get_pixel(sx, sy).0;
                    for csatorna in 0..3 {
                        osszeg[csatorna] += u64::from(forras[csatorna]) * wx * wy;
                    }
                }
            }
            for ertek in osszeg {
                let hanyados = ertek / oszto;
                let maradek = ertek % oszto;
                let kerekitett = if 2 * maradek > oszto
                    || (2 * maradek == oszto && (felet_fel || hanyados % 2 == 1))
                {
                    hanyados + 1
                } else {
                    hanyados
                };
                bajtok.push(kerekitett.min(255) as u8);
            }
        }
    }
    image::RgbImage::from_raw(cel_szelesseg, cel_magassag, bajtok)
}

/// Kicsinyítés a Picasa útján, ahogy a PicasaPy `picasa_kicsinyites` függvénye: ha a forrás
/// kisebb, mint a célméret kétszerese, területi átlag fut. Legalább 2x-nél előbb
/// területi átlag készül, a cél a célméret kétszerese, utána a 16 csap magja felez. Nulla
/// célméret vagy üres forrás esetén nincs eredmény, fekete kép nem készül csendben.
pub fn picasa_kicsinyites(
    kep: &image::RgbImage,
    cel_szelesseg: u32,
    cel_magassag: u32,
) -> Option<image::RgbImage> {
    let (szelesseg, magassag) = kep.dimensions();
    if cel_szelesseg == 0 || cel_magassag == 0 || szelesseg == 0 || magassag == 0 {
        return None;
    }
    let elo_szelesseg = u64::from(cel_szelesseg) * 2;
    let elo_magassag = u64::from(cel_magassag) * 2;
    if u64::from(szelesseg) < elo_szelesseg || u64::from(magassag) < elo_magassag {
        return terulet_atmeretez(kep, cel_szelesseg, cel_magassag);
    }
    let elo = if u64::from(szelesseg) == elo_szelesseg && u64::from(magassag) == elo_magassag {
        kep.clone()
    } else {
        terulet_atmeretez(kep, elo_szelesseg as u32, elo_magassag as u32)?
    };
    Some(felezes(&elo))
}

/// Ennyiszer nagyobb a dekódolt kép a célnál, hogy legyen miből kicsinyíteni (PicasaPy
/// `_SAMPLING_HEADROOM`).
const DEKOD_TARTALEK: u32 = 2;

/// Mekkorára dekódoljon a JPEG-olvasó.
#[derive(Clone, Copy)]
pub(crate) enum Dekodcel {
    /// Legalább ekkora legyen az egyik oldal; a dekóder felfelé kerekít.
    Legalabb(u16),
    /// A bélyegkép célja a PicasaPy szabályával.
    PicasaPy(u32),
}

impl Dekodcel {
    /// A videókocka kért oldalmérete.
    pub(crate) fn legalabb(self) -> u16 {
        match self {
            Self::Legalabb(oldal) => oldal,
            Self::PicasaPy(cel) => (cel * DEKOD_TARTALEK) as u16,
        }
    }

    /// A dekóder a célnak megfelelő léptékre állítva; a kész méretet adja.
    pub(crate) fn leptek<R: std::io::Read>(
        self,
        dekoder: &mut jpeg_decoder::Decoder<R>,
    ) -> Option<(u16, u16)> {
        let Self::PicasaPy(cel) = self else {
            let oldal = self.legalabb();
            return dekoder.scale(oldal, oldal).ok();
        };
        // az `info()` hibás komponensszámnál pánikol, ezért a teljes méretet a léptékezés adja
        let (szel, mag) = dekoder.scale(u16::MAX, u16::MAX).ok()?;
        let oszto = dekodolasi_oszto(u32::from(szel.max(mag)), cel);
        // a dekóder felfelé kerekít: a hosszabb oldal osztott méretét kérve ezt a léptéket adja
        let kert = |oldal: u16| u32::from(oldal).div_ceil(oszto) as u16;
        match oszto {
            1 => Some((szel, mag)),
            _ if szel >= mag => dekoder.scale(kert(szel), u16::MAX).ok(),
            _ => dekoder.scale(u16::MAX, kert(mag)).ok(),
        }
    }
}

/// A PicasaPy `reduced_color_flag` osztója: a legnagyobb 1/8, 1/4 vagy 1/2 lépték, amelynél a
/// hosszabb oldal lefelé osztva is legalább a cél kétszerese, különben 1.
fn dekodolasi_oszto(hosszabb: u32, cel: u32) -> u32 {
    [8, 4, 2]
        .into_iter()
        .find(|oszto| hosszabb / oszto >= cel * DEKOD_TARTALEK)
        .unwrap_or(1)
}

/// Az arányos célméret a PicasaPy kerekítésével; `None`, ha a kép már belefér.
fn cel_meret(kep: &image::RgbImage, meret: u32) -> Option<(u32, u32)> {
    let (szelesseg, magassag) = kep.dimensions();
    let hosszabb = szelesseg.max(magassag);
    if hosszabb <= meret {
        return None;
    }
    let arany = f64::from(meret) / f64::from(hosszabb);
    let cel = |oldal: u32| ((f64::from(oldal) * arany).round_ties_even() as u32).max(1);
    Some((cel(szelesseg), cel(magassag)))
}

/// Az általános út a PicasaPy `scale_down` módjára: területi átlag, nagyítás nincs. A
/// szerkesztett bélyegkép bázisa így készül.
pub(crate) fn terulet_kicsinyit(kep: image::RgbImage, meret: u32) -> image::RgbImage {
    match cel_meret(&kep, meret) {
        Some((szel, mag)) => terulet_atmeretez(&kep, szel, mag).unwrap_or(kep),
        None => kep,
    }
}

/// A bélyegkép: a hosszabbik oldal legfeljebb `meret`, nagyítás nincs. Csak a bélyegkép-út
/// hívja; nagy kimenetnél a mag lassú, ott az általános kicsinyítés marad (PicasaPy
/// `scale_down_picasa_mag`).
pub(crate) fn belyegre_kicsinyit(kep: image::RgbImage, meret: u32) -> image::RgbImage {
    match cel_meret(&kep, meret) {
        Some((szel, mag)) => picasa_kicsinyites(&kep, szel, mag).unwrap_or(kep),
        None => kep,
    }
}

#[cfg(test)]
#[path = "lanczos4_tesztek.rs"]
mod tesztek;
