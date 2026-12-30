//! A Picasa db3 képrekordjainak beolvasása és indexbe írása.

use std::collections::{BTreeMap, HashMap, HashSet};
use std::fmt;
use std::path::{Path, PathBuf};

use crate::pmp_column::PmpValue;
use crate::pmp_python_repr::ut_repr;
use crate::pmp_table::{read_table, PmpTable, PmpTableError};
use crate::pmp_thumbindex::{
    read_thumb_index, resolve_path, PathRemapper, ThumbIndexEntry, ThumbIndexFormatError,
};

const ALBUM_WORD_PREFIX: &str = "]album:";
const ALBUM_CATEGORY: u32 = 0;
const FOLDER_CATEGORY: u32 = 2;
pub(crate) const UNASSIGNED_CONTACT_ID: &str = "ffffffffffffffff";

#[derive(Default)]
struct ManualOrders {
    priorities: HashMap<usize, f64>,
    album_places: HashMap<usize, Vec<(String, f64)>>,
    skipped: usize,
}

/// A Picasa deferredface vagy deferredregion mezőjéből kiolvasott régió.
#[derive(Clone, Debug, PartialEq)]
pub struct DeferredFace {
    pub rect: String,
    pub name: String,
    pub contact_id: Option<String>,
}

/// A db3 egy képhez tartozó, helyi útvonallal feloldott adatai.
#[derive(Clone, Debug, PartialEq)]
pub struct PhotoRecord {
    pub local_path: String,
    pub windows_path: String,
    pub row: usize,
    pub caption: Option<String>,
    pub rotate: Option<String>,
    pub star: bool,
    pub filters: Option<String>,
    pub crop64: Option<u64>,
    pub tags: Vec<String>,
    pub latitude: Option<f64>,
    pub longitude: Option<f64>,
    pub faces: Vec<DeferredFace>,
    pub entry_kind: u32,
    pub creation_filetime: u64,
    pub modified_filetime: u64,
    pub manual_priority: Option<f64>,
    pub manual_album_places: Vec<(String, f64)>,
}

/// A db3 beolvasás összesítése; az átvétel számlálóit a `.picasa.ini`-írás adja.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Db3Beolvasas {
    pub fotok: u64,
    pub wordhash_kihagyott: u64,
}

/// Hibás db3 fájl vagy PMP-rekord.
#[derive(Debug)]
pub enum PmpImportError {
    Io(String),
    Table(PmpTableError),
    ThumbIndex(ThumbIndexFormatError),
}

impl fmt::Display for PmpImportError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Io(hiba) => formatter.write_str(hiba),
            Self::Table(hiba) => hiba.fmt(formatter),
            Self::ThumbIndex(hiba) => hiba.fmt(formatter),
        }
    }
}

impl std::error::Error for PmpImportError {}

/// Beolvassa a db3 képrekordjait, és átírja a Windows-útvonalakat.
pub fn iter_photo_records(
    db3_dir: &Path,
    remapper: &PathRemapper,
) -> Result<Vec<PhotoRecord>, PmpImportError> {
    let result = beolvas_db3(db3_dir, remapper)?;
    Ok(result.0)
}

/// Beolvassa a képrekordokat és a hibás wordhash-listák kihagyott elemeit.
pub fn beolvas_db3(
    db3_dir: &Path,
    remapper: &PathRemapper,
) -> Result<(Vec<PhotoRecord>, Db3Beolvasas), PmpImportError> {
    beolvas_db3_platformon(db3_dir, remapper, cfg!(windows))
}

/// A beolvasás adott platform útvonal-egyezésével (Windowson kis-nagybetű-független).
fn beolvas_db3_platformon(
    db3_dir: &Path,
    remapper: &PathRemapper,
    windows_e: bool,
) -> Result<(Vec<PhotoRecord>, Db3Beolvasas), PmpImportError> {
    let db3_dir = Path::new(db3_dir);
    let index_path = find_thumb_index(db3_dir)?;
    let entries = read_thumb_index(&index_path).map_err(PmpImportError::ThumbIndex)?;
    let table = read_table(db3_dir, "imagedata").map_err(PmpImportError::Table)?;
    let contacts = contact_names(db3_dir);
    let starred = read_starlist(db3_dir);
    let manual_orders = wordhash_manual_orders(db3_dir, &entries, remapper, windows_e);

    let mut records = Vec::new();
    for entry in &entries {
        if entry.is_directory() || entry.name.is_empty() {
            continue;
        }
        let windows_path = resolve_path(&entries, entry);
        let Some(local_path) = remapper.remap(&windows_path) else {
            continue;
        };
        let geoview_jelzo = table.column("geoview").map(|_| {
            !string_value(&table, "geoview", entry.index)
                .unwrap_or_default()
                .is_empty()
        });
        records.push(PhotoRecord {
            local_path,
            windows_path: windows_path.clone(),
            row: entry.index,
            caption: nonempty(string_value(&table, "caption", entry.index)),
            rotate: nonempty(string_value(&table, "rotate", entry.index)),
            star: truthy_value(table.value("star", entry.index))
                || starred.contains(&normalize_windows_path(&windows_path)),
            filters: nonempty(string_value(&table, "filters", entry.index)),
            crop64: u64_value(&table, "crop64", entry.index),
            tags: split_tags(string_value(&table, "tags", entry.index)),
            latitude: coordinate(double_value(&table, "lat", entry.index), geoview_jelzo),
            longitude: coordinate(double_value(&table, "long", entry.index), geoview_jelzo),
            faces: photo_faces(&table, entry.index, &contacts),
            entry_kind: entry.kind,
            creation_filetime: entry.creation_filetime,
            modified_filetime: entry.modified_filetime,
            manual_priority: manual_orders.priorities.get(&entry.index).copied(),
            manual_album_places: manual_orders
                .album_places
                .get(&entry.index)
                .cloned()
                .unwrap_or_default(),
        });
    }

    let mut winners = BTreeMap::<String, PhotoRecord>::new();
    for record in records {
        match winners.get(&record.local_path) {
            Some(previous) if previous.modified_filetime >= record.modified_filetime => {}
            _ => {
                winners.insert(record.local_path.clone(), record);
            }
        }
    }
    let mut records = winners.into_values().collect::<Vec<_>>();
    records.sort_by_key(|record| record.row);
    let report = Db3Beolvasas {
        fotok: u64::try_from(records.len()).map_err(|hiba| PmpImportError::Io(hiba.to_string()))?,
        wordhash_kihagyott: u64::try_from(manual_orders.skipped)
            .map_err(|hiba| PmpImportError::Io(hiba.to_string()))?,
    };
    Ok((records, report))
}

/// A mappa olvasási hibája a PicasaPy (Python) szövegével.
fn mappa_olvasasi_hiba(db3_dir: &Path, hiba: &std::io::Error) -> PmpImportError {
    if hiba.kind() == std::io::ErrorKind::NotFound {
        return PmpImportError::Io(format!(
            "[Errno 2] No such file or directory: {}",
            ut_repr(db3_dir)
        ));
    }
    if hiba.kind() == std::io::ErrorKind::NotADirectory {
        #[cfg(windows)]
        {
            return PmpImportError::Io(format!(
                "[WinError 267] The directory name is invalid: {}",
                ut_repr(db3_dir)
            ));
        }
        #[cfg(not(windows))]
        {
            return PmpImportError::Io(format!("[Errno 20] Not a directory: {}", ut_repr(db3_dir)));
        }
    }
    PmpImportError::Io(hiba.to_string())
}

/// A `thumbindex.db` keresése kis-nagybetű-függetlenül. A `thumbs_index.db` a bélyegkép-gyorstár
/// indexe, nem helyettesíti a névindexet, ezért a hibaüzenet külön megnevezi.
fn find_thumb_index(db3_dir: &Path) -> Result<PathBuf, PmpImportError> {
    let entries = std::fs::read_dir(db3_dir).map_err(|hiba| mappa_olvasasi_hiba(db3_dir, &hiba))?;
    let mut names = entries
        .map(|entry| entry.map(|entry| entry.path()))
        .collect::<Result<Vec<_>, _>>()
        .map_err(|hiba| mappa_olvasasi_hiba(db3_dir, &hiba))?;
    names.sort();
    let mut gyorstar_index_van = false;
    for path in names {
        let Some(name) = path.file_name().and_then(|name| name.to_str()) else {
            continue;
        };
        if name.eq_ignore_ascii_case("thumbindex.db") {
            return Ok(path);
        }
        if name.eq_ignore_ascii_case("thumbs_index.db") {
            gyorstar_index_van = true;
        }
    }
    let gyorstar_tipp = if gyorstar_index_van {
        " A mappában van egy thumbs_index.db nevű fájl, de az a bélyegkép-gyorstár indexe, nem a \
         névindex - ez nem helyettesíti a hiányzó thumbindex.db-t."
    } else {
        ""
    };
    Err(PmpImportError::Io(format!(
        "Nem található thumbindex.db névindex a db3 könyvtárban: {}.{gyorstar_tipp} Ellenőrizze, \
         hogy a teljes Picasa adatbázis-mappát (db3) átmásolta-e; ha a fájl valóban hiányzik, \
         indítsa el az eredeti Picasát azon a gépen, hogy újraépítse az adatbázist, majd próbálja \
         meg újra az importot.",
        db3_dir.display()
    )))
}

/// A `contacts` mappa szülője: a valódi Picasa a `db3` mellett, a `Picasa2` mappában tartja.
#[must_use]
pub fn nevjegyzek_mappa(db3_dir: &Path) -> &Path {
    let van = |mappa: &Path| mappa.join("contacts").join("contacts.xml").is_file();
    db3_dir
        .parent()
        .filter(|szulo| !van(db3_dir) && van(szulo))
        .unwrap_or(db3_dir)
}

fn contact_names(db3_dir: &Path) -> HashMap<String, String> {
    let path = nevjegyzek_mappa(db3_dir)
        .join("contacts")
        .join("contacts.xml");
    let Ok(xml) = std::fs::read_to_string(path) else {
        return HashMap::new();
    };
    crate::pmp_contacts::contact_names(&xml).unwrap_or_default()
}

fn read_starlist(db3_dir: &Path) -> HashSet<String> {
    let Ok(bytes) = std::fs::read(db3_dir.join("starlist.txt")) else {
        return HashSet::new();
    };
    bytes
        .split(|byte| matches!(byte, b'\r' | b'\n'))
        .filter(|line| !line.is_empty())
        .map(|line| {
            let path = line
                .iter()
                .map(|byte| char::from(*byte))
                .collect::<String>();
            normalize_windows_path(path.trim())
        })
        .collect()
}

fn normalize_windows_path(path: &str) -> String {
    crate::casefold::casefold(path.replace('/', "\\").trim_end_matches('\\'))
}

fn photo_faces(
    table: &PmpTable,
    row: usize,
    contacts: &HashMap<String, String>,
) -> Vec<DeferredFace> {
    let by_id = string_value(table, "deferredface", row)
        .and_then(|value| parse_deferred_face(&value).ok())
        .unwrap_or_default();
    let snapshots = string_value(table, "deferredregion", row)
        .and_then(|value| parse_deferred_region(&value).ok())
        .unwrap_or_default();
    let mut names_by_rect = HashMap::<String, HashSet<String>>::new();
    for face in &snapshots {
        if !face.name.trim().is_empty() {
            names_by_rect
                .entry(face.rect.clone())
                .or_default()
                .insert(face.name.trim().to_string());
        }
    }
    let mut result = Vec::new();
    let mut deferred_rects = HashSet::new();
    for mut face in by_id {
        deferred_rects.insert(face.rect.clone());
        if face.contact_id.as_deref() != Some(UNASSIGNED_CONTACT_ID) {
            face.name = contacts
                .get(face.contact_id.as_deref().unwrap_or_default())
                .cloned()
                .or_else(|| {
                    let candidates = names_by_rect.get(&face.rect)?;
                    (candidates.len() == 1)
                        .then(|| candidates.iter().next().cloned())
                        .flatten()
                })
                .unwrap_or_default();
        }
        result.push(face);
    }
    result.extend(
        snapshots
            .into_iter()
            .filter(|face| !deferred_rects.contains(&face.rect)),
    );
    result
}

fn parse_deferred_face(value: &str) -> Result<Vec<DeferredFace>, ()> {
    parse_deferred(value, true)
}

fn parse_deferred_region(value: &str) -> Result<Vec<DeferredFace>, ()> {
    parse_deferred(value, false)
}

fn parse_deferred(value: &str, with_contact: bool) -> Result<Vec<DeferredFace>, ()> {
    let mut faces = Vec::new();
    for entry in value.split(';').filter(|entry| !entry.is_empty()) {
        let (rect, suffix) = entry.split_once(',').ok_or(())?;
        let rect_value = rect
            .trim_end()
            .strip_prefix("rect64(")
            .and_then(|value| value.strip_suffix(')'))
            .filter(|value| {
                !value.is_empty()
                    && value.len() <= 16
                    && value.chars().all(|c| c.is_ascii_hexdigit())
            })
            .ok_or(())?;
        let rect = format!("{:0>16}", rect_value.to_ascii_lowercase());
        if with_contact {
            if suffix.is_empty()
                || suffix.len() > 16
                || !suffix.chars().all(|c| c.is_ascii_hexdigit())
            {
                return Err(());
            }
            faces.push(DeferredFace {
                rect,
                name: String::new(),
                contact_id: Some(format!("{:0>16}", suffix.to_ascii_lowercase())),
            });
        } else {
            faces.push(DeferredFace {
                rect,
                name: suffix.to_string(),
                contact_id: None,
            });
        }
    }
    Ok(faces)
}

fn string_value(table: &PmpTable, column: &str, row: usize) -> Option<String> {
    match table.value(column, row) {
        Some(PmpValue::Szoveg(value)) => Some(value.clone()),
        _ => None,
    }
}

fn u32_value(table: &PmpTable, column: &str, row: usize) -> Option<u32> {
    match table.value(column, row) {
        Some(PmpValue::U32(value)) => Some(*value),
        Some(PmpValue::U16(value)) => Some(u32::from(*value)),
        Some(PmpValue::I32(value)) => u32::try_from(*value).ok(),
        Some(PmpValue::I8(value)) => u32::try_from(*value).ok(),
        _ => None,
    }
}

fn u64_value(table: &PmpTable, column: &str, row: usize) -> Option<u64> {
    match table.value(column, row) {
        Some(PmpValue::U64(value)) => Some(*value),
        Some(PmpValue::U32(value)) => Some(u64::from(*value)),
        Some(PmpValue::U16(value)) => Some(u64::from(*value)),
        Some(PmpValue::I32(value)) => u64::try_from(*value).ok(),
        Some(PmpValue::I8(value)) => u64::try_from(*value).ok(),
        _ => None,
    }
}

fn double_value(table: &PmpTable, column: &str, row: usize) -> Option<f64> {
    match table.value(column, row) {
        Some(PmpValue::Double(value)) => Some(*value),
        _ => None,
    }
}

fn truthy_value(value: Option<&PmpValue>) -> bool {
    match value {
        Some(PmpValue::Szoveg(value)) => !value.is_empty(),
        Some(PmpValue::U32(value)) => *value != 0,
        Some(PmpValue::I32(value)) => *value != 0,
        Some(PmpValue::Double(value)) => *value != 0.0,
        Some(PmpValue::I8(value)) => *value != 0,
        Some(PmpValue::U64(value)) => *value != 0,
        Some(PmpValue::U16(value)) => *value != 0,
        None => false,
    }
}

fn nonempty(value: Option<String>) -> Option<String> {
    value.filter(|value| !value.is_empty())
}

fn split_tags(value: Option<String>) -> Vec<String> {
    value
        .unwrap_or_default()
        .split(',')
        .map(str::trim)
        .filter(|tag| !tag.is_empty())
        .map(str::to_string)
        .collect()
}

fn coordinate(value: Option<f64>, has_geotag: Option<bool>) -> Option<f64> {
    let value = value?;
    match has_geotag {
        Some(true) => Some(value),
        Some(false) => None,
        None if value == 0.0 => None,
        None => Some(value),
    }
}

fn wordhash_manual_orders(
    db3_dir: &Path,
    entries: &[ThumbIndexEntry],
    remapper: &PathRemapper,
    windows_e: bool,
) -> ManualOrders {
    let wordhash_path = std::fs::read_dir(db3_dir).ok().and_then(|iter| {
        iter.filter_map(Result::ok)
            .map(|entry| entry.path())
            .find(|path| {
                path.file_name()
                    .and_then(|name| name.to_str())
                    .is_some_and(|name| name.eq_ignore_ascii_case("wordhash.dat"))
            })
    });
    let Some(wordhash_path) = wordhash_path else {
        return ManualOrders::default();
    };
    let Ok(word_lists) = crate::pmp_wordhash::read_wordhash(&wordhash_path) else {
        return ManualOrders::default();
    };
    let Ok(albumdata) = read_table(db3_dir, "albumdata") else {
        return ManualOrders::default();
    };
    let mut priorities = HashMap::new();
    let mut album_places = HashMap::<usize, Vec<(String, f64)>>::new();
    let mut skipped_total = 0;
    for album_row in 0..albumdata.row_count {
        let Some(category) = u32_value(&albumdata, "category", album_row) else {
            continue;
        };
        if category != ALBUM_CATEGORY && category != FOLDER_CATEGORY {
            continue;
        }
        let Some(token) = string_value(&albumdata, "token", album_row) else {
            continue;
        };
        if !token.starts_with(ALBUM_WORD_PREFIX) {
            continue;
        }
        let Some(rows) = word_lists.get(&token) else {
            continue;
        };
        let folder_path = if category == FOLDER_CATEGORY {
            let Some(filename) = string_value(&albumdata, "filename", album_row) else {
                continue;
            };
            if filename.is_empty() {
                continue;
            }
            let Some(folder) = remapper.remap(&filename) else {
                continue;
            };
            Some(normalize_local_path(&folder, windows_e))
        } else {
            None
        };
        let mut position = if category == FOLDER_CATEGORY {
            0.0
        } else {
            1.0
        };
        let mut seen = HashSet::new();
        let mut skipped = 0;
        for row in rows {
            let Ok(row) = usize::try_from(*row) else {
                skipped += 1;
                continue;
            };
            let Some(entry) = entries.get(row) else {
                skipped += 1;
                continue;
            };
            if entry.is_directory()
                || matches!(entry.kind, 1 | 5)
                || entry.is_face_record()
                || entry.name.is_empty()
            {
                skipped += 1;
                continue;
            }
            let local = remapper.remap(&resolve_path(entries, entry));
            let Some(local) = local else {
                skipped += 1;
                continue;
            };
            if folder_path.as_ref().is_some_and(|folder| {
                normalize_local_path(&local_parent(&local), windows_e) != *folder
            }) || !seen.insert(row)
            {
                skipped += 1;
                continue;
            }
            if category == FOLDER_CATEGORY {
                priorities.insert(row, position);
            } else {
                album_places.entry(row).or_default().push((
                    token
                        .strip_prefix(ALBUM_WORD_PREFIX)
                        .unwrap_or(&token)
                        .to_string(),
                    position,
                ));
            }
            position += 1.0;
        }
        skipped_total += skipped;
    }
    ManualOrders {
        priorities,
        album_places,
        skipped: skipped_total,
    }
}

fn normalize_local_path(path: &str, windows_e: bool) -> String {
    let normalized = path.replace('\\', "/").trim_end_matches('/').to_string();
    if windows_e {
        normalized.to_lowercase()
    } else {
        normalized
    }
}

fn local_parent(path: &str) -> String {
    let normalized = path.replace('\\', "/");
    normalized
        .rsplit_once('/')
        .map_or_else(String::new, |(parent, _)| parent.to_string())
}

#[cfg(test)]
#[path = "pmp_importer_450_tesztek.rs"]
mod pmp_importer_450_tesztek;
