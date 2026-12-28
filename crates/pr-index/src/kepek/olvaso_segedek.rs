//! A metaadat-előtag bájtonkénti olvasásának közös segédei.

use std::io::{self, Read, Seek, SeekFrom};

use super::MAX_METAADAT_BAJT;

pub(super) fn append_slice(elotag: &mut Vec<u8>, adat: &[u8]) -> bool {
    let Some(uj_hossz) = elotag.len().checked_add(adat.len()) else {
        elotag.clear();
        return false;
    };
    if uj_hossz as u64 > MAX_METAADAT_BAJT {
        elotag.clear();
        return false;
    }
    elotag.extend_from_slice(adat);
    true
}

pub(super) fn append_read<R: Read>(
    olvaso: &mut R,
    elotag: &mut Vec<u8>,
    hossz: usize,
) -> io::Result<bool> {
    let Some(uj_hossz) = elotag.len().checked_add(hossz) else {
        elotag.clear();
        return Ok(false);
    };
    if uj_hossz as u64 > MAX_METAADAT_BAJT {
        elotag.clear();
        return Ok(false);
    }
    let regi_hossz = elotag.len();
    elotag.resize(uj_hossz, 0);
    if !read_exact_or_end(olvaso, &mut elotag[regi_hossz..])? {
        elotag.truncate(regi_hossz);
        return Ok(false);
    }
    Ok(true)
}

pub(super) fn read_exact_or_end<R: Read>(olvaso: &mut R, cel: &mut [u8]) -> io::Result<bool> {
    match olvaso.read_exact(cel) {
        Ok(()) => Ok(true),
        Err(hiba) if hiba.kind() == io::ErrorKind::UnexpectedEof => Ok(false),
        Err(hiba) => Err(hiba),
    }
}

pub(super) fn skip_bytes<R: Seek>(olvaso: &mut R, hossz: u64) -> io::Result<bool> {
    let hely = i64::try_from(hossz).map_err(io::Error::other)?;
    olvaso.seek(SeekFrom::Current(hely))?;
    Ok(true)
}
