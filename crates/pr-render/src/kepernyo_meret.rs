//! A képernyőre kerülő nagy kép átméretezése háromszögszűrővel.
//!
//! Az eredmény képpontra az `image` csomag `resize(.., Triangle)` eredménye: ugyanaz a
//! számítás, ugyanabban a sorrendben. A különbség a bejárás: sorfolytonos, egyetlen
//! köztes sorral, nagy képnél több szálon, mert a néző minden képváltáskor ezt várja (#627).

use image::RgbImage;

const CSATORNA: usize = 3;
/// Ennyi kész képpont alatt a szálak indítása többe kerül, mint amennyit nyer.
const SZALANKENT_LEGALABB: usize = 200_000;
const LEGFELJEBB_SZAL: usize = 4;

/// Egy kimeneti sor vagy oszlop forrása: az első forrásindex és a súlyok.
struct Sulyok {
    elso: usize,
    sulyok: Vec<f32>,
}

/// Az `image` csomag mintavételének súlyai egy tengely egy tartományára, a háromszögszűrővel.
fn tengely_resz(forras: u32, cel: u32, kezdet: u32, veg: u32) -> Vec<Sulyok> {
    let arany = forras as f32 / cel as f32;
    let skala = arany.max(1.0);
    (kezdet..veg)
        .map(|ki| {
            let kozep = (ki as f32 + 0.5) * arany;
            let elso = ((kozep - skala).floor() as i64).clamp(0, i64::from(forras) - 1);
            let vege = ((kozep + skala).ceil() as i64).clamp(elso + 1, i64::from(forras));
            let kozep = kozep - 0.5;
            let nyers: Vec<f32> = (elso..vege)
                .map(|i| (1.0 - ((i as f32 - kozep) / skala).abs()).max(0.0))
                .collect();
            let osszeg = nyers.iter().fold(0.0_f32, |o, s| o + s);
            Sulyok {
                elso: elso as usize,
                sulyok: nyers.iter().map(|s| s / osszeg).collect(),
            }
        })
        .collect()
}

/// Kerekítés, ahogy az `f32::round` teszi 0 és 255 között, könyvtári hívás nélkül.
fn kerekit(ertek: f32) -> u8 {
    let ertek = ertek.clamp(0.0, 255.0);
    let egesz = ertek as u8;
    egesz + u8::from(ertek - f32::from(egesz) >= 0.5)
}

/// Kész sorok egymás után: `sorok` a hozzájuk tartozó függőleges súlyok.
fn sorokat_keszit(
    forras: &[u8],
    sorhossz: usize,
    sorok: &[Sulyok],
    oszlopok: &[Sulyok],
    ki: &mut [u8],
) {
    let mut koztes = vec![0.0_f32; sorhossz];
    for (sor, ki_sor) in sorok
        .iter()
        .zip(ki.chunks_exact_mut(oszlopok.len() * CSATORNA))
    {
        koztes.fill(0.0);
        let be_sorok = forras[sor.elso * sorhossz..].chunks_exact(sorhossz);
        for (suly, be_sor) in sor.sulyok.iter().zip(be_sorok) {
            for (t, b) in koztes.iter_mut().zip(be_sor) {
                *t += f32::from(*b) * suly;
            }
        }
        for (oszlop, ki_kep) in oszlopok.iter().zip(ki_sor.as_chunks_mut::<CSATORNA>().0) {
            let mut t = [0.0_f32; CSATORNA];
            let (be, _) = koztes[oszlop.elso * CSATORNA..].as_chunks::<CSATORNA>();
            for (suly, p) in oszlop.sulyok.iter().zip(be) {
                t[0] += p[0] * suly;
                t[1] += p[1] * suly;
                t[2] += p[2] * suly;
            }
            *ki_kep = t.map(kerekit);
        }
    }
}

/// A képernyőterülethez méretezi a képet háromszögszűrővel, kicsinyítve vagy nagyítva.
pub fn kicsinyit_triangle(kep: &RgbImage, szelesseg: u32, magassag: u32) -> RgbImage {
    kicsinyit_triangle_resz(kep, szelesseg, magassag, 0, 0, szelesseg, magassag)
}

/// A képernyőterülethez méretezett kép egy kivágott részlete háromszögszűrővel.
/// A kimenet képpontra megegyezik a `kicsinyit_triangle(kep, teljes_szel, teljes_mag)`
/// `(x0, y0, szel, mag)` kivágásával, a kilógó részek számítása és tárolása nélkül.
pub fn kicsinyit_triangle_resz(
    kep: &RgbImage,
    teljes_szel: u32,
    teljes_mag: u32,
    x0: u32,
    y0: u32,
    szel: u32,
    mag: u32,
) -> RgbImage {
    let (be_szel, be_mag) = kep.dimensions();
    let x1 = x0.saturating_add(szel).min(teljes_szel);
    let y1 = y0.saturating_add(mag).min(teljes_mag);
    let ki_szel = x1.saturating_sub(x0);
    let ki_mag = y1.saturating_sub(y0);
    if [be_szel, be_mag, teljes_szel, teljes_mag, ki_szel, ki_mag].contains(&0) {
        return RgbImage::new(ki_szel, ki_mag);
    }
    if (be_szel, be_mag) == (teljes_szel, teljes_mag) {
        return image::imageops::crop_imm(kep, x0, y0, ki_szel, ki_mag).to_image();
    }
    let mut kesz = RgbImage::new(ki_szel, ki_mag);
    let oszlopok = tengely_resz(be_szel, teljes_szel, x0, x1);
    let sorok = tengely_resz(be_mag, teljes_mag, y0, y1);
    let sorhossz = be_szel as usize * CSATORNA;
    let ki_sorhossz = oszlopok.len() * CSATORNA;
    let magok = std::thread::available_parallelism().map_or(1, usize::from);
    let szalak =
        (oszlopok.len() * sorok.len() / SZALANKENT_LEGALABB).clamp(1, magok.min(LEGFELJEBB_SZAL));
    let adag = sorok.len().div_ceil(szalak);
    let forras: &[u8] = kep.as_raw();
    let oszlopok = &oszlopok;
    std::thread::scope(|kor| {
        let mut reszek = sorok.chunks(adag).zip(kesz.chunks_mut(adag * ki_sorhossz));
        let sajat = reszek.next();
        for (sor_resz, ki_resz) in reszek {
            kor.spawn(move || sorokat_keszit(forras, sorhossz, sor_resz, oszlopok, ki_resz));
        }
        if let Some((sor_resz, ki_resz)) = sajat {
            sorokat_keszit(forras, sorhossz, sor_resz, oszlopok, ki_resz);
        }
    });
    kesz
}

#[cfg(test)]
mod tesztek {
    use super::{kerekit, kicsinyit_triangle};
    use image::{imageops, Rgb, RgbImage};

    fn minta(szel: u32, mag: u32) -> RgbImage {
        RgbImage::from_fn(szel, mag, |x, y| {
            let zaj = x.wrapping_mul(2_654_435_761) ^ y.wrapping_mul(2_246_822_519);
            Rgb([
                (zaj >> 13) as u8,
                (x * 3 + y * 19) as u8,
                if (x / 5 + y / 3) % 2 == 0 { 0 } else { 255 },
            ])
        })
    }

    #[test]
    fn a_triangle_szuro_pontosan_megegyezik_az_image_altalanos_resize_eredmenyevel() {
        for (be, ki) in [
            ((17, 11), (7, 5)),
            ((17, 11), (40, 33)),
            ((17, 11), (40, 5)),
            ((17, 11), (17, 5)),
            ((17, 11), (17, 11)),
            ((1, 1), (9, 4)),
            ((300, 2), (1, 1)),
            ((720, 480), (684, 456)),
            // több szálon készül
            ((1551, 1034), (1284, 856)),
            ((640, 427), (1283, 857)),
        ] {
            let forras = minta(be.0, be.1);
            let konkret = kicsinyit_triangle(&forras, ki.0, ki.1);
            let altalanos = imageops::resize(&forras, ki.0, ki.1, imageops::FilterType::Triangle);
            assert!(konkret == altalanos, "{be:?} -> {ki:?} eltér");
        }
    }

    #[test]
    fn ures_kep_es_ures_cel_nem_hiba() {
        assert_eq!(
            kicsinyit_triangle(&RgbImage::new(0, 0), 3, 2),
            RgbImage::new(3, 2)
        );
        assert_eq!(kicsinyit_triangle(&minta(4, 4), 0, 2).dimensions(), (0, 2));
    }

    #[test]
    fn a_resz_kivagas_megegyezik_a_teljes_kicsinyites_kivagasaval() {
        let forras = minta(120, 90);
        let teljes = kicsinyit_triangle(&forras, 240, 180);
        let resz = super::kicsinyit_triangle_resz(&forras, 240, 180, 37, 25, 110, 80);
        let vart = imageops::crop_imm(&teljes, 37, 25, 110, 80).to_image();
        assert!(resz == vart, "a részszűrés eltér a teljes kép kivágásától");
    }

    #[test]
    fn a_kerekites_az_f32_round_eredmenye() {
        for lepes in 0..=255 * 64 {
            let pontos = lepes as f32 / 64.0;
            for ertek in [pontos.next_down(), pontos, pontos.next_up()] {
                assert_eq!(kerekit(ertek), ertek.clamp(0.0, 255.0).round() as u8);
            }
        }
    }
}
