//! XMP-személynevek és XMP-objektívnév JPEG, PNG, TIFF és WebP képekből.
//!
//! A csomag kinyerése a Pillow `info["xmp"]` szabályait követi:
//! - JPEG-nél az utolsó `http://ns.adobe.com/xap/1.0/` előtagú APP1 szegmens az első `SOS`
//!   jelölőig;
//! - PNG-nél az első `IDAT` előtti, tömörített vagy tömörítetlen szövegdarabok;
//! - TIFF-nél az IFD0 700-as tagja; a 2-es (ASCII) típust a Pillow Latin-1 szövegként adja, a
//!   PicasaPy pedig UTF-8-ra kódolja vissza, ezért a nem ASCII bájtok kétszeresen kódolódnak;
//! - WebP-nél az első `XMP ` RIFF-darab, ha a `VP8X` darab XMP-jelzőbitje be van állítva.
//!
//! Az XML-t saját, korlátos olvasó elemzi az expat 2.6.3 és az `ElementTree` viselkedése szerint
//! (`xml.rs`); a hibás XML üres eredményt ad. Üres az eredmény ott is, ahol a PicasaPy olvasója
//! kivételt dob: ismeretlen kódolásnévnél, PNG-nél a Pillow `getexif()` hibáinál (`getexif.rs`),
//! és TIFF-nél, ha a 700-as tag 2-es típusú, de az IFD0-ban nincs Orientation (274) tag. A mérce a
//! PicasaPy saját környezete: Python 3.12.12, expat 2.6.3, Pillow 12.3.0.
//!
//! Szándékos eltérések a PicasaPytól (zárt hibakezelés, üres eredménnyel):
//! - a mélység (1000), az elemszám (400 ezer) és az XML mérete (32 MiB) korlátos;
//! - a személynevek keresése legfeljebb 8 000 000 elemlátogatást végez (az egymásba ágyazott
//!   régiólisták bejárása ismétlődik), a visszaadott nevek együttes mérete legfeljebb 64 MiB;
//!   bármelyik túllépésénél a teljes névlista üres;
//! - az `aux:Lens` keresésének kerete szintén 8 000 000 elemlátogatás, túllépésnél `None`; a
//!   mostani elemszám-korlát mellett ez a nyilvános függvényeken át nem érhető el;
//! - az `ENTITY` vagy `ATTLIST` deklarációt, illetve `%` hivatkozást tartalmazó DOCTYPE hibás;
//! - a kódolás UTF-8, UTF-16, ISO-8859-1, US-ASCII, `windows-1250`, `windows-1252`,
//!   `iso-8859-2`, `iso-8859-15`, `koi8-r` vagy `macroman` lehet; a Python többi kódlapját (például
//!   `windows-1251`, `cp437`) a PicasaPy olvassa, ez a csomag nem;
//! - a PNG-tömörítés bombái ellen a kibontott bájtok összege korlátos (256 MiB).
//!
//! Eltérés a másik irányba: a sérült képadatú vagy hibás APNG képkocka-vezérlésű PNG-ből a
//! PicasaPy nem ad XMP-adatot, ez a csomag igen, mert a képpontokat és a képkockákat nem ellenőrzi.

mod aux_objektiv;
mod csomag;
mod fa;
mod getexif;
mod inflate;
mod karakter;
mod kodlap;
#[rustfmt::skip]
mod kodlap_tablak;
mod kodolas;
mod png_szoveg;
mod regio;
mod szam;
mod tablak;
mod xml;

use std::borrow::Cow;

const NS_RDF: &str = "http://www.w3.org/1999/02/22-rdf-syntax-ns#";
const NS_MWG: &str = "http://www.metadataworkinggroup.com/schemas/regions/";
const NS_STAREA: &str = "http://ns.adobe.com/xap/1.0/sType/Area#";
const NS_MPRI: &str = "http://ns.microsoft.com/photo/1.2/t/RegionInfo#";
const NS_MPREG: &str = "http://ns.microsoft.com/photo/1.2/t/Region#";
const NS_AUX: &str = "http://ns.adobe.com/exif/1.0/aux/";

/// A kép XMP-csomagja; `None`, ha nincs, a Pillow nem tudná megnyitni a képet, vagy a PicasaPy
/// olvasója elbukna rajta.
pub fn csomag(kep: &[u8]) -> Option<Cow<'_, [u8]>> {
    csomag::kepbol(kep)
}

/// A PNG `Raw profile type exif` szövegéből olvasott EXIF bájtok.
pub(crate) fn png_nyers_profil_exif(kep: &[u8]) -> Option<Vec<u8>> {
    png_szoveg::nyers_profil_exif(kep)
}

/// A személynevek a kép XMP-régióiból, dokumentum-sorrendben.
pub fn szemelynevek(kep: &[u8]) -> Vec<String> {
    csomag(kep).map_or_else(Vec::new, |xmp| csomag_szemelynevek(&xmp))
}

/// Az objektívnév a kép XMP `aux:Lens` értékéből.
pub fn aux_objektiv(kep: &[u8]) -> Option<String> {
    csomag(kep).and_then(|xmp| csomag_aux_objektiv(&xmp))
}

/// A személynevek egy XMP-csomag bájtjaiból; hibás csomagra üres lista.
pub fn csomag_szemelynevek(xmp: &[u8]) -> Vec<String> {
    csomag::elemez(xmp).map_or_else(Vec::new, |fa| regio::szemelynevek(&fa))
}

/// Az objektívnév egy XMP-csomag bájtjaiból; hibás csomagra `None`.
pub fn csomag_aux_objektiv(xmp: &[u8]) -> Option<String> {
    if !xmp.windows(4).any(|ablak| ablak == b"Lens") {
        return None;
    }
    csomag::elemez(xmp).and_then(|fa| aux_objektiv::objektiv(&fa))
}

/// Az XMP-csomag elemfája kanonikus szövegként: előtagok helyett névtér-URI-k, rendezett
/// attribútumok, soronként egy elem a mélységével. Két csomag tartalmi összevetéséhez (#912);
/// hibás XML-re `None`.
pub fn csomag_kanonikus(xmp: &[u8]) -> Option<String> {
    let fa = csomag::elemez(xmp)?;
    let nev = |n: &fa::Nev| match n.uri.and_then(|i| fa.uri_k.get(i)) {
        Some(uri) => format!("{{{uri}}}{}", n.helyi),
        None => n.helyi.clone(),
    };
    let mut sorok = Vec::new();
    let mut verem = vec![(0usize, 0usize)];
    while let Some((index, melyseg)) = verem.pop() {
        let elem = fa.elemek.get(index)?;
        let mut attributumok: Vec<String> = elem
            .attributumok
            .iter()
            .map(|(n, ertek)| format!("{}={ertek}", nev(n)))
            .collect();
        attributumok.sort();
        let szoveg = elem.szoveg.as_deref().map(str::trim).unwrap_or_default();
        sorok.push(format!(
            "{melyseg}|{}|{}|{szoveg}",
            nev(&elem.nev),
            attributumok.join("|")
        ));
        verem.extend(
            elem.gyerekek
                .iter()
                .rev()
                .map(|&gyerek| (gyerek, melyseg + 1)),
        );
    }
    Some(sorok.join("\n"))
}

#[cfg(test)]
mod tests;
