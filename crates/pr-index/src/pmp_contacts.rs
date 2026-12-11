//! A Picasa központi kontaktfájljának mért XML-alakjai.

use std::collections::HashMap;

#[derive(Default)]
struct Elem {
    nev: String,
    attrib: HashMap<String, String>,
    szoveg: String,
    gyerekek: Vec<Elem>,
}

struct Ovaso<'a> {
    xml: &'a str,
    hely: usize,
}

pub(crate) struct BeolvasottKontakt {
    pub(crate) person_id: String,
    pub(crate) name: String,
    pub(crate) gaia_id: String,
    pub(crate) modified_time: String,
    pub(crate) local_contact: String,
}

pub(crate) fn contact_names(xml: &str) -> Result<HashMap<String, String>, ()> {
    let mut nevek = HashMap::new();
    for elem in parse_contact_entries(xml)? {
        nevek.insert(crate::casefold::casefold(&elem.person_id), elem.name);
    }
    Ok(nevek)
}

pub(crate) fn parse_contact_entries(xml: &str) -> Result<Vec<BeolvasottKontakt>, ()> {
    // A PicasaPy (Python `ElementTree`) egyetlen kezdő bájtsorrend-jelet (BOM) elfogad.
    let xml = xml.strip_prefix('\u{feff}').unwrap_or(xml);
    let gyoker = Ovaso { xml, hely: 0 }.dokumentum()?;
    let mut bejegyzesek = Vec::new();
    if local_name(&gyoker.nev) == "contacts" {
        for kontakt in gyoker
            .gyerekek
            .iter()
            .filter(|elem| local_name(&elem.nev) == "contact")
        {
            let id = kontakt.attrib.get("id").map_or("", String::as_str).trim();
            let nev = kontakt.attrib.get("name").map_or("", String::as_str).trim();
            if !id.is_empty() && !nev.is_empty() {
                bejegyzesek.push(BeolvasottKontakt {
                    person_id: id.to_string(),
                    name: nev.to_string(),
                    gaia_id: String::new(),
                    modified_time: kontakt
                        .attrib
                        .get("modified_time")
                        .map_or("", String::as_str)
                        .trim()
                        .to_string(),
                    local_contact: kontakt
                        .attrib
                        .get("local_contact")
                        .map_or("", String::as_str)
                        .trim()
                        .to_string(),
                });
            }
        }
        return Ok(bejegyzesek);
    }

    for bejegyzes in gyoker
        .gyerekek
        .iter()
        .filter(|elem| local_name(&elem.nev) == "entry")
    {
        let mut id = "";
        let mut nev = "";
        let mut gaia_id = "";
        for mezo in &bejegyzes.gyerekek {
            match local_name(&mezo.nev) {
                "personid2" => id = mezo.szoveg.trim(),
                "fullname" => nev = mezo.szoveg.trim(),
                "gaia_id" => gaia_id = mezo.szoveg.trim(),
                _ => {}
            }
        }
        if !id.is_empty() && !nev.is_empty() {
            bejegyzesek.push(BeolvasottKontakt {
                person_id: id.to_string(),
                name: nev.to_string(),
                gaia_id: gaia_id.to_string(),
                modified_time: String::new(),
                local_contact: String::new(),
            });
        }
    }
    Ok(bejegyzesek)
}

fn local_name(nev: &str) -> &str {
    nev.rsplit(':').next().unwrap_or(nev)
}

impl Ovaso<'_> {
    fn dokumentum(mut self) -> Result<Elem, ()> {
        self.vezerlo_kihagyasa()?;
        let gyoker = self.elem()?;
        self.vezerlo_kihagyasa()?;
        if self.hely != self.xml.len() {
            return Err(());
        }
        Ok(gyoker)
    }

    fn elem(&mut self) -> Result<Elem, ()> {
        self.elvar("<")?;
        if self.maradek().starts_with(['/', '!', '?']) {
            return Err(());
        }
        let nev = self.nev()?.to_string();
        let mut elem = Elem {
            nev: nev.clone(),
            ..Elem::default()
        };
        loop {
            self.helykozt_atugor();
            if self.maradek().starts_with("/>") {
                self.hely += 2;
                return Ok(elem);
            }
            if self.maradek().starts_with('>') {
                self.hely += 1;
                break;
            }
            let kulcs = self.nev()?.to_string();
            self.helykozt_atugor();
            self.elvar("=")?;
            self.helykozt_atugor();
            let idezo = self
                .kovetkezo_kar()?
                .filter(|kar| matches!(kar, '\'' | '"'))
                .ok_or(())?;
            self.hely += idezo.len_utf8();
            let kezdet = self.hely;
            let zaras = self.xml[kezdet..].find(idezo).ok_or(())? + kezdet;
            let ertek = &self.xml[kezdet..zaras];
            if ertek.contains('<') {
                return Err(());
            }
            let ertek = ertek.replace("\r\n", " ").replace(['\r', '\n', '\t'], " ");
            let ertek = entitasokat_felold(&ertek)?;
            self.hely = zaras + idezo.len_utf8();
            if elem.attrib.insert(kulcs, ertek).is_some() {
                return Err(());
            }
        }

        // az ElementTree `.text` csak az első gyerekelem előtti szöveg, a többi a gyerek `tail`-je
        loop {
            if self.maradek().starts_with("</") {
                self.hely += 2;
                let zaronev = self.nev()?;
                if zaronev != nev {
                    return Err(());
                }
                self.helykozt_atugor();
                self.elvar(">")?;
                return Ok(elem);
            }
            if self.maradek().starts_with("<!--") {
                self.vezerlo_vegeig("-->")?;
            } else if self.maradek().starts_with("<?") {
                self.vezerlo_vegeig("?>")?;
            } else if self.maradek().starts_with("<![CDATA[") {
                self.hely += "<![CDATA[".len();
                let kezdet = self.hely;
                let vege = self.xml[kezdet..].find("]]>").ok_or(())? + kezdet;
                if elem.gyerekek.is_empty() {
                    elem.szoveg
                        .push_str(&sortores_egyseges(&self.xml[kezdet..vege]));
                }
                self.hely = vege + "]]>".len();
            } else if self.maradek().starts_with("<!") {
                return Err(());
            } else if self.maradek().starts_with('<') {
                elem.gyerekek.push(self.elem()?);
            } else {
                let kezdet = self.hely;
                let vege = self.xml[kezdet..]
                    .find('<')
                    .map_or(self.xml.len(), |hely| kezdet + hely);
                // a feloldás a gyerek utáni szövegen is fut: a hibás entitás ott is hiba
                let szoveg = entitasokat_felold(&sortores_egyseges(&self.xml[kezdet..vege]))?;
                if elem.gyerekek.is_empty() {
                    elem.szoveg.push_str(&szoveg);
                }
                self.hely = vege;
            }
        }
    }

    fn nev(&mut self) -> Result<&str, ()> {
        let kezdet = self.hely;
        let mut elso = true;
        while let Some(kar) = self.kovetkezo_kar()? {
            let jo = if elso {
                kar.is_ascii_alphabetic() || matches!(kar, '_' | ':')
            } else {
                kar.is_ascii_alphanumeric() || matches!(kar, '_' | ':' | '-' | '.')
            };
            if !jo {
                break;
            }
            self.hely += kar.len_utf8();
            elso = false;
        }
        if elso {
            Err(())
        } else {
            Ok(&self.xml[kezdet..self.hely])
        }
    }

    fn vezerlo_kihagyasa(&mut self) -> Result<(), ()> {
        loop {
            self.helykozt_atugor();
            if self.maradek().starts_with("<!--") {
                self.vezerlo_vegeig("-->")?;
            } else if self.maradek().starts_with("<?") {
                self.vezerlo_vegeig("?>")?;
            } else {
                return Ok(());
            }
        }
    }

    fn vezerlo_vegeig(&mut self, vege: &str) -> Result<(), ()> {
        let kezdet = self.hely + if vege == "-->" { 4 } else { 2 };
        let zaro = self.xml[kezdet..].find(vege).ok_or(())? + kezdet;
        self.hely = zaro + vege.len();
        Ok(())
    }

    fn elvar(&mut self, resz: &str) -> Result<(), ()> {
        if self.maradek().starts_with(resz) {
            self.hely += resz.len();
            Ok(())
        } else {
            Err(())
        }
    }

    fn helykozt_atugor(&mut self) {
        while self
            .kovetkezo_kar()
            .is_ok_and(|kar| kar.is_some_and(char::is_whitespace))
        {
            self.hely += self
                .kovetkezo_kar()
                .ok()
                .flatten()
                .map_or(0, char::len_utf8);
        }
    }

    fn kovetkezo_kar(&self) -> Result<Option<char>, ()> {
        Ok(self.maradek().chars().next())
    }

    fn maradek(&self) -> &str {
        &self.xml[self.hely..]
    }
}

/// Az XML sortörés-egységesítése (az entitásként írt `&#13;` ezen kívül marad).
fn sortores_egyseges(szoveg: &str) -> String {
    szoveg.replace("\r\n", "\n").replace('\r', "\n")
}

fn entitasokat_felold(szoveg: &str) -> Result<String, ()> {
    let mut eredmeny = String::with_capacity(szoveg.len());
    let mut hatralevo = szoveg;
    while let Some(kezdet) = hatralevo.find('&') {
        eredmeny.push_str(&hatralevo[..kezdet]);
        let entitaskezdet = kezdet + 1;
        let vege = hatralevo[entitaskezdet..].find(';').ok_or(())? + entitaskezdet;
        let entitas = &hatralevo[entitaskezdet..vege];
        let karakter = match entitas {
            "quot" => '"',
            "apos" => '\'',
            "lt" => '<',
            "gt" => '>',
            "amp" => '&',
            entitas if entitas.starts_with("#x") || entitas.starts_with("#X") => {
                char::from_u32(u32::from_str_radix(&entitas[2..], 16).map_err(|_| ())?).ok_or(())?
            }
            entitas if entitas.starts_with('#') => {
                char::from_u32(entitas[1..].parse::<u32>().map_err(|_| ())?).ok_or(())?
            }
            _ => return Err(()),
        };
        eredmeny.push(karakter);
        hatralevo = &hatralevo[vege + 1..];
    }
    eredmeny.push_str(hatralevo);
    Ok(eredmeny)
}
