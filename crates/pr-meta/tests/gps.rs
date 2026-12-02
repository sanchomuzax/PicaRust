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
