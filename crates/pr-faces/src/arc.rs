//! Arckeresés a PicasaPy YuNet-modelljével, ONNX Runtime-mal. Üres első
//! menet után a második, majd a harmadik fut. A modell bemenetét a
//! modell/yunet_dinamikus.py teszi tetszőleges méretűvé.

use image::RgbImage;
use ort::session::Session;
use ort::value::Tensor;

use std::path::Path;

use pr_thumbs::belyegkep;

const HOSSZABB_OLDAL: u32 = 960;
const PONTSZAM_KUSZOB: f32 = 0.9;
const NMS_KUSZOB: f32 = 0.3;
/// A PicasaPy `_EYE_RADIUS_TO_DISTANCE` állandója.
const SZEM_SUGAR_ARANY: f32 = 0.2;

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Jelolt {
    pub x: f32,
    pub y: f32,
    pub szel: f32,
    pub mag: f32,
    pub pontszam: f32,
    /// A YuNet első tájékozódási pontja: jobb szem.
    pub jobb_szem: (f32, f32),
    /// A YuNet második tájékozódási pontja: bal szem.
    pub bal_szem: (f32, f32),
}

/// Egy szem köré írt, képpontban mért kör a vörösszem-kereséshez.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Szemkor {
    pub x: f32,
    pub y: f32,
    pub sugar: f32,
}

pub struct Bemenet {
    pub szel: usize,
    pub mag: usize,
    pub adat: Vec<f32>,
}

pub enum Detektor {
    YuNet(Session),
}

/// A detektorhibától külön jelöli, ha a kép nem volt dekódolható.
pub enum ArcVizsgalatiHiba {
    Dekodolas(String),
    Detektalas(String),
}

impl Detektor {
    pub fn betolt(modell: &Path) -> Result<Self, String> {
        crate::munkamenet::betolt(modell).map(Detektor::YuNet)
    }

    pub fn arcok_szama(&mut self, kep: &Path) -> Result<usize, String> {
        self.arcok_szama_reszletezve(kep)
            .map_err(|hiba| match hiba {
                ArcVizsgalatiHiba::Dekodolas(hiba) | ArcVizsgalatiHiba::Detektalas(hiba) => hiba,
            })
    }

    /// A dekódolási hibát külön jelzi, a detektorhibától elválasztva.
    pub fn arcok_szama_reszletezve(&mut self, kep: &Path) -> Result<usize, ArcVizsgalatiHiba> {
        let kicsi =
            belyegkep::dekodol(kep, HOSSZABB_OLDAL as u16).map_err(ArcVizsgalatiHiba::Dekodolas)?;
        let kicsi = hatarra(kicsi);
        self.arcok(&kicsi)
            .map(|arcok| arcok.len())
            .map_err(ArcVizsgalatiHiba::Detektalas)
    }

    /// Arcok a képen, a PicasaPy sorrendjében; hiba esetén hibát ad vissza.
    fn arcok(&mut self, kep: &RgbImage) -> Result<Vec<Jelolt>, String> {
        let Detektor::YuNet(munkamenet) = self;
        let elso = kovetkeztet(munkamenet, tensor_adat(kep), PONTSZAM_KUSZOB)?;
        if !elso.is_empty() {
            return Ok(elso);
        }
        let talalat = masodik(munkamenet, kep, PONTSZAM_KUSZOB)?;
        if !talalat.is_empty() {
            return Ok(talalat);
        }
        let jeloltek = kovetkeztet(munkamenet, tensor_adat(kep), 0.8)?;
        if jeloltek.is_empty() {
            return Ok(Vec::new());
        }
        let megerosites = masodik(munkamenet, kep, 0.8)?;
        Ok(egyezes(jeloltek, &megerosites))
    }

    /// Szemkörök a képen; hiba esetén hibát ad vissza, a hívó dönt.
    pub fn szemkorok(&mut self, kep: &RgbImage) -> Result<Vec<Szemkor>, String> {
        if kep.width() == 0 || kep.height() == 0 {
            return Ok(Vec::new());
        }
        let kicsi = hatarra(kep.clone());
        let (kicsi_szel, kicsi_mag) = (kicsi.width(), kicsi.height());
        let jeloltek = self.arcok(&kicsi)?;
        Ok(szemkorok_jeloltekbol(
            &jeloltek,
            kep.width(),
            kep.height(),
            kicsi_szel,
            kicsi_mag,
        ))
    }
}

/// Jelöltekből szemkörök: arconként jobb, majd bal szem, azonos sugárral.
pub fn szemkorok_jeloltekbol(
    jeloltek: &[Jelolt],
    szel: u32,
    mag: u32,
    felismeresi_szel: u32,
    felismeresi_mag: u32,
) -> Vec<Szemkor> {
    if szel == 0 || mag == 0 || felismeresi_szel == 0 || felismeresi_mag == 0 {
        return Vec::new();
    }
    let arany_x = szel as f32 / felismeresi_szel as f32;
    let arany_y = mag as f32 / felismeresi_mag as f32;
    let mut korok = Vec::new();
    for jelolt in jeloltek {
        let jobb = (jelolt.jobb_szem.0 * arany_x, jelolt.jobb_szem.1 * arany_y);
        let bal = (jelolt.bal_szem.0 * arany_x, jelolt.bal_szem.1 * arany_y);
        let sugar = (jobb.0 - bal.0).hypot(jobb.1 - bal.1) * SZEM_SUGAR_ARANY;
        if sugar <= 0.0 {
            continue;
        }
        for (x, y) in [jobb, bal] {
            let kor = Szemkor { x, y, sugar };
            if ervenyes_szemkor(&kor, szel, mag) {
                korok.push(kor);
            }
        }
    }
    korok
}

/// A hosszabb oldal legfeljebb 960 képpont, terület szerint átlagolva.
fn hatarra(kep: RgbImage) -> RgbImage {
    let hosszabb = kep.width().max(kep.height());
    if hosszabb <= HOSSZABB_OLDAL {
        return kep;
    }
    let arany = f64::from(HOSSZABB_OLDAL) / f64::from(hosszabb);
    let cel = (
        kerekit(kep.width() as f64 * arany),
        kerekit(kep.height() as f64 * arany),
    );
    terulet_atmeretez(&kep, cel.0, cel.1)
}

/// Második menet: 0,8 arány, pótolva, legfeljebb 720 képpontra kicsinyítve.
fn masodik(munkamenet: &mut Session, kep: &RgbImage, kuszob: f32) -> Result<Vec<Jelolt>, String> {
    let (kicsi_meret, pot, cel, valtas) = masodik_meretek(kep.width(), kep.height());
    let kicsi = terulet_atmeretez(kep, kicsi_meret.0, kicsi_meret.1);
    let kesz = potlas_kep(&kicsi, pot.0, pot.1);
    let kesz = terulet_atmeretez(&kesz, cel.0, cel.1);
    let talalatok = kovetkeztet(munkamenet, tensor_adat(&kesz), kuszob)?;
    Ok(talalatok
        .iter()
        .filter_map(|j| visszavalt(j, &valtas))
        .collect())
}

/// A második menet méretei: kicsinyített, pótlás, cél és a vissza váltás.
type MasodikMeretek = ((u32, u32), (u32, u32), (u32, u32), Valtas);
fn masodik_meretek(szel: u32, mag: u32) -> MasodikMeretek {
    let kicsi = (kerekit(szel as f64 * 0.8), kerekit(mag as f64 * 0.8));
    let pot = (kerekit(kicsi.0 as f64 * 0.4), kerekit(kicsi.1 as f64 * 0.4));
    let kesz = (kicsi.0 + 2 * pot.0, kicsi.1 + 2 * pot.1);
    let hatar = 720.min(((szel.max(mag) as f64 * 0.99) as u32).max(1));
    let arany = (hatar as f64 / kesz.0.max(kesz.1) as f64).min(1.0);
    let cel = (
        kerekit(kesz.0 as f64 * arany),
        kerekit(kesz.1 as f64 * arany),
    );
    let valtas = Valtas {
        arany_x: (kesz.0 as f32 / cel.0 as f32) * (szel as f32 / kicsi.0 as f32),
        arany_y: (kesz.1 as f32 / cel.1 as f32) * (mag as f32 / kicsi.1 as f32),
        eltol_x: pot.0 as f32 * (szel as f32 / kicsi.0 as f32),
        eltol_y: pot.1 as f32 * (mag as f32 / kicsi.1 as f32),
        szel,
        mag,
    };
    (kicsi, pot, cel, valtas)
}

/// Fél érték párosra kerekít, legalább 1.
fn kerekit(ertek: f64) -> u32 {
    (ertek.round_ties_even() as u32).max(1)
}

/// A második menet találata vissza váltva az eredeti kép rácsára.
struct Valtas {
    arany_x: f32,
    arany_y: f32,
    eltol_x: f32,
    eltol_y: f32,
    szel: u32,
    mag: u32,
}

fn visszavalt(jelolt: &Jelolt, valtas: &Valtas) -> Option<Jelolt> {
    let bal = jelolt.x * valtas.arany_x - valtas.eltol_x;
    let fent = jelolt.y * valtas.arany_y - valtas.eltol_y;
    let jobb = (jelolt.x + jelolt.szel) * valtas.arany_x - valtas.eltol_x;
    let lent = (jelolt.y + jelolt.mag) * valtas.arany_y - valtas.eltol_y;
    // a pótolt területre eső találat kiesik, a kilógó keret a képbe vágódik
    if jobb <= 0.0 || lent <= 0.0 || bal >= valtas.szel as f32 || fent >= valtas.mag as f32 {
        return None;
    }
    let bal = bal.max(0.0);
    let fent = fent.max(0.0);
    let jobb = jobb.min(valtas.szel as f32);
    let lent = lent.min(valtas.mag as f32);
    if jobb <= bal || lent <= fent {
        return None;
    }
    let pont = |p: (f32, f32)| {
        (
            (p.0 * valtas.arany_x - valtas.eltol_x).clamp(0.0, valtas.szel as f32),
            (p.1 * valtas.arany_y - valtas.eltol_y).clamp(0.0, valtas.mag as f32),
        )
    };
    Some(Jelolt {
        x: bal,
        y: fent,
        szel: jobb - bal,
        mag: lent - fent,
        pontszam: jelolt.pontszam,
        jobb_szem: pont(jelolt.jobb_szem),
        bal_szem: pont(jelolt.bal_szem),
    })
}

/// Harmadik menet: csak a megerősített jelölt marad meg.
fn egyezes(jeloltek: Vec<Jelolt>, megerosites: &[Jelolt]) -> Vec<Jelolt> {
    jeloltek
        .into_iter()
        .filter(|j| megerosites.iter().any(|m| iou(j, m) >= 0.3))
        .collect()
}

/// A szél ismétlésével pótolt kép.
fn potlas_kep(kep: &RgbImage, pot_x: u32, pot_y: u32) -> RgbImage {
    let (szel, mag) = (kep.width(), kep.height());
    RgbImage::from_fn(szel + 2 * pot_x, mag + 2 * pot_y, |x, y| {
        let forras_x = x.saturating_sub(pot_x).min(szel - 1);
        let forras_y = y.saturating_sub(pot_y).min(mag - 1);
        *kep.get_pixel(forras_x, forras_y)
    })
}

/// Terület szerint átlagoló átméretezés.
fn terulet_atmeretez(kep: &RgbImage, cel_szel: u32, cel_mag: u32) -> RgbImage {
    if kep.width() == cel_szel && kep.height() == cel_mag {
        return kep.clone();
    }
    let lepes_x = kep.width() as f32 / cel_szel as f32;
    let lepes_y = kep.height() as f32 / cel_mag as f32;
    RgbImage::from_fn(cel_szel, cel_mag, |cel_x, cel_y| {
        let (x0, x1) = (cel_x as f32 * lepes_x, (cel_x + 1) as f32 * lepes_x);
        let (y0, y1) = (cel_y as f32 * lepes_y, (cel_y + 1) as f32 * lepes_y);
        let mut osszeg = [0f32; 3];
        let mut suly_osszeg = 0f32;
        for y in y0.floor() as u32..(y1.ceil() as u32).min(kep.height()) {
            let suly_y = (y1.min(y as f32 + 1.0) - y0.max(y as f32)).max(0.0);
            for x in x0.floor() as u32..(x1.ceil() as u32).min(kep.width()) {
                let suly = suly_y * (x1.min(x as f32 + 1.0) - x0.max(x as f32)).max(0.0);
                let p = kep.get_pixel(x, y);
                for csatorna in 0..3 {
                    osszeg[csatorna] += suly * f32::from(p[csatorna]);
                }
                suly_osszeg += suly;
            }
        }
        image::Rgb([
            (osszeg[0] / suly_osszeg).round() as u8,
            (osszeg[1] / suly_osszeg).round() as u8,
            (osszeg[2] / suly_osszeg).round() as u8,
        ])
    })
}

fn ervenyes_szemkor(kor: &Szemkor, szel: u32, mag: u32) -> bool {
    kor.x.is_finite()
        && kor.y.is_finite()
        && kor.sugar.is_finite()
        && (0.0..=szel as f32).contains(&kor.x)
        && (0.0..=mag as f32).contains(&kor.y)
        && kor.sugar > 0.0
        && kor.sugar <= szel.min(mag) as f32
}

fn szoveg<E: std::fmt::Display>(e: E) -> String {
    e.to_string()
}

/// BGR sorrendű NCHW-tömb, jobbra és lent 32 többszörösére nullákkal kiegészítve.
pub fn tensor_adat(kep: &RgbImage) -> Bemenet {
    let szel = (kep.width() as usize).div_ceil(32) * 32;
    let mag = (kep.height() as usize).div_ceil(32) * 32;
    let sik = szel * mag;
    let mut adat = vec![0f32; 3 * sik];
    for (x, y, p) in kep.enumerate_pixels() {
        let i = y as usize * szel + x as usize;
        adat[i] = f32::from(p[2]);
        adat[sik + i] = f32::from(p[1]);
        adat[2 * sik + i] = f32::from(p[0]);
    }
    Bemenet { szel, mag, adat }
}

fn kovetkeztet(
    munkamenet: &mut Session,
    bemenet: Bemenet,
    kuszob: f32,
) -> Result<Vec<Jelolt>, String> {
    let Bemenet { szel, mag, adat } = bemenet;
    let tensor =
        Tensor::from_array(([1usize, 3, mag, szel], adat.into_boxed_slice())).map_err(szoveg)?;
    let kimenet = munkamenet
        .run(ort::inputs!["input" => tensor])
        .map_err(szoveg)?;
    let mut jeloltek = Vec::new();
    for lepes in [8usize, 16, 32] {
        let (_, cls) = kimenet[format!("cls_{lepes}").as_str()]
            .try_extract_tensor::<f32>()
            .map_err(szoveg)?;
        let (_, obj) = kimenet[format!("obj_{lepes}").as_str()]
            .try_extract_tensor::<f32>()
            .map_err(szoveg)?;
        let (_, bbox) = kimenet[format!("bbox_{lepes}").as_str()]
            .try_extract_tensor::<f32>()
            .map_err(szoveg)?;
        let (_, kps) = kimenet[format!("kps_{lepes}").as_str()]
            .try_extract_tensor::<f32>()
            .map_err(szoveg)?;
        jeloltek.extend(dekodol_szint(
            cls,
            obj,
            bbox,
            kps,
            szel / lepes,
            lepes,
            kuszob,
        ));
    }
    Ok(nms(jeloltek, NMS_KUSZOB))
}

/// Egy lépésköz kimenetéből a küszöb feletti keretek és szempontok.
///
/// Az OpenCV `FaceDetectorYN` képlete: a keret középpontja a cella helyéhez
/// adott eltolás, a tájékozódási ponté ugyanígy, mindkettő a lépésközzel
/// szorozva. A `kps` sorrendje jobb szem, bal szem, orr, jobb és bal szájsarok;
/// itt az első kettő kell.
pub fn dekodol_szint(
    cls: &[f32],
    obj: &[f32],
    bbox: &[f32],
    kps: &[f32],
    oszlop: usize,
    lepes: usize,
    kuszob: f32,
) -> Vec<Jelolt> {
    let l = lepes as f32;
    cls.iter()
        .zip(obj)
        .enumerate()
        .filter_map(|(i, (c, o))| {
            let pontszam = (c.clamp(0.0, 1.0) * o.clamp(0.0, 1.0)).sqrt();
            if pontszam < kuszob {
                return None;
            }
            let b = bbox.get(4 * i..4 * i + 4)?;
            let k = kps.get(10 * i..10 * i + 10)?;
            let oszlop_hely = (i % oszlop) as f32;
            let sor_hely = (i / oszlop) as f32;
            let cx = (oszlop_hely + b[0]) * l;
            let cy = (sor_hely + b[1]) * l;
            let (szel, mag) = (b[2].exp() * l, b[3].exp() * l);
            Some(Jelolt {
                x: cx - szel / 2.0,
                y: cy - mag / 2.0,
                szel,
                mag,
                pontszam,
                jobb_szem: ((oszlop_hely + k[0]) * l, (sor_hely + k[1]) * l),
                bal_szem: ((oszlop_hely + k[2]) * l, (sor_hely + k[3]) * l),
            })
        })
        .collect()
}

pub fn nms(mut jeloltek: Vec<Jelolt>, kuszob: f32) -> Vec<Jelolt> {
    jeloltek.sort_by(|a, b| b.pontszam.total_cmp(&a.pontszam));
    let mut marad: Vec<Jelolt> = Vec::new();
    for j in jeloltek {
        if marad.iter().all(|m| iou(m, &j) <= kuszob) {
            marad.push(j);
        }
    }
    marad
}

fn iou(a: &Jelolt, b: &Jelolt) -> f32 {
    let w = (a.x + a.szel).min(b.x + b.szel) - a.x.max(b.x);
    let h = (a.y + a.mag).min(b.y + b.mag) - a.y.max(b.y);
    if w <= 0.0 || h <= 0.0 {
        return 0.0;
    }
    let metszet = w * h;
    metszet / (a.szel * a.mag + b.szel * b.mag - metszet)
}

#[cfg(test)]
mod tesztek {
    use super::*;

    #[test]
    fn a_tensor_bgr_es_kiegeszitett() -> Result<(), String> {
        let mut kep = RgbImage::new(40, 30);
        kep.put_pixel(1, 0, image::Rgb([10, 20, 30]));
        let b = tensor_adat(&kep);
        assert_eq!((b.szel, b.mag), (64, 32));
        let sik = 64 * 32;
        assert_eq!(
            [b.adat[1], b.adat[sik + 1], b.adat[2 * sik + 1]],
            [30.0, 20.0, 10.0]
        );
        Ok(())
    }

    #[test]
    fn a_dekodolas_a_cella_helyere_teszi_a_keretet() -> Result<(), String> {
        let cls = [0.0, 0.0, 0.0, 1.0];
        let obj = [1.0, 1.0, 1.0, 0.9];
        let bbox = [0.0; 16];
        let mut kps = [0.0; 40];
        // a 3. cella jobb szeme (0,25; 0,5), bal szeme (1,25; 0,5) eltolással
        kps[30..34].copy_from_slice(&[0.25, 0.5, 1.25, 0.5]);
        let j = dekodol_szint(&cls, &obj, &bbox, &kps, 2, 8, PONTSZAM_KUSZOB);
        assert_eq!(j.len(), 1);
        // a 3. cella (1. oszlop, 1. sor): középpont 8;8, oldal 8
        assert_eq!((j[0].x, j[0].y, j[0].szel, j[0].mag), (4.0, 4.0, 8.0, 8.0));
        assert_eq!(j[0].jobb_szem, (10.0, 12.0));
        assert_eq!(j[0].bal_szem, (18.0, 12.0));
        // kb. 0,875 pont: 0,9 alatt kiesik, 0,8 felett bent marad
        let cls = [0.0, 0.0, 0.0, 0.85];
        assert!(dekodol_szint(&cls, &obj, &bbox, &kps, 2, 8, 0.9).is_empty());
        assert_eq!(dekodol_szint(&cls, &obj, &bbox, &kps, 2, 8, 0.8).len(), 1);
        Ok(())
    }

    #[test]
    fn a_szemkor_sugara_a_szemtavolsag_otode() {
        let jelolt = Jelolt {
            x: 50.0,
            y: 50.0,
            szel: 200.0,
            mag: 200.0,
            pontszam: 0.99,
            jobb_szem: (100.0, 100.0),
            bal_szem: (200.0, 100.0),
        };
        let korok = szemkorok_jeloltekbol(&[jelolt], 400, 300, 400, 300);
        assert_eq!(
            korok,
            [
                Szemkor {
                    x: 100.0,
                    y: 100.0,
                    sugar: 20.0
                },
                Szemkor {
                    x: 200.0,
                    y: 100.0,
                    sugar: 20.0
                },
            ]
        );
    }

    #[test]
    fn a_szemkorok_visszaskalazodnak_es_a_hibasak_kiesnek() {
        let jelolt = Jelolt {
            x: 0.0,
            y: 0.0,
            szel: 100.0,
            mag: 100.0,
            pontszam: 0.99,
            jobb_szem: (50.0, 40.0),
            bal_szem: (100.0, 40.0),
        };
        // kétszeres kép: a szempontok és a sugár is kétszeresek
        let korok = szemkorok_jeloltekbol(&[jelolt], 800, 600, 400, 300);
        assert_eq!(
            korok,
            [
                Szemkor {
                    x: 100.0,
                    y: 80.0,
                    sugar: 20.0
                },
                Szemkor {
                    x: 200.0,
                    y: 80.0,
                    sugar: 20.0
                },
            ]
        );
        let kivul = Jelolt {
            jobb_szem: (-10.0, 40.0),
            bal_szem: (40.0, 40.0),
            ..jelolt
        };
        let korok = szemkorok_jeloltekbol(&[kivul], 400, 300, 400, 300);
        assert_eq!(korok.len(), 1);
        assert_eq!(korok[0].x, 40.0);
    }

    #[test]
    fn az_atfedo_keretekbol_a_legerosebb_marad() -> Result<(), String> {
        let k = |x, pontszam| Jelolt {
            x,
            y: 0.0,
            szel: 10.0,
            mag: 10.0,
            pontszam,
            jobb_szem: (x + 2.0, 4.0),
            bal_szem: (x + 8.0, 4.0),
        };
        let marad = nms(vec![k(1.0, 0.91), k(0.0, 0.99), k(50.0, 0.95)], 0.3);
        assert_eq!(marad.iter().map(|j| j.x).collect::<Vec<_>>(), [0.0, 50.0]);
        Ok(())
    }

    #[test]
    fn hianyzo_modellnel_hiba_ter_vissza() -> Result<(), String> {
        let hiba = match Detektor::betolt(Path::new("nincs-ilyen-modell.onnx")) {
            Ok(_) => return Err("a hianyzo modell betoltese sikerult".to_string()),
            Err(hiba) => hiba,
        };
        assert!(hiba.contains("nincs modellfájl"));
        Ok(())
    }

    fn jelolt(x: f32, y: f32, szel: f32, mag: f32) -> Jelolt {
        Jelolt {
            x,
            y,
            szel,
            mag,
            pontszam: 0.85,
            jobb_szem: (x + szel * 0.3, y + mag * 0.4),
            bal_szem: (x + szel * 0.7, y + mag * 0.4),
        }
    }

    #[test]
    fn a_masodik_menet_meretei() {
        let (kicsi, pot, cel, valtas) = masodik_meretek(960, 600);
        assert_eq!((kicsi, pot, cel), ((768, 480), (307, 192), (720, 450)));
        assert!((valtas.arany_x - 2.399).abs() < 0.001);
        assert!((valtas.arany_y - 2.4).abs() < 0.001);
        assert_eq!((valtas.eltol_x, valtas.eltol_y), (383.75, 240.0));
        let (kicsi, pot, cel, _) = masodik_meretek(280, 280);
        assert_eq!((kicsi, pot, cel), ((224, 224), (90, 90), (277, 277)));
    }

    #[test]
    fn a_potlas_ismetles_es_a_valtas_kivag() -> Result<(), String> {
        let mut kep = RgbImage::new(2, 2);
        kep.put_pixel(0, 0, image::Rgb([10, 0, 0]));
        kep.put_pixel(1, 1, image::Rgb([40, 0, 0]));
        let kesz = potlas_kep(&kep, 1, 1);
        assert_eq!((kesz.width(), kesz.height()), (4, 4));
        assert_eq!(kesz.get_pixel(0, 0)[0], 10);
        assert_eq!(kesz.get_pixel(3, 3)[0], 40);
        // a pótolt sávba eső keret kiesik, a kilógó levágódik, tengelyenként más aránnyal
        let valtas = Valtas {
            arany_x: 2.,
            arany_y: 3.,
            eltol_x: 20.,
            eltol_y: 30.,
            szel: 100,
            mag: 80,
        };
        assert!(visszavalt(&jelolt(0.0, 0.0, 5.0, 5.0), &valtas).is_none());
        let vagott =
            visszavalt(&jelolt(5., 5., 80., 60.), &valtas).ok_or("a kilogo keret megmarad")?;
        assert_eq!(
            (vagott.x, vagott.y, vagott.szel, vagott.mag),
            (0., 0., 100., 80.)
        );
        assert_eq!(vagott.jobb_szem, (38.0, 57.0));
        assert_eq!(vagott.bal_szem, (100.0, 57.0));
        Ok(())
    }

    #[test]
    fn az_egyezes_a_megerosites_mellett_marad() {
        let jeloltek = vec![jelolt(10., 10., 50., 50.), jelolt(200., 10., 50., 50.)];
        let megerosites = [jelolt(14., 12., 50., 50.)];
        let marad = egyezes(jeloltek, &megerosites);
        assert_eq!(marad.len(), 1);
        assert_eq!(marad[0].x, 10.0);
        assert!(egyezes(vec![jelolt(10., 10., 50., 50.)], &[]).is_empty());
        // a határ: 0,3 pontosan még megerősít, alatta már nem
        let hatar = [jelolt(10., 10., 15., 50.)];
        assert_eq!(egyezes(vec![jelolt(10., 10., 50., 50.)], &hatar).len(), 1);
        let alatta = [jelolt(10., 10., 14., 50.)];
        assert!(egyezes(vec![jelolt(10., 10., 50., 50.)], &alatta).is_empty());
    }

    #[test]
    fn a_terulet_atmeretez_atlag_es_hatar() {
        let mut kep = RgbImage::new(4, 1);
        for (x, ertek) in [0u8, 40, 80, 120].into_iter().enumerate() {
            kep.put_pixel(x as u32, 0, image::Rgb([ertek, ertek, ertek]));
        }
        let kicsi = terulet_atmeretez(&kep, 2, 1);
        assert_eq!(kicsi.get_pixel(0, 0)[0], 20);
        assert_eq!(kicsi.get_pixel(1, 0)[0], 100);
        assert_eq!(terulet_atmeretez(&kep, 4, 1), kep);
        // nem egész arányú kicsinyítés: a középső képpont súlyozott átlag
        let harmad = terulet_atmeretez(&kep, 3, 1);
        assert_eq!(harmad.get_pixel(0, 0)[0], 10);
        assert_eq!(harmad.get_pixel(1, 0)[0], 60);
        assert_eq!(harmad.get_pixel(2, 0)[0], 110);
        // 960 fölött a határra kicsinyítés is terület szerint átlagol
        let mut nagy = RgbImage::new(1920, 2);
        nagy.put_pixel(0, 0, image::Rgb([100, 100, 100]));
        nagy.put_pixel(0, 1, image::Rgb([100, 100, 100]));
        let hatar = hatarra(nagy);
        assert_eq!(
            [
                hatar.width(),
                hatar.height(),
                hatar.get_pixel(0, 0)[0] as u32
            ],
            [960, 1, 50]
        );
        assert_eq!(hatarra(kep.clone()), kep);
    }

    #[test]
    fn az_atmeretezes_a_mert_szamokhoz_kozeli() {
        // 10x10 minta 8x8-ra, 0,8 arány, mért számok 2026-12-21
        let kep = RgbImage::from_fn(10, 10, |x, y| {
            let v = ((x * 37 + y * 91) % 256) as u8;
            image::Rgb([v, v, v])
        });
        let vart: [[i32; 8]; 8] = [
            [26, 70, 114, 159, 159, 122, 43, 88],
            [135, 138, 121, 166, 64, 108, 153, 115],
            [90, 94, 77, 121, 173, 156, 108, 71],
            [97, 142, 186, 67, 77, 101, 115, 159],
            [173, 136, 57, 102, 143, 147, 191, 72],
            [78, 122, 167, 129, 130, 51, 96, 140],
            [187, 170, 122, 85, 116, 160, 113, 96],
            [91, 115, 129, 173, 184, 65, 78, 102],
        ];
        let kicsi = terulet_atmeretez(&kep, 8, 8);
        for (y, sor) in vart.iter().enumerate() {
            for (x, ertek) in sor.iter().enumerate() {
                let kapott = i32::from(kicsi.get_pixel(x as u32, y as u32)[0]);
                assert!((kapott - ertek).abs() <= 1, "{x},{y}: {kapott} / {ertek}");
            }
        }
    }

    /// Próba a valódi modellel, mért számokkal. A modell fájl a
    /// modell/yunet.onnx. Ha a fájl vagy a könyvtár hiányzik, a próba
    /// hibával áll meg. Az 1. kép az első, a 2. a második, a 3. a
    /// harmadik menetben talál, a 4. képen nincs arc. A mérés parancsa
    /// és kimenete a meres.md fájlban van.
    #[test]
    fn valodi_modell_a_mert_szamok_szerint() -> Result<(), String> {
        let modell = Path::new(env!("CARGO_MANIFEST_DIR")).join("modell/yunet.onnx");
        let mut detektor = Detektor::betolt(&modell)?;
        let mintak = [
            include_bytes!("../mintak/minta-1.jpg").as_slice(),
            include_bytes!("../mintak/minta-2.jpg").as_slice(),
            include_bytes!("../mintak/minta-3.jpg").as_slice(),
            include_bytes!("../mintak/minta-4.jpg").as_slice(),
        ];
        // mért számok: keret bal/fent/jobb/lent, jobb szem, bal szem, sugár
        let vart = [
            [
                11.11, 14.26, 156.89, 217.90, 51.16, 99.43, 117.57, 100.82, 13.29,
            ],
            [
                50.70, 27.81, 239.45, 263.01, 128.26, 122.51, 206.61, 124.18, 15.67,
            ],
            [
                60.79, 48.40, 214.55, 258.13, 80.82, 122.81, 139.84, 113.21, 11.96,
            ],
            [0.; 9],
        ];
        for (sorszam, bajtok) in mintak.into_iter().enumerate() {
            let kep = image::load_from_memory(bajtok).map_err(szoveg)?.into_rgb8();
            let Detektor::YuNet(munkamenet) = &mut detektor;
            let elso = kovetkeztet(munkamenet, tensor_adat(&kep), PONTSZAM_KUSZOB)?;
            let masodik = masodik(munkamenet, &kep, PONTSZAM_KUSZOB)?;
            assert_eq!(
                !elso.is_empty(),
                sorszam == 0,
                "elso menet, minta {sorszam}"
            );
            assert!(sorszam != 1 || !masodik.is_empty(), "masodik, {sorszam}");
            assert!(sorszam < 2 || masodik.is_empty(), "masodik, {sorszam}");
            let arcok = detektor.arcok(&kep)?;
            if sorszam == 0 {
                assert_eq!(arcok, elso, "az elso menet talalata marad");
            }
            eprintln!("arcok: {arcok:?}");
            let ut = std::env::temp_dir().join(format!("minta-{sorszam}.jpg"));
            std::fs::write(&ut, bajtok).map_err(szoveg)?;
            assert_eq!(detektor.arcok_szama(&ut)?, arcok.len());
            let korok = detektor.szemkorok(&kep)?;
            if sorszam == 3 {
                assert!(arcok.is_empty(), "talalat: {arcok:?}");
                assert!(korok.is_empty());
                continue;
            }
            let v = vart[sorszam];
            let (keret, jobb, bal, sugar) = (&v[0..4], (v[4], v[5]), (v[6], v[7]), v[8]);
            assert_eq!(arcok.len(), 1, "arcok: {arcok:?}");
            let arc = arcok[0];
            let mert = [arc.x, arc.y, arc.x + arc.szel, arc.y + arc.mag];
            for (kapott, vart_ertek) in mert.iter().zip(keret.iter()) {
                assert!(
                    (kapott - vart_ertek).abs() <= 4.0,
                    "keret {mert:?} a vart {keret:?} helyett"
                );
            }
            assert_eq!(korok.len(), 2);
            for (kor, vart_pont) in korok.iter().zip([jobb, bal]) {
                assert!((kor.x - vart_pont.0).abs() <= 3.0, "szemkor {kor:?}");
                assert!((kor.y - vart_pont.1).abs() <= 3.0, "szemkor {kor:?}");
                assert!((kor.sugar - sugar).abs() <= 2.0, "sugar {kor:?}");
            }
        }
        // Nagy minta: az 1. kép minden képpontja nyolcszor ismételve,
        // 1392x1872. A hosszabb oldal 960 képpontra kicsinyül, az első
        // menet üres, a második talál. A szem körök számai a mért
        // számok körül vannak (meres.md).
        let kep = image::load_from_memory(include_bytes!("../mintak/minta-1.jpg").as_slice())
            .map_err(szoveg)?
            .into_rgb8();
        let nagy = RgbImage::from_fn(kep.width() * 8, kep.height() * 8, |x, y| {
            *kep.get_pixel(x / 8, y / 8)
        });
        let kicsi = hatarra(nagy.clone());
        assert_eq!((kicsi.width(), kicsi.height()), (714, 960));
        let Detektor::YuNet(munkamenet) = &mut detektor;
        assert!(kovetkeztet(munkamenet, tensor_adat(&kicsi), PONTSZAM_KUSZOB)?.is_empty());
        assert!(!masodik(munkamenet, &kicsi, PONTSZAM_KUSZOB)?.is_empty());
        let korok = detektor.szemkorok(&nagy)?;
        assert_eq!(korok.len(), 2);
        let vart = [(415.84, 764.83), (936.75, 791.30)];
        for (kor, vart_pont) in korok.iter().zip(vart) {
            assert!((kor.x - vart_pont.0).abs() <= 12.0, "nagy szemkor {kor:?}");
            assert!((kor.y - vart_pont.1).abs() <= 12.0, "nagy szemkor {kor:?}");
            assert!((kor.sugar - 104.32).abs() <= 8.0, "nagy sugar {kor:?}");
        }
        Ok(())
    }

    /// A próbaprogram eredeti tesztje, a nevét megtartva: modell nélkül a detektor nem áll
    /// össze. Régen helyettesítő munkát adott, most hibát ad, és a program arckeresés nélkül
    /// megy tovább (ezt a `pr-app` háttérmunkás-tesztje védi).
    #[test]
    fn modell_nelkul_helyettesito_munka() {
        assert!(Detektor::betolt(Path::new("nincs-ilyen-modell.onnx")).is_err());
    }
}
