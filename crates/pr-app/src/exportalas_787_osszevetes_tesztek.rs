//! A PicasaPy-val való mezőnkénti összevetés tesztjei (#787).

use super::*;

#[test]
fn tdd787_picasapy_mezonkenti_osszevetes() -> Result<(), String> {
    let tar = Tar::uj("picasapy-osszevetes")?;
    kep(&tar.f("alap.jpg"), 640, 480)?;
    let ifd0 = tabla(
        &[
            (0x010F, 2, 7, 74),
            (0x0112, 3, 1, 6),
            (0x0132, 2, 20, 82),
            (0x8769, 4, 1, 102),
            (0x8825, 4, 1, 144),
        ],
        192,
    );
    let exif_ifd = tabla(
        &[
            (0xA002, 4, 1, 640),
            (0xA003, 4, 1, 480),
            (0xA005, 4, 1, 174),
        ],
        0,
    );
    let gps_ifd = tabla(
        &[
            (0x0000, 1, 4, u32::from_le_bytes([2, 3, 0, 0])),
            (0x0001, 2, 2, u32::from_le_bytes(*b"N\0\0\0")),
        ],
        0,
    );
    let interop_ifd = tabla(&[(0x0001, 2, 4, u32::from_le_bytes(*b"R98\0"))], 0);
    let ifd1 = tabla(&[(0x0201, 4, 1, 222), (0x0202, 4, 1, 8)], 0);
    let torzs = [
        b"II*\0\x08\0\0\0".as_slice(),
        &ifd0,
        b"Kamera\0\0",
        b"2020:01:02 03:04:05\0",
        &exif_ifd,
        &gps_ifd,
        &interop_ifd,
        &ifd1,
        b"OLDTHUMB",
    ]
    .concat();
    let xmp = concat!(
        "<x:xmpmeta xmlns:x=\"adobe:ns:meta/\">",
        "<rdf:RDF xmlns:rdf=\"http://www.w3.org/1999/02/22-rdf-syntax-ns#\">",
        "<rdf:Description rdf:about=\"\" xmlns:xmp=\"http://ns.adobe.com/xap/1.0/\" ",
        "xmlns:exif=\"http://ns.adobe.com/exif/1.0/\" xmlns:dc=\"http://purl.org/dc/elements/1.1/\" ",
        "xmp:ModifyDate=\"2020-01-02T03:04:05+01:00\" exif:PixelXDimension=\"640\" ",
        "exif:DateTimeOriginal=\"2020:01:02 03:04:05\">",
        "<dc:subject><rdf:Bag><rdf:li>taj</rdf:li></rdf:Bag></dc:subject>",
        "</rdf:Description></rdf:RDF></x:xmpmeta>"
    );
    fs::write(
        tar.f("src.jpg"),
        szegmensekkel(
            &bajtok(&tar.f("alap.jpg"))?,
            &[
                szegmens(0xE1, &[b"Exif\0\0".as_slice(), &torzs].concat()),
                szegmens(
                    0xE1,
                    &[b"http://ns.adobe.com/xap/1.0/\0".as_slice(), xmp.as_bytes()].concat(),
                ),
            ],
        ),
    )
    .map_err(|e| e.to_string())?;
    fs::write(
        tar.f(".picasa.ini"),
        "[src.jpg]\ncrop=rect64(00000000c000c000)\nfilters=crop64=1,00000000ffffffff;\n",
    )
    .map_err(|e| e.to_string())?;

    let j = exportal(
        &[Elem {
            forras: tar.f("src.jpg"),
            taken_at_override: Some("2024-11-12T13:14:15".to_owned()),
        }],
        &tar.cel(),
        &Beallitasok::default(),
    );
    assert!(j.hibas.is_empty(), "{:?}", j.okok);
    let ki = bajtok(&tar.cel().join("src.jpg"))?;
    assert!(!ki.windows(8).any(|w| w == b"OLDTHUMB"));

    let exif_ki = exif_szegmens_a_kimenetbol(&ki).ok_or("nincs EXIF")?;
    let tiff = &exif_ki[10..];
    let ifd0_be = ifd_bejegyzesek(tiff, tiff_szm(tiff, 4, 4) as usize);
    let ifd0_tagek: Vec<u16> = ifd0_be.iter().map(|b| b.0).collect();
    assert_eq!(
        ifd0_tagek,
        [0x010F, 0x0112, 0x0131, 0x0132, 0x013B, 0x8769, 0x8825]
    );
    assert_eq!(
        ifd0_be.iter().find(|b| b.0 == 0x0112).map(|b| (b.1, b.3)),
        Some((3, 1))
    );
    let sw_off = ifd0_be.iter().find(|b| b.0 == 0x0131).ok_or("sw")?.3 as usize;
    assert_eq!(&tiff[sw_off..sw_off + 9], b"PicaRust\0");

    let exif_mut = ifd0_be.iter().find(|b| b.0 == 0x8769).ok_or("exif")?.3 as usize;
    let exif_be = ifd_bejegyzesek(tiff, exif_mut);
    let exif_tagek: Vec<u16> = exif_be.iter().map(|b| b.0).collect();
    assert_eq!(exif_tagek, [0x9000, 0x9003, 0xA002, 0xA003, 0xA005]);
    let dto_off = exif_be.iter().find(|b| b.0 == 0x9003).ok_or("dto")?.3 as usize;
    assert_eq!(&tiff[dto_off..dto_off + 20], b"2024:11:12 13:14:15\0");
    let (w, h) = meret(&tar.cel().join("src.jpg"))?;
    assert_eq!(
        exif_be.iter().find(|b| b.0 == 0xA002).map(|b| (b.1, b.3)),
        Some((4, w))
    );
    assert_eq!(
        exif_be.iter().find(|b| b.0 == 0xA003).map(|b| (b.1, b.3)),
        Some((4, h))
    );

    let gps_mut = ifd0_be.iter().find(|b| b.0 == 0x8825).ok_or("gps")?.3 as usize;
    let gps_be = ifd_bejegyzesek(tiff, gps_mut);
    assert_eq!(
        gps_be
            .iter()
            .map(|b| (b.0, b.1, b.2, b.3))
            .collect::<Vec<_>>(),
        [
            (0x0000, 1, 4, u32::from_le_bytes([2, 3, 0, 0])),
            (0x0001, 2, 2, u32::from_le_bytes(*b"N\0\0\0")),
        ]
    );

    let interop_mut = exif_be.iter().find(|b| b.0 == 0xA005).ok_or("interop")?.3 as usize;
    let interop_be = ifd_bejegyzesek(tiff, interop_mut);
    assert_eq!(
        interop_be
            .iter()
            .map(|b| (b.0, b.1, b.2, b.3))
            .collect::<Vec<_>>(),
        [
            (0x0001, 2, 4, u32::from_le_bytes(*b"R98\0")),
            (0x0002, 7, 4, u32::from_le_bytes(*b"0100")),
            (0x1001, 4, 1, 640),
            (0x1002, 4, 1, 480),
        ]
    );

    let ifd0_h = tiff_szm(tiff, 4, 4) as usize;
    let ifd1_h = tiff_szm(tiff, ifd0_h + 2 + ifd0_be.len() * 12, 4) as usize;
    let ifd1_be = ifd_bejegyzesek(tiff, ifd1_h);
    assert_eq!(
        ifd1_be.iter().map(|b| b.0).collect::<Vec<_>>(),
        [0x0103, 0x011A, 0x011B, 0x0128, 0x0201, 0x0202]
    );

    let xmp_ki = xmp_szegmens_a_kimenetbol(&ki).ok_or("nincs XMP")?;
    assert!(!xmp_ki.contains("PixelXDimension"), "{xmp_ki}");
    assert!(
        xmp_ki.contains("exif:DateTimeOriginal=\"2020:01:02 03:04:05\""),
        "{xmp_ki}"
    );
    assert!(xmp_ki.contains("<rdf:li>taj</rdf:li>"), "{xmp_ki}");
    Ok(())
}

/// Több forráskép a PicasaPy valódi exportjával, mezőnként (`referencia/picasapy-export-787/`).
#[test]
fn tdd787_picasapy_mezonkenti_osszevetes_tobb_forraskepen() -> Result<(), String> {
    let tar = Tar::uj("picasapy-tobb-kep")?;
    let nevek = [
        "le_kamera.jpg",
        "be_kamera.jpg",
        "ures_meta.jpg",
        "csak_exif.jpg",
    ];
    let elemek = nevek
        .iter()
        .map(|&nev| {
            Ok(Elem {
                forras: super::merce::forrasmasolat(&tar, nev)?,
                taken_at_override: (nev == "be_kamera.jpg")
                    .then(|| "2024-11-12T13:14:15".to_owned()),
            })
        })
        .collect::<Result<Vec<_>, String>>()?;
    // a mérőszkript Europe/Budapest időzónában futott, a forrásfájlok téli időpontúak
    let j = exportal_idozonaval(&elemek, &tar.cel(), &merettel(480), |idok| {
        vec![Some(3600); idok.len()]
    });
    assert!(j.hibas.is_empty(), "{:?}", j.okok);

    for nev in nevek {
        let ki = bajtok(&tar.cel().join(nev))?;
        let mercefajl = super::merce::merce_fajl(&format!("merce/{nev}"))?;
        assert_eq!(meret(&tar.cel().join(nev))?, meret(&mercefajl)?, "{nev}");
        assert!(!ki.windows(16).any(|w| w == b"OLD_CAMERA_THUMB"), "{nev}");
        let mezok = super::merce::kimenet_egyezik(&ki, nev)?;
        // az összevetésből ezek nem maradhatnak ki: Software, Orientation, GPS 0x0000 és 0x0001
        assert_eq!(
            mezok.get(&("0", 0x0131)).map(|m| m.2.as_slice()),
            Some(b"PicaRust\0".as_slice()),
            "{nev}: Software"
        );
        assert_eq!(
            mezok.contains_key(&("0", 0x0112)),
            nev.ends_with("_kamera.jpg"),
            "{nev}: Orientation"
        );
        for tag in [0x0000, 0x0001] {
            assert_eq!(
                mezok.contains_key(&("G", tag)),
                nev == "le_kamera.jpg",
                "{nev}: GPS {tag:#06x}"
            );
        }
    }
    Ok(())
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
