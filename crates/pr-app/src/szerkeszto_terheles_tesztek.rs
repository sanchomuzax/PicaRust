//! Terheléses próba: sok egymásra rakott szerkesztés egyetlen képen (#658).

use crate::effekt_katalogus::{ful_csempei, Valtozat};
use crate::effekt_parameterek::Fajta;
use crate::szerkeszto::{render_vagassal, Szerkeszto};
use image::{Rgb, RgbImage};
use std::panic::{catch_unwind, AssertUnwindSafe};
use std::sync::Arc;
use std::time::Instant;

struct Veletlen(u64);

impl Veletlen {
    fn kovetkezo(&mut self, hatar: usize) -> usize {
        self.0 = self
            .0
            .wrapping_mul(6_364_136_223_846_793_005)
            .wrapping_add(1_442_695_040_888_963_407);
        ((self.0 >> 33) as usize) % hatar.max(1)
    }
}

fn probakep(szel: u32, mag: u32) -> RgbImage {
    RgbImage::from_fn(szel, mag, |x, y| {
        let hullam = ((x * 7 + y * 13) % 97) as u8;
        Rgb([
            (x * 255 / szel.max(1)) as u8,
            (y * 255 / mag.max(1)) as u8 ^ hullam,
            128_u8.wrapping_add(hullam),
        ])
    })
}

fn valtozatok() -> Vec<&'static Valtozat> {
    (2..=5)
        .flat_map(ful_csempei)
        .flat_map(|csempe| std::iter::once(&csempe.alap).chain(csempe.shift.as_ref()))
        .collect()
}

/// Egy effekt a csempe és a panel valódi műveleteivel; az `allas` 0: alap, 1: minimum, 2: maximum, 3: vegyes.
fn effektet_rak(szerkeszto: &mut Szerkeszto, valtozat: &Valtozat, allas: usize) -> Result<(), String> {
    if !szerkeszto.effekt_piszkozat_kezdese(valtozat.kulcs, valtozat.bejegyzes) {
        szerkeszto.lancot_fuz(valtozat.bejegyzes, valtozat.kulcs);
        return Ok(());
    }
    for (index, param) in szerkeszto
        .effekt_piszkozat_parameterei()
        .into_iter()
        .enumerate()
    {
        let felso = allas == 2 || (allas == 3 && index % 2 == 0);
        match (allas, param.fajta) {
            (0, _) | (_, Fajta::Szin) => {}
            (_, Fajta::Jelolo) => {
                szerkeszto.effekt_piszkozat_jelolo(index, felso);
            }
            (_, Fajta::Csuszka | Fajta::Puck) => {
                let ertek = if felso { param.maximum } else { param.minimum };
                szerkeszto.effekt_piszkozat_csuszka(index, ertek);
            }
        }
    }
    if szerkeszto.effekt_piszkozat_alkalmazasa() {
        Ok(())
    } else {
        Err(format!("{}: a panel Alkalmazás gombja nem rögzített", valtozat.kulcs))
    }
}

/// A lánc utolsó lépése külön, szigorúan: a hiba és az összeomlás szövege.
fn utolso_lepes(elotte: &RgbImage, uj_resz: &str) -> Result<RgbImage, String> {
    match catch_unwind(AssertUnwindSafe(|| {
        pr_render::alkalmaz_szigoruan(uj_resz, elotte)
    })) {
        Ok(Ok(kep)) => Ok(kep),
        Ok(Err(hiba)) => Err(format!("KIMARAD {uj_resz} {:?}: {hiba}", elotte.dimensions())),
        Err(_) => Err(format!("OSSZEOMLIK {uj_resz} {:?}", elotte.dimensions())),
    }
}

fn uj_szerkeszto(kep: &RgbImage) -> Szerkeszto {
    let mut szerkeszto = Szerkeszto::default();
    szerkeszto.betoltes_kezdese(1);
    szerkeszto.kep_betoltve(1, String::new(), Arc::new(kep.clone()));
    szerkeszto
}

#[test]
fn sok_szerkesztes_egy_kepen_minden_lepes_rakerul_658() -> Result<(), String> {
    let mut leletek: Vec<String> = Vec::new();
    let mut lepesek = 0_usize;
    let osszes = valtozatok();
    let mut veletlen = Veletlen(658);
    for (szel, mag) in [(640, 427), (300, 200), (200, 300), (37, 23)] {
        let kep = probakep(szel, mag);
        for menet in 0..8 {
            let mut szerkeszto = uj_szerkeszto(&kep);
            let mut mostani = kep.clone();
            let mut sorrend: Vec<usize> = (0..osszes.len()).collect();
            if menet >= 4 {
                for hely in (1..sorrend.len()).rev() {
                    sorrend.swap(hely, veletlen.kovetkezo(hely + 1));
                }
            }
            for index in sorrend {
                let valtozat = osszes[index];
                let elotte = szerkeszto.lanc().to_owned();
                if let Err(hiba) = effektet_rak(&mut szerkeszto, valtozat, menet % 4) {
                    leletek.push(hiba);
                    continue;
                }
                lepesek += 1;
                let Some(uj_resz) = szerkeszto.lanc().strip_prefix(elotte.as_str()) else {
                    leletek.push(format!("{}: a korábbi lánc megváltozott", valtozat.kulcs));
                    continue;
                };
                match utolso_lepes(&mostani, uj_resz) {
                    Ok(uj) => mostani = uj,
                    Err(hiba) => leletek.push(hiba),
                }
                // a keretek növelik a képet: a mérés mérete maradjon korlátos
                if mostani.width().max(mostani.height()) > 1400 {
                    mostani = kep.clone();
                }
            }
        }
    }
    leletek.sort();
    leletek.dedup();
    if leletek.is_empty() {
        Ok(())
    } else {
        Err(format!(
            "{lepesek} lépésből {} eltérő hiba:\n{}",
            leletek.len(),
            leletek.join("\n")
        ))
    }
}

#[test]
fn hosszu_lanc_teljes_ideje_merve_658() -> Result<(), String> {
    let kep = probakep(1640, 1090);
    let osszes = valtozatok();
    let mut szerkeszto = uj_szerkeszto(&kep);
    let mut sorok = Vec::new();
    for (sorszam, valtozat) in osszes.iter().enumerate() {
        effektet_rak(&mut szerkeszto, valtozat, 0)?;
        if sorszam % 5 != 4 && sorszam + 1 != osszes.len() {
            continue;
        }
        let kezdet = Instant::now();
        let eredmeny = catch_unwind(AssertUnwindSafe(|| {
            render_vagassal(&kep, szerkeszto.lanc(), None, 1.0)
        }));
        let meret = match eredmeny {
            Ok(Ok(kesz)) => format!("{:?}", kesz.dimensions()),
            Ok(Err(hiba)) => hiba,
            Err(_) => "OSSZEOMLIK".to_owned(),
        };
        sorok.push(format!(
            "{} lépés: {} ms, {meret}, utolsó {}",
            sorszam + 1,
            kezdet.elapsed().as_millis(),
            valtozat.kulcs
        ));
    }
    Err(format!("MERES\n{}", sorok.join("\n")))
}
