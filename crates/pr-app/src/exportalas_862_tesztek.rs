//! A #862 export-határeseteinek TDD-próbái: vágott jelzés kerettel és kiegyenesítéssel,
//! IFD2 bélyegképtáblák, XMP alapértelmezett névtér / HasExtendedXMP törlés / megjegyzés és CDATA,
//! PicasaPy XMP/APP13 összevetés, tömör ISO-dátumok és TZif záró szabálysor.

use super::*;

fn tartalmazza(bajtok: &[u8], minta: &[u8]) -> bool {
    bajtok.windows(minta.len()).any(|w| w == minta)
}

fn nem_torolheto_exif(titok: &[u8]) -> Vec<u8> {
    let hossz = titok.len() as u32;
    let tiff = [
        b"II*\0\x08\0\0\0".as_slice(),
        &tabla(&[(0x010E, 2, hossz, 56)], 26),
        &tabla(&[(0x0201, 4, 1, 56), (0x0202, 4, 1, hossz)], 0),
        titok,
    ]
    .concat();
    szegmens(0xE1, &[b"Exif\0\0".as_slice(), &tiff].concat())
}

fn nem_vaghato_xmp(titok: &[u8]) -> Vec<u8> {
    let csomag = [
        b"<x:xmpmeta xmlns:x=\"adobe:ns:meta/\"><rdf:RDF xmlns:rdf=\"http://www.w3.org/1999/02/22-rdf-syntax-ns#\"><rdf:Description rdf:about=\"\" xmlns:xmp=\"http://ns.adobe.com/xap/1.0/\" xmlns:dc=\"http://purl.org/dc/elements/1.1/\"><dc:subject><rdf:Bag><rdf:li>utazas</rdf:li></rdf:Bag></dc:subject><xmp:Thumbnails>".as_slice(),
        titok,
    ]
    .concat();
    szegmens(
        0xE1,
        &[b"http://ns.adobe.com/xap/1.0/\0".as_slice(), &csomag].concat(),
    )
}

#[test]
fn tdd862_1a_kerettel_visszaallitott_meretu_vagott_kep_belyegkepe_torlodik() -> Result<(), String> {
    let tar = Tar::uj("keret-visszaallit")?;
    kep(&tar.f("alap.jpg"), 640, 480)?;
    let exif_titok = b"EXIF_KERET_TITOK_862";
    let xmp_titok = b"XMP_KERET_TITOK_862";
    fs::write(
        tar.f("kep.jpg"),
        szegmensekkel(
            &bajtok(&tar.f("alap.jpg"))?,
            &[nem_torolheto_exif(exif_titok), nem_vaghato_xmp(xmp_titok)],
        ),
    )
    .map_err(|e| e.to_string())?;
    // 640x480 -> crop 600x440 -> Border 15+5=20 oldalanként -> 640x480 (eredeti méret!)
    fs::write(
        tar.f(".picasa.ini"),
        "[kep.jpg]\ncrop=rect64(00000000f000eaab)\nfilters=crop64=1,00000000f000eaab;Border=1,15,5,0,000000,ffffff,0;\n",
    )
    .map_err(|e| e.to_string())?;

    let j = exportal(
        &[Elem {
            forras: tar.f("kep.jpg"),
            taken_at_override: None,
        }],
        &tar.cel(),
        &Beallitasok::default(),
    );
    assert!(j.hibas.is_empty(), "{:?}", j.okok);
    let cel = tar.cel().join("kep.jpg");
    assert_eq!(meret(&cel)?, (640, 480));
    let ki = bajtok(&cel)?;
    assert!(
        !tartalmazza(&ki, exif_titok),
        "kerettel visszaállított méretnél sem maradhat a nem törölhető EXIF bélyegkép"
    );
    assert!(
        !tartalmazza(&ki, xmp_titok),
        "kerettel visszaállított méretnél sem maradhat a nem vágható XMP bélyegkép"
    );
    Ok(())
}

#[test]
fn tdd862_1b_kiegyenesites_vagas_nelkul_is_torli_a_nem_vaghato_belyegkepet() -> Result<(), String> {
    let tar = Tar::uj("kiegyenesites-vagott")?;
    kep(&tar.f("alap.jpg"), 640, 480)?;
    let exif_titok = b"EXIF_TILT_TITOK_862";
    let xmp_titok = b"XMP_TILT_TITOK_862";
    for nev in ["dontott.jpg", "nulla.jpg"] {
        fs::write(
            tar.f(nev),
            szegmensekkel(
                &bajtok(&tar.f("alap.jpg"))?,
                &[nem_torolheto_exif(exif_titok), nem_vaghato_xmp(xmp_titok)],
            ),
        )
        .map_err(|e| e.to_string())?;
    }
    fs::write(
        tar.f(".picasa.ini"),
        "[dontott.jpg]\nfilters=tilt=1,0.5,0;\n[nulla.jpg]\nfilters=tilt=1,0,0;\n",
    )
    .map_err(|e| e.to_string())?;

    let j = exportal(
        &[
            Elem {
                forras: tar.f("dontott.jpg"),
                taken_at_override: None,
            },
            Elem {
                forras: tar.f("nulla.jpg"),
                taken_at_override: None,
            },
        ],
        &tar.cel(),
        &Beallitasok::default(),
    );
    assert!(j.hibas.is_empty(), "{:?}", j.okok);
    let ki_dontott = bajtok(&tar.cel().join("dontott.jpg"))?;
    assert!(
        !tartalmazza(&ki_dontott, exif_titok),
        "kiegyenesítésnél a nem törölhető EXIF bélyegkép nem maradhat"
    );
    assert!(
        !tartalmazza(&ki_dontott, xmp_titok),
        "kiegyenesítésnél a nem vágható XMP bélyegkép nem maradhat"
    );
    let ki_nulla = bajtok(&tar.cel().join("nulla.jpg"))?;
    assert!(
        tartalmazza(&ki_nulla, xmp_titok),
        "0 fokos kiegyenesítés nem vág, a nem vágható XMP megmaradhat"
    );
    Ok(())
}

#[test]
fn tdd862_2_ifd2_belyegkepek_torlese_es_megmarado_ifd0_vedelme() -> Result<(), String> {
    let tar = Tar::uj("ifd2")?;
    kep(&tar.f("alap.jpg"), 640, 480)?;
    let titok1 = b"IFD1_THUMB_862";
    let titok2 = b"IFD2_THUMB_862_TITOK";
    // IFD0 @ 8 (3 entries = 42 -> 50), Make @ 50 (8 bytes -> 58), IFD1 @ 58 (2 entries = 30 -> 88),
    // IFD2 @ 88 (2 entries = 30 -> 118), titok1 @ 118 (14 -> 132), titok2 @ 132
    let ifd0_h = 8usize;
    let make_off = 8 + 2 + 3 * 12 + 4; // 50
    let ifd1_h = make_off + 8; // 58
    let ifd2_h = ifd1_h + 2 + 2 * 12 + 4; // 88
    let t1_off = ifd2_h + 2 + 2 * 12 + 4; // 118
    let t2_off = t1_off + titok1.len(); // 132
    let tiff_ket_ifd = [
        b"II*\0".as_slice(),
        &(ifd0_h as u32).to_le_bytes(),
        &tabla(
            &[
                (0x010F, 2, 7, make_off as u32),
                (0x0112, 3, 1, 6),
                (0x0132, 2, 4, u32::from_le_bytes(*b"202\0")),
            ],
            ifd1_h as u32,
        ),
        b"Kamera\0\0",
        &tabla(
            &[
                (0x0201, 4, 1, t1_off as u32),
                (0x0202, 4, 1, titok1.len() as u32),
            ],
            ifd2_h as u32,
        ),
        &tabla(
            &[
                (0x0201, 4, 1, t2_off as u32),
                (0x0202, 4, 1, titok2.len() as u32),
            ],
            0,
        ),
        titok1,
        titok2,
    ]
    .concat();
    let exif1 = szegmens(0xE1, &[b"Exif\0\0".as_slice(), &tiff_ket_ifd].concat());

    // Második EXIF-szegmensben IFD2 csíkos előnézettel (0x0111/0x0117)
    let masodik_titok = b"MASODIK_IFD2_STRIP_862";
    let tiff_masodik = [
        b"II*\0\x08\0\0\0".as_slice(),
        &tabla(&[(0x010F, 2, 6, 38), (0x0112, 3, 1, 6)], 44),
        b"Masik\0",
        &tabla(&[(0x0201, 4, 1, 104), (0x0202, 4, 1, 4)], 74),
        &tabla(
            &[
                (0x0111, 4, 1, 108),
                (0x0117, 4, 1, masodik_titok.len() as u32),
            ],
            0,
        ),
        b"ELS1",
        masodik_titok,
    ]
    .concat();
    let exif2 = szegmens(0xE1, &[b"Exif\0\0".as_slice(), &tiff_masodik].concat());

    fs::write(
        tar.f("ifd2.jpg"),
        szegmensekkel(
            &bajtok(&tar.f("alap.jpg"))?,
            &[exif1.clone(), exif2.clone()],
        ),
    )
    .map_err(|e| e.to_string())?;
    let j = exportal(
        &[Elem {
            forras: tar.f("ifd2.jpg"),
            taken_at_override: None,
        }],
        &tar.cel(),
        &merettel(200),
    );
    assert!(j.hibas.is_empty(), "{:?}", j.okok);
    let ki = bajtok(&tar.cel().join("ifd2.jpg"))?;
    assert!(!tartalmazza(&ki, titok1), "IFD1 bélyegképe bent maradt");
    assert!(!tartalmazza(&ki, titok2), "IFD2 bélyegképe bent maradt");
    assert!(
        !tartalmazza(&ki, masodik_titok),
        "második EXIF IFD2 bélyegképe bent maradt"
    );
    assert!(tartalmazza(&ki, b"Kamera"), "az IFD0 Make mező elveszett");
    assert!(
        tartalmazza(&ki, b"Masik"),
        "a második EXIF Make mező elveszett"
    );

    // Vágott képnél az átfedő IFD2 miatt a hibás EXIF kimarad; a blokkon kívülre mutató IFD2 nem
    // tábla, ott csak az IFD1 bélyegképe tűnik el
    let atfedo_ifd2 = [
        b"II*\0\x08\0\0\0".as_slice(),
        &tabla(&[(0x010E, 2, titok2.len() as u32, 90)], 26),
        &tabla(&[(0x0201, 4, 1, 86), (0x0202, 4, 1, 4)], 56),
        &tabla(
            &[(0x0201, 4, 1, 90), (0x0202, 4, 1, titok2.len() as u32)],
            0,
        ),
        b"ELS1",
        titok2,
    ]
    .concat();
    let rossz_ifd2 = [
        b"II*\0\x08\0\0\0".as_slice(),
        &tabla(&[(0x010E, 2, titok2.len() as u32, 60)], 26),
        &tabla(&[(0x0201, 4, 1, 56), (0x0202, 4, 1, 4)], 0x7FFF_FFF0),
        b"ELS1",
        titok2,
    ]
    .concat();
    fs::write(
        tar.f(".picasa.ini"),
        "[atfedo.jpg]\ncrop=rect64(000000008000ffff)\nfilters=crop64=1,000000008000ffff;\n\
         [rossz.jpg]\ncrop=rect64(000000008000ffff)\nfilters=crop64=1,000000008000ffff;\n",
    )
    .map_err(|e| e.to_string())?;
    for (nev, tiff) in [("atfedo.jpg", atfedo_ifd2), ("rossz.jpg", rossz_ifd2)] {
        let seg = szegmens(0xE1, &[b"Exif\0\0".as_slice(), &tiff].concat());
        fs::write(
            tar.f(nev),
            szegmensekkel(&bajtok(&tar.f("alap.jpg"))?, &[seg]),
        )
        .map_err(|e| e.to_string())?;
        let cel = tar.0.join(format!("cel-{nev}"));
        let j = exportal(
            &[Elem {
                forras: tar.f(nev),
                taken_at_override: None,
            }],
            &cel,
            &merettel(200),
        );
        assert!(j.hibas.is_empty(), "{:?}", j.okok);
        let ki = bajtok(&cel.join(nev))?;
        assert!(
            !tartalmazza(&ki, b"ELS1"),
            "{nev}: az IFD1 bélyegképe bent maradt"
        );
        // a blokkon kívülre mutató IFD2 mögött nincs mit elrejteni: a leírás mező megmarad
        assert_eq!(tartalmazza(&ki, titok2), nev == "rossz.jpg", "{nev}");
    }
    Ok(())
}

#[test]
fn tdd862_3a_xmp_alapertelmezett_gimg_nevter_es_idegen_nevter_megorzese() -> Result<(), String> {
    let tar = Tar::uj("xmp-gimg-default")?;
    kep(&tar.f("alap.jpg"), 640, 480)?;
    let elso = concat!(
        "<x:xmpmeta xmlns:x=\"adobe:ns:meta/\">",
        "<rdf:RDF xmlns:rdf=\"http://www.w3.org/1999/02/22-rdf-syntax-ns#\">",
        "<rdf:Description rdf:about=\"\" xmlns:dc=\"http://purl.org/dc/elements/1.1/\">",
        "<dc:subject><rdf:Bag><rdf:li>utazas</rdf:li></rdf:Bag></dc:subject>",
        "<Thumbnails xmlns=\"http://ns.adobe.com/xap/1.0/\">",
        "<image xmlns=\"http://ns.adobe.com/xap/1.0/g/img/\">GIMG_DEFAULT_1</image>",
        "</Thumbnails>",
        "<Thumbnails xmlns=\"urn:masik\">MARAD_IDEGEN_THUMB</Thumbnails>",
        "</rdf:Description></rdf:RDF></x:xmpmeta>"
    );
    // Második XMP-szegmens, közvetlenül a bélyegképszűrés ágára jut
    let masodik = concat!(
        "<rdf:RDF xmlns:rdf=\"http://www.w3.org/1999/02/22-rdf-syntax-ns#\">",
        "<rdf:Description rdf:about=\"\">",
        "<Wrapper><image xmlns=\"http://ns.adobe.com/xap/1.0/g/img/\">GIMG_DEFAULT_2</image></Wrapper>",
        "<image xmlns=\"urn:masik\">MARAD_IDEGEN_IMAGE</image>",
        "</rdf:Description></rdf:RDF>"
    );
    let xmp_id = b"http://ns.adobe.com/xap/1.0/\0";
    fs::write(
        tar.f("gimg.jpg"),
        szegmensekkel(
            &bajtok(&tar.f("alap.jpg"))?,
            &[
                szegmens(0xE1, &[xmp_id.as_slice(), elso.as_bytes()].concat()),
                szegmens(0xE1, &[xmp_id.as_slice(), masodik.as_bytes()].concat()),
            ],
        ),
    )
    .map_err(|e| e.to_string())?;

    let j = exportal(
        &[Elem {
            forras: tar.f("gimg.jpg"),
            taken_at_override: None,
        }],
        &tar.cel(),
        &merettel(200),
    );
    assert!(j.hibas.is_empty(), "{:?}", j.okok);
    let ki = bajtok(&tar.cel().join("gimg.jpg"))?;
    assert!(!tartalmazza(&ki, b"GIMG_DEFAULT_1"));
    assert!(!tartalmazza(&ki, b"GIMG_DEFAULT_2"));
    assert!(tartalmazza(&ki, b"utazas"));
    assert!(tartalmazza(&ki, b"MARAD_IDEGEN_THUMB"));
    assert!(tartalmazza(&ki, b"MARAD_IDEGEN_IMAGE"));
    Ok(())
}

#[test]
fn tdd862_3b_kimarado_kiterjesztett_xmp_has_extended_torlese_kisbetuvel_is() -> Result<(), String> {
    let tar = Tar::uj("ext-has-del")?;
    kep(&tar.f("alap.jpg"), 640, 480)?;
    fs::write(
        tar.f(".picasa.ini"),
        "[torolt_attr.jpg]\ncrop=rect64(000000008000ffff)\nfilters=crop64=1,000000008000ffff;\n\
         [torolt_elem.jpg]\ncrop=rect64(000000008000ffff)\nfilters=crop64=1,000000008000ffff;\n\
         [friss_kis.jpg]\ncrop=rect64(000000008000ffff)\nfilters=crop64=1,000000008000ffff;\n",
    )
    .map_err(|e| e.to_string())?;

    let xmp_id = b"http://ns.adobe.com/xap/1.0/\0";
    let ext_id = b"http://ns.adobe.com/xmp/extension/\0";
    let guid_lower = "0123456789abcdef0123456789abcdef";
    let guid_upper = "0123456789ABCDEF0123456789ABCDEF";

    // 1) Kimaradó (csonka/nem vágható) kiterjesztett XMP kisbetűs HasExtendedXMP attribútummal
    let std_attr = format!(
        "<x:xmpmeta xmlns:x=\"adobe:ns:meta/\"><rdf:RDF xmlns:rdf=\"http://www.w3.org/1999/02/22-rdf-syntax-ns#\">\
         <rdf:Description rdf:about=\"\" xmlns:xmp=\"http://ns.adobe.com/xap/1.0/\" \
         xmlns:xmpNote=\"http://ns.adobe.com/xmp/note/\" xmlns:dc=\"http://purl.org/dc/elements/1.1/\" \
         xmpNote:HasExtendedXMP=\"{guid_lower}\">\
         <dc:subject><rdf:Bag><rdf:li>utazas</rdf:li></rdf:Bag></dc:subject>\
         </rdf:Description></rdf:RDF></x:xmpmeta>"
    );
    let csonka_ext = b"<x:xmpmeta xmlns:x=\"adobe:ns:meta/\"><xmp:Thumbnails>EXT_TITOK_862";
    let mut ext_torzs = ext_id.to_vec();
    ext_torzs.extend_from_slice(guid_upper.as_bytes());
    ext_torzs.extend_from_slice(&(csonka_ext.len() as u32).to_be_bytes());
    ext_torzs.extend_from_slice(&0u32.to_be_bytes());
    ext_torzs.extend_from_slice(csonka_ext);
    fs::write(
        tar.f("torolt_attr.jpg"),
        szegmensekkel(
            &bajtok(&tar.f("alap.jpg"))?,
            &[
                szegmens(0xE1, &[xmp_id.as_slice(), std_attr.as_bytes()].concat()),
                szegmens(0xE1, &ext_torzs),
            ],
        ),
    )
    .map_err(|e| e.to_string())?;

    // 2) Elem alakú HasExtendedXMP egyedi előtaggal, hiányzó darab miatt kimaradó kiterjesztett XMP-vel
    let std_elem = format!(
        "<x:xmpmeta xmlns:x=\"adobe:ns:meta/\"><rdf:RDF xmlns:rdf=\"http://www.w3.org/1999/02/22-rdf-syntax-ns#\">\
         <rdf:Description rdf:about=\"\" xmlns:note=\"http://ns.adobe.com/xmp/note/\" \
         xmlns:dc=\"http://purl.org/dc/elements/1.1/\">\
         <note:HasExtendedXMP>{guid_lower}</note:HasExtendedXMP>\
         <dc:subject><rdf:Bag><rdf:li>hegyek</rdf:li></rdf:Bag></dc:subject>\
         </rdf:Description></rdf:RDF></x:xmpmeta>"
    );
    let mut hianyos_ext = ext_id.to_vec();
    hianyos_ext.extend_from_slice(guid_lower.as_bytes());
    hianyos_ext.extend_from_slice(&100u32.to_be_bytes());
    hianyos_ext.extend_from_slice(&0u32.to_be_bytes());
    hianyos_ext.extend_from_slice(b"<x:xmpmeta>EXT_HIANYOS</x:xmpmeta>");
    fs::write(
        tar.f("torolt_elem.jpg"),
        szegmensekkel(
            &bajtok(&tar.f("alap.jpg"))?,
            &[
                szegmens(0xE1, &[xmp_id.as_slice(), std_elem.as_bytes()].concat()),
                szegmens(0xE1, &hianyos_ext),
            ],
        ),
    )
    .map_err(|e| e.to_string())?;

    // 3) Átírt kiterjesztett XMP, ahol a standard XMP-ben kisbetűs volt a régi GUID
    let ext_xml = "<x:xmpmeta xmlns:x=\"adobe:ns:meta/\"><rdf:RDF xmlns:rdf=\"http://www.w3.org/1999/02/22-rdf-syntax-ns#\">\
         <rdf:Description rdf:about=\"\" xmlns:xmp=\"http://ns.adobe.com/xap/1.0/\" xmlns:dc=\"http://purl.org/dc/elements/1.1/\">\
         <dc:subject><rdf:Bag><rdf:li>balaton</rdf:li></rdf:Bag></dc:subject>\
         <xmp:Thumbnails>KISBETU_THUMB</xmp:Thumbnails></rdf:Description></rdf:RDF></x:xmpmeta>";
    let mut jo_ext = ext_id.to_vec();
    jo_ext.extend_from_slice(guid_upper.as_bytes());
    jo_ext.extend_from_slice(&(ext_xml.len() as u32).to_be_bytes());
    jo_ext.extend_from_slice(&0u32.to_be_bytes());
    jo_ext.extend_from_slice(ext_xml.as_bytes());
    fs::write(
        tar.f("friss_kis.jpg"),
        szegmensekkel(
            &bajtok(&tar.f("alap.jpg"))?,
            &[
                szegmens(0xE1, &[xmp_id.as_slice(), std_attr.as_bytes()].concat()),
                szegmens(0xE1, &jo_ext),
            ],
        ),
    )
    .map_err(|e| e.to_string())?;

    let j = exportal(
        &[
            Elem {
                forras: tar.f("torolt_attr.jpg"),
                taken_at_override: None,
            },
            Elem {
                forras: tar.f("torolt_elem.jpg"),
                taken_at_override: None,
            },
            Elem {
                forras: tar.f("friss_kis.jpg"),
                taken_at_override: None,
            },
        ],
        &tar.cel(),
        &merettel(200),
    );
    assert!(j.hibas.is_empty(), "{:?}", j.okok);

    let ki_attr = bajtok(&tar.cel().join("torolt_attr.jpg"))?;
    let xmp_attr = xmp_szegmens_a_kimenetbol(&ki_attr).ok_or("nincs standard XMP")?;
    assert!(!xmp_attr.contains("HasExtendedXMP"), "{xmp_attr}");
    assert!(xmp_attr.contains("utazas"), "{xmp_attr}");
    assert!(!tartalmazza(&ki_attr, b"EXT_TITOK_862"));

    let ki_elem = bajtok(&tar.cel().join("torolt_elem.jpg"))?;
    let xmp_elem = xmp_szegmens_a_kimenetbol(&ki_elem).ok_or("nincs standard XMP")?;
    assert!(!xmp_elem.contains("HasExtendedXMP"), "{xmp_elem}");
    assert!(xmp_elem.contains("hegyek"), "{xmp_elem}");
    assert!(!tartalmazza(&ki_elem, b"EXT_HIANYOS"));

    let ki_friss = bajtok(&tar.cel().join("friss_kis.jpg"))?;
    let xmp_friss = xmp_szegmens_a_kimenetbol(&ki_friss).ok_or("nincs standard XMP")?;
    assert!(
        !xmp_friss.contains(guid_lower),
        "maradt a régi kisbetűs GUID: {xmp_friss}"
    );
    assert!(xmp_friss.contains("HasExtendedXMP=\""), "{xmp_friss}");
    assert!(!tartalmazza(&ki_friss, b"KISBETU_THUMB"));
    Ok(())
}

#[test]
fn tdd862_3c_megjegyzes_es_cdata_minta_nem_belyegkep() -> Result<(), String> {
    let tar = Tar::uj("xmp-comment-cdata")?;
    kep(&tar.f("alap.jpg"), 640, 480)?;
    fs::write(
        tar.f(".picasa.ini"),
        "[vagott.jpg]\ncrop=rect64(000000008000ffff)\nfilters=crop64=1,000000008000ffff;\n",
    )
    .map_err(|e| e.to_string())?;
    let xmp_id = b"http://ns.adobe.com/xap/1.0/\0";
    // Második XMP-ként közvetlenül a bélyegképszűrés elemzőjén megy át, benne csonkának látszó
    // megjegyzés-minta ÉS CDATA-minta, de igazi bélyegkép nincs!
    let xmp_elso = "<x:xmpmeta xmlns:x=\"adobe:ns:meta/\"><rdf:RDF xmlns:rdf=\"http://www.w3.org/1999/02/22-rdf-syntax-ns#\"><rdf:Description rdf:about=\"\"/></rdf:RDF></x:xmpmeta>";
    let xmp_masodik = concat!(
        "<rdf:RDF xmlns:rdf=\"http://www.w3.org/1999/02/22-rdf-syntax-ns#\" ",
        "xmlns:xmp=\"http://ns.adobe.com/xap/1.0/\" ",
        "xmlns:xmpGImg=\"http://ns.adobe.com/xap/1.0/g/img/\" ",
        "xmlns:dc=\"http://purl.org/dc/elements/1.1/\">",
        "<rdf:Description rdf:about=\"\">",
        "<!-- <xmp:Thumbnails><xmpGImg:image>MEGJEGYZES_MINTA_862 -->",
        "<dc:description><![CDATA[<xmp:Thumbnails><xmpGImg:image>CDATA_MINTA_862</xmpGImg:image></xmp:Thumbnails>]]></dc:description>",
        "</rdf:Description></rdf:RDF>"
    );
    let blokkok = [
        szegmens(0xE1, &[xmp_id.as_slice(), xmp_elso.as_bytes()].concat()),
        szegmens(0xE1, &[xmp_id.as_slice(), xmp_masodik.as_bytes()].concat()),
    ];
    fs::write(
        tar.f("egesz.jpg"),
        szegmensekkel(&bajtok(&tar.f("alap.jpg"))?, &blokkok),
    )
    .map_err(|e| e.to_string())?;
    fs::write(
        tar.f("vagott.jpg"),
        szegmensekkel(&bajtok(&tar.f("alap.jpg"))?, &blokkok),
    )
    .map_err(|e| e.to_string())?;

    let j = exportal(
        &[
            Elem {
                forras: tar.f("egesz.jpg"),
                taken_at_override: None,
            },
            Elem {
                forras: tar.f("vagott.jpg"),
                taken_at_override: None,
            },
        ],
        &tar.cel(),
        &merettel(200),
    );
    assert!(j.hibas.is_empty(), "{:?}", j.okok);
    for nev in ["egesz.jpg", "vagott.jpg"] {
        let ki = bajtok(&tar.cel().join(nev))?;
        assert!(
            tartalmazza(&ki, xmp_masodik.as_bytes()),
            "{nev}: a megjegyzés és CDATA mintája miatt megváltozott vagy kimaradt az XMP"
        );
    }
    Ok(())
}

#[test]
fn tdd862_4_picasapy_altal_megorzott_xmp_es_app13_osszevetes() -> Result<(), String> {
    let tar = Tar::uj("picasapy-xmp-app13")?;
    kep(&tar.f("alap.jpg"), 640, 480)?;
    let xmp_id = b"http://ns.adobe.com/xap/1.0/\0";
    // A PicasaPy export_metadata.py által megőrzött elemek + nálunk kihagyott bélyegkép-elemek
    let xmp = concat!(
        "<x:xmpmeta xmlns:x=\"adobe:ns:meta/\">",
        "<rdf:RDF xmlns:rdf=\"http://www.w3.org/1999/02/22-rdf-syntax-ns#\">",
        "<rdf:Description rdf:about=\"\" ",
        "xmlns:xmp=\"http://ns.adobe.com/xap/1.0/\" ",
        "xmlns:xmpGImg=\"http://ns.adobe.com/xap/1.0/g/img/\" ",
        "xmlns:exif=\"http://ns.adobe.com/exif/1.0/\" ",
        "xmlns:dc=\"http://purl.org/dc/elements/1.1/\" ",
        "xmlns:photoshop=\"http://ns.adobe.com/photoshop/1.0/\" ",
        "xmp:ModifyDate=\"2020-01-02T03:04:05+01:00\" ",
        "exif:PixelXDimension=\"640\" ",
        "exif:DateTimeOriginal=\"2020:01:02 03:04:05\" ",
        "photoshop:Headline=\"Nyari nap\">",
        "<exif:DateTimeDigitized>2020:01:02 03:04:06</exif:DateTimeDigitized>",
        "<dc:subject><rdf:Bag><rdf:li>utazas</rdf:li></rdf:Bag></dc:subject>",
        "<dc:description><![CDATA[<xmp:Thumbnails>CDATA_MARAD</xmp:Thumbnails>]]></dc:description>",
        "<xmp:Thumbnails><rdf:Alt><rdf:li rdf:parseType=\"Resource\"><xmpGImg:image>XMP_THUMB_862</xmpGImg:image></rdf:li></rdf:Alt></xmp:Thumbnails>",
        "</rdf:Description></rdf:RDF></x:xmpmeta>"
    );
    // Második XMP: egyszerre tartalmaz valódi XMP-bélyegképet és idegen <Thumbnails>-t
    let xmp2 = concat!(
        "<rdf:RDF xmlns:rdf=\"http://www.w3.org/1999/02/22-rdf-syntax-ns#\">",
        "<rdf:Description rdf:about=\"\">",
        "<Thumbnails xmlns=\"http://ns.adobe.com/xap/1.0/\">XMP2_THUMB_862</Thumbnails>",
        "<Thumbnails xmlns=\"urn:masik\">IDEGEN_THUMB_MARAD_862</Thumbnails>",
        "</rdf:Description></rdf:RDF>"
    );

    // APP13: IPTC (0x0404), ResolutionInfo (0x03ED), Digest (0x0425) + 0x0409 / 0x040C bélyegképek
    let iptc = b"\x1c\x02\x78\x00\x0aFelirat862";
    let res = b"\x00\x48\x00\x00\x00\x01\x00\x02\x00\x48\x00\x00\x00\x01\x00\x02";
    let md5_res = b"0123456789ABCDEF";
    let mut ps_torzs = b"Photoshop 3.0\0".to_vec();
    let mut ps_vart_torzs = b"Photoshop 3.0\0".to_vec();
    for (kod, adat, megtart) in [
        (0x03EDu16, res.as_slice(), true),
        (0x0409u16, b"PS_THUMB_0409_862".as_slice(), false),
        (0x0404u16, iptc.as_slice(), true),
        (0x040Cu16, b"PS_THUMB_040C_862".as_slice(), false),
        (0x0425u16, md5_res.as_slice(), true),
    ] {
        let mut blokk = Vec::new();
        blokk.extend_from_slice(b"8BIM");
        blokk.extend_from_slice(&kod.to_be_bytes());
        blokk.extend_from_slice(&[0, 0]);
        blokk.extend_from_slice(&(adat.len() as u32).to_be_bytes());
        blokk.extend_from_slice(adat);
        if adat.len() % 2 == 1 {
            blokk.push(0);
        }
        ps_torzs.extend_from_slice(&blokk);
        if megtart {
            ps_vart_torzs.extend_from_slice(&blokk);
        }
    }
    let egyeb_app13 = szegmens(0xED, b"OtherApp13\0MARAD_APP13");

    fs::write(
        tar.f("teljes.jpg"),
        szegmensekkel(
            &bajtok(&tar.f("alap.jpg"))?,
            &[
                szegmens(0xE1, &[xmp_id.as_slice(), xmp.as_bytes()].concat()),
                szegmens(0xE1, &[xmp_id.as_slice(), xmp2.as_bytes()].concat()),
                szegmens(0xED, &ps_torzs),
                egyeb_app13.clone(),
            ],
        ),
    )
    .map_err(|e| e.to_string())?;

    let j = exportal(
        &[Elem {
            forras: tar.f("teljes.jpg"),
            taken_at_override: None,
        }],
        &tar.cel(),
        &merettel(200),
    );
    assert!(j.hibas.is_empty(), "{:?}", j.okok);
    let ki = bajtok(&tar.cel().join("teljes.jpg"))?;

    // Kihagyott bélyegképek és exif:PixelXDimension
    assert!(!tartalmazza(&ki, b"XMP_THUMB_862"));
    assert!(!tartalmazza(&ki, b"XMP2_THUMB_862"));
    assert!(!tartalmazza(&ki, b"PS_THUMB_0409_862"));
    assert!(!tartalmazza(&ki, b"PS_THUMB_040C_862"));

    // PicasaPy által megőrzött XMP-részek nálunk is pontosan megvannak
    let props = super::merce::xmp_tulajdonsagok(&ki)?;
    assert_eq!(
        props
            .get("http://ns.adobe.com/photoshop/1.0/ Headline")
            .map(String::as_str),
        Some("Nyari nap")
    );
    assert_eq!(
        props
            .get("http://ns.adobe.com/exif/1.0/ DateTimeOriginal")
            .map(String::as_str),
        Some("2020:01:02 03:04:05")
    );
    assert_eq!(
        props
            .get("http://ns.adobe.com/exif/1.0/ DateTimeDigitized")
            .map(String::as_str),
        Some("2020:01:02 03:04:06")
    );
    assert_eq!(
        props
            .get("http://purl.org/dc/elements/1.1/ subject")
            .map(String::as_str),
        Some("utazas")
    );
    assert!(!props.contains_key("http://ns.adobe.com/exif/1.0/ PixelXDimension"));
    assert!(tartalmazza(&ki, b"CDATA_MARAD"));
    assert!(
        tartalmazza(&ki, b"IDEGEN_THUMB_MARAD_862"),
        "az XMP névtérbéli Thumbnails mellett az idegen névterű Thumbnails is maradjon meg"
    );

    // PicasaPy által megőrzött APP13-részek bájtra egyeznek a bélyegképek kivételével
    let app13_szegmensek: Vec<&[u8]> = super::metaadat::szegmensek(&ki)
        .into_iter()
        .filter(|(m, _)| *m == 0xED)
        .map(|(_, s)| s)
        .collect();
    assert_eq!(
        app13_szegmensek,
        vec![
            szegmens(0xED, &ps_vart_torzs).as_slice(),
            egyeb_app13.as_slice()
        ]
    );
    Ok(())
}

#[test]
fn tdd862_5a_felveteli_ido_tomor_iso_alakjai() -> Result<(), String> {
    for (bemenet, vart) in [
        ("20241112", "2024:11:12 00:00:00"),
        ("20241112T131415", "2024:11:12 13:14:15"),
        ("20241112T1314", "2024:11:12 13:14:00"),
        ("20241112T13", "2024:11:12 13:00:00"),
        ("20241112T131415Z", "2024:11:12 13:14:15"),
        ("20241112T131415.987654+02:00", "2024:11:12 13:14:15"),
        ("2024-11-12T131415-0500", "2024:11:12 13:14:15"),
        ("20241112 13:14:15+01", "2024:11:12 13:14:15"),
    ] {
        assert_eq!(
            super::super::exif_feluliras_datum(bemenet),
            Ok(vart.to_owned()),
            "{bemenet}"
        );
    }
    for hibas in ["20241112T13:1415", "20241301T000000", "20241112T250000"] {
        assert!(
            super::super::exif_feluliras_datum(hibas).is_err(),
            "{hibas}: hibásnak kell lennie"
        );
    }

    // Exportban is íródjon be a tömör alak
    let tar = Tar::uj("tomor-iso")?;
    kep(&tar.f("kep.jpg"), 64, 48)?;
    let j = exportal(
        &[Elem {
            forras: tar.f("kep.jpg"),
            taken_at_override: Some("20241112T131415+0200".to_owned()),
        }],
        &tar.cel(),
        &Beallitasok::default(),
    );
    assert!(j.hibas.is_empty(), "{:?}", j.okok);
    let ki = bajtok(&tar.cel().join("kep.jpg"))?;
    let exif = exif_szegmens_a_kimenetbol(&ki).ok_or("nincs EXIF")?;
    assert!(tartalmazza(&exif, b"2024:11:12 13:14:15\0"));
    Ok(())
}

#[test]
fn tdd862_5b_tzif_zaro_szabalysor_elemzese() {
    let tzif_epites = |atmenetek: &[(i64, u8)], tipusok: &[(i32, u8)], zaro: &[u8]| {
        let mut buf = Vec::new();
        buf.extend_from_slice(b"TZif2");
        buf.resize(44, 0);
        buf.extend_from_slice(b"TZif2");
        buf.resize(buf.len() + 15, 0);
        for cnt in [0u32, 0, 0, atmenetek.len() as u32, tipusok.len() as u32, 1] {
            buf.extend_from_slice(&cnt.to_be_bytes());
        }
        for &(ido, _) in atmenetek {
            buf.extend_from_slice(&ido.to_be_bytes());
        }
        for &(_, t) in atmenetek {
            buf.push(t);
        }
        for &(elt, dst) in tipusok {
            buf.extend_from_slice(&elt.to_be_bytes());
            buf.extend_from_slice(&[dst, 0]);
        }
        buf.push(0);
        buf.extend_from_slice(zaro);
        buf
    };

    // 1) Karcsúsított TZif: az utolsó átmenet 2023-ban (+3600), utána a záró szabálysor dönt
    // CET-1CEST,M3.5.0,M10.5.0/3 -> 2025. márc. 30. 01:00 UTC (+7200), okt. 26. 01:00 UTC (+3600)
    let budapest = tzif_epites(
        &[(1_698_541_200, 0)],
        &[(3_600, 0), (7_200, 1)],
        b"\nCET-1CEST,M3.5.0,M10.5.0/3\n",
    );
    assert_eq!(
        super::metaadat::tzif_eltolas_proba(&budapest, 1_743_296_399), // 2025-03-30 00:59:59Z
        Some(3_600)
    );
    assert_eq!(
        super::metaadat::tzif_eltolas_proba(&budapest, 1_743_296_400), // 2025-03-30 01:00:00Z
        Some(7_200)
    );
    assert_eq!(
        super::metaadat::tzif_eltolas_proba(&budapest, 1_761_440_399), // 2025-10-26 00:59:59Z
        Some(7_200)
    );
    assert_eq!(
        super::metaadat::tzif_eltolas_proba(&budapest, 1_761_440_400), // 2025-10-26 01:00:00Z
        Some(3_600)
    );

    // 2) Átmenet nélküli TZif, csak záró szabálysor (EST5EDT,M3.2.0,M11.1.0)
    let ny = tzif_epites(&[], &[(-18_000, 0)], b"\nEST5EDT,M3.2.0,M11.1.0\n");
    assert_eq!(
        super::metaadat::tzif_eltolas_proba(&ny, 1_736_942_400), // 2025-01-15 12:00:00Z
        Some(-18_000)
    );
    assert_eq!(
        super::metaadat::tzif_eltolas_proba(&ny, 1_752_580_800), // 2025-07-15 12:00:00Z
        Some(-14_400)
    );

    // 3) Déli félteke (AEST-10AEDT,M10.1.0,M4.1.0/3) és fix nyári idő nélküli szabály (<+0530>-5:30)
    let sydney = tzif_epites(&[], &[(36_000, 0)], b"\nAEST-10AEDT,M10.1.0,M4.1.0/3\n");
    assert_eq!(
        super::metaadat::tzif_eltolas_proba(&sydney, 1_736_942_400), // Jan: AEDT (+11h)
        Some(39_600)
    );
    assert_eq!(
        super::metaadat::tzif_eltolas_proba(&sydney, 1_752_580_800), // Jul: AEST (+10h)
        Some(36_000)
    );
    let india = tzif_epites(&[], &[(0, 0)], b"\n<+0530>-5:30\n");
    assert_eq!(
        super::metaadat::tzif_eltolas_proba(&india, 1_752_580_800),
        Some(19_800)
    );
}
