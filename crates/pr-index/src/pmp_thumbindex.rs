//! A Picasa thumbindex bejegyzései és Windows-útvonalainak átírása.

use std::fmt;
use std::path::Path;

const MAGIC: u32 = 0x4046_6666;
const HEADER_SIZE: usize = 8;
const ENTRY_TAIL_SIZE: usize = 30;

/// A thumbindex egy bejegyzése.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ThumbIndexEntry {
    pub index: usize,
    pub name: String,
    pub parent_index: u32,
    pub creation_filetime: u64,
    pub modified_filetime: u64,
    pub size: u32,
    pub kind: u32,
    pub dirty: u8,
    pub valid: u8,
}

impl ThumbIndexEntry {
    /// A bejegyzés könyvtár, ha a szülőindex a fenntartott érték.
    pub fn is_directory(&self) -> bool {
        self.parent_index == u32::MAX
    }

    /// A mért Picasa-szabály szerint a név teljes útvonal-e.
    pub fn is_full_path(&self) -> bool {
        self.valid == 0 || matches!(self.kind, 1 | 5 | 25 | 1001)
    }

    /// Arcsablon-rekord-e a mért típus vagy az üres név alapján.
    pub fn is_face_record(&self) -> bool {
        self.kind == 1001 || (self.name.is_empty() && !self.is_directory())
    }
}

/// Hibás thumbindex fejléc vagy bejegyzés.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct ThumbIndexFormatError(String);

impl fmt::Display for ThumbIndexFormatError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(&self.0)
    }
}

impl std::error::Error for ThumbIndexFormatError {}

/// Beolvassa a thumbindex bejegyzéseit a PicasaPy-val mért bináris alakból.
pub fn read_thumb_index(path: &Path) -> Result<Vec<ThumbIndexEntry>, ThumbIndexFormatError> {
    let data = std::fs::read(path).map_err(|hiba| ThumbIndexFormatError(hiba.to_string()))?;
    if data.len() < HEADER_SIZE {
        return Err(ThumbIndexFormatError(format!(
            "A thumbindex fejléce túl rövid: {}",
            path.display()
        )));
    }
    let magic = u32_at(&data, 0)?;
    if magic != MAGIC {
        return Err(ThumbIndexFormatError(format!(
            "Érvénytelen thumbindex magic: {magic:#x}"
        )));
    }
    let count = usize::try_from(u32_at(&data, 4)?)
        .map_err(|hiba| ThumbIndexFormatError(hiba.to_string()))?;
    if count > data.len().saturating_sub(HEADER_SIZE) / (ENTRY_TAIL_SIZE + 1) {
        return Err(ThumbIndexFormatError(
            "A thumbindex bejegyzésszáma nagyobb a fájl tartalmánál".to_string(),
        ));
    }

    let mut entries = Vec::new();
    entries
        .try_reserve_exact(count)
        .map_err(|hiba| ThumbIndexFormatError(hiba.to_string()))?;
    let mut offset = HEADER_SIZE;
    for index in 0..count {
        let terminator = data
            .get(offset..)
            .and_then(|remaining| remaining.iter().position(|byte| matches!(byte, 0 | 0xff)))
            .map(|relative| offset + relative)
            .ok_or_else(|| {
                ThumbIndexFormatError(format!(
                    "Hiányzó thumbindex névlezáró a(z) {index}. bejegyzésnél"
                ))
            })?;
        let name = crate::pmp_utf8::decode_with_warning(
            &data[offset..terminator],
            path,
            crate::pmp_utf8::Utf8HibaTipus::ThumbindexNev,
            |figyelmeztetes| eprintln!("{figyelmeztetes}"),
        );
        let tail_start = terminator + 1;
        let tail_end = tail_start.checked_add(ENTRY_TAIL_SIZE).ok_or_else(|| {
            ThumbIndexFormatError("Túl nagy thumbindex bejegyzéseltolás".to_string())
        })?;
        let tail = data.get(tail_start..tail_end).ok_or_else(|| {
            ThumbIndexFormatError(format!("Csonka thumbindex bejegyzés: {index}"))
        })?;
        entries.push(ThumbIndexEntry {
            index,
            name,
            parent_index: u32_at(tail, 26)?,
            creation_filetime: u64_at(tail, 0)?,
            modified_filetime: u64_at(tail, 8)?,
            size: u32_at(tail, 16)?,
            kind: u32_at(tail, 20)?,
            dirty: tail[24],
            valid: tail[25],
        });
        offset = tail_end;
    }
    Ok(entries)
}

/// A PicasaPy szabálya szerint összeállítja a bejegyzés teljes útvonalát.
pub fn resolve_path(entries: &[ThumbIndexEntry], entry: &ThumbIndexEntry) -> String {
    if entry.is_full_path() {
        return entry.name.clone();
    }
    let Ok(parent_index) = usize::try_from(entry.parent_index) else {
        return entry.name.clone();
    };
    let Some(parent) = entries.get(parent_index).filter(|parent| parent.kind != 0) else {
        return entry.name.clone();
    };
    if parent.name.ends_with(['\\', '/']) {
        format!("{}{}", parent.name, entry.name)
    } else {
        format!("{}\\{}", parent.name, entry.name)
    }
}

#[derive(Clone, Debug)]
struct Mapping {
    folded_parts: Vec<String>,
    target: String,
    target_separator: char,
    prefix_len: usize,
}

/// Windows-útvonalak kisbetűtűrő, leghosszabb prefixet választó leképezése.
#[derive(Clone, Debug, Default)]
pub struct PathRemapper {
    mappings: Vec<Mapping>,
    azonose: bool,
}

impl PathRemapper {
    /// Létrehozza az útvonal-leképezőt. A cél elválasztója a célútvonal alakját követi.
    pub fn from_mappings(mappings: impl IntoIterator<Item = (String, String)>) -> Self {
        let mut mappings: Vec<_> = mappings
            .into_iter()
            .map(|(source, target)| {
                let parts = path_parts(&source);
                Mapping {
                    prefix_len: source.chars().count(),
                    folded_parts: parts
                        .iter()
                        .map(|part| crate::casefold::casefold(part))
                        .collect(),
                    target_separator: if is_windows_path(&target) { '\\' } else { '/' },
                    target,
                }
            })
            .collect();
        mappings.sort_by_key(|mapping| std::cmp::Reverse(mapping.prefix_len));
        Self {
            mappings,
            azonose: false,
        }
    }

    /// Minden útvonalat átírás nélkül ad vissza a PicasaPy platformalakjában.
    pub fn azonos_lekepezes() -> Self {
        Self {
            mappings: Vec::new(),
            azonose: true,
        }
    }

    /// A helyi útvonal, vagy `None`, ha egy leképezési előtag sem illeszkedik.
    pub fn remap(&self, windows_path: &str) -> Option<String> {
        if self.azonose {
            if windows_path.is_empty() {
                return Some(".".to_string());
            }
            if meghajtos_utvonal(windows_path) {
                let perjeles = windows_path.replace('/', "\\");
                let gyoker = perjeles
                    .as_bytes()
                    .get(2)
                    .is_some_and(|separator| *separator == b'\\');
                let reszek = perjeles[2..]
                    .split('\\')
                    .filter(|resz| !resz.is_empty() && *resz != ".")
                    .collect::<Vec<_>>();
                let elotag = if gyoker { "\\" } else { "" };
                let ut = if reszek.is_empty() {
                    format!("{}{elotag}", &perjeles[..2])
                } else {
                    format!("{}{elotag}{}", &perjeles[..2], reszek.join("\\"))
                };
                return Some(ut);
            }
            let perjeles = windows_path.replace('\\', "/");
            let ket_perjellel = perjeles.starts_with("//");
            let reszek = perjeles
                .split('/')
                .filter(|resz| !resz.is_empty() && *resz != ".")
                .collect::<Vec<_>>();
            let kezdet = if ket_perjellel {
                "//"
            } else if perjeles.starts_with('/') {
                "/"
            } else {
                ""
            };
            let ut = if reszek.is_empty() && kezdet.is_empty() {
                ".".to_string()
            } else {
                format!("{kezdet}{}", reszek.join("/"))
            };
            return Some(ut);
        }
        let parts = path_parts(windows_path);
        let folded_parts: Vec<_> = parts
            .iter()
            .map(|part| crate::casefold::casefold(part))
            .collect();
        self.mappings.iter().find_map(|mapping| {
            let prefix_len = mapping.folded_parts.len();
            if prefix_len > folded_parts.len() || mapping.folded_parts != folded_parts[..prefix_len]
            {
                return None;
            }
            let remainder = &parts[prefix_len..];
            if remainder.is_empty() {
                return Some(mapping.target.clone());
            }
            let separator = mapping.target_separator;
            let base = mapping.target.trim_end_matches(['\\', '/']);
            Some(if base.is_empty() {
                format!("{separator}{}", remainder.join(&separator.to_string()))
            } else {
                format!(
                    "{base}{separator}{}",
                    remainder.join(&separator.to_string())
                )
            })
        })
    }
}

fn meghajtos_utvonal(path: &str) -> bool {
    path.as_bytes().get(1) == Some(&b':')
        && path
            .as_bytes()
            .get(2)
            .is_none_or(|separator| matches!(separator, b'\\' | b'/'))
}

fn path_parts(path: &str) -> Vec<String> {
    path.replace('/', "\\")
        .split('\\')
        .filter(|part| !part.is_empty())
        .map(str::to_string)
        .collect()
}

fn is_windows_path(path: &str) -> bool {
    path.contains('\\')
        || path
            .as_bytes()
            .get(1)
            .is_some_and(|separator| *separator == b':')
}

fn u32_at(data: &[u8], offset: usize) -> Result<u32, ThumbIndexFormatError> {
    let end = offset
        .checked_add(4)
        .ok_or_else(|| ThumbIndexFormatError("Hibás thumbindex eltolás".to_string()))?;
    let bytes = data
        .get(offset..end)
        .ok_or_else(|| ThumbIndexFormatError("Csonka thumbindex adat".to_string()))?;
    let bytes =
        <[u8; 4]>::try_from(bytes).map_err(|hiba| ThumbIndexFormatError(hiba.to_string()))?;
    Ok(u32::from_le_bytes(bytes))
}

fn u64_at(data: &[u8], offset: usize) -> Result<u64, ThumbIndexFormatError> {
    let end = offset
        .checked_add(8)
        .ok_or_else(|| ThumbIndexFormatError("Hibás thumbindex eltolás".to_string()))?;
    let bytes = data
        .get(offset..end)
        .ok_or_else(|| ThumbIndexFormatError("Csonka thumbindex adat".to_string()))?;
    let bytes =
        <[u8; 8]>::try_from(bytes).map_err(|hiba| ThumbIndexFormatError(hiba.to_string()))?;
    Ok(u64::from_le_bytes(bytes))
}
