//! A sérült kép megállapítása a háttérszálon (PicasaPy `_forras_olvashato`, #987).

use std::path::{Path, PathBuf};
use std::sync::mpsc::Sender;

use image::{ImageError, ImageReader};

use crate::munkasok::Eredmeny;

/// A sérült képek figyelmeztetésének üzenetei a háttérszálaktól.
pub enum SerultUzenet {
    /// A bélyegkép nem készült el, és a forrás sem olvasható.
    Talalat(PathBuf),
    /// Az elrejtés eredménye: a kiírt képek és az első hiba.
    Elrejtve(Vec<PathBuf>, Option<String>),
}

/// A program által dekódolt formátumok. A többiről (videó, nyers, PSD, TGA) a dekódoló nem
/// állíthatja, hogy sérült: az ép fájlt kínálná elrejtésre.
const DEKODOLHATO: [&str; 9] = [
    "bmp", "gif", "jpe", "jpeg", "jpg", "png", "tif", "tiff", "webp",
];

/// Igaz, ha a forrás sem olvasható: a bélyegkép elmaradása önmagában nem sérülés. A formátumot
/// a tartalom adja; a nem támogatott változat és a memóriakorlát nem sérülés. Lemezt olvas és
/// dekódol, ezért csak háttérszálon hívható.
pub(crate) fn forras_serult(ut: &Path) -> bool {
    let dekodolhato = ut.extension().and_then(|k| k.to_str()).is_some_and(|k| {
        DEKODOLHATO
            .iter()
            .any(|ismert| k.eq_ignore_ascii_case(ismert))
    });
    if !dekodolhato {
        return false;
    }
    let dekodolas = ImageReader::open(ut)
        .and_then(ImageReader::with_guessed_format)
        .map_err(ImageError::IoError)
        .and_then(ImageReader::decode);
    matches!(
        dekodolas,
        Err(ImageError::IoError(_) | ImageError::Decoding(_))
    )
}

/// Sérült forrásnál szól a felületnek.
pub(crate) fn jelent(ki: &Sender<Eredmeny>, serult: bool, ut: PathBuf) {
    if serult {
        // a bezárult felület nem hiba
        let _ = ki.send(Eredmeny::Serult(SerultUzenet::Talalat(ut)));
    }
}

#[cfg(test)]
mod tesztek {
    use super::forras_serult;
    use crate::athelyezes::tesztek::{ir, Tar};
    use std::io::Cursor;

    fn jpeg() -> Result<Vec<u8>, String> {
        let mut bajtok = Cursor::new(Vec::new());
        image::DynamicImage::ImageRgb8(image::RgbImage::new(8, 8))
            .write_to(&mut bajtok, image::ImageFormat::Jpeg)
            .map_err(|hiba| hiba.to_string())?;
        Ok(bajtok.into_inner())
    }

    #[test]
    fn csak_az_olvashatatlan_forras_serult() -> Result<(), String> {
        let tar = Tar::uj("987-forras")?;
        let mappa = tar.mappa("mappa")?;
        let ep = jpeg()?;
        // ép, akkor is, ha a kiterjesztése mást mond: a bélyegkép ettől elmaradhat
        for (nev, bajtok, vart) in [
            ("a.jpg", ep.as_slice(), false),
            ("b.tif", ep.as_slice(), false),
            ("c.jpe", ep.as_slice(), false),
            ("s.jpg", b"ez nem kep".as_slice(), true),
            ("s.PNG", b"ez nem kep".as_slice(), true),
            ("s.tif", b"ez nem kep".as_slice(), true),
            ("v.mp4", b"ez nem kep".as_slice(), false),
            ("r.nef", b"ez nem kep".as_slice(), false),
            ("p.psd", b"ez nem kep".as_slice(), false),
            ("t.tga", b"ez nem kep".as_slice(), false),
        ] {
            let ut = mappa.join(nev);
            ir(&ut, bajtok)?;
            assert_eq!(forras_serult(&ut), vart, "{nev}");
        }
        // a PicasaPy az el nem olvasható fájlt is jelzi
        assert!(forras_serult(&mappa.join("nincs.jpg")));
        Ok(())
    }
}
