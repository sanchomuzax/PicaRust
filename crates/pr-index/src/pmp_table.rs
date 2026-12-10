//! A logikai PMP tábla összeállítása az oszlopfájlokból.

use std::collections::BTreeMap;
use std::fmt;
use std::path::Path;

use crate::pmp_column::{read_pmp_column, PmpFormatError, PmpValue};

/// A Picasa logikai táblájának sorai és sparse oszlopai.
#[derive(Clone, Debug, PartialEq)]
pub struct PmpTable {
    pub name: String,
    pub row_count: usize,
    columns: BTreeMap<String, Vec<Option<PmpValue>>>,
}

impl PmpTable {
    /// Egy cella értéke, vagy `None`, ha az oszlop hiányzik vagy sparse.
    pub fn value(&self, column_name: &str, row: usize) -> Option<&PmpValue> {
        self.columns.get(column_name)?.get(row)?.as_ref()
    }

    /// Visszaadja az oszlop sorait, ha a fájl létezik.
    pub fn column(&self, column_name: &str) -> Option<&[Option<PmpValue>]> {
        self.columns.get(column_name).map(Vec::as_slice)
    }
}

/// Logikai PMP tábla beolvasási hibája.
#[derive(Debug)]
pub enum PmpTableError {
    Io(String),
    Pmp(PmpFormatError),
    MissingColumns(String),
}

impl fmt::Display for PmpTableError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Io(hiba) => formatter.write_str(hiba),
            Self::Pmp(hiba) => hiba.fmt(formatter),
            Self::MissingColumns(hiba) => formatter.write_str(hiba),
        }
    }
}

impl std::error::Error for PmpTableError {}

/// Beolvassa a `<tábla>_<oszlop>.pmp` fájlokat, és a rövid oszlopokat `None`-nal tölti fel.
pub fn read_table(db3_dir: &Path, table_name: &str) -> Result<PmpTable, PmpTableError> {
    if !db3_dir.is_dir() {
        return Err(PmpTableError::Io(format!(
            "A db3 könyvtár nem található: {}",
            db3_dir.display()
        )));
    }
    let prefix = format!("{table_name}_");
    let bejegyzesek =
        std::fs::read_dir(db3_dir).map_err(|hiba| PmpTableError::Io(hiba.to_string()))?;
    let mut paths = bejegyzesek
        .map(|bejegyzes| bejegyzes.map(|bejegyzes| bejegyzes.path()))
        .collect::<Result<Vec<_>, _>>()
        .map_err(|hiba| PmpTableError::Io(hiba.to_string()))?;
    paths.sort();

    let mut columns = BTreeMap::new();
    let mut row_count = 0;
    for path in paths {
        if path
            .extension()
            .and_then(|kiterjesztes| kiterjesztes.to_str())
            != Some("pmp")
        {
            continue;
        }
        let Some(stem) = path.file_stem().and_then(|nev| nev.to_str()) else {
            continue;
        };
        let Some(column_name) = stem.strip_prefix(&prefix) else {
            continue;
        };
        let column = read_pmp_column(&path, Some(column_name)).map_err(PmpTableError::Pmp)?;
        row_count = row_count.max(column.values.len());
        columns.insert(column_name.to_string(), column.values);
    }
    if columns.is_empty() {
        return Err(PmpTableError::MissingColumns(format!(
            "Nincs {prefix}*.pmp oszlopfájl ebben a könyvtárban: {}",
            db3_dir.display()
        )));
    }

    let columns = columns
        .into_iter()
        .map(|(name, values)| {
            let mut rows = values.into_iter().map(Some).collect::<Vec<_>>();
            rows.resize(row_count, None);
            (name, rows)
        })
        .collect();
    Ok(PmpTable {
        name: table_name.to_string(),
        row_count,
        columns,
    })
}
