//! A szerkesztett előnézet RGB-hisztogramja.

use std::sync::mpsc::Sender;

use pr_thumbs::belyegkep::Pixelek;

use crate::munkasok::Eredmeny;

const BIN_DB: usize = 256;
const BELSO_MAG: usize = 70;
const KEP_SZEL: usize = 213;
const KEP_MAG: usize = 59;
const MAX_MINTA: u64 = 500_000;

#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Hisztogram {
    pub(crate) voros: [f64; BIN_DB],
    pub(crate) zold: [f64; BIN_DB],
    pub(crate) kek: [f64; BIN_DB],
}

impl Hisztogram {
    pub(crate) fn szamol(kep: &Pixelek) -> Self {
        let ures = Self {
            voros: [0.0; BIN_DB],
            zold: [0.0; BIN_DB],
            kek: [0.0; BIN_DB],
        };
        let Some(pixelszam) = u64::from(kep.szel).checked_mul(u64::from(kep.mag)) else {
            return ures;
        };
        if pixelszam == 0 || pixelszam.checked_mul(3) != Some(kep.rgb.len() as u64) {
            return ures;
        }

        let lepeszkoz = if pixelszam > MAX_MINTA {
            (((pixelszam as f64 / MAX_MINTA as f64).sqrt()).ceil() as u32).max(1)
        } else {
            1
        };
        let mut darabok = [[0u64; BIN_DB]; 3];
        let sorhossz = kep.szel as usize;
        let lepes = lepeszkoz as usize;
        let mut mintaszam = 0u64;
        for y in (0..kep.mag as usize).step_by(lepes) {
            let sor = y * sorhossz * 3;
            for x in (0..sorhossz).step_by(lepes) {
                let i = sor + x * 3;
                for csatorna in 0..3 {
                    darabok[csatorna][usize::from(kep.rgb[i + csatorna])] += 1;
                }
                mintaszam += 1;
            }
        }
        if mintaszam == 0 {
            return ures;
        }

        let skala = 128.0 / (3.0 * mintaszam as f64);
        let norm = |csatorna: usize| {
            let mut eredmeny = [0.0; BIN_DB];
            for (cel, darab) in eredmeny.iter_mut().zip(darabok[csatorna]) {
                *cel = (darab as f64 * skala).clamp(0.0, 1.0);
            }
            eredmeny
        };
        Self {
            voros: norm(0),
            zold: norm(1),
            kek: norm(2),
        }
    }

    pub(crate) fn kep(&self) -> Pixelek {
        let mut rgb = Vec::with_capacity(KEP_SZEL * KEP_MAG * 3);
        for y in 0..KEP_MAG {
            let belso_y = ((2 * y + 1) * BELSO_MAG / (2 * KEP_MAG)).min(BELSO_MAG - 1);
            let szint = BELSO_MAG - 1 - belso_y;
            for x in 0..KEP_SZEL {
                let bin = ((2 * x + 1) * BIN_DB / (2 * KEP_SZEL)).min(BIN_DB - 1);
                let magas = [self.voros[bin], self.zold[bin], self.kek[bin]]
                    .map(|ertek| (ertek * BELSO_MAG as f64).round().clamp(0.0, 70.0) as usize);
                let maszk = (usize::from(magas[0] > szint))
                    | (usize::from(magas[1] > szint) << 1)
                    | (usize::from(magas[2] > szint) << 2);
                rgb.extend(kever(maszk));
            }
        }
        Pixelek {
            szel: KEP_SZEL as u32,
            mag: KEP_MAG as u32,
            rgb,
        }
    }
}

fn kever(maszk: usize) -> [u8; 3] {
    let (szin, erosenyek): ([u8; 3], u16) = match maszk {
        1 => ([255, 0, 0], 1),
        2 => ([0, 255, 0], 1),
        3 => ([128, 128, 0], 2),
        4 => ([0, 0, 255], 1),
        5 => ([128, 0, 128], 2),
        6 => ([0, 128, 128], 2),
        7 => ([85, 85, 85], 3),
        _ => return [226, 226, 226],
    };
    std::array::from_fn(|i| {
        let bg = 226u16;
        let fg = u16::from(szin[i]);
        ((fg * erosenyek + bg * (3 - erosenyek) + 1) / 3) as u8
    })
}

pub(crate) fn kamera_oszlopok(adat: &pr_meta::kamera::KameraAdatok) -> (String, String) {
    let mut bal = Vec::new();
    let mut jobb = Vec::new();
    if let Some(nev) = &adat.nev {
        bal.push(nev.clone());
    }
    if let Some(mm) = adat.fokusztav_mm.filter(|ertek| *ertek > 0.0) {
        bal.push(format!("Fókusztávolság: {mm:.1} mm"));
    }
    if let Some(mm) = adat.fokusztav_35mm {
        bal.push(format!("(35 milliméteressel egyenértékű: {mm} mm)"));
    }
    if let Some(sec) = adat.expozicio_masodperc.filter(|ertek| *ertek > 0.0) {
        jobb.push(if sec < 1.0 {
            format!("1/{} s", (1.0 / sec).round_ties_even() as u64)
        } else {
            format!("{sec:.1} s")
        });
    }
    if let Some(f) = adat.rekesz.filter(|ertek| *ertek > 0.0) {
        jobb.push(format!("f/{f:.1}"));
    }
    if let Some(iso) = adat.iso {
        jobb.push(format!("ISO: {iso:2}"));
    }
    (bal.join("\n"), jobb.join("\n"))
}

/// Az elkészült előnézetet, utána a hisztogramját küldi el; hamis, ha a fogadó már bezárult.
pub(crate) fn elonezet_kuldese(
    ki: &Sender<Eredmeny>,
    id: usize,
    verzio: u64,
    kep: Result<Pixelek, String>,
) -> bool {
    let hisztogram = kep.as_ref().ok().map(|kep| Hisztogram::szamol(kep).kep());
    if ki
        .send(Eredmeny::SzerkesztoKep { id, verzio, kep })
        .is_err()
    {
        return false;
    }
    hisztogram.is_none_or(|kep| {
        ki.send(Eredmeny::SzerkesztoHisztogram { id, verzio, kep })
            .is_ok()
    })
}

pub(crate) fn eredmeny_ervenyes(aktualis_verzio: u64, eredmeny_verzio: u64) -> bool {
    aktualis_verzio == eredmeny_verzio
}

#[cfg(test)]
mod tesztek {
    use super::{eredmeny_ervenyes, Hisztogram, BIN_DB};
    use pr_thumbs::belyegkep::Pixelek;

    fn picasapy_meresi_minta() -> Pixelek {
        let mut rgb = Vec::with_capacity(16 * 16 * 3);
        for y in 0..16u8 {
            for x in 0..16u8 {
                let ertek = y * 16 + x;
                rgb.extend([ertek, ertek / 2, (ertek / 4) * 4]);
            }
        }
        Pixelek {
            szel: 16,
            mag: 16,
            rgb,
        }
    }

    #[test]
    fn a_picasapybol_mert_tizenhat_szor_tizenhatos_minta_skala_egyezik() -> Result<(), String> {
        let hisztogram = Hisztogram::szamol(&picasapy_meresi_minta());
        let meres_ut = crate::kepernyokep::picasapy_referencia_fajl(
            "picasapy-hisztogram/hisztogram-meres.tsv",
        )?;
        let meres = std::fs::read_to_string(meres_ut).map_err(|hiba| hiba.to_string())?;
        let mut vart = [[0.0; BIN_DB]; 3];
        let mut olvasott = [[false; BIN_DB]; 3];
        for (sorszam, sor) in meres.lines().enumerate() {
            let Some((csatorna, maradek)) = sor.split_once('\t') else {
                return Err(format!(
                    "hibás hisztogrammérés a(z) {}. sorban",
                    sorszam + 1
                ));
            };
            let Some((bin, ertek)) = maradek.split_once('\t') else {
                return Err(format!(
                    "hibás hisztogrammérés a(z) {}. sorban",
                    sorszam + 1
                ));
            };
            let csatorna = match csatorna {
                "r" => 0,
                "g" => 1,
                "b" => 2,
                _ => return Err(format!("ismeretlen csatorna a(z) {}. sorban", sorszam + 1)),
            };
            let bin = bin.parse::<usize>().map_err(|hiba| hiba.to_string())?;
            let ertek = ertek.parse::<f64>().map_err(|hiba| hiba.to_string())?;
            if bin >= BIN_DB || olvasott[csatorna][bin] {
                return Err(format!(
                    "hibás vagy ismételt bin a(z) {}. sorban",
                    sorszam + 1
                ));
            }
            vart[csatorna][bin] = ertek;
            olvasott[csatorna][bin] = true;
        }
        if olvasott.iter().flatten().any(|olvasva| !olvasva) {
            return Err("a PicasaPy-mérés nem tartalmazza mind a 768 sávértéket".to_owned());
        }

        for bin in 0..256 {
            assert!((hisztogram.voros[bin] - vart[0][bin]).abs() < 1e-12);
            assert!((hisztogram.zold[bin] - vart[1][bin]).abs() < 1e-12);
            assert!((hisztogram.kek[bin] - vart[2][bin]).abs() < 1e-12);
        }
        Ok(())
    }

    #[test]
    fn a_kesve_erkezo_regi_hisztogram_nem_ervenyes() {
        assert!(eredmeny_ervenyes(8, 8));
        assert!(!eredmeny_ervenyes(8, 7));
    }

    #[test]
    fn a_picasapy_zaridoje_python_fele_paros_kerekitest_hasznal() {
        let adat = pr_meta::kamera::KameraAdatok {
            expozicio_masodperc: Some(0.4),
            ..pr_meta::kamera::KameraAdatok::default()
        };

        assert_eq!(super::kamera_oszlopok(&adat).1, "1/2 s");
    }
}
