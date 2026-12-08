mod fixtures;

use super::{megjelenitett_meret, olvas, tajolas_ervenyes, Metaadat, Tiff};
use fixtures::{dekodol_hex, eredmeny, meres, MERES};

#[test]
fn teljes_meresi_tabla_egyezik_a_picasapy_kimenetevel() {
    let mut elteresek = Vec::new();
    for minta in MERES {
        if minta.hiba.is_some()
            || [
                "tiff_negative_exif_pointer",
                "tiff_bad_earlier_offset",
                "tiff_bad_earlier_offset_date",
                "png_exif_truncated_header",
                "png_truncated_last_idat",
                "png_truncated_iend",
                "png_idat_stored_nlen_bad",
                "png_idat_fixed_block_malformed",
                "png_idat_dynamic_tree_malformed",
            ]
            .contains(&minta.nev)
        {
            continue;
        }
        let tenyleges = olvas(&dekodol_hex(minta.hex));
        if tenyleges != minta.vart() {
            elteresek.push(format!(
                "{}: Rust={tenyleges:?}, PicasaPy={:?}",
                minta.nev,
                minta.vart()
            ));
        }
    }
    assert!(elteresek.is_empty(), "{}", elteresek.join("\n"));
}

#[test]
fn a_szandekos_picasapy_elteresek_mindket_kimenete_rogzitett() {
    let negativ_mutato = meres("tiff_negative_exif_pointer");
    assert!(negativ_mutato.is_some());
    if let Some(minta) = negativ_mutato {
        assert_eq!(minta.vart(), Metaadat::default(), "PicasaPy");
        assert_eq!(
            olvas(&dekodol_hex(minta.hex)),
            Metaadat {
                szelesseg: Some(3),
                magassag: Some(2),
                ..Metaadat::default()
            },
            "Rust"
        );
    }

    let hibas_kiterjesztes = meres("tiff_bad_earlier_offset");
    assert!(hibas_kiterjesztes.is_some());
    if let Some(minta) = hibas_kiterjesztes {
        assert_eq!(minta.vart().tajolas, 1, "PicasaPy");
        assert_eq!(olvas(&dekodol_hex(minta.hex)).tajolas, 6, "Rust");
    }

    let csonka_png_exif = meres("png_exif_truncated_header");
    assert!(csonka_png_exif.is_some());
    if let Some(minta) = csonka_png_exif {
        assert_eq!(minta.hiba, Some("struct.error"), "PicasaPy");
        assert_eq!(
            olvas(&dekodol_hex(minta.hex)),
            Metaadat {
                szelesseg: Some(3),
                magassag: Some(2),
                ..Metaadat::default()
            },
            "Rust"
        );
    }
}

#[test]
fn jpeg_szandekosan_serult_fejlecei_picasapy_kimenetet_adnak() {
    for nev in [
        "jpeg_zero_immediately_after_soi",
        "jpeg_dqt_invalid_precision",
        "jpeg_marker_de",
    ] {
        let minta = meres(nev);
        assert!(minta.is_some(), "hiányzó minta: {nev}");
        if let Some(minta) = minta {
            assert_eq!(minta.vart(), Metaadat::default(), "PicasaPy: {nev}");
            assert_eq!(olvas(&dekodol_hex(minta.hex)), minta.vart(), "Rust: {nev}");
        }
    }
}

#[test]
fn jpeg_png_exif_kiterjesztett_fejlec_es_nulla_ifd0_meresei_egyeznek() {
    for nev in [
        "jpeg_exif_ii_zero_star",
        "jpeg_exif_mm_star_zero",
        "jpeg_exif_mm_zero_plus",
        "jpeg_exif_ifd0_offset_zero",
        "png_exif_ii_zero_star",
        "png_exif_mm_star_zero",
        "png_exif_mm_zero_plus",
        "png_exif_ifd0_offset_zero",
    ] {
        let minta = meres(nev);
        assert!(minta.is_some(), "hiányzó minta: {nev}");
        if let Some(minta) = minta {
            assert_eq!(olvas(&dekodol_hex(minta.hex)), minta.vart(), "{nev}");
        }
    }
}

#[test]
fn png_hibas_elso_exif_utan_a_kesobbi_ervenyeset_olvassa() {
    let minta = meres("png_exif_bad_then_good");
    assert!(minta.is_some());
    if let Some(minta) = minta {
        assert_eq!(
            minta.vart().keszitve.as_deref(),
            Some("2023-04-05T06:07:08")
        );
        assert_eq!(minta.vart().tajolas, 6);
        assert_eq!(olvas(&dekodol_hex(minta.hex)), minta.vart());
    }
}

#[test]
fn hibas_tiff_es_csonka_png_meresi_elteresei_rogzitettek() {
    let korabbi_ifd_hiba = meres("tiff_bad_earlier_offset_date");
    assert!(korabbi_ifd_hiba.is_some());
    if let Some(minta) = korabbi_ifd_hiba {
        assert_eq!(minta.vart().keszitve, None, "PicasaPy");
        assert_eq!(minta.vart().tajolas, 1, "PicasaPy");
        let rust = olvas(&dekodol_hex(minta.hex));
        assert_eq!(
            rust.keszitve.as_deref(),
            Some("2023-04-05T06:07:08"),
            "Rust"
        );
        assert_eq!(rust.tajolas, 6, "Rust");
    }

    for nev in ["png_truncated_last_idat", "png_truncated_iend"] {
        let minta = meres(nev);
        assert!(minta.is_some(), "hiányzó minta: {nev}");
        if let Some(minta) = minta {
            assert_eq!(minta.vart().szelesseg, Some(3), "PicasaPy: {nev}");
            assert_eq!(minta.vart().magassag, Some(2), "PicasaPy: {nev}");
            assert_eq!(
                olvas(&dekodol_hex(minta.hex)),
                Metaadat::default(),
                "Rust: {nev}"
            );
        }
    }
}

#[test]
fn tartalmilag_serult_idat_meresi_elteresei_rogzitettek() {
    for nev in [
        "png_idat_stored_nlen_bad",
        "png_idat_fixed_block_malformed",
        "png_idat_dynamic_tree_malformed",
    ] {
        let minta = meres(nev);
        assert!(minta.is_some(), "hiányzó minta: {nev}");
        if let Some(minta) = minta {
            assert_eq!(minta.vart(), Metaadat::default(), "PicasaPy: {nev}");
            assert_eq!(
                olvas(&dekodol_hex(minta.hex)),
                Metaadat {
                    szelesseg: Some(3),
                    magassag: Some(2),
                    ..Metaadat::default()
                },
                "Rust: {nev}"
            );
        }
    }
}

#[test]
fn datum_a_pillow_strptime_engedekeny_irasmodjait_koveti() {
    for nev in [
        "date_single_digits",
        "date_multiple_spaces",
        "date_tab_separator",
        "date_year_space",
        "date_day_space",
        "date_hour_space",
        "date_sep_vtab",
        "date_sep_formfeed",
        "date_sep_nbsp",
        "date_sep_fs",
        "date_sep_gs",
        "date_sep_rs",
        "date_sep_us",
        "date_sep_nel",
        "date_edges_vtab",
        "date_nbsp_edges",
        "date_nel_edges",
        "date_control_edges",
    ] {
        assert!(eredmeny(nev).keszitve.is_some(), "{nev}");
    }
}

#[test]
fn datum_nap_elotti_vezeto_szokoz_es_a_tobbi_mezo_picasapy_szerinti() {
    for nev in ["date_day_space_two_digits", "date_day_space_zero_padded"] {
        assert_eq!(eredmeny(nev).keszitve, None, "{nev}");
    }
    for nev in [
        "date_month_space_two_digits",
        "date_minute_space_two_digits",
        "date_second_space_two_digits",
    ] {
        assert_eq!(eredmeny(nev).keszitve, None, "{nev}");
    }
    assert_eq!(
        eredmeny("date_hour_many_separator_spaces")
            .keszitve
            .as_deref(),
        Some("2023-04-05T06:07:08")
    );
}

#[test]
fn datum_hatarai_elvalasztoi_es_szokoevei_egyeznek_a_picasapyval() {
    for nev in [
        "date_three_digit_year",
        "date_five_digit_year",
        "date_month_zero",
        "date_month_thirteen",
        "date_month_space",
        "date_three_digit_month",
        "date_day_zero",
        "date_hour_24",
        "date_minute_60",
        "date_second_60",
        "date_minute_space",
        "date_second_space",
        "date_missing_date_time_separator",
        "date_april_31",
        "date_june_31",
        "date_september_31",
        "date_november_31",
        "date_leap_2023",
        "date_leap_1900",
        "date_zero_year_only",
        "date_non_digit",
        "date_delimiter_year_month",
        "date_delimiter_month_day",
        "date_delimiter_date_time",
        "date_delimiter_hour_minute",
        "date_delimiter_minute_second",
    ] {
        assert_eq!(eredmeny(nev).keszitve, None, "{nev}");
    }
    for (nev, vart) in [
        ("date_leap_2024", "2024-02-29T00:00:00"),
        ("date_leap_2000", "2000-02-29T00:00:00"),
        ("date_june_30", "2023-06-30T06:07:08"),
        ("date_september_30", "2023-09-30T06:07:08"),
        ("date_november_30", "2023-11-30T06:07:08"),
        ("date_day31_month_01", "2023-01-31T06:07:08"),
        ("date_day31_month_03", "2023-03-31T06:07:08"),
        ("date_day31_month_05", "2023-05-31T06:07:08"),
        ("date_day31_month_07", "2023-07-31T06:07:08"),
        ("date_day31_month_08", "2023-08-31T06:07:08"),
        ("date_day31_month_10", "2023-10-31T06:07:08"),
        ("date_day31_month_12", "2023-12-31T06:07:08"),
    ] {
        assert_eq!(eredmeny(nev).keszitve.as_deref(), Some(vart), "{nev}");
    }
}

#[test]
fn datum_haromjegyu_honap_001_es_januar_32_nem_ervenyes() {
    for nev in [
        "date_three_digit_month",
        "date_three_digit_month_001",
        "date_january_32",
    ] {
        assert_eq!(eredmeny(nev).keszitve, None, "{nev}");
    }
}

#[test]
fn datetimeoriginal_egesz_tipusa_nem_datum() {
    let minta = meres("tiff_date_integer_type");
    assert!(minta.is_some());
    if let Some(minta) = minta {
        let bajtok = dekodol_hex(minta.hex);
        let exif = super::jpeg_exif(&bajtok);
        assert!(exif.is_some());
        if let Some(exif) = exif {
            let tiff = Tiff::uj(&exif);
            assert!(tiff.is_some());
            if let Some(tiff) = tiff {
                let bejegyzes = tiff
                    .ifd_mutato()
                    .and_then(|ifd| tiff.bejegyzes(ifd, 0x9003));
                assert!(bejegyzes.is_some());
                if let Some(bejegyzes) = bejegyzes {
                    assert_eq!(tiff.ascii(&bejegyzes), None);
                }
            }
        }
        assert_eq!(olvas(&bajtok).keszitve, None);
    }
}

#[test]
fn png_ihdr_hosszvaltozatai_a_picasapy_kimenetet_kovetik() {
    assert_eq!(eredmeny("png_ihdr_short"), Metaadat::default());
    assert_eq!(
        eredmeny("png_ihdr_long"),
        Metaadat {
            szelesseg: Some(3),
            magassag: Some(2),
            ..Metaadat::default()
        }
    );
}

#[test]
fn jpeg_sof_pontossag_nyolc_bit_alatt_ervenytelen() {
    for nev in ["jpeg_sof_precision_7", "jpeg_sof_precision_12"] {
        assert_eq!(eredmeny(nev), Metaadat::default(), "{nev}");
    }
}

#[test]
fn datum_elsosegi_sorrendje_es_null_levagasa_picasapy_szerinti() {
    assert_eq!(
        eredmeny("date_precedence").keszitve.as_deref(),
        Some("2022-03-04T05:06:07")
    );
    assert_eq!(
        eredmeny("date_empty_original_fallback").keszitve.as_deref(),
        Some("2019-08-07T06:05:04")
    );
    assert_eq!(eredmeny("date_bad_original_datetime_valid").keszitve, None);
    assert_eq!(
        eredmeny("date_one_trailing_nul").keszitve.as_deref(),
        Some("2023-01-02T03:04:05")
    );
    assert_eq!(eredmeny("date_two_trailing_nuls").keszitve, None);
    assert_eq!(eredmeny("date_four_trailing_nuls").keszitve, None);
}

#[test]
fn nem_szoveges_nem_ures_0x9003_megallitja_a_306_datumkeresest() {
    for nev in [
        "date_original_int_nonzero_blocks_datetime",
        "date_original_float_nonzero_blocks_datetime",
        "date_original_rational_nonzero_blocks_datetime",
        "date_original_rational_zero_denom_blocks_datetime",
        "date_original_byte_nul_blocks_datetime",
        "date_original_undef_nonempty_blocks_datetime",
        "date_original_short_array_zeros_blocks_datetime",
        "date_original_mm_int_nonzero_blocks_datetime",
        "png_date_original_int_nonzero_blocks_datetime",
    ] {
        assert_eq!(eredmeny(nev).keszitve, None, "{nev}");
    }
    for nev in [
        "date_original_int_zero_falls_back",
        "date_original_float_zero_falls_back",
        "date_original_rational_zero_falls_back",
        "date_original_zero_count_falls_back",
        "date_original_ascii_oob_falls_back",
        "date_original_unknown_type_falls_back",
    ] {
        assert_eq!(
            eredmeny(nev).keszitve.as_deref(),
            Some("2023-04-05T06:07:08"),
            "{nev}"
        );
    }
}

#[test]
fn tajolas_minden_tiff_egesz_tipust_es_elemelsoseget_mer() {
    for nev in [
        "orientation_6",
        "orientation_short_count_two",
        "orientation_long",
        "orientation_sbyte",
        "orientation_sshort",
        "orientation_slong",
        "orientation_ifd",
    ] {
        assert_eq!(eredmeny(nev).tajolas, 6, "{nev}");
    }
    for nev in [
        "orientation_byte",
        "orientation_ubyte_array",
        "orientation_ascii",
        "orientation_zero_count",
    ] {
        assert_eq!(eredmeny(nev).tajolas, 1, "{nev}");
    }
    assert_eq!(eredmeny("orientation_duplicate_last").tajolas, 6);
    for nev in ["orientation_zero", "orientation_nine"] {
        assert_eq!(eredmeny(nev).tajolas, 1, "{nev}");
    }
}

#[test]
fn tajolas_hatarai_a_picasapy_szerint_alakulnak() {
    for (nev, vart) in [
        ("orientation_zero", 1),
        ("orientation_1", 1),
        ("orientation_8", 8),
        ("orientation_nine", 1),
    ] {
        assert_eq!(eredmeny(nev).tajolas, vart, "{nev}");
    }
    for (ertek, vart) in [(0, None), (1, Some(1)), (8, Some(8)), (9, None)] {
        assert_eq!(tajolas_ervenyes(ertek), vart, "{ertek}");
    }
}

#[test]
fn tajolas_minden_tiff_tipus_es_darabszam_picasapy_kimenetet_ad() {
    for kind in 1..=13 {
        for count in 0..=2 {
            let nev = format!("orientation_type_{kind}_count_{count}");
            let vart = if count > 0 && [3, 4, 6, 8, 9, 13].contains(&kind) {
                6
            } else {
                1
            };
            assert_eq!(eredmeny(&nev).tajolas, vart, "{nev}");
        }
    }
}

#[test]
fn exif_ifd_mutato_pillow_altal_olvasott_egesz_tipusai_mukodnek() {
    for nev in [
        "pointer_short",
        "pointer_short_count_two",
        "pointer_long",
        "pointer_sbyte",
        "pointer_sshort",
        "pointer_slong",
        "pointer_ifd",
    ] {
        assert_eq!(
            eredmeny(nev).keszitve.as_deref(),
            Some("2024-01-02T03:04:05"),
            "{nev}"
        );
    }
    for nev in ["pointer_byte", "pointer_zero_count"] {
        assert_eq!(eredmeny(nev).keszitve, None, "{nev}");
    }
}

#[test]
fn exif_ifd_mutato_minden_tiff_tipusa_es_darabszama_merve_van() {
    for kind in 1..=13 {
        for count in 0..=2 {
            let nev = format!("pointer_type_{kind}_count_{count}");
            let mut vart = Metaadat::default();
            if count > 0 && [3, 4, 6, 8, 9, 13].contains(&kind) {
                vart.keszitve = Some("2024-01-02T03:04:05".to_owned());
            }
            vart.szelesseg = Some(3);
            vart.magassag = Some(2);
            assert_eq!(eredmeny(&nev), vart, "{nev}");
        }
    }
}

#[test]
fn tiff_bajtsorrendjei_es_meretvaltasai_megegyeznek_a_picasapyval() {
    for nev in [
        "date_original_ii",
        "date_datetime_mm",
        "orientation_2",
        "orientation_3",
    ] {
        let minta = meres(nev);
        assert!(minta.is_some(), "hiányzó bájtsorrendminta: {nev}");
        if let Some(minta) = minta {
            assert_eq!(olvas(&dekodol_hex(minta.hex)), minta.vart(), "{nev}");
        }
    }
    assert_eq!(megjelenitett_meret(3, 2, 4), (3, 2));
    assert_eq!(megjelenitett_meret(3, 2, 5), (2, 3));
}

#[test]
fn tiff_a_hibas_kesobbi_ifd_bejegyzes_utan_megtartja_a_korabbi_talalatot() {
    assert_eq!(eredmeny("tiff_ifd_table_truncated_after_target").tajolas, 6);
}

#[test]
fn jpeg_sof_markerhalmaz_es_szerkezeti_orok_a_picasapyval_megegyeznek() {
    for marker in [
        0xC0, 0xC1, 0xC2, 0xC3, 0xC5, 0xC6, 0xC7, 0xC9, 0xCA, 0xCB, 0xCD, 0xCE, 0xCF,
    ] {
        let nev = format!("jpeg_sof_{marker:02x}");
        assert_eq!(eredmeny(&nev).szelesseg, Some(3), "{nev}");
    }
    for nev in [
        "jpeg_sof_c4",
        "jpeg_sof_c8",
        "jpeg_sof_cc",
        "jpeg_eoi_before_sos",
        "jpeg_tem_before_sof",
        "jpeg_tem_after_sof",
        "jpeg_truncated_before_sof",
        "jpeg_truncated_sof",
    ] {
        assert_eq!(eredmeny(nev).szelesseg, None, "{nev}");
    }
    for nev in [
        "jpeg_dht_before_sof",
        "jpeg_jpg_before_sof",
        "jpeg_dac_before_sof",
        "jpeg_dnl_after_sof",
        "jpeg_rst_before_sof",
        "jpeg_rst_after_sof",
        "jpeg_segment_length_zero",
        "jpeg_segment_length_one",
        "jpeg_ff00_resync",
        "jpeg_ff_fill",
        "jpeg_app14_unknown_transform",
        "jpeg_unusual_sampling_zero",
        "jpeg_unusual_sampling_31",
        "jpeg_non_ff_between_segments",
        "jpeg_resync_after_rst7",
        "jpeg_resync_after_nested_soi",
        "jpeg_residue_after_eoi",
        "jpeg_resync_ff_fill",
        "jpeg_resync_ff00",
        "jpeg_sos_length_2",
        "jpeg_sos_length_7",
        "jpeg_xmp_then_exif",
        "jpeg_exif_then_xmp",
    ] {
        assert_eq!(eredmeny(nev).szelesseg, Some(3), "{nev}");
    }
    assert_eq!(eredmeny("jpeg_sos_length_oob").szelesseg, None);
    for marker in 0xD0..=0xD7 {
        for irany in ["before", "after"] {
            let nev = format!("jpeg_rst_{marker:02x}_{irany}");
            assert_eq!(eredmeny(&nev).szelesseg, Some(3), "{nev}");
        }
    }
    for (nev, vart) in [
        ("jpeg_sof_precision_12", None),
        ("jpeg_sof_components_0", None),
        ("jpeg_sof_components_2", None),
        ("jpeg_sof_components_3", Some(3)),
        ("jpeg_sof_components_4", Some(3)),
        ("jpeg_sof_components_5", None),
        ("jpeg_sof_components_1_short", None),
        ("jpeg_sof_components_3_short", None),
        ("jpeg_sof_components_4_short", None),
        ("jpeg_sof_zero_width", None),
        ("jpeg_sof_zero_height", None),
        ("jpeg_sof_length_short", None),
        ("jpeg_sof_length_long", None),
    ] {
        assert_eq!(eredmeny(nev).szelesseg, vart, "{nev}");
    }
    assert_eq!(eredmeny("jpeg_last_sof_wins").szelesseg, Some(7));
    assert_eq!(eredmeny("jpeg_last_sof_wins").magassag, Some(5));
    assert_eq!(eredmeny("jpeg_duplicate_sof_c0").szelesseg, Some(7));
    for marker in 0x02..=0xBF {
        let nev = format!("jpeg_unknown_marker_{marker:02x}");
        assert_eq!(eredmeny(&nev).szelesseg, None, "{nev}");
    }
    for nev in ["jpeg_exif_app1_split", "jpeg_ff00_before_exif"] {
        assert_eq!(
            eredmeny(nev).keszitve.as_deref(),
            Some("2024-05-06T07:08:09"),
            "{nev}"
        );
    }
    assert_eq!(eredmeny("jpeg_exif_after_sos").keszitve, None);
    assert_eq!(eredmeny("jpeg_truncated_after_sos").szelesseg, Some(3));
}

#[test]
fn jpeg_bejaro_eoi_hossz_elotag_es_tem_jelolok_picasapy_szerintiek() {
    let vart_teljes = Metaadat {
        keszitve: Some("2023-04-05T06:07:08".to_owned()),
        tajolas: 6,
        szelesseg: Some(3),
        magassag: Some(2),
    };
    for nev in [
        "jpeg_eoi_before_exif",
        "jpeg_eoi_between_split_exif",
        "jpeg_segment_length_zero_before_exif",
        "jpeg_segment_length_one_before_exif",
    ] {
        assert_eq!(eredmeny(nev), vart_teljes, "{nev}");
        if let Some(minta) = meres(nev) {
            assert!(super::jpeg_exif(&dekodol_hex(minta.hex)).is_some(), "{nev}");
        }
    }
    for nev in [
        "jpeg_third_byte_non_ff",
        "jpeg_third_byte_d0",
        "jpeg_third_byte_00_with_exif",
        "jpeg_tem_before_exif",
        "jpeg_tem_after_exif",
    ] {
        assert_eq!(eredmeny(nev), Metaadat::default(), "{nev}");
        if let Some(minta) = meres(nev) {
            assert_eq!(super::jpeg_exif(&dekodol_hex(minta.hex)), None, "{nev}");
        }
    }
}

#[test]
fn jpeg_app1_es_png_exif_darabok_a_picasapy_szerint_olvasodnak() {
    for nev in ["jpeg_exif_app1_split", "jpeg_ff00_before_exif"] {
        assert_eq!(
            eredmeny(nev).keszitve.as_deref(),
            Some("2024-05-06T07:08:09"),
            "{nev}"
        );
    }
    assert_eq!(
        eredmeny("png_exif_prefixed").keszitve.as_deref(),
        Some("2024-05-06T07:08:09")
    );
    assert_eq!(eredmeny("png_exif_duplicate").tajolas, 6);
}

#[test]
fn jpeg_c8_es_f0_hossz_nelkuli_jelolo_mogotti_adatot_pasztaz() {
    let vart = Metaadat {
        keszitve: Some("2023-04-05T06:07:08".to_owned()),
        tajolas: 6,
        szelesseg: Some(3),
        magassag: Some(2),
    };
    let vart_exif = dekodol_hex(
        "49492a0008000000020012010300010000000600000069870400010000002600000000000000010003900200140000003800000000000000323032333a30343a30352030363a30373a303800",
    );

    for nev in ["jpeg_c8_hidden_exif_sof", "jpeg_f0_hidden_exif_sof"] {
        let minta = meres(nev);
        assert!(minta.is_some(), "hiányzó PicasaPy-minta: {nev}");
        if let Some(minta) = minta {
            let bajtok = dekodol_hex(minta.hex);
            assert_eq!(minta.vart(), vart, "PicasaPy: {nev}");
            assert_eq!(super::kepmeret(&bajtok), Some((3, 2)), "méret: {nev}");
            assert_eq!(
                super::jpeg_exif(&bajtok),
                Some(vart_exif.clone()),
                "EXIF bájtok: {nev}"
            );
            assert_eq!(olvas(&bajtok), vart, "teljes metaadat: {nev}");
        }
    }

    let fe_minta = meres("jpeg_fe_comment_hides_exif_sof");
    assert!(fe_minta.is_some(), "hiányzó 0xFE ellenminta");
    if let Some(minta) = fe_minta {
        let bajtok = dekodol_hex(minta.hex);
        assert_eq!(minta.vart(), Metaadat::default(), "PicasaPy: 0xFE");
        assert_eq!(super::kepmeret(&bajtok), None, "0xFE méret");
        assert_eq!(super::jpeg_exif(&bajtok), None, "0xFE EXIF");
        assert_eq!(olvas(&bajtok), minta.vart(), "teljes metaadat: 0xFE");
    }
}

#[test]
fn png_koveti_az_ihdr_crc_exif_idat_es_iend_viselkedest() {
    assert_eq!(
        eredmeny("png_exif_plain").keszitve.as_deref(),
        Some("2024-05-06T07:08:09")
    );
    assert_eq!(
        eredmeny("png_exif_prefixed").keszitve.as_deref(),
        Some("2024-05-06T07:08:09")
    );
    for nev in [
        "png_bad_ihdr_crc",
        "png_exif_bad_crc",
        "png_corrupt_idat_payload",
        "png_empty_idat",
        "png_no_idat",
        "png_iend_before_idat",
        "png_truncated",
    ] {
        assert_eq!(eredmeny(nev).szelesseg, None, "{nev}");
    }
    assert_eq!(eredmeny("png_bad_idat_crc").szelesseg, Some(3));
    assert_eq!(eredmeny("png_exif_duplicate").tajolas, 6);
    assert_eq!(eredmeny("png_exif_after_iend").keszitve, None);
    assert_eq!(eredmeny("png_exif_after_idat").tajolas, 6);
    assert_eq!(
        eredmeny("png_exif_after_idat").keszitve.as_deref(),
        Some("2023-04-05T06:07:08")
    );
    assert_eq!(eredmeny("png_exif_after_idat_bad_crc").tajolas, 6);
    for nev in ["png_exif_junk", "png_exif_good_then_junk"] {
        assert_eq!(eredmeny(nev), Metaadat::default(), "{nev}");
    }
    for nev in [
        "png_idat_one_byte",
        "png_idat_zlib_header",
        "png_idat_truncated_deflate",
        "png_idat_invalid_header",
        "png_idat_bad_deflate",
        "png_exif_bad_crc",
        "png_no_idat",
        "png_ihdr_only",
        "png_ihdr_short",
        "png_ihdr_wrong_type",
        "png_zero_width",
        "png_zero_height",
    ] {
        assert_eq!(eredmeny(nev).szelesseg, None, "{nev}");
    }
    assert_eq!(eredmeny("png_split_idat").szelesseg, Some(3));
    assert_eq!(eredmeny("png_no_iend_after_idat").szelesseg, Some(3));
    assert_eq!(eredmeny("png_idat_bad_adler").szelesseg, Some(3));
}

#[test]
fn decompression_bomb_hatar_picasapy_szerint_uresiti_a_metaadatot() {
    for nev in ["jpeg_bomb_warning_boundary", "jpeg_bomb_9000_passes"] {
        let vart = if nev.ends_with("boundary") {
            3277
        } else {
            9000
        };
        assert_eq!(eredmeny(nev).szelesseg, Some(vart), "{nev}");
    }
    for nev in ["jpeg_bomb_first_over_boundary", "jpeg_bomb_9500_rejected"] {
        assert_eq!(eredmeny(nev), Metaadat::default(), "{nev}");
    }
}

#[test]
fn megjelenitett_meret_mind_a_nyolc_tajolasnal_eservenytelennel_is_egyezik() {
    for tajolas in 1..=8 {
        let vart = if tajolas >= 5 { (2, 3) } else { (3, 2) };
        assert_eq!(megjelenitett_meret(3, 2, tajolas), vart, "{tajolas}");
    }
    assert_eq!(megjelenitett_meret(3, 2, 0), (3, 2));
    assert_eq!(megjelenitett_meret(3, 2, 9), (3, 2));
}

#[test]
fn serult_es_olvasatlan_bemenetek_nem_adnak_reszleges_metaadatot() {
    for nev in [
        "corrupt_ifd_self",
        "corrupt_ifd_oob",
        "corrupt_root_oob",
        "corrupt_count",
        "corrupt_exif_header",
        "corrupt_ifd_without_next_offset",
        "tiff_invalid_magic",
        "tiff_ifd_table_truncated",
        "tiff_ifd_table_truncated_after_target",
        "corrupt_empty",
        "corrupt_not_image",
    ] {
        let minta = meres(nev);
        assert!(minta.is_some(), "hiányzó sérült bemenet: {nev}");
        if let Some(minta) = minta {
            assert_eq!(olvas(&dekodol_hex(minta.hex)), minta.vart(), "{nev}");
        }
    }
}
