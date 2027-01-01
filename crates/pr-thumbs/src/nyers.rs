//! Előnézet nélküli nyers (RAW) kép megnyitása (#1025): a PicasaPy szerint a
//! beágyazott előnézet csak gyors út, ha nincs, a program demozaikol.

use std::collections::HashMap;
use std::path::Path;

use image::metadata::Orientation;
use image::RgbImage;

const MAX_KEPPONT: u64 = 50_000_000;

pub(crate) fn nyers_kep(ut: &Path) -> Result<(RgbImage, Orientation), String> {
    let bajtok = std::fs::read(ut).map_err(|hiba| format!("{}: {hiba}", ut.display()))?;
    if let Some(eredmeny) = crate::keresoraszter::beagyazott_elonezet_tajolva(&bajtok) {
        return Ok(eredmeny);
    }
    demozaikol(&bajtok)
        .map_err(|ok| format!("{}: a nyers fájl nem dekódolható: {ok}", ut.display()))
}

#[derive(Clone, Copy)]
struct Mezo {
    tipus: u16,
    darab: u32,
    hely: usize,
}

type Mappa = HashMap<u16, Mezo>;

struct Tarolo<'a> {
    bajtok: &'a [u8],
    kis_bajt_elol: bool,
}

impl Tarolo<'_> {
    fn u16(&self, hely: usize) -> Option<u16> {
        let par = self.bajtok.get(hely..hely.checked_add(2)?)?;
        let tomb = [par[0], par[1]];
        Some(if self.kis_bajt_elol {
            u16::from_le_bytes(tomb)
        } else {
            u16::from_be_bytes(tomb)
        })
    }

    fn u32(&self, hely: usize) -> Option<u32> {
        let negy = self.bajtok.get(hely..hely.checked_add(4)?)?;
        let tomb = [negy[0], negy[1], negy[2], negy[3]];
        Some(if self.kis_bajt_elol {
            u32::from_le_bytes(tomb)
        } else {
            u32::from_be_bytes(tomb)
        })
    }

    fn mappa(&self, eltolas: usize) -> Option<(Mappa, usize)> {
        let darab = usize::from(self.u16(eltolas)?);
        let mut mezok = HashMap::new();
        for sorszam in 0..darab {
            let bejegyzes = eltolas.checked_add(2 + sorszam * 12)?;
            let cimke = self.u16(bejegyzes)?;
            let tipus = self.u16(bejegyzes + 2)?;
            let mennyiseg = self.u32(bejegyzes + 4)?;
            // az ismeretlen típusú bejegyzés a TIFF szerint átugrandó, a többi attól még érvényes
            let Some(egy) = tipus_merete(tipus) else {
                continue;
            };
            let meret = egy.checked_mul(mennyiseg as usize)?;
            let hely = if meret <= 4 {
                bejegyzes + 8
            } else {
                self.u32(bejegyzes + 8)? as usize
            };
            mezok.insert(
                cimke,
                Mezo {
                    tipus,
                    darab: mennyiseg,
                    hely,
                },
            );
        }
        let kovetkezo = self.u32(eltolas + 2 + darab * 12)? as usize;
        Some((mezok, kovetkezo))
    }

    fn szamok(&self, mappa: &Mappa, cimke: u16) -> Vec<f64> {
        match mappa.get(&cimke) {
            Some(mezo) => (0..mezo.darab as usize)
                .map_while(|sorszam| self.szam(mezo, sorszam))
                .collect(),
            None => Vec::new(),
        }
    }

    fn szam(&self, mezo: &Mezo, sorszam: usize) -> Option<f64> {
        let lepes = tipus_merete(mezo.tipus)?;
        let hely = mezo.hely.checked_add(sorszam.checked_mul(lepes)?)?;
        let ertek = match mezo.tipus {
            1 | 2 | 6 | 7 => f64::from(*self.bajtok.get(hely)?),
            3 => f64::from(self.u16(hely)?),
            8 => f64::from(self.u16(hely)? as i16),
            4 | 13 => f64::from(self.u32(hely)?),
            9 => f64::from(self.u32(hely)? as i32),
            5 | 10 => {
                let elojeles = mezo.tipus == 10;
                let szam = |h: usize| -> Option<f64> {
                    let nyers = self.u32(h)?;
                    Some(if elojeles {
                        f64::from(nyers as i32)
                    } else {
                        f64::from(nyers)
                    })
                };
                let nevezo = szam(hely + 4)?;
                (nevezo != 0.0).then(|| szam(hely).unwrap_or(0.0) / nevezo)?
            }
            11 => f64::from(f32::from_bits(self.u32(hely)?)),
            12 => {
                let nyolc = self.bajtok.get(hely..hely + 8)?;
                let mut tomb = [0_u8; 8];
                tomb.copy_from_slice(nyolc);
                if self.kis_bajt_elol {
                    f64::from_le_bytes(tomb)
                } else {
                    f64::from_be_bytes(tomb)
                }
            }
            _ => return None,
        };
        Some(ertek)
    }

    fn egesz(&self, mappa: &Mappa, cimke: u16) -> Option<u32> {
        let elso = *self.szamok(mappa, cimke).first()?;
        (elso >= 0.0).then_some(elso as u32)
    }
}

fn tipus_merete(tipus: u16) -> Option<usize> {
    match tipus {
        1 | 2 | 6 | 7 => Some(1),
        3 | 8 => Some(2),
        4 | 9 | 11 | 13 => Some(4),
        5 | 10 | 12 => Some(8),
        _ => None,
    }
}

fn mappak(tarolo: &Tarolo, elso: usize) -> Vec<Mappa> {
    let mut ki = Vec::new();
    let mut varakozok = vec![elso];
    while let Some(eltolas) = varakozok.pop() {
        if eltolas == 0 || ki.len() >= 32 {
            continue;
        }
        let Some((mappa, kovetkezo)) = tarolo.mappa(eltolas) else {
            continue;
        };
        varakozok.extend(tarolo.szamok(&mappa, 330).iter().map(|al| *al as usize));
        if kovetkezo != 0 {
            varakozok.push(kovetkezo);
        }
        ki.push(mappa);
    }
    ki
}

fn demozaikol(bajtok: &[u8]) -> Result<(RgbImage, Orientation), String> {
    let kis_bajt_elol = match bajtok.get(..2) {
        Some(b"II") => true,
        Some(b"MM") => false,
        _ => return Err("nem TIFF-tárolós nyers fájl".to_string()),
    };
    let tarolo = Tarolo {
        bajtok,
        kis_bajt_elol,
    };
    if tarolo.u16(2) != Some(42) {
        return Err("nem TIFF-tárolós nyers fájl".to_string());
    }
    let elso = tarolo.u32(4).ok_or("sérült TIFF-fejléc")? as usize;
    let osszes = mappak(&tarolo, elso);
    let tajolas = osszes
        .iter()
        .find_map(|m| tarolo.egesz(m, 274))
        .and_then(|e| u8::try_from(e).ok())
        .and_then(Orientation::from_exif)
        .unwrap_or(Orientation::NoTransforms);
    let mut jeloltek: Vec<&Mappa> = osszes
        .iter()
        .filter(|m| matches!(tarolo.egesz(m, 262), Some(32803 | 34892)))
        .collect();
    jeloltek.sort_by_key(|m| {
        std::cmp::Reverse(
            u64::from(tarolo.egesz(m, 256).unwrap_or(0))
                * u64::from(tarolo.egesz(m, 257).unwrap_or(0)),
        )
    });
    let mut elso_hiba = "nincs nyers térkép a fájlban".to_string();
    for mappa in jeloltek {
        match terkep(&tarolo, mappa, osszes.first()) {
            Ok(kep) => return Ok((kep, tajolas)),
            Err(hiba) => {
                if elso_hiba.starts_with("nincs") {
                    elso_hiba = hiba;
                }
            }
        }
    }
    Err(elso_hiba)
}

fn terkep(tarolo: &Tarolo, mappa: &Mappa, ifd0: Option<&Mappa>) -> Result<RgbImage, String> {
    let szel = tarolo.egesz(mappa, 256).ok_or("hiányzó képszélesség")?;
    let mag = tarolo.egesz(mappa, 257).ok_or("hiányzó képmagasság")?;
    if szel == 0 || mag == 0 || u64::from(szel) * u64::from(mag) > MAX_KEPPONT {
        return Err("hibás képméret".to_string());
    }
    if tarolo.egesz(mappa, 259).unwrap_or(1) != 1 {
        return Err("tömörített nyers kép, csak tömörítetlen nyitható meg".to_string());
    }
    let bitek = tarolo.egesz(mappa, 258).unwrap_or(16);
    if !(8..=16).contains(&bitek) {
        return Err(format!("{bitek} bites nyers minta nem nyitható meg"));
    }
    let mintak = tarolo.egesz(mappa, 277).unwrap_or(1);
    if mintak != 1 && mintak != 3 {
        return Err(format!("{mintak} mintás nyers térkép nem nyitható meg"));
    }
    if tarolo.egesz(mappa, 284).unwrap_or(1) != 1 {
        return Err("sík szerint bontott nyers térkép nem nyitható meg".to_string());
    }
    // színadat (DNG-változat, semleges pont vagy mátrix) nélkül a kép zöldes lenne: a gyártói
    // kameratáblák nincsenek meg, ezért inkább a helykitöltő marad
    let van_szinadat = [50706, 50721, 50728]
        .iter()
        .any(|cimke| mappa.contains_key(cimke) || ifd0.is_some_and(|m| m.contains_key(cimke)));
    if mintak == 1 && !van_szinadat {
        return Err("a nyers fájl színadatai hiányoznak".to_string());
    }
    let nyers = mintakat_olvas(tarolo, mappa, szel, mag, bitek, mintak)?;
    let fekete = tarolo.szamok(mappa, 50714).first().copied().unwrap_or(0.0);
    let mut feher = tarolo
        .szamok(mappa, 50717)
        .first()
        .copied()
        .unwrap_or_else(|| f64::from((1_u32 << bitek) - 1));
    // A LibRaw a fehérpontot a legnagyobb tényleges mintára húzza le, ha az eléri
    // a névleges fehérpont 75 százalékát (adjust_maximum_thr alapértéke 0,75).
    let legnagyobb = f64::from(nyers.iter().copied().max().unwrap_or(0));
    if legnagyobb < feher && legnagyobb - fekete >= (feher - fekete) * 0.75 {
        feher = legnagyobb;
    }
    if feher <= fekete {
        return Err("hibás fekete és fehér szint".to_string());
    }
    let szintek =
        |ertek: u16| ((f64::from(ertek) - fekete) / (feher - fekete)).clamp(0.0, 1.0) as f32;
    let minta = if mintak == 1 {
        Some(cfa_minta(tarolo, mappa)?)
    } else {
        None
    };
    let erosites = feheregyensuly(tarolo, mappa, ifd0);
    let atalakitas = szin_matrix(tarolo, mappa, ifd0);
    let sor = |y: u32| {
        linearis_sor(
            &nyers,
            (szel, mag),
            y,
            minta.as_ref(),
            &szintek,
            erosites,
            &atalakitas,
        )
    };
    // Automatikus fényerő: közös szorzó a görbe előtt úgy, hogy csatornánként a
    // képpontok legfeljebb 1 százaléka legyen túlvezérelt, a LibRaw szerint.
    let mut hisztogram = vec![0_u32; 3 * 8192];
    for y in 0..mag {
        for keppont in sor(y) {
            for (csatorna, ertek) in keppont.iter().enumerate() {
                let rekesz = (ertek.clamp(0.0, 1.0) * 8191.0) as usize;
                hisztogram[csatorna * 8192 + rekesz] += 1;
            }
        }
    }
    let szoro = fenyero_szoro(&hisztogram, u64::from(szel) * u64::from(mag));
    let mut keppontok: Vec<u8> = Vec::with_capacity(szel as usize * mag as usize * 3);
    for y in 0..mag {
        for keppont in sor(y) {
            keppontok.extend(keppont.map(|e| gamma(e * szoro)));
        }
    }
    RgbImage::from_raw(szel, mag, keppontok).ok_or_else(|| "hibás képpuffer".to_string())
}

fn fenyero_szoro(hisztogram: &[u32], keppontok: u64) -> f32 {
    let hatar = (keppontok / 100).max(1);
    let mut szoro = 256.0_f32;
    for csatorna in 0..3 {
        let mut osszeg = 0_u64;
        for rekesz in (0..8192).rev() {
            osszeg += u64::from(hisztogram[csatorna * 8192 + rekesz]);
            if osszeg > hatar {
                let ertek = (rekesz + 1).max(33) as f32 / 8192.0;
                szoro = szoro.min(1.0 / ertek);
                break;
            }
        }
    }
    szoro.clamp(1.0, 256.0)
}

struct Minta(usize, usize, Vec<usize>);

fn cfa_minta(tarolo: &Tarolo, mappa: &Mappa) -> Result<Minta, String> {
    let meret = tarolo.szamok(mappa, 33421);
    let Some(mezo) = mappa.get(&33422) else {
        return Err("hiányzó CFA-minta".to_string());
    };
    // legfeljebb 64x64-es minta; sérült fájl hamis darabszáma így nem akasztja meg a programot
    let csatornak: Vec<usize> = (0..mezo.darab.min(64 * 64) as usize)
        .filter_map(|i| tarolo.bajtok.get(mezo.hely + i).map(|e| usize::from(*e)))
        .collect();
    let mag = meret.first().copied().unwrap_or(2.0) as usize;
    let szel = meret.get(1).copied().unwrap_or(2.0) as usize;
    if !(1..=64).contains(&szel)
        || !(1..=64).contains(&mag)
        || csatornak.len() < szel * mag
        || csatornak.iter().any(|c| *c > 2)
    {
        return Err("hibás CFA-minta".to_string());
    }
    Ok(Minta(szel, mag, csatornak))
}

fn linearis_sor(
    nyers: &[u16],
    (szel, mag): (u32, u32),
    y: u32,
    minta: Option<&Minta>,
    szintek: &impl Fn(u16) -> f32,
    erosites: [f32; 3],
    atalakitas: &[[f32; 3]; 3],
) -> Vec<[f32; 3]> {
    let mut ki = Vec::with_capacity(szel as usize);
    for x in 0..szel {
        let linearis = match minta {
            None => {
                let hely = ((y * szel + x) * 3) as usize;
                [
                    szintek(nyers[hely]),
                    szintek(nyers[hely + 1]),
                    szintek(nyers[hely + 2]),
                ]
            }
            Some(minta) => {
                let (szel_i, mag_i) = (i64::from(szel), i64::from(mag));
                let (x_i, y_i) = (i64::from(x), i64::from(y));
                let csatorna = |x: i64, y: i64| -> usize {
                    let sor = y.rem_euclid(minta.1 as i64) as usize;
                    let oszlop = x.rem_euclid(minta.0 as i64) as usize;
                    minta.2[sor * minta.0 + oszlop]
                };
                let ertek = |x: i64, y: i64| -> f32 {
                    szintek(
                        nyers[(y.clamp(0, mag_i - 1) * szel_i + x.clamp(0, szel_i - 1)) as usize],
                    )
                };
                let sajat = csatorna(x_i, y_i);
                let mut keppont = [0.0_f32; 3];
                keppont[sajat] = ertek(x_i, y_i);
                for (c, hely) in keppont.iter_mut().enumerate() {
                    if c != sajat {
                        *hely = szomszed_atlag(x_i, y_i, szel_i, mag_i, c, &csatorna, &ertek);
                    }
                }
                keppont
            }
        };
        let feherrel = std::array::from_fn(|i| (linearis[i] * erosites[i]).min(1.0));
        ki.push(matrix_szorzas(atalakitas, feherrel));
    }
    ki
}

fn szomszed_atlag(
    x: i64,
    y: i64,
    szel: i64,
    mag: i64,
    csatorna: usize,
    minta: &impl Fn(i64, i64) -> usize,
    ertek: &impl Fn(i64, i64) -> f32,
) -> f32 {
    for sugar in 1_i64..=2 {
        let mut osszeg = 0.0_f32;
        let mut darab = 0_u32;
        for dy in -sugar..=sugar {
            for dx in -sugar..=sugar {
                if (dx != 0 || dy != 0)
                    && (0..szel).contains(&(x + dx))
                    && (0..mag).contains(&(y + dy))
                    && minta(x + dx, y + dy) == csatorna
                {
                    osszeg += ertek(x + dx, y + dy);
                    darab += 1;
                }
            }
        }
        if darab > 0 {
            return osszeg / darab as f32;
        }
    }
    0.0
}

/// Előbb a térkép mappájában, aztán az IFD0-ban keresett értékek.
fn szamok_keres(tarolo: &Tarolo, mappa: &Mappa, ifd0: Option<&Mappa>, cimke: u16) -> Vec<f64> {
    let sajat = tarolo.szamok(mappa, cimke);
    match ifd0 {
        Some(ifd0) if sajat.is_empty() => tarolo.szamok(ifd0, cimke),
        _ => sajat,
    }
}

fn feheregyensuly(tarolo: &Tarolo, mappa: &Mappa, ifd0: Option<&Mappa>) -> [f32; 3] {
    let semleges = szamok_keres(tarolo, mappa, ifd0, 50728);
    if semleges.len() >= 3 && semleges[..3].iter().all(|ertek| *ertek > 0.0) {
        [
            (semleges[1] / semleges[0]) as f32,
            1.0,
            (semleges[1] / semleges[2]) as f32,
        ]
    } else {
        [1.0, 1.0, 1.0]
    }
}

fn szin_matrix(tarolo: &Tarolo, mappa: &Mappa, ifd0: Option<&Mappa>) -> [[f32; 3]; 3] {
    let matrix = szamok_keres(tarolo, mappa, ifd0, 50721);
    if matrix.len() < 9 {
        return [[1.0, 0.0, 0.0], [0.0, 1.0, 0.0], [0.0, 0.0, 1.0]];
    }
    let kamera: [[f64; 3]; 3] =
        std::array::from_fn(|sor| std::array::from_fn(|oszlop| matrix[sor * 3 + oszlop]));
    // LibRaw oldali normálás: a kamera irányú mátrix sorai egyre normálva.
    let srgb_xyz = [
        [0.4124, 0.3576, 0.1805],
        [0.2126, 0.7152, 0.0722],
        [0.0193, 0.1192, 0.9505],
    ];
    let mut kamera_irany: [[f64; 3]; 3] = std::array::from_fn(|sor| {
        std::array::from_fn(|oszlop| {
            (0..3)
                .map(|k| kamera[sor][k] * srgb_xyz[k][oszlop])
                .sum::<f64>()
        })
    });
    for sor in &mut kamera_irany {
        let osszeg: f64 = sor.iter().sum();
        if osszeg.abs() > 1e-9 {
            sor.iter_mut().for_each(|ertek| *ertek /= osszeg);
        }
    }
    let Some(vissza) = megfordit(kamera_irany) else {
        return [[1.0, 0.0, 0.0], [0.0, 1.0, 0.0], [0.0, 0.0, 1.0]];
    };
    let ki: [[f32; 3]; 3] =
        std::array::from_fn(|sor| std::array::from_fn(|oszlop| vissza[sor][oszlop] as f32));
    ki
}

fn megfordit(m: [[f64; 3]; 3]) -> Option<[[f64; 3]; 3]> {
    let det = m[0][0] * (m[1][1] * m[2][2] - m[1][2] * m[2][1])
        - m[0][1] * (m[1][0] * m[2][2] - m[1][2] * m[2][0])
        + m[0][2] * (m[1][0] * m[2][1] - m[1][1] * m[2][0]);

    if det.abs() < 1e-12 {
        return None;
    }
    let mut ki = [[0.0; 3]; 3];
    for (oszlop, ki_sor) in ki.iter_mut().enumerate() {
        for (sor, ertek) in ki_sor.iter_mut().enumerate() {
            let (a, b) = ((sor + 1) % 3, (sor + 2) % 3);
            let (c, d) = ((oszlop + 1) % 3, (oszlop + 2) % 3);
            *ertek = (m[a][c] * m[b][d] - m[a][d] * m[b][c]) / det;
        }
    }
    Some(ki)
}

fn matrix_szorzas(matrix: &[[f32; 3]; 3], vektor: [f32; 3]) -> [f32; 3] {
    std::array::from_fn(|sor| (0..3).map(|k| matrix[sor][k] * vektor[k]).sum::<f32>())
}

// A görbe a BT.709, a rawpy és a LibRaw alapértéke, nem az sRGB görbe.
fn gamma(ertek: f32) -> u8 {
    let vagott = ertek.clamp(0.0, 1.0);
    let kodolt = if vagott < 0.018 {
        vagott * 4.5
    } else {
        1.099 * vagott.powf(0.45) - 0.099
    };
    (kodolt * 255.0).round() as u8
}

fn mintakat_olvas(
    tarolo: &Tarolo,
    mappa: &Mappa,
    szel: u32,
    mag: u32,
    bitek: u32,
    mintak: u32,
) -> Result<Vec<u16>, String> {
    let darab = (szel as usize)
        .checked_mul(mag as usize)
        .and_then(|ertek| ertek.checked_mul(mintak as usize))
        .ok_or("hibás képméret")?;
    let mut ki = vec![0_u16; darab];
    let csempe_szel = tarolo.egesz(mappa, 322);
    let (resz_szel, resz_mag, helyek) = if let Some(csempe_szel) = csempe_szel {
        let csempe_mag = tarolo.egesz(mappa, 323).ok_or("hiányzó csempe magassága")?;
        (csempe_szel, csempe_mag, tarolo.szamok(mappa, 324))
    } else {
        let sorok = tarolo.egesz(mappa, 278).unwrap_or(mag).clamp(1, mag);
        (szel, sorok, tarolo.szamok(mappa, 273))
    };
    if helyek.is_empty() || resz_szel == 0 || resz_mag == 0 || resz_szel > 65536 || resz_mag > 65536
    {
        return Err("hiányzó képrész".to_string());
    }
    // egyes gyártók a 10-14 bites mintát 16 bites szóban tárolják: a részek bájtszáma dönt
    let meret_cimke = if csempe_szel.is_some() { 325 } else { 279 };
    let szavakban = u64::from(resz_szel) * u64::from(resz_mag) * u64::from(mintak) * 2;
    let bitek = match tarolo.szamok(mappa, meret_cimke).first() {
        Some(meret) if (9..16).contains(&bitek) && *meret >= szavakban as f64 => 16,
        _ => bitek,
    };
    let reszek_sorban = szel.div_ceil(resz_szel);
    if helyek.len() < (reszek_sorban * mag.div_ceil(resz_mag)) as usize {
        return Err("hiányzó képrész".to_string());
    }
    for (sorszam, hely) in helyek.iter().enumerate() {
        let kezdo_x = (sorszam as u32 % reszek_sorban) * resz_szel;
        let kezdo_y = (sorszam as u64 / u64::from(reszek_sorban)) * u64::from(resz_mag);
        if kezdo_y >= u64::from(mag) {
            break;
        }
        let kezdo_y = kezdo_y as u32;
        reszt_olvas(
            tarolo,
            *hely as usize,
            resz_szel,
            resz_mag.min(mag - kezdo_y),
            bitek,
            mintak,
            |x, y, minta, ertek| {
                let (cel_x, cel_y) = (kezdo_x + x, kezdo_y + y);
                if cel_x < szel && cel_y < mag {
                    ki[((cel_y * szel + cel_x) * mintak + minta) as usize] = ertek as u16;
                }
            },
        )?;
    }
    Ok(ki)
}

fn reszt_olvas(
    tarolo: &Tarolo,
    kezdet: usize,
    szel: u32,
    mag: u32,
    bitek: u32,
    mintak: u32,
    mut atad: impl FnMut(u32, u32, u32, u32),
) -> Result<(), String> {
    let sor_bajt = (u64::from(szel) * u64::from(mintak) * u64::from(bitek)).div_ceil(8) as usize;
    for y in 0..mag {
        let sor = kezdet
            .checked_add(y as usize * sor_bajt)
            .ok_or("hibás képrész")?;
        let mut bit_hely = 0_usize;
        for x in 0..szel {
            for minta in 0..mintak {
                let ertek = if bitek == 8 || bitek == 16 {
                    let hely = sor + (x * mintak + minta) as usize * (bitek as usize / 8);
                    if bitek == 8 {
                        u32::from(*tarolo.bajtok.get(hely).ok_or("csonka nyers térkép")?)
                    } else {
                        u32::from(tarolo.u16(hely).ok_or("csonka nyers térkép")?)
                    }
                } else {
                    csomagolt(tarolo.bajtok, sor, bit_hely, bitek)?
                };
                bit_hely += bitek as usize;
                atad(x, y, minta, ertek);
            }
        }
    }
    Ok(())
}

fn csomagolt(bajtok: &[u8], sor: usize, bit_hely: usize, bitek: u32) -> Result<u32, String> {
    let mut ertek = 0_u32;
    for bit in 0..bitek as usize {
        let hely = bit_hely + bit;
        let bajt = bajtok.get(sor + hely / 8).ok_or("csonka nyers térkép")?;
        ertek = (ertek << 1) | u32::from((bajt >> (7 - hely % 8)) & 1);
    }
    Ok(ertek)
}

#[cfg(test)]
#[path = "nyers_tesztek.rs"]
mod tesztek;
