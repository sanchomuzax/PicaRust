//! A Tulajdonságok panelhez (#905) szükséges képmetaadatok kiolvasása bájtfolyamból.
//!
//! A modul nem nyit közvetlenül fájlt és nem függ a felülettől vagy az indextől.

#[path = "tulajdonsag_jpeg.rs"]
mod jpeg;

use std::io::{Read, Seek, SeekFrom};

use crate::kamera::{ascii_mezo, exif_tiff, szamertek};
use crate::objektiv::{canon_talalat, nikon_talalat, NikonKulcsok};
use crate::{Bajsorrend, Tiff};

const EXIF_KORLAT: u64 = 16 * 1024 * 1024;

/// A `WhiteBalance` (`0xA403`) nyers értelmezése a PicasaPy `reader.py` szerint.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Feheregyensuly {
    Auto,
    Manual,
    Kod(i64),
}

/// A Tulajdonságok panel soraihoz szükséges összes EXIF-, XMP-, ICC-, JPEG- és GPS-mező.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct TulajdonsagMetaadat {
    pub make: Option<String>,
    pub model: Option<String>,
    pub datetime_original: Option<String>,
    pub datetime_digitized: Option<String>,
    pub datetime_modified: Option<String>,
    pub orientation: Option<u8>,
    pub flash_fired: Option<bool>,
    pub lens: Option<String>,
    pub focal_mm: Option<f64>,
    pub focal_35mm: Option<u32>,
    pub ccd_width: Option<f64>,
    pub exposure_seconds: Option<f64>,
    pub aperture_apex: Option<f64>,
    pub f_number: Option<f64>,
    pub subject_distance_m: Option<f64>,
    pub iso: Option<i64>,
    pub white_balance: Option<Feheregyensuly>,
    pub metering_mode: Option<i64>,
    pub exposure_program: Option<i64>,
    pub compression: Option<i64>,
    pub color_space: Option<i64>,
    pub has_icc_profile: bool,
    pub has_embedded_thumbnail: bool,
    pub jpeg_quality: Option<String>,
    pub xmp_people: Vec<String>,
    pub latitude: Option<f64>,
    pub longitude: Option<f64>,
    pub altitude_m: Option<f64>,
    pub image_unique_id: Option<String>,
}

/// Kép bájtokból kiolvassa a Tulajdonságok panelhez tartozó metaadatokat.
pub fn olvas(bajtok: &[u8]) -> TulajdonsagMetaadat {
    let mut adat = TulajdonsagMetaadat::default();

    let jpg_info = if bajtok.starts_with(b"\xff\xd8") {
        let info = jpeg::jpeg_icc_es_minoseg(bajtok);
        adat.has_icc_profile = info.icc_profil;
        adat.jpeg_quality = info.minoseg;
        true
    } else {
        false
    };

    if !jpg_info {
        if bajtok.starts_with(b"\x89PNG\r\n\x1a\n") {
            adat.has_icc_profile = png_icc_van(bajtok);
        } else if bajtok.get(..4) == Some(b"RIFF") && bajtok.get(8..12) == Some(b"WEBP") {
            adat.has_icc_profile = crate::formatumok::webp_icc_van(bajtok);
        }
    }

    let xmp_csomag = crate::xmp::csomag(bajtok);
    let xmp_lens = xmp_csomag
        .as_deref()
        .and_then(crate::xmp::csomag_aux_objektiv);
    if let Some(xmp) = xmp_csomag.as_deref() {
        adat.xmp_people = crate::xmp::csomag_szemelynevek(xmp);
    }

    if let Some(tiff_bajtok) = exif_tiff(bajtok) {
        if !jpg_info && (bajtok.starts_with(b"II") || bajtok.starts_with(b"MM")) {
            adat.has_icc_profile = crate::formatumok::tiff_ifd0_mezo(bajtok, 0x8773).is_some();
        }
        if let Some(tiff) = Tiff::uj_kep(&tiff_bajtok) {
            kitolt_tiff(&tiff, xmp_lens, &mut adat);
        }
    } else if let Some(lens) = xmp_lens {
        adat.lens = Some(lens);
    }

    adat
}

/// Olvasható és pozicionálható bájtfolyamból a szükséges fejlécrészek alapján olvas.
pub fn olvas_folyambol(mut olvaso: impl Read + Seek) -> TulajdonsagMetaadat {
    let mut fejlec = [0u8; 12];
    if olvaso.seek(SeekFrom::Start(0)).is_err() {
        return TulajdonsagMetaadat::default();
    }
    let Ok(olvasott) = olvaso.read(&mut fejlec) else {
        return TulajdonsagMetaadat::default();
    };
    let kezdet = &fejlec[..olvasott];
    if kezdet.starts_with(b"\xff\xd8\xff") {
        let Some(kivonat) = jpeg::jpeg_kivonat_folyambol(olvaso) else {
            return TulajdonsagMetaadat::default();
        };
        return olvas(&kivonat);
    }
    if kezdet.starts_with(b"\x89PNG\r\n\x1a\n") {
        let Some(kivonat) = png_kivonat_folyambol(olvaso) else {
            return TulajdonsagMetaadat::default();
        };
        return olvas(&kivonat);
    }
    if !(kezdet.get(..4) == Some(b"RIFF") && kezdet.get(8..12) == Some(b"WEBP")
        || kezdet.starts_with(b"II")
        || kezdet.starts_with(b"MM"))
    {
        return TulajdonsagMetaadat::default();
    }
    let Ok(hossz) = olvaso.seek(SeekFrom::End(0)) else {
        return TulajdonsagMetaadat::default();
    };
    let Ok(kapacitas) = usize::try_from(hossz) else {
        return TulajdonsagMetaadat::default();
    };
    if olvaso.seek(SeekFrom::Start(0)).is_err() {
        return TulajdonsagMetaadat::default();
    }
    let mut puffer = Vec::new();
    if puffer.try_reserve_exact(kapacitas).is_err() {
        return TulajdonsagMetaadat::default();
    }
    puffer.resize(kapacitas, 0);
    if olvaso.read_exact(&mut puffer).is_err() {
        return TulajdonsagMetaadat::default();
    }
    olvas(&puffer)
}

fn png_kivonat_folyambol(mut olvaso: impl Read + Seek) -> Option<Vec<u8>> {
    let hossz = olvaso.seek(SeekFrom::End(0)).ok()?;
    let mut kivonat = Vec::from(*b"\x89PNG\r\n\x1a\n");
    let mut hely = 8_u64;
    let mut idat_utan = false;
    while hely < hossz {
        olvaso.seek(SeekFrom::Start(hely)).ok()?;
        let mut fej = [0u8; 8];
        olvaso.read_exact(&mut fej).ok()?;
        let adat_hossz = u64::from(u32::from_be_bytes([fej[0], fej[1], fej[2], fej[3]]));
        let teljes = adat_hossz.checked_add(12)?;
        let veg = hely.checked_add(teljes)?;
        if veg > hossz {
            return None;
        }
        let tipus = &fej[4..8];
        idat_utan |= tipus == b"IDAT";
        if tipus == b"eXIf" || !idat_utan {
            if teljes > EXIF_KORLAT {
                return None;
            }
            let mut darab = vec![0u8; usize::try_from(teljes).ok()?];
            olvaso.seek(SeekFrom::Start(hely)).ok()?;
            olvaso.read_exact(&mut darab).ok()?;
            if kivonat.len() + darab.len() > EXIF_KORLAT as usize {
                return None;
            }
            kivonat.extend_from_slice(&darab);
        } else {
            kivonat.extend_from_slice(&[0; 4]);
            kivonat.extend_from_slice(tipus);
            kivonat.extend_from_slice(&[0; 4]);
        }
        if tipus == b"IEND" {
            break;
        }
        hely = veg;
    }
    Some(kivonat)
}

fn png_icc_van(bajtok: &[u8]) -> bool {
    let mut hely = 8usize;
    while hely < bajtok.len() {
        let Some(darab) = crate::png_darab(bajtok, hely) else {
            break;
        };
        if !darab.crc_ervenyes() {
            break;
        }
        if darab.tipus == b"iCCP" {
            return !darab.adat.is_empty();
        }
        if matches!(darab.tipus, b"IDAT" | b"IEND") {
            break;
        }
        hely = darab.veg;
    }
    false
}

fn kitolt_tiff(tiff: &Tiff<'_>, xmp_lens: Option<String>, adat: &mut TulajdonsagMetaadat) {
    let ifd0 = tiff.elso_ifd;
    adat.make = ascii_mezo(tiff, ifd0, 0x010f);
    adat.model = ascii_mezo(tiff, ifd0, 0x0110);
    adat.datetime_modified = tiff
        .bejegyzes(ifd0, 0x0132)
        .and_then(|m| tiff.ascii(&m))
        .and_then(|b| crate::datum_iso(&b));
    adat.orientation = tiff
        .bejegyzes(ifd0, 0x0112)
        .and_then(|m| tiff.egesz(&m))
        .and_then(|v| u8::try_from(v).ok())
        .filter(|v| (1..=8).contains(v));
    adat.compression = tiff.bejegyzes(ifd0, 0x0103).and_then(|m| tiff.egesz(&m));
    adat.has_embedded_thumbnail = van_ifd1_belyegkep(tiff);

    if let Some(gps_ifd) = tiff.sub_ifd(ifd0, 0x8825) {
        if let Some(pont) = crate::gps::gps_from_exif(tiff.bajtok) {
            adat.latitude = Some(pont.latitude);
            adat.longitude = Some(pont.longitude);
        }
        adat.altitude_m = tiff
            .bejegyzes(gps_ifd, 6)
            .filter(|m| m.darab == 1)
            .and_then(|m| szamertek(tiff, &m));
    }

    let Some(exif_ifd) = tiff.ifd_mutato() else {
        adat.lens = xmp_lens;
        return;
    };

    let szam = |tag| {
        tiff.bejegyzes(exif_ifd, tag)
            .filter(|m| m.darab == 1)
            .and_then(|m| szamertek(tiff, &m))
    };
    let egesz = |tag| {
        tiff.bejegyzes(exif_ifd, tag)
            .filter(|m| m.darab == 1)
            .and_then(|m| tiff.egesz(&m))
    };

    adat.datetime_original = tiff
        .bejegyzes(exif_ifd, 0x9003)
        .and_then(|m| tiff.ascii(&m))
        .and_then(|b| crate::datum_iso(&b));
    adat.datetime_digitized = tiff
        .bejegyzes(exif_ifd, 0x9004)
        .and_then(|m| tiff.ascii(&m))
        .and_then(|b| crate::datum_iso(&b));
    adat.flash_fired = egesz(0x9209).map(|v| (v & 1) != 0);
    adat.focal_mm = szam(0x920a);
    adat.focal_35mm = egesz(0xa405)
        .and_then(|v| u32::try_from(v).ok())
        .filter(|v| *v > 0);
    adat.exposure_seconds = szam(0x829a);
    adat.aperture_apex = szam(0x9202);
    adat.f_number = szam(0x829d);
    adat.subject_distance_m = szam(0x9206);
    adat.iso = egesz(0x8827).filter(|v| *v != 0);
    adat.white_balance = egesz(0xa403).map(|v| match v {
        0 => Feheregyensuly::Auto,
        1 => Feheregyensuly::Manual,
        kod => Feheregyensuly::Kod(kod),
    });
    adat.metering_mode = egesz(0x9207);
    adat.exposure_program = egesz(0x8822);
    adat.color_space = egesz(0xa001);
    adat.image_unique_id = ascii_mezo(tiff, exif_ifd, 0xa420);
    adat.ccd_width = ccd_szelesseg(tiff, exif_ifd);

    let exif_lens = ascii_mezo(tiff, exif_ifd, 0xa434);
    adat.lens = felold_objektiv(
        tiff,
        exif_ifd,
        adat.make.as_deref(),
        adat.model.as_deref(),
        xmp_lens,
        exif_lens,
    );
}

fn van_ifd1_belyegkep(tiff: &Tiff<'_>) -> bool {
    let Some(ifd1) = tiff.next_ifd(tiff.elso_ifd) else {
        return false;
    };
    let Some(eltolas) = tiff
        .bejegyzes(ifd1, 0x0201)
        .and_then(|m| tiff.egesz(&m))
        .and_then(|v| usize::try_from(v).ok())
    else {
        return false;
    };
    let Some(hossz) = tiff
        .bejegyzes(ifd1, 0x0202)
        .and_then(|m| tiff.egesz(&m))
        .and_then(|v| usize::try_from(v).ok())
    else {
        return false;
    };
    hossz > 0
        && eltolas
            .checked_add(hossz)
            .is_some_and(|veg| veg <= tiff.bajtok.len())
}

fn ccd_szelesseg(tiff: &Tiff<'_>, exif_ifd: usize) -> Option<f64> {
    let egyseg_kod = tiff
        .bejegyzes(exif_ifd, 0xa210)
        .filter(|m| m.darab == 1)
        .and_then(|m| tiff.egesz(&m))?;
    let egyseg_mm = match egyseg_kod {
        1 | 2 => 25.4,
        3 => 10.0,
        4 => 1.0,
        5 => 0.001,
        _ => return None,
    };
    let interop = tiff.sub_ifd(exif_ifd, 0xa005);
    let egesz_at = |ifd: usize, tag: u16| {
        tiff.bejegyzes(ifd, tag)
            .filter(|m| m.darab == 1)
            .and_then(|m| tiff.egesz(&m))
            .filter(|v| *v > 0)
    };
    let w = interop
        .and_then(|i| egesz_at(i, 0x1001))
        .or_else(|| egesz_at(exif_ifd, 0xa002))?;
    let h = interop
        .and_then(|i| egesz_at(i, 0x1002))
        .or_else(|| egesz_at(exif_ifd, 0xa003))?;
    let xres = tiff
        .bejegyzes(exif_ifd, 0xa20e)
        .filter(|m| m.darab == 1)
        .and_then(|m| szamertek(tiff, &m))
        .filter(|v| *v > 0.0)?;
    let ccd = (w.max(h) as f64) * egyseg_mm / xres;
    (ccd.is_finite() && ccd != 0.0).then_some(ccd)
}

fn felold_objektiv(
    tiff: &Tiff<'_>,
    exif_ifd: usize,
    make: Option<&str>,
    model: Option<&str>,
    xmp_lens: Option<String>,
    exif_lens: Option<String>,
) -> Option<String> {
    if let Some(lens) = xmp_lens.filter(|s| !s.is_empty()) {
        return Some(lens);
    }
    let gyarto = make.unwrap_or("").trim().to_ascii_lowercase();
    let talalat = if gyarto.starts_with("canon") {
        canon_camera_settings(tiff, exif_ifd).and_then(|beallitasok| canon_talalat(&beallitasok))
    } else if gyarto.starts_with("nikon") {
        nikon_objektiv_felold(tiff, exif_ifd, model)
    } else {
        None
    };
    if let Some(ref t) = talalat {
        if t.tablanev {
            return Some(t.szoveg.clone());
        }
    }
    exif_lens.or_else(|| talalat.map(|t| t.szoveg))
}

fn canon_camera_settings(tiff: &Tiff<'_>, exif_ifd: usize) -> Option<Vec<u16>> {
    let makernote = tiff.bejegyzes(exif_ifd, 0x927c)?;
    if makernote.tipus != 7 {
        return None;
    }
    let makernote_adat = tiff.nyers_adat(&makernote)?;
    let mn_offset = match tiff.sorrend {
        Bajsorrend::Kis => u32::from_le_bytes(makernote.ertek),
        Bajsorrend::Nagy => u32::from_be_bytes(makernote.ertek),
    };
    let mn_ifd = usize::try_from(mn_offset).ok()?;
    if makernote_adat.len() < 2 {
        return None;
    }
    let bejegyzes = tiff.bejegyzes(mn_ifd, 0x0001)?;
    if bejegyzes.tipus != 3 || bejegyzes.darab == 0 {
        return None;
    }
    let adat = tiff.nyers_adat(&bejegyzes)?;
    Some(
        adat.as_chunks::<2>()
            .0
            .iter()
            .map(|p| match tiff.sorrend {
                Bajsorrend::Kis => u16::from_le_bytes([p[0], p[1]]),
                Bajsorrend::Nagy => u16::from_be_bytes([p[0], p[1]]),
            })
            .collect(),
    )
}

fn nikon_objektiv_felold(
    tiff: &Tiff<'_>,
    exif_ifd: usize,
    model: Option<&str>,
) -> Option<crate::objektiv::Talalat> {
    let mn = tiff.bejegyzes(exif_ifd, 0x927c)?;
    let nyers = tiff.nyers_adat(&mn)?;
    if !nyers.starts_with(b"Nikon\0\x02") {
        return None;
    }
    let belso_bajtok = nyers.get(10..)?;
    let belso = Tiff::uj_kep(belso_bajtok)?;
    let ifd = belso.elso_ifd;
    let lens_type = belso
        .bejegyzes(ifd, 0x0083)
        .filter(|m| matches!(m.tipus, 1 | 7) && m.darab > 0)
        .and_then(|m| belso.nyers_adat(&m).and_then(|b| b.first().copied()))
        .map(i64::from);
    let lens_data = belso
        .bejegyzes(ifd, 0x0098)
        .filter(|m| matches!(m.tipus, 1 | 7) && m.darab > 0)
        .and_then(|m| belso.nyers_adat(&m).map(<[u8]>::to_vec));
    let sorozatszam = belso
        .bejegyzes(ifd, 0x001d)
        .and_then(|m| belso.ascii(&m))
        .map(|b| String::from_utf8_lossy(&b).trim().to_owned());
    let zarszamlalo = belso
        .bejegyzes(ifd, 0x00a7)
        .filter(|m| m.tipus == 4 && m.darab > 0)
        .and_then(|m| belso.egesz(&m))
        .and_then(|v| u32::try_from(v).ok());
    nikon_talalat(
        lens_data.as_deref(),
        lens_type,
        &NikonKulcsok {
            sorozatszam: sorozatszam.as_deref(),
            zarszamlalo,
            modell: model,
        },
    )
}
