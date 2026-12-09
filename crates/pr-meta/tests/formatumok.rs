//! A PicasaPy futtatott kimenetével egyező GIF, BMP, JPEG, PNG, TIFF és WEBP metaadat- és GPS-tesztek.

#[rustfmt::skip]
#[path = "data/formatumok_fixtures.rs"]
mod formatumok_fixtures;

use formatumok_fixtures::{Meres, MERES};
use pr_meta::gps::{self, GeoPoint};
use pr_meta::{olvas, Metaadat};

#[test]
fn teljes_meresi_tabla_egyezik_a_picasapy_kimenetevel() {
    let mut elteresek = Vec::new();
    for minta in MERES {
        let bajtok = dekodol_hex(minta.hex);
        let vart = vart_metaadat(minta);
        let tenyleges = olvas(&bajtok);
        if tenyleges != vart {
            elteresek.push(format!(
                "{}: olvas={tenyleges:?}, PicasaPy={vart:?}",
                minta.nev
            ));
        }
        let vart_gps = minta.gps.map(|(latitude, longitude)| GeoPoint {
            latitude,
            longitude,
        });
        let tenyleges_gps = gps::gps_from_exif(&bajtok);
        if tenyleges_gps != vart_gps {
            elteresek.push(format!(
                "{}: gps={tenyleges_gps:?}, PicasaPy={vart_gps:?}",
                minta.nev
            ));
        }
    }
    assert!(elteresek.is_empty(), "{}", elteresek.join("\n"));
}

#[test]
fn tiff_tajolasok_egy_tol_nyolcig_es_oldalcsere_picasapy_szerint() {
    for prefix in ["tiff_le_orient", "tiff_be_orient"] {
        for tajolas in 1..=8u8 {
            let nev = format!("{prefix}_{tajolas}");
            let minta = keres_mintat(&nev);
            assert!(minta.is_some(), "hiányzó minta: {nev}");
            if let Some(minta) = minta {
                let eredmeny = olvas(&dekodol_hex(minta.hex));
                assert_eq!(eredmeny, vart_metaadat(minta), "{nev}");
                assert_eq!(eredmeny.tajolas, tajolas, "{nev}");
                if tajolas >= 5 {
                    assert_eq!(
                        (eredmeny.szelesseg, eredmeny.magassag),
                        (Some(3), Some(5)),
                        "{nev}"
                    );
                } else {
                    assert_eq!(
                        (eredmeny.szelesseg, eredmeny.magassag),
                        (Some(5), Some(3)),
                        "{nev}"
                    );
                }
            }
        }
    }
}

#[test]
fn webp_tajolasok_egy_tol_nyolcig_nyers_merettel_picasapy_szerint() {
    for tajolas in 1..=8u8 {
        let nev = format!("webp_vp8x_orient_{tajolas}");
        let minta = keres_mintat(&nev);
        assert!(minta.is_some(), "hiányzó minta: {nev}");
        if let Some(minta) = minta {
            let eredmeny = olvas(&dekodol_hex(minta.hex));
            assert_eq!(eredmeny, vart_metaadat(minta), "{nev}");
            assert_eq!(eredmeny.tajolas, tajolas, "{nev}");
            assert_eq!(
                (eredmeny.szelesseg, eredmeny.magassag),
                (Some(5), Some(3)),
                "{nev}"
            );
        }
    }
}

#[test]
fn tiff_es_webp_gps_minden_felteken_egyezik() {
    for nev in [
        "tiff_gps_ne_le",
        "tiff_gps_sw_be",
        "tiff_gps_nw_le",
        "tiff_gps_se_be",
        "webp_gps_ne",
        "webp_gps_sw",
        "webp_gps_nw",
        "webp_gps_se",
    ] {
        let minta = keres_mintat(nev);
        assert!(minta.is_some(), "hiányzó minta: {nev}");
        if let Some(minta) = minta {
            let bajtok = dekodol_hex(minta.hex);
            let vart_gps = minta.gps.map(|(latitude, longitude)| GeoPoint {
                latitude,
                longitude,
            });
            assert!(vart_gps.is_some(), "{nev}");
            assert_eq!(gps::gps_from_exif(&bajtok), vart_gps, "{nev}");
        }
    }
}

#[test]
fn animalt_es_tobboldalas_kepek_elso_kepkocka_metaadatot_adnak() {
    for (nev, szelesseg, magassag, tajolas, keszitve) in [
        ("gif_animated", 7, 4, 1, None),
        ("gif_anim_frame1_larger", 5, 3, 1, None),
        ("webp_animated_plain", 7, 4, 1, None),
        ("webp_animated_exif", 7, 4, 6, Some("2024-05-06T07:08:09")),
        (
            "tiff_multipage_pillow",
            3,
            5,
            6,
            Some("2024-05-06T07:08:09"),
        ),
        ("tiff_multipage_ifd0_wins", 5, 3, 1, None),
    ] {
        let minta = keres_mintat(nev);
        assert!(minta.is_some(), "hiányzó minta: {nev}");
        if let Some(minta) = minta {
            let vart = Metaadat {
                keszitve: keszitve.map(str::to_owned),
                tajolas,
                szelesseg: Some(szelesseg),
                magassag: Some(magassag),
            };
            assert_eq!(olvas(&dekodol_hex(minta.hex)), vart, "{nev}");
            assert_eq!(vart_metaadat(minta), vart, "{nev}");
        }
    }
}

/// Forrás: `crates/pr-meta/tests/generate_formatumok_fixtures.py` (`picasapy.metadata.reader.read_file_metadata`).
#[test]
fn tiff_es_webp_float_rational_tajolas_es_tomorites_picasapy_szerint() {
    ellenoriz_mintakat(&[
        "tiff_orient_float_6",
        "tiff_orient_float_5_be",
        "tiff_orient_float_7",
        "tiff_orient_float_8",
        "tiff_orient_float_6_5",
        "tiff_orient_double_6",
        "tiff_orient_rational_6_1",
        "tiff_orient_rational_12_2",
        "tiff_orient_rational_13_2",
        "tiff_orient_rational_6_0",
        "tiff_orient_srational_neg12_neg2",
        "tiff_bigtiff_orient_float_6",
        "tiff_comp_float_1",
        "tiff_comp_float_5_lzw",
        "tiff_comp_float_1_5",
        "tiff_comp_float_nan",
        "tiff_comp_double_1",
        "tiff_comp_rational_1_1",
        "tiff_comp_rational_zero_den",
        "tiff_comp_srational_1_1",
        "webp_orient_float_6",
        "webp_orient_rational_6_1",
    ]);
}

/// Forrás: `crates/pr-meta/tests/generate_formatumok_fixtures.py` (`picasapy.metadata.reader.read_file_metadata`).
#[test]
fn tiff_es_webp_nem_szoveges_0x9003_megallitja_a_306_visszaesest() {
    ellenoriz_mintakat(&[
        "tiff_date_0x9003_int_nonzero_blocks",
        "tiff_date_0x9003_int_zero_falls_back",
        "tiff_date_0x9003_float_nonzero_blocks",
        "tiff_date_0x9003_float_neg_zero_falls_back",
        "tiff_date_0x9003_rational_nonzero_blocks",
        "tiff_date_0x9003_rational_zero_num_falls_back",
        "tiff_date_0x9003_rational_zero_den_blocks",
        "tiff_date_0x9003_double_nonzero_blocks",
        "tiff_date_0x9003_double_zero_falls_back",
        "tiff_date_0x9003_byte_nul_blocks",
        "tiff_date_0x9003_undef_nonempty_blocks",
        "tiff_date_0x9003_mm_int_nonzero_blocks",
        "tiff_bigtiff_date_0x9003_long8_nonzero_blocks",
        "tiff_bigtiff_date_0x9003_long8_zero_falls_back",
        "webp_date_0x9003_int_nonzero_blocks",
        "webp_date_0x9003_int_zero_falls_back",
        "webp_date_0x9003_float_nonzero_blocks",
        "webp_date_0x9003_float_neg_zero_falls_back",
        "webp_date_0x9003_rational_zero_den_blocks",
        "webp_date_0x9003_rational_zero_num_falls_back",
        "webp_date_0x9003_byte_nul_blocks",
        "webp_date_0x9003_undef_nonempty_blocks",
    ]);
}

/// Forrás: `crates/pr-meta/tests/generate_formatumok_fixtures.py` (`picasapy.metadata.reader.read_file_metadata`).
#[test]
fn tiff_planar2_extra_mintak_picasapy_szerint() {
    ellenoriz_mintakat(&[
        "tiff_planar2_rgba_extra_2",
        "tiff_planar2_rgb_extra_0",
        "tiff_planar2_rgb_extra_0_0",
        "tiff_planar2_rgb16_extra_0",
        "tiff_planar2_rgba_extra_1",
        "tiff_planar2_rgb_extra_2_0",
        "tiff_planar2_gray_extra_0_rejected",
    ]);

    for (nev, vart_meret) in [
        ("tiff_planar2_rgb_extra_0", (None, None)),
        ("tiff_planar2_rgb_extra_0_0", (None, None)),
        ("tiff_planar2_rgb16_extra_0", (Some(5), Some(3))),
        ("tiff_planar2_rgba_extra_1", (Some(5), Some(3))),
        (
            "tiff_planar2_rgb_extra_0_float_config_at_limit",
            (Some(5), Some(3)),
        ),
        (
            "tiff_planar2_rgb_extra_0_rational_config_at_limit",
            (Some(5), Some(3)),
        ),
        (
            "tiff_planar2_rgb_extra_0_offsets_at_limit",
            (Some(5), Some(3)),
        ),
        ("tiff_planar2_rgb_extra_0_offsets_over_limit", (None, None)),
        (
            "tiff_planar2_rgb_extra_0_rows2_at_limit",
            (Some(5), Some(3)),
        ),
        ("tiff_planar2_rgb_extra_0_rows2_over_limit", (None, None)),
        (
            "tiff_planar2_rgb_extra_0_rows4_at_limit",
            (Some(5), Some(3)),
        ),
        ("tiff_planar2_rgb_extra_0_rows4_over_limit", (None, None)),
        (
            "tiff_planar2_rgb_extra_0_tiles_at_limit",
            (Some(5), Some(3)),
        ),
        ("tiff_planar2_rgb_extra_0_tiles_over_limit", (None, None)),
        (
            "tiff_planar2_rgb_extra_0_multi_tiles_at_limit",
            (Some(5), Some(3)),
        ),
        (
            "tiff_planar2_rgb_extra_0_multi_tiles_over_limit",
            (None, None),
        ),
        ("tiff_planar2_palette_extra_0_over_limit", (None, None)),
        ("tiff_planar2_cmyk_extra_0_over_limit", (None, None)),
        ("tiff_planar2_rgb_extra_0_be_over_limit", (None, None)),
        ("tiff_planar2_rgb16_extra_0_at_limit", (Some(5), Some(3))),
        ("tiff_planar2_rgb16_extra_0_over_limit", (None, None)),
        ("jpeg_exif_long8_orientation", (Some(5), Some(3))),
        ("png_exif_long8_orientation", (Some(5), Some(3))),
        ("tiff_planar2_gray_photo1_bps4_offsets2", (Some(5), Some(3))),
        ("tiff_planar2_gray_photo1_bps4_offsets3", (Some(5), Some(3))),
        ("tiff_planar2_gray_photo1_bps4_offsets4", (None, None)),
        ("tiff_planar2_gray_photo1_bps8_offsets1", (Some(5), Some(3))),
        ("tiff_planar2_gray_photo1_bps8_offsets2", (None, None)),
        ("tiff_planar2_gray_photo0_bps8_offsets2", (Some(5), Some(3))),
        ("tiff_planar2_gray_photo0_bps1_offsets2", (Some(5), Some(3))),
        ("tiff_planar2_gray_photo1_bps1_offsets2", (None, None)),
    ] {
        let minta = keres_mintat(nev);
        assert!(minta.is_some(), "hiányzó minta: {nev}");
        if let Some(minta) = minta {
            let eredmeny = olvas(&dekodol_hex(minta.hex));
            assert_eq!((eredmeny.szelesseg, eredmeny.magassag), vart_meret, "{nev}");
        }
    }
}

#[test]
fn tiff_planar2_hatarok_picasapy_szerint() {
    let esetek = [
        ("tiff_classic_long8_dims", (Some(5), Some(3))),
        ("tiff_planar2_rgb_extra_0_float_config", (None, None)),
        ("tiff_planar2_rgb_extra_0_rational_config", (None, None)),
        ("tiff_planar2_gray_extra_0_lzw", (Some(5), Some(3))),
        ("tiff_planar2_gray_extra_0_one_offset", (Some(5), Some(3))),
        ("tiff_planar2_rgb_extra_0_single_bps", (None, None)),
        (
            "tiff_planar2_rgb_extra_0_offsets_at_limit",
            (Some(5), Some(3)),
        ),
        ("tiff_planar2_rgb_extra_0_offsets_over_limit", (None, None)),
        (
            "tiff_planar2_rgb_extra_0_rows2_at_limit",
            (Some(5), Some(3)),
        ),
        ("tiff_planar2_rgb_extra_0_rows2_over_limit", (None, None)),
        (
            "tiff_planar2_rgb_extra_0_tiles_at_limit",
            (Some(5), Some(3)),
        ),
        ("tiff_planar2_rgb_extra_0_tiles_over_limit", (None, None)),
        ("tiff_planar2_palette_extra_0", (Some(5), Some(3))),
        ("tiff_planar2_cmyk_extra_0", (Some(5), Some(3))),
        ("tiff_planar2_rgb_extra_0_be_at_limit", (Some(5), Some(3))),
        ("tiff_planar2_gray_extra_0_rejected", (None, None)),
    ];
    let mut elteresek = Vec::new();
    for (nev, vart_meret) in esetek {
        let minta = keres_mintat(nev);
        assert!(minta.is_some(), "hiányzó minta: {nev}");
        if let Some(minta) = minta {
            let eredmeny = olvas(&dekodol_hex(minta.hex));
            if eredmeny != vart_metaadat(minta)
                || (eredmeny.szelesseg, eredmeny.magassag) != vart_meret
            {
                elteresek.push(format!(
                    "{nev}: Rust={eredmeny:?}, PicasaPy={:?}",
                    vart_metaadat(minta)
                ));
            }
        }
    }
    assert!(elteresek.is_empty(), "{}", elteresek.join("\n"));
}

#[test]
fn tiff_planar2_fillorder_es_nyersmodu_hatarmintak_picasapy_szerint() {
    for (fotometria, bps, fillorder, rawmode_hossz) in [
        (0, 1, 1, 3),
        (0, 1, 2, 4),
        (0, 2, 1, 4),
        (0, 2, 2, 5),
        (0, 4, 1, 4),
        (0, 4, 2, 5),
        (0, 8, 1, 3),
        (0, 8, 2, 4),
        (1, 1, 1, 1),
        (1, 1, 2, 3),
        (1, 2, 1, 3),
        (1, 2, 2, 4),
        (1, 4, 1, 3),
        (1, 4, 2, 4),
        (1, 8, 1, 1),
        (1, 8, 2, 3),
        (3, 1, 1, 3),
        (3, 1, 2, 4),
        (3, 2, 1, 3),
        (3, 2, 2, 4),
        (3, 4, 1, 3),
        (3, 4, 2, 4),
        (3, 8, 1, 1),
        (3, 8, 2, 3),
    ] {
        for offsets in [rawmode_hossz, rawmode_hossz + 1] {
            let nev =
                format!("tiff_planar2_photo{fotometria}_bps{bps}_fill{fillorder}_offsets{offsets}");
            let vart_meret = if offsets == rawmode_hossz {
                (Some(5), Some(3))
            } else {
                (None, None)
            };
            ellenoriz_planar2_minta(&nev, vart_meret);
        }
    }

    for (nev_alap, rawmode_hossz) in [
        ("photo1_bps12_fill1_ii", 4),
        ("photo1_bps16_fill1_ii", 4),
        ("photo1_bps16_fill1_mm", 5),
        ("photo1_bps16_fill2_ii", 5),
    ] {
        let offsets = if nev_alap.ends_with("fill2_ii") {
            [rawmode_hossz - 1, rawmode_hossz, rawmode_hossz + 1]
        } else {
            [rawmode_hossz, rawmode_hossz + 1, 0]
        };
        for eltolasszam in offsets {
            if eltolasszam == 0 {
                continue;
            }
            let nev = format!("tiff_planar2_{nev_alap}_offsets{eltolasszam}");
            let vart_meret = if eltolasszam <= rawmode_hossz {
                (Some(5), Some(3))
            } else {
                (None, None)
            };
            ellenoriz_planar2_minta(&nev, vart_meret);
        }
    }

    for (sample_format, photo, bit_depth, suffix, rawmode_hossz) in [
        (2, 1, 8, "ii", 1),
        (2, 1, 8, "mm", 1),
        (2, 1, 16, "ii", 5),
        (2, 1, 16, "mm", 6),
        (2, 1, 32, "ii", 5),
        (2, 1, 32, "mm", 6),
        (3, 0, 32, "ii", 5),
        (3, 0, 32, "mm", 6),
        (3, 1, 32, "ii", 5),
        (3, 1, 32, "mm", 6),
    ] {
        for offsets in [rawmode_hossz, rawmode_hossz + 1] {
            let nev = format!(
                "tiff_planar2_photo{photo}_sf{sample_format}_bps{bit_depth}_{suffix}_offsets{offsets}"
            );
            let vart_meret = if offsets == rawmode_hossz {
                (Some(5), Some(3))
            } else {
                (None, None)
            };
            ellenoriz_planar2_minta(&nev, vart_meret);
        }
    }

    for (nev, vart_meret) in [
        ("tiff_planar2_rgb_bps8_fill2_offsets5", (Some(5), Some(3))),
        ("tiff_planar2_rgb_bps8_fill2_offsets6", (None, None)),
        (
            "tiff_planar2_photo1_bps8_fill2_offsets2",
            (Some(5), Some(3)),
        ),
        (
            "tiff_planar2_photo1_bps16_fill2_ii_offsets4",
            (Some(5), Some(3)),
        ),
        (
            "tiff_planar2_photo1_bps16_fill2_ii_offsets5",
            (Some(5), Some(3)),
        ),
        ("tiff_planar2_photo1_bps16_fill2_ii_offsets6", (None, None)),
        ("tiff_planar2_photo1_bps16_fill2_mm_offsets1", (None, None)),
        ("tiff_planar2_photo1_bps16_fill2_mm_offsets5", (None, None)),
        (
            "tiff_planar2_photo1_bps32_fill1_ii_offsets5",
            (Some(5), Some(3)),
        ),
        ("tiff_planar2_photo1_bps32_fill1_ii_offsets6", (None, None)),
        ("tiff_planar2_photo1_bps32_fill1_mm_offsets5", (None, None)),
        ("tiff_planar2_photo1_bps32_fill1_mm_offsets6", (None, None)),
        ("tiff_planar2_photo1_bps32_fill2_ii_offsets5", (None, None)),
        ("tiff_planar2_photo1_bps32_fill2_ii_offsets6", (None, None)),
        (
            "tiff_planar2_photo1_bps12_fill1_ii_offsets4",
            (Some(5), Some(3)),
        ),
        ("tiff_planar2_photo1_bps12_fill1_ii_offsets5", (None, None)),
        ("tiff_planar2_photo1_bps12_fill1_mm_offsets1", (None, None)),
        ("tiff_planar2_photo1_bps12_fill1_mm_offsets4", (None, None)),
        ("tiff_planar2_rgb16_ii_offsets7", (Some(5), Some(3))),
        ("tiff_planar2_rgb16_ii_offsets8", (None, None)),
        ("tiff_planar2_rgb16_mm_offsets7", (Some(5), Some(3))),
        ("tiff_planar2_rgb16_mm_offsets8", (None, None)),
        ("tiff_planar2_cmyk16_ii_fill1_offsets8", (Some(5), Some(3))),
        ("tiff_planar2_cmyk16_ii_fill1_offsets9", (None, None)),
        ("tiff_planar2_cmyk16_mm_fill1_offsets8", (Some(5), Some(3))),
        ("tiff_planar2_cmyk16_mm_fill1_offsets9", (None, None)),
        (
            "tiff_planar2_signed_extra_fill1_offsets1",
            (Some(5), Some(3)),
        ),
        ("tiff_planar2_signed_extra_fill1_offsets2", (None, None)),
        (
            "tiff_planar2_planar_config_1_2_offsets5",
            (Some(5), Some(3)),
        ),
        ("tiff_planar2_planar_config_2_1_offsets4", (None, None)),
        (
            "tiff_planar2_photo1_bps8_single_bps_extra0_offsets1",
            (None, None),
        ),
        (
            "tiff_planar2_photo1_bps8_single_bps_extra0_offsets2",
            (None, None),
        ),
        (
            "tiff_planar2_photo1_bps8_single_bps_fill2_offsets1",
            (None, None),
        ),
        (
            "tiff_planar2_photo1_bps8_single_bps_fill2_offsets2",
            (None, None),
        ),
        (
            "tiff_planar2_photo1_missing_bps_fill1_offsets1",
            (None, None),
        ),
        (
            "tiff_planar2_missing_bps_photo1_fill2_offsets1",
            (None, None),
        ),
        (
            "tiff_planar2_photo1_bps8_zero_remaining_samples",
            (None, None),
        ),
        ("tiff_planar2_rgb_extra4_zeros_clipped", (Some(5), Some(3))),
        ("tiff_planar2_photo0_sf2_bps8_fill1_offsets1", (None, None)),
        ("tiff_planar2_photo0_sf2_bps8_fill1_offsets2", (None, None)),
        ("tiff_planar2_photo1_sf2_bps16_fill2_offsets1", (None, None)),
        ("tiff_planar2_photo1_sf3_bps32_fill2_offsets1", (None, None)),
    ] {
        ellenoriz_planar2_minta(nev, vart_meret);
    }

    for suffix in ["ii", "mm"] {
        for offsets in [1, 4, 7, 8, 9] {
            let nev = format!("tiff_planar2_cmyk16_{suffix}_fill2_offsets{offsets}");
            ellenoriz_planar2_minta(&nev, (None, None));
        }
    }
}

fn ellenoriz_planar2_minta(nev: &str, vart_meret: (Option<u32>, Option<u32>)) {
    let minta = keres_mintat(nev);
    assert!(minta.is_some(), "hiányzó minta: {nev}");
    if let Some(minta) = minta {
        let vart = vart_metaadat(minta);
        assert_eq!((vart.szelesseg, vart.magassag), vart_meret, "{nev}");
        assert_eq!(olvas(&dekodol_hex(minta.hex)), vart, "{nev}");
    }
}

fn ellenoriz_mintakat(nevek: &[&str]) {
    for nev in nevek {
        let minta = keres_mintat(nev);
        assert!(minta.is_some(), "hiányzó minta: {nev}");
        if let Some(minta) = minta {
            assert_eq!(
                olvas(&dekodol_hex(minta.hex)),
                vart_metaadat(minta),
                "{nev}"
            );
        }
    }
}

#[test]
fn pillow_elutasitasok_bomba_hatar_es_fejlec_valtozatok_egyeznek() {
    for nev in [
        "tiff_unsupported_compression_34712",
        "tiff_unsupported_gray8_sf3",
        "tiff_supported_gray32_sf3",
        "tiff_unsupported_rgb_no_spp",
        "tiff_supported_rgb_spp3_single_bps",
        "tiff_unsupported_palette_no_cmap",
        "tiff_supported_palette_with_cmap",
        "tiff_unsupported_be_12bit",
        "tiff_supported_lzw_no_strip",
        "tiff_unsupported_wmphoto_bc01",
        "tiff_oob_entry_stops_before_orient",
        "tiff_oob_entry_stops_before_strip",
        "tiff_unknown_type_before_orient",
        "tiff_width_count2_measured",
        "tiff_width_byte_type",
        "tiff_tile_missing_length",
        "tiff_tile_missing_offsets",
        "tiff_tile_missing_width",
        "bmp_os2_12_1bpp",
        "bmp_os2_12_4bpp",
        "bmp_os2_12_8bpp",
        "bmp_os2_12_16bpp",
        "bmp_os2_12_32bpp",
        "bmp_os2_12_bad_2bpp",
        "bmp_52_header_24bpp",
        "bmp_52_header_16bpp_bitfields_ok",
        "bmp_52_header_16bpp_bitfields_bad",
        "bmp_52_header_32bpp_bitfields_ok",
        "bmp_56_header_24bpp",
        "bmp_56_header_32bpp_bitfields_rgba",
        "bmp_56_header_32bpp_bitfields_bad",
        "bmp_64_header_8bpp",
        "bmp_64_header_24bpp",
        "bmp_64_header_16bpp_bitfields_555",
        "bmp_64_header_8bpp_bitfields_bad",
        "bmp_40_bitfields_24bpp_ok",
        "bmp_40_bitfields_24bpp_bad",
        "bmp_40_bitfields_32bpp_bad",
        "bmp_40_bitfields_32bpp_trunc",
        "bmp_palette_too_large_70000",
        "bmp_palette_max_65536",
        "bmp_24bpp_clr_used_70000",
        "bmp_neg_height_ff000000_pass",
        "bmp_neg_height_feffffff_fail",
        "bmp_comp_4_jpeg_unsupported",
        "bmp_comp_5_png_unsupported",
        "gif_bomb_exact_89478485",
        "bmp_bomb_exact_89478485",
        "bmp_bomb_exact_89478486",
        "tiff_bomb_exact_89478485",
        "tiff_bomb_exact_89478486",
        "webp_anim_bomb_exact_89478485",
        "webp_anim_bomb_exact_89478486",
    ] {
        let minta = keres_mintat(nev);
        assert!(minta.is_some(), "hiányzó minta: {nev}");
        if let Some(minta) = minta {
            assert_eq!(
                olvas(&dekodol_hex(minta.hex)),
                vart_metaadat(minta),
                "{nev}"
            );
        }
    }
}

#[test]
fn webp_elso_darab_bitstream_zaszlo_animacio_es_ures_exif_egyezik() {
    for nev in [
        "webp_junk_first",
        "webp_vp8_profile_3",
        "webp_vp8_profile_4",
        "webp_vp8_show_frame_0",
        "webp_vp8l_version_1",
        "webp_vp8x_bad_flag_01",
        "webp_vp8x_bad_flag_40",
        "webp_vp8x_bad_flag_80",
        "webp_anim_anmf_oob_x",
        "webp_anim_anmf_oob_y",
        "webp_anim_anmf_in_bounds_offset",
        "webp_anim_chunk_after_anmf",
        "webp_anim_chunk_without_flag",
        "webp_vp8x_empty_exif",
        "webp_vp8x_prefix_only_exif",
        "webp_vp8x_exif_ifd0_zero",
        "webp_corrupt_exif",
    ] {
        let minta = keres_mintat(nev);
        assert!(minta.is_some(), "hiányzó minta: {nev}");
        if let Some(minta) = minta {
            assert_eq!(
                olvas(&dekodol_hex(minta.hex)),
                vart_metaadat(minta),
                "{nev}"
            );
        }
    }
}

#[test]
fn gif_hibas_gce_es_ures_bovitmeny_egyezik() {
    for nev in [
        "gif_unknown_byte_87a",
        "gif_unknown_byte_after_ext",
        "gif_gce_1byte",
        "gif_gce_2byte",
        "gif_gce_3byte_transp",
        "gif_gce_3byte_no_transp",
        "gif_ext_empty_fe_comment",
        "gif_ext_empty_ff_app",
        "gif_ext_empty_01_plain",
        "gif_ext_empty_f9_gce",
        "gif_ext_empty_ff_then_subblock",
    ] {
        let minta = keres_mintat(nev);
        assert!(minta.is_some(), "hiányzó minta: {nev}");
        if let Some(minta) = minta {
            assert_eq!(
                olvas(&dekodol_hex(minta.hex)),
                vart_metaadat(minta),
                "{nev}"
            );
        }
    }
}

#[test]
fn tiff_bigtiff_valtozo_magic_es_nulla_ifd0_egyezik() {
    for nev in [
        "tiff_bigtiff_le_plain",
        "tiff_bigtiff_le_exif_orient_6",
        "tiff_bigtiff_le_gps_ne",
        "tiff_ii_002a_header",
        "tiff_mm_2a00_header",
        "tiff_ifd0_offset_zero",
        "tiff_bigtiff_ifd0_offset_zero",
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
}

#[test]
fn negyedik_kor_formatum_leletei_egyeznek_a_picasapyval() {
    let mut elteresek = Vec::new();
    for nev in [
        "tiff_be_palette_extra_sample",
        "tiff_mm_plus_classic_body",
        "tiff_bigtiff_be_real",
        "webp_vp8x_duplicate_header",
        "webp_vp8x_two_images",
        "webp_without_vp8x_two_images",
        "webp_anmf_two_images",
        "webp_anim_odd_5_data",
    ] {
        let minta = keres_mintat(nev);
        assert!(minta.is_some(), "hiányzó minta: {nev}");
        if let Some(minta) = minta {
            let bajtok = dekodol_hex(minta.hex);
            let tenyleges = olvas(&bajtok);
            let vart = vart_metaadat(minta);
            if tenyleges != vart {
                elteresek.push(format!("{nev}: olvas={tenyleges:?}, PicasaPy={vart:?}"));
            }
            let vart_gps = minta.gps.map(|(latitude, longitude)| GeoPoint {
                latitude,
                longitude,
            });
            let tenyleges_gps = gps::gps_from_exif(&bajtok);
            if tenyleges_gps != vart_gps {
                elteresek.push(format!(
                    "{nev}: gps={tenyleges_gps:?}, PicasaPy={vart_gps:?}"
                ));
            }
        }
    }
    assert!(elteresek.is_empty(), "{}", elteresek.join("\n"));
}

#[test]
fn hibas_hex_bemenet_hangosan_elbukik() {
    assert!(dekodol_hex_ellenorzott("0g").is_err());
    assert!(dekodol_hex_ellenorzott("abc").is_err());
    assert!(dekodol_hex_ellenorzott("01ab").is_ok());
}

#[test]
#[should_panic(expected = "érvénytelen hex tesztbemenet")]
fn dekodol_hex_hibas_bemenettel_panikol() {
    let _ = dekodol_hex("0g");
}

fn keres_mintat(nev: &str) -> Option<&'static Meres> {
    MERES.iter().find(|minta| minta.nev == nev)
}

fn vart_metaadat(minta: &Meres) -> Metaadat {
    Metaadat {
        keszitve: minta.keszitve.map(str::to_owned),
        tajolas: minta.tajolas,
        szelesseg: minta.szelesseg,
        magassag: minta.magassag,
    }
}

fn dekodol_hex_ellenorzott(szoveg: &str) -> Result<Vec<u8>, &'static str> {
    if !szoveg.len().is_multiple_of(2) {
        return Err("páratlan hex hossz");
    }
    let (parok, _) = szoveg.as_bytes().as_chunks::<2>();
    parok
        .iter()
        .map(|par| {
            let szamjegy = |bajt: u8| match bajt {
                b'0'..=b'9' => Some(bajt - b'0'),
                b'a'..=b'f' => Some(bajt - b'a' + 10),
                b'A'..=b'F' => Some(bajt - b'A' + 10),
                _ => None,
            };
            szamjegy(par[0])
                .zip(szamjegy(par[1]))
                .map(|(magas, alacsony)| (magas << 4) | alacsony)
        })
        .collect::<Option<Vec<_>>>()
        .ok_or("hibás hex pár")
}

fn dekodol_hex(szoveg: &str) -> Vec<u8> {
    let eredmeny = dekodol_hex_ellenorzott(szoveg);
    assert!(eredmeny.is_ok(), "érvénytelen hex tesztbemenet");
    eredmeny.unwrap_or_default()
}

#[path = "support/formatumok_tiff_planar2.rs"]
mod tiff_planar2_tovabbi_tesztek;
