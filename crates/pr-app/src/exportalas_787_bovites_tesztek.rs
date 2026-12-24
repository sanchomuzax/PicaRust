//! A #787 hátralévő eseteinek próbái (TDD): 4:2:0 bélyegkép, ritka forrásbélyegképek
//! törlése, könyvtárindex-figyelmeztetés, XMP előtagok és üres ModifyDate, erősebb
//! GPS-, Lanczos-, időzóna- és kézi-dátum-próbák.

use super::*;

fn zajos_kep(ut: &Path, szel: u32, mag: u32) -> Result<(), String> {
    let mut mag_szam = 0x1234_5678u32;
    let img = RgbImage::from_fn(szel, mag, |_, _| {
        mag_szam = mag_szam.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
        let r = (mag_szam >> 24) as u8;
        let g = (mag_szam >> 16) as u8;
        let b = (mag_szam >> 8) as u8;
        image::Rgb([r, g, b])
    });
    img.save(ut).map_err(|e| e.to_string())
}

fn sof0_komponensek(jpeg: &[u8]) -> Option<Vec<(u8, u8, u8)>> {
    let (_, seg) = super::metaadat::szegmensek(jpeg)
        .into_iter()
        .find(|(m, _)| *m == 0xC0)?;
    let n = usize::from(*seg.get(9)?);
    let mut ki = Vec::with_capacity(n);
    for i in 0..n {
        let h = 10 + i * 3;
        ki.push((*seg.get(h)?, *seg.get(h + 1)?, *seg.get(h + 2)?));
    }
    Some(ki)
}

fn dqt_luminancia_elso_ket_bajt(jpeg: &[u8]) -> Option<(u8, u8)> {
    let (_, seg) = super::metaadat::szegmensek(jpeg)
        .into_iter()
        .find(|(m, _)| *m == 0xDB)?;
    Some((*seg.get(5)?, *seg.get(6)?))
}

fn be_tabla(mezok: &[(u16, u16, u32, u32)], kov: u32) -> Vec<u8> {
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

fn app13_8bim(eroforrasok: &[(u16, &[u8])]) -> Vec<u8> {
    let mut torzs = b"Photoshop 3.0\0".to_vec();
    for (kod, adat) in eroforrasok {
        torzs.extend_from_slice(b"8BIM");
        torzs.extend_from_slice(&kod.to_be_bytes());
        torzs.extend_from_slice(&[0u8, 0u8]);
        torzs.extend_from_slice(&(adat.len() as u32).to_be_bytes());
        torzs.extend_from_slice(adat);
        if adat.len() % 2 == 1 {
            torzs.push(0);
        }
    }
    szegmens(0xED, &torzs)
}

#[test]
fn tdd787_k1_belyegkep_420_tomorites_es_64k_hatar() -> Result<(), String> {
    let tar = Tar::uj("belyeg-420")?;
    zajos_kep(&tar.f("zajos.jpg"), 640, 480)?;
    let j = exportal(
        &[Elem {
            forras: tar.f("zajos.jpg"),
            taken_at_override: None,
        }],
        &tar.cel(),
        &merettel(480),
    );
    assert!(j.hibas.is_empty(), "{:?}", j.okok);
    let ki = bajtok(&tar.cel().join("zajos.jpg"))?;
    let exif = exif_szegmens_a_kimenetbol(&ki).ok_or("hiányzik az EXIF")?;
    let tiff = &exif[10..];
    let ifd0_h = tiff_szm(tiff, 4, 4) as usize;
    let ifd0_db = tiff_szm(tiff, ifd0_h, 2) as usize;
    let ifd1_h = tiff_szm(tiff, ifd0_h + 2 + ifd0_db * 12, 4) as usize;
    let ifd1 = ifd_bejegyzesek(tiff, ifd1_h);
    let off = ifd1.iter().find(|b| b.0 == 0x0201).ok_or("nincs 0x0201")?.3 as usize;
    let len = ifd1.iter().find(|b| b.0 == 0x0202).ok_or("nincs 0x0202")?.3 as usize;
    let thumb = &tiff[off..off + len];
    assert_eq!(
        sof0_komponensek(thumb),
        Some(vec![(1, 0x22, 0), (2, 0x11, 1), (3, 0x11, 1)]),
        "a bélyegkép SOF0 mintavételezése legyen 4:2:0"
    );
    let dekodolt = image::load_from_memory_with_format(thumb, image::ImageFormat::Jpeg)
        .map_err(|e| e.to_string())?
        .to_rgb8();
    assert_eq!(dekodolt.dimensions(), (160, 120));

    // 64 KiB határ közelében (60 500 bájtos MakerNote): 4:2:0 q70-nel elfér, 4:4:4 lejjebb esne
    let mn_len = 60_500usize;
    let mn_off = 8 + 54 + 10 + 20 + 54; // 146
    let ifd0 = tabla(
        &[
            (0x0131, 2, 9, 62),
            (0x0132, 2, 20, 72),
            (0x013B, 2, 9, 62),
            (0x8769, 4, 1, 92),
        ],
        0,
    );
    let exif_ifd = tabla(
        &[
            (0x9000, 7, 4, u32::from_le_bytes(*b"0220")),
            (0x927C, 7, mn_len as u32, mn_off as u32),
            (0xA002, 4, 1, 640),
            (0xA003, 4, 1, 480),
        ],
        0,
    );
    let mut torzs = b"II*\0\x08\0\0\0".to_vec();
    torzs.extend_from_slice(&ifd0);
    torzs.extend_from_slice(b"PicaTest\0\0");
    torzs.extend_from_slice(b"2020:01:02 03:04:05\0");
    torzs.extend_from_slice(&exif_ifd);
    torzs.resize(torzs.len() + mn_len, b'M');
    let exif_hatar = szegmens(0xE1, &[b"Exif\0\0".as_slice(), &torzs].concat());
    fs::write(
        tar.f("hatar64k.jpg"),
        szegmensekkel(&bajtok(&tar.f("zajos.jpg"))?, &[exif_hatar]),
    )
    .map_err(|e| e.to_string())?;
    let cel_64k = tar.0.join("cel-64k");
    let j2 = exportal(
        &[Elem {
            forras: tar.f("hatar64k.jpg"),
            taken_at_override: None,
        }],
        &cel_64k,
        &merettel(480),
    );
    assert!(j2.hibas.is_empty(), "{:?}", j2.okok);
    let ki2 = bajtok(&cel_64k.join("hatar64k.jpg"))?;
    let exif2 = exif_szegmens_a_kimenetbol(&ki2).ok_or("hiányzik a 64k-közeli EXIF")?;
    let tiff2 = &exif2[10..];
    let h0 = tiff_szm(tiff2, 4, 4) as usize;
    let d0 = tiff_szm(tiff2, h0, 2) as usize;
    let h1 = tiff_szm(tiff2, h0 + 2 + d0 * 12, 4) as usize;
    let ifd1_2 = ifd_bejegyzesek(tiff2, h1);
    let off2 = ifd1_2.iter().find(|b| b.0 == 0x0201).ok_or("0x0201")?.3 as usize;
    let len2 = ifd1_2.iter().find(|b| b.0 == 0x0202).ok_or("0x0202")?.3 as usize;
    let thumb2 = &tiff2[off2..off2 + len2];
    // q=70 IJG luminancia tábla első két zig-zag eleme: scale = 60 -> (16*60+50)/100 = 10, (11*60+50)/100 = 7
    assert_eq!(
        dqt_luminancia_elso_ket_bajt(thumb2),
        Some((10, 7)),
        "64 KiB határ közelében q=70 minőségnek kell maradnia"
    );
    Ok(())
}

#[test]
fn tdd787_k2a_csikos_elonezet_es_nem_long_belyegkep_torlese() -> Result<(), String> {
    let tar = Tar::uj("ritka-ifd1")?;
    kep(&tar.f("alap.jpg"), 640, 480)?;
    fs::write(
        tar.f(".picasa.ini"),
        "[csik.jpg]\ncrop=rect64(000000008000ffff)\nfilters=crop64=1,000000008000ffff;\n\
         [csik_tartalek.jpg]\ncrop=rect64(000000008000ffff)\nfilters=crop64=1,000000008000ffff;\n\
         [rovid.jpg]\ncrop=rect64(000000008000ffff)\nfilters=crop64=1,000000008000ffff;\n\
         [rovid_be.jpg]\ncrop=rect64(000000008000ffff)\nfilters=crop64=1,000000008000ffff;\n",
    )
    .map_err(|e| e.to_string())?;

    // 1) Csíkos előnézet (0x0111 StripOffsets + 0x0117 StripByteCounts, két csíkkal)
    let m1 = b"CSIK_ELSO_TITOK_11111111";
    let m2 = b"CSIK_MASODIK_TITOK_22222";
    // IFD0 at 8 (1 entry = 18 -> 26), IFD1 at 26 (2 entries = 30 -> 56)
    // StripOffsets[2] (8b) at 56..64, StripByteCounts[2] (8b) at 64..72, m1 at 72..96, m2 at 96..120
    let mut torzs_csik = b"II*\0\x08\0\0\0".to_vec();
    torzs_csik.extend_from_slice(&tabla(&[(0x0132, 2, 20, 120)], 26));
    torzs_csik.extend_from_slice(&tabla(&[(0x0111, 4, 2, 56), (0x0117, 4, 2, 64)], 0));
    torzs_csik.extend_from_slice(&72u32.to_le_bytes());
    torzs_csik.extend_from_slice(&96u32.to_le_bytes());
    torzs_csik.extend_from_slice(&(m1.len() as u32).to_le_bytes());
    torzs_csik.extend_from_slice(&(m2.len() as u32).to_le_bytes());
    torzs_csik.extend_from_slice(m1);
    torzs_csik.extend_from_slice(m2);
    torzs_csik.extend_from_slice(b"2020:01:02 03:04:05\0");
    fs::write(
        tar.f("csik.jpg"),
        szegmensekkel(
            &bajtok(&tar.f("alap.jpg"))?,
            &[szegmens(
                0xE1,
                &[b"Exif\0\0".as_slice(), &torzs_csik].concat(),
            )],
        ),
    )
    .map_err(|e| e.to_string())?;

    // Ugyanez dupla írandó 0x0132 mezővel -> tajolas_egre tartalék ág!
    let mut torzs_tart = b"II*\0\x08\0\0\0".to_vec();
    torzs_tart.extend_from_slice(&tabla(&[(0x0132, 2, 20, 132), (0x0132, 2, 20, 132)], 38));
    torzs_tart.extend_from_slice(&tabla(&[(0x0111, 4, 2, 68), (0x0117, 4, 2, 76)], 0));
    torzs_tart.extend_from_slice(&84u32.to_le_bytes());
    torzs_tart.extend_from_slice(&108u32.to_le_bytes());
    torzs_tart.extend_from_slice(&(m1.len() as u32).to_le_bytes());
    torzs_tart.extend_from_slice(&(m2.len() as u32).to_le_bytes());
    torzs_tart.extend_from_slice(m1);
    torzs_tart.extend_from_slice(m2);
    torzs_tart.extend_from_slice(b"2020:01:02 03:04:05\0");
    fs::write(
        tar.f("csik_tartalek.jpg"),
        szegmensekkel(
            &bajtok(&tar.f("alap.jpg"))?,
            &[szegmens(
                0xE1,
                &[b"Exif\0\0".as_slice(), &torzs_tart].concat(),
            )],
        ),
    )
    .map_err(|e| e.to_string())?;

    // 2) Nem LONG (SHORT=3) típusú 0x0201/0x0202 II és MM blokkban
    let m_short = b"SHORT_BELYEGKEP_TITKOS_BAJTOK_01";
    let mut torzs_short = b"II*\0\x08\0\0\0".to_vec();
    torzs_short.extend_from_slice(&tabla(&[(0x0132, 2, 20, 56)], 26));
    torzs_short.extend_from_slice(&tabla(
        &[(0x0201, 3, 1, 76), (0x0202, 3, 1, m_short.len() as u32)],
        0,
    ));
    torzs_short.extend_from_slice(b"2020:01:02 03:04:05\0");
    torzs_short.extend_from_slice(m_short);
    fs::write(
        tar.f("rovid.jpg"),
        szegmensekkel(
            &bajtok(&tar.f("alap.jpg"))?,
            &[szegmens(
                0xE1,
                &[b"Exif\0\0".as_slice(), &torzs_short].concat(),
            )],
        ),
    )
    .map_err(|e| e.to_string())?;

    let mut torzs_short_be = b"MM\0*\x00\x00\x00\x08".to_vec();
    torzs_short_be.extend_from_slice(&be_tabla(&[(0x0132, 2, 20, 56)], 26));
    torzs_short_be.extend_from_slice(&be_tabla(
        &[(0x0201, 3, 1, 76), (0x0202, 3, 1, m_short.len() as u32)],
        0,
    ));
    torzs_short_be.extend_from_slice(b"2020:01:02 03:04:05\0");
    torzs_short_be.extend_from_slice(m_short);
    fs::write(
        tar.f("rovid_be.jpg"),
        szegmensekkel(
            &bajtok(&tar.f("alap.jpg"))?,
            &[szegmens(
                0xE1,
                &[b"Exif\0\0".as_slice(), &torzs_short_be].concat(),
            )],
        ),
    )
    .map_err(|e| e.to_string())?;

    let elemek: Vec<Elem> = ["csik.jpg", "csik_tartalek.jpg", "rovid.jpg", "rovid_be.jpg"]
        .into_iter()
        .map(|n| Elem {
            forras: tar.f(n),
            taken_at_override: None,
        })
        .collect();
    let j = exportal(&elemek, &tar.cel(), &merettel(200));
    assert!(j.hibas.is_empty(), "{:?}", j.okok);
    for nev in ["csik.jpg", "csik_tartalek.jpg"] {
        let ki = bajtok(&tar.cel().join(nev))?;
        assert!(
            !ki.windows(m1.len()).any(|w| w == m1),
            "{nev}: m1 bent maradt"
        );
        assert!(
            !ki.windows(m2.len()).any(|w| w == m2),
            "{nev}: m2 bent maradt"
        );
    }
    for nev in ["rovid.jpg", "rovid_be.jpg"] {
        let ki = bajtok(&tar.cel().join(nev))?;
        assert!(
            !ki.windows(m_short.len()).any(|w| w == m_short),
            "{nev}: SHORT bélyegkép bent maradt"
        );
    }
    Ok(())
}

#[test]
fn tdd787_k2b_photoshop_es_xmp_belyegkep_torlese() -> Result<(), String> {
    let tar = Tar::uj("ps-xmp-thumb")?;
    kep(&tar.f("alap.jpg"), 640, 480)?;
    fs::write(
        tar.f(".picasa.ini"),
        "[ps_xmp.jpg]\ncrop=rect64(000000008000ffff)\nfilters=crop64=1,000000008000ffff;\n\
         [csak_ps.jpg]\ncrop=rect64(000000008000ffff)\nfilters=crop64=1,000000008000ffff;\n",
    )
    .map_err(|e| e.to_string())?;

    let ps_secret = b"PHOTOSHOP_THUMB_SECRET_040C";
    let ps_secret4 = b"PHOTOSHOP_THUMB_SECRET_0409";
    let iptc_adat = b"\x1c\x02\x78\x00\x0cMintaFelirat";
    let app13 = app13_8bim(&[
        (0x0404, iptc_adat),
        (0x0409, ps_secret4),
        (0x040C, ps_secret),
    ]);
    let xmp_secret = "XMP_THUMBNAIL_BASE64_TITOK_9999";
    let xmp = format!(
        "<x:xmpmeta xmlns:x=\"adobe:ns:meta/\">\
         <rdf:RDF xmlns:rdf=\"http://www.w3.org/1999/02/22-rdf-syntax-ns#\">\
         <rdf:Description rdf:about=\"\" xmlns:xmp=\"http://ns.adobe.com/xap/1.0/\" \
         xmlns:xmpGImg=\"http://ns.adobe.com/xap/1.0/g/img/\" \
         xmlns:dc=\"http://purl.org/dc/elements/1.1/\">\
         <dc:subject><rdf:Bag><rdf:li>utazas</rdf:li></rdf:Bag></dc:subject>\
         <xmp:Thumbnails><rdf:Alt><rdf:li rdf:parseType=\"Resource\">\
         <xmpGImg:image>{xmp_secret}</xmpGImg:image>\
         </rdf:li></rdf:Alt></xmp:Thumbnails>\
         </rdf:Description></rdf:RDF></x:xmpmeta>"
    );
    fs::write(
        tar.f("ps_xmp.jpg"),
        szegmensekkel(
            &bajtok(&tar.f("alap.jpg"))?,
            &[
                app13,
                szegmens(
                    0xE1,
                    &[b"http://ns.adobe.com/xap/1.0/\0".as_slice(), xmp.as_bytes()].concat(),
                ),
            ],
        ),
    )
    .map_err(|e| e.to_string())?;
    fs::write(
        tar.f("csak_ps.jpg"),
        szegmensekkel(
            &bajtok(&tar.f("alap.jpg"))?,
            &[app13_8bim(&[(0x040C, ps_secret)])],
        ),
    )
    .map_err(|e| e.to_string())?;

    let j = exportal(
        &[
            Elem {
                forras: tar.f("ps_xmp.jpg"),
                taken_at_override: None,
            },
            Elem {
                forras: tar.f("csak_ps.jpg"),
                taken_at_override: None,
            },
        ],
        &tar.cel(),
        &merettel(200),
    );
    assert!(j.hibas.is_empty(), "{:?}", j.okok);

    let ki1 = bajtok(&tar.cel().join("ps_xmp.jpg"))?;
    assert!(!ki1.windows(ps_secret.len()).any(|w| w == ps_secret));
    assert!(!ki1.windows(ps_secret4.len()).any(|w| w == ps_secret4));
    assert!(ki1
        .windows(b"MintaFelirat".len())
        .any(|w| w == b"MintaFelirat"));
    let xmp_ki = xmp_szegmens_a_kimenetbol(&ki1).ok_or("hiányzik az XMP")?;
    assert!(!xmp_ki.contains(xmp_secret), "{xmp_ki}");
    assert!(!xmp_ki.contains("Thumbnails"), "{xmp_ki}");
    assert!(xmp_ki.contains("utazas"), "{xmp_ki}");

    let ki2 = bajtok(&tar.cel().join("csak_ps.jpg"))?;
    assert!(!ki2.windows(ps_secret.len()).any(|w| w == ps_secret));
    assert!(super::metaadat::szegmensek(&ki2)
        .iter()
        .all(|(m, _)| *m != 0xED));
    Ok(())
}

#[test]
fn tdd787_k3_konyvtarindex_hiba_figyelmeztet_es_kezi_datum_teljes_ut() -> Result<(), String> {
    let tar = Tar::uj("index-ut")?;
    kep(&tar.f("a.jpg"), 64, 48)?;
    let mut torzs = b"II*\0\x08\0\0\0".to_vec();
    torzs.extend_from_slice(&tabla(&[(0x8769, 4, 1, 26)], 0));
    torzs.extend_from_slice(&tabla(&[(0x9003, 2, 20, 44)], 0));
    torzs.extend_from_slice(b"2010:01:02 03:04:05\0");
    fs::write(
        tar.f("foto.jpg"),
        szegmensekkel(
            &bajtok(&tar.f("a.jpg"))?,
            &[szegmens(0xE1, &[b"Exif\0\0".as_slice(), &torzs].concat())],
        ),
    )
    .map_err(|e| e.to_string())?;

    // 1) Teljes út az indextől az exportig
    let gyorstar = tar.0.join("cache");
    fs::create_dir_all(&gyorstar).map_err(|e| e.to_string())?;
    let index_ut = gyorstar.join(crate::munkasok::INDEX_FAJL);
    let mut index = pr_index::Index::megnyit(&index_ut).map_err(|e| e.to_string())?;
    index
        .frissit(&[pr_scan::Mappa {
            ut: tar.0.join("forras"),
            nev: "forras".to_owned(),
            fotok: vec![pr_scan::Foto {
                ut: tar.f("foto.jpg"),
                meret: 100,
                mtime_ns: 200,
            }],
        }])
        .map_err(|e| e.to_string())?;
    let beirt = index
        .videodatumokat_beir(&[(tar.f("foto.jpg"), "2024-11-12T13:14:15".to_owned())])
        .map_err(|e| e.to_string())?;
    assert_eq!(beirt, 1);
    drop(index);

    let mut figyelmeztetesek = Vec::new();
    let kezi = crate::felulet::athelyezes_felulet::kezi_datumok_betoltese(Some(&gyorstar), |sz| {
        figyelmeztetesek.push(sz.to_owned());
    });
    assert!(figyelmeztetesek.is_empty(), "{figyelmeztetesek:?}");
    let elem = Elem {
        forras: tar.f("foto.jpg"),
        taken_at_override: kezi.get(&tar.f("foto.jpg")).cloned(),
    };
    let j = exportal(&[elem], &tar.cel(), &Beallitasok::default());
    assert!(j.hibas.is_empty(), "{:?}", j.okok);
    let ki = bajtok(&tar.cel().join("foto.jpg"))?;
    let exif = exif_szegmens_a_kimenetbol(&ki).ok_or("nincs EXIF")?;
    let tiff = &exif[10..];
    let ifd0 = ifd_bejegyzesek(tiff, tiff_szm(tiff, 4, 4) as usize);
    let exif_h = ifd0.iter().find(|b| b.0 == 0x8769).ok_or("0x8769")?.3 as usize;
    let exif_be = ifd_bejegyzesek(tiff, exif_h);
    let dto = exif_be.iter().find(|b| b.0 == 0x9003).ok_or("0x9003")?.3 as usize;
    assert_eq!(&tiff[dto..dto + 19], b"2024:11:12 13:14:15");

    // 2) Megnyithatatlan index esetén figyelmeztetnie kell
    let rossz_tar = tar.0.join("rossz_cache");
    fs::create_dir_all(rossz_tar.join(crate::munkasok::INDEX_FAJL)).map_err(|e| e.to_string())?;
    let mut rossz_figy = Vec::new();
    let ures = crate::felulet::athelyezes_felulet::kezi_datumok_betoltese(Some(&rossz_tar), |sz| {
        rossz_figy.push(sz.to_owned());
    });
    assert!(ures.is_empty());
    assert!(
        !rossz_figy.is_empty(),
        "megnyithatatlan könyvtárindexnél figyelmeztetni kell"
    );
    Ok(())
}

#[test]
fn tdd787_k4_xmp_egyedi_rdf_elotag_es_ures_modifydate_elem() -> Result<(), String> {
    let egyedi_elotag = concat!(
        "<x:xmpmeta xmlns:x=\"adobe:ns:meta/\">",
        "<r:RDF xmlns:r=\"http://www.w3.org/1999/02/22-rdf-syntax-ns#\" ",
        "xmlns:xmp=\"http://ns.adobe.com/xap/1.0/\" ",
        "xmlns:ex=\"http://ns.adobe.com/exif/1.0/\">",
        "<r:Description r:about=\"\" ex:PixelXDimension=\"640\" ",
        "ex:DateTimeOriginal=\"2019:05:06 07:08:09\">",
        "<xmp:ModifyDate/>",
        "</r:Description>",
        "</r:RDF></x:xmpmeta>"
    );
    let most = "2026-12-24T13:00:00+01:00";
    let ki1 = super::metaadat::frissitett_xmp(egyedi_elotag.as_bytes(), most)
        .ok_or("az egyedi rdf előtaggal is frissülnie kell az XMP-nek")?;
    let s1 = String::from_utf8(ki1).map_err(|e| e.to_string())?;
    assert!(!s1.contains("PixelXDimension"), "{s1}");
    assert!(
        s1.contains("DateTimeOriginal=\"2019:05:06 07:08:09\""),
        "{s1}"
    );
    assert!(
        s1.contains(&format!("<xmp:ModifyDate>{most}</xmp:ModifyDate>")),
        "az üres <xmp:ModifyDate/> elem frissüljön: {s1}"
    );
    assert_eq!(
        s1.matches(most).count(),
        1,
        "ne legyen dupla ModifyDate: {s1}"
    );

    // Üres <xmp:ModifyDate></xmp:ModifyDate> és egyedi rdf nélküli attribútumos eset
    let ketto = concat!(
        "<x:xmpmeta xmlns:x=\"adobe:ns:meta/\">",
        "<r:RDF xmlns:r=\"http://www.w3.org/1999/02/22-rdf-syntax-ns#\">",
        "<r:Description r:about=\"\" xmlns:xap=\"http://ns.adobe.com/xap/1.0/\">",
        "<xap:ModifyDate></xap:ModifyDate>",
        "</r:Description></r:RDF></x:xmpmeta>"
    );
    let ki2 = super::metaadat::frissitett_xmp(ketto.as_bytes(), most)
        .ok_or("az üres <xap:ModifyDate></xap:ModifyDate> is frissüljön")?;
    let s2 = String::from_utf8(ki2).map_err(|e| e.to_string())?;
    assert!(
        s2.contains(&format!("<xap:ModifyDate>{most}</xap:ModifyDate>")),
        "{s2}"
    );
    assert_eq!(s2.matches(most).count(), 1, "{s2}");

    // Alapértelmezett RDF névtér és hiányzó ModifyDate beszúrása
    let alap_ns = concat!(
        "<x:xmpmeta xmlns:x=\"adobe:ns:meta/\">",
        "<RDF xmlns=\"http://www.w3.org/1999/02/22-rdf-syntax-ns#\">",
        "<Description about=\"\" xmlns:exif=\"http://ns.adobe.com/exif/1.0/\" exif:Make=\"Kam\"/>",
        "</RDF></x:xmpmeta>"
    );
    let ki3 = super::metaadat::frissitett_xmp(alap_ns.as_bytes(), most)
        .ok_or("alapértelmezett RDF névtérnél is frissüljön")?;
    let s3 = String::from_utf8(ki3).map_err(|e| e.to_string())?;
    assert!(!s3.contains("exif:Make"), "{s3}");
    assert!(s3.contains(&format!("xmp:ModifyDate=\"{most}\"")), "{s3}");
    Ok(())
}

#[test]
fn tdd787_k6_eros_gps_lanczos_es_idozona_probak() -> Result<(), String> {
    // 1) GPS külső érték (24 bájt) védelme 20 bájtos átfedő DateTime mezővel
    let tar = Tar::uj("gps-kulso")?;
    kep(&tar.f("alap.jpg"), 640, 480)?;
    // IFD0 (4 entries): 8 + 2+4*12+4 = 62 -> gps_ifd at 62 (3 entries = 42 -> 104)
    // gps_lat (24 bytes) at 104..128; 0x0132 (20 bytes) overlaps 104!
    let ifd0 = tabla(
        &[
            (0x0131, 2, 9, 128),
            (0x0132, 2, 20, 104),
            (0x013B, 2, 9, 128),
            (0x8825, 4, 1, 62),
        ],
        0,
    );
    let gps_ifd = tabla(
        &[
            (0x0000, 1, 4, u32::from_le_bytes([2, 3, 0, 0])),
            (0x0001, 2, 2, u32::from_le_bytes(*b"N\0\0\0")),
            (0x0002, 5, 3, 104),
        ],
        0,
    );
    let mut gps_lat = Vec::new();
    for v in [47u32, 1, 30, 1, 0, 1] {
        gps_lat.extend_from_slice(&v.to_le_bytes());
    }
    let mut torzs = b"II*\0\x08\0\0\0".to_vec();
    torzs.extend_from_slice(&ifd0);
    assert_eq!(torzs.len(), 62);
    torzs.extend_from_slice(&gps_ifd);
    assert_eq!(torzs.len(), 104);
    torzs.extend_from_slice(&gps_lat);
    assert_eq!(torzs.len(), 128);
    torzs.extend_from_slice(b"PicaTest\0\0");
    fs::write(
        tar.f("gps.jpg"),
        szegmensekkel(
            &bajtok(&tar.f("alap.jpg"))?,
            &[szegmens(0xE1, &[b"Exif\0\0".as_slice(), &torzs].concat())],
        ),
    )
    .map_err(|e| e.to_string())?;
    let j = exportal(
        &[Elem {
            forras: tar.f("gps.jpg"),
            taken_at_override: None,
        }],
        &tar.cel(),
        &merettel(320),
    );
    assert!(j.hibas.is_empty(), "{:?}", j.okok);
    let ki = bajtok(&tar.cel().join("gps.jpg"))?;
    let exif = exif_szegmens_a_kimenetbol(&ki).ok_or("nincs EXIF")?;
    let tiff = &exif[10..];
    assert_eq!(&tiff[104..128], gps_lat.as_slice(), "GPSLatitude sérült");

    // 2) Lanczos-3 nem-2-hatvány méreteken (ahol lanczos3_meretez tényleg fut!)
    for (w, h, vart) in [
        (
            500u32,
            375u32,
            [
                (0u32, 0u32, [220u8, 13, 0]),
                (1, 0, [220, 15, 0]),
                (37, 71, [64, 167, 150]),
                (159, 119, [220, 128, 251]),
            ],
        ),
        (
            401,
            301,
            [
                (0, 0, [220, 9, 0]),
                (1, 0, [220, 10, 0]),
                (37, 71, [22, 172, 149]),
                (159, 119, [40, 133, 251]),
            ],
        ),
    ] {
        let minta = RgbImage::from_fn(w, h, |x, y| {
            let r = if (x / 32 + y / 32).is_multiple_of(2) {
                220
            } else {
                40
            };
            let g = ((x * x / 7 + y * 13) % 256) as u8;
            let b = (y * 255 / h) as u8;
            image::Rgb([r, g, b])
        });
        let kicsi = super::metaadat::belyegkep::kicsinyitett(minta);
        assert_eq!(kicsi.dimensions(), (160, 120));
        for (x, y, px) in vart {
            assert_eq!(kicsi.get_pixel(x, y).0, px, "{w}x{h} ({x},{y})");
        }
    }

    // 3) Időzóna eltolások valódi megjelenése XMP-ben és EXIF-ben (eltérő mtime és most eltolással)
    kep(&tar.f("tz.jpg"), 64, 48)?;
    let f = fs::File::options()
        .write(true)
        .open(tar.f("tz.jpg"))
        .map_err(|e| e.to_string())?;
    // 2023-11-14T22:13:20Z -> -05:30 (-19800s) => 2023-11-14T16:43:20-05:30
    let mtime_mp = 1_700_000_000u64;
    f.set_modified(SystemTime::UNIX_EPOCH + Duration::from_secs(mtime_mp))
        .map_err(|e| e.to_string())?;
    let cel_tz = tar.0.join("cel-tz");
    let j_tz = exportal_idozonaval(
        &[Elem {
            forras: tar.f("tz.jpg"),
            taken_at_override: None,
        }],
        &cel_tz,
        &merettel(32),
        |idok| {
            idok.iter()
                .map(|&mp| {
                    if mp == mtime_mp as i64 {
                        Some(-19_800)
                    } else {
                        Some(7_200)
                    }
                })
                .collect()
        },
    );
    assert!(j_tz.hibas.is_empty(), "{:?}", j_tz.okok);
    let ki_tz = bajtok(&cel_tz.join("tz.jpg"))?;
    let xmp_tz = xmp_szegmens_a_kimenetbol(&ki_tz).ok_or("nincs XMP")?;
    assert!(
        xmp_tz.contains("+02:00\""),
        "most eltolás (+02:00): {xmp_tz}"
    );
    assert!(
        xmp_tz.contains("exif:DateTimeOriginal=\"2023-11-14T16:43:20-05:30\""),
        "mtime eltolás (-05:30): {xmp_tz}"
    );
    let exif_tz = exif_szegmens_a_kimenetbol(&ki_tz).ok_or("nincs EXIF")?;
    let tiff_tz = &exif_tz[10..];
    let ifd0_tz = ifd_bejegyzesek(tiff_tz, tiff_szm(tiff_tz, 4, 4) as usize);
    let exif_h_tz = ifd0_tz.iter().find(|b| b.0 == 0x8769).ok_or("0x8769")?.3 as usize;
    let exif_be_tz = ifd_bejegyzesek(tiff_tz, exif_h_tz);
    let dto_tz = exif_be_tz.iter().find(|b| b.0 == 0x9003).ok_or("0x9003")?.3 as usize;
    assert_eq!(&tiff_tz[dto_tz..dto_tz + 19], b"2023:11:14 16:43:20");

    // 4) TZif v2 zónafájl-elemzés téli (+3600) és nyári (+7200) átmenettel
    let mut tzif = Vec::new();
    // v1 fejléc (üres, 44 bájt)
    tzif.extend_from_slice(b"TZif2");
    tzif.resize(44, 0);
    // v2 fejléc: 2 átmenet, 2 típus, 1 char rövidítés
    tzif.extend_from_slice(b"TZif2");
    tzif.resize(tzif.len() + 15, 0);
    for cnt in [0u32, 0, 0, 2, 2, 1] {
        tzif.extend_from_slice(&cnt.to_be_bytes());
    }
    tzif.extend_from_slice(&1_700_000_000i64.to_be_bytes()); // t0 -> típus 0 (+3600)
    tzif.extend_from_slice(&1_711_846_800i64.to_be_bytes()); // t1 -> típus 1 (+7200)
    tzif.extend_from_slice(&[0u8, 1]);
    tzif.extend_from_slice(&3_600i32.to_be_bytes());
    tzif.extend_from_slice(&[0, 0]);
    tzif.extend_from_slice(&7_200i32.to_be_bytes());
    tzif.extend_from_slice(&[1, 0]);
    tzif.push(0);
    assert_eq!(
        super::metaadat::tzif_eltolas_proba(&tzif, 1_705_000_000),
        Some(3_600)
    );
    assert_eq!(
        super::metaadat::tzif_eltolas_proba(&tzif, 1_720_000_000),
        Some(7_200)
    );
    Ok(())
}
