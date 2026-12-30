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

/// EXIF-felvételi időt és tájolást, IPTC-feliratot és kulcsszavakat hordozó
/// JPEG a metaadat-szinkron próbái.
fn meta_jpeg(szel: u16, mag: u16, felirat: &str, kulcsszavak: &[&str]) -> Vec<u8> {
    let mut jpeg = vec![0xff, 0xd8];
    // APP1 Exif: IFD0 tájolással és ExifIFD mutató, benne a felvételi idő.
    let mut tiff = b"II*\0\x08\0\0\0".to_vec();
    tiff.extend_from_slice(&2_u16.to_le_bytes());
    tiff.extend_from_slice(b"\x12\x01\x03\0\x01\0\0\0\x06\0\0\0");
    tiff.extend_from_slice(b"\x69\x87\x04\0\x01\0\0\0\x26\0\0\0");
    tiff.extend_from_slice(&0_u32.to_le_bytes());
    tiff.extend_from_slice(&1_u16.to_le_bytes());
    tiff.extend_from_slice(b"\x03\x90\x02\0\x14\0\0\0\x38\0\0\0");
    tiff.extend_from_slice(&0_u32.to_le_bytes());
    tiff.extend_from_slice(b"2025:05:01 07:23:10\0");
    let mut app1 = b"Exif\0\0".to_vec();
    app1.extend_from_slice(&tiff);
    jpeg.extend_from_slice(&[0xff, 0xe1]);
    jpeg.extend_from_slice(
        &u16::try_from(app1.len() + 2)
            .unwrap_or_default()
            .to_be_bytes(),
    );
    jpeg.extend_from_slice(&app1);
    if !felirat.is_empty() || !kulcsszavak.is_empty() {
        // APP13 Photoshop IRB, benne az IPTC felirat és kulcsszavak.
        let mut iptc = vec![0x1c, 0x01, 0x5a, 0x00, 0x03, 0x1b, 0x25, 0x47];
        let adat = |cimke: u8, ertek: &str, iptc: &mut Vec<u8>| {
            iptc.extend_from_slice(&[0x1c, 0x02, cimke]);
            iptc.extend_from_slice(&u16::try_from(ertek.len()).unwrap_or_default().to_be_bytes());
            iptc.extend_from_slice(ertek.as_bytes());
        };
        if !felirat.is_empty() {
            adat(120, felirat, &mut iptc);
        }
        for kulcsszo in kulcsszavak {
            adat(25, kulcsszo, &mut iptc);
        }
        let mut app13 = b"Photoshop 3.0\0".to_vec();
        app13.extend_from_slice(b"8BIM\x04\x04\0\0");
        app13.extend_from_slice(&u32::try_from(iptc.len()).unwrap_or_default().to_be_bytes());
        app13.extend_from_slice(&iptc);
        if iptc.len() % 2 == 1 {
            app13.push(0);
        }
        jpeg.extend_from_slice(&[0xff, 0xed]);
        jpeg.extend_from_slice(
            &u16::try_from(app13.len() + 2)
                .unwrap_or_default()
                .to_be_bytes(),
        );
        jpeg.extend_from_slice(&app13);
    }
    // SOF0 a mérettel, majd SOS és EOI.
    jpeg.extend_from_slice(&[0xff, 0xc0, 0x00, 0x0b, 0x08]);
    jpeg.extend_from_slice(&mag.to_be_bytes());
    jpeg.extend_from_slice(&szel.to_be_bytes());
    jpeg.extend_from_slice(&[0x01, 0x01, 0x11, 0x00]);
    jpeg.extend_from_slice(b"\xff\xda\x00\x08\x01\x01\x00\x00\x3f\x00\xff\xd9");
    jpeg
}

fn teszt_mappa(nev: &str) -> Result<PathBuf, String> {
    let ut = std::env::temp_dir().join(format!("pr-idx-{nev}-{}", std::process::id()));
    let _ = fs::remove_dir_all(&ut);
    fs::create_dir_all(&ut).map_err(|hiba| hiba.to_string())?;
    Ok(ut)
}

fn foto(ut: PathBuf, meret: usize, mtime_ns: i128) -> pr_scan::Foto {
    pr_scan::Foto {
        ut,
        meret: meret as u64,
        mtime_ns,
    }
}

#[test]
fn a_fajl_metaadat_beolvasodik_es_az_iptc_felirat_gyoz() -> Result<(), String> {
    let gyoker = teszt_mappa("meta-szinkron")?;
    let kepek = gyoker.join("kepek");
    fs::create_dir_all(&kepek).map_err(|hiba| hiba.to_string())?;
    let elso = meta_jpeg(32, 16, "balatoni naplemente", &["balaton", "nyár"]);
    let masodik = meta_jpeg(8, 6, "", &[]);
    fs::write(kepek.join("IMG_0001.jpg"), &elso).map_err(|hiba| hiba.to_string())?;
    fs::write(kepek.join("IMG_0002.jpg"), &masodik).map_err(|hiba| hiba.to_string())?;
    fs::write(
        kepek.join(".picasa.ini"),
        "[IMG_0001.jpg]\ncaption=ini felirat\n[IMG_0002.jpg]\ncaption=ini felirat\n",
    )
    .map_err(|hiba| hiba.to_string())?;
    let mut index =
        crate::Index::megnyit(&gyoker.join("index.sqlite")).map_err(|e| e.to_string())?;
    let fotok = vec![
        foto(kepek.join("IMG_0001.jpg"), elso.len(), 1_000),
        foto(kepek.join("IMG_0002.jpg"), masodik.len(), 2_000),
    ];
    let frissit = |index: &mut crate::Index, fotok: Vec<pr_scan::Foto>| {
        index
            .frissit(&[crate::Mappa {
                ut: kepek.clone(),
                nev: "kepek".to_owned(),
                fotok,
            }])
            .map_err(|hiba| hiba.to_string())
    };
    frissit(&mut index, fotok.clone())?;

    let sorok = index
        .kepek_bongeszeshez(&kepek)
        .map_err(|e| e.to_string())?;
    assert_eq!(sorok.len(), 2);
    assert_eq!(sorok[0].taken_at.as_deref(), Some("2025-05-01T07:23:10"));
    assert_eq!(sorok[0].orientation, 6);
    assert_eq!((sorok[0].width, sorok[0].height), (Some(32), Some(16)));
    let allapot = index.allapot_adatok().map_err(|e| e.to_string())?;
    let adat = |nev: &str| {
        allapot
            .iter()
            .find(|(ut, _)| ut.ends_with(nev))
            .map(|(_, adat)| adat.clone())
    };
    let elso_adat = adat("IMG_0001.jpg").ok_or_else(|| "az első kép adata hiányzik".to_owned())?;
    assert_eq!(elso_adat.felirat.as_deref(), Some("balatoni naplemente"));
    assert_eq!(elso_adat.kulcsszavak.as_deref(), Some("balaton,nyár"));
    let masodik_adat =
        adat("IMG_0002.jpg").ok_or_else(|| "a második kép adata hiányzik".to_owned())?;
    assert_eq!(masodik_adat.felirat.as_deref(), Some("ini felirat"));
    // A "nyár" csak kulcsszó, feliratban és fájlnévben nincs: a találat
    // a kulcsszó keresését igazolja, nem a feliratot.
    for keresett in ["naplemente", "balaton", "nyár"] {
        let talalat = index.keres(keresett).map_err(|e| e.to_string())?;
        assert_eq!(talalat.len(), 1, "a keresés nem talál: {keresett}");
        assert!(talalat[0].ut.ends_with("IMG_0001.jpg"));
    }

    // Változatlan méret és idő mellett a fájlt nem olvassa újra: a tartalom
    // cseréje sem írja át a metaadatot, az ini-frissítés viszont átmegy.
    fs::write(kepek.join("IMG_0001.jpg"), vec![0_u8; elso.len()]).map_err(|e| e.to_string())?;
    fs::write(
        kepek.join(".picasa.ini"),
        "[IMG_0001.jpg]\ncaption=ini felirat\n[IMG_0002.jpg]\ncaption=ini felirat\nstar=yes\n",
    )
    .map_err(|hiba| hiba.to_string())?;
    frissit(&mut index, fotok)?;
    let sorok = index
        .kepek_bongeszeshez(&kepek)
        .map_err(|e| e.to_string())?;
    assert_eq!(sorok[0].taken_at.as_deref(), Some("2025-05-01T07:23:10"));
    assert_eq!((sorok[0].width, sorok[0].height), (Some(32), Some(16)));
    assert!(sorok[1].csillag, "az ini csillaga nem ment át");
    assert_eq!((sorok[1].width, sorok[1].height), (Some(8), Some(6)));
    // Változatlan fájlnál a felirat és a kulcsszavak is megmaradnak: az
    // IPTC-felirat továbbra is az ini-felirat előtt áll, a második kép
    // ini-felirata sem vész el, ha az újraolvasás elmarad.
    let allapot = index.allapot_adatok().map_err(|e| e.to_string())?;
    let adat = |nev: &str| {
        allapot
            .iter()
            .find(|(ut, _)| ut.ends_with(nev))
            .map(|(_, adat)| adat.clone())
    };
    let elso_adat = adat("IMG_0001.jpg").ok_or_else(|| "az első kép adata hiányzik".to_owned())?;
    assert_eq!(elso_adat.felirat.as_deref(), Some("balatoni naplemente"));
    assert_eq!(elso_adat.kulcsszavak.as_deref(), Some("balaton,nyár"));
    let masodik_adat =
        adat("IMG_0002.jpg").ok_or_else(|| "a második kép adata hiányzik".to_owned())?;
    assert_eq!(masodik_adat.felirat.as_deref(), Some("ini felirat"));

    // Megváltozott fájl újraolvasódik és frissül.
    let uj_masodik = meta_jpeg(64, 8, "új felirat", &[]);
    fs::write(kepek.join("IMG_0002.jpg"), &uj_masodik).map_err(|e| e.to_string())?;
    frissit(
        &mut index,
        vec![
            foto(kepek.join("IMG_0001.jpg"), elso.len(), 1_000),
            foto(kepek.join("IMG_0002.jpg"), uj_masodik.len(), 3_000),
        ],
    )?;
    let sorok = index
        .kepek_bongeszeshez(&kepek)
        .map_err(|e| e.to_string())?;
    assert_eq!((sorok[1].width, sorok[1].height), (Some(64), Some(8)));
    let allapot = index.allapot_adatok().map_err(|e| e.to_string())?;
    let masodik_adat = allapot
        .iter()
        .find(|(ut, _)| ut.ends_with("IMG_0002.jpg"))
        .map(|(_, adat)| adat.clone())
        .ok_or_else(|| "a második kép adata hiányzik".to_owned())?;
    assert_eq!(masodik_adat.felirat.as_deref(), Some("új felirat"));
    let _ = fs::remove_dir_all(&gyoker);
    Ok(())
}

#[test]
fn ket_azonos_nevu_mappa_ket_sor_ugyanaz_az_ut_egy_sor() -> Result<(), String> {
    let gyoker = teszt_mappa("azonos-nevu-mappak")?;
    let nyar = gyoker.join("nyar").join("Duplikátumok");
    let tel = gyoker.join("tel").join("Duplikátumok");
    for mappa in [&nyar, &tel] {
        fs::create_dir_all(mappa).map_err(|hiba| hiba.to_string())?;
        fs::write(mappa.join("a.jpg"), meta_jpeg(8, 6, "", &[])).map_err(|e| e.to_string())?;
    }
    let fajl = gyoker.join("index.sqlite");
    let mut index = crate::Index::megnyit(&fajl).map_err(|e| e.to_string())?;
    let mappa = |ut: &PathBuf| crate::Mappa {
        ut: ut.clone(),
        nev: "Duplikátumok".to_owned(),
        fotok: vec![foto(ut.join("a.jpg"), 100, 1_000)],
    };
    // Ugyanaz a mappa kétszer is szerepel a beolvasásban: egy sor marad.
    index
        .frissit(&[mappa(&nyar), mappa(&tel), mappa(&nyar)])
        .map_err(|hiba| hiba.to_string())?;

    let sorok = index.mappak().map_err(|e| e.to_string())?;
    assert_eq!(sorok.len(), 2, "mappánként pontosan egy sor jár: {sorok:?}");
    assert!(sorok.iter().all(|sor| sor.nev == "Duplikátumok"));
    assert_ne!(sorok[0].ut, sorok[1].ut, "a két sor útja nem különbözik");
    let utak: std::collections::HashSet<&PathBuf> = sorok.iter().map(|sor| &sor.ut).collect();
    assert_eq!(utak, [&nyar, &tel].into_iter().collect());
    // A sor neve az út utolsó szakasza, ezért a két különböző mappa
    // azonos névvel áll a listában, külön úttal.
    for sor in &sorok {
        assert_eq!(
            sor.ut
                .file_name()
                .map(|nev| nev.to_string_lossy().into_owned()),
            Some(sor.nev.clone())
        );
    }

    // Ugyanarra az útra második sor az adatbázisba sem kerülhet be, az
    // olvasatlan jelölés viszont soronként külön él.
    let db = rusqlite::Connection::open(&fajl).map_err(|e| e.to_string())?;
    let beszuras = db.execute(
        "INSERT INTO mappak (ut, nev) VALUES (?1, 'Duplikátumok')",
        rusqlite::params![crate::ut_bajtok(&nyar)],
    );
    let hiba = beszuras.map_err(|hiba| hiba.to_string()).err();
    assert!(
        hiba.as_deref()
            .is_some_and(|szoveg| szoveg.contains("UNIQUE")),
        "nem az egyedi sor akadályozta a második sort: {hiba:?}"
    );
    db.execute(
        "UPDATE mappak SET unread = (ut = ?1)",
        rusqlite::params![crate::ut_bajtok(&tel)],
    )
    .map_err(|e| e.to_string())?;
    let sorok = index.mappak().map_err(|e| e.to_string())?;
    let olvasatlan: Vec<bool> = sorok.iter().map(|sor| sor.olvasatlan).collect();
    assert_eq!(olvasatlan.iter().filter(|jel| **jel).count(), 1);
    // A jelölés ahhoz a sorhoz tartozik, amelyikre állították: a téli
    // mappa olvasatlan, a nyári nem, azonos név mellett is külön élnek.
    for sor in &sorok {
        assert_eq!(sor.olvasatlan, sor.ut == tel, "rossz sor olvasatlan");
    }
    let _ = fs::remove_dir_all(&gyoker);
    Ok(())
}
