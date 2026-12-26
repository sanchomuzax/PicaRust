//! Az áthelyezés ellen védett mappák (#937): a PicasaPy `is_system_path` és `known_folders`
//! szabálya. Ugyanez dönti el a menütétel szürkeségét és a végrehajtás megállását.

use std::cell::RefCell;
use std::path::{Path, PathBuf};

/// A rendszer könyvtárai, mindkét platformé (PicasaPy `_SYSTEM_PATHS`).
const RENDSZERUTAK: [&str; 23] = [
    "/",
    "/bin",
    "/boot",
    "/dev",
    "/etc",
    "/home",
    "/lib",
    "/opt",
    "/proc",
    "/root",
    "/run",
    "/sbin",
    "/srv",
    "/sys",
    "/tmp",
    "/usr",
    "/var",
    "C:\\",
    "C:\\Windows",
    "C:\\Program Files",
    "C:\\Program Files (x86)",
    "C:\\Users",
    "C:\\ProgramData",
];

/// A saját mappa és az ismert mappák. A vizsgálat szöveges, lemezt nem olvas, ezért a felület
/// szálán is hívható; a feloldás a végrehajtó dolga.
#[derive(Debug, Clone, Default)]
pub(crate) struct Vedett {
    home: Option<PathBuf>,
    ismert: Vec<PathBuf>,
}

fn normal(ut: &Path) -> String {
    let szoveg = ut.components().collect::<PathBuf>();
    let szoveg = szoveg.to_string_lossy().replace('\\', "/");
    let szoveg = szoveg.trim_end_matches('/');
    if cfg!(windows) {
        szoveg.to_lowercase()
    } else {
        szoveg.to_owned()
    }
}

impl Vedett {
    pub(crate) fn uj(home: Option<PathBuf>, ismert: Vec<PathBuf>) -> Self {
        Self { home, ismert }
    }

    /// A jelképes linken át elért mappák a feloldott helyükkel együtt védettek, mint a
    /// PicasaPy-ban. Lemezt olvas.
    pub(super) fn feloldottal(self) -> Self {
        let feloldott: Vec<PathBuf> = self
            .home
            .iter()
            .chain(&self.ismert)
            .map(|ut| crate::munkasok::figyelt_gyokerek::feloldott_utvonal(ut))
            .collect();
        let ismert = self.ismert.into_iter().chain(feloldott).collect();
        Self { ismert, ..self }
    }

    /// A futó rendszer ismert mappái. Lemezt olvas (Windowson PowerShellt indít), ezért
    /// háttérszálon hívandó.
    pub(crate) fn rendszer() -> Self {
        let valtozo = |nev: &str| {
            std::env::var_os(nev)
                .filter(|ertek| !ertek.is_empty())
                .map(PathBuf::from)
        };
        if cfg!(windows) {
            let valodi = crate::rendszermappak_windows::rendszer();
            let home = valtozo("USERPROFILE");
            let ismert = [
                &valodi.asztal,
                &valodi.dokumentumok,
                &valodi.kepek,
                &valodi.zene,
                &valodi.videok,
            ]
            .into_iter()
            .flatten()
            .cloned()
            .chain(
                ["APPDATA", "LOCALAPPDATA", "ProgramData"]
                    .into_iter()
                    .filter_map(valtozo),
            )
            .collect();
            return Self::uj(home, ismert).feloldottal();
        }
        let home = valtozo("HOME");
        let Some(sajat) = home.clone() else {
            return Self::default();
        };
        let beallitas = valtozo("XDG_CONFIG_HOME").unwrap_or_else(|| sajat.join(".config"));
        let fajl = std::fs::read_to_string(beallitas.join("user-dirs.dirs")).unwrap_or_default();
        let mut ismert = xdg_mappak(&sajat, &fajl);
        ismert.push(valtozo("XDG_DATA_HOME").unwrap_or_else(|| sajat.join(".local").join("share")));
        let kozos = valtozo("XDG_DATA_DIRS")
            .unwrap_or_else(|| PathBuf::from("/usr/local/share:/usr/share"));
        ismert.extend(std::env::split_paths(&kozos));
        Self::uj(home, ismert).feloldottal()
    }

    /// Igaz, ha a mappa nem helyezhető át.
    pub(crate) fn vedett(&self, ut: &Path) -> bool {
        if ut.parent().is_none() {
            return true;
        }
        let keresett = normal(ut);
        let kisbetus = keresett.to_lowercase();
        RENDSZERUTAK.iter().any(|rendszer| {
            kisbetus
                == rendszer
                    .replace('\\', "/")
                    .trim_end_matches('/')
                    .to_lowercase()
        }) || self
            .home
            .iter()
            .chain(&self.ismert)
            .any(|mappa| normal(mappa) == keresett)
    }
}

thread_local! {
    // a felület szála lemezt nem olvashat: az ismert mappákat háttérszál adja át
    static FELULETI: RefCell<Vedett> = RefCell::default();
}

/// A menü ezentúl ezekkel az ismert mappákkal szürkít.
pub(crate) fn feluleti_beallit(vedettek: Vedett) {
    FELULETI.with(|feluleti| *feluleti.borrow_mut() = vedettek);
}

/// Igaz, ha a mappa menütétele élő lehet. A felület szálán hívandó, lemezt nem olvas.
pub(crate) fn athelyezheto(ut: &str) -> bool {
    !ut.is_empty() && FELULETI.with(|feluleti| !feluleti.borrow().vedett(Path::new(ut)))
}

/// Az öt felhasználói mappa a `user-dirs.dirs` tartalmából; a hiányzó az angol alapnéven, mint
/// a Qt `QStandardPaths`.
pub(super) fn xdg_mappak(home: &Path, fajl: &str) -> Vec<PathBuf> {
    [
        ("XDG_PICTURES_DIR", "Pictures"),
        ("XDG_DESKTOP_DIR", "Desktop"),
        ("XDG_MUSIC_DIR", "Music"),
        ("XDG_VIDEOS_DIR", "Videos"),
        ("XDG_DOCUMENTS_DIR", "Documents"),
    ]
    .into_iter()
    .map(|(kulcs, alap)| {
        fajl.lines()
            .filter_map(|sor| sor.trim().split_once('='))
            .filter(|(nev, _)| nev.trim() == kulcs)
            .map(|(_, ertek)| ertek.trim().trim_matches('"'))
            .filter_map(|ertek| match ertek.strip_prefix("$HOME") {
                Some(maradek) => Some(home.join(maradek.trim_start_matches('/'))),
                None => Some(PathBuf::from(ertek)).filter(|ut| ut.is_absolute()),
            })
            .next_back()
            .unwrap_or_else(|| home.join(alap))
    })
    .collect()
}
