//! A dátummódosítás XMP-csomagja (#912): a PicasaPy `timestamp_metadata.py` szerint.
//!
//! A meglévő csomag szövegében cserél és szúr be, a többi bájt változatlan. A PicasaPy az egész
//! fát szerializálja újra; a kettő tartalmilag azonos (a próbák XML-elemzővel vetik össze).

use std::collections::HashMap;

use super::{bont_tag_nev, elemez_attribok, tag_vege, ElemzettAttribok};
use super::{NS_EXIF, NS_RDF, XPACKET_KEZDET};

const UJ_CSOMAG_MERET: usize = 509;
const UJ_CSOMAG_VEG: &str = "<?xpacket end=\"w\"?>";
const NS_XML: &str = "http://www.w3.org/XML/1998/namespace";

/// Meglévő csomagnál az `exif:DateTimeOriginal` frissítése vagy beszúrása, hiányzó csomagnál az
/// 509 bájtos sablon. `None`: a csomag nem értelmezhető vagy nincs `xmpmeta` gyökere, a hívó
/// érintetlenül hagyja.
pub(crate) fn idobelyeg_xmp(csomag: Option<&[u8]>, felvetel_iso: &str) -> Option<Vec<u8>> {
    let Some(nyers_bajtok) = csomag else {
        return uj_csomag(felvetel_iso);
    };
    let (kezd, veg) = gyoker_hatarai(nyers_bajtok)?;
    // csak a gyökérnek kell UTF-8-nak lennie: a körülötte álló bájtok változatlanul maradnak,
    // ahogy a PicasaPy is meghagyja őket (mérve: `xmp_kivuli_bajt_*`)
    let gyoker = std::str::from_utf8(nyers_bajtok.get(kezd..veg)?).ok()?;
    let friss = datum_frissitve(gyoker, felvetel_iso)?;
    Some(
        [
            &nyers_bajtok[..kezd],
            friss.as_bytes(),
            &nyers_bajtok[veg..],
        ]
        .concat(),
    )
}

fn uj_csomag(felvetel_iso: &str) -> Option<Vec<u8>> {
    let torzs = format!(
        "{XPACKET_KEZDET}<x:xmpmeta xmlns:x=\"adobe:ns:meta/\">\n \
         <rdf:RDF xmlns:rdf=\"{NS_RDF}\">\n  \
         <rdf:Description rdf:about=\"\"\n    \
         xmlns:exif=\"{NS_EXIF}\"\n    \
         exif:DateTimeOriginal=\"{felvetel_iso}\"/>\n \
         </rdf:RDF>\n\
         </x:xmpmeta>\n"
    );
    let kitoltes = UJ_CSOMAG_MERET.checked_sub(torzs.len() + UJ_CSOMAG_VEG.len())?;
    let mut ki = torzs.into_bytes();
    ki.resize(ki.len() + kitoltes, b' ');
    ki.extend_from_slice(UJ_CSOMAG_VEG.as_bytes());
    Some(ki)
}

/// A gyökérelem, a `xmpmeta` határai (bármely előtaggal). Nélküle a PicasaPy sem nyúl a
/// csomaghoz (mérve: `xmp_gyoker_nelkul_*`).
fn gyoker_hatarai(nyers: &[u8]) -> Option<(usize, usize)> {
    let kezdetek = nyers.iter().enumerate().filter(|(_, &b)| b == b'<');
    kezdetek.map(|(hely, _)| hely).find_map(|kezd| {
        let utana = &nyers[kezd + 1..];
        let hossz = utana
            .iter()
            .position(|&b| b.is_ascii_whitespace() || matches!(b, b'>' | b'/'))?;
        let nev = &utana[..hossz];
        if nev.rsplit(|&b| b == b':').next() != Some(b"xmpmeta".as_slice()) {
            return None;
        }
        let zaro = [b"</".as_slice(), nev, b">"].concat();
        let veg = nyers
            .windows(zaro.len())
            .rposition(|ablak| ablak == zaro.as_slice())?
            + zaro.len();
        (veg > kezd).then_some((kezd, veg))
    })
}

type Nevterek = Vec<HashMap<String, String>>;

fn feloldas<'a>(verem: &'a Nevterek, elotag: &str) -> Option<&'a str> {
    verem
        .iter()
        .rev()
        .find_map(|ns| ns.get(elotag))
        .map(String::as_str)
}

/// Igaz, ha a `nev` az adott névtér `helyi` neve (bármely előtaggal).
fn nev_e(verem: &Nevterek, nev: &str, uri: &str, helyi: &str) -> bool {
    let (elotag, sajat) = nev.split_once(':').unwrap_or(("", nev));
    sajat == helyi && feloldas(verem, elotag) == Some(uri)
}

fn elotag_ismert(verem: &Nevterek, nev: &str) -> bool {
    nev.split_once(':')
        .is_none_or(|(elotag, _)| elotag == "xmlns" || feloldas(verem, elotag).is_some())
}

/// Teljes, önmagában érvényes `rdf:Description` a dátummal.
fn uj_leiras(felvetel_iso: &str) -> String {
    format!(
        "<rdf:Description xmlns:rdf=\"{NS_RDF}\" rdf:about=\"\" xmlns:exif=\"{NS_EXIF}\" \
         exif:DateTimeOriginal=\"{felvetel_iso}\"/>"
    )
}

/// Az attribútum beszúrása a meglévő `rdf:Description` elembe, a hatókör névtereivel.
fn datum_attributum(verem: &Nevterek, felvetel_iso: &str) -> String {
    let kotott = verem
        .iter()
        .rev()
        .flat_map(HashMap::keys)
        .find(|elotag| !elotag.is_empty() && feloldas(verem, elotag) == Some(NS_EXIF));
    match kotott {
        Some(elotag) => format!(" {elotag}:DateTimeOriginal=\"{felvetel_iso}\""),
        None => {
            let elotag = if feloldas(verem, "exif").is_none() {
                "exif"
            } else {
                "exif0"
            };
            format!(" xmlns:{elotag}=\"{NS_EXIF}\" {elotag}:DateTimeOriginal=\"{felvetel_iso}\"")
        }
    }
}

/// A bejárás állapota: a kimenet és az, hogy hova kerülhet még dátum.
struct Bejaras<'a> {
    ki: String,
    iso: &'a str,
    nevterek: Nevterek,
    elemek: Vec<String>,
    /// A nyitott dátumelem mélysége: addig a régi szövege nem kerül át.
    datum_melyseg: Option<usize>,
    frissitve: bool,
    /// Az első `rdf:Description` attribútumának helye a kimenetben és a szövege.
    elso_leiras: Option<(usize, String)>,
}

impl Bejaras<'_> {
    fn zaro(&mut self, teljes: &str) -> Option<()> {
        let nev = teljes.get(2..teljes.len() - 1)?.trim();
        if self.elemek.pop().as_deref() != Some(nev) {
            return None;
        }
        if self.datum_melyseg == Some(self.elemek.len()) {
            self.ki.push_str(self.iso);
            self.datum_melyseg = None;
            self.frissitve = true;
        }
        // leírás nélküli csomag: a dátum egy új leírásba kerül, az RDF (vagy a gyökér) végére
        if !self.frissitve && self.elso_leiras.is_none() {
            if nev_e(&self.nevterek, nev, NS_RDF, "RDF") {
                self.ki.push_str(&uj_leiras(self.iso));
                self.frissitve = true;
            } else if self.elemek.is_empty() {
                let leiras = uj_leiras(self.iso);
                self.ki.push_str(&format!(
                    "<rdf:RDF xmlns:rdf=\"{NS_RDF}\">{leiras}</rdf:RDF>"
                ));
                self.frissitve = true;
            }
        }
        self.nevterek.pop();
        self.ki.push_str(teljes);
        Some(())
    }

    fn nyito(&mut self, teljes: &str) -> Option<()> {
        let onzaro = teljes.ends_with("/>");
        let belul = teljes.get(1..teljes.len() - if onzaro { 2 } else { 1 })?;
        let (nev, attr_str) = bont_tag_nev(belul)?;
        let ElemzettAttribok {
            nevterek: uj_ns,
            attribok,
        } = elemez_attribok(attr_str)?;
        self.nevterek.push(uj_ns);
        // deklarálatlan előtag: hibás XML, a PicasaPy elemzője is elutasítja
        if !elotag_ismert(&self.nevterek, nev)
            || attribok
                .iter()
                .any(|(k, _, _)| !elotag_ismert(&self.nevterek, k))
        {
            return None;
        }
        let leiras = nev_e(&self.nevterek, nev, NS_RDF, "Description");
        let datum_elem = nev_e(&self.nevterek, nev, NS_EXIF, "DateTimeOriginal");

        self.ki.push('<');
        self.ki.push_str(nev);
        if leiras && self.elso_leiras.is_none() {
            let szoveg = datum_attributum(&self.nevterek, self.iso);
            self.elso_leiras = Some((self.ki.len(), szoveg));
        }
        for (k, q, ertek) in attribok {
            let datum = leiras && nev_e(&self.nevterek, k, NS_EXIF, "DateTimeOriginal");
            self.frissitve |= datum;
            self.ki.push(' ');
            self.ki.push_str(k);
            self.ki.push('=');
            self.ki.push(q);
            self.ki.push_str(if datum { self.iso } else { ertek });
            self.ki.push(q);
        }

        if !onzaro {
            self.ki.push('>');
            if datum_elem {
                self.datum_melyseg = Some(self.elemek.len());
            }
            self.elemek.push(nev.to_owned());
            return Some(());
        }
        let ures_rdf = !self.frissitve
            && self.elso_leiras.is_none()
            && nev_e(&self.nevterek, nev, NS_RDF, "RDF");
        if datum_elem || ures_rdf {
            let tartalom = if datum_elem {
                self.iso.to_owned()
            } else {
                uj_leiras(self.iso)
            };
            self.ki.push_str(&format!(">{tartalom}</{nev}>"));
            self.frissitve = true;
        } else {
            self.ki.push_str("/>");
        }
        self.nevterek.pop();
        Some(())
    }
}

fn datum_frissitve(torzs: &str, felvetel_iso: &str) -> Option<String> {
    let mut b = Bejaras {
        ki: String::with_capacity(torzs.len() + 256),
        iso: felvetel_iso,
        nevterek: vec![HashMap::from([("xml".to_owned(), NS_XML.to_owned())])],
        elemek: Vec::new(),
        datum_melyseg: None,
        frissitve: false,
        elso_leiras: None,
    };
    let mut pos = 0usize;
    while pos < torzs.len() {
        let rest = &torzs[pos..];
        if !rest.starts_with('<') {
            let kov = rest.find('<').unwrap_or(rest.len());
            if b.datum_melyseg.is_none() {
                b.ki.push_str(&rest[..kov]);
            }
            pos += kov;
            continue;
        }
        let atveendo = [("<!--", "-->"), ("<![CDATA[", "]]>"), ("<?", "?>")]
            .iter()
            .find(|(kezdet, _)| rest.starts_with(kezdet));
        if let Some((_, veg)) = atveendo {
            let v = rest.find(veg)? + veg.len();
            b.ki.push_str(&rest[..v]);
            pos += v;
            continue;
        }
        let v = tag_vege(rest)?;
        let teljes = &rest[..=v];
        pos += v + 1;
        if teljes.starts_with("</") {
            b.zaro(teljes)?;
        } else {
            b.nyito(teljes)?;
        }
    }

    if !b.elemek.is_empty() || b.datum_melyseg.is_some() {
        return None;
    }
    if !b.frissitve {
        let (hely, szoveg) = b.elso_leiras?;
        b.ki.insert_str(hely, &szoveg);
    }
    Some(b.ki)
}
