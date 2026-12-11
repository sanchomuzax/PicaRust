//! A PMP és thumbindex UTF-8 helyettesítési figyelmeztetései.

use std::path::Path;

use crate::pmp_python_repr::bajt_repr;

#[derive(Clone, Copy)]
pub(crate) enum Utf8HibaTipus {
    PmpErtek,
    ThumbindexNev,
}

pub(crate) fn decode_with_warning(
    raw: &[u8],
    path: &Path,
    tipus: Utf8HibaTipus,
    figyelmeztetes: impl FnOnce(&str),
) -> String {
    match std::str::from_utf8(raw) {
        Ok(szoveg) => szoveg.to_string(),
        Err(_) => {
            let hiba = match tipus {
                Utf8HibaTipus::PmpErtek => format!(
                    "Nem UTF-8 érték a(z) {} fájlban: a nem dekódolható bájtok helyettesítő karakterrel (U+FFFD) kerülnek be: {}",
                    path.display(),
                    bajt_repr(raw)
                ),
                Utf8HibaTipus::ThumbindexNev => format!(
                    "Nem UTF-8 fájlnév a(z) {} thumbindexben: a nem dekódolható bájtok helyettesítő karakterrel (U+FFFD) kerülnek be: {}",
                    path.display(),
                    bajt_repr(raw)
                ),
            };
            figyelmeztetes(&hiba);
            String::from_utf8_lossy(raw).into_owned()
        }
    }
}

#[cfg(test)]
#[path = "pmp_utf8_450_tesztek.rs"]
mod pmp_utf8_450_tesztek;
