mod iras;
pub use iras::{app13_idobelyeggel, felirat_beirva, kulcsszavak_beirva};

#[cfg(test)]
#[path = "iras_tesztek.rs"]
mod iras_tesztek;

/// A PicasaPy által olvasott IPTC- és EXIF-mezők: JPEG-ből és TIFF-ből IPTC is,
/// a szerző és a szerzői jog TIFF, PNG és WebP képből is.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct IptcAdatok {
    /// A JPEG vagy TIFF IPTC képaláírása.
    pub felirat: Option<String>,
    /// A JPEG vagy TIFF IPTC kulcsszavai az eredeti sorrendben.
    pub kulcsszavak: Vec<String>,
    /// Az EXIF szerző mezője.
    pub szerzo: Option<String>,
    /// Az EXIF szerzői jog mezője.
    pub szerzoi_jog: Option<String>,
}

#[derive(Default)]
struct IptcMezok {
    felirat: Vec<Option<Vec<u8>>>,
    kulcsszavak: Vec<Option<Vec<u8>>>,
}

struct JpegMeta<'a> {
    iptc: Option<&'a [u8]>,
    exif: Vec<u8>,
}

/// Kép-bájtokból kiolvassa az IPTC képaláírást és kulcsszavakat, valamint az
/// EXIF szerzőt és szerzői jogot. Az EXIF ASCII típus Latin-1, a BYTE és
/// UNDEFINED típus UTF-8, CP1250, majd Latin-1 szerint dekódol. Fájlt nem nyit.
pub fn olvas(bajtok: &[u8]) -> IptcAdatok {
    if bajtok.starts_with(b"\xff\xd8") {
        let Some(jpeg) = jpeg_meta(bajtok) else {
            return IptcAdatok::default();
        };
        return iptc_adatok(jpeg.iptc, Some(&jpeg.exif));
    }

    if tiff_fejlec_elfogadott(bajtok) {
        let iptc = crate::formatumok::tiff_ifd0_mezo(bajtok, 0x83bb)
            .and_then(|(tipus, adat)| matches!(tipus, 1 | 7).then_some(adat));
        return iptc_adatok(iptc, Some(bajtok));
    }

    if bajtok.starts_with(b"\x89PNG\r\n\x1a\n") {
        let exif = crate::png_exif(bajtok)
            .ok()
            .flatten()
            .or_else(|| crate::xmp::png_nyers_profil_exif(bajtok));
        return iptc_adatok(None, exif.as_deref());
    }

    if bajtok.get(..4) == Some(b"RIFF") && bajtok.get(8..12) == Some(b"WEBP") {
        let exif = crate::formatumok::webp_exif_szelet(bajtok);
        return iptc_adatok(None, exif);
    }

    IptcAdatok::default()
}

fn iptc_adatok(iptc_bajtok: Option<&[u8]>, exif: Option<&[u8]>) -> IptcAdatok {
    let Ok(iptc) = iptc_mezok(iptc_bajtok) else {
        return IptcAdatok::default();
    };
    IptcAdatok {
        felirat: iptc.felirat.first().and_then(Option::as_deref).map(dekodol),
        kulcsszavak: iptc
            .kulcsszavak
            .iter()
            .filter_map(Option::as_deref)
            .map(dekodol)
            .filter(|szo| !szo.is_empty())
            .collect(),
        szerzo: exif.and_then(|adat| exif_szoveg(adat, 315)),
        szerzoi_jog: exif.and_then(|adat| exif_szoveg(adat, 33_432)),
    }
}

fn jpeg_meta(bajtok: &[u8]) -> Option<JpegMeta<'_>> {
    if !bajtok.starts_with(b"\xff\xd8") {
        return None;
    }
    let mut meta = JpegMeta {
        iptc: None,
        exif: Vec::new(),
    };
    let mut hely = 2usize;
    let mut soif_meret = None;
    let mut jfif_felbontas = false;
    // A Pillow a SOF-nál a bájtsorrendben első ICC-darab 14. bájtját olvassa.
    let mut icc_elso: Option<&[u8]> = None;
    let mut talalt_jelolo = false;
    while hely < bajtok.len() {
        if bajtok.get(hely) != Some(&0xff) {
            if !talalt_jelolo {
                return None;
            }
            hely = hely.checked_add(1)?;
            continue;
        }
        while bajtok.get(hely) == Some(&0xff) {
            hely = hely.checked_add(1)?;
        }
        let jelolo = *bajtok.get(hely)?;
        hely = hely.checked_add(1)?;
        if jelolo == 0x00 {
            talalt_jelolo = true;
            continue;
        }
        talalt_jelolo = true;
        if !jpeg_jelolo_ismert(jelolo) {
            return None;
        }
        if jpeg_jelolo_hossz_nelkuli(jelolo) {
            continue;
        }
        let hossz = usize::from(be_u16(bajtok, hely)?);
        let hossz_vege = hely.checked_add(2)?;
        if hossz < 2 {
            if jpeg_sof_jelolo(jelolo) {
                return None;
            }
            if jelolo == 0xda {
                return jpeg_meta_ervenyes(soif_meret, jfif_felbontas, &meta.exif).then_some(meta);
            }
            hely = hossz_vege;
            continue;
        }
        let veg = hely.checked_add(hossz)?;
        let adat = bajtok.get(hossz_vege..veg)?;
        if jpeg_app_tul_rovid(jelolo, adat) {
            return None;
        }
        if jelolo == 0xe0 && jpeg_jfif_felbontas(adat) {
            jfif_felbontas = true;
        } else if jelolo == 0xe1 {
            if adat.starts_with(b"Exif\0\0") {
                if meta.exif.is_empty() {
                    meta.exif.extend_from_slice(adat);
                } else {
                    // A Pillow az első blokkot teljesen, a későbbieket egy előtag nélkül fűzi össze.
                    meta.exif.extend_from_slice(adat.get(6..)?);
                }
            }
        } else if jelolo == 0xe2 && adat.starts_with(b"ICC_PROFILE\0") {
            icc_elso = Some(icc_elso.map_or(adat, |eddigi| eddigi.min(adat)));
        } else if jelolo == 0xed {
            match photoshop_iptc(adat) {
                Ok(Some(iptc)) => meta.iptc = Some(iptc),
                Ok(None) => {}
                Err(()) => return None,
            }
        }
        if jelolo == 0xdb && !jpeg_dqt_ervenyes(adat) {
            return None;
        }
        if jelolo == 0xda {
            return jpeg_meta_ervenyes(soif_meret, jfif_felbontas, &meta.exif).then_some(meta);
        }
        if jpeg_sof_jelolo(jelolo) {
            if icc_elso.take().is_some_and(|darab| darab.len() < 14) {
                return None;
            }
            let meret = jpeg_sof_meret(adat)?;
            soif_meret = Some(meret);
        }
        hely = veg;
    }
    None
}

fn jpeg_jelolo_ismert(jelolo: u8) -> bool {
    jelolo == 0xc8
        || matches!(jelolo, 0xc0..=0xc7 | 0xc9..=0xcf | 0xd0..=0xdf | 0xe0..=0xef | 0xf0..=0xfd | 0xfe)
}

fn jpeg_jelolo_hossz_nelkuli(jelolo: u8) -> bool {
    jelolo == 0xc8 || matches!(jelolo, 0xd0..=0xd9 | 0xf0..=0xfd)
}

/// A Pillow a JFIF APP0 és az Adobe APP14 adatából az 5. eltolástól két bájtot
/// feltétel nélkül olvas: ha ezek hiányoznak, a kép meg sem nyílik.
fn jpeg_app_tul_rovid(jelolo: u8, adat: &[u8]) -> bool {
    let elotag: &[u8] = match jelolo {
        0xe0 => b"JFIF",
        0xee => b"Adobe",
        _ => return false,
    };
    adat.len() < 7 && adat.starts_with(elotag)
}

fn jpeg_sof_meret(adat: &[u8]) -> Option<(u16, u16)> {
    let &pontossag = adat.first()?;
    let magassag = be_u16(adat, 1)?;
    let szelesseg = be_u16(adat, 3)?;
    let &retegek = adat.get(5)?;
    let retegek = usize::from(retegek);
    (pontossag == 8 && matches!(retegek, 1 | 3 | 4) && (adat.len() - 6).is_multiple_of(3))
        .then_some((magassag, szelesseg))
}

fn jpeg_meta_ervenyes(soif_meret: Option<(u16, u16)>, jfif_felbontas: bool, exif: &[u8]) -> bool {
    let Some((magassag, szelesseg)) = soif_meret else {
        return false;
    };
    let pixelszam = u64::from(magassag).checked_mul(u64::from(szelesseg));
    let meret_ervenyes = magassag != 0
        && szelesseg != 0
        && pixelszam.is_some_and(|ertek| ertek <= super::PILLOW_MAX_KEPMERET_PIXELS);
    let exif_ervenyes = !jfif_felbontas || jpeg_exif_ervenyes(exif);
    meret_ervenyes && exif_ervenyes
}

fn jpeg_exif_ervenyes(exif: &[u8]) -> bool {
    let mut tiff_kezdet = 0usize;
    while exif
        .get(tiff_kezdet..)
        .is_some_and(|maradek| maradek.starts_with(b"Exif\0\0"))
    {
        let Some(kovetkezo) = tiff_kezdet.checked_add(6) else {
            return false;
        };
        tiff_kezdet = kovetkezo;
    }
    let Some(tiff) = exif.get(tiff_kezdet..) else {
        return false;
    };
    tiff.is_empty() || (tiff.len() >= 8 && tiff_fejlec_elfogadott(tiff))
}

fn jpeg_jfif_felbontas(adat: &[u8]) -> bool {
    adat.get(..4) == Some(b"JFIF")
        && matches!(adat.get(7), Some(1 | 2))
        && adat.get(8..12).is_some()
}

fn jpeg_dqt_ervenyes(adat: &[u8]) -> bool {
    let mut hely = 0usize;
    while hely < adat.len() {
        let Some(&jelzo) = adat.get(hely) else {
            return false;
        };
        let tabla_hossz = if jelzo / 16 == 0 { 65 } else { 129 };
        let Some(vege) = hely.checked_add(tabla_hossz) else {
            return false;
        };
        if adat.get(hely..vege).is_none() {
            return false;
        }
        hely = vege;
    }
    true
}

fn photoshop_iptc(adat: &[u8]) -> Result<Option<&[u8]>, ()> {
    if !adat.starts_with(b"Photoshop 3.0\0") {
        return Ok(None);
    }
    let mut hely = 14usize;
    let mut iptc = None;
    while let Some(jelzo_veg) = hely.checked_add(4) {
        if adat.get(hely..jelzo_veg) != Some(b"8BIM") {
            break;
        }
        let Some(kod_kezdet) = hely.checked_add(4) else {
            break;
        };
        hely = kod_kezdet;
        let Some(kod) = be_u16(adat, hely) else {
            break;
        };
        let Some(nev_hossz_helye) = hely.checked_add(2) else {
            break;
        };
        hely = nev_hossz_helye;
        let Some(nev_hossz) = adat.get(hely).copied().map(usize::from) else {
            return Err(());
        };
        let Some(nev_veg) = hely
            .checked_add(1)
            .and_then(|kezdet| kezdet.checked_add(nev_hossz))
        else {
            break;
        };
        if adat.get(hely..nev_veg).is_none() {
            break;
        }
        let Some(igazitott_nev_veg) = nev_veg.checked_add(nev_veg & 1) else {
            break;
        };
        if igazitott_nev_veg > adat.len() {
            break;
        }
        hely = igazitott_nev_veg;
        let Some(meret) = be_u32(adat, hely).and_then(|ertek| usize::try_from(ertek).ok()) else {
            break;
        };
        let Some(adatkezdet) = hely.checked_add(4) else {
            break;
        };
        let Some(vart_veg) = adatkezdet.checked_add(meret) else {
            break;
        };
        let eroforras_vege =
            adatkezdet.saturating_add(meret.min(adat.len().saturating_sub(adatkezdet)));
        let Some(eroforras) = adat.get(adatkezdet..eroforras_vege) else {
            break;
        };
        if kod == 0x03ed && eroforras.len() < 14 {
            break;
        }
        if kod == 0x0404 {
            iptc = Some(eroforras);
        }
        let Some(kovetkezo) = vart_veg.checked_add(vart_veg & 1) else {
            break;
        };
        if vart_veg > adat.len() || kovetkezo > adat.len() {
            break;
        }
        hely = kovetkezo;
    }
    Ok(iptc)
}

fn iptc_mezok(adat: Option<&[u8]>) -> Result<IptcMezok, ()> {
    let Some(adat) = adat else {
        return Ok(IptcMezok::default());
    };
    let mut mezok = IptcMezok::default();
    let mut hely = 0usize;
    while hely < adat.len() {
        let maradek = adat.get(hely..).ok_or(())?;
        if maradek.iter().take(5).all(|bajt| *bajt == 0) {
            break;
        }
        if maradek.len() < 3 {
            break;
        }
        if maradek.first() != Some(&0x1c) {
            return Err(());
        }
        let csoport = maradek[1];
        let rekord = maradek[2];
        if !matches!(csoport, 1..=9 | 240) {
            return Err(());
        }
        if maradek.len() >= 4 && maradek[3] > 132 {
            return Err(());
        }
        if (csoport, rekord) == (8, 10) {
            break;
        }
        if maradek.len() < 4 {
            break;
        }
        let hosszelso = maradek[3];
        // A csonka kiterjesztett hosszjelölőnél a PicasaPy megőrzi a korábbi mezőket.
        let (hossz, fejlec_hossz) = if hosszelso == 128 {
            (0usize, 5usize)
        } else if hosszelso > 128 {
            let szamjegyek = usize::from(hosszelso - 128);
            let fejlec_hossz = 5usize.checked_add(szamjegyek).ok_or(())?;
            // A blokk végén félbeszakadt számjegysorból a Pillow a meglévő bájtokból
            // számol méretet: ha az nem nulla, a mező üres, nem hiányzó.
            let (hossz_adat, fejlec_hossz) = match maradek.get(5..fejlec_hossz) {
                Some(teljes) => (teljes, fejlec_hossz),
                None => (maradek.get(5..).unwrap_or_default(), maradek.len()),
            };
            let hossz = hossz_adat.iter().try_fold(0usize, |ertek, bajt| {
                ertek.checked_mul(256)?.checked_add(usize::from(*bajt))
            });
            (hossz.ok_or(())?, fejlec_hossz)
        } else {
            let Some(hosszbajt) = maradek.get(4) else {
                return Err(());
            };
            (usize::from(u16::from_be_bytes([hosszelso, *hosszbajt])), 5)
        };
        let adatkezdet = hely.checked_add(fejlec_hossz).ok_or(())?;
        let olvasott_hossz = hossz.min(adat.len().saturating_sub(adatkezdet));
        let ertek = if hossz == 0 {
            None
        } else {
            let adatveg = adatkezdet.checked_add(olvasott_hossz).ok_or(())?;
            Some(adat.get(adatkezdet..adatveg).ok_or(())?.to_vec())
        };
        match (csoport, rekord) {
            (2, 120) => mezok.felirat.push(ertek),
            (2, 25) => mezok.kulcsszavak.push(ertek),
            _ => {}
        }
        hely = adatkezdet.checked_add(olvasott_hossz).ok_or(())?;
    }
    Ok(mezok)
}

fn dekodol(adat: &[u8]) -> String {
    if let Ok(szoveg) = std::str::from_utf8(adat) {
        return szoveg.to_owned();
    }
    if let Some(szoveg) = cp1250(adat) {
        return szoveg;
    }
    adat.iter().map(|bajt| char::from(*bajt)).collect()
}

fn cp1250(adat: &[u8]) -> Option<String> {
    adat.iter().map(|bajt| cp1250_karakter(*bajt)).collect()
}

fn cp1250_karakter(bajt: u8) -> Option<char> {
    if bajt < 0x80 {
        return Some(char::from(bajt));
    }
    let ertek = CP1250_MAGAS[usize::from(bajt - 0x80)];
    (ertek != '\u{fffd}').then_some(ertek)
}

const CP1250_MAGAS: [char; 128] = [
    '€', '�', '‚', '�', '„', '…', '†', '‡', '�', '‰', 'Š', '‹', 'Ś', 'Ť', 'Ž', 'Ź', '�', '‘', '’',
    '“', '”', '•', '\u{2013}', '\u{2014}', '�', '™', 'š', '›', 'ś', 'ť', 'ž', 'ź', '\u{a0}', 'ˇ',
    '˘', 'Ł', '¤', 'Ą', '¦', '§', '¨', '©', 'Ş', '«', '¬', '\u{ad}', '®', 'Ż', '°', '±', '˛', 'ł',
    '´', 'µ', '¶', '·', '¸', 'ą', 'ş', '»', 'Ľ', '˝', 'ľ', 'ż', 'Ŕ', 'Á', 'Â', 'Ă', 'Ä', 'Ĺ', 'Ć',
    'Ç', 'Č', 'É', 'Ę', 'Ë', 'Ě', 'Í', 'Î', 'Ď', 'Đ', 'Ń', 'Ň', 'Ó', 'Ô', 'Ő', 'Ö', '×', 'Ř', 'Ů',
    'Ú', 'Ű', 'Ü', 'Ý', 'Ţ', 'ß', 'ŕ', 'á', 'â', 'ă', 'ä', 'ĺ', 'ć', 'ç', 'č', 'é', 'ę', 'ë', 'ě',
    'í', 'î', 'ď', 'đ', 'ń', 'ň', 'ó', 'ô', 'ő', 'ö', '÷', 'ř', 'ů', 'ú', 'ű', 'ü', 'ý', 'ţ', '˙',
];

fn exif_szoveg(tiff: &[u8], cimke: u16) -> Option<String> {
    let mut tiff_kezdet = 0usize;
    while tiff
        .get(tiff_kezdet..)
        .is_some_and(|maradek| maradek.starts_with(b"Exif\0\0"))
    {
        tiff_kezdet = tiff_kezdet.checked_add(6)?;
    }
    let (tipus, adat) = tiff_ascii(tiff.get(tiff_kezdet..)?, cimke)?;
    let szoveg = match tipus {
        1 | 7 => dekodol(adat),
        2 => adat.iter().map(|bajt| char::from(*bajt)).collect(),
        _ => return None,
    };
    let szoveg = szoveg.trim_matches(|jel| matches!(jel, '\0' | ' ' | '\t' | '\r' | '\n'));
    (!szoveg.is_empty()).then(|| szoveg.to_owned())
}

/// A visszaadott érték szelet a TIFF pufferére mutat, ismételt bejegyzésnél sem másol.
fn tiff_ascii(tiff: &[u8], cimke: u16) -> Option<(u16, &[u8])> {
    let little = match tiff.get(..2)? {
        b"II" => true,
        b"MM" => false,
        _ => return None,
    };
    // Az "II+\0" fejet a Pillow BigTIFF-nek veszi, és a 8 bájtos fejből nem lesz IFD.
    if !tiff_fejlec_elfogadott(tiff) || tiff.starts_with(b"II+\0") {
        return None;
    }
    let ifd = usize::try_from(tiff_u32(tiff, 4, little)?).ok()?;
    let darab = usize::from(tiff_u16(tiff, ifd, little)?);
    let mut talalat = None;
    for index in 0..darab {
        let Some(kezdet) = ifd.checked_add(2).and_then(|ertek| {
            index
                .checked_mul(12)
                .and_then(|meret| ertek.checked_add(meret))
        }) else {
            break;
        };
        let Some(bejegyzes_vege) = kezdet.checked_add(12) else {
            break;
        };
        if tiff.get(kezdet..bejegyzes_vege).is_none() {
            break;
        }
        let Some(bejegyzes_cimke) = tiff_u16(tiff, kezdet, little) else {
            break;
        };
        let Some(tipus_hely) = kezdet.checked_add(2) else {
            break;
        };
        let Some(tipus) = tiff_u16(tiff, tipus_hely, little) else {
            break;
        };
        let Some(darabszam) = kezdet
            .checked_add(4)
            .and_then(|hely| tiff_u32(tiff, hely, little))
        else {
            break;
        };
        let Some(egyseghossz) = tiff_tipus_meret(tipus) else {
            continue;
        };
        let Ok(darabszam) = usize::try_from(darabszam) else {
            break;
        };
        if darabszam == 0 {
            continue;
        }
        let Some(hossz) = darabszam.checked_mul(egyseghossz) else {
            break;
        };
        let Some(ertek_hely) = kezdet.checked_add(8) else {
            break;
        };
        let hely = if hossz <= 4 {
            ertek_hely
        } else {
            let Some(ertek_offset) = tiff_u32(tiff, ertek_hely, little) else {
                break;
            };
            let Ok(ertek_offset) = usize::try_from(ertek_offset) else {
                break;
            };
            ertek_offset
        };
        let Some(veg) = hely.checked_add(hossz) else {
            break;
        };
        let Some(ertek) = tiff.get(hely..veg) else {
            break;
        };
        if bejegyzes_cimke == cimke {
            talalat = Some((tipus, ertek));
        }
    }
    talalat
}

fn tiff_fejlec_elfogadott(tiff: &[u8]) -> bool {
    // A hat alak a PicasaPy által használt Pillow TiffImagePlugin.PREFIXES listájából jön.
    tiff.get(..4).is_some_and(|fejlec| {
        matches!(
            fejlec,
            b"II*\0" | b"II\0*" | b"II+\0" | b"MM\0*" | b"MM*\0" | b"MM\0+"
        )
    })
}

fn tiff_tipus_meret(tipus: u16) -> Option<usize> {
    match tipus {
        1 | 2 | 6 | 7 => Some(1),
        3 | 8 => Some(2),
        4 | 9 | 11 | 13 => Some(4),
        5 | 10 | 12 | 16 => Some(8),
        _ => None,
    }
}

fn be_u16(bajtok: &[u8], hely: usize) -> Option<u16> {
    let veg = hely.checked_add(2)?;
    let ertek: [u8; 2] = bajtok.get(hely..veg)?.try_into().ok()?;
    Some(u16::from_be_bytes(ertek))
}

fn jpeg_sof_jelolo(jelolo: u8) -> bool {
    (0xc0..=0xcf).contains(&jelolo) && !matches!(jelolo, 0xc4 | 0xc8 | 0xcc)
}

fn be_u32(bajtok: &[u8], hely: usize) -> Option<u32> {
    let veg = hely.checked_add(4)?;
    let ertek: [u8; 4] = bajtok.get(hely..veg)?.try_into().ok()?;
    Some(u32::from_be_bytes(ertek))
}

fn tiff_u16(bajtok: &[u8], hely: usize, little: bool) -> Option<u16> {
    let veg = hely.checked_add(2)?;
    let ertek: [u8; 2] = bajtok.get(hely..veg)?.try_into().ok()?;
    Some(if little {
        u16::from_le_bytes(ertek)
    } else {
        u16::from_be_bytes(ertek)
    })
}

fn tiff_u32(bajtok: &[u8], hely: usize, little: bool) -> Option<u32> {
    let veg = hely.checked_add(4)?;
    let ertek: [u8; 4] = bajtok.get(hely..veg)?.try_into().ok()?;
    Some(if little {
        u32::from_le_bytes(ertek)
    } else {
        u32::from_be_bytes(ertek)
    })
}

#[cfg(test)]
mod tesztek {
    use super::olvas;

    /// Kis endián TIFF a megadott szöveges mezőkkel.
    fn tiff(mezok: &[(u16, &[u8])]) -> Vec<u8> {
        let mut adat = b"II*\0\x08\0\0\0".to_vec();
        adat.extend_from_slice(&(mezok.len() as u16).to_le_bytes());
        let mut eltolas = 8 + 2 + mezok.len() * 12 + 4;
        for (cimke, ertek) in mezok {
            adat.extend_from_slice(&cimke.to_le_bytes());
            adat.extend_from_slice(&2_u16.to_le_bytes());
            adat.extend_from_slice(&(ertek.len() as u32).to_le_bytes());
            adat.extend_from_slice(&(eltolas as u32).to_le_bytes());
            eltolas += ertek.len();
        }
        adat.extend_from_slice(&0_u32.to_le_bytes());
        for (_, ertek) in mezok {
            adat.extend_from_slice(ertek);
        }
        adat
    }

    fn szerzos_tiff() -> Vec<u8> {
        tiff(&[(315, b"Diego Delso\0"), (33_432, b"CC-BY-SA 4.0\0")])
    }

    fn png_darab(tipus: &[u8; 4], adat: &[u8]) -> Vec<u8> {
        let mut darab = (adat.len() as u32).to_be_bytes().to_vec();
        darab.extend_from_slice(tipus);
        darab.extend_from_slice(adat);
        darab.extend_from_slice(&crate::png_crc32(&darab[4..]).to_be_bytes());
        darab
    }

    fn riff_darab(tipus: &[u8; 4], adat: &[u8]) -> Vec<u8> {
        let mut darab = tipus.to_vec();
        darab.extend_from_slice(&(adat.len() as u32).to_le_bytes());
        darab.extend_from_slice(adat);
        if adat.len() % 2 == 1 {
            darab.push(0);
        }
        darab
    }

    #[test]
    fn a_szerzo_es_a_jog_tiff_png_es_webp_kepbol_is_jo() {
        let tiff = olvas(&szerzos_tiff());
        assert_eq!(tiff.szerzo.as_deref(), Some("Diego Delso"));
        assert_eq!(tiff.szerzoi_jog.as_deref(), Some("CC-BY-SA 4.0"));

        let mut png = b"\x89PNG\r\n\x1a\n".to_vec();
        png.extend(png_darab(b"IHDR", &[0, 0, 0, 8, 0, 0, 0, 8, 8, 2, 0, 0, 0]));
        png.extend(png_darab(b"IDAT", &[0x78, 0x9c, 0x63, 0, 0, 0, 0, 1]));
        png.extend(png_darab(b"eXIf", &szerzos_tiff()));
        png.extend(png_darab(b"IEND", b""));
        let png = olvas(&png);
        assert_eq!(png.szerzo.as_deref(), Some("Diego Delso"));
        assert_eq!(png.szerzoi_jog.as_deref(), Some("CC-BY-SA 4.0"));

        // eXIf darab nélkül a régi szöveges profil is adja a szerző és a jog
        let hex: String = szerzos_tiff().iter().map(|b| format!("{b:02x}")).collect();
        let profil = format!("Raw profile type exif\0\n{}\n\n{hex}", szerzos_tiff().len());
        let mut png = b"\x89PNG\r\n\x1a\n".to_vec();
        png.extend(png_darab(b"IHDR", &[0, 0, 0, 8, 0, 0, 0, 8, 8, 2, 0, 0, 0]));
        png.extend(png_darab(b"tEXt", profil.as_bytes()));
        png.extend(png_darab(b"IDAT", &[0x78, 0x9c, 0x63, 0, 0, 0, 0, 1]));
        png.extend(png_darab(b"IEND", b""));
        let png = olvas(&png);
        assert_eq!(png.szerzo.as_deref(), Some("Diego Delso"));
        assert_eq!(png.szerzoi_jog.as_deref(), Some("CC-BY-SA 4.0"));

        // a VP8X jelzője EXIF darabot ígér, a VP8 fejléce 8x8 képpontot mond
        let vp8x = vec![0x08, 0, 0, 0, 7, 0, 0, 7, 0, 0];
        let vp8 = vec![0x10, 0, 0, 0x9d, 0x01, 0x2a, 8, 0, 8, 0];
        let mut webp = b"RIFF\0\0\0\0WEBP".to_vec();
        webp.extend(riff_darab(b"VP8X", &vp8x));
        webp.extend(riff_darab(b"VP8 ", &vp8));
        webp.extend(riff_darab(b"EXIF", &szerzos_tiff()));
        let meret = (webp.len() - 8) as u32;
        webp[4..8].copy_from_slice(&meret.to_le_bytes());
        let webp = olvas(&webp);
        assert_eq!(webp.szerzo.as_deref(), Some("Diego Delso"));
        assert_eq!(webp.szerzoi_jog.as_deref(), Some("CC-BY-SA 4.0"));
    }

    #[test]
    fn hibas_iptc_blokk_mellett_a_szerzo_ugy_marad_meg_ahogy_a_picasapyban() {
        // ép JPEG EXIF szerző mezővel, elé tett APP13 darabbal
        let jpeg = |app13: &[u8]| {
            let exif = szerzos_tiff();
            let mut kep = vec![0xff, 0xd8, 0xff, 0xed];
            kep.extend_from_slice(&((app13.len() + 2) as u16).to_be_bytes());
            kep.extend_from_slice(app13);
            kep.extend_from_slice(&[0xff, 0xe1]);
            kep.extend_from_slice(&((exif.len() + 8) as u16).to_be_bytes());
            kep.extend_from_slice(b"Exif\0\0");
            kep.extend_from_slice(&exif);
            kep.extend_from_slice(&[
                0xff, 0xc0, 0, 11, 8, 0, 8, 0, 8, 1, 1, 0x11, 0, 0xff, 0xda, 0, 2, b'k', 0xff, 0xd9,
            ]);
            kep
        };
        // csonka Photoshop blokk: a PicasaPy megtartja a szerzőt
        let csonka = olvas(&jpeg(b"Photoshop 3.0\0\x38\x42\x49\x4d\x04\x04\x05ab"));
        assert_eq!(csonka.szerzo.as_deref(), Some("Diego Delso"));
        // szemét IPTC adatsor: a PicasaPy az egész metaadatot eldobja
        let mut szemet = b"Photoshop 3.0\0".to_vec();
        szemet.extend_from_slice(b"8BIM\x04\x04\0");
        szemet.extend_from_slice(&10_u32.to_be_bytes());
        szemet.extend_from_slice(b"\x00\x01garbage!");
        assert_eq!(olvas(&jpeg(&szemet)).szerzo, None);
    }
}
