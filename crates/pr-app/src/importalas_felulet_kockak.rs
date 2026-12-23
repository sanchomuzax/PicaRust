//! Annak eldöntése, hogy egy képfájl több képkockából vagy oldalból áll-e (#629).

use std::fs::File;
use std::io::{BufReader, Read, Seek, SeekFrom};
use std::path::Path;

use image::codecs::{gif::GifDecoder, png::PngDecoder, webp::WebPDecoder};
use image::{AnimationDecoder, ImageFormat};

/// Igaz, ha a kicsinyítés egynél több képkockát vagy oldalt dobna el. A bizonytalan (sérült vagy
/// ismeretlen szerkezetű) fájl is ilyennek számít: az érintetlen másolat nem veszít adatot.
pub(super) fn tobb_kocka(ut: &Path, formatum: ImageFormat) -> bool {
    let Ok(fajl) = File::open(ut) else {
        return true;
    };
    let mut olvaso = BufReader::new(fajl);
    match formatum {
        ImageFormat::Gif => GifDecoder::new(olvaso)
            .map_or(true, |dekoder| dekoder.into_frames().take(2).count() > 1),
        ImageFormat::Png => PngDecoder::new(olvaso)
            .and_then(|dekoder| dekoder.is_apng())
            .unwrap_or(true),
        ImageFormat::WebP => {
            WebPDecoder::new(olvaso).map_or(true, |dekoder| dekoder.has_animation())
        }
        ImageFormat::Tiff => tobb_oldal(&mut olvaso).unwrap_or(true),
        _ => false,
    }
}

/// A TIFF első könyvtára után áll-e másik. A 64 bites (BigTIFF) változat többoldalasnak számít.
fn tobb_oldal(olvaso: &mut (impl Read + Seek)) -> std::io::Result<bool> {
    let mut fej = [0u8; 8];
    olvaso.read_exact(&mut fej)?;
    let kicsi_elol = fej.starts_with(b"II");
    let ketbajtos = |b: [u8; 2]| {
        if kicsi_elol {
            u16::from_le_bytes(b)
        } else {
            u16::from_be_bytes(b)
        }
    };
    let negybajtos = |b: [u8; 4]| {
        if kicsi_elol {
            u32::from_le_bytes(b)
        } else {
            u32::from_be_bytes(b)
        }
    };
    if ketbajtos([fej[2], fej[3]]) != 42 {
        return Ok(true);
    }
    let elso = negybajtos([fej[4], fej[5], fej[6], fej[7]]);
    olvaso.seek(SeekFrom::Start(u64::from(elso)))?;
    let mut darab = [0u8; 2];
    olvaso.read_exact(&mut darab)?;
    // egy bejegyzés 12 bájt, utánuk áll a következő könyvtár helye
    olvaso.seek(SeekFrom::Current(i64::from(ketbajtos(darab)) * 12))?;
    let mut kovetkezo = [0u8; 4];
    olvaso.read_exact(&mut kovetkezo)?;
    Ok(negybajtos(kovetkezo) != 0)
}

#[cfg(test)]
mod tesztek {
    use std::io::Cursor;

    use super::tobb_oldal;

    /// Kis TIFF-váz: üres első könyvtár, utána a megadott következő hely.
    fn vaz(bajtsorrend: &[u8; 2], kovetkezo: u32) -> Vec<u8> {
        let kicsi_elol = bajtsorrend == b"II";
        let ketto = |n: u16| match kicsi_elol {
            true => n.to_le_bytes(),
            false => n.to_be_bytes(),
        };
        let negy = |n: u32| match kicsi_elol {
            true => n.to_le_bytes(),
            false => n.to_be_bytes(),
        };
        let mut bajtok = bajtsorrend.to_vec();
        bajtok.extend(ketto(42));
        bajtok.extend(negy(8));
        bajtok.extend(ketto(1));
        bajtok.extend([0u8; 12]);
        bajtok.extend(negy(kovetkezo));
        bajtok
    }

    #[test]
    fn a_masodik_oldal_mindket_bajtsorrendben_latszik() -> std::io::Result<()> {
        for sorrend in [b"II", b"MM"] {
            assert!(!tobb_oldal(&mut Cursor::new(vaz(sorrend, 0)))?);
            assert!(tobb_oldal(&mut Cursor::new(vaz(sorrend, 26)))?);
        }
        Ok(())
    }

    #[test]
    fn a_csonka_fajl_hibat_ad() {
        assert!(tobb_oldal(&mut Cursor::new(b"II*\0\x08\0\0\0".to_vec())).is_err());
    }
}
