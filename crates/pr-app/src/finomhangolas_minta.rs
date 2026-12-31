//! A Finomhangolás pipettájának és szín-pálcájának képi számításai (#551). Csak memóriában
//! dolgozik: képet kap és színt ad, a lemezhez nem nyúl. A PicasaPy `edit_preview_sample.py`
//! és `render/tone.py` megfelelői, ugyanazzal a kerekítéssel és számábrázolással.

use crate::szerkeszto::Elonezet;
use image::RgbImage;

/// A mintaterület oldala FORRÁS-képpontban (PicasaPy `MINTA_FORRAS_KEPPONT`).
const MINTA_FORRAS_KEPPONT: f64 = 5.0;
/// A „kevéssé telített” képpontok határa a szín-pálca becslésében.
const TELITETTSEG_HATAR: f32 = 0.30;
/// A viszonyítási szín zöld csatornája, ahogy a Picasa a `finetune2` negyedik mezőjébe írja.
const ZOLD_HOROG: u8 = 128;

/// A mintaablak oldala az előnézet léptékű képen: az 5 forrás-képpontnak megfelelő, legközelebbi
/// páratlan szám (legalább 1). Az `arany` az előnézeti és a teljes kép hosszabb élének aránya.
pub(crate) fn mintaablak_oldala(arany: f64) -> usize {
    let arany = if arany.is_finite() && arany > 0.0 {
        arany
    } else {
        1.0
    };
    let kivant = MINTA_FORRAS_KEPPONT * arany.min(1.0);
    let fel = ((kivant - 1.0) / 2.0 + 0.5).floor();
    (2.0 * fel + 1.0).max(1.0) as usize
}

/// A (nx, ny) normált pontra középre igazított `oldal` x `oldal` négyzet csatornánkénti egyszerű
/// átlaga, a legközelebbi egészre kerekítve. A lelógó ablak a képre vágódik; a képen kívüli pont
/// nem minta.
pub(crate) fn teruletatlag(kep: &RgbImage, nx: f64, ny: f64, oldal: usize) -> Option<[u8; 3]> {
    let (szelesseg, magassag) = (i64::from(kep.width()), i64::from(kep.height()));
    if szelesseg == 0 || magassag == 0 || !nx.is_finite() || !ny.is_finite() {
        return None;
    }
    let x = (nx * (szelesseg - 1) as f64).round_ties_even() as i64;
    let y = (ny * (magassag - 1) as f64).round_ties_even() as i64;
    if !(0..szelesseg).contains(&x) || !(0..magassag).contains(&y) {
        return None;
    }
    let fel = (oldal / 2) as i64;
    let (x0, x1) = ((x - fel).max(0), (x + fel + 1).min(szelesseg));
    let (y0, y1) = ((y - fel).max(0), (y + fel + 1).min(magassag));
    let mut osszeg = [0_i64; 3];
    for py in y0..y1 {
        for px in x0..x1 {
            let pixel = kep.get_pixel(px as u32, py as u32).0;
            for (resz, csatorna) in osszeg.iter_mut().zip(pixel) {
                *resz += i64::from(csatorna);
            }
        }
    }
    let darab = (x1 - x0) * (y1 - y0);
    Some(osszeg.map(|resz| ((2 * resz + darab) / (2 * darab)) as u8))
}

/// A szín-pálca viszonyítási színe: a kevéssé telített képpontok átlaga a zöldre normálva; ha nincs
/// ilyen, a teljes kép átlaga; ha a zöld átlaga nulla (fekete kép), a semleges szürke.
///
/// A PicasaPy `float32` tömbön, sorrendben összegez; az összegzés itt is `f32`-ben, ugyanabban a
/// sorrendben fut, hogy nagy képen is ugyanaz a kerekítés adódjon.
pub(crate) fn szin_becsles(kep: &RgbImage) -> [u8; 3] {
    let mut valasztott = ([0_f32; 3], 0_u64);
    let mut mind = ([0_f32; 3], 0_u64);
    for pixel in kep.pixels() {
        let ertek = pixel.0.map(f32::from);
        let magas = ertek[0].max(ertek[1]).max(ertek[2]);
        let alacsony = ertek[0].min(ertek[1]).min(ertek[2]);
        let telitettseg = if magas > 0.0 {
            (magas - alacsony) / magas.max(1.0)
        } else {
            0.0
        };
        for (resz, csatorna) in mind.0.iter_mut().zip(ertek) {
            *resz += csatorna;
        }
        mind.1 += 1;
        if telitettseg < TELITETTSEG_HATAR {
            for (resz, csatorna) in valasztott.0.iter_mut().zip(ertek) {
                *resz += csatorna;
            }
            valasztott.1 += 1;
        }
    }
    let (osszeg, darab) = if valasztott.1 > 0 { valasztott } else { mind };
    if darab == 0 {
        return [ZOLD_HOROG; 3];
    }
    let atlag = osszeg.map(|resz| (f64::from(resz) / darab as f64) as f32);
    if atlag[1] <= 0.0 {
        return [ZOLD_HOROG; 3];
    }
    let skala = f64::from(ZOLD_HOROG) / f64::from(atlag[1]);
    let csatorna = |ertek: f32| {
        (f64::from(ertek) * skala)
            .round_ties_even()
            .clamp(0.0, 255.0) as u8
    };
    [csatorna(atlag[0]), ZOLD_HOROG, csatorna(atlag[2])]
}

/// A látogatás ELŐTTI lánc képe a kattintott ponton: ugyanaz az út és ugyanaz a vágás, mint a
/// megjelenített képé, így a normált pont ugyanarra a képpontra esik. A kép a `tar`
/// részeredményeiből készül: a megjelenített lánc után nem számol újra (#658).
pub(crate) fn minta_szin_tarbol(
    tar: &pr_render::reszeredmeny::Reszeredmenyek,
    eredeti: &Elonezet,
    alap_lanc: &str,
    crop: Option<&str>,
    nx: f64,
    ny: f64,
) -> Option<[u8; 3]> {
    let szamolt =
        crate::szerkeszto_tar::szamol_vegig(tar, &eredeti.kep, alap_lanc, crop, eredeti.arany)?;
    teruletatlag(&szamolt.kep, nx, ny, mintaablak_oldala(eredeti.arany))
}

/// Ugyanez tár nélkül, a teljes lánc újraszámolásával.
#[cfg(test)]
pub(crate) fn minta_szin(
    eredeti: &Elonezet,
    alap_lanc: &str,
    crop: Option<&str>,
    nx: f64,
    ny: f64,
) -> Option<[u8; 3]> {
    let tar = pr_render::reszeredmeny::Reszeredmenyek::uj(0);
    minta_szin_tarbol(&tar, eredeti, alap_lanc, crop, nx, ny)
}

#[cfg(test)]
mod tesztek {
    use super::*;
    use image::{Rgb, RgbImage};
    use std::sync::Arc;
    use std::time::{Duration, Instant};

    #[test]
    fn a_gyorsitotarbol_vett_pipetta_mintavetel_50ms_alatt_fut_7385_1115() {
        let kep = Arc::new(RgbImage::from_fn(240, 180, |_x, y| {
            if y < 100 {
                Rgb([40, 80, 170])
            } else {
                Rgb([180, 70, 50])
            }
        }));
        let eredeti = Elonezet {
            kep,
            arany: 0.5,
            forras_meret: (480, 360),
            foto: None,
        };
        let tar = pr_render::reszeredmeny::Reszeredmenyek::uj(64 * 1024 * 1024);
        let lanc = "blur=1,0.500000;warmify=1,20.000000;";

        let meleg = minta_szin_tarbol(&tar, &eredeti, lanc, None, 0.5, 0.5);
        assert!(meleg.is_some());
        let elotte = tar.szamolt_lepesek();

        let kezdet = Instant::now();
        let minta = minta_szin_tarbol(&tar, &eredeti, lanc, None, 0.25, 0.75);
        let eltelt = kezdet.elapsed();

        let vart = minta_szin(&eredeti, lanc, None, 0.25, 0.75);
        assert_eq!(
            minta, vart,
            "a gyorsítótárazott pipetta mintavétel színe térjen meg pontosan"
        );
        assert_ne!(
            minta, meleg,
            "a két különböző képpont mintavétele ne adja ugyanazt a színt"
        );
        assert_eq!(tar.szamolt_lepesek(), elotte, "a meleg tár újraszámolt");
        assert!(
            eltelt < Duration::from_millis(50),
            "a gyorsítótárazott pipetta mintavétel lassú volt: {eltelt:?}"
        );
    }
}
