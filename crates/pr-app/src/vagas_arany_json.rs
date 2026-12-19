//! Kis, szigorú JSON-olvasó és -író az egyéni képarányok tárolásához (#552).
//!
//! A tárolt alakot a PicasaPy írja (`json.dumps`), és ugyanezt olvassa vissza; a külső JSON-csomag
//! helyett saját kód van, hogy a függőségi lista és a `Cargo.lock` változatlan maradjon.

/// A beágyazás megengedett mélysége: a sérült vagy rosszindulatú fájl ne tudja elfogyasztani a vermet.
const LEGNAGYOBB_MELYSEG: usize = 16;

#[derive(Debug, Clone, PartialEq)]
pub(super) enum Json {
    Null,
    Logikai(bool),
    Szam(f64),
    Szoveg(String),
    Tomb(Vec<Json>),
    Objektum(Vec<(String, Json)>),
}

impl Json {
    /// Az objektum adott kulcsú mezője; más típusra mindig `None`.
    pub(super) fn mezo(&self, kulcs: &str) -> Option<&Json> {
        match self {
            Self::Objektum(mezok) => mezok.iter().find(|(k, _)| k == kulcs).map(|(_, v)| v),
            _ => None,
        }
    }

    pub(super) fn szoveg(&self) -> Option<&str> {
        match self {
            Self::Szoveg(szoveg) => Some(szoveg),
            _ => None,
        }
    }

    pub(super) fn szam(&self) -> Option<f64> {
        match self {
            Self::Szam(szam) => Some(*szam),
            _ => None,
        }
    }
}

/// A teljes szöveget egyetlen JSON-értékként olvassa; minden szintaktikai hibára `None`.
pub(super) fn ertelmez(szoveg: &str) -> Option<Json> {
    let mut elemzo = Elemzo {
        bajtok: szoveg.as_bytes(),
        hely: 0,
    };
    let ertek = elemzo.ertek(0)?;
    elemzo.szokoz();
    (elemzo.hely == elemzo.bajtok.len()).then_some(ertek)
}

/// JSON szövegliterál idézőjelekkel; az ékezetes betűk változatlanok maradnak.
pub(super) fn szoveg_kiirasa(szoveg: &str) -> String {
    let mut ki = String::with_capacity(szoveg.len() + 2);
    ki.push('"');
    for betu in szoveg.chars() {
        match betu {
            '"' => ki.push_str("\\\""),
            '\\' => ki.push_str("\\\\"),
            '\n' => ki.push_str("\\n"),
            '\r' => ki.push_str("\\r"),
            '\t' => ki.push_str("\\t"),
            kontroll if u32::from(kontroll) < 0x20 => {
                ki.push_str(&format!("\\u{:04x}", u32::from(kontroll)));
            }
            egyeb => ki.push(egyeb),
        }
    }
    ki.push('"');
    ki
}

struct Elemzo<'a> {
    bajtok: &'a [u8],
    hely: usize,
}

impl Elemzo<'_> {
    fn szokoz(&mut self) {
        while matches!(
            self.bajtok.get(self.hely),
            Some(b' ' | b'\t' | b'\n' | b'\r')
        ) {
            self.hely += 1;
        }
    }

    fn jel(&mut self, jel: u8) -> Option<()> {
        (self.bajtok.get(self.hely) == Some(&jel)).then(|| self.hely += 1)
    }

    fn ertek(&mut self, melyseg: usize) -> Option<Json> {
        if melyseg > LEGNAGYOBB_MELYSEG {
            return None;
        }
        self.szokoz();
        match *self.bajtok.get(self.hely)? {
            b'{' => self.objektum(melyseg),
            b'[' => self.tomb(melyseg),
            b'"' => self.szoveg().map(Json::Szoveg),
            b't' => self.szo("true", Json::Logikai(true)),
            b'f' => self.szo("false", Json::Logikai(false)),
            b'n' => self.szo("null", Json::Null),
            _ => self.szam(),
        }
    }

    fn szo(&mut self, szo: &str, ertek: Json) -> Option<Json> {
        let marad = self.bajtok.get(self.hely..)?;
        marad.starts_with(szo.as_bytes()).then(|| {
            self.hely += szo.len();
            ertek
        })
    }

    fn szam(&mut self) -> Option<Json> {
        let kezdet = self.hely;
        while matches!(
            self.bajtok.get(self.hely),
            Some(b'0'..=b'9' | b'-' | b'+' | b'.' | b'e' | b'E')
        ) {
            self.hely += 1;
        }
        let szoveg = std::str::from_utf8(self.bajtok.get(kezdet..self.hely)?).ok()?;
        let szam: f64 = szoveg.parse().ok()?;
        szam.is_finite().then_some(Json::Szam(szam))
    }

    fn tomb(&mut self, melyseg: usize) -> Option<Json> {
        self.jel(b'[')?;
        let mut elemek = Vec::new();
        self.szokoz();
        if self.jel(b']').is_some() {
            return Some(Json::Tomb(elemek));
        }
        loop {
            elemek.push(self.ertek(melyseg + 1)?);
            self.szokoz();
            if self.jel(b',').is_some() {
                continue;
            }
            self.jel(b']')?;
            return Some(Json::Tomb(elemek));
        }
    }

    fn objektum(&mut self, melyseg: usize) -> Option<Json> {
        self.jel(b'{')?;
        let mut mezok = Vec::new();
        self.szokoz();
        if self.jel(b'}').is_some() {
            return Some(Json::Objektum(mezok));
        }
        loop {
            self.szokoz();
            let kulcs = self.szoveg()?;
            self.szokoz();
            self.jel(b':')?;
            mezok.push((kulcs, self.ertek(melyseg + 1)?));
            self.szokoz();
            if self.jel(b',').is_some() {
                continue;
            }
            self.jel(b'}')?;
            return Some(Json::Objektum(mezok));
        }
    }

    fn negy_hexa(&mut self) -> Option<u32> {
        let szakasz = self.bajtok.get(self.hely..self.hely + 4)?;
        let ertek = u32::from_str_radix(std::str::from_utf8(szakasz).ok()?, 16).ok()?;
        self.hely += 4;
        Some(ertek)
    }

    /// Az `\uXXXX` kód; a felső helyettesítő párját is beolvassa.
    fn unicode_jel(&mut self) -> Option<char> {
        let elso = self.negy_hexa()?;
        if (0xD800..0xDC00).contains(&elso) {
            self.jel(b'\\')?;
            self.jel(b'u')?;
            let masodik = self.negy_hexa()?;
            if !(0xDC00..0xE000).contains(&masodik) {
                return None;
            }
            return char::from_u32(0x10000 + ((elso - 0xD800) << 10) + (masodik - 0xDC00));
        }
        char::from_u32(elso)
    }

    fn szoveg(&mut self) -> Option<String> {
        self.jel(b'"')?;
        let mut ki: Vec<u8> = Vec::new();
        loop {
            let bajt = *self.bajtok.get(self.hely)?;
            self.hely += 1;
            match bajt {
                b'"' => return String::from_utf8(ki).ok(),
                b'\\' => {
                    let jel = *self.bajtok.get(self.hely)?;
                    self.hely += 1;
                    let betu = match jel {
                        b'"' => '"',
                        b'\\' => '\\',
                        b'/' => '/',
                        b'b' => '\u{8}',
                        b'f' => '\u{c}',
                        b'n' => '\n',
                        b'r' => '\r',
                        b't' => '\t',
                        b'u' => self.unicode_jel()?,
                        _ => return None,
                    };
                    let mut puffer = [0_u8; 4];
                    ki.extend_from_slice(betu.encode_utf8(&mut puffer).as_bytes());
                }
                kontroll if kontroll < 0x20 => return None,
                egyeb => ki.push(egyeb),
            }
        }
    }
}

#[cfg(test)]
mod tesztek {
    use super::{ertelmez, szoveg_kiirasa, Json};

    #[test]
    fn a_picasapy_json_dumps_alakjat_olvassa() -> Result<(), String> {
        let szoveg = r#"[{"name": "Panoráma", "width": 4.5, "height": 3}]"#;
        let Some(Json::Tomb(elemek)) = ertelmez(szoveg) else {
            return Err("a tömb nem olvasható".to_owned());
        };
        assert_eq!(elemek.len(), 1);
        assert_eq!(
            elemek[0].mezo("name").and_then(Json::szoveg),
            Some("Panoráma")
        );
        assert_eq!(elemek[0].mezo("width").and_then(Json::szam), Some(4.5));
        assert_eq!(elemek[0].mezo("height").and_then(Json::szam), Some(3.0));
        Ok(())
    }

    #[test]
    fn az_escape_ek_es_a_helyettesito_par_helyesen_dekodolodnak() {
        assert_eq!(
            ertelmez(r#""a\"b\\c\/d\n\u00e9\ud83d\ude00""#),
            Some(Json::Szoveg("a\"b\\c/d\né😀".to_owned()))
        );
    }

    #[test]
    fn a_szintaktikai_hibak_none_t_adnak() {
        for rossz in [
            "",
            "{",
            "[1,]",
            "[1 2]",
            r#"{"a" 1}"#,
            r#"{"a": }"#,
            r#""nincs lezarva"#,
            r#""\ud83d""#,
            r#""\x""#,
            "[1] [2]",
            "tru",
            "\"tab\tbenne\"",
        ] {
            assert_eq!(ertelmez(rossz), None, "{rossz:?}");
        }
    }

    #[test]
    fn a_tul_melyen_beagyazott_bemenetet_elutasitja() {
        let melyen = format!("{}{}", "[".repeat(40), "]".repeat(40));
        assert_eq!(ertelmez(&melyen), None);
        let elfogadott = format!("{}{}", "[".repeat(10), "]".repeat(10));
        assert!(ertelmez(&elfogadott).is_some());
    }

    #[test]
    fn a_kiiras_idezojelezi_es_visszaolvashato() {
        let eredeti = "Nyomat \"A\"\\B\n\u{1}é";
        let kiirt = szoveg_kiirasa(eredeti);
        assert_eq!(ertelmez(&kiirt), Some(Json::Szoveg(eredeti.to_owned())));
        assert!(!kiirt.contains('\n'));
    }
}
