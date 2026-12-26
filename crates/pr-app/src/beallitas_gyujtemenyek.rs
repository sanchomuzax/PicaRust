//! A mappagyűjtemények tárolt beállításai (#904), a PicasaPy kulcsaival.

/// A saját gyűjtemények nevei, sorrendje és a fejlécek csukott állapota.
pub(crate) const KULCS_SAJAT_GYUJTEMENYEK: &str = "view/collections/custom";
/// A gyűjtemény törlésének és bezárásának „Ne kérdezze meg újra” válasza.
pub(crate) const KULCS_GYUJTEMENY_TORLES: &str = "confirm/removeCollection/remember";
pub(crate) const KULCS_GYUJTEMENY_ZARAS: &str = "view/dontAskOnLastCollectionClose";
/// Az Egyebek szakasz csukott állapota (PicasaPy `collections.py`).
pub(crate) const KULCS_EGYEB_CSUKOTT: &str = "view/collection/other/collapsed";

/// A gyűjtemények tárolt állapota.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub(crate) struct TaroltGyujtemenyek {
    pub(crate) sajat: Option<String>,
    /// Az elhallgattatott kérdések beállításkulcsai.
    pub(crate) elhallgatva: Vec<String>,
    pub(crate) egyeb_csukott: Option<String>,
}

/// Igaz, ha a kulcs a gyűjteményeké volt.
pub(super) fn ertelmez_kulcs(adat: &mut TaroltGyujtemenyek, kulcs: &str, ertek: &str) -> bool {
    match kulcs {
        KULCS_SAJAT_GYUJTEMENYEK => adat.sajat = Some(ertek.to_owned()),
        KULCS_EGYEB_CSUKOTT => adat.egyeb_csukott = Some(ertek.to_owned()),
        KULCS_GYUJTEMENY_TORLES | KULCS_GYUJTEMENY_ZARAS => {
            if ertek == "true" {
                adat.elhallgatva.push(kulcs.to_owned());
            }
        }
        _ => return false,
    }
    true
}
