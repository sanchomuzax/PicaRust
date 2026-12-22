//! A másolat-mentés magjának próbái ideiglenes mappában, valódi fájlokkal.

use super::*;
use std::fmt::Debug;
use std::sync::atomic::{AtomicUsize, Ordering};

type Eredmeny = Result<(), String>;

fn jo<T, E: Debug>(eredmeny: Result<T, E>) -> Result<T, String> {
    eredmeny.map_err(|hiba| format!("{hiba:?}"))
}

fn probamappa(nev: &str) -> Result<PathBuf, String> {
    static SORSZAM: AtomicUsize = AtomicUsize::new(0);
    let mappa = std::env::temp_dir().join(format!(
        "picarust-601-{nev}-{}-{}",
        std::process::id(),
        SORSZAM.fetch_add(1, Ordering::Relaxed)
    ));
    drop(fs::remove_dir_all(&mappa));
    jo(fs::create_dir_all(&mappa))?;
    Ok(mappa)
}

/// Színátmenetes forráskép szépia szerkesztéssel és negyedfordulattal az ini-ben.
fn forraskep(mappa: &Path) -> Result<PathBuf, String> {
    let kep = RgbImage::from_fn(32, 16, |x, y| {
        image::Rgb([(x * 8) as u8, (y * 16) as u8, 128])
    });
    let forras = mappa.join("kep.jpg");
    jo(kep.save(&forras))?;
    jo(fs::write(
        mappa.join(".picasa.ini"),
        "[kep.jpg]\nfilters=sepia=1;\nrotate=rotate(1)\n",
    ))?;
    Ok(forras)
}

#[test]
fn a_masolat_a_001_nevet_kapja_es_beegeti_a_szerkesztest() -> Eredmeny {
    let mappa = probamappa("masolat")?;
    let forras = forraskep(&mappa)?;
    let forras_elotte = jo(fs::read(&forras))?;
    let ini_elotte = jo(fs::read(mappa.join(".picasa.ini")))?;
    assert_eq!(
        jo(kovetkezo_masolat_ut(&forras))?,
        mappa.join("kep-001.jpg")
    );

    let cel = jo(masolat_mentese(&forras, None))?;

    assert_eq!(cel, mappa.join("kep-001.jpg"));
    assert_eq!(jo(fs::read(&forras))?, forras_elotte, "a forrás változott");
    assert_eq!(
        jo(fs::read(mappa.join(".picasa.ini")))?,
        ini_elotte,
        "az ini változott"
    );
    assert!(
        jo(fs::read(&cel))?.starts_with(&[0xff, 0xd8]),
        "a másolat nem JPEG"
    );
    // a forgatás beégett: 32x16 helyett 16x32; a szépia miatt a vörös csatorna erősebb
    let kep = jo(image::open(&cel))?.to_rgb8();
    assert_eq!(kep.dimensions(), (16, 32));
    let pixel = kep.get_pixel(8, 16).0;
    assert!(pixel[0] > pixel[2], "a szépia nem égett be: {pixel:?}");
    assert_eq!(
        jo(kovetkezo_masolat_ut(&forras))?,
        mappa.join("kep-002.jpg")
    );
    drop(fs::remove_dir_all(&mappa));
    Ok(())
}

#[test]
fn megadott_cel_es_a_hibaagak() -> Eredmeny {
    let mappa = probamappa("hibak")?;
    let forras = forraskep(&mappa)?;
    let cel = mappa.join("sajat.webp");
    assert_eq!(jo(masolat_mentese(&forras, Some(&cel)))?, cel);
    assert!(jo(fs::read(&cel))?.starts_with(b"RIFF"), "a cél nem WebP");

    assert_eq!(
        masolat_mentese(&forras, Some(&forras)),
        Err(MentesHiba::Azonos)
    );
    jo(fs::write(&cel, b"NE-IRD-FELUL"))?;
    assert_eq!(
        masolat_mentese(&forras, Some(&cel)),
        Err(MentesHiba::Utkozes)
    );
    assert_eq!(
        jo(fs::read(&cel))?,
        b"NE-IRD-FELUL",
        "meglévő fájl felülíródott"
    );
    let rossz = mappa.join("uj.xyz");
    assert_eq!(
        masolat_mentese(&forras, Some(&rossz)),
        Err(MentesHiba::Formatum)
    );
    assert!(!rossz.exists(), "formátumhibánál fájl keletkezett");
    let fajl_alatt = forras.join("uj.jpg");
    assert_eq!(
        masolat_mentese(&forras, Some(&fajl_alatt)),
        Err(MentesHiba::Lemez)
    );

    assert_eq!(MentesHiba::Utkozes.cim(), "Hiba");
    assert_eq!(MentesHiba::Azonos.cim(), "Mentés");
    assert!(MentesHiba::Lemez.uzenet().contains("írásvédett"));
    drop(fs::remove_dir_all(&mappa));
    Ok(())
}

#[test]
fn a_sorszamozas_es_a_kiterjesztes_megmarad() -> Eredmeny {
    let mappa = probamappa("sorszam")?;
    let forras = mappa.join("kep.png");
    jo(RgbImage::from_pixel(4, 4, image::Rgb([10, 20, 30])).save(&forras))?;
    jo(fs::write(mappa.join("kep-001.png"), b"x"))?;
    jo(fs::write(mappa.join("kep-002.png"), b"x"))?;
    assert_eq!(
        jo(kovetkezo_masolat_ut(&forras))?,
        mappa.join("kep-003.png")
    );
    let cel = jo(masolat_mentese(&forras, None))?;
    assert_eq!(cel, mappa.join("kep-003.png"));
    assert!(jo(fs::read(&cel))?.starts_with(&[0x89, b'P', b'N', b'G']));
    drop(fs::remove_dir_all(&mappa));
    Ok(())
}

#[test]
fn a_vagas_es_a_tukrozes_is_beeg() -> Eredmeny {
    let mappa = probamappa("vagas")?;
    let forras = forraskep(&mappa)?;
    // tükrözés után vágva, ahogy a PicasaPy: a bal széle az eredeti jobb szél színe
    jo(fs::write(
        mappa.join(".picasa.ini"),
        "[kep.jpg]\nfilters=crop64=1,000000008000ffff;\n\
         crop=rect64(000000008000ffff)\nflipped=flipped(1)\n",
    ))?;
    let cel = jo(masolat_mentese(&forras, None))?;
    let kep = jo(image::open(&cel))?.to_rgb8();
    assert_eq!(kep.dimensions(), (16, 16));
    assert!(kep.get_pixel(0, 8).0[0] > 200, "a tükrözés nem égett be");
    let jobb = kep.get_pixel(15, 8).0[0];
    assert!(
        (100..160).contains(&jobb),
        "a vágás nem a PicasaPy szerinti: {jobb}"
    );
    drop(fs::remove_dir_all(&mappa));
    Ok(())
}

/// Egy APP-szegmens a forrásba: jelölő, hossz, törzs.
fn szegmens(jelolo: u8, torzs: &[u8]) -> Vec<u8> {
    let hossz = torzs.len() + 2;
    let mut ki = vec![0xFF, jelolo, (hossz >> 8) as u8, hossz as u8];
    ki.extend_from_slice(torzs);
    ki
}

#[test]
fn a_masolat_a_forras_exif_es_xmp_adatait_kapja() -> Eredmeny {
    let mappa = probamappa("metaadat")?;
    let forras = forraskep(&mappa)?;
    // EXIF 6-os tájolással és XMP régi dátummal a forrásba, a képadat elé
    let mut torzs = b"II*\0\x08\0\0\0".to_vec();
    torzs.extend_from_slice(&1u16.to_le_bytes());
    torzs.extend_from_slice(&0x0112u16.to_le_bytes());
    torzs.extend_from_slice(&3u16.to_le_bytes());
    torzs.extend_from_slice(&1u32.to_le_bytes());
    torzs.extend_from_slice(&6u16.to_le_bytes());
    torzs.extend_from_slice(&[0, 0]);
    torzs.extend_from_slice(&0u32.to_le_bytes());
    let exif = szegmens(0xE1, &[b"Exif\0\0".as_slice(), &torzs].concat());
    let xmp_szoveg = concat!(
        "<x:xmpmeta xmlns:x=\"adobe:ns:meta/\"><rdf:RDF ",
        "xmlns:rdf=\"http://www.w3.org/1999/02/22-rdf-syntax-ns#\">",
        "<rdf:Description rdf:about=\"\" ",
        "xmlns:xmp=\"http://ns.adobe.com/xap/1.0/\" ",
        "xmlns:dc=\"http://purl.org/dc/elements/1.1/\" ",
        "xmp:ModifyDate=\"2020-01-02T03:04:05+01:00\">",
        "<dc:subject><rdf:Bag><rdf:li>macska</rdf:li></rdf:Bag></dc:subject>",
        "</rdf:Description></rdf:RDF></x:xmpmeta>"
    );
    let xmp = szegmens(
        0xE1,
        &[
            b"http://ns.adobe.com/xap/1.0/\0".as_slice(),
            xmp_szoveg.as_bytes(),
        ]
        .concat(),
    );
    let eredeti = jo(fs::read(&forras))?;
    let mut uj = eredeti[..2].to_vec();
    uj.extend_from_slice(&exif);
    uj.extend_from_slice(&xmp);
    uj.extend_from_slice(&eredeti[2..]);
    jo(fs::write(&forras, &uj))?;

    let cel = jo(masolat_mentese(&forras, None))?;
    let kapott = jo(fs::read(&cel))?;
    let szegmensek = crate::exportalas::metaadat::szegmensek(&kapott);
    let exif_kapott = szegmensek
        .iter()
        .find(|(_, s)| s[4..].starts_with(b"Exif\0\0"))
        .ok_or("a másolatban nincs EXIF")?
        .1;
    // a tájolás bejegyzés értéke 1 lett, a forgatás beégett
    let hely = 4 + 6 + 8 + 2 + 8;
    assert_eq!(&exif_kapott[hely..hely + 2], &[1, 0], "a tájolás nem 1");
    let xmp_kapott = szegmensek
        .iter()
        .find(|(_, s)| s[4..].starts_with(b"http://ns.adobe.com/xap/1.0/\0"))
        .map(|(_, s)| String::from_utf8_lossy(s).into_owned())
        .ok_or("a másolatban nincs XMP")?;
    assert!(xmp_kapott.contains("macska"), "{xmp_kapott}");
    assert!(!xmp_kapott.contains("2020-01-02"), "{xmp_kapott}");
    assert!(xmp_kapott.contains("xmp:ModifyDate=\"20"), "{xmp_kapott}");
    // a forrás érintetlen
    assert_eq!(jo(fs::read(&forras))?, uj);
    drop(fs::remove_dir_all(&mappa));
    Ok(())
}
