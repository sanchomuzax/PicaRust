//! A figyelt mappák listájának tiszta olvasása és írása.

use crate::config_files::{read_path_list, write_path_list, InvalidUtf8Error};

/// A figyelt mappák listájának beolvasása bájtokból.
pub fn read_watched_folders(bytes: &[u8]) -> Result<Vec<String>, InvalidUtf8Error> {
    read_path_list(bytes)
}

/// A figyelt mappák listájának előállítása UTF-8 bájtokként.
#[must_use]
pub fn write_watched_folders(folders: &[String]) -> Vec<u8> {
    write_path_list(folders)
}
