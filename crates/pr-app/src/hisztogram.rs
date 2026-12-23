//! A szerkesztett előnézet RGB-hisztogramja.

use std::sync::mpsc::Sender;

use pr_thumbs::belyegkep::Pixelek;
use slint::{Image, ModelRc, VecModel};

use crate::munkasok::Eredmeny;
use crate::{AppWindow, KameraInfoSor};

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

    /// A Picasa belső bittérképe (spec 4.1): 256x70 képpont, binenként egy oszlop, felülről
    /// lefelé. Egy képpont a rá rajzoló csatornák maszkja: 1 a vörös, 2 a zöld, 4 a kék.
    fn belso_maszkok(&self) -> Vec<u8> {
        let mut maszkok = vec![0u8; BIN_DB * BELSO_MAG];
        let csatornak = self.voros.iter().zip(&self.zold).zip(&self.kek);
        for (bin, ((voros, zold), kek)) in csatornak.enumerate() {
            let magas = [voros, zold, kek].map(|ertek| {
                (ertek * BELSO_MAG as f64)
                    .round()
                    .clamp(0.0, BELSO_MAG as f64) as usize
            });
            for y in 0..BELSO_MAG {
                let szint = BELSO_MAG - 1 - y;
                maszkok[y * BIN_DB + bin] = u8::from(magas[0] > szint)
                    | (u8::from(magas[1] > szint) << 1)
                    | (u8::from(magas[2] > szint) << 2);
            }
        }
        maszkok
    }

    /// A 256x70-es belső kép a 213x59-es dobozra nyújtva, simítás nélkül (spec 4.6): a
    /// képpontok színe nem keveredik. Függőlegesen a sor közepe dönt, vízszintesen az oszlop a
    /// PicasaPy simítatlan nyújtása szerinti bint rajzolja. Ez a nyújtás 43 bint kihagyna: a
    /// kimaradó bin a saját oszlopának üres képpontjain látszik, így egyetlen binben álló csúcs
    /// sem tűnik el, sűrű görbénél pedig a kép a PicasaPyéval egyezik.
    pub(crate) fn kep(&self) -> Pixelek {
        let belso = self.belso_maszkok();
        let mut rgb = Vec::with_capacity(KEP_SZEL * KEP_MAG * 3);
        for y in 0..KEP_MAG {
            let belso_y = ((2 * y + 1) * BELSO_MAG / (2 * KEP_MAG)).min(BELSO_MAG - 1);
            let belso_sor = &belso[belso_y * BIN_DB..][..BIN_DB];
            let mut sor = [0u8; KEP_SZEL];
            for (oszlop, maszk) in sor.iter_mut().enumerate() {
                *maszk = belso_sor[mintavett_bin(oszlop)];
            }
            for (bin, maszk) in belso_sor.iter().enumerate() {
                let cel = &mut sor[bin_oszlopa(bin)];
                if *cel == 0 {
                    *cel = *maszk;
                }
            }
            for maszk in sor {
                rgb.extend(kever(usize::from(maszk)));
            }
        }
        Pixelek {
            szel: KEP_SZEL as u32,
            mag: KEP_MAG as u32,
            rgb,
        }
    }
}

/// A bin oszlopa a 213 képpont széles dobozban: a bin közepe szerint.
fn bin_oszlopa(bin: usize) -> usize {
    ((2 * bin + 1) * KEP_SZEL / (2 * BIN_DB)).min(KEP_SZEL - 1)
}

/// Az oszlop közepére eső bin, ahogy a PicasaPy (Qt) simítatlan nyújtása mintavételez. A
/// 106. oszlop közepe pontosan a 127. és a 128. bin határára esik: ott a Qt mérve az alsó
/// bint adja, ezért a határeset lefelé dől el.
fn mintavett_bin(oszlop: usize) -> usize {
    (((2 * oszlop + 1) * BIN_DB - 2) / (2 * KEP_SZEL)).min(BIN_DB - 1)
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
    figyelmeztetes: Option<String>,
) -> bool {
    let hisztogram = kep.as_ref().ok().map(|kep| Hisztogram::szamol(kep).kep());
    if ki
        .send(Eredmeny::SzerkesztoKep {
            id,
            verzio,
            kep,
            figyelmeztetes,
        })
        .is_err()
    {
        return false;
    }
    hisztogram.is_none_or(|kep| {
        ki.send(Eredmeny::SzerkesztoHisztogram { verzio, kep })
            .is_ok()
    })
}

/// A megnyitott kép hisztogramja és EXIF-összefoglalója a felületnek. A fájl újraolvasása a kép
/// elküldése után jön, hogy nagy fájlnál se késleltesse a megjelenést.
pub(crate) fn nagy_hisztogram_kuldese(
    ki: &Sender<Eredmeny>,
    id: usize,
    megnyitas_sorszam: u64,
    foto: crate::munkasok::Foto,
    kep: Pixelek,
) {
    let kamera = std::fs::read(&foto.ut)
        .ok()
        .map(|bajtok| pr_meta::kamera::olvas(&bajtok))
        .unwrap_or_default();
    let (kamera_adat_bal, kamera_adat_jobb) = kamera_oszlopok(&kamera);
    // ha a program közben bezárult, nincs kinek küldeni
    let _ = ki.send(Eredmeny::NagyHisztogram {
        id,
        megnyitas_sorszam,
        foto,
        kep,
        kamera_adat_bal,
        kamera_adat_jobb,
    });
}

/// A kameraadat két oszlopa soronként, a doboz sormodelljéhez.
pub(crate) fn kamera_sorok(bal: &str, jobb: &str) -> ModelRc<KameraInfoSor> {
    let bal = bal.lines().collect::<Vec<_>>();
    let jobb = jobb.lines().collect::<Vec<_>>();
    let sorok = (0..bal.len().max(jobb.len()))
        .map(|index| KameraInfoSor {
            bal: bal.get(index).copied().unwrap_or_default().into(),
            jobb: jobb.get(index).copied().unwrap_or_default().into(),
        })
        .collect::<Vec<_>>();
    ModelRc::new(VecModel::from(sorok))
}

/// Kiüríti a dobozt: új kép nyitásakor, a néző újratöltésekor és kiürítésekor az előző kép
/// görbéje és kameraadata nem maradhat kint.
pub(crate) fn doboz_uritese(app: &AppWindow) {
    app.set_hisztogram_kep(Image::default());
    app.set_kamera_adat_sorok(kamera_sorok("", ""));
    app.set_kamera_adat_bal("".into());
    app.set_kamera_adat_jobb("".into());
}

#[cfg(test)]
mod tesztek {
    use super::{Hisztogram, BIN_DB};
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

    fn ures() -> Hisztogram {
        Hisztogram {
            voros: [0.0; BIN_DB],
            zold: [0.0; BIN_DB],
            kek: [0.0; BIN_DB],
        }
    }

    /// Azok a sorok, amelyekben az oszlop képpontja nem a doboz háttérszíne.
    fn rajzolt_sorok(kep: &Pixelek, oszlop: usize) -> Vec<usize> {
        let szel = kep.szel as usize;
        (0..kep.mag as usize)
            .filter(|sor| {
                let i = (sor * szel + oszlop) * 3;
                kep.rgb[i..i + 3] != [226, 226, 226]
            })
            .collect()
    }

    fn rajzolt_oszlopok(kep: &Pixelek) -> Vec<usize> {
        (0..kep.szel as usize)
            .filter(|oszlop| !rajzolt_sorok(kep, *oszlop).is_empty())
            .collect()
    }

    #[test]
    fn az_egyetlen_binben_allo_csucs_minden_binpozicion_latszik() {
        for bin in 0..BIN_DB {
            let mut hisztogram = ures();
            hisztogram.voros[bin] = 1.0;
            let kep = hisztogram.kep();
            assert_eq!((kep.szel, kep.mag), (213, 59));
            // a 256 bin a saját közepe szerinti oszlopba kerül, egy sem marad ki
            let oszlop = (2 * bin + 1) * 213 / 512;
            assert_eq!(
                rajzolt_oszlopok(&kep),
                [oszlop],
                "a(z) {bin}. bin csúcsa egyetlen oszlopban látsszon"
            );
            assert_eq!(
                rajzolt_sorok(&kep, oszlop).len(),
                59,
                "a(z) {bin}. bin teljes magasságú csúcsa a doboz minden sorát kitöltse"
            );
        }
    }

    /// Az oszlop képpontja a megadott sorban.
    fn keppont(kep: &Pixelek, oszlop: usize, sor: usize) -> [u8; 3] {
        let i = (sor * kep.szel as usize + oszlop) * 3;
        [kep.rgb[i], kep.rgb[i + 1], kep.rgb[i + 2]]
    }

    #[test]
    fn a_nyujtasbol_kimarado_bin_az_oszlopa_ures_reszen_latszik() {
        // a 2. és a 3. bin közepe egyaránt a 2. oszlopba esik (2,08 és 2,91); a PicasaPy
        // nyújtása a 3. bint mintavételezi, a 2. kimaradna
        let mut hisztogram = ures();
        hisztogram.voros[2] = 1.0;
        hisztogram.zold[3] = 0.5;
        let kep = hisztogram.kep();

        assert_eq!(rajzolt_oszlopok(&kep), [2]);
        assert_eq!(rajzolt_sorok(&kep, 2).len(), 59);
        assert_eq!(
            keppont(&kep, 2, 58),
            super::kever(2),
            "alul a mintavett bin"
        );
        assert_eq!(
            keppont(&kep, 2, 0),
            super::kever(1),
            "fölötte a kimaradó bin"
        );
    }

    #[test]
    fn a_mintavett_bin_kepe_a_picasapy_nyujtasaval_egyezik() {
        // ahol a mintavett bin rajzol, ott a kimaradó szomszédja nem keveredik bele
        let mut hisztogram = ures();
        hisztogram.voros[2] = 0.5;
        hisztogram.zold[3] = 1.0;
        let kep = hisztogram.kep();
        for sor in 0..59 {
            assert_eq!(keppont(&kep, 2, sor), super::kever(2));
        }

        // a 106. oszlop közepe binhatárra esik: a PicasaPy ott a 127. bint rajzolja
        let mut hatar = ures();
        hatar.voros[127] = 1.0;
        hatar.zold[128] = 1.0;
        assert_eq!(keppont(&hatar.kep(), 106, 30), super::kever(1));
    }

    #[test]
    fn a_fel_magas_oszlop_a_doboz_also_felet_tolti_ki() {
        let mut hisztogram = ures();
        hisztogram.kek[100] = 0.5;
        let kep = hisztogram.kep();
        let oszlop = (2 * 100 + 1) * 213 / 512;

        // a 70 soros belső kép alsó 35 sora a 59 soros dobozban a 29-58. sor
        assert_eq!(rajzolt_sorok(&kep, oszlop), (29..59).collect::<Vec<_>>());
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
