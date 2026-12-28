//! A képszakaszok mezői a PicasaPy mappa-szinkronjának szabályai szerint.

use crate::{IniDocument, IniSection};

const ALBUM_SECTION_PREFIX: &str = ".album:";
const FLIP_MASK: u8 = 0b11;
const DECIMAL_DIGIT_ZEROES: [u32; 68] = [
    0x0030, 0x0660, 0x06f0, 0x07c0, 0x0966, 0x09e6, 0x0a66, 0x0ae6, 0x0b66, 0x0be6, 0x0c66, 0x0ce6,
    0x0d66, 0x0de6, 0x0e50, 0x0ed0, 0x0f20, 0x1040, 0x1090, 0x17e0, 0x1810, 0x1946, 0x19d0, 0x1a80,
    0x1a90, 0x1b50, 0x1bb0, 0x1c40, 0x1c50, 0xa620, 0xa8d0, 0xa900, 0xa9d0, 0xa9f0, 0xaa50, 0xabf0,
    0xff10, 0x104a0, 0x10d30, 0x11066, 0x110f0, 0x11136, 0x111d0, 0x112f0, 0x11450, 0x114d0,
    0x11650, 0x116c0, 0x11730, 0x118e0, 0x11950, 0x11c50, 0x11d50, 0x11da0, 0x11f50, 0x16a60,
    0x16ac0, 0x16b50, 0x1d7ce, 0x1d7d8, 0x1d7e2, 0x1d7ec, 0x1d7f6, 0x1e140, 0x1e2f0, 0x1e4f0,
    0x1e950, 0x1fbf0,
];

/// Egy képszakasz PicasaPy szerint kiolvasott mezői.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct PhotoFields<'a> {
    /// A kiválasztott szakasz neve, ha van ilyen szakasz.
    pub section_name: Option<&'a str>,
    /// Csak a pontos kisbetűs `yes` érték igaz.
    pub star: bool,
    /// Csak a pontos kisbetűs `yes` érték igaz.
    pub hidden: bool,
    /// A felirat nyers szövege.
    pub caption: Option<&'a str>,
    /// A forgatás negyedfordulatainak száma, néggyel modulozva.
    pub rotate_steps: u32,
    /// A tükrözés kétbitű maszkja.
    pub flip_flags: u8,
    /// Az effektlánc változatlan szövege.
    pub filters: Option<&'a str>,
    /// Az albumhivatkozások, az üres elemek nélkül.
    pub album_refs: Vec<&'a str>,
}

/// Egy virtuális album mezői a PicasaPy `Album` modellje szerint.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct AlbumFields<'a> {
    /// A szakasz nevéből vett token. A `token=` kulcs nem írja felül.
    pub token: &'a str,
    /// Az album neve, ha meg van adva.
    pub name: Option<&'a str>,
    /// Az album dátuma, ha meg van adva.
    pub date: Option<&'a str>,
    /// Az album leírása, ha meg van adva.
    pub description: Option<&'a str>,
    /// Az album helye, ha meg van adva.
    pub location: Option<&'a str>,
    /// Bekapcsolt diavetítés-zene.
    pub use_music: bool,
    /// A zenei fájl neve, üres szövegként, ha nincs megadva.
    pub music_file: &'a str,
}

/// A PicasaPy `file_sections` szabálya szerinti képszakaszok.
///
/// A szakaszok eredeti sorrendje és az ismétlődő nevek is megmaradnak.
pub fn photo_sections<'a>(
    document: &'a IniDocument,
) -> impl Iterator<Item = (&'a str, PhotoFields<'a>)> + 'a {
    document
        .sections()
        .filter(|section| is_photo_section(section.name()))
        .map(|section| (section.name(), fields_from_section(section)))
}

/// Egy lemezről talált kép mezői, a PicasaPy `document.section(name)` keresésével.
///
/// Hiányzó szakasznál az indexelt mezők alapértékeit adja vissza.
pub fn photo_fields<'a>(document: &'a IniDocument, photo_name: &str) -> PhotoFields<'a> {
    match document.section(photo_name) {
        Some(section) => fields_from_section(section),
        None => PhotoFields {
            section_name: None,
            star: false,
            hidden: false,
            caption: None,
            rotate_steps: 0,
            flip_flags: 0,
            filters: None,
            album_refs: Vec::new(),
        },
    }
}

/// A PicasaPy `file_sections` szabálya szerint képszakasznak számít-e a név.
pub fn is_photo_section(name: &str) -> bool {
    !matches!(
        name,
        "Picasa" | "Contacts" | "Contacts2" | "encoding" | "photoid"
    ) && !name.starts_with(ALBUM_SECTION_PREFIX)
}

/// Az albumdefiníciók a PicasaPy `albums_of` sorrendjében.
pub fn albums(document: &IniDocument) -> impl Iterator<Item = AlbumFields<'_>> {
    let referenced_tokens: Vec<_> = photo_sections(document)
        .flat_map(|(_, fields)| fields.album_refs)
        .collect();
    document
        .sections()
        .filter(move |section| {
            let Some(token) = section.name().strip_prefix(ALBUM_SECTION_PREFIX) else {
                return false;
            };
            let unnamed = section
                .get("name")
                .is_none_or(|name| name.trim_matches(crate::is_python_whitespace).is_empty());
            let only_token_key = section.items().all(|(key, _)| key == "token");
            !(unnamed && only_token_key && !referenced_tokens.contains(&token))
        })
        .map(|section| {
            let name = section.name();
            // A PicasaPy zenei olvasója document.section(name)-et használ, így
            // azonos nevű albumszakasznál az első találat zenei mezői érvényesek.
            let music_section = document.section(name);
            AlbumFields {
                token: &name[ALBUM_SECTION_PREFIX.len()..],
                name: section.get("name"),
                date: section.get("date"),
                description: section.get("description"),
                location: section.get("location"),
                use_music: music_is_enabled(
                    music_section
                        .and_then(|music_section| music_section.get("usemusic"))
                        .unwrap_or(""),
                ),
                music_file: music_section
                    .and_then(|music_section| music_section.get("music"))
                    .unwrap_or(""),
            }
        })
}

fn fields_from_section<'a>(section: IniSection<'a>) -> PhotoFields<'a> {
    let album_refs = section
        .get("albums")
        .unwrap_or("")
        .split(',')
        .filter(|token| !token.is_empty())
        .collect();
    PhotoFields {
        section_name: Some(section.name()),
        star: section.get("star") == Some("yes"),
        hidden: section.get("hidden") == Some("yes"),
        caption: section.get("caption"),
        rotate_steps: rotate_steps(section.get("rotate")),
        flip_flags: flip_flags(section.get("flipped")),
        filters: section.get("filters"),
        album_refs,
    }
}

fn rotate_steps(value: Option<&str>) -> u32 {
    u32::from(decimal_argument(value, "rotate(").unwrap_or(0) % 4)
}

fn flip_flags(value: Option<&str>) -> u8 {
    decimal_argument(value, "flipped(")
        .map(|value| value as u8 & FLIP_MASK)
        .unwrap_or(0)
}

fn decimal_argument(value: Option<&str>, prefix: &str) -> Option<u16> {
    let digits = value?.strip_prefix(prefix)?.strip_suffix(')')?;
    if digits.is_empty() {
        return None;
    }
    digits.chars().try_fold(0, |remainder, character| {
        decimal_digit(character).map(|digit| (remainder * 10 + digit) % 256)
    })
}

/// A PicasaPy Python 3.13 regex `\d` szerinti Unicode 15.1 `Nd` számjegy.
fn decimal_digit(character: char) -> Option<u16> {
    let codepoint = u32::from(character);
    let index = DECIMAL_DIGIT_ZEROES.partition_point(|zero| *zero <= codepoint);
    let zero = *DECIMAL_DIGIT_ZEROES.get(index.checked_sub(1)?)?;
    let digit = codepoint - zero;
    (digit < 10).then_some(digit as u16)
}

fn music_is_enabled(value: &str) -> bool {
    let value = value.trim_matches(crate::is_python_whitespace);
    ["1", "true", "yes", "on"]
        .iter()
        .any(|expected| crate::python_casefold_eq(value, expected))
}

impl IniDocument {
    /// A kép kivétele az albumból a PicasaPy szabályával.
    pub fn albumbol_kiveve(&self, kep: &str, token: &str) -> Result<Self, crate::IniError> {
        if token == "]star" {
            return self.kulcs_torolve(kep, "star");
        }
        let tagok = photo_fields(self, kep).album_refs;
        if !tagok.contains(&token) {
            return Ok(self.clone());
        }
        let marad: Vec<&str> = tagok.into_iter().filter(|tag| *tag != token).collect();
        let dokumentum = if marad.is_empty() {
            self.kulcs_torolve(kep, "albums")?
        } else {
            self.ertek_beallitva(kep, "albums", &marad.join(","))?
        };
        dokumentum.album_hely_nelkul(kep, token)
    }

    fn album_hely_nelkul(&self, kep: &str, token: &str) -> Result<Self, crate::IniError> {
        let Some(nyers) = self
            .section(kep)
            .and_then(|szakasz| szakasz.get("albumorder"))
        else {
            return Ok(self.clone());
        };
        // a PicasaPy `_remove_raw_pair` szabálya: csak az első érvényes pár megy
        let Some(elso) = nyers
            .split(',')
            .position(|par| albumorder_par_ervenyes(par, token))
        else {
            return Ok(self.clone());
        };
        let marad: Vec<&str> = nyers
            .split(',')
            .enumerate()
            .filter_map(|(hely, par)| (hely != elso).then_some(par))
            .collect();
        if marad.iter().all(|par| par.is_empty()) {
            self.kulcs_torolve(kep, "albumorder")
        } else {
            self.ertek_beallitva(kep, "albumorder", &marad.join(","))
        }
    }
}

/// Csak a PicasaPy által értelmezhető `token:hely` pár tűnik el; a hibás nyers elemek maradnak.
fn albumorder_par_ervenyes(par: &str, token: &str) -> bool {
    let Some((album, hely)) = par.split_once(':') else {
        return false;
    };
    album.trim() == token && hely.trim().parse::<f64>().is_ok_and(f64::is_finite)
}

#[cfg(test)]
mod albumtagsag_tesztek {
    use super::*;

    #[test]
    fn a_kivetel_az_ini_t_a_picasapy_szerint_irja() -> Result<(), String> {
        let hiba = |hiba: crate::IniError| hiba.to_string();
        let szoveg = |dok: &IniDocument| {
            String::from_utf8(dok.serialize().map_err(hiba)?).map_err(|hiba| hiba.to_string())
        };
        let dokumentum = IniDocument::parse(
            b"[.album:uj]\r\ntoken=uj\r\n[a.jpg]\r\nalbums=regi,uj\r\nalbumorder=uj:1.0,regi:2.0\r\nstar=yes\r\n",
        )
        .map_err(hiba)?;
        let kiveve = dokumentum.albumbol_kiveve("a.jpg", "uj").map_err(hiba)?;
        let egy = szoveg(&kiveve)?;
        assert!(egy.contains("albums=regi\r\n"), "{egy}");
        assert!(egy.contains("albumorder=regi:2.0\r\n"), "{egy}");
        assert!(egy.contains("star=yes"), "{egy}");
        let nem_tag = kiveve.albumbol_kiveve("a.jpg", "uj").map_err(hiba)?;
        assert_eq!(szoveg(&nem_tag)?, egy, "nem tagnál semmi nem változik");
        let kiveve = kiveve.albumbol_kiveve("a.jpg", "]star").map_err(hiba)?;
        let kiveve = kiveve.albumbol_kiveve("a.jpg", "regi").map_err(hiba)?;
        let ures = szoveg(&kiveve)?;
        assert!(ures.contains("[.album:uj]"), "{ures}");
        for kulcs in ["star=", "albums=", "albumorder="] {
            assert!(!ures.contains(kulcs), "{kulcs}: {ures}");
        }
        Ok(())
    }

    #[test]
    fn a_kivetel_a_sorszamparbol_csak_ervenyes_es_szokozos_albumtokent_torol() -> Result<(), String>
    {
        let dokumentum = IniDocument::parse(
            b"[a.jpg]\r\nalbums=uj,regi\r\nalbumorder=uj:hibas, regi:2.0, uj:1.0,masik:3.0\r\n",
        )
        .map_err(|hiba| hiba.to_string())?;
        let kiveve = dokumentum
            .albumbol_kiveve("a.jpg", "uj")
            .map_err(|hiba| hiba.to_string())?;
        let szoveg = String::from_utf8(kiveve.serialize().map_err(|hiba| hiba.to_string())?)
            .map_err(|hiba| hiba.to_string())?;
        assert!(
            szoveg.contains("albumorder=uj:hibas, regi:2.0,masik:3.0\r\n"),
            "{szoveg}"
        );
        Ok(())
    }

    #[test]
    fn a_kivetel_csak_az_elso_part_veszi_ki_es_az_ures_maradekot_torli() -> Result<(), String> {
        for (elotte, utana) in [
            ("uj:1.0,", None),
            (",uj:1.0,", None),
            ("uj:1.0,uj:2.0", Some("albumorder=uj:2.0\r\n")),
        ] {
            let nyers = format!("[a.jpg]\r\nalbums=uj,regi\r\nalbumorder={elotte}\r\n");
            let kiveve = IniDocument::parse(nyers.as_bytes())
                .and_then(|dokumentum| dokumentum.albumbol_kiveve("a.jpg", "uj"))
                .map_err(|hiba| hiba.to_string())?;
            let szoveg = String::from_utf8(kiveve.serialize().map_err(|hiba| hiba.to_string())?)
                .map_err(|hiba| hiba.to_string())?;
            match utana {
                Some(sor) => assert!(szoveg.contains(sor), "{elotte}: {szoveg}"),
                None => assert!(!szoveg.contains("albumorder"), "{elotte}: {szoveg}"),
            }
        }
        Ok(())
    }
}
