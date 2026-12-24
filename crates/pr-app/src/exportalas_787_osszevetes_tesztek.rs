//! A PicasaPy valódi exportjával való mezőnkénti összevetés tesztje (#787), több forrásképen.

use super::*;
use std::time::{Duration, SystemTime};

fn be_tabla_ossze(mezok: &[(u16, u16, u32, u32)], kov: u32) -> Vec<u8> {
    let mut ki = (mezok.len() as u16).to_be_bytes().to_vec();
    for (tag, tipus, db, ertek) in mezok {
        ki.extend_from_slice(&tag.to_be_bytes());
        ki.extend_from_slice(&tipus.to_be_bytes());
        ki.extend_from_slice(&db.to_be_bytes());
        let nyers = if *tipus == 3 && *db == 1 {
            [((*ertek as u16).to_be_bytes()), [0, 0]].concat()
        } else {
            ertek.to_be_bytes().to_vec()
        };
        ki.extend_from_slice(&nyers);
    }
    ki.extend_from_slice(&kov.to_be_bytes());
    ki
}

fn be_szm(tiff: &[u8], h: usize, n: usize) -> u32 {
    tiff[h..h + n]
        .iter()
        .fold(0u32, |e, &b| (e << 8) | u32::from(b))
}

fn be_ifd_bejegyzesek(tiff: &[u8], ifd: usize) -> Vec<(u16, u16, u32, u32)> {
    let db = be_szm(tiff, ifd, 2) as usize;
    (0..db)
        .map(|i| {
            let h = ifd + 2 + i * 12;
            (
                be_szm(tiff, h, 2) as u16,
                be_szm(tiff, h + 2, 2) as u16,
                be_szm(tiff, h + 4, 4),
                be_szm(tiff, h + 8, 4),
            )
        })
        .collect()
}

#[test]
fn tdd787_picasapy_mezonkenti_osszevetes_tobb_forraskepen() -> Result<(), String> {
    let tar = Tar::uj("picasapy-tobb-kep")?;
    kep(&tar.f("alap800.jpg"), 800, 600)?;
    kep(&tar.f("alap640.jpg"), 640, 480)?;
    kep(&tar.f("ures_meta.jpg"), 500, 375)?;
    let alap500_mtime = SystemTime::UNIX_EPOCH + Duration::from_secs(1_700_000_000);
    fs::File::options()
        .write(true)
        .open(tar.f("ures_meta.jpg"))
        .map_err(|e| e.to_string())?
        .set_modified(alap500_mtime)
        .map_err(|e| e.to_string())?;

    // 1. forrás: LE kamerás kép (Orient=6, GPS, MakerNote, Interop, IFD1, XMP)
    let ifd0_1 = tabla(
        &[
            (0x010F, 2, 6, 74),
            (0x0112, 3, 1, 6),
            (0x0132, 2, 20, 80),
            (0x8769, 4, 1, 100),
            (0x8825, 4, 1, 206),
        ],
        290,
    );
    let exif_1 = tabla(
        &[
            (0x9003, 2, 20, 166),
            (0x927C, 7, 20, 186),
            (0xA002, 4, 1, 800),
            (0xA003, 4, 1, 600),
            (0xA005, 4, 1, 272),
        ],
        0,
    );
    let gps_1 = tabla(
        &[
            (0x0000, 1, 4, u32::from_le_bytes([2, 3, 0, 0])),
            (0x0001, 2, 2, u32::from_le_bytes(*b"N\0\0\0")),
            (0x0002, 5, 3, 248),
        ],
        0,
    );
    let mut gps_lat = Vec::new();
    for v in [47u32, 1, 30, 1, 0, 1] {
        gps_lat.extend_from_slice(&v.to_le_bytes());
    }
    let interop_1 = tabla(&[(0x0001, 2, 4, u32::from_le_bytes(*b"R98\0"))], 0);
    let ifd1_1 = tabla(&[(0x0201, 4, 1, 320), (0x0202, 4, 1, 16)], 0);
    let tiff_1 = [
        b"II*\0\x08\0\0\0".as_slice(),
        &ifd0_1,
        b"Canon\0",
        b"2020:01:02 03:04:05\0",
        &exif_1,
        b"2019:08:09 10:11:12\0",
        b"CANON_MAKERNOTE_DATA",
        &gps_1,
        &gps_lat,
        &interop_1,
        &ifd1_1,
        b"OLD_CAMERA_THUMB",
    ]
    .concat();
    let xmp_1 = concat!(
        "<x:xmpmeta xmlns:x=\"adobe:ns:meta/\">",
        "<rdf:RDF xmlns:rdf=\"http://www.w3.org/1999/02/22-rdf-syntax-ns#\">",
        "<rdf:Description rdf:about=\"\" xmlns:xmp=\"http://ns.adobe.com/xap/1.0/\" ",
        "xmlns:exif=\"http://ns.adobe.com/exif/1.0/\" xmlns:dc=\"http://purl.org/dc/elements/1.1/\" ",
        "xmp:ModifyDate=\"2020-01-02T03:04:05+01:00\" exif:PixelXDimension=\"800\" ",
        "exif:Make=\"Canon\" exif:DateTimeOriginal=\"2019:08:09 10:11:12\">",
        "<dc:subject><rdf:Bag><rdf:li>utazas</rdf:li></rdf:Bag></dc:subject>",
        "</rdf:Description></rdf:RDF></x:xmpmeta>"
    );
    fs::write(
        tar.f("le_kamera.jpg"),
        szegmensekkel(
            &bajtok(&tar.f("alap800.jpg"))?,
            &[
                szegmens(0xE1, &[b"Exif\0\0".as_slice(), &tiff_1].concat()),
                szegmens(
                    0xE1,
                    &[
                        b"http://ns.adobe.com/xap/1.0/\0".as_slice(),
                        xmp_1.as_bytes(),
                    ]
                    .concat(),
                ),
            ],
        ),
    )
    .map_err(|e| e.to_string())?;

    // 2. forrás: Nagyvégű (MM\0*) kamerás kép (Orient=8, Interop nélkül, kézi dátummal)
    let ifd0_2 = be_tabla_ossze(
        &[
            (0x010F, 2, 6, 62),
            (0x0112, 3, 1, 8),
            (0x0132, 2, 20, 68),
            (0x8769, 4, 1, 88),
        ],
        0,
    );
    let exif_2 = be_tabla_ossze(&[(0xA002, 4, 1, 640), (0xA003, 4, 1, 480)], 0);
    let tiff_2 = [
        b"MM\0*\x00\x00\x00\x08".as_slice(),
        &ifd0_2,
        b"Nikon\0",
        b"2021:02:03 04:05:06\0",
        &exif_2,
    ]
    .concat();
    fs::write(
        tar.f("be_kamera.jpg"),
        szegmensekkel(
            &bajtok(&tar.f("alap640.jpg"))?,
            &[szegmens(0xE1, &[b"Exif\0\0".as_slice(), &tiff_2].concat())],
        ),
    )
    .map_err(|e| e.to_string())?;

    // 3. forrás: Csak EXIF, XMP nélkül
    let ifd0_3 = tabla(&[(0x0132, 2, 20, 38), (0x8769, 4, 1, 58)], 0);
    let exif_3 = tabla(&[(0x9003, 2, 20, 76)], 0);
    let tiff_3 = [
        b"II*\0\x08\0\0\0".as_slice(),
        &ifd0_3,
        b"2020:01:02 03:04:05\0",
        &exif_3,
        b"2018:07:06 05:04:03\0",
    ]
    .concat();
    fs::write(
        tar.f("csak_exif.jpg"),
        szegmensekkel(
            &bajtok(&tar.f("alap640.jpg"))?,
            &[szegmens(0xE1, &[b"Exif\0\0".as_slice(), &tiff_3].concat())],
        ),
    )
    .map_err(|e| e.to_string())?;

    let j = exportal_idozonaval(
        &[
            Elem {
                forras: tar.f("le_kamera.jpg"),
                taken_at_override: None,
            },
            Elem {
                forras: tar.f("be_kamera.jpg"),
                taken_at_override: Some("2024-11-12T13:14:15".to_owned()),
            },
            Elem {
                forras: tar.f("ures_meta.jpg"),
                taken_at_override: None,
            },
            Elem {
                forras: tar.f("csak_exif.jpg"),
                taken_at_override: None,
            },
        ],
        &tar.cel(),
        &merettel(480),
        |idok| vec![Some(3600); idok.len()],
    );
    assert!(j.hibas.is_empty(), "{:?}", j.okok);

    // 1. összevetés: le_kamera.jpg -> (360, 480)
    let ki1 = bajtok(&tar.cel().join("le_kamera.jpg"))?;
    assert!(!ki1.windows(16).any(|w| w == b"OLD_CAMERA_THUMB"));
    assert_eq!(meret(&tar.cel().join("le_kamera.jpg"))?, (360, 480));
    let exif_ki1 = exif_szegmens_a_kimenetbol(&ki1).ok_or("le_kamera: nincs EXIF")?;
    let tiff1 = &exif_ki1[10..];
    let ifd0_be1 = bejegyzes_ellenorzes_le(tiff1, 360, 480)?;
    assert_eq!(
        ifd0_be1.iter().map(|b| b.0).collect::<Vec<_>>(),
        [0x010F, 0x0112, 0x0131, 0x0132, 0x013B, 0x8769, 0x8825]
    );
    let make1 = ifd0_be1.iter().find(|b| b.0 == 0x010F).ok_or("0x010F")?.3 as usize;
    assert_eq!(&tiff1[make1..make1 + 6], b"Canon\0");
    let gps_h1 = ifd0_be1.iter().find(|b| b.0 == 0x8825).ok_or("0x8825")?.3 as usize;
    let gps_be1 = ifd_bejegyzesek(tiff1, gps_h1);
    assert_eq!(gps_be1.len(), 3);
    let lat_off = gps_be1.iter().find(|b| b.0 == 0x0002).ok_or("0x0002")?.3 as usize;
    assert_eq!(&tiff1[lat_off..lat_off + 24], gps_lat.as_slice());
    let xmp_ki1 = xmp_szegmens_a_kimenetbol(&ki1).ok_or("le_kamera: nincs XMP")?;
    assert!(!xmp_ki1.contains("PixelXDimension"));
    assert!(!xmp_ki1.contains("exif:Make"));
    assert!(xmp_ki1.contains("exif:DateTimeOriginal=\"2019:08:09 10:11:12\""));
    assert!(xmp_ki1.contains("<rdf:li>utazas</rdf:li>"));

    // 2. összevetés: be_kamera.jpg (MM\0*) -> (360, 480)
    let ki2 = bajtok(&tar.cel().join("be_kamera.jpg"))?;
    assert_eq!(meret(&tar.cel().join("be_kamera.jpg"))?, (360, 480));
    let exif_ki2 = exif_szegmens_a_kimenetbol(&ki2).ok_or("be_kamera: nincs EXIF")?;
    let tiff2 = &exif_ki2[10..];
    assert_eq!(&tiff2[..4], b"MM\0*", "a nagyvégű fejléc maradjon meg");
    let ifd0_be2 = be_ifd_bejegyzesek(tiff2, be_szm(tiff2, 4, 4) as usize);
    assert_eq!(
        ifd0_be2.iter().map(|b| b.0).collect::<Vec<_>>(),
        [0x010F, 0x0112, 0x0131, 0x0132, 0x013B, 0x8769]
    );
    let exif_h2 = ifd0_be2.iter().find(|b| b.0 == 0x8769).ok_or("0x8769")?.3 as usize;
    let exif_be2 = be_ifd_bejegyzesek(tiff2, exif_h2);
    assert_eq!(
        exif_be2.iter().map(|b| b.0).collect::<Vec<_>>(),
        [0x9000, 0x9003, 0xA002, 0xA003, 0xA005]
    );
    let dto2 = exif_be2.iter().find(|b| b.0 == 0x9003).ok_or("0x9003")?.3 as usize;
    assert_eq!(&tiff2[dto2..dto2 + 20], b"2024:11:12 13:14:15\0");
    assert_eq!(
        exif_be2.iter().find(|b| b.0 == 0xA002).map(|b| (b.1, b.3)),
        Some((4, 360))
    );
    assert_eq!(
        exif_be2.iter().find(|b| b.0 == 0xA003).map(|b| (b.1, b.3)),
        Some((4, 480))
    );
    let interop_h2 = exif_be2.iter().find(|b| b.0 == 0xA005).ok_or("0xA005")?.3 as usize;
    let interop_be2 = be_ifd_bejegyzesek(tiff2, interop_h2);
    assert_eq!(
        interop_be2
            .iter()
            .map(|b| (b.0, b.1, b.3))
            .collect::<Vec<_>>(),
        [
            (0x0002, 7, u32::from_be_bytes(*b"0100")),
            (0x1001, 4, 640),
            (0x1002, 4, 480),
        ]
    );
    let xmp_ki2 = xmp_szegmens_a_kimenetbol(&ki2).ok_or("be_kamera: nincs XMP")?;
    assert!(xmp_ki2.contains("xmp:ModifyDate=\""));
    assert!(!xmp_ki2.contains("dc:creator"));

    // 3. összevetés: ures_meta.jpg -> (480, 360), teljes EXIF + copy_signature XMP + IFD1
    let ki3 = bajtok(&tar.cel().join("ures_meta.jpg"))?;
    assert_eq!(meret(&tar.cel().join("ures_meta.jpg"))?, (480, 360));
    let exif_ki3 = exif_szegmens_a_kimenetbol(&ki3).ok_or("ures_meta: nincs EXIF")?;
    let tiff3 = &exif_ki3[10..];
    let ifd0_be3 = ifd_bejegyzesek(tiff3, tiff_szm(tiff3, 4, 4) as usize);
    assert_eq!(
        ifd0_be3.iter().map(|b| b.0).collect::<Vec<_>>(),
        [0x0131, 0x0132, 0x013B, 0x8769]
    );
    let exif_h3 = ifd0_be3.iter().find(|b| b.0 == 0x8769).ok_or("0x8769")?.3 as usize;
    let exif_be3 = ifd_bejegyzesek(tiff3, exif_h3);
    assert_eq!(
        exif_be3.iter().map(|b| b.0).collect::<Vec<_>>(),
        [0x9000, 0x9003, 0xA002, 0xA003, 0xA005]
    );
    let dto3 = exif_be3.iter().find(|b| b.0 == 0x9003).ok_or("0x9003")?.3 as usize;
    assert_eq!(&tiff3[dto3..dto3 + 20], b"2023:11:14 23:13:20\0");
    let interop_h3 = exif_be3.iter().find(|b| b.0 == 0xA005).ok_or("0xA005")?.3 as usize;
    let interop_be3 = ifd_bejegyzesek(tiff3, interop_h3);
    assert_eq!(
        interop_be3.iter().map(|b| (b.0, b.3)).collect::<Vec<_>>(),
        [
            (0x0002, u32::from_le_bytes(*b"0100")),
            (0x1001, 500),
            (0x1002, 375)
        ]
    );
    let xmp_ki3 = xmp_szegmens_a_kimenetbol(&ki3).ok_or("ures_meta: nincs XMP")?;
    assert!(xmp_ki3.contains("exif:DateTimeOriginal=\"2023-11-14T23:13:20+01:00\""));
    assert!(
        xmp_ki3.contains("<dc:creator><rdf:Seq><rdf:li>PicaRust</rdf:li></rdf:Seq></dc:creator>")
    );

    // 4. összevetés: csak_exif.jpg -> (480, 360), minimális XMP és megőrzött DateTimeOriginal
    let ki4 = bajtok(&tar.cel().join("csak_exif.jpg"))?;
    let exif_ki4 = exif_szegmens_a_kimenetbol(&ki4).ok_or("csak_exif: nincs EXIF")?;
    let tiff4 = &exif_ki4[10..];
    let ifd0_be4 = ifd_bejegyzesek(tiff4, tiff_szm(tiff4, 4, 4) as usize);
    let exif_h4 = ifd0_be4.iter().find(|b| b.0 == 0x8769).ok_or("0x8769")?.3 as usize;
    let exif_be4 = ifd_bejegyzesek(tiff4, exif_h4);
    let dto4 = exif_be4.iter().find(|b| b.0 == 0x9003).ok_or("0x9003")?.3 as usize;
    assert_eq!(&tiff4[dto4..dto4 + 20], b"2018:07:06 05:04:03\0");
    let xmp_ki4 = xmp_szegmens_a_kimenetbol(&ki4).ok_or("csak_exif: nincs XMP")?;
    assert!(xmp_ki4.contains("xmp:ModifyDate=\""));
    assert!(!xmp_ki4.contains("dc:creator"));
    assert!(!xmp_ki4.contains("exif:DateTimeOriginal"));
    Ok(())
}

fn bejegyzes_ellenorzes_le(
    tiff: &[u8],
    vart_w: u32,
    vart_h: u32,
) -> Result<Vec<(u16, u16, u32, u32)>, String> {
    let ifd0_h = tiff_szm(tiff, 4, 4) as usize;
    let ifd0_be = ifd_bejegyzesek(tiff, ifd0_h);
    let exif_h = ifd0_be.iter().find(|b| b.0 == 0x8769).ok_or("0x8769")?.3 as usize;
    let exif_be = ifd_bejegyzesek(tiff, exif_h);
    assert_eq!(
        exif_be.iter().map(|b| b.0).collect::<Vec<_>>(),
        [0x9000, 0x9003, 0x927C, 0xA002, 0xA003, 0xA005]
    );
    assert_eq!(
        exif_be.iter().find(|b| b.0 == 0xA002).map(|b| (b.1, b.3)),
        Some((4, vart_w))
    );
    assert_eq!(
        exif_be.iter().find(|b| b.0 == 0xA003).map(|b| (b.1, b.3)),
        Some((4, vart_h))
    );
    let mn_off = exif_be.iter().find(|b| b.0 == 0x927C).ok_or("0x927C")?.3 as usize;
    assert_eq!(&tiff[mn_off..mn_off + 20], b"CANON_MAKERNOTE_DATA");
    let dto_off = exif_be.iter().find(|b| b.0 == 0x9003).ok_or("0x9003")?.3 as usize;
    assert_eq!(&tiff[dto_off..dto_off + 20], b"2019:08:09 10:11:12\0");
    let interop_h = exif_be.iter().find(|b| b.0 == 0xA005).ok_or("0xA005")?.3 as usize;
    let interop_be = ifd_bejegyzesek(tiff, interop_h);
    assert_eq!(
        interop_be.iter().map(|b| (b.0, b.3)).collect::<Vec<_>>(),
        [
            (0x0001, u32::from_le_bytes(*b"R98\0")),
            (0x0002, u32::from_le_bytes(*b"0100")),
            (0x1001, 800),
            (0x1002, 600),
        ]
    );
    let ifd1_h = tiff_szm(tiff, ifd0_h + 2 + ifd0_be.len() * 12, 4) as usize;
    assert_ne!(ifd1_h, 0);
    let ifd1_be = ifd_bejegyzesek(tiff, ifd1_h);
    assert_eq!(
        ifd1_be.iter().map(|b| b.0).collect::<Vec<_>>(),
        [0x0103, 0x011A, 0x011B, 0x0128, 0x0201, 0x0202]
    );
    Ok(ifd0_be)
}

/// A dátumfelülírás időzónája minden alakban elhagyható, a sérült szöveg hiba, nem összeomlás.
#[test]
fn a_datumfeluliras_idozonaja_minden_alakban_elhagyhato_787() {
    let vart = Ok("2024:05:06 07:08:09".to_owned());
    for veg in ["", "Z", "+01", "-0230", "+01:00"] {
        let nyers = format!("2024-05-06T07:08:09{veg}");
        assert_eq!(super::super::exif_feluliras_datum(&nyers), vart, "{nyers}");
    }
    assert!(super::super::exif_feluliras_datum("2024-05-őő 07:08:09 +árvíz").is_err());
}
