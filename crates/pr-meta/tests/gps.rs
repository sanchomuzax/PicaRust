#[rustfmt::skip]
#[path = "data/gps_fixtures.rs"]
mod gps_fixtures;

use pr_meta::gps::{self, GeoPoint};

#[test]
fn exif_gps_picasapy_meresi_tablaja() {
    let mut elteresek = Vec::new();
    for minta in gps_fixtures::EXIF_CASES {
        let bajtok = dekodol_hex(minta.jpeg_hex);
        let vart = minta.expected.map(|(latitude, longitude)| GeoPoint {
            latitude,
            longitude,
        });
        let tenyleges = gps::gps_from_exif(&bajtok);
        if tenyleges != vart {
            elteresek.push(format!(
                "{}: Rust={tenyleges:?}, PicasaPy={vart:?}",
                minta.name
            ));
        }
    }
    assert!(elteresek.is_empty(), "{}", elteresek.join("\n"));
}

#[test]
fn geotag_olvasas_picasapy_meresi_tablaja() {
    for minta in gps_fixtures::PARSE_CASES {
        let vart = minta.expected.map(|(latitude, longitude)| GeoPoint {
            latitude,
            longitude,
        });
        assert_eq!(gps::parse_geotag(minta.text), vart, "{:?}", minta.text);
    }
}

#[test]
fn geotag_iras_picasapy_meresi_tablaja() {
    for minta in gps_fixtures::FORMAT_CASES {
        let vart = minta.expected.map(str::to_owned);
        assert_eq!(
            gps::format_geotag(minta.latitude, minta.longitude),
            vart,
            "{},{}",
            minta.latitude,
            minta.longitude
        );
    }
}

#[test]
fn geotag_kerekitesi_oda_vissza_picasapy_meresi_tablaja() {
    for minta in gps_fixtures::ROUND_TRIP_CASES {
        let tenyleges = gps::parse_geotag(Some(minta.text))
            .and_then(|point| gps::format_geotag(point.latitude, point.longitude));
        let vart = minta.expected.map(str::to_owned);
        assert_eq!(tenyleges, vart, "{}", minta.text);
    }
}

fn dekodol_hex(szoveg: &str) -> Vec<u8> {
    let (parok, _) = szoveg.as_bytes().as_chunks::<2>();
    parok
        .iter()
        .filter_map(|par| {
            let szamjegyek = std::str::from_utf8(par).ok()?;
            u8::from_str_radix(szamjegyek, 16).ok()
        })
        .collect()
}

#[test]
fn png_gps_adatot_hianyt_es_hibas_exifet_olvas() {
    let minta = gps_fixtures::EXIF_CASES
        .iter()
        .find(|minta| minta.name == "south_east_mm");
    assert!(minta.is_some());
    let jpeg = minta.map_or_else(Vec::new, |minta| dekodol_hex(minta.jpeg_hex));
    let exif_helye = jpeg.windows(6).position(|ablak| ablak == b"Exif\0\0");
    assert!(exif_helye.is_some());
    let exif_helye = exif_helye.unwrap_or_default();
    let szegmens_hossz = u16::from_be_bytes([jpeg[exif_helye - 2], jpeg[exif_helye - 1]]) as usize;
    let szegmens_vege = exif_helye - 4 + 2 + szegmens_hossz;
    let tiff = &jpeg[exif_helye + 6..szegmens_vege];

    let gps = gps::gps_from_exif(&png_minta(Some(tiff)));
    assert!(gps.is_some());
    let gps = gps.unwrap_or(GeoPoint {
        latitude: 0.0,
        longitude: 0.0,
    });
    assert!((gps.latitude - -33.858333333333334).abs() < 1e-10);
    assert!((gps.longitude - 151.20833333333331).abs() < 1e-10);
    assert_eq!(gps::gps_from_exif(&png_minta(None)), None);
    assert_eq!(gps::gps_from_exif(&png_minta(Some(b"bad"))), None);
}

#[test]
fn jpeg_bejaro_eoi_hossz_elotag_es_split_app1_mert_kimenete_egyezik() {
    let vart_pont = Some(GeoPoint {
        latitude: 37.780277777777776,
        longitude: -122.41916666666667,
    });
    for (nev, vart) in [
        ("eoi_before_exif", vart_pont),
        ("eoi_between_split_exif", vart_pont),
        ("segment_length_zero_before_exif", vart_pont),
        ("segment_length_one_before_exif", vart_pont),
        ("split_exif_app1", vart_pont),
        ("non_ff_between_segments", vart_pont),
        ("ff00_before_exif", vart_pont),
        ("ffd8_00_prefix", None),
        ("ffd8_00_len2_prefix", None),
        ("ffd8_d0_prefix", None),
        ("ffd8_non_ff_prefix", None),
        ("tem_01_before_exif", None),
        ("tem_01_after_exif", None),
    ] {
        let minta = gps_fixtures::EXIF_CASES
            .iter()
            .find(|minta| minta.name == nev);
        assert!(minta.is_some(), "hiányzó GPS-minta: {nev}");
        if let Some(minta) = minta {
            let tenyleges = gps::gps_from_exif(&dekodol_hex(minta.jpeg_hex));
            assert_eq!(tenyleges, vart, "{nev}");
        }
    }
}

fn png_minta(exif: Option<&[u8]>) -> Vec<u8> {
    let mut png = b"\x89PNG\r\n\x1a\n".to_vec();
    let mut ihdr = Vec::new();
    ihdr.extend_from_slice(&3_u32.to_be_bytes());
    ihdr.extend_from_slice(&2_u32.to_be_bytes());
    ihdr.extend_from_slice(&[8, 2, 0, 0, 0]);
    png.extend_from_slice(&png_chunk(b"IHDR", &ihdr));
    if let Some(exif) = exif {
        png.extend_from_slice(&png_chunk(b"eXIf", exif));
    }
    png.extend_from_slice(&png_chunk(b"IDAT", b"\x78\x9c\0\0\0\0\0\0"));
    png.extend_from_slice(&png_chunk(b"IEND", &[]));
    png
}

fn png_chunk(nev: &[u8; 4], adat: &[u8]) -> Vec<u8> {
    let mut chunk = Vec::new();
    let hossz = u32::try_from(adat.len()).unwrap_or_default();
    chunk.extend_from_slice(&hossz.to_be_bytes());
    chunk.extend_from_slice(nev);
    chunk.extend_from_slice(adat);
    let crc = png_crc32(&chunk[4..]);
    chunk.extend_from_slice(&crc.to_be_bytes());
    chunk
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
fn jpeg_hossz_nelkuli_es_hatar_jelolok_gps_olvasasa() {
    let nevek = [
        ("marker_c8_before_gps", true),
        ("marker_f0_before_gps", true),
        ("marker_fd_before_gps", true),
        ("marker_f0_stuffed_ff00_before_gps", true),
        ("marker_fe_hides_gps", false),
        ("marker_e5_hides_gps", false),
        ("marker_ef_hides_gps", false),
        ("marker_c9_hides_gps", false),
        ("marker_ef_skips_ff02_before_gps", true),
        ("marker_c9_valid_before_gps", true),
        ("marker_f0_unknown_02_before_gps", false),
    ];
    for (nev, van_gps) in nevek {
        let minta = gps_fixtures::EXIF_CASES
            .iter()
            .find(|eset| eset.name == nev);
        assert!(minta.is_some(), "hiányzó PicasaPy-minta: {nev}");
        if let Some(minta) = minta {
            let vart = minta.expected.map(|(latitude, longitude)| GeoPoint {
                latitude,
                longitude,
            });
            assert_eq!(vart.is_some(), van_gps, "PicasaPy elvárás: {nev}");
            assert_eq!(
                gps::gps_from_exif(&dekodol_hex(minta.jpeg_hex)),
                vart,
                "Rust GPS: {nev}"
            );
        }
    }
}
