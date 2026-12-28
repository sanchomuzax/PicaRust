use std::io::{self, Read, Seek, SeekFrom};

use super::{append_read, MAX_METAADAT_BAJT};

/// A WebP EXIF darabja a fájl végén állhat, ezért az egész fájl kell, a
/// metaadat kereten belül. Nem WebP RIFF fájlra üres előtag jár.
pub(super) fn webp_metaadat_elotag<R: Read + Seek>(
    olvaso: &mut R,
    mut elotag: Vec<u8>,
) -> io::Result<Vec<u8>> {
    if !append_read(olvaso, &mut elotag, 4)? || elotag.get(8..12) != Some(b"WEBP") {
        return Ok(Vec::new());
    }
    let meret = olvaso.seek(SeekFrom::End(0))?;
    if meret > MAX_METAADAT_BAJT || meret < 12 {
        return Ok(Vec::new());
    }
    olvaso.seek(SeekFrom::Start(12))?;
    let maradek = usize::try_from(meret - 12).unwrap_or(usize::MAX);
    if !append_read(olvaso, &mut elotag, maradek)? {
        return Ok(Vec::new());
    }
    Ok(elotag)
}
