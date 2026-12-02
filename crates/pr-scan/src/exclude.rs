//! A kizárt mappák listájának modellje és útvonal-összehasonlítása.

use std::path::{Path, PathBuf};

use crate::config_files::{read_path_list, write_path_list, InvalidUtf8Error};

/// A kizárt mappák listájának beolvasása bájtokból.
pub fn read_exclude_folders(bytes: &[u8]) -> Result<Vec<String>, InvalidUtf8Error> {
    read_path_list(bytes)
}

/// A kizárt mappák listájának előállítása UTF-8 bájtokként.
#[must_use]
pub fn write_exclude_folders(folders: &[String]) -> Vec<u8> {
    write_path_list(folders)
}

/// Igaz, ha a mappa valamely már feloldott kizárási gyökérrel azonos vagy az alatt van.
///
/// A kapott mappának és gyökereknek már feloldottnak kell lenniük, ezt a hívó
/// végzi. A függvény nem oldja fel a `..` tagokat vagy a relatív útvonalakat.
/// Az üres gyökér nem zár ki semmit. Az összehasonlítás kis- és
/// nagybetűérzékeny, a `Path` komponensein alapul, ezért az elválasztó utáni
/// névrész-hasonlóság nem számít útvonal-ős kapcsolatnak. A PicasaPy Windowson
/// kis- és nagybetűtől függetlenül hasonlít; ez a modell ezt nem követi.
#[must_use]
pub fn is_excluded(folder: &Path, exclude_roots: &[PathBuf]) -> bool {
    exclude_roots
        .iter()
        .filter(|root| !root.as_os_str().is_empty())
        .any(|root| folder == root || folder.starts_with(root))
}
