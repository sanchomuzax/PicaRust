//! A #787 átvételi leletének próbái: a bélyegkép dekódolt képpontjai, a nem frissíthető XMP és a
//! hibás Photoshop-blokk bélyegképe, a nem vágható és az idegen névterű XMP megőrzése, az
//! importálás változatlan másolata.

use super::merce::{atlagos_elteres, belyegkep_bajtok, dekodol};
use super::*;

const TITOK: &[u8] = b"BELYEGKEP_TITOK_787";
const XMP_AZONOSITO: &[u8] = b"http://ns.adobe.com/xap/1.0/\0";
const MAX_XMP_CSOMAG: usize = 0xFFFF - 2 - 29;
const KULCSSZO: &str = "<dc:subject><rdf:Bag><rdf:li>utazas</rdf:li></rdf:Bag></dc:subject>";
const RDF_KEZDET: &str = concat!(
    "<rdf:RDF xmlns:rdf=\"http://www.w3.org/1999/02/22-rdf-syntax-ns#\">",
    "<rdf:Description rdf:about=\"\" xmlns:xmp=\"http://ns.adobe.com/xap/1.0/\" ",
    "xmlns:xmpGImg=\"http://ns.adobe.com/xap/1.0/g/img/\" ",
    "xmlns:dc=\"http://purl.org/dc/elements/1.1/\">"
);
const RDF_VEG: &str = "</rdf:Description></rdf:RDF>";
const META_KEZDET: &str = "<x:xmpmeta xmlns:x=\"adobe:ns:meta/\">";
const META_VEG: &str = "</x:xmpmeta>";
const BELYEGKEPEK: &str = concat!(
    "<xmp:Thumbnails><rdf:Alt><rdf:li rdf:parseType=\"Resource\">",
    "<xmpGImg:image>BELYEGKEP_TITOK_787</xmpGImg:image>",
    "</rdf:li></rdf:Alt></xmp:Thumbnails>"
);

fn tartalmazza(bajtok: &[u8], minta: &[u8]) -> bool {
    bajtok.windows(minta.len()).any(|w| w == minta)
}

/// A forrás a megadott blokkokkal, az újrakódoló export kimenete.
fn exportalt(tar: &Tar, nev: &str, blokkok: &[Vec<u8>]) -> Result<Vec<u8>, String> {
    kep(&tar.f("alap.jpg"), 640, 480)?;
    let forras = tar.f(nev);
    fs::write(
        &forras,
        szegmensekkel(&bajtok(&tar.f("alap.jpg"))?, blokkok),
    )
    .map_err(|e| e.to_string())?;
    let j = exportal(
        &[Elem {
            forras,
            taken_at_override: None,
        }],
        &tar.cel(),
        &merettel(200),
    );
    assert!(j.hibas.is_empty(), "{:?}", j.okok);
    bajtok(&tar.cel().join(nev))
}

fn xmp_blokk(csomag: &[u8]) -> Vec<u8> {
    szegmens(0xE1, &[XMP_AZONOSITO, csomag].concat())
}

/// Telítetlen színű negyedek finom sakktáblával: a felcserélt Cb/Cr, a hibás DCT vagy
/// AC-kódolás a dekódolt képpontokon látszik.
fn szines_kep() -> RgbImage {
    RgbImage::from_fn(480, 360, |x, y| {
        let alap: [u8; 3] = match (x < 240, y < 180) {
            (true, true) => [200, 40, 40],
            (false, true) => [40, 180, 60],
            (true, false) => [40, 60, 200],
            (false, false) => [210, 200, 50],
        };
        let hullam = u8::from((x / 12 + y / 12) % 2 == 1) * 30;
        image::Rgb(alap.map(|c| c - 15 + hullam))
    })
}

fn teruleti_atlag(kep: &RgbImage, x0: u32, y0: u32) -> [f64; 3] {
    let mut ossz = [0.0; 3];
    for y in y0..y0 + 24 {
        for x in x0..x0 + 24 {
            for (o, c) in ossz.iter_mut().zip(kep.get_pixel(x, y).0) {
                *o += f64::from(c) / 576.0;
            }
        }
    }
    ossz
}

#[test]
fn tdd787_j3_a_belyegkep_keppontjai_a_kicsinyitett_forrast_adjak_szinhelyesen() -> Result<(), String>
{
    let tar = Tar::uj("belyeg-keppontok")?;
    let forras = szines_kep();
    let mut puffer = Vec::new();
    image::codecs::jpeg::JpegEncoder::new_with_quality(&mut puffer, 100)
        .encode_image(&forras)
        .map_err(|e| e.to_string())?;
    fs::write(tar.f("szines.jpg"), puffer).map_err(|e| e.to_string())?;
    let j = exportal(
        &[Elem {
            forras: tar.f("szines.jpg"),
            taken_at_override: None,
        }],
        &tar.cel(),
        &merettel(480),
    );
    assert!(j.hibas.is_empty(), "{:?}", j.okok);
    let ki = bajtok(&tar.cel().join("szines.jpg"))?;
    let kapott = dekodol(belyegkep_bajtok(&ki).ok_or("nincs bélyegkép")?)?;
    let vart = super::metaadat::belyegkep::kicsinyitett(forras);
    let elteres = atlagos_elteres(&kapott, &vart)?;
    assert!(elteres <= 5.0, "átlagos eltérés: {elteres:.2}");
    for (x, y) in [(28, 18), (108, 18), (28, 78), (108, 78)] {
        let (a, b) = (teruleti_atlag(&kapott, x, y), teruleti_atlag(&vart, x, y));
        assert!(
            a.iter().zip(b).all(|(a, b)| (a - b).abs() <= 4.0),
            "színeltérés a ({x}, {y}) mezőben: {a:?} és {b:?}"
        );
    }
    Ok(())
}

#[test]
fn tdd787_j4_nem_frissitheto_xmp_belyegkepe_sem_marad_bent() -> Result<(), String> {
    let tar = Tar::uj("xmp-hibaag")?;
    let torzs = format!("{RDF_KEZDET}{KULCSSZO}{BELYEGKEPEK}{RDF_VEG}");

    // 1) nincs x:xmpmeta burok: a frissítés kimarad, a kulcsszó megmarad
    let ki = exportalt(&tar, "burok_nelkul.jpg", &[xmp_blokk(torzs.as_bytes())])?;
    assert!(!tartalmazza(&ki, TITOK), "burok nélkül");
    assert!(tartalmazza(&ki, b"utazas"), "burok nélkül a kulcsszó");

    // 2) nem UTF-8 (egy Latin-1 bájt a leírásban)
    let mut latin1 = format!("{META_KEZDET}{RDF_KEZDET}{KULCSSZO}<dc:source>caf").into_bytes();
    latin1.push(0xE9);
    latin1.extend(format!("</dc:source>{BELYEGKEPEK}{RDF_VEG}{META_VEG}").bytes());
    let ki = exportalt(&tar, "latin1.jpg", &[xmp_blokk(&latin1)])?;
    assert!(!tartalmazza(&ki, TITOK), "nem UTF-8");
    assert!(tartalmazza(&ki, b"utazas"), "nem UTF-8 mellett a kulcsszó");

    // 3) második XMP-szegmens, attribútumos bélyegképpel és idegen előtaggal
    let elso = format!("{META_KEZDET}{RDF_KEZDET}{KULCSSZO}{RDF_VEG}{META_VEG}");
    let masodik = concat!(
        "<r:RDF xmlns:r=\"http://www.w3.org/1999/02/22-rdf-syntax-ns#\">",
        "<r:Description xmlns:k=\"http://ns.adobe.com/xap/1.0/g/img/\" ",
        "k:image=\"BELYEGKEP_TITOK_787\" k:width=\"160\"/></r:RDF>"
    );
    let ki = exportalt(
        &tar,
        "masodik.jpg",
        &[xmp_blokk(elso.as_bytes()), xmp_blokk(masodik.as_bytes())],
    )?;
    assert!(!tartalmazza(&ki, TITOK), "második XMP");
    assert!(tartalmazza(&ki, b"utazas"), "az első XMP megmarad");
    Ok(())
}

#[test]
fn tdd787_j4_biztonsagosan_nem_vaghato_xmp_bajtra_valtozatlanul_megy() -> Result<(), String> {
    let tar = Tar::uj("xmp-nem-vaghato")?;
    // csonka elem: a bélyegkép határa nem található, a kulcsszó viszont nem veszhet el
    let csonka = format!(
        "{META_KEZDET}{RDF_KEZDET}{KULCSSZO}<xmp:Thumbnails><xmpGImg:image>BELYEGKEP_TITOK_787"
    );
    // UTF-16: bájtonként nem vágható
    let teljes = format!("{META_KEZDET}{RDF_KEZDET}{KULCSSZO}{BELYEGKEPEK}{RDF_VEG}{META_VEG}");
    let le: Vec<u8> = teljes.encode_utf16().flat_map(u16::to_le_bytes).collect();
    let be: Vec<u8> = teljes.encode_utf16().flat_map(u16::to_be_bytes).collect();
    for (nev, csomag) in [
        ("csonka", csonka.into_bytes()),
        ("utf16le", le),
        ("utf16be", be),
    ] {
        let blokk = xmp_blokk(&csomag);
        let ki = exportalt(&tar, &format!("{nev}.jpg"), std::slice::from_ref(&blokk))?;
        assert!(
            tartalmazza(&ki, &blokk),
            "{nev}: az XMP megváltozott vagy elveszett"
        );
    }
    Ok(())
}

#[test]
fn tdd787_j4_mas_nevter_thumbnails_eleme_es_attributuma_megmarad() -> Result<(), String> {
    let tar = Tar::uj("xmp-nevter")?;
    // idegen előtag, idegen alapértelmezett névtér, előtag nélküli attribútum
    let idegen = concat!(
        "<v:Thumbnails xmlns:v=\"urn:masik\" v:Thumbnails=\"MARAD_ATTR\">MARAD_ELEM</v:Thumbnails>",
        "<Thumbnails xmlns=\"urn:masik\">MARAD_ALAP</Thumbnails>",
        "<dc:source Thumbnails=\"MARAD_CSUPASZ\">x</dc:source>"
    );
    let torzs = format!("{RDF_KEZDET}{KULCSSZO}{BELYEGKEPEK}{idegen}{RDF_VEG}");
    for (nev, csomag) in [
        ("frissul", format!("{META_KEZDET}{torzs}{META_VEG}")),
        ("nem_frissul", torzs.clone()),
    ] {
        let blokk = xmp_blokk(csomag.as_bytes());
        let ki = exportalt(&tar, &format!("{nev}.jpg"), &[blokk])?;
        assert!(!tartalmazza(&ki, TITOK), "{nev}: a bélyegkép bent maradt");
        for minta in ["MARAD_ATTR", "MARAD_ELEM", "MARAD_ALAP", "MARAD_CSUPASZ"] {
            assert!(
                tartalmazza(&ki, minta.as_bytes()),
                "{nev}: {minta} elveszett"
            );
        }
    }
    // az XMP-névtér saját előtaggal és alapértelmezett névtérként is bélyegkép
    for (nev, elem) in [
        (
            "sajat_elotag",
            "<a:Thumbnails xmlns:a=\"http://ns.adobe.com/xap/1.0/\">BELYEGKEP_TITOK_787</a:Thumbnails>",
        ),
        (
            "alapertelmezett",
            "<Thumbnails xmlns=\"http://ns.adobe.com/xap/1.0/\">BELYEGKEP_TITOK_787</Thumbnails>",
        ),
    ] {
        let blokk = xmp_blokk(format!("{RDF_KEZDET}{KULCSSZO}{elem}{RDF_VEG}").as_bytes());
        let ki = exportalt(&tar, &format!("{nev}.jpg"), &[blokk])?;
        assert!(!tartalmazza(&ki, TITOK), "{nev}: a bélyegkép bent maradt");
        assert!(tartalmazza(&ki, b"utazas"), "{nev}: a kulcsszó elveszett");
    }
    Ok(())
}

#[test]
fn tdd787_j4_app1_be_nem_fero_uj_xmp_eseten_a_regi_belyegkep_nelkul_megy() -> Result<(), String> {
    let tar = Tar::uj("xmp-nagy")?;
    let eleje = format!("{META_KEZDET}{RDF_KEZDET}{KULCSSZO}<dc:source>");
    let vege = format!(
        "</dc:source><xmp:Thumbnails>BELYEGKEP_TITOK_787</xmp:Thumbnails>{RDF_VEG}{META_VEG}"
    );
    let toltelek = "a".repeat(MAX_XMP_CSOMAG - 4 - eleje.len() - vege.len());
    let csomag = format!("{eleje}{toltelek}{vege}");
    let uj = super::metaadat::frissitett_xmp(csomag.as_bytes(), "2026-12-24T13:00:00+01:00")
        .ok_or("a csomag frissíthető")?;
    assert!(
        uj.len() > MAX_XMP_CSOMAG,
        "a próba feltétele: az új nem fér el"
    );
    let ki = exportalt(&tar, "nagy.jpg", &[xmp_blokk(csomag.as_bytes())])?;
    assert!(!tartalmazza(&ki, TITOK));
    assert!(tartalmazza(&ki, b"utazas"));
    Ok(())
}

#[test]
fn tdd787_j4_belyegkep_nelkuli_ertelmezhetetlen_xmp_valtozatlan_marad() -> Result<(), String> {
    let tar = Tar::uj("xmp-erintetlen")?;
    let csonka = xmp_blokk(format!("{RDF_KEZDET}{KULCSSZO}<dc:source>:Thumbnails").as_bytes());
    let ki = exportalt(&tar, "erintetlen.jpg", std::slice::from_ref(&csonka))?;
    assert!(
        tartalmazza(&ki, &csonka),
        "bélyegkép nélkül nincs mit törölni"
    );
    Ok(())
}

/// Egy `8BIM` erőforrás a megadott (akár hamis) hosszal.
fn eroforras(kod: u16, hossz: u32, adat: &[u8]) -> Vec<u8> {
    let mut ki = [b"8BIM".as_slice(), &kod.to_be_bytes(), &[0, 0]].concat();
    ki.extend_from_slice(&hossz.to_be_bytes());
    ki.extend_from_slice(adat);
    ki
}

#[test]
fn tdd787_j4_csonka_es_hibas_photoshop_blokk_belyegkepe_sem_marad_bent() -> Result<(), String> {
    let tar = Tar::uj("ps-hibaag")?;
    let iptc = eroforras(0x0404, 12, b"MintaFelirat");
    // páratlan hossz kitöltő bájt nélkül: a mögötte álló `8BIM` egy bájtja sem veszhet el
    let iptc_paratlan = eroforras(0x0404, 11, b"MintaFelira");
    let ep = eroforras(0x040C, TITOK.len() as u32 + 1, &[TITOK, b"!"].concat());
    let ep_paratlan = eroforras(0x040C, TITOK.len() as u32, TITOK);
    let esetek = [
        (
            "csonka",
            &iptc,
            [iptc.clone(), eroforras(0x040C, 65_536, TITOK)].concat(),
        ),
        (
            "csonka_0409",
            &iptc,
            [iptc.clone(), eroforras(0x0409, 999, TITOK)].concat(),
        ),
        (
            "szemet",
            &iptc,
            [iptc.clone(), b"SZEMET".to_vec(), ep.clone()].concat(),
        ),
        (
            "hibas_elotte",
            &iptc,
            [iptc.clone(), eroforras(0x0420, 65_536, b"x"), ep.clone()].concat(),
        ),
        (
            "kitoltes_nelkul",
            &iptc_paratlan,
            [iptc_paratlan.clone(), ep.clone()].concat(),
        ),
        (
            "belyegkep_kitoltes_nelkul",
            &iptc,
            [ep_paratlan, iptc.clone()].concat(),
        ),
    ];
    for (nev, megmarad, torzs) in &esetek {
        let blokk = szegmens(0xED, &[b"Photoshop 3.0\0".as_slice(), torzs].concat());
        let ki = exportalt(&tar, &format!("{nev}.jpg"), &[blokk])?;
        assert!(!tartalmazza(&ki, TITOK), "{nev}: a bélyegkép bent maradt");
        for fej in [b"8BIM\x04\x09".as_slice(), b"8BIM\x04\x0C"] {
            assert!(!tartalmazza(&ki, fej), "{nev}: bélyegkép-erőforrás maradt");
        }
        assert!(
            tartalmazza(&ki, megmarad),
            "{nev}: az IPTC elveszett vagy megsérült"
        );
    }
    Ok(())
}

#[test]
fn tdd787_j5_az_importalas_masolata_az_app13_at_es_az_xmp_t_valtozatlanul_viszi(
) -> Result<(), String> {
    let tar = Tar::uj("import-masolat")?;
    kep(&tar.f("alap.jpg"), 640, 480)?;
    let app13 = szegmens(
        0xED,
        &[
            b"Photoshop 3.0\0".as_slice(),
            &eroforras(0x040C, TITOK.len() as u32 + 1, &[TITOK, b"!"].concat()),
        ]
        .concat(),
    );
    let xmp =
        xmp_blokk(format!("{META_KEZDET}{RDF_KEZDET}{BELYEGKEPEK}{RDF_VEG}{META_VEG}").as_bytes());
    fs::write(
        tar.f("forras.jpg"),
        szegmensekkel(&bajtok(&tar.f("alap.jpg"))?, &[app13.clone(), xmp.clone()]),
    )
    .map_err(|e| e.to_string())?;
    let ki =
        crate::exportalas::metaadat_atvitele(&tar.f("forras.jpg"), bajtok(&tar.f("alap.jpg"))?);
    assert!(tartalmazza(&ki, &app13), "az APP13 nem változhat");
    assert!(tartalmazza(&ki, &xmp), "az XMP nem változhat");
    Ok(())
}
