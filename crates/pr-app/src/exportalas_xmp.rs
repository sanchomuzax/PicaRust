//! Az export XMP-csomagjainak létrehozása és szűrése a PicasaPy szerint:
//! - Hiányzó XMP létrehozása (metaadat nélkülinél teljes `copy_signature`,
//!   EXIF-esnél csak `xmp:ModifyDate`).
//! - Meglévő XMP frissítése: `xmp:ModifyDate`/`xap:ModifyDate` frissül, és az
//!   `exif:` névtérből csak a `DateTimeOriginal` és a `DateTimeDigitized` marad.

use std::collections::HashMap;

const NS_XMP: &str = "http://ns.adobe.com/xap/1.0/";
const NS_XMP_G_IMG: &str = "http://ns.adobe.com/xap/1.0/g/img/";
const NS_EXIF: &str = "http://ns.adobe.com/exif/1.0/";
const NS_RDF: &str = "http://www.w3.org/1999/02/22-rdf-syntax-ns#";
const XPACKET_KEZDET: &str = "<?xpacket begin=\"\u{feff}\" id=\"W5M0MpCehiHzreSzNTczkc9d\"?>\n";
const XPACKET_VEG: &str = "\n<?xpacket end=\"w\"?>";

/// Metaadat nélküli (se EXIF, se XMP) forráshoz teljes XMP-csomag.
pub(super) fn uj_xmp_teljes(most_xmp: &str, felvetel_xmp: Option<&str>) -> Vec<u8> {
    let eredeti = felvetel_xmp
        .map(|ido| format!("\n    exif:DateTimeOriginal=\"{ido}\""))
        .unwrap_or_default();
    format!(
        "{XPACKET_KEZDET}<x:xmpmeta xmlns:x=\"adobe:ns:meta/\">\n \
         <rdf:RDF xmlns:rdf=\"http://www.w3.org/1999/02/22-rdf-syntax-ns#\">\n  \
         <rdf:Description rdf:about=\"\"\n    \
         xmlns:xmp=\"{NS_XMP}\"\n    \
         xmlns:dc=\"http://purl.org/dc/elements/1.1/\"\n    \
         xmlns:exif=\"{NS_EXIF}\"\n    \
         xmp:ModifyDate=\"{most_xmp}\"{eredeti}>\n   \
         <dc:creator><rdf:Seq><rdf:li>PicaRust</rdf:li></rdf:Seq></dc:creator>\n  \
         </rdf:Description>\n \
         </rdf:RDF>\n\
         </x:xmpmeta>{XPACKET_VEG}"
    )
    .into_bytes()
}

/// EXIF-es, XMP nélküli forráshoz minimális XMP-csomag csak `xmp:ModifyDate`-tel.
pub(super) fn uj_xmp_modositas(most_xmp: &str) -> Vec<u8> {
    format!(
        "{XPACKET_KEZDET}<x:xmpmeta xmlns:x=\"adobe:ns:meta/\">\n \
         <rdf:RDF xmlns:rdf=\"http://www.w3.org/1999/02/22-rdf-syntax-ns#\">\n  \
         <rdf:Description rdf:about=\"\"\n    \
         xmlns:xmp=\"{NS_XMP}\"\n    \
         xmp:ModifyDate=\"{most_xmp}\"/>\n \
         </rdf:RDF>\n\
         </x:xmpmeta>{XPACKET_VEG}"
    )
    .into_bytes()
}

/// A meglévő XMP frissítése és az `exif:` névtér szűrése. Hibás vagy hiányos
/// csomagnál `None` (a forrás XMP-je változatlanul megy át).
pub(super) fn frissitett_xmp(csomag: &[u8], most: &str) -> Option<Vec<u8>> {
    let nyers = std::str::from_utf8(csomag).ok()?;
    let kezd = nyers.find("<x:xmpmeta")?;
    let zar = nyers.rfind("</x:xmpmeta>")?;
    let veg = zar + "</x:xmpmeta>".len();
    if kezd >= veg {
        return None;
    }
    let torzs = &nyers[kezd..veg];
    let mut allapot = XmpFeldolgozo::uj(most);
    let mut kesz = allapot.feldolgoz(torzs)?;
    if !allapot.modositva {
        allapot.beszur_modify_date(&mut kesz)?;
    }
    Some(format!("{XPACKET_KEZDET}{kesz}{XPACKET_VEG}").into_bytes())
}

struct XmpFeldolgozo<'a> {
    most: &'a str,
    modositva: bool,
    nevterek: Vec<HashMap<String, String>>,
    elem_verem: Vec<ElemKontextus>,
    elso_leiras_hely: Option<usize>,
    elso_leiras_xmp_elotag: Option<String>,
    elso_leiras_xmp_foglalt: bool,
}

#[derive(Clone)]
struct ElemKontextus {
    nev: String,
    leiras_e: bool,
}

impl<'a> XmpFeldolgozo<'a> {
    fn uj(most: &'a str) -> Self {
        let mut alap = HashMap::new();
        alap.insert("xmp".to_owned(), NS_XMP.to_owned());
        alap.insert("xap".to_owned(), NS_XMP.to_owned());
        alap.insert("exif".to_owned(), NS_EXIF.to_owned());
        alap.insert("rdf".to_owned(), NS_RDF.to_owned());
        Self {
            most,
            modositva: false,
            nevterek: vec![alap],
            elem_verem: Vec::new(),
            elso_leiras_hely: None,
            elso_leiras_xmp_elotag: None,
            elso_leiras_xmp_foglalt: false,
        }
    }

    fn uri_elem<'s, 'n>(&'s self, nev: &'n str) -> Option<(&'s str, &'n str)> {
        let (elotag, helyi) = nev.split_once(':').unwrap_or(("", nev));
        let uri = self
            .nevterek
            .iter()
            .rev()
            .find_map(|m| m.get(elotag))
            .map(String::as_str)?;
        Some((uri, helyi))
    }

    fn uri_attr<'s, 'n>(&'s self, nev: &'n str) -> Option<(&'s str, &'n str)> {
        let (elotag, helyi) = nev.split_once(':')?;
        let uri = self
            .nevterek
            .iter()
            .rev()
            .find_map(|m| m.get(elotag))
            .map(String::as_str)?;
        Some((uri, helyi))
    }

    fn xmp_elotag_hatokorben(&self) -> (Option<String>, bool) {
        let mut xmp_elotag = None;
        let mut xmp_foglalt = false;
        let mut latott_kulcsok = std::collections::HashSet::new();
        for reteg in self.nevterek.iter().rev() {
            for (k, v) in reteg {
                if !latott_kulcsok.insert(k.as_str()) || k.is_empty() {
                    continue;
                }
                if v == NS_XMP && xmp_elotag.is_none() {
                    xmp_elotag = Some(k.clone());
                } else if k == "xmp" && v != NS_XMP {
                    xmp_foglalt = true;
                }
            }
        }
        // az alapértelmezett térkép "xmp"/"xap" előtagját csak akkor használjuk,
        // ha a dokumentumban ténylegesen deklarálva van vagy nincs ütközés
        let deklaralt = self.nevterek.iter().skip(1).any(|m| {
            xmp_elotag
                .as_deref()
                .is_some_and(|p| m.get(p).is_some_and(|u| u == NS_XMP))
        });
        (deklaralt.then_some(xmp_elotag).flatten(), xmp_foglalt)
    }

    fn beszur_modify_date(&self, szoveg: &mut String) -> Option<()> {
        let hely = self.elso_leiras_hely?;
        let beszur = match &self.elso_leiras_xmp_elotag {
            Some(p) => format!(" {p}:ModifyDate=\"{}\"", self.most),
            None => {
                let p = if self.elso_leiras_xmp_foglalt {
                    "xmp0"
                } else {
                    "xmp"
                };
                format!(" xmlns:{p}=\"{NS_XMP}\" {p}:ModifyDate=\"{}\"", self.most)
            }
        };
        szoveg.insert_str(hely, &beszur);
        Some(())
    }

    fn leiras_belul(&self) -> bool {
        self.elem_verem.last().is_some_and(|e| e.leiras_e)
    }

    fn feldolgoz(&mut self, torzs: &str) -> Option<String> {
        let mut ki = String::with_capacity(torzs.len());
        let mut pos = 0usize;
        let mut kihagy_melyseg: usize = 0;
        let mut modify_elem_nyitva = false;

        while pos < torzs.len() {
            let rest = &torzs[pos..];
            if !rest.starts_with('<') {
                let kov = rest.find('<').unwrap_or(rest.len());
                if kihagy_melyseg == 0 && !modify_elem_nyitva {
                    ki.push_str(&rest[..kov]);
                }
                pos += kov;
                continue;
            }
            if rest.starts_with("<!--") {
                let veg = rest.find("-->")? + 3;
                if kihagy_melyseg == 0 && !modify_elem_nyitva {
                    ki.push_str(&rest[..veg]);
                }
                pos += veg;
                continue;
            }
            if rest.starts_with("<![CDATA[") {
                let veg = rest.find("]]>")? + 3;
                if kihagy_melyseg == 0 && !modify_elem_nyitva {
                    ki.push_str(&rest[..veg]);
                }
                pos += veg;
                continue;
            }
            if rest.starts_with("<?") {
                let veg = rest.find("?>")? + 2;
                if kihagy_melyseg == 0 && !modify_elem_nyitva {
                    ki.push_str(&rest[..veg]);
                }
                pos += veg;
                continue;
            }

            let veg = tag_vege(rest)?;
            let teljes_tag = &rest[..=veg];
            pos += veg + 1;

            if teljes_tag.starts_with("</") {
                let nev = teljes_tag[2..teljes_tag.len() - 1].trim();
                let utolso = self.elem_verem.pop()?;
                if utolso.nev != nev {
                    return None;
                }
                self.nevterek.pop();
                if kihagy_melyseg > 0 {
                    kihagy_melyseg -= 1;
                    continue;
                }
                if modify_elem_nyitva {
                    ki.push_str(self.most);
                    self.modositva = true;
                    modify_elem_nyitva = false;
                }
                ki.push_str(teljes_tag);
                continue;
            }

            let onzaro = teljes_tag.ends_with("/>");
            let belul = &teljes_tag[1..teljes_tag.len() - if onzaro { 2 } else { 1 }];
            let (nev, attr_str) = bont_tag_nev(belul)?;
            let ElemzettAttribok {
                nevterek: uj_ns,
                attribok,
            } = elemez_attribok(attr_str)?;
            self.nevterek.push(uj_ns);

            if kihagy_melyseg > 0 {
                if onzaro {
                    self.nevterek.pop();
                } else {
                    kihagy_melyseg += 1;
                    self.elem_verem.push(ElemKontextus {
                        nev: nev.to_owned(),
                        leiras_e: false,
                    });
                }
                continue;
            }

            let szulo_leiras = self.leiras_belul();
            let mut modify_onzaro = false;
            if szulo_leiras {
                let szurt_elem = if let Some((uri, helyi)) = self.uri_elem(nev) {
                    if (uri == NS_EXIF
                        && !matches!(helyi, "DateTimeOriginal" | "DateTimeDigitized"))
                        || (uri == NS_XMP && helyi == "Thumbnails")
                        || uri == NS_XMP_G_IMG
                    {
                        Some(false)
                    } else if uri == NS_XMP && helyi == "ModifyDate" {
                        Some(true)
                    } else {
                        None
                    }
                } else {
                    None
                };
                if let Some(false) = szurt_elem {
                    if onzaro {
                        self.nevterek.pop();
                    } else {
                        kihagy_melyseg = 1;
                        self.elem_verem.push(ElemKontextus {
                            nev: nev.to_owned(),
                            leiras_e: false,
                        });
                    }
                    continue;
                }
                if let Some(true) = szurt_elem {
                    if onzaro {
                        modify_onzaro = true;
                    } else {
                        modify_elem_nyitva = true;
                    }
                }
            }

            let leiras_e = self.uri_elem(nev) == Some((NS_RDF, "Description"));
            ki.push('<');
            ki.push_str(nev);
            if leiras_e && self.elso_leiras_hely.is_none() {
                self.elso_leiras_hely = Some(ki.len());
                let (elotag, foglalt) = self.xmp_elotag_hatokorben();
                self.elso_leiras_xmp_elotag = elotag;
                self.elso_leiras_xmp_foglalt = foglalt;
            }
            for (k, idezo, v) in attribok {
                if leiras_e {
                    let attr_akcio = self.uri_attr(k).and_then(|(uri, helyi)| {
                        if (uri == NS_EXIF
                            && !matches!(helyi, "DateTimeOriginal" | "DateTimeDigitized"))
                            || (uri == NS_XMP && helyi == "Thumbnails")
                            || uri == NS_XMP_G_IMG
                        {
                            Some(false)
                        } else if uri == NS_XMP && helyi == "ModifyDate" {
                            Some(true)
                        } else {
                            None
                        }
                    });
                    if let Some(false) = attr_akcio {
                        continue;
                    }
                    if let Some(true) = attr_akcio {
                        ki.push(' ');
                        ki.push_str(k);
                        ki.push('=');
                        ki.push(idezo);
                        ki.push_str(self.most);
                        ki.push(idezo);
                        self.modositva = true;
                        continue;
                    }
                }
                ki.push(' ');
                ki.push_str(k);
                ki.push('=');
                ki.push(idezo);
                ki.push_str(v);
                ki.push(idezo);
            }
            if modify_onzaro {
                ki.push('>');
                ki.push_str(self.most);
                ki.push_str("</");
                ki.push_str(nev);
                ki.push('>');
                self.modositva = true;
                self.nevterek.pop();
            } else if onzaro {
                ki.push_str("/>");
                self.nevterek.pop();
            } else {
                ki.push('>');
                self.elem_verem.push(ElemKontextus {
                    nev: nev.to_owned(),
                    leiras_e,
                });
            }
        }

        if !self.elem_verem.is_empty()
            || kihagy_melyseg != 0
            || modify_elem_nyitva
            || self.elso_leiras_hely.is_none()
        {
            return None;
        }
        Some(ki)
    }
}

fn tag_vege(s: &str) -> Option<usize> {
    let mut idezo: Option<char> = None;
    for (i, ch) in s.char_indices() {
        match idezo {
            Some(q) if ch == q => idezo = None,
            Some(_) => {}
            None if ch == '"' || ch == '\'' => idezo = Some(ch),
            None if ch == '>' => return Some(i),
            None => {}
        }
    }
    None
}

fn bont_tag_nev(s: &str) -> Option<(&str, &str)> {
    let s = s.trim();
    if s.is_empty() {
        return None;
    }
    let veg = s.find(|c: char| c.is_ascii_whitespace()).unwrap_or(s.len());
    Some((&s[..veg], &s[veg..]))
}

struct ElemzettAttribok<'a> {
    nevterek: HashMap<String, String>,
    attribok: Vec<(&'a str, char, &'a str)>,
}

fn elemez_attribok(s: &str) -> Option<ElemzettAttribok<'_>> {
    let mut ns = HashMap::new();
    let mut attribok = Vec::new();
    let mut pos = 0usize;
    let b = s.as_bytes();
    while pos < b.len() {
        while pos < b.len() && b[pos].is_ascii_whitespace() {
            pos += 1;
        }
        if pos >= b.len() {
            break;
        }
        let nev_kezd = pos;
        while pos < b.len() && !b[pos].is_ascii_whitespace() && b[pos] != b'=' {
            pos += 1;
        }
        let nev = s.get(nev_kezd..pos)?;
        while pos < b.len() && b[pos].is_ascii_whitespace() {
            pos += 1;
        }
        if pos >= b.len() || b[pos] != b'=' {
            return None;
        }
        pos += 1;
        while pos < b.len() && b[pos].is_ascii_whitespace() {
            pos += 1;
        }
        let idezo = match b.get(pos) {
            Some(b'"') => '"',
            Some(b'\'') => '\'',
            _ => return None,
        };
        pos += 1;
        let ert_kezd = pos;
        while pos < b.len() && b[pos] != idezo as u8 {
            pos += 1;
        }
        if pos >= b.len() {
            return None;
        }
        let ertek = s.get(ert_kezd..pos)?;
        pos += 1;
        if nev == "xmlns" {
            ns.insert(String::new(), ertek.to_owned());
        } else if let Some(elotag) = nev.strip_prefix("xmlns:") {
            ns.insert(elotag.to_owned(), ertek.to_owned());
        }
        attribok.push((nev, idezo, ertek));
    }
    Some(ElemzettAttribok {
        nevterek: ns,
        attribok,
    })
}

const IDOBELYEG_XMP_MERET: usize = 509;
const IDOBELYEG_XMP_VEG: &str = "<?xpacket end=\"w\"?>";

/// Dátummódosítás XMP-csomagja a PicasaPy `timestamp_metadata.py` szerint: meglévő csomagnál az
/// `exif:DateTimeOriginal` frissítése vagy beszúrása, hiányzó csomagnál az 509 bájtos sablon.
pub(crate) fn idobelyeg_xmp(csomag: Option<&[u8]>, felvetel_iso: &str) -> Option<Vec<u8>> {
    match csomag {
        None => {
            let torzs = format!(
                "{XPACKET_KEZDET}<x:xmpmeta xmlns:x=\"adobe:ns:meta/\">\n \
                 <rdf:RDF xmlns:rdf=\"{NS_RDF}\">\n  \
                 <rdf:Description rdf:about=\"\"\n    \
                 xmlns:exif=\"{NS_EXIF}\"\n    \
                 exif:DateTimeOriginal=\"{felvetel_iso}\"/>\n \
                 </rdf:RDF>\n\
                 </x:xmpmeta>\n"
            );
            let kitoltes =
                IDOBELYEG_XMP_MERET.checked_sub(torzs.len() + IDOBELYEG_XMP_VEG.len())?;
            let mut ki = torzs.into_bytes();
            ki.resize(ki.len() + kitoltes, b' ');
            ki.extend_from_slice(IDOBELYEG_XMP_VEG.as_bytes());
            Some(ki)
        }
        Some(nyers_bajtok) => {
            let nyers = std::str::from_utf8(nyers_bajtok).ok()?;
            let kezd = nyers.find("<x:xmpmeta")?;
            let zar = nyers.rfind("</x:xmpmeta>")?;
            let veg = zar + "</x:xmpmeta>".len();
            if kezd >= veg {
                return None;
            }
            let torzs = &nyers[kezd..veg];
            let friss = xmp_exif_datum_frissitve(torzs, felvetel_iso)?;
            let mut ki = Vec::with_capacity(nyers.len() + 64);
            ki.extend_from_slice(&nyers.as_bytes()[..kezd]);
            ki.extend_from_slice(friss.as_bytes());
            ki.extend_from_slice(&nyers.as_bytes()[veg..]);
            Some(ki)
        }
    }
}

fn xmp_exif_datum_frissitve(torzs: &str, felvetel_iso: &str) -> Option<String> {
    let mut ki = String::with_capacity(torzs.len() + 64);
    let mut pos = 0usize;
    let mut nevterek: Vec<HashMap<String, String>> = vec![HashMap::from([
        ("xmp".to_owned(), NS_XMP.to_owned()),
        ("exif".to_owned(), NS_EXIF.to_owned()),
        ("rdf".to_owned(), NS_RDF.to_owned()),
    ])];
    let mut elem_verem: Vec<String> = Vec::new();
    let mut frissitve = false;
    let mut elem_nyitva = false;
    let mut elso_leiras: Option<(usize, String, bool)> = None;

    let elotag_uri = |verem: &[HashMap<String, String>], elotag: &str| -> Option<String> {
        verem.iter().rev().find_map(|ns| ns.get(elotag).cloned())
    };
    let exif_nev_e = |verem: &[HashMap<String, String>], nev: &str| -> bool {
        let Some((elotag, helyi)) = nev.split_once(':') else {
            return false;
        };
        helyi == "DateTimeOriginal" && elotag_uri(verem, elotag).as_deref() == Some(NS_EXIF)
    };
    let rdf_leiras_e = |verem: &[HashMap<String, String>], nev: &str| -> bool {
        let Some((elotag, helyi)) = nev.split_once(':') else {
            return false;
        };
        helyi == "Description" && elotag_uri(verem, elotag).as_deref() == Some(NS_RDF)
    };

    while pos < torzs.len() {
        let rest = &torzs[pos..];
        if !rest.starts_with('<') {
            let kov = rest.find('<').unwrap_or(rest.len());
            if !elem_nyitva {
                ki.push_str(&rest[..kov]);
            }
            pos += kov;
            continue;
        }
        if rest.starts_with("<!--") {
            let v = rest.find("-->")? + 3;
            ki.push_str(&rest[..v]);
            pos += v;
            continue;
        }
        if rest.starts_with("<![CDATA[") {
            let v = rest.find("]]>")? + 3;
            ki.push_str(&rest[..v]);
            pos += v;
            continue;
        }
        if rest.starts_with("<?") {
            let v = rest.find("?>")? + 2;
            ki.push_str(&rest[..v]);
            pos += v;
            continue;
        }
        let v = tag_vege(rest)?;
        let teljes = &rest[..=v];
        pos += v + 1;

        if teljes.starts_with("</") {
            let nev = teljes[2..teljes.len() - 1].trim();
            if elem_verem.pop().as_deref() != Some(nev) {
                return None;
            }
            nevterek.pop();
            if elem_nyitva {
                ki.push_str(felvetel_iso);
                frissitve = true;
                elem_nyitva = false;
            }
            ki.push_str(teljes);
            continue;
        }

        let onzaro = teljes.ends_with("/>");
        let belul = &teljes[1..teljes.len() - if onzaro { 2 } else { 1 }];
        let (nev, attr_str) = bont_tag_nev(belul)?;
        let ElemzettAttribok {
            nevterek: uj_ns,
            attribok,
        } = elemez_attribok(attr_str)?;
        nevterek.push(uj_ns);

        if rdf_leiras_e(&nevterek, nev) && elso_leiras.is_none() {
            let exif_hasznalhato = elotag_uri(&nevterek, "exif").is_none_or(|uri| uri == NS_EXIF);
            elso_leiras = Some((
                ki.len() + 1 + nev.len(),
                if exif_hasznalhato {
                    "exif".to_owned()
                } else {
                    "exif0".to_owned()
                },
                elotag_uri(&nevterek, "exif").as_deref() == Some(NS_EXIF),
            ));
        }

        if exif_nev_e(&nevterek, nev) && !onzaro {
            ki.push('<');
            ki.push_str(nev);
            for (k, q, val) in &attribok {
                ki.push(' ');
                ki.push_str(k);
                ki.push('=');
                ki.push(*q);
                ki.push_str(val);
                ki.push(*q);
            }
            ki.push('>');
            elem_nyitva = true;
            elem_verem.push(nev.to_owned());
            continue;
        }

        ki.push('<');
        ki.push_str(nev);
        for (k, q, val) in attribok {
            ki.push(' ');
            ki.push_str(k);
            ki.push('=');
            ki.push(q);
            if exif_nev_e(&nevterek, k) {
                ki.push_str(felvetel_iso);
                frissitve = true;
            } else {
                ki.push_str(val);
            }
            ki.push(q);
        }
        if onzaro {
            ki.push_str("/>");
            nevterek.pop();
        } else {
            ki.push('>');
            elem_verem.push(nev.to_owned());
        }
    }

    if !elem_verem.is_empty() || elem_nyitva {
        return None;
    }
    if !frissitve {
        let (hely, elotag, van_ns) = elso_leiras?;
        let ns_resz = if van_ns {
            String::new()
        } else {
            format!(" xmlns:{elotag}=\"{NS_EXIF}\"")
        };
        let beszur = format!("{ns_resz} {elotag}:DateTimeOriginal=\"{felvetel_iso}\"");
        ki.insert_str(hely, &beszur);
    }
    Some(ki)
}
