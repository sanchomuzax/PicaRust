use std::io::Cursor;

use crate::tulajdonsag::{olvas, olvas_folyambol, Feheregyensuly};

fn le_be_bejegyzes(tag: u16, tipus: u16, darab: u32, ertek: [u8; 4]) -> Vec<u8> {
    let mut sor = Vec::with_capacity(12);
    sor.extend_from_slice(&tag.to_le_bytes());
    sor.extend_from_slice(&tipus.to_le_bytes());
    sor.extend_from_slice(&darab.to_le_bytes());
    sor.extend_from_slice(&ertek);
    sor
}

fn minimal_jpeg_dqt_sof(q_lum: u8, q_chr: u8, y_sampling: u8) -> Vec<u8> {
    let mut out = Vec::new();
    out.extend_from_slice(b"\xff\xd8");
    // DQT: két 8 bites tábla (Tq=0 és Tq=1)
    let mut dqt = Vec::new();
    dqt.push(0x00);
    dqt.extend_from_slice(&[q_lum; 64]);
    dqt.push(0x01);
    dqt.extend_from_slice(&[q_chr; 64]);
    out.extend_from_slice(b"\xff\xdb");
    out.extend_from_slice(&((dqt.len() + 2) as u16).to_be_bytes());
    out.extend_from_slice(&dqt);
    // SOF0 320x240, 3 komponens
    let sof = [
        8, 0, 240, 1, 64, 3, 1, y_sampling, 0, 2, 0x11, 1, 3, 0x11, 1,
    ];
    out.extend_from_slice(b"\xff\xc0");
    out.extend_from_slice(&((sof.len() + 2) as u16).to_be_bytes());
    out.extend_from_slice(&sof);
    out.extend_from_slice(b"\xff\xda\x00\x08\x01\x01\x00\x00\x3f\x00\xff\xd9");
    out
}

fn ir_adat(buf: &mut [u8], adat_hely: &mut usize, b: &[u8]) -> u32 {
    let pos = *adat_hely;
    buf[pos..pos + b.len()].copy_from_slice(b);
    *adat_hely += (b.len() + 1) & !1;
    pos as u32
}

fn ir_ifd(buf: &mut [u8], hely: usize, mezok: Vec<(u16, u16, u32, [u8; 4])>, kovetkezo: u32) {
    buf[hely..hely + 2].copy_from_slice(&(mezok.len() as u16).to_le_bytes());
    let mut p = hely + 2;
    for (tag, tipus, darab, ertek) in mezok {
        let sor = le_be_bejegyzes(tag, tipus, darab, ertek);
        buf[p..p + 12].copy_from_slice(&sor);
        p += 12;
    }
    buf[p..p + 4].copy_from_slice(&kovetkezo.to_le_bytes());
}

fn gazdag_exif_tiff() -> Vec<u8> {
    // Szabályos, kis bájtsorrendű TIFF: IFD0 + ExifIFD + GPSIFD + InteropIFD + IFD1 bélyegkép.
    let mut buf = vec![0_u8; 2048];
    buf[..4].copy_from_slice(b"II*\0");
    buf[4..8].copy_from_slice(&8_u32.to_le_bytes());

    let mut adat_hely = 700_usize;

    let ifd0_hely = 8_usize;
    let exif_hely = 180_usize;
    let gps_hely = 460_usize;
    let interop_hely = 560_usize;
    let ifd1_hely = 620_usize;

    let make_off = ir_adat(&mut buf, &mut adat_hely, b"Canon\0");
    let model_off = ir_adat(&mut buf, &mut adat_hely, b"Canon EOS 80D\0");
    let mtime_off = ir_adat(&mut buf, &mut adat_hely, b"2024:07:15 15:00:00\0");
    ir_ifd(
        &mut buf,
        ifd0_hely,
        vec![
            (0x0103, 3, 1, [6, 0, 0, 0]),
            (0x010f, 2, 6, make_off.to_le_bytes()),
            (0x0110, 2, 14, model_off.to_le_bytes()),
            (0x0112, 3, 1, [6, 0, 0, 0]),
            (0x0132, 2, 20, mtime_off.to_le_bytes()),
            (0x8769, 4, 1, (exif_hely as u32).to_le_bytes()),
            (0x8825, 4, 1, (gps_hely as u32).to_le_bytes()),
        ],
        ifd1_hely as u32,
    );

    let dto_off = ir_adat(&mut buf, &mut adat_hely, b"2024:07:15 14:30:45\0");
    let dtd_off = ir_adat(&mut buf, &mut adat_hely, b"2024:07:15 14:31:00\0");
    let uid_off = ir_adat(&mut buf, &mut adat_hely, b"0123456789ABCDEF\0");
    let exp_off = ir_adat(
        &mut buf,
        &mut adat_hely,
        &[1_u32.to_le_bytes(), 250_u32.to_le_bytes()].concat(),
    );
    let fnum_off = ir_adat(
        &mut buf,
        &mut adat_hely,
        &[28_u32.to_le_bytes(), 10_u32.to_le_bytes()].concat(),
    );
    let apex_off = ir_adat(
        &mut buf,
        &mut adat_hely,
        &[297_u32.to_le_bytes(), 100_u32.to_le_bytes()].concat(),
    );
    let dist_off = ir_adat(
        &mut buf,
        &mut adat_hely,
        &[35_u32.to_le_bytes(), 10_u32.to_le_bytes()].concat(),
    );
    let focal_off = ir_adat(
        &mut buf,
        &mut adat_hely,
        &[50_u32.to_le_bytes(), 1_u32.to_le_bytes()].concat(),
    );
    let fpx_off = ir_adat(
        &mut buf,
        &mut adat_hely,
        &[6000000_u32.to_le_bytes(), 1000_u32.to_le_bytes()].concat(),
    );

    ir_ifd(
        &mut buf,
        exif_hely,
        vec![
            (0x829a, 5, 1, exp_off.to_le_bytes()),
            (0x829d, 5, 1, fnum_off.to_le_bytes()),
            (0x8822, 3, 1, [3, 0, 0, 0]),
            (0x8827, 3, 1, (400_u16 as u32).to_le_bytes()),
            (0x9003, 2, 20, dto_off.to_le_bytes()),
            (0x9004, 2, 20, dtd_off.to_le_bytes()),
            (0x9202, 5, 1, apex_off.to_le_bytes()),
            (0x9206, 5, 1, dist_off.to_le_bytes()),
            (0x9207, 3, 1, [5, 0, 0, 0]),
            (0x9209, 3, 1, [16, 0, 0, 0]),
            (0x920a, 5, 1, focal_off.to_le_bytes()),
            (0xa001, 3, 1, [1, 0, 0, 0]),
            (0xa002, 4, 1, 640_u32.to_le_bytes()),
            (0xa003, 4, 1, 480_u32.to_le_bytes()),
            (0xa005, 4, 1, (interop_hely as u32).to_le_bytes()),
            (0xa20e, 5, 1, fpx_off.to_le_bytes()),
            (0xa210, 3, 1, [2, 0, 0, 0]),
            (0xa403, 3, 1, [0, 0, 0, 0]),
            (0xa405, 3, 1, [80, 0, 0, 0]),
            (0xa420, 2, 17, uid_off.to_le_bytes()),
        ],
        0,
    );

    ir_ifd(
        &mut buf,
        interop_hely,
        vec![
            (0x1001, 4, 1, 1000_u32.to_le_bytes()),
            (0x1002, 4, 1, 500_u32.to_le_bytes()),
        ],
        0,
    );

    let lat_off = ir_adat(
        &mut buf,
        &mut adat_hely,
        &[
            47_u32.to_le_bytes(),
            1_u32.to_le_bytes(),
            29_u32.to_le_bytes(),
            1_u32.to_le_bytes(),
            5244_u32.to_le_bytes(),
            100_u32.to_le_bytes(),
        ]
        .concat(),
    );
    let lon_off = ir_adat(
        &mut buf,
        &mut adat_hely,
        &[
            19_u32.to_le_bytes(),
            1_u32.to_le_bytes(),
            2_u32.to_le_bytes(),
            1_u32.to_le_bytes(),
            2472_u32.to_le_bytes(),
            100_u32.to_le_bytes(),
        ]
        .concat(),
    );
    let alt_off = ir_adat(
        &mut buf,
        &mut adat_hely,
        &[1205_u32.to_le_bytes(), 10_u32.to_le_bytes()].concat(),
    );
    ir_ifd(
        &mut buf,
        gps_hely,
        vec![
            (1, 2, 2, *b"N\0\0\0"),
            (2, 5, 3, lat_off.to_le_bytes()),
            (3, 2, 2, *b"E\0\0\0"),
            (4, 5, 3, lon_off.to_le_bytes()),
            (6, 5, 1, alt_off.to_le_bytes()),
        ],
        0,
    );

    let thumb_off = ir_adat(&mut buf, &mut adat_hely, b"\xff\xd8\xff\xd9");
    ir_ifd(
        &mut buf,
        ifd1_hely,
        vec![
            (0x0201, 4, 1, thumb_off.to_le_bytes()),
            (0x0202, 4, 1, 4_u32.to_le_bytes()),
        ],
        0,
    );

    buf
}

fn canon_makernote_tiff() -> Vec<u8> {
    let mut buf = vec![0_u8; 1024];
    buf[..4].copy_from_slice(b"II*\0");
    buf[4..8].copy_from_slice(&8_u32.to_le_bytes());
    let mut adat_hely = 700_usize;
    let make_off = ir_adat(&mut buf, &mut adat_hely, b"Canon\0");
    let mut beallitasok = [0_u16; 28];
    beallitasok[22] = 11;
    beallitasok[23] = 35;
    beallitasok[24] = 35;
    beallitasok[25] = 1;
    beallitasok[26] = 64;
    let beallitas_byte: Vec<u8> = beallitasok
        .iter()
        .flat_map(|ertek| ertek.to_le_bytes())
        .collect();
    let beallitas_off = ir_adat(&mut buf, &mut adat_hely, &beallitas_byte);

    ir_ifd(
        &mut buf,
        8,
        vec![
            (0x010f, 2, 6, make_off.to_le_bytes()),
            (0x8769, 4, 1, 80_u32.to_le_bytes()),
        ],
        0,
    );
    ir_ifd(
        &mut buf,
        80,
        vec![(0x927c, 7, 18, 120_u32.to_le_bytes())],
        0,
    );
    ir_ifd(
        &mut buf,
        120,
        vec![(0x0001, 3, 28, beallitas_off.to_le_bytes())],
        0,
    );
    buf
}

fn tiff_make_az_elso_korlatozas_utan() -> Vec<u8> {
    let ifd0 = 16 * 1024 * 1024 + 64;
    let make = ifd0 + 18;
    let mut buf = vec![0_u8; make + 6];
    buf[..4].copy_from_slice(b"II*\0");
    buf[4..8].copy_from_slice(&(ifd0 as u32).to_le_bytes());
    buf[make..make + 6].copy_from_slice(b"Canon\0");
    ir_ifd(
        &mut buf,
        ifd0,
        vec![(0x010f, 2, 6, (make as u32).to_le_bytes())],
        0,
    );
    buf
}

fn webp_exif_az_elso_korlatozas_utan() -> Vec<u8> {
    let exif = canon_makernote_tiff();
    let ures_nagy_darab = 64 * 1024 * 1024;
    let mut darabok = Vec::with_capacity(ures_nagy_darab + exif.len() + 64);
    darabok.extend_from_slice(b"VP8X");
    darabok.extend_from_slice(&10_u32.to_le_bytes());
    darabok.extend_from_slice(&[0x08, 0, 0, 0, 0, 0, 0, 0, 0, 0]);
    darabok.extend_from_slice(b"VP8L");
    darabok.extend_from_slice(&5_u32.to_le_bytes());
    darabok.extend_from_slice(&[0x2f, 0, 0, 0, 0]);
    darabok.push(0);
    darabok.extend_from_slice(b"JUNK");
    darabok.extend_from_slice(&(ures_nagy_darab as u32).to_le_bytes());
    darabok.resize(darabok.len() + ures_nagy_darab, 0);
    darabok.extend_from_slice(b"EXIF");
    darabok.extend_from_slice(&(exif.len() as u32).to_le_bytes());
    darabok.extend_from_slice(&exif);
    if exif.len() % 2 == 1 {
        darabok.push(0);
    }
    let mut webp = Vec::with_capacity(darabok.len() + 12);
    webp.extend_from_slice(b"RIFF");
    webp.extend_from_slice(&((darabok.len() + 4) as u32).to_le_bytes());
    webp.extend_from_slice(b"WEBP");
    webp.extend_from_slice(&darabok);
    webp
}

#[test]
fn jpeg_minden_exif_xmp_icc_belyegkep_es_minoseg_kiolvasodik() {
    let tiff = gazdag_exif_tiff();
    let xmp = br#"<x:xmpmeta xmlns:x="adobe:ns:meta/"><rdf:RDF xmlns:rdf="http://www.w3.org/1999/02/22-rdf-syntax-ns#"><rdf:Description rdf:about="" xmlns:aux="http://ns.adobe.com/exif/1.0/aux/"><aux:Lens>EF50mm f/1.8 STM</aux:Lens></rdf:Description></rdf:RDF></x:xmpmeta>"#;

    let mut jpg = Vec::from(*b"\xff\xd8");
    // APP1 Exif
    let exif_payload = [b"Exif\0\0".as_slice(), &tiff].concat();
    jpg.extend_from_slice(b"\xff\xe1");
    jpg.extend_from_slice(&((exif_payload.len() + 2) as u16).to_be_bytes());
    jpg.extend_from_slice(&exif_payload);
    // APP1 XMP
    let xmp_payload = [b"http://ns.adobe.com/xap/1.0/\0".as_slice(), xmp].concat();
    jpg.extend_from_slice(b"\xff\xe1");
    jpg.extend_from_slice(&((xmp_payload.len() + 2) as u16).to_be_bytes());
    jpg.extend_from_slice(&xmp_payload);
    // APP2 ICC
    let icc_payload = b"ICC_PROFILE\0\x01\x01dummy";
    jpg.extend_from_slice(b"\xff\xe2");
    jpg.extend_from_slice(&((icc_payload.len() + 2) as u16).to_be_bytes());
    jpg.extend_from_slice(icc_payload);
    // DQT + SOF + SOS
    let tail = minimal_jpeg_dqt_sof(1, 1, 0x22);
    jpg.extend_from_slice(&tail[2..]);

    let adat = olvas(&jpg);
    assert_eq!(adat, olvas_folyambol(Cursor::new(&jpg)));
    assert_eq!(adat.make.as_deref(), Some("Canon"));
    assert_eq!(adat.model.as_deref(), Some("Canon EOS 80D"));
    assert_eq!(
        adat.datetime_original.as_deref(),
        Some("2024-07-15T14:30:45")
    );
    assert_eq!(
        adat.datetime_digitized.as_deref(),
        Some("2024-07-15T14:31:00")
    );
    assert_eq!(
        adat.datetime_modified.as_deref(),
        Some("2024-07-15T15:00:00")
    );
    assert_eq!(adat.orientation, Some(6));
    assert_eq!(adat.flash_fired, Some(false));
    assert_eq!(adat.lens.as_deref(), Some("EF50mm f/1.8 STM"));
    assert_eq!(adat.focal_mm, Some(50.0));
    assert_eq!(adat.focal_35mm, Some(80));
    assert!(adat
        .ccd_width
        .is_some_and(|v| (v - (1000.0 * 25.4 / 6000.0)).abs() < 1e-6));
    assert_eq!(adat.exposure_seconds, Some(1.0 / 250.0));
    assert_eq!(adat.aperture_apex, Some(2.97));
    assert_eq!(adat.f_number, Some(2.8));
    assert_eq!(adat.subject_distance_m, Some(3.5));
    assert_eq!(adat.iso, Some(400));
    assert_eq!(adat.white_balance, Some(Feheregyensuly::Auto));
    assert_eq!(adat.metering_mode, Some(5));
    assert_eq!(adat.exposure_program, Some(3));
    assert_eq!(adat.compression, Some(6));
    assert_eq!(adat.color_space, Some(1));
    assert!(adat.has_icc_profile);
    assert!(adat.has_embedded_thumbnail);
    assert_eq!(adat.jpeg_quality.as_deref(), Some("100 (411)"));
    assert_eq!(adat.image_unique_id.as_deref(), Some("0123456789ABCDEF"));
    assert!(adat.latitude.is_some_and(|v| (v - 47.4979).abs() < 1e-4));
    assert!(adat.longitude.is_some_and(|v| (v - 19.0402).abs() < 1e-4));
    assert_eq!(adat.altitude_m, Some(120.5));
}

#[test]
fn canon_objektiv_a_type7_makernote_ifd_bol_is_kiolvashato() {
    let adat = olvas(&canon_makernote_tiff());

    assert_eq!(adat.lens.as_deref(), Some("Canon EF 35mm f/2"));
}

#[test]
fn fajl_hatar_utan_a_tiff_ifd0_adatot_is_kiolvassa() {
    let adat = olvas_folyambol(Cursor::new(tiff_make_az_elso_korlatozas_utan()));

    assert_eq!(adat.make.as_deref(), Some("Canon"));
}

#[test]
fn fajl_hatar_utan_a_webp_exif_darabot_is_kiolvassa() {
    let adat = olvas_folyambol(Cursor::new(webp_exif_az_elso_korlatozas_utan()));

    assert_eq!(adat.make.as_deref(), Some("Canon"));
}

#[test]
fn ures_png_es_serult_bemenet_ures_metaadatot_ad() {
    let png = b"\x89PNG\r\n\x1a\n\x00\x00\x00\rIHDR\x00\x00\x00\x01\x00\x00\x00\x01\x08\x02\x00\x00\x00\x90wS\xde\x00\x00\x00\x00IEND\xaeB`\x82";
    let adat = olvas(png);
    assert_eq!(adat, Default::default());
    assert_eq!(olvas(b"not an image"), Default::default());
    assert_eq!(
        olvas_folyambol(Cursor::new(b"\xff\xd8\xff\xe1\xff\xff")),
        Default::default()
    );
}
