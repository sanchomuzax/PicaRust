use super::{dekodol_hex, formatumok_fixtures::MERES, gps, keres_mintat, olvas, vart_metaadat};
use pr_meta::gps::GeoPoint;

#[test]
fn tiff_planar2_hianyzo_rawmode_hatarok_picasapy_szerint() {
    for (nev, vart_meret) in [
        ("tiff_planar2_rgba_spp5_extra0_offsets4", (Some(5), Some(3))),
        ("tiff_planar2_rgba_spp5_extra0_offsets5", (None, None)),
        (
            "tiff_planar2_rgba16_spp5_extra0_offsets8",
            (Some(5), Some(3)),
        ),
        ("tiff_planar2_rgba16_spp5_extra0_offsets9", (None, None)),
        (
            "tiff_planar2_photo6_rgbx_extra0_offsets4",
            (Some(5), Some(3)),
        ),
        ("tiff_planar2_photo6_rgbx_extra0_offsets5", (None, None)),
        ("tiff_planar2_photo6_l_extra0_offsets1", (Some(5), Some(3))),
        ("tiff_planar2_photo6_l_extra0_offsets2", (None, None)),
        (
            "tiff_planar2_photo8_lab_extra0_offsets3",
            (Some(5), Some(3)),
        ),
        ("tiff_planar2_photo8_lab_extra0_offsets4", (None, None)),
        (
            "tiff_planar2_photo0_bps16_fill1_ii_offsets4",
            (Some(5), Some(3)),
        ),
        ("tiff_planar2_photo0_bps16_fill1_ii_offsets5", (None, None)),
        ("tiff_planar2_photo0_bps16_fill1_mm_offsets4", (None, None)),
        ("tiff_planar2_photo0_bps16_fill1_mm_offsets5", (None, None)),
        ("tiff_planar2_rgb_extra5_zeros_offsets3", (Some(5), Some(3))),
        ("tiff_planar2_rgb_extra5_zeros_offsets4", (None, None)),
        ("tiff_planar2_rgb_extra4_nonzero_offsets3", (None, None)),
        ("tiff_planar2_rgb_extra4_nonzero_offsets4", (None, None)),
        ("tiff_planar2_rgb_extra4_zeros_clipped_over6", (None, None)),
    ] {
        super::ellenoriz_planar2_minta(nev, vart_meret);
    }
}

#[test]
fn long8_ifd_mutatok_es_csonka_mezok_picasapy_szerint() {
    for nev in [
        "tiff_long8_exif_gps_pointers",
        "jpeg_exif_long8_ifd_pointers",
        "png_exif_long8_ifd_pointers",
        "tiff_be_long8_orientation",
        "jpeg_exif_be_long8_orientation",
        "jpeg_exif_long8_orientation_count2_truncated",
    ] {
        let minta = keres_mintat(nev);
        assert!(minta.is_some(), "hiányzó minta: {nev}");
        if let Some(minta) = minta {
            let bajtok = dekodol_hex(minta.hex);
            assert_eq!(olvas(&bajtok), vart_metaadat(minta), "{nev}");
            let vart_gps = minta.gps.map(|(latitude, longitude)| GeoPoint {
                latitude,
                longitude,
            });
            assert_eq!(gps::gps_from_exif(&bajtok), vart_gps, "{nev}");
        }
    }

    for (nev, tajolas) in [
        ("tiff_be_long8_orientation", 6),
        ("jpeg_exif_be_long8_orientation", 6),
        ("jpeg_exif_long8_orientation_count2_truncated", 1),
    ] {
        let minta = MERES.iter().find(|minta| minta.nev == nev);
        assert!(minta.is_some(), "hiányzó minta: {nev}");
        if let Some(minta) = minta {
            assert_eq!(minta.tajolas, tajolas, "PicasaPy: {nev}");
        }
    }
}
