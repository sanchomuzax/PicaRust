//! A kameraadat olvasása a fájl szükséges darabjaiból (#611).
//!
//! A képadat nem kerül a memóriába: a JPEG szegmensei és a PNG darabjai közül csak az
//! EXIF-hez tartozó, a TIFF-ből (és a rá épülő nyers formátumokból) csak a keresett mezők
//! olvasódnak be. A kiértékelés ugyanaz, mint a teljes fájlé.

use crate::kamera::{osszesit, KameraAdatok, EXIF_CIMKEK};
use crate::{Bajsorrend, Tiff};
use std::io::{Read, Seek, SeekFrom};

/// Egy kép EXIF-részének legnagyobb együttes mérete. Hibás fájl hosszmezője ennél többet nem
/// foglalhat.
const EXIF_KORLAT: usize = 16 * 1024 * 1024;
/// A WEBP érvényessége csak a képadattal együtt dönthető el, ezért az egész fájl kell.
const WEBP_KORLAT: u64 = 64 * 1024 * 1024;
/// Egy TIFF-mező értékének legnagyobb mérete.
const MEZO_KORLAT: u64 = 1024 * 1024;
const JELOLO_ABLAK: u64 = 512;
/// Az EXIF-et hordozó IFD0-mezők: gyártó, modell, az EXIF IFD helye.
const IFD0_CIMKEK: [u16; 3] = [0x010f, 0x0110, 0x8769];

/// A fénykép kameraadatai a forrás szükséges részeiből. Ismeretlen formátumból (például
/// videóból) csak a fejléc olvasódik be. Olvasási hibánál az adat üres.
pub fn olvas_folyambol(olvaso: impl Read + Seek) -> KameraAdatok {
    kiolvas(olvaso).unwrap_or_default()
}

fn kiolvas(olvaso: impl Read + Seek) -> Option<KameraAdatok> {
    let mut forras = Forras::uj(olvaso)?;
    let fejlec = forras.legfeljebb(0, 12)?;
    if fejlec.starts_with(b"\xff\xd8\xff") {
        return Some(crate::kamera::olvas(&jpeg_kivonat(&mut forras)?));
    }
    if fejlec.starts_with(b"\x89PNG\r\n\x1a\n") {
        return Some(crate::kamera::olvas(&png_kivonat(&mut forras)?));
    }
    if fejlec.starts_with(b"RIFF") && fejlec.get(8..12) == Some(b"WEBP") {
        let teljes = forras.legfeljebb(0, WEBP_KORLAT)?;
        return Some(crate::kamera::olvas(&teljes));
    }
    if fejlec.starts_with(b"II") || fejlec.starts_with(b"MM") {
        return tiff_adatok(&mut forras, &fejlec);
    }
    None
}

struct Forras<R> {
    olvaso: R,
    hossz: u64,
}

impl<R: Read + Seek> Forras<R> {
    fn uj(mut olvaso: R) -> Option<Self> {
        let hossz = olvaso.seek(SeekFrom::End(0)).ok()?;
        Some(Self { olvaso, hossz })
    }

    /// Pontosan a kért bájtok, vagy semmi, ha a fájl végén túlnyúlnának.
    fn pontosan(&mut self, hely: u64, db: u64) -> Option<Vec<u8>> {
        let bajtok = self.legfeljebb(hely, db)?;
        (bajtok.len() as u64 == db).then_some(bajtok)
    }

    /// A kért bájtok a fájl végéig.
    fn legfeljebb(&mut self, hely: u64, db: u64) -> Option<Vec<u8>> {
        let db = db.min(self.hossz.saturating_sub(hely));
        self.olvaso.seek(SeekFrom::Start(hely)).ok()?;
        let mut bajtok = vec![0; usize::try_from(db).ok()?];
        self.olvaso.read_exact(&mut bajtok).ok()?;
        Some(bajtok)
    }
}

/// A kivonathoz fűz, amíg az a korlát alatt marad.
fn hozzafuz(kivonat: &mut Vec<u8>, bajtok: &[u8]) -> Option<()> {
    let uj_hossz = kivonat.len().checked_add(bajtok.len())?;
    (uj_hossz <= EXIF_KORLAT).then(|| kivonat.extend_from_slice(bajtok))
}

/// A JPEG a képadat kezdetéig, az EXIF-et nem hordozó szegmensek nélkül.
fn jpeg_kivonat<R: Read + Seek>(forras: &mut Forras<R>) -> Option<Vec<u8>> {
    let mut kivonat = Vec::from(*b"\xff\xd8");
    let mut hely = 2_u64;
    loop {
        let jelolo = jpeg_jelolo(forras, &mut hely)?;
        if (0x01..=0xbf).contains(&jelolo) {
            return None;
        }
        if jelolo != 0xda && crate::jpeg_hossz_nelkuli_jelolo(jelolo) {
            continue;
        }
        let hossz = u64::from(crate::be_u16(&forras.pontosan(hely, 2)?, 0)?);
        if jelolo == 0xda {
            let fejlec = forras.pontosan(hely, hossz.max(2))?;
            hozzafuz(&mut kivonat, &[0xff, jelolo])?;
            hozzafuz(&mut kivonat, &fejlec)?;
            return Some(kivonat);
        }
        let veg = hely.checked_add(hossz.max(2))?;
        if veg > forras.hossz {
            return None;
        }
        if jelolo == 0xe1 && hossz >= 8 && forras.pontosan(hely + 2, 6)? == b"Exif\0\0" {
            let szegmens = forras.pontosan(hely, hossz)?;
            hozzafuz(&mut kivonat, &[0xff, jelolo])?;
            hozzafuz(&mut kivonat, &szegmens)?;
        }
        hely = veg;
    }
}

/// A következő jelölő; a hely utána áll. A jelölők közti szemetet legfeljebb a korlátig ugorja át.
fn jpeg_jelolo<R: Read + Seek>(forras: &mut Forras<R>, hely: &mut u64) -> Option<u8> {
    let hatar = hely.checked_add(MEZO_KORLAT)?;
    while *hely < hatar {
        let ablak = forras.legfeljebb(*hely, JELOLO_ABLAK)?;
        let mut ablakban = 0;
        if let Some(jelolo) = crate::jpeg_kovetkezo_jelolo(&ablak, &mut ablakban) {
            *hely += ablakban as u64;
            return Some(jelolo);
        }
        // az ablak végén kettévágott jelölő kezdete a következő ablakba is belekerül
        let megmarad = usize::from(ablak.last() == Some(&0xff));
        if (ablak.len() as u64) < JELOLO_ABLAK {
            return None;
        }
        *hely += (ablak.len() - megmarad) as u64;
    }
    None
}

/// A PNG a képadat nélkül: a képadat előtti darabok és az EXIF egészben, a többi üresen.
fn png_kivonat<R: Read + Seek>(forras: &mut Forras<R>) -> Option<Vec<u8>> {
    let mut kivonat = Vec::from(*b"\x89PNG\r\n\x1a\n");
    let mut hely = 8_u64;
    let mut idat_utan = false;
    while hely < forras.hossz {
        let fejlec = forras.pontosan(hely, 8)?;
        let teljes = u64::from(crate::be_u32(&fejlec, 0)?).checked_add(12)?;
        let veg = hely.checked_add(teljes)?;
        if veg > forras.hossz {
            return None;
        }
        let tipus = fejlec.get(4..8)?;
        idat_utan |= tipus == b"IDAT";
        if tipus == b"eXIf" || !idat_utan {
            if teljes > EXIF_KORLAT as u64 {
                return None;
            }
            let darab = forras.pontosan(hely, teljes)?;
            hozzafuz(&mut kivonat, &darab)?;
        } else {
            hozzafuz(&mut kivonat, &[0; 4])?;
            hozzafuz(&mut kivonat, tipus)?;
            hozzafuz(&mut kivonat, &[0; 4])?;
        }
        if tipus == b"IEND" {
            break;
        }
        hely = veg;
    }
    Some(kivonat)
}

fn tiff_adatok<R: Read + Seek>(forras: &mut Forras<R>, fejlec: &[u8]) -> Option<KameraAdatok> {
    let eredeti = Tiff::uj_kep(fejlec)?;
    let magia: [u8; 4] = fejlec.get(..4)?.try_into().ok()?;
    let sorrend = eredeti.sorrend;
    let elso = ifd_kivonat(forras, magia, sorrend, eredeti.elso_ifd, &IFD0_CIMKEK)?;
    let elso = Tiff::uj(&elso)?;
    let exif = match elso.ifd_mutato() {
        Some(hely) => Some(ifd_kivonat(forras, magia, sorrend, hely, &EXIF_CIMKEK)?),
        None => None,
    };
    let exif = exif.as_deref().and_then(Tiff::uj);
    Some(osszesit(
        &elso,
        exif.as_ref().map(|exif| (exif, exif.elso_ifd)),
    ))
}

/// Egy IFD keresett mezői az értékeikkel, önálló kis TIFF-ként. A kiolvashatatlan érték
/// mutatója a kivonaton kívülre mutat, tehát ott is kiolvashatatlan.
fn ifd_kivonat<R: Read + Seek>(
    forras: &mut Forras<R>,
    magia: [u8; 4],
    sorrend: Bajsorrend,
    ifd: usize,
    cimkek: &[u16],
) -> Option<Vec<u8>> {
    let u16_bajtok = |ertek: u16| match sorrend {
        Bajsorrend::Kis => ertek.to_le_bytes(),
        Bajsorrend::Nagy => ertek.to_be_bytes(),
    };
    let u32_bajtok = |ertek: u32| match sorrend {
        Bajsorrend::Kis => ertek.to_le_bytes(),
        Bajsorrend::Nagy => ertek.to_be_bytes(),
    };
    let ifd = u64::try_from(ifd).ok()?;
    let darab = forras
        .pontosan(ifd, 2)
        .and_then(|bajtok| <[u8; 2]>::try_from(bajtok).ok())
        .map_or(0, |bajtok| match sorrend {
            Bajsorrend::Kis => u16::from_le_bytes(bajtok),
            Bajsorrend::Nagy => u16::from_be_bytes(bajtok),
        });
    let tabla = forras.legfeljebb(ifd.checked_add(2)?, u64::from(darab) * 12)?;
    // a táblát is a közös olvasó értelmezi: egy bejegyzés egy tizenkét bájtos szelet
    let olvaso = Tiff {
        bajtok: &tabla,
        sorrend,
        elso_ifd: 0,
        bigtiff: false,
    };
    let kellenek = (0..tabla.len() / 12)
        .map(|index| index * 12)
        .filter(|hely| {
            olvaso
                .u16(*hely)
                .is_some_and(|cimke| cimkek.contains(&cimke))
        })
        .collect::<Vec<_>>();

    let adat_kezdet = 8 + 2 + kellenek.len() * 12 + 4;
    let mut adatok: Vec<u8> = Vec::new();
    let mut kivonat = Vec::from(magia);
    kivonat.extend(u32_bajtok(8));
    kivonat.extend(u16_bajtok(u16::try_from(kellenek.len()).ok()?));
    for hely in kellenek {
        let tipus = olvaso.u16(hely + 2)?;
        let ertekek = u64::from(olvaso.u32(hely + 4)?);
        let meret = match tipus {
            16 => 8,
            _ => crate::tiff_tipus_meret(tipus).unwrap_or(0) as u64,
        } * ertekek;
        kivonat.extend(tabla.get(hely..hely + 8)?);
        if meret <= 4 {
            kivonat.extend(tabla.get(hely + 8..hely + 12)?);
            continue;
        }
        let ertek = (meret <= MEZO_KORLAT)
            .then(|| forras.pontosan(u64::from(olvaso.u32(hely + 8)?), meret))
            .flatten();
        let mutato = match ertek {
            Some(ertek) => {
                let mutato = u32::try_from(adat_kezdet + adatok.len()).ok()?;
                hozzafuz(&mut adatok, &ertek)?;
                mutato
            }
            None => u32::MAX,
        };
        kivonat.extend(u32_bajtok(mutato));
    }
    kivonat.extend([0; 4]);
    kivonat.extend(adatok);
    Some(kivonat)
}

#[cfg(test)]
mod tesztek {
    use super::olvas_folyambol;
    use std::io::{Cursor, Read, Result, Seek, SeekFrom};

    const KEPADAT: usize = 4 * 1024 * 1024;

    /// Megszámolja a ténylegesen beolvasott bájtokat.
    struct Szamlalo<'a> {
        belso: Cursor<&'a [u8]>,
        olvasott: &'a mut usize,
    }

    impl Read for Szamlalo<'_> {
        fn read(&mut self, cel: &mut [u8]) -> Result<usize> {
            let db = self.belso.read(cel)?;
            *self.olvasott += db;
            Ok(db)
        }
    }

    impl Seek for Szamlalo<'_> {
        fn seek(&mut self, hova: SeekFrom) -> Result<u64> {
            self.belso.seek(hova)
        }
    }

    /// A gép neve és a beolvasott bájtok száma.
    fn nev_es_olvasott(fajl: &[u8]) -> (Option<String>, usize) {
        let mut olvasott = 0;
        let adat = olvas_folyambol(Szamlalo {
            belso: Cursor::new(fajl),
            olvasott: &mut olvasott,
        });
        (adat.nev, olvasott)
    }

    /// Nagy endián TIFF; a gyártó neve a megadott helyen áll.
    fn tiff(nev_hely: u32) -> Vec<u8> {
        let mut tiff = Vec::from(*b"MM\0*");
        tiff.extend(8_u32.to_be_bytes());
        tiff.extend(1_u16.to_be_bytes());
        tiff.extend(0x010f_u16.to_be_bytes());
        tiff.extend(2_u16.to_be_bytes());
        tiff.extend(6_u32.to_be_bytes());
        tiff.extend(nev_hely.to_be_bytes());
        tiff.extend([0; 4]);
        tiff.resize(nev_hely as usize, 0);
        tiff.extend(b"Canon\0");
        tiff
    }

    fn png_darab(tipus: &[u8; 4], adat: &[u8]) -> Vec<u8> {
        let mut darab = Vec::from((adat.len() as u32).to_be_bytes());
        darab.extend(tipus);
        darab.extend(adat);
        let crc = crate::png_crc32(&darab[4..]);
        darab.extend(crc.to_be_bytes());
        darab
    }

    #[test]
    fn a_jpeg_kepadata_nem_olvasodik_be() {
        let mut jpeg = Vec::from(*b"\xff\xd8\xff\xe2\xea\x60");
        jpeg.resize(4 + 60_000, 7);
        let exif = tiff(26);
        jpeg.extend(b"\xff\xe1");
        jpeg.extend((exif.len() as u16 + 8).to_be_bytes());
        jpeg.extend(b"Exif\0\0");
        jpeg.extend(exif);
        jpeg.extend(b"\xff\xda\x00\x08\x01\x01\x00\x00\x3f\x00");
        jpeg.resize(jpeg.len() + KEPADAT, 0x55);

        let (nev, olvasott) = nev_es_olvasott(&jpeg);
        assert_eq!(nev.as_deref(), Some("Canon"));
        assert!(olvasott < 4096, "beolvasott bájtok: {olvasott}");
    }

    #[test]
    fn a_png_kepadat_utani_exif_a_kepadat_beolvasasa_nelkul_is_megvan() {
        let mut png = Vec::from(*b"\x89PNG\r\n\x1a\n");
        png.extend(png_darab(b"IHDR", &[0, 0, 0, 1, 0, 0, 0, 1, 8, 2, 0, 0, 0]));
        // a képadat ellenőrző összege nem számít, csak a hossza
        png.extend((KEPADAT as u32).to_be_bytes());
        png.extend(b"IDAT");
        png.resize(png.len() + KEPADAT + 4, 0);
        png.extend(png_darab(b"eXIf", &tiff(26)));
        png.extend(png_darab(b"IEND", b""));

        let (nev, olvasott) = nev_es_olvasott(&png);
        assert_eq!(nev.as_deref(), Some("Canon"));
        assert!(olvasott < 1024, "beolvasott bájtok: {olvasott}");
    }

    #[test]
    fn a_nagy_tiff_vegen_allo_ertek_a_kepadat_nelkul_is_megvan() {
        let (nev, olvasott) = nev_es_olvasott(&tiff(KEPADAT as u32));
        assert_eq!(nev.as_deref(), Some("Canon"));
        assert!(olvasott < 256, "beolvasott bájtok: {olvasott}");
    }

    #[test]
    fn a_videonak_csak_a_fejlece_olvasodik_be() {
        for fejlec in [b"\0\0\0\x18ftypmp42", b"RIFF\0\0\0\x01AVI "] {
            let mut video = Vec::from(*fejlec);
            video.resize(KEPADAT, 1);
            assert_eq!(nev_es_olvasott(&video), (None, 12));
        }
    }

    #[test]
    fn a_hibas_hosszmezo_nem_foglal_memoriat_es_nem_ad_adatot() {
        // a gyártó neve négymilliárd bájtos volna
        let mut hibas = tiff(26);
        hibas[14..18].copy_from_slice(&u32::MAX.to_be_bytes());
        let (nev, olvasott) = nev_es_olvasott(&hibas);
        assert_eq!(nev, None);
        assert!(olvasott < 256, "beolvasott bájtok: {olvasott}");

        assert_eq!(nev_es_olvasott(b"\xff\xd8\xff\xe1\xff\xffExif\0\0").0, None);
        assert_eq!(nev_es_olvasott(b"").0, None);
    }
}
