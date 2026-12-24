#[path = "tesztek/tiff.rs"]
mod tiff;

use super::{fajl_metaadat, olvas_metaadat_elotagot};
use std::fs::{self, File};
use std::io::{self, Cursor, Read, Seek, SeekFrom, Write};
use std::path::PathBuf;
use std::sync::atomic::{AtomicU64, Ordering};

static KOVETKEZO: AtomicU64 = AtomicU64::new(0);

struct TorlendoFajl(PathBuf);

impl Drop for TorlendoFajl {
    fn drop(&mut self) {
        let _ = fs::remove_file(&self.0);
    }
}

struct Szamlalo<R> {
    belso: R,
    olvasott: u64,
}

impl<R: Read> Read for Szamlalo<R> {
    fn read(&mut self, cel: &mut [u8]) -> io::Result<usize> {
        let olvasott = self.belso.read(cel)?;
        self.olvasott += olvasott as u64;
        Ok(olvasott)
    }
}

impl<R: Seek> Seek for Szamlalo<R> {
    fn seek(&mut self, pozicio: SeekFrom) -> io::Result<u64> {
        self.belso.seek(pozicio)
    }
}

fn uj_fajlnev(kiterjesztes: &str) -> Result<TorlendoFajl, String> {
    let munkafa = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .ancestors()
        .nth(2)
        .ok_or_else(|| "nem talalhato a munkafa gyokere".to_string())?
        .to_path_buf();
    let mappa = munkafa.join(".tmp");
    // Friss checkoutban a mappa még nem létezik.
    fs::create_dir_all(&mappa).map_err(|hiba| hiba.to_string())?;
    let azonosito = KOVETKEZO.fetch_add(1, Ordering::Relaxed);
    Ok(TorlendoFajl(mappa.join(format!(
        "pr-index-225-nagy-{}-{azonosito}.{kiterjesztes}",
        std::process::id()
    ))))
}

fn hex_bajtok(hex: &str) -> Result<Vec<u8>, String> {
    if !hex.len().is_multiple_of(2) {
        return Err("a hex adat hossza legyen páros".to_owned());
    }
    hex.as_bytes()
        .as_chunks::<2>()
        .0
        .iter()
        .map(|par| {
            let par = std::str::from_utf8(par).map_err(|hiba| hiba.to_string())?;
            u8::from_str_radix(par, 16).map_err(|hiba| hiba.to_string())
        })
        .collect()
}

fn png_darab(ki: &mut File, tipus: &[u8; 4], adat: &[u8]) -> io::Result<()> {
    ki.write_all(&u32::try_from(adat.len()).unwrap_or_default().to_be_bytes())?;
    ki.write_all(tipus)?;
    ki.write_all(adat)?;
    let mut ellenorzott = tipus.to_vec();
    ellenorzott.extend_from_slice(adat);
    ki.write_all(&png_crc32(&ellenorzott).to_be_bytes())
}

fn png_crc32(bajtok: &[u8]) -> u32 {
    let mut crc = !0_u32;
    for bajt in bajtok {
        crc ^= u32::from(*bajt);
        for _ in 0..8 {
            let maszk = 0_u32.wrapping_sub(crc & 1);
            crc = (crc >> 1) ^ (0xedb8_8320 & maszk);
        }
    }
    !crc
}

#[test]
fn az_indexbe_kerulo_jpegmeta_az_iptc_feliratot_es_cimkeket_is_megorizi() -> Result<(), String> {
    let fajl = uj_fajlnev("jpg")?;
    let bajtok = hex_bajtok(
        "ffd8ffed003f50686f746f73686f7020332e30003842494d04040000000000121c02780003436170\
         1c021900056b756c63733842494d040c0000000013887468756d62ffc0000b080002000301011100\
         ffda0008010100003f00ffd9"
            .replace(' ', "")
            .as_str(),
    )?;
    fs::write(&fajl.0, bajtok).map_err(|hiba| hiba.to_string())?;

    let metaadat = fajl_metaadat(&fajl.0, "photo");

    assert_eq!(metaadat.caption_iptc.as_deref(), Some("Cap"));
    assert_eq!(metaadat.keywords_iptc.as_deref(), Some("[\"kulcs\"]"));
    assert_eq!(
        (metaadat.width, metaadat.height, metaadat.orientation),
        (Some(3), Some(2), 1)
    );
    Ok(())
}

fn exif_minta() -> Vec<u8> {
    let mut tiff = b"II*\0\x08\0\0\0\x01\0".to_vec();
    tiff.extend_from_slice(b"\x12\x01\x03\0\x01\0\0\0\x06\0\0\0\0\0\0\0");
    tiff
}

fn nagy_png(fajl: &mut File, sok_idat: bool, exif_utani: bool) -> io::Result<()> {
    fajl.write_all(b"\x89PNG\r\n\x1a\n")?;
    let mut ihdr = Vec::new();
    ihdr.extend_from_slice(&4096_u32.to_be_bytes());
    ihdr.extend_from_slice(&1400_u32.to_be_bytes());
    ihdr.extend_from_slice(&[8, 2, 0, 0, 0]);
    png_darab(fajl, b"IHDR", &ihdr)?;
    if !exif_utani {
        png_darab(fajl, b"eXIf", &exif_minta())?;
    }
    let mut hatralevo = 17 * 1024 * 1024_u32;
    let mut idat_mintahossz = 0_usize;
    while hatralevo > 0 {
        let darab_hossz = if sok_idat {
            hatralevo.min(8192)
        } else {
            hatralevo
        };
        fajl.write_all(&darab_hossz.to_be_bytes())?;
        fajl.write_all(b"IDAT")?;
        let mintahossz = (3 - idat_mintahossz).min(darab_hossz as usize);
        let minta = [0x78, 0x01, 0x00];
        fajl.write_all(&minta[idat_mintahossz..idat_mintahossz + mintahossz])?;
        idat_mintahossz += mintahossz;
        let ugras = i64::from(darab_hossz) - mintahossz as i64;
        fajl.seek(SeekFrom::Current(ugras))?;
        fajl.write_all(&[0; 4])?;
        hatralevo -= darab_hossz;
    }
    if exif_utani {
        png_darab(fajl, b"eXIf", &exif_minta())?;
    }
    fajl.write_all(&[0; 4])?;
    fajl.write_all(b"IEND")?;
    fajl.write_all(&[0; 4])
}

#[test]
fn otven_megabajtos_jpegbol_csak_a_fejlecig_olvas() -> Result<(), String> {
    let munkafa = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .ancestors()
        .nth(2)
        .ok_or_else(|| "nem talalhato a munkafa gyokere".to_string())?
        .to_path_buf();
    let mappa = munkafa.join(".tmp");
    fs::create_dir_all(&mappa).map_err(|hiba| hiba.to_string())?;
    let azonosito = KOVETKEZO.fetch_add(1, Ordering::Relaxed);
    let fajl = TorlendoFajl(mappa.join(format!(
        "pr-index-225-sparse-{}-{azonosito}.jpg",
        std::process::id()
    )));
    let mut ki = File::create(&fajl.0).map_err(|hiba| hiba.to_string())?;
    ki.write_all(b"\xff\xd8\xff\xc0\x00\x0b\x08\x00\x02\x00\x03\x01\x01\x11\x00\xff\xda\x00\x08\x01\x01\x00\x00\x3f\x00")
        .map_err(|hiba| hiba.to_string())?;
    ki.set_len(50 * 1024 * 1024)
        .map_err(|hiba| hiba.to_string())?;
    drop(ki);
    let mut olvaso = Szamlalo {
        belso: File::open(&fajl.0).map_err(|hiba| hiba.to_string())?,
        olvasott: 0,
    };

    let elotag = olvas_metaadat_elotagot(&mut olvaso).map_err(|hiba| hiba.to_string())?;

    assert!(elotag.len() < 4096);
    assert_eq!(olvaso.olvasott, 25, "{} bájtot olvasott", olvaso.olvasott);
    assert_eq!(pr_meta::olvas(&elotag).szelesseg, Some(3));
    Ok(())
}

#[test]
fn nagy_png_idatjat_atugorja_es_a_megtartott_bajtokbol_olvas() -> Result<(), String> {
    for (sok_idat, exif_utani) in [(false, false), (true, true)] {
        let fajl = uj_fajlnev("png")?;
        let mut ki = File::create(&fajl.0).map_err(|hiba| hiba.to_string())?;
        nagy_png(&mut ki, sok_idat, exif_utani).map_err(|hiba| hiba.to_string())?;
        drop(ki);
        assert!(
            fs::metadata(&fajl.0)
                .map_err(|hiba| hiba.to_string())?
                .len()
                > 16 * 1024 * 1024
        );
        let mut olvaso = Szamlalo {
            belso: File::open(&fajl.0).map_err(|hiba| hiba.to_string())?,
            olvasott: 0,
        };

        let elotag = olvas_metaadat_elotagot(&mut olvaso).map_err(|hiba| hiba.to_string())?;

        assert!(elotag.len() < 512, "{} bájtot tartott meg", elotag.len());
        assert!(
            olvaso.olvasott < 32 * 1024,
            "{} bájtot olvasott",
            olvaso.olvasott
        );
        let metaadat = pr_meta::olvas(&elotag);
        assert_eq!(
            (metaadat.szelesseg, metaadat.magassag),
            (Some(4096), Some(1400))
        );
        assert_eq!(metaadat.tajolas, 6);
    }
    Ok(())
}

#[test]
fn tizenhat_megabajtnal_nagyobb_jpeg_elotag_ures_metaadatot_ad() -> Result<(), String> {
    let payload = vec![0x5a; usize::from(u16::MAX) - 2];
    let mut jpeg = vec![0xff, 0xd8];
    for _ in 0..257 {
        jpeg.extend_from_slice(b"\xff\xe2\xff\xff");
        jpeg.extend_from_slice(&payload);
    }
    let mut olvaso = Szamlalo {
        belso: Cursor::new(jpeg),
        olvasott: 0,
    };

    let elotag = olvas_metaadat_elotagot(&mut olvaso).map_err(|hiba| hiba.to_string())?;

    assert!(elotag.is_empty(), "{} bájtos metaadat maradt", elotag.len());
    assert_eq!(pr_meta::olvas(&elotag), pr_meta::Metaadat::default());
    Ok(())
}

#[test]
fn kezi_datumok_visszaadja_a_beallitott_felulirasokat() -> Result<(), String> {
    let mappa_ut = std::env::temp_dir().join(format!("pr-idx-kezi-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&mappa_ut);
    std::fs::create_dir_all(&mappa_ut).map_err(|e| e.to_string())?;
    let fajl = mappa_ut.join("index.sqlite");
    let album = mappa_ut.join("album");
    let mut index = crate::Index::megnyit(&fajl).map_err(|e| e.to_string())?;
    index
        .frissit(&[crate::Mappa {
            ut: album.clone(),
            nev: "album".to_owned(),
            fotok: vec![pr_scan::Foto {
                ut: album.join("a.jpg"),
                meret: 12,
                mtime_ns: 34,
            }],
        }])
        .map_err(|e| e.to_string())?;
    let db = rusqlite::Connection::open(&fajl).map_err(|e| e.to_string())?;
    db.execute(
        "UPDATE kepek SET taken_at_override = '2024-11-12T13:14:15'",
        [],
    )
    .map_err(|e| e.to_string())?;
    let kapott = index.kezi_datumok().map_err(|e| e.to_string())?;
    assert_eq!(
        kapott,
        vec![(album.join("a.jpg"), "2024-11-12T13:14:15".to_owned())]
    );
    let _ = std::fs::remove_dir_all(&mappa_ut);
    Ok(())
}
