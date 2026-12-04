// A generate_xmp_fixtures.py PicasaPy-mérése (#263). Ne szerkeszd kézzel.
// Mérve a PicasaPy saját `.venv`-jében, Pillow 12.3.0-val.
use crate::PillowXmp;

pub(crate) const MINTAK: &[PillowXmp] = &[
    PillowXmp { nev: "jpeg", kep: include_bytes!("xmp_pillow_jpeg.bin"), szemelyek: &["Ada"], objektiv: Some("Measured Lens"), kivetel: None },
    PillowXmp { nev: "png", kep: include_bytes!("xmp_pillow_png.bin"), szemelyek: &["Ada"], objektiv: Some("Measured Lens"), kivetel: None },
    PillowXmp { nev: "png_compressed", kep: include_bytes!("xmp_pillow_png_compressed.bin"), szemelyek: &["Ada"], objektiv: Some("Measured Lens"), kivetel: None },
    PillowXmp { nev: "webp", kep: include_bytes!("xmp_pillow_webp.bin"), szemelyek: &["Ada"], objektiv: Some("Measured Lens"), kivetel: None },
    PillowXmp { nev: "webp_no_flag", kep: include_bytes!("xmp_pillow_webp_no_flag.bin"), szemelyek: &[], objektiv: None, kivetel: None },
    PillowXmp { nev: "webp_two_xmp_chunks", kep: include_bytes!("xmp_pillow_webp_two_xmp_chunks.bin"), szemelyek: &["Ada"], objektiv: Some("Measured Lens"), kivetel: None },
    PillowXmp { nev: "tiff", kep: include_bytes!("xmp_pillow_tiff.bin"), szemelyek: &["Ada"], objektiv: Some("Measured Lens"), kivetel: None },
    PillowXmp { nev: "tiff_ascii", kep: include_bytes!("xmp_pillow_tiff_ascii.bin"), szemelyek: &["Ada"], objektiv: Some("Measured Lens"), kivetel: None },
    PillowXmp { nev: "tiff_big_endian", kep: include_bytes!("xmp_pillow_tiff_big_endian.bin"), szemelyek: &["Ada"], objektiv: Some("Measured Lens"), kivetel: None },
    PillowXmp { nev: "tiff_bigtiff", kep: include_bytes!("xmp_pillow_tiff_bigtiff.bin"), szemelyek: &["Ada"], objektiv: Some("Measured Lens"), kivetel: None },
    PillowXmp { nev: "tiff_unopenable", kep: include_bytes!("xmp_pillow_tiff_unopenable.bin"), szemelyek: &[], objektiv: None, kivetel: None },
    PillowXmp { nev: "tiff_ascii_utf8_no_orientation", kep: include_bytes!("xmp_pillow_tiff_ascii_utf8_no_orientation.bin"), szemelyek: &[], objektiv: None, kivetel: Some("TypeError") },
    PillowXmp { nev: "tiff_ascii_utf8", kep: include_bytes!("xmp_pillow_tiff_ascii_utf8.bin"), szemelyek: &["Ã\u{89}va"], objektiv: Some("Ã\u{81}rnyÃ©k 50mm"), kivetel: None },
    PillowXmp { nev: "tiff_ascii_no_orientation", kep: include_bytes!("xmp_pillow_tiff_ascii_no_orientation.bin"), szemelyek: &[], objektiv: None, kivetel: Some("TypeError") },
    PillowXmp { nev: "tiff_undefined_utf8_no_orientation", kep: include_bytes!("xmp_pillow_tiff_undefined_utf8_no_orientation.bin"), szemelyek: &["Éva"], objektiv: Some("Árnyék 50mm"), kivetel: None },
];
