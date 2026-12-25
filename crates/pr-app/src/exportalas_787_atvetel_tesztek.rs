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

fn kiterjesztett_xmp_blokkok(csomag: &[u8], darab_meret: usize) -> Vec<Vec<u8>> {
    let guid = b"0123456789ABCDEF0123456789ABCDEF";
    csomag
        .chunks(darab_meret)
        .enumerate()
        .map(|(i, adat)| {
            let mut torzs = b"http://ns.adobe.com/xmp/extension/\0".to_vec();
            torzs.extend_from_slice(guid);
            torzs.extend_from_slice(&(csomag.len() as u32).to_be_bytes());
            torzs.extend_from_slice(&((i * darab_meret) as u32).to_be_bytes());
            torzs.extend_from_slice(adat);
            szegmens(0xE1, &torzs)
        })
        .collect()
}

fn exportalt_vagott(tar: &Tar, nev: &str, blokkok: &[Vec<u8>]) -> Result<Vec<u8>, String> {
    kep(&tar.f("alap.jpg"), 640, 480)?;
    let forras = tar.f(nev);
    fs::write(
        &forras,
        szegmensekkel(&bajtok(&tar.f("alap.jpg"))?, blokkok),
    )
    .map_err(|e| e.to_string())?;
    fs::write(
        tar.0.join("forras/.picasa.ini"),
        format!("[{nev}]\ncrop=rect64(000000008000ffff)\nfilters=crop64=1,000000008000ffff;\n"),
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

#[test]
fn tdd787_j6_a_masodik_exif_belyegkepe_is_kikerul() -> Result<(), String> {
    let tar = Tar::uj("masodik-exif")?;
    let elso = szegmens(
        0xE1,
        &[b"Exif\0\0".as_slice(), b"II*\0\x08\0\0\0\0\0\0\0\0\0"].concat(),
    );
    let titok = b"SECOND_EXIF_THUMB_787";
    // IFD0: Make (0x010F) és Orientation (0x0112) megmaradó mezőkkel
    let ifd0 = tabla(&[(0x010F, 2, 7, 38), (0x0112, 3, 1, 6)], 46);
    let ifd1 = tabla(&[(0x0201, 4, 1, 76), (0x0202, 4, 1, titok.len() as u32)], 0);
    let mut tiff = b"II*\0\x08\0\0\0".to_vec();
    tiff.extend_from_slice(&ifd0);
    tiff.extend_from_slice(b"Kamera\0\0");
    tiff.extend_from_slice(&ifd1);
    assert_eq!(tiff.len(), 76);
    tiff.extend_from_slice(titok);
    let masodik = szegmens(0xE1, &[b"Exif\0\0".as_slice(), &tiff].concat());
    let ki = exportalt(&tar, "ket_exif.jpg", &[elso, masodik])?;
    assert!(
        !tartalmazza(&ki, titok),
        "a második EXIF-szegmens régi bélyegképe bent maradt"
    );
    let masodik_ki = super::metaadat::szegmensek(&ki)
        .into_iter()
        .filter(|(m, s)| *m == 0xE1 && s.get(4..).is_some_and(|t| t.starts_with(b"Exif\0\0")))
        .nth(1)
        .ok_or("a második EXIF-szegmens elveszett")?
        .1;
    let tiff_ki = &masodik_ki[10..];
    let ifd0_ki = ifd_bejegyzesek(tiff_ki, tiff_szm(tiff_ki, 4, 4) as usize);
    assert!(ifd0_ki.iter().any(|b| b.0 == 0x010F), "0x010F elveszett");
    assert!(tartalmazza(tiff_ki, b"Kamera\0"));
    assert_eq!(
        ifd0_ki.iter().find(|b| b.0 == 0x0112).map(|b| b.3 & 0xFFFF),
        Some(1)
    );
    Ok(())
}

#[test]
fn tdd787_j7_a_kiterjesztett_xmp_belyegkepe_kikerul_es_a_kulcsszo_megmarad() -> Result<(), String> {
    let tar = Tar::uj("extended-xmp")?;
    let feltoltes = "a".repeat(70_000);
    let xml = format!(
        "{META_KEZDET}{RDF_KEZDET}{KULCSSZO}<dc:source>{feltoltes}</dc:source>{BELYEGKEPEK}{RDF_VEG}{META_VEG}"
    );
    let guid = "0123456789ABCDEF0123456789ABCDEF";
    let hivatkozas = format!(
        "{META_KEZDET}<rdf:RDF xmlns:rdf=\"http://www.w3.org/1999/02/22-rdf-syntax-ns#\"><rdf:Description rdf:about=\"\" xmlns:xmp=\"http://ns.adobe.com/xap/1.0/\" xmlns:xmpNote=\"http://ns.adobe.com/xmp/note/\" xmpNote:HasExtendedXMP=\"{guid}\"/></rdf:RDF>{META_VEG}"
    );
    let mut blokkok = vec![xmp_blokk(hivatkozas.as_bytes())];
    blokkok.extend(kiterjesztett_xmp_blokkok(xml.as_bytes(), 30_000));
    let ki = exportalt(&tar, "extended.jpg", &blokkok)?;
    assert!(
        !tartalmazza(&ki, TITOK),
        "a kiterjesztett XMP-bélyegkép bent maradt"
    );
    assert!(tartalmazza(&ki, b"utazas"), "az XMP-kulcsszó elveszett");
    let xmp = xmp_szegmens_a_kimenetbol(&ki).ok_or("hiányzik a standard XMP")?;
    let ext = super::metaadat::szegmensek(&ki)
        .into_iter()
        .filter(|(m, s)| {
            *m == 0xE1
                && s.get(4..)
                    .is_some_and(|b| b.starts_with(b"http://ns.adobe.com/xmp/extension/\0"))
        })
        .collect::<Vec<_>>();
    assert!(
        ext.len() > 1,
        "a kimeneti extension csomag maradjon darabolt"
    );
    let uj_guid = ext[0].1[4 + b"http://ns.adobe.com/xmp/extension/\0".len()..][..32].to_vec();
    assert!(
        xmp.contains(&format!(
            "xmpNote:HasExtendedXMP=\"{}\"",
            String::from_utf8_lossy(&uj_guid)
        )),
        "a standard XMP mutatója kövesse az új extension GUID-ot: {xmp}"
    );
    assert_ne!(
        uj_guid,
        guid.as_bytes(),
        "a módosított csomag GUID-ja változzon"
    );
    // A kiterjesztett XMP darabjai összerakva egyeznek a bélyegkép nélküli forrás-XML-lel
    let ext_fej = b"http://ns.adobe.com/xmp/extension/\0".len();
    let mut osszerakott = Vec::new();
    let mut vart_teljes = None;
    for (_, seg) in &ext {
        let torzs = &seg[4 + ext_fej..];
        assert_eq!(&torzs[..32], uj_guid.as_slice());
        let teljes = u32::from_be_bytes(torzs[32..36].try_into().map_err(|_| "teljes")?);
        let eltol = u32::from_be_bytes(torzs[36..40].try_into().map_err(|_| "eltol")?);
        assert_eq!(*vart_teljes.get_or_insert(teljes), teljes);
        assert_eq!(eltol as usize, osszerakott.len());
        osszerakott.extend_from_slice(&torzs[40..]);
    }
    assert_eq!(Some(osszerakott.len() as u32), vart_teljes);
    let vart_xml = format!(
        "{META_KEZDET}{RDF_KEZDET}{KULCSSZO}<dc:source>{feltoltes}</dc:source>{RDF_VEG}{META_VEG}"
    );
    assert_eq!(osszerakott, vart_xml.as_bytes());
    Ok(())
}

fn ellenoriz_ifd0_megmarad(ki: &[u8]) -> Result<(), String> {
    let sorok = ifd0_a_kimenetbol(ki)?;
    assert!(sorok.iter().any(|b| b.0 == 0x010F), "0x010F elveszett");
    assert!(tartalmazza(ki, b"Kamera\0"), "Make értéke elveszett");
    assert_eq!(
        sorok.iter().find(|b| b.0 == 0x0112).map(|b| b.3 & 0xFFFF),
        Some(1)
    );
    Ok(())
}

#[test]
fn tdd787_j8_csonka_ifd1_eseten_sem_maradnak_bent_a_belyegkeppontok() -> Result<(), String> {
    let tar = Tar::uj("csonka-ifd1")?;
    let titok = b"THMB";
    let mut tiff = b"II*\0\x08\0\0\0".to_vec();
    tiff.extend_from_slice(&tabla(&[(0x010F, 2, 7, 38), (0x0112, 3, 1, 6)], 46));
    tiff.extend_from_slice(b"Kamera\0\0");
    tiff.extend_from_slice(&3u16.to_le_bytes());
    tiff.extend_from_slice(&bejegyzes(0x0201, 4, 1, &76u32.to_le_bytes()));
    tiff.extend_from_slice(&bejegyzes(
        0x0202,
        4,
        1,
        &(titok.len() as u32).to_le_bytes(),
    ));
    tiff.resize(76, 0);
    tiff.extend_from_slice(titok);
    assert_eq!(tiff.len(), 80);
    let exif = szegmens(0xE1, &[b"Exif\0\0".as_slice(), &tiff].concat());
    let ki = exportalt(&tar, "csonka.jpg", &[exif])?;
    assert!(
        !tartalmazza(&ki, titok),
        "a csonka IFD1 után maradt képpont a forrás bélyegképéből"
    );
    ellenoriz_ifd0_megmarad(&ki)
}

#[test]
fn tdd787_j9_ifd1_tulnyulo_belyegkephossz_eseten_sem_maradnak_bent_a_bajtok() -> Result<(), String>
{
    let tar = Tar::uj("tulnyulo-ifd1")?;
    let titok = b"THUMB_OVERFLOW_787";
    let ifd0 = tabla(&[(0x010F, 2, 7, 38), (0x0112, 3, 1, 6)], 46);
    let ifd1 = tabla(&[(0x0201, 4, 1, 76), (0x0202, 4, 1, 65_535)], 0);
    let mut tiff = b"II*\0\x08\0\0\0".to_vec();
    tiff.extend_from_slice(&ifd0);
    tiff.extend_from_slice(b"Kamera\0\0");
    tiff.extend_from_slice(&ifd1);
    assert_eq!(tiff.len(), 76);
    tiff.extend_from_slice(titok);
    let exif = szegmens(0xE1, &[b"Exif\0\0".as_slice(), &tiff].concat());
    let ki = exportalt(&tar, "tulnyulo.jpg", &[exif])?;
    assert!(
        !tartalmazza(&ki, titok),
        "a blokkon túlnyúló bélyegképhossz mellett a bájtok bent maradtak"
    );
    ellenoriz_ifd0_megmarad(&ki)
}

#[test]
fn tdd787_j10_azonos_ifd1_belyegkepet_mutato_mezoparoknal_is_nullaz() -> Result<(), String> {
    let tar = Tar::uj("ifd1-alias")?;
    let titok = b"THUMB_ALIAS_787";
    let ifd0 = tabla(&[(0x010F, 2, 7, 38), (0x0112, 3, 1, 6)], 46);
    let ifd1 = tabla(
        &[
            (0x0201, 4, 1, 100),
            (0x0202, 4, 1, titok.len() as u32),
            (0x0111, 4, 1, 100),
            (0x0117, 4, 1, titok.len() as u32),
        ],
        0,
    );
    let mut tiff = b"II*\0\x08\0\0\0".to_vec();
    tiff.extend_from_slice(&ifd0);
    tiff.extend_from_slice(b"Kamera\0\0");
    tiff.extend_from_slice(&ifd1);
    assert_eq!(tiff.len(), 100);
    tiff.extend_from_slice(titok);
    let exif = szegmens(0xE1, &[b"Exif\0\0".as_slice(), &tiff].concat());
    let ki = exportalt(&tar, "alias.jpg", &[exif])?;
    assert!(
        !tartalmazza(&ki, titok),
        "a két mezőpár ugyanarra a bélyegképadatra mutat"
    );
    ellenoriz_ifd0_megmarad(&ki)
}

#[test]
fn tdd787_j11_vagott_keprol_olvashatatlan_exif_szegmens_kimarad() -> Result<(), String> {
    let tar = Tar::uj("crop-invalid-exif")?;
    let titok = b"INVALID_IFD0_787";
    let exif = szegmens(
        0xE1,
        &[
            b"Exif\0\0".as_slice(),
            b"II*\0\xFF\xFF\xFF\x7F".as_slice(),
            titok,
        ]
        .concat(),
    );
    let eredeti = exportalt(&tar, "egesz.jpg", std::slice::from_ref(&exif))?;
    assert!(
        tartalmazza(&eredeti, titok),
        "vágatlan képnél változzon a viselkedés"
    );
    let vagott = exportalt_vagott(&tar, "vagott.jpg", &[exif])?;
    assert!(
        !tartalmazza(&vagott, titok),
        "a vágott képen az olvashatatlan IFD0 az eredeti képrész bájtjait hagyta bent"
    );
    Ok(())
}

#[test]
fn tdd787_j13_vagott_keprol_a_nem_torolheto_belyegkep_szegmense_is_kimarad() -> Result<(), String> {
    let tar = Tar::uj("crop-ifd1-atfedes")?;
    let titok = b"THUMB_OVERLAP_787";
    let hossz = titok.len() as u32;
    // a képleírás (0x010E) ugyanazokra a bájtokra mutat, mint a bélyegkép
    let atfedo = [
        b"II*\0\x08\0\0\0".to_vec(),
        tabla(&[(0x010E, 2, hossz, 56)], 26),
        tabla(&[(0x0201, 4, 1, 56), (0x0202, 4, 1, hossz)], 0),
        titok.to_vec(),
    ]
    .concat();
    // ismételt tagok: a titok a második bélyegképben van
    let ismetelt = [
        b"II*\0\x08\0\0\0".to_vec(),
        tabla(&[], 14),
        tabla(
            &[
                (0x0201, 4, 1, 68),
                (0x0202, 4, 1, 4),
                (0x0201, 4, 1, 72),
                (0x0202, 4, 1, hossz),
            ],
            0,
        ),
        b"ELSO".to_vec(),
        titok.to_vec(),
    ]
    .concat();
    // helytag hossztag nélkül
    let hianyos = [
        b"II*\0\x08\0\0\0".to_vec(),
        tabla(&[], 14),
        tabla(&[(0x0201, 4, 1, 32)], 0),
        titok.to_vec(),
    ]
    .concat();
    let jo = szegmens(
        0xE1,
        &[b"Exif\0\0".as_slice(), b"II*\0\x08\0\0\0", &tabla(&[], 0)].concat(),
    );
    for (nev, tiff) in [
        ("atfedo", atfedo),
        ("ismetelt", ismetelt),
        ("hianyos", hianyos),
    ] {
        assert!(tartalmazza(&tiff, titok), "{nev}: a minta hibás");
        let exif = szegmens(0xE1, &[b"Exif\0\0".as_slice(), &tiff].concat());
        // első és második EXIF-szegmensként is
        let elso = exportalt_vagott(&tar, &format!("{nev}-1.jpg"), std::slice::from_ref(&exif))?;
        assert!(!tartalmazza(&elso, titok), "{nev}: első szegmens");
        let masodik = exportalt_vagott(&tar, &format!("{nev}-2.jpg"), &[jo.clone(), exif])?;
        assert!(!tartalmazza(&masodik, titok), "{nev}: második szegmens");
    }
    Ok(())
}

/// A kimenet első képleíró táblájának (tag, típus, darab, érték) sorai.
fn ifd0_a_kimenetbol(ki: &[u8]) -> Result<Vec<(u16, u16, u32, u32)>, String> {
    let exif = exif_szegmens_a_kimenetbol(ki).ok_or("az EXIF-szegmens kimaradt")?;
    let kezdet = exif
        .windows(4)
        .position(|w| w == b"II*\0")
        .ok_or("sérült a TIFF-fejléc")?;
    let tiff = &exif[kezdet..];
    Ok(ifd_bejegyzesek(tiff, tiff_szm(tiff, 4, 4) as usize))
}

#[test]
fn tdd787_j14_olvashatatlan_ifd1_mellett_is_frissul_a_vagatlan_kep_exifje() -> Result<(), String> {
    let tar = Tar::uj("rossz-ifd1")?;
    // a második tábla mutatója a blokkon kívülre visz, illetve bélyegkép nélküli csonka táblára
    let tulmutato = [
        b"II*\0\x08\0\0\0".to_vec(),
        tabla(&[(0x0112, 3, 1, 6)], 0x7FFF_FFF0),
    ]
    .concat();
    let csonka = [
        b"II*\0\x08\0\0\0".to_vec(),
        tabla(&[(0x0112, 3, 1, 6)], 26),
        9u16.to_le_bytes().to_vec(),
        bejegyzes(0x0103, 3, 1, &6u32.to_le_bytes()),
    ]
    .concat();
    for (nev, tiff) in [("tulmutato.jpg", tulmutato), ("csonka.jpg", csonka)] {
        let exif = szegmens(0xE1, &[b"Exif\0\0".as_slice(), &tiff].concat());
        let sorok = ifd0_a_kimenetbol(&exportalt(&tar, nev, &[exif])?)?;
        let tajolas = sorok.iter().find(|s| s.0 == 0x0112).map(|s| s.3 & 0xFFFF);
        assert_eq!(tajolas, Some(1), "{nev}: a tájolás a régi maradt");
        assert!(
            sorok.iter().any(|s| s.0 == 0x0132),
            "{nev}: a módosítás ideje nem került be"
        );
    }
    Ok(())
}

#[test]
fn tdd787_j15_a_fejlecre_mutato_elonezet_nem_torli_a_tiff_fejlecet() -> Result<(), String> {
    let tar = Tar::uj("fejlecre-mutat")?;
    let tiff = [
        b"II*\0\x08\0\0\0".to_vec(),
        tabla(&[(0x0112, 3, 1, 6)], 26),
        tabla(&[(0x0201, 4, 1, 0), (0x0202, 4, 1, 8)], 0),
    ]
    .concat();
    let exif = szegmens(0xE1, &[b"Exif\0\0".as_slice(), &tiff].concat());
    let sorok = ifd0_a_kimenetbol(&exportalt(&tar, "fejlec.jpg", &[exif])?)?;
    assert!(sorok.iter().any(|s| s.0 == 0x0112 && s.3 & 0xFFFF == 1));
    Ok(())
}

#[test]
fn tdd787_j16_vagott_kepnel_a_dupla_irando_mezo_nem_viszi_el_az_exifet() -> Result<(), String> {
    let tar = Tar::uj("crop-dupla-mezo")?;
    let titok = b"THUMB_DUPLA_787";
    let tiff = [
        b"II*\0\x08\0\0\0".to_vec(),
        tabla(
            &[
                (0x010F, 2, 4, u32::from_le_bytes(*b"ABC\0")),
                (0x0112, 3, 1, 6),
                (0x0132, 2, 4, u32::from_le_bytes(*b"111\0")),
                (0x0132, 2, 4, u32::from_le_bytes(*b"222\0")),
            ],
            62,
        ),
        tabla(&[(0x0201, 4, 1, 92), (0x0202, 4, 1, titok.len() as u32)], 0),
        titok.to_vec(),
    ]
    .concat();
    let exif = szegmens(0xE1, &[b"Exif\0\0".as_slice(), &tiff].concat());
    let ki = exportalt_vagott(&tar, "dupla.jpg", &[exif])?;
    assert!(
        !tartalmazza(&ki, titok),
        "a kivágott rész bélyegképe bent maradt"
    );
    let sorok = ifd0_a_kimenetbol(&ki)?;
    assert!(
        sorok.iter().any(|s| s.0 == 0x010F),
        "a gép neve elveszett: {sorok:?}"
    );
    assert!(sorok.iter().any(|s| s.0 == 0x0112 && s.3 & 0xFFFF == 1));
    Ok(())
}

#[test]
fn tdd787_j17_vagott_kepnel_az_ertelmezhetetlen_elonezet_mezo_miatt_kimarad_a_szegmens(
) -> Result<(), String> {
    let tar = Tar::uj("crop-rossz-tipus")?;
    let titok = b"THUMB_TIPUS_787";
    // a hely mező típusa nem egész szám, ezért a bélyegkép helye nem ismert
    let tiff = [
        b"II*\0\x08\0\0\0".to_vec(),
        tabla(&[], 14),
        tabla(&[(0x0201, 7, 4, 44), (0x0202, 4, 4, titok.len() as u32)], 0),
        titok.to_vec(),
    ]
    .concat();
    let exif = szegmens(0xE1, &[b"Exif\0\0".as_slice(), &tiff].concat());
    let ki = exportalt_vagott(&tar, "tipus.jpg", &[exif])?;
    assert!(
        !tartalmazza(&ki, titok),
        "a nem azonosítható bélyegkép bent maradt"
    );
    Ok(())
}

#[test]
fn tdd787_j12_vagott_keprol_nem_vaghato_xmp_szegmens_kimarad() -> Result<(), String> {
    let tar = Tar::uj("crop-invalid-xmp")?;
    let torzs = format!(
        "{META_KEZDET}{RDF_KEZDET}{KULCSSZO}<xmp:Thumbnails>{}",
        String::from_utf8_lossy(TITOK)
    );
    let xmp = xmp_blokk(torzs.as_bytes());
    let eredeti = exportalt(&tar, "egesz.jpg", std::slice::from_ref(&xmp))?;
    assert!(
        tartalmazza(&eredeti, &xmp),
        "vágatlan képnél az XMP maradjon meg"
    );
    let vagott = exportalt_vagott(&tar, "vagott.jpg", &[xmp])?;
    assert!(
        !tartalmazza(&vagott, TITOK),
        "a nem vágható XMP a vágott képrész bélyegképét bent hagyta"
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
