//! JPEG fejléc-kivonat, DQT minőségbecslés és SOF mintavétel-utótag (#905, PicasaPy `jpeg_quality.py`).

use std::io::{Read, Seek, SeekFrom};

const EXIF_KORLAT: usize = 16 * 1024 * 1024;
const MEZO_KORLAT: u64 = 1024 * 1024;
const JELOLO_ABLAK: u64 = 512;

/// Az IJG-féle JPEG-fényességi kvantálótábla természetes sorrendben.
const FENYESSEG_IJG: [u16; 64] = [
    16, 11, 10, 16, 24, 40, 51, 61, 12, 12, 14, 19, 26, 58, 60, 55, 14, 13, 16, 24, 40, 57, 69, 56,
    14, 17, 22, 29, 51, 87, 80, 62, 18, 22, 37, 56, 68, 109, 103, 77, 24, 35, 55, 64, 81, 104, 113,
    92, 49, 64, 78, 87, 103, 121, 120, 101, 72, 92, 95, 98, 112, 100, 103, 99,
];

/// Az IJG-féle JPEG-színtábla természetes sorrendben.
const SZIN_IJG: [u16; 64] = [
    17, 18, 24, 47, 99, 99, 99, 99, 18, 21, 26, 66, 99, 99, 99, 99, 24, 26, 56, 99, 99, 99, 99, 99,
    47, 66, 99, 99, 99, 99, 99, 99, 99, 99, 99, 99, 99, 99, 99, 99, 99, 99, 99, 99, 99, 99, 99, 99,
    99, 99, 99, 99, 99, 99, 99, 99, 99, 99, 99, 99, 99, 99, 99, 99,
];

const CIKKCAKK: [usize; 64] = [
    0, 1, 8, 16, 9, 2, 3, 10, 17, 24, 32, 25, 18, 11, 4, 5, 12, 19, 26, 33, 40, 48, 41, 34, 27, 20,
    13, 6, 7, 14, 21, 28, 35, 42, 49, 56, 57, 50, 43, 36, 29, 22, 15, 23, 30, 37, 44, 51, 58, 59,
    52, 45, 38, 31, 39, 46, 53, 60, 61, 54, 47, 55, 62, 63,
];

pub(crate) struct JpegFejlecInfo {
    pub(crate) icc_profil: bool,
    pub(crate) minoseg: Option<String>,
}

/// JPEG fejlécszegmensekből ICC-profilt és minőségbecslést számol az `SOS`/`EOI` jelölőig.
pub(crate) fn jpeg_icc_es_minoseg(bajtok: &[u8]) -> JpegFejlecInfo {
    if !bajtok.starts_with(b"\xff\xd8") {
        return JpegFejlecInfo {
            icc_profil: false,
            minoseg: None,
        };
    }
    let mut hely = 2usize;
    let mut minoseg: Option<i64> = None;
    let mut utotag = "";
    let mut icc_profil = false;

    while hely < bajtok.len() {
        let Some(jelolo) = kovetkezo_jpeg_jelolo(bajtok, &mut hely) else {
            break;
        };
        if matches!(jelolo, 0xda | 0xd9) {
            break;
        }
        if jelolo == 0x00 || (0xd0..=0xd7).contains(&jelolo) || jelolo == 0x01 {
            continue;
        }
        let Some(hossz) = crate::be_u16(bajtok, hely).map(usize::from) else {
            break;
        };
        if hossz < 2 {
            break;
        }
        let Some(adatkezdet) = hely.checked_add(2) else {
            break;
        };
        let Some(veg) = hely.checked_add(hossz) else {
            break;
        };
        let Some(adat) = bajtok.get(adatkezdet..veg) else {
            break;
        };
        if jelolo == 0xe2 && adat.starts_with(b"ICC_PROFILE\0") {
            icc_profil = true;
        } else if jelolo == 0xdb {
            let becsles = utolso_dqt_becsles(adat);
            if becsles != 0 {
                minoseg = Some(becsles);
            }
        } else if crate::jpeg_sof_jelolo(jelolo) {
            utotag = mintavetel_utotag(adat);
        }
        hely = veg;
    }

    JpegFejlecInfo {
        icc_profil,
        minoseg: minoseg.filter(|m| *m != 0).map(|m| format!("{m}{utotag}")),
    }
}

fn kovetkezo_jpeg_jelolo(bajtok: &[u8], hely: &mut usize) -> Option<u8> {
    let par = bajtok.get(*hely..*hely + 2)?;
    if par[0] != 0xff {
        return None;
    }
    *hely += 1;
    while bajtok.get(*hely) == Some(&0xff) {
        *hely += 1;
    }
    let jelolo = *bajtok.get(*hely)?;
    *hely += 1;
    Some(jelolo)
}

fn utolso_dqt_becsles(szegmens: &[u8]) -> i64 {
    if szegmens.len() < 64 {
        return 0;
    }
    let mut hely = 0usize;
    let mut becsles = 0i64;
    while hely < szegmens.len() {
        let pq_tq = szegmens[hely];
        hely += 1;
        let elem_bajt = if (pq_tq >> 4) != 0 { 2usize } else { 1usize };
        let Some(veg) = hely.checked_add(64 * elem_bajt) else {
            break;
        };
        if veg > szegmens.len() {
            break;
        }
        let mut elemek = [0u16; 64];
        for (i, cel) in elemek.iter_mut().enumerate() {
            let tol = hely + i * elem_bajt;
            *cel = if elem_bajt == 2 {
                u16::from_be_bytes([szegmens[tol], szegmens[tol + 1]])
            } else {
                u16::from(szegmens[tol])
            };
        }
        hely = veg;
        let tq = usize::from(pq_tq & 0x0f);
        becsles = if tq < 2 {
            dqt_tabla_becsles(&elemek, tq)
        } else {
            0
        };
    }
    becsles
}

fn dqt_tabla_becsles(elemek: &[u16; 64], tq: usize) -> i64 {
    if elemek.iter().all(|elem| *elem == 1) {
        return 100;
    }
    let standard = if tq == 0 { &FENYESSEG_IJG } else { &SZIN_IJG };
    let osszeg: f64 = elemek
        .iter()
        .enumerate()
        .map(|(i, q)| 100.0 * f64::from(*q) / f64::from(standard[CIKKCAKK[i]]))
        .sum();
    let atlag = osszeg / 64.0;
    let ertek = if atlag > 100.0 {
        5000.0 / atlag
    } else {
        (200.0 - atlag) * 0.5
    };
    minoseg_kerekitese(ertek)
}

fn minoseg_kerekitese(ertek: f64) -> i64 {
    ertek.round_ties_even() as i64
}

fn mintavetel_utotag(szegmens: &[u8]) -> &'static str {
    let Some(db) = szegmens.get(5).copied().map(usize::from) else {
        return "";
    };
    if szegmens.len() < 6 + 3 * db {
        return "";
    }
    if db == 1 {
        return " (444)";
    }
    if db != 3 && db != 4 {
        return "";
    }
    let faktor = |i: usize| -> (u8, u8) {
        let b = szegmens[6 + 3 * i + 1];
        (b >> 4, b & 0x0f)
    };
    let elso = faktor(0);
    if faktor(1) != (1, 1) || faktor(2) != (1, 1) {
        return "";
    }
    if db == 4 && faktor(3) != elso {
        return "";
    }
    match elso {
        (1, 1) => " (444)",
        (2, 1) => " (422)",
        (1, 2) if db == 3 => " (422)",
        (2, 2) => " (411)",
        _ => "",
    }
}

/// Folyamból csak az EXIF/XMP/ICC/DQT/SOF szegmenseket olvassa ki az `SOS` jelölőig.
pub(crate) fn jpeg_kivonat_folyambol(mut olvaso: impl Read + Seek) -> Option<Vec<u8>> {
    let hossz = olvaso.seek(SeekFrom::End(0)).ok()?;
    olvaso.seek(SeekFrom::Start(0)).ok()?;
    let mut kivonat = Vec::from(*b"\xff\xd8");
    let mut hely = 2_u64;
    loop {
        let jelolo = folyam_jpeg_jelolo(&mut olvaso, hossz, &mut hely)?;
        if (0x01..=0xbf).contains(&jelolo) {
            return None;
        }
        if jelolo != 0xda && crate::jpeg_hossz_nelkuli_jelolo(jelolo) {
            continue;
        }
        let mut h_bajt = [0u8; 2];
        olvaso.seek(SeekFrom::Start(hely)).ok()?;
        olvaso.read_exact(&mut h_bajt).ok()?;
        let seg_hossz = u64::from(u16::from_be_bytes(h_bajt));
        if jelolo == 0xda {
            let veg = hely.checked_add(seg_hossz.max(2))?;
            if veg > hossz {
                return None;
            }
            let fej = olvas_pontosan(&mut olvaso, hely, seg_hossz.max(2))?;
            hozzafuz(&mut kivonat, &[0xff, jelolo])?;
            hozzafuz(&mut kivonat, &fej)?;
            return Some(kivonat);
        }
        let veg = hely.checked_add(seg_hossz.max(2))?;
        if veg > hossz {
            return None;
        }
        let tartani = matches!(jelolo, 0xe1 | 0xe2 | 0xdb) || crate::jpeg_sof_jelolo(jelolo);
        if tartani && seg_hossz >= 2 {
            let szegmens = olvas_pontosan(&mut olvaso, hely, seg_hossz)?;
            hozzafuz(&mut kivonat, &[0xff, jelolo])?;
            hozzafuz(&mut kivonat, &szegmens)?;
        }
        hely = veg;
    }
}

fn hozzafuz(kivonat: &mut Vec<u8>, bajtok: &[u8]) -> Option<()> {
    let uj = kivonat.len().checked_add(bajtok.len())?;
    (uj <= EXIF_KORLAT).then(|| kivonat.extend_from_slice(bajtok))
}

fn olvas_pontosan(olvaso: &mut (impl Read + Seek), hely: u64, db: u64) -> Option<Vec<u8>> {
    olvaso.seek(SeekFrom::Start(hely)).ok()?;
    let mut v = vec![0u8; usize::try_from(db).ok()?];
    olvaso.read_exact(&mut v).ok()?;
    Some(v)
}

fn folyam_jpeg_jelolo(olvaso: &mut (impl Read + Seek), hossz: u64, hely: &mut u64) -> Option<u8> {
    let hatar = hely.checked_add(MEZO_KORLAT)?;
    while *hely < hatar && *hely < hossz {
        let db = JELOLO_ABLAK.min(hossz.saturating_sub(*hely));
        olvaso.seek(SeekFrom::Start(*hely)).ok()?;
        let mut ablak = vec![0u8; usize::try_from(db).ok()?];
        olvaso.read_exact(&mut ablak).ok()?;
        let mut ablakban = 0;
        if let Some(jelolo) = crate::jpeg_kovetkezo_jelolo(&ablak, &mut ablakban) {
            *hely += ablakban as u64;
            return Some(jelolo);
        }
        let megmarad = usize::from(ablak.last() == Some(&0xff));
        if db < JELOLO_ABLAK {
            return None;
        }
        *hely += (ablak.len() - megmarad) as u64;
    }
    None
}

#[cfg(test)]
mod tesztek {
    use super::*;

    #[test]
    fn a_dqt_minoseg_felerteknel_parosra_kerekit() {
        assert_eq!(minoseg_kerekitese(24.5), 24);
    }
}
