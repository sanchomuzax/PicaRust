use std::io::{self, Read, Seek, SeekFrom};

use super::append_read;

/// A WebP érvényessége csak a képadattal együtt dönthető el, és az EXIF a fájl végén állhat,
/// ezért az egész fájl kell, a kameraadatok olvasójával azonos korlátig.
const WEBP_KORLAT: u64 = 64 * 1024 * 1024;

/// A teljes WebP fájl bájtjai. Nem WebP RIFF fájlra és a korlát fölött üres előtag jár.
pub(super) fn webp_metaadat_elotag<R: Read + Seek>(
    olvaso: &mut R,
    mut elotag: Vec<u8>,
) -> io::Result<Vec<u8>> {
    if !append_read(olvaso, &mut elotag, 4)? || elotag.get(8..12) != Some(b"WEBP") {
        return Ok(Vec::new());
    }
    if olvaso.seek(SeekFrom::End(0))? > WEBP_KORLAT {
        return Ok(Vec::new());
    }
    olvaso.seek(SeekFrom::Start(12))?;
    olvaso.take(WEBP_KORLAT).read_to_end(&mut elotag)?;
    Ok(elotag)
}
