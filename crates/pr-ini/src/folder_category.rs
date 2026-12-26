//! A mappa `.picasa.ini`-jében tárolt gyűjtemény-besorolás.
//!
//! A Picasa és a PicasaPy a `[Picasa]` `P2category` kulcsát olvassa. A beépített
//! kategóriák értéke rögzített, a saját gyűjtemények neve közvetlenül a kulcsérték.

use std::io;
use std::path::Path;

use crate::{IniDocument, IniError};

/// A mappa besorolásának modern kulcsa.
pub const CATEGORY_KEY: &str = "P2category";
/// A mappaszintű besorolást tároló INI-szakasz.
pub const FOLDER_SECTION: &str = "Picasa";
/// A Mappák beépített gyűjteményének INI-értéke.
pub const FOLDERS_ON_DISK_CATEGORY: &str = "Folders on Disk";
/// A Projektek gyűjtemény INI-értéke.
pub const PROJECTS_CATEGORY: &str = "Projects (internal)";
/// Az Egyebek gyűjtemény INI-értéke.
pub const OTHER_STUFF_CATEGORY: &str = "Other Stuff";
/// Az Exportált képek gyűjtemény INI-értéke.
pub const EXPORTED_PICTURES_CATEGORY: &str = "Exported Pictures";
/// A Webalbumok gyűjtemény INI-értéke.
pub const WEB_ALBUMS_CATEGORY: &str = "Web Albums";
/// A Rejtett mappák gyűjtemény INI-értéke.
pub const HIDDEN_FOLDERS_CATEGORY: &str = "Hidden Folders";
/// A régi Picasa-kulcs, amelyet csak a `P2category` hiányában olvasunk.
pub const LEGACY_CATEGORY_KEY: &str = "category";
/// A letöltött albumok beépített kategóriájának előtagja.
pub const DOWNLOADED_ALBUMS_PREFIX: &str = "Downloaded Albums~";

const BUILTIN: [&str; 6] = [
    FOLDERS_ON_DISK_CATEGORY,
    PROJECTS_CATEGORY,
    OTHER_STUFF_CATEGORY,
    EXPORTED_PICTURES_CATEGORY,
    WEB_ALBUMS_CATEGORY,
    HIDDEN_FOLDERS_CATEGORY,
];

/// Beolvassa a `P2category` értékét, vagy annak híján a régi `category` értéket.
pub fn read_folder_category(document: &IniDocument) -> Option<String> {
    let section = document.section(FOLDER_SECTION)?;
    [CATEGORY_KEY, LEGACY_CATEGORY_KEY]
        .into_iter()
        .filter_map(|key| section.get(key))
        .map(str::trim)
        .find(|value| !value.is_empty())
        .map(str::to_owned)
}

/// A mappa `P2category` kulcsát állítja be az INI többi sorának megtartásával.
pub fn with_folder_category(document: &IniDocument, value: &str) -> Result<IniDocument, IniError> {
    document.ertek_beallitva(FOLDER_SECTION, CATEGORY_KEY, value)
}

/// Eltávolítja a modern és a régi besorolási kulcsot.
pub fn without_folder_category(document: &IniDocument) -> Result<IniDocument, IniError> {
    document
        .kulcs_torolve(FOLDER_SECTION, CATEGORY_KEY)?
        .kulcs_torolve(FOLDER_SECTION, LEGACY_CATEGORY_KEY)
}

/// Igaz, ha a besorolás valamelyik beépített kategória, vagy a letöltött albumoké.
pub fn is_builtin_category(value: Option<&str>) -> bool {
    let Some(value) = value.map(str::trim).filter(|value| !value.is_empty()) else {
        return false;
    };
    BUILTIN
        .iter()
        .any(|builtin| builtin.eq_ignore_ascii_case(value))
        || value.eq_ignore_ascii_case("Downloaded Albums")
        || value
            .get(..DOWNLOADED_ALBUMS_PREFIX.len())
            .is_some_and(|prefix| prefix.eq_ignore_ascii_case(DOWNLOADED_ALBUMS_PREFIX))
}

/// A nem üres és nem beépített besorolás felhasználói gyűjteményt jelöl.
pub fn is_custom_collection_category(value: Option<&str>) -> bool {
    value
        .map(str::trim)
        .is_some_and(|value| !value.is_empty() && !is_builtin_category(Some(value)))
}

/// Egy mappa besorolását a `pr-ini` atomi, párhuzamos írást védő API-ján menti.
pub fn set_folder_category(folder: &Path, category: &str) -> io::Result<()> {
    crate::iras::dokumentum_frissit(&folder.join(".picasa.ini"), true, |document| {
        with_folder_category(document, category)
    })?;
    Ok(())
}

/// Mint a [`set_folder_category`], de az időközben elrejtett mappát rejtve hagyja (PicasaPy
/// `_write_folder_category`). A mappa érvényes besorolását adja vissza.
pub fn set_folder_category_keeping_hidden(folder: &Path, category: &str) -> io::Result<String> {
    let mut ervenyes = category.to_owned();
    crate::iras::dokumentum_frissit(&folder.join(".picasa.ini"), true, |document| {
        let mostani = read_folder_category(document)
            .filter(|ertek| ertek.eq_ignore_ascii_case(HIDDEN_FOLDERS_CATEGORY));
        if let Some(rejtett) = mostani {
            ervenyes = rejtett;
            return Ok(document.clone());
        }
        category.clone_into(&mut ervenyes);
        with_folder_category(document, category)
    })?;
    Ok(ervenyes)
}

/// A Mappák gyűjteménybe helyezéséhez törli a korábbi besorolást.
pub fn clear_folder_category(folder: &Path) -> io::Result<()> {
    crate::iras::dokumentum_frissit(&folder.join(".picasa.ini"), true, without_folder_category)?;
    Ok(())
}
