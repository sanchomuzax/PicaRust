// GENERÁLT FÁJL: a `tests/picasa_atvetel_meres.py` futtatott PicasaPy-kimenete.
// Kézzel ne szerkeszd; a mérő `--check` kapcsolója bájtra veti össze.
pub const PICASAPY_COMMIT: &str = "f344ecf32";
pub const STARTUP_OFFER_KEY: &str = "discovery/startupOfferDone";
pub const STARTUP_WITH_INSTALLATION_VISIBLE: bool = true;
pub const STARTUP_KEY_SET_AFTER_FIRST: bool = true;
pub const SECOND_STARTUP_RUNS: bool = false;
pub const STARTUP_WITHOUT_INSTALLATION_VISIBLE: bool = false;
pub const STARTUP_DONE_EVEN_WITHOUT_MATCH: bool = true;
pub const STARTUP_ERROR_VISIBLE: bool = false;
pub const STARTUP_ERROR_TEXT: &str = "";
pub const INTERACTIVE_ERROR_TEXT: &str = "The search failed: OSError: teszt hiba";
pub const EMPTY_ERROR_STATUS_NOT_EMPTY: bool = true;
pub const DEDUP_COUNT: usize = 2;
pub const PARTIAL_ADOPT_ONLY_VALID: bool = true;
pub const PARTIAL_ADOPT_CLOSES: bool = true;
pub const ADOPT_SKIPS_EMPTY: bool = true;
pub const NOT_NOW_CLOSES: bool = true;
pub const NOT_NOW_ADOPTED_NONE: bool = true;
pub const INVALID_FOLDER_EXISTS: bool = false;
pub const ADOPT_ENABLED_WITH_INVALID_FOLDER: bool = true;
pub const ADOPT_FORWARDS_INVALID_FOLDER: bool = true;
pub const NO_PROPOSALS_ADOPT_ENABLED: bool = false;
pub const NO_PROPOSALS_SHOWS_MANUAL_HINT: bool = true;
pub const ONLY_ALBUMS_DETECTED_EMPTY: bool = true;
pub const DETECTED_FOLDER_IS_FIRST_PICASA2: bool = true;
pub const DATA_DIALOG_PREFILLS_DETECTED_FOLDER: bool = true;
pub const URL_LOCAL_FROM_FILE_MATCHES: bool = true;
pub const URL_LOCAL_PERCENT: &str = "/picasa/Picasa2 Adat";
pub const URL_NON_FILE: &str = "";
pub const BROWSE_IDLE_ENABLED: bool = true;
pub const BROWSE_RUNNING_ENABLED: bool = true;
pub const FOLDER_DIALOG_TITLE: &str = "Choose the Picasa2 data folder";
pub const BROWSE_UPDATED_FIELD: bool = true;
pub const BROWSE_KEEPS_DIALOG_OPEN: bool = true;
pub const CLOSE_IDLE_TEXT: &str = "OK";
pub const CLOSE_IDLE_ENABLED: bool = true;
pub const CLOSE_RUNNING_TEXT: &str = "Close";
pub const CLOSE_RUNNING_ENABLED: bool = false;
pub const CLOSE_OK_CLOSES: bool = true;
pub const IDLE_HEADLINE: &str =
    "Choose a Picasa2 folder to import manually, or leave it empty to use detected installations.";
pub const RUNNING_HEADLINE: &str = "Copying names, keywords and places from Picasa...";
pub const FINISHED_HEADLINE: &str = "Done.";
pub const FINISHED_RESULT_VISIBLE: bool = true;
pub const FINISHED_RESULT_TEXT: &str = "2 folder(s) updated: 3 keyword(s), 1 place(s), 4 name(s).";
pub const NOTHING_FOUND_FLAG: bool = true;
pub const NOTHING_FOUND_HEADLINE: &str = "No Picasa data found on this computer.";
pub const ERR_MANUAL_SOURCE: &str = "Choose a Picasa2 data folder first.";
pub const ERR_MANUAL_SOURCE_HEADLINE: &str =
    "The import could not finish: Choose a Picasa2 data folder first.";
pub const ERR_MANUAL_MAPPING: &str = "Enter both paths for the drive mapping.";
pub const ERR_MANUAL_MAPPING_HEADLINE: &str =
    "The import could not finish: Enter both paths for the drive mapping.";
pub const ERR_RUNTIME_TEXT: &str = "db3 hiba";
pub const ERR_RUNTIME_HEADLINE: &str = "The import could not finish: db3 hiba";
pub const IMPORT_ENABLED_WITH_EMPTY_SOURCE: bool = true;
pub const EMPTY_SOURCE_ACTION: &str = "auto";
pub const IMPORT_ENABLED_WITH_INVALID_SOURCE: bool = true;
pub const INVALID_SOURCE_ACTION: &str = "manual";
pub const IMPORT_DISABLED_WHILE_RUNNING: bool = true;
pub const WATCHED_FILTER_EMPTY_ACCEPTED: bool = false;
pub const WATCHED_FILTER_EMPTY_REASON: &str = "ures-utvonal";
pub const WATCHED_FILTER_SAME_ROOT_ACCEPTED: bool = false;
pub const WATCHED_FILTER_SAME_ROOT_REASON: &str = "mar-figyelt";
pub const WATCHED_FILTER_SUBFOLDER_ACCEPTED: bool = true;
pub const WATCHED_FILTER_SUBFOLDER_REASON: &str = "";
pub const WATCHED_FILTER_MISSING_ACCEPTED: bool = false;
pub const WATCHED_FILTER_MISSING_REASON: &str = "nem-mappa";
pub const WATCHED_FILTER_NEW_FOLDER_ACCEPTED: bool = true;
pub const WATCHED_FILTER_NEW_FOLDER_REASON: &str = "";
pub const WATCHED_FILTER_REPEAT_ACCEPTED: bool = false;
pub const WATCHED_FILTER_REPEAT_REASON: &str = "mar-figyelt";
pub const STARTUP_OFFER_PARSE_CASES: &[(&str, bool)] = &[
    ("None", false),
    ("False", false),
    ("True", true),
    ("true", true),
    ("1", true),
    ("  TRUE  ", true),
    ("yes", false),
    ("0", false),
    ("false", false),
];
pub type TelepitesMinta = (
    &'static str,
    Option<&'static str>,
    Option<&'static str>,
    Option<&'static str>,
);
pub const DISCOVERY_LINUX_MINTA: &[TelepitesMinta] = &[
    ("Wine (~/.wine), anna", Some("$/Home/.wine/drive_c/users/anna/Local Settings/Application Data/Google/Picasa2"), Some("$/Home/.wine/drive_c/users/anna/Local Settings/Application Data/Google/Picasa2Albums"), Some("$/Home/.wine/drive_c/users/anna/Local Settings/Application Data/Google/Picasa2Albums/WatchedFolders.txt")),
    ("Wine (~/.wine), bela", None, Some("$/Home/.wine/drive_c/users/bela/AppData/Local/Google/Picasa2Albums"), Some("$/Home/.wine/drive_c/users/bela/AppData/Local/Google/Picasa2Albums/WatchedFolders.txt")),
    ("Wine ($/CustomPrefix), kata", Some("$/CustomPrefix/drive_c/users/kata/AppData/Local/google/picasa2"), None, None),
    ("Korábbi Windows (xpuser)", Some("$/WindowsOld/Documents and Settings/xpuser/Local Settings/Application Data/Google/Picasa2"), None, None),
    ("Korábbi Windows (vistauser)", None, Some("$/WindowsOld/Users/vistauser/AppData/Local/Google/Picasa2Albums"), Some("$/WindowsOld/Users/vistauser/AppData/Local/Google/Picasa2Albums/watchedfolders.txt")),
    ("Kézi mappa ($/ExtraDirect/Picasa2Albums)", None, Some("$/ExtraDirect/Picasa2Albums"), Some("$/ExtraDirect/Picasa2Albums/WatchedFolders.txt")),
    ("Kézi mappa ($/ExtraGoogle)", Some("$/ExtraGoogle/Picasa2"), Some("$/ExtraGoogle/Picasa2Albums"), None),
    ("Kézi mappa ($/ExtraAppData)", Some("$/ExtraAppData/Google/Picasa2"), None, None),
];
pub const DISCOVERY_WINDOWS_MINTA: &[TelepitesMinta] = &[
    ("Windows", Some("$/WinLocalAppData/Google/Picasa2"), Some("$/WinLocalAppData/Google/Picasa2Albums"), Some("$/WinLocalAppData/Google/Picasa2Albums/WatchedFolders.txt")),
    ("Wine (~/.wine), anna", Some("$/Home/.wine/drive_c/users/anna/Local Settings/Application Data/Google/Picasa2"), Some("$/Home/.wine/drive_c/users/anna/Local Settings/Application Data/Google/Picasa2Albums"), Some("$/Home/.wine/drive_c/users/anna/Local Settings/Application Data/Google/Picasa2Albums/WatchedFolders.txt")),
    ("Wine (~/.wine), bela", None, Some("$/Home/.wine/drive_c/users/bela/AppData/Local/Google/Picasa2Albums"), Some("$/Home/.wine/drive_c/users/bela/AppData/Local/Google/Picasa2Albums/WatchedFolders.txt")),
    ("Wine ($/CustomPrefix), kata", Some("$/CustomPrefix/drive_c/users/kata/AppData/Local/google/picasa2"), None, None),
    ("Korábbi Windows (xpuser)", Some("$/WindowsOld/Documents and Settings/xpuser/Local Settings/Application Data/Google/Picasa2"), None, None),
    ("Korábbi Windows (vistauser)", None, Some("$/WindowsOld/Users/vistauser/AppData/Local/Google/Picasa2Albums"), Some("$/WindowsOld/Users/vistauser/AppData/Local/Google/Picasa2Albums/watchedfolders.txt")),
    ("Kézi mappa ($/ExtraDirect/Picasa2Albums)", None, Some("$/ExtraDirect/Picasa2Albums"), Some("$/ExtraDirect/Picasa2Albums/WatchedFolders.txt")),
    ("Kézi mappa ($/ExtraGoogle)", Some("$/ExtraGoogle/Picasa2"), Some("$/ExtraGoogle/Picasa2Albums"), None),
    ("Kézi mappa ($/ExtraAppData)", Some("$/ExtraAppData/Google/Picasa2"), None, None),
];
