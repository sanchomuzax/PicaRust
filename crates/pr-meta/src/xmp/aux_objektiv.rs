//! Az XMP `aux:Lens` szövege a PicasaPy `_xmp_aux_lens` szerint.

use super::fa::Fa;
use super::karakter::python_levag;
use super::{NS_AUX, NS_RDF};

/// A bejárási keret az elemlátogatásokra.
const BEJARAS_KERET: usize = 8_000_000;

/// Az első `rdf:Description` objektívneve: attribútum, különben az `aux:Lens` gyerek szövege.
/// A szöveg nélküli gyerek a következő leírásra lép; az üres érték `None`.
pub(super) fn objektiv(fa: &Fa) -> Option<String> {
    let mut keret = BEJARAS_KERET;
    for leiras in fa.bejar(0, NS_RDF, "Description", &mut keret)? {
        let ertek = fa
            .attributum(leiras, NS_AUX, "Lens")
            .or_else(|| fa.szoveg(fa.gyerek(leiras, NS_AUX, "Lens")?));
        if let Some(ertek) = ertek {
            let levagott = python_levag(ertek);
            return (!levagott.is_empty()).then(|| levagott.to_owned());
        }
    }
    None
}
