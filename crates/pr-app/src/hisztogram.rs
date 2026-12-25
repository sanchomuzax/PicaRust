//! A szerkesztett előnézet RGB-hisztogramja.

use std::sync::mpsc::Sender;

use pr_thumbs::belyegkep::Pixelek;
use slint::{ComponentHandle, Image, ModelRc, VecModel};

use crate::munkasok::{Eredmeny, Foto};
use crate::racsmodell::{kep_slintbe, Allapot};
use crate::szerkeszto::Szerkeszto;
use crate::{AppWindow, HisztogramAllapot, KameraInfoSor};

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
    /// PicasaPy simítatlan nyújtása szerinti bint rajzolja. Ez a nyújtás 43 bint kihagy: a
    /// kimaradó bin a PicasaPyban sem látszik, egyetlen binben álló csúcsa eltűnik.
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

/// A kameraadat két oszlopa a PicasaPy `camera_summary_text` szabályai szerint. A PicasaPy a
/// nullától különböző értéket írja ki, a negatívat is (mérve: `-6.7 mm`, `-0.0 s`, `f/-1.7`,
/// `ISO: -100`); a záridő 0 és 1 másodperc között tört, egyébként egy tizedes.
pub(crate) fn kamera_oszlopok(adat: &pr_meta::kamera::KameraAdatok) -> (String, String) {
    let mut bal = Vec::new();
    let mut jobb = Vec::new();
    if let Some(nev) = &adat.nev {
        bal.push(nev.clone());
    }
    if let Some(mm) = adat.fokusztav_mm.filter(|ertek| *ertek != 0.0) {
        bal.push(format!("Fókusztávolság: {mm:.1} mm"));
    }
    if let Some(mm) = adat.fokusztav_35mm {
        bal.push(format!("(35 milliméteressel egyenértékű: {mm} mm)"));
    }
    if let Some(sec) = adat.expozicio_masodperc.filter(|ertek| *ertek != 0.0) {
        jobb.push(if sec > 0.0 && sec < 1.0 {
            format!("1/{} s", (1.0 / sec).round_ties_even() as u64)
        } else {
            format!("{sec:.1} s")
        });
    }
    if let Some(f) = adat.rekesz.filter(|ertek| *ertek != 0.0) {
        jobb.push(format!("f/{f:.1}"));
    }
    if let Some(iso) = adat.iso.filter(|ertek| *ertek != 0) {
        jobb.push(format!("ISO: {iso:2}"));
    }
    (bal.join("\n"), jobb.join("\n"))
}

/// A megnyitott kép háttérmunkái: a dekódolás és, attól függetlenül, az EXIF-összefoglaló.
pub(crate) fn megnyitott_kep_betoltese(
    id: usize,
    megnyitas_sorszam: u64,
    foto: Foto,
    fuggoben_levo_szerkesztes: Option<(String, Option<String>)>,
    ki: Sender<Eredmeny>,
) {
    kamera_adat_olvasasa(megnyitas_sorszam, foto.clone(), ki.clone());
    crate::munkasok::nagy_kep(id, megnyitas_sorszam, foto, fuggoben_levo_szerkesztes, ki);
}

/// A megnyitott kép EXIF-összefoglalóját saját szálon olvassa be, mint a PicasaPy
/// (`edit_controller_session_mixin.py`): nem vár a képdekódolásra, és a dekódolhatatlan fájl
/// kameraadata is megérkezik.
fn kamera_adat_olvasasa(megnyitas_sorszam: u64, foto: Foto, ki: Sender<Eredmeny>) {
    std::thread::spawn(move || {
        let kamera = std::fs::File::open(&foto.ut)
            .ok()
            .map(pr_meta::kamera::olvas_folyambol)
            .unwrap_or_default();
        let (bal, jobb) = kamera_oszlopok(&kamera);
        // ha a program közben bezárult, nincs kinek küldeni
        let _ = ki.send(Eredmeny::KameraAdat {
            megnyitas_sorszam,
            foto,
            bal,
            jobb,
        });
    });
}

/// A megnyitott kép hisztogramját küldi a felületnek, a kép után.
pub(crate) fn nagy_hisztogram_kuldese(
    ki: &Sender<Eredmeny>,
    megnyitas_sorszam: u64,
    foto: Foto,
    kep: Pixelek,
) {
    // ha a program közben bezárult, nincs kinek küldeni
    let _ = ki.send(Eredmeny::NagyHisztogram {
        megnyitas_sorszam,
        foto,
        kep,
    });
}

/// Igaz, ha az eredmény a most nyitott kép mostani megnyitásához tartozik. Az ablak közbeni
/// átméretezése nem új megnyitás.
fn nyitott_kepe(allapot: &Allapot, megnyitas_sorszam: u64, foto: &Foto) -> bool {
    allapot.nagy_kep.megnyitas() == megnyitas_sorszam
        && allapot
            .nezett
            .is_some_and(|id| allapot.fotok.get(id) == Some(foto))
}

/// A nyitási görbe a felületre kerül, ha még a nyitott képé, és nem látszik már szerkesztett
/// előnézet: annak a saját görbéje van kint.
pub(crate) fn nyitasi_gorbe_erkezett(
    app: &AppWindow,
    allapot: &Allapot,
    szerkeszto: &Szerkeszto,
    megnyitas_sorszam: u64,
    foto: &Foto,
    kep: &Pixelek,
) {
    if nyitott_kepe(allapot, megnyitas_sorszam, foto) && !szerkeszto.szerkesztett_kep_latszik() {
        app.set_hisztogram_kep(kep_slintbe(kep));
    }
}

/// A beolvasott kameraadat a felületre kerül, ha még a nyitott képé. Az `kamera_olvasva`
/// jelzi, hogy az olvasás lezárult: a "Nincs elérhető EXIF-adat." csak ezután látszik.
pub(crate) fn kamera_adat_erkezett(
    app: &AppWindow,
    allapot: &Allapot,
    megnyitas_sorszam: u64,
    foto: &Foto,
    bal: &str,
    jobb: &str,
) {
    if nyitott_kepe(allapot, megnyitas_sorszam, foto) {
        app.set_kamera_adat_sorok(kamera_sorok(bal, jobb));
        app.set_kamera_adat_bal(bal.into());
        app.set_kamera_adat_jobb(jobb.into());
        app.global::<HisztogramAllapot>().set_kamera_olvasva(true);
    }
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
/// görbéje és kameraadata nem maradhat kint. Az új kép kameraadatának megérkezéséig a doboz
/// alja üres: a hiányt jelző felirat betöltés közben nem látszik.
pub(crate) fn doboz_uritese(app: &AppWindow) {
    app.set_hisztogram_kep(Image::default());
    app.set_kamera_adat_sorok(kamera_sorok("", ""));
    app.set_kamera_adat_bal("".into());
    app.set_kamera_adat_jobb("".into());
    app.global::<HisztogramAllapot>().set_kamera_olvasva(false);
}

/// Próbához: a doboz görbéje a PicasaPy-ban mért binekből (`csatorna<TAB>bin<TAB>érték` sorok;
/// a hiányzó bin nulla).
#[cfg(test)]
pub(crate) fn meresi_gorbe(relativ: &str) -> Result<Pixelek, String> {
    let ut = crate::kepernyokep::picasapy_referencia_fajl(relativ)?;
    let meres = std::fs::read_to_string(ut).map_err(|hiba| hiba.to_string())?;
    if meres.trim().is_empty() {
        return Err(format!("üres görbemérés: {relativ}"));
    }
    let mut binek = [[0.0_f64; BIN_DB]; 3];
    for sor in meres.lines() {
        let hiba = || format!("hibás mérési sor: {sor}");
        let mezok = sor.split('\t').collect::<Vec<_>>();
        let [csatorna, bin, ertek] = mezok[..] else {
            return Err(hiba());
        };
        let csatorna = ["r", "g", "b"]
            .iter()
            .position(|nev| *nev == csatorna)
            .ok_or_else(hiba)?;
        let bin = bin.parse::<usize>().map_err(|_| hiba())?;
        let cel = binek[csatorna].get_mut(bin).ok_or_else(hiba)?;
        *cel = ertek.parse().map_err(|_| hiba())?;
    }
    let [voros, zold, kek] = binek;
    Ok(Hisztogram { voros, zold, kek }.kep())
}

#[cfg(test)]
mod tesztek {
    use super::{Hisztogram, BIN_DB};
    use crate::munkasok::{Eredmeny, Foto};
    use pr_meta::kamera::KameraAdatok;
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
            // a PicasaPy simítatlan nyújtása 213 bint mintavételez, 43 kimarad: a kimaradó
            // bin egyetlen csúcsa nem látszik, a mintavett biné egy oszlopot tölt ki
            let oszlop = (0..213).find(|oszlop| super::mintavett_bin(*oszlop) == bin);
            match oszlop {
                Some(oszlop) => {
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
                None => assert!(
                    rajzolt_oszlopok(&kep).is_empty(),
                    "a(z) {bin}. kimaradó bin csúcsa a PicasaPyban sem látszik"
                ),
            }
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
        // csak a mintavett zöld bin alsó fele látszik, a kimaradó vörös sehol
        assert_eq!(rajzolt_sorok(&kep, 2), (29..59).collect::<Vec<_>>());
        assert_eq!(
            keppont(&kep, 2, 58),
            super::kever(2),
            "alul a mintavett bin"
        );
        assert_eq!(
            keppont(&kep, 2, 0),
            [226, 226, 226],
            "fölötte üres, a kimaradó bin nem rajzolódik ki"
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
    fn a_keveresi_szinek_a_picasapy_mert_szamaival_egyeznek() {
        // a PicasaPy színe és átlátszósága a 226-os háttér fölött, maszk szerint mérve
        assert_eq!(super::kever(0), [226, 226, 226]);
        assert_eq!(super::kever(1), [236, 151, 151]);
        assert_eq!(super::kever(2), [151, 236, 151]);
        assert_eq!(super::kever(3), [161, 161, 75]);
        assert_eq!(super::kever(4), [151, 151, 236]);
        assert_eq!(super::kever(5), [161, 75, 161]);
        assert_eq!(super::kever(6), [75, 161, 161]);
        assert_eq!(super::kever(7), [85, 85, 85]);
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
        assert_eq!(zarido_felirata(0.4), "1/2 s");
    }

    fn zarido_felirata(masodperc: f64) -> String {
        let adat = KameraAdatok {
            expozicio_masodperc: Some(masodperc),
            ..KameraAdatok::default()
        };
        super::kamera_oszlopok(&adat).1
    }

    // A várt feliratok a futó PicasaPy mérései (`referencia/picasapy-kamera-exif/meres.tsv`).
    #[test]
    fn az_egy_masodperces_es_hosszabb_zarido_egy_tizedessel_all() {
        assert_eq!(zarido_felirata(1.0), "1.0 s");
        assert_eq!(zarido_felirata(2.5), "2.5 s");
        assert_eq!(zarido_felirata(30.0), "30.0 s");
        assert_eq!(zarido_felirata(1.05), "1.1 s");
        // 1 másodperc alatt tört marad, a határ közelében is
        assert_eq!(zarido_felirata(0.999), "1/1 s");
        assert_eq!(zarido_felirata(1.0 / 8000.0), "1/8000 s");
    }

    #[test]
    fn az_iso_legalabb_ket_karakter_szeles_szokozzel_kitoltve() {
        let iso_felirata = |iso| {
            let adat = KameraAdatok {
                iso: Some(iso),
                ..KameraAdatok::default()
            };
            super::kamera_oszlopok(&adat).1
        };
        assert_eq!(iso_felirata(5), "ISO:  5");
        assert_eq!(iso_felirata(100), "ISO: 100");
        assert_eq!(iso_felirata(102_400), "ISO: 102400");
        assert_eq!(iso_felirata(0), "", "a nulla ISO nem jelenik meg");
    }

    /// A mért esetek, amelyekben a PicaRust szándékosan eltér a PicasaPytól: a név után a
    /// PicaRust bal és jobb oszlopa.
    const SZANDEKOS_ELTERESEK: [(&str, &str, &str); 1] = [
        // a BYTE típust a Pillow bájtsorként adja, a PicasaPy az 50-es bájtot "2" szövegként
        // olvasná számmá (`2.0 mm`); a PicaRust a BYTE típusú mezőt kihagyja
        ("egesz_byte", "NIKON D850", ""),
    ];

    fn hexa_bajtok(hexa: &str) -> Result<Vec<u8>, String> {
        (0..hexa.len())
            .step_by(2)
            .map(|hely| {
                let par = hexa.get(hely..hely + 2).ok_or("csonka hexa bájt")?;
                u8::from_str_radix(par, 16).map_err(|hiba| hiba.to_string())
            })
            .collect()
    }

    #[test]
    fn a_picasapybol_mert_exif_tipusok_kameraoszlopai_egyeznek() -> Result<(), String> {
        let ut = crate::kepernyokep::picasapy_referencia_fajl("picasapy-kamera-exif/meres.tsv")?;
        let meres = std::fs::read_to_string(ut).map_err(|hiba| hiba.to_string())?;
        let mut esetek = 0;
        let mut elteresek = 0;
        for sor in meres.lines() {
            let mezok = sor.split('\t').collect::<Vec<_>>();
            let [nev, picasapy_bal, picasapy_jobb, hexa] = mezok[..] else {
                return Err(format!("hibás kameraadat-mérés: {sor}"));
            };
            let bajtok = hexa_bajtok(hexa)?;
            let adat = pr_meta::kamera::olvas(&bajtok);
            let folyambol = pr_meta::kamera::olvas_folyambol(std::io::Cursor::new(&bajtok));
            assert_eq!(folyambol, adat, "a(z) {nev} a fájl darabjaiból olvasva");
            let (bal, jobb) = super::kamera_oszlopok(&adat);
            let elteres = SZANDEKOS_ELTERESEK.iter().find(|(eset, ..)| *eset == nev);
            let (vart_bal, vart_jobb) = match elteres {
                Some((_, bal, jobb)) => {
                    elteresek += 1;
                    assert!(
                        (*bal, *jobb) != (picasapy_bal, picasapy_jobb),
                        "a(z) {nev} eset már nem tér el a PicasaPytól: vedd ki a listából"
                    );
                    (*bal, *jobb)
                }
                None => (picasapy_bal, picasapy_jobb),
            };
            assert_eq!(bal.replace('\n', "|"), vart_bal, "a(z) {nev} bal oszlopa");
            assert_eq!(
                jobb.replace('\n', "|"),
                vart_jobb,
                "a(z) {nev} jobb oszlopa"
            );
            esetek += 1;
        }
        assert_eq!(esetek, 28, "a mérés minden esete lefutott");
        assert_eq!(elteresek, SZANDEKOS_ELTERESEK.len());
        Ok(())
    }

    /// A `hisztogram_picasapy.py` `ritkitas_minta` képe.
    fn ritkitas_minta(szel: u32, mag: u32) -> Pixelek {
        let mut rgb = Vec::with_capacity((szel * mag * 3) as usize);
        for y in 0..mag {
            for x in 0..szel {
                rgb.extend([
                    (10 + 16 * (x % 4) + 64 * (y % 4)) as u8,
                    (4 * (x * 64 / szel)) as u8,
                    (3 * (y * 80 / mag)) as u8,
                ]);
            }
        }
        Pixelek { szel, mag, rgb }
    }

    #[test]
    fn az_otszazezer_keppont_folotti_kep_ritkitva_szamol_mint_a_picasapy() -> Result<(), String> {
        let ut =
            crate::kepernyokep::picasapy_referencia_fajl("picasapy-hisztogram/ritkitas-meres.tsv")?;
        let meres = std::fs::read_to_string(ut).map_err(|hiba| hiba.to_string())?;
        // 500 000 képpontig minden képpont számít, 600 000-nél minden második, 3 milliónál
        // minden harmadik sor és oszlop
        for (szel, mag) in [(1000_u32, 500_u32), (1000, 600), (2000, 1500)] {
            let mut vart = [[0.0_f64; BIN_DB]; 3];
            let mut sorok = 0;
            for sor in meres.lines() {
                let mezok = sor.split('\t').collect::<Vec<_>>();
                let [meret, csatorna, bin, ertek] = mezok[..] else {
                    return Err(format!("hibás ritkításmérés: {sor}"));
                };
                if meret != format!("{szel}x{mag}") {
                    continue;
                }
                let csatorna = match csatorna {
                    "r" => 0,
                    "g" => 1,
                    "b" => 2,
                    _ => return Err(format!("ismeretlen csatorna: {sor}")),
                };
                let bin = bin.parse::<usize>().map_err(|hiba| hiba.to_string())?;
                let cel = vart[csatorna]
                    .get_mut(bin)
                    .ok_or_else(|| format!("hibás bin: {sor}"))?;
                *cel = ertek.parse::<f64>().map_err(|hiba| hiba.to_string())?;
                sorok += 1;
            }
            assert!(sorok > 0, "a {szel}x{mag} méret hiányzik a mérésből");

            let hisztogram = Hisztogram::szamol(&ritkitas_minta(szel, mag));
            let kapott = [hisztogram.voros, hisztogram.zold, hisztogram.kek];
            for (csatorna, (kapott, vart)) in kapott.iter().zip(&vart).enumerate() {
                for bin in 0..BIN_DB {
                    assert!(
                        (kapott[bin] - vart[bin]).abs() < 1e-12,
                        "{szel}x{mag}, {csatorna}. csatorna, {bin}. bin: PicaRust={}, PicasaPy={}",
                        kapott[bin],
                        vart[bin]
                    );
                }
            }
        }
        // a ritkítás tényleg szűr: 600 000 képpontnál csak a páros sorok és oszlopok
        // vörös sávjai maradnak, a páratlanoké üres
        let ritkitott = Hisztogram::szamol(&ritkitas_minta(1000, 600));
        assert!(ritkitott.voros[10] > 0.0 && ritkitott.voros[42] > 0.0);
        assert_eq!(ritkitott.voros[26], 0.0);
        assert_eq!(ritkitott.voros[74], 0.0);
        Ok(())
    }

    /// A referenciaminta képe elrontott képadattal: a darabszerkezet és az EXIF ép, a kép
    /// nem dekódolható.
    fn dekodolhatatlan_exif_minta() -> Result<Vec<u8>, String> {
        let ut = crate::kepernyokep::picasapy_referencia_fajl(
            "picasapy-hisztogram-exif/hisztogram-exif-minta.png",
        )?;
        let mut bajtok = std::fs::read(ut).map_err(|hiba| hiba.to_string())?;
        let idat = bajtok
            .windows(4)
            .position(|ablak| ablak == b"IDAT")
            .filter(|hely| *hely >= 4)
            .ok_or("a mintában nincs IDAT darab")?;
        let hossz: [u8; 4] = bajtok[idat - 4..idat]
            .try_into()
            .map_err(|_| "csonka IDAT-fejléc")?;
        let adat = bajtok
            .get_mut(idat + 4..idat + 4 + u32::from_be_bytes(hossz) as usize)
            .ok_or("csonka IDAT darab")?;
        adat.fill(0);
        Ok(bajtok)
    }

    #[test]
    fn a_dekodolhatatlan_kep_kameraadata_is_megerkezik() -> Result<(), String> {
        let mappa = crate::kepernyokep::racs_tesztek::TesztMappa::uj("611-exif-dekodolas-nelkul")?;
        let ut = mappa.0.join("minta.png");
        let bajtok = dekodolhatatlan_exif_minta()?;
        std::fs::write(&ut, &bajtok).map_err(|hiba| hiba.to_string())?;
        let foto = Foto {
            ut,
            meret: bajtok.len() as u64,
            mtime_ns: 1,
        };

        let (ki, be) = std::sync::mpsc::channel();
        super::megnyitott_kep_betoltese(0, 7, foto.clone(), None, ki);
        let mut nagy_kep_erkezett = false;
        let mut kamera = None;
        // a két szál küldői a munka végén megszűnnek: a csatorna ekkor lezárul
        while let Ok(eredmeny) = be.recv_timeout(std::time::Duration::from_secs(60)) {
            match eredmeny {
                Eredmeny::Nagy { kep, .. } => {
                    assert!(kep.is_none(), "az elrontott kép nem dekódolható");
                    nagy_kep_erkezett = true;
                }
                Eredmeny::KameraAdat {
                    megnyitas_sorszam,
                    foto: kuldott,
                    bal,
                    jobb,
                } => {
                    assert_eq!((megnyitas_sorszam, &kuldott), (7, &foto));
                    kamera = Some((bal, jobb));
                }
                Eredmeny::SzovegBetoltes { .. } => {}
                _ => return Err("váratlan eredmény a megnyitásból".to_owned()),
            }
        }
        assert!(nagy_kep_erkezett, "a dekódolás eredménye megérkezett");
        let (bal, jobb) = kamera.ok_or("a kameraadat nem érkezett meg")?;
        assert_eq!(
            bal,
            "NIKON D850\nFókusztávolság: 35.0 mm\n(35 milliméteressel egyenértékű: 24 mm)"
        );
        assert_eq!(jobb, "1/2 s\nf/2.8\nISO: 100");
        Ok(())
    }
}
