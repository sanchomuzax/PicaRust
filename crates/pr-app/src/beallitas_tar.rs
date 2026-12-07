//! A nézetbeállítások, rendszermappák és figyelt gyökerek lemezkezelése (háttérszálon hívandó).

use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::mpsc::{self, Sender};

use crate::mappalista_nezet::{
    RendszerMappak, TaroltBeallitas, TaroltErtek, KULCS_BELYEGKEPEK, KULCS_EGYSZERUSITETT,
    KULCS_FA_NEZET, KULCS_FORDITOTT, KULCS_GYOKER, KULCS_RENDEZES,
};
use crate::naplo;

/// A nézetbeállításokat tároló INI-fájl neve a felhasználói adatmappában.
pub const BEALLITAS_FAJL: &str = "beallitasok.ini";

/// A tartós tárolóból beolvasott, birtokolt beállításértékek.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct TaroltMappalistaAdat {
    pub fa_nezet: Option<String>,
    pub egyszerusitett: Option<String>,
    pub belyegkepek: Option<String>,
    pub gyoker: Option<String>,
    pub rendezes: Option<String>,
    pub forditott: Option<String>,
}

impl TaroltMappalistaAdat {
    /// Kölcsönzött nézetet ad a `MappalistaNezetAllapot::betolt` számára.
    pub fn as_tarolt(&self) -> TaroltBeallitas<'_> {
        TaroltBeallitas {
            fa_nezet: self.fa_nezet.as_deref(),
            egyszerusitett: self.egyszerusitett.as_deref(),
            belyegkepek: self.belyegkepek.as_deref(),
            gyoker: self.gyoker.as_deref(),
            rendezes: self.rendezes.as_deref(),
            forditott: self.forditott.as_deref(),
        }
    }
}

/// Beolvassa a tárolt nézetbeállításokat a megadott adatmappából.
pub fn beolvas(gyorstar: &Path) -> TaroltMappalistaAdat {
    let ut = gyorstar.join(BEALLITAS_FAJL);
    let Ok(tartalom) = std::fs::read_to_string(ut) else {
        return TaroltMappalistaAdat::default();
    };
    ertelmez(&tartalom)
}

fn ertelmez(tartalom: &str) -> TaroltMappalistaAdat {
    let mut adat = TaroltMappalistaAdat::default();
    for sor in tartalom.lines() {
        let tisztitott = sor.trim();
        if tisztitott.is_empty() || tisztitott.starts_with('#') || tisztitott.starts_with(';') {
            continue;
        }
        let Some((kulcs, ertek)) = tisztitott.split_once('=') else {
            continue;
        };
        let kulcs = kulcs.trim();
        let ertek = ertek.trim().to_owned();
        match kulcs {
            KULCS_FA_NEZET => adat.fa_nezet = Some(ertek),
            KULCS_EGYSZERUSITETT => adat.egyszerusitett = Some(ertek),
            KULCS_BELYEGKEPEK => adat.belyegkepek = Some(ertek),
            KULCS_GYOKER => adat.gyoker = Some(ertek),
            KULCS_RENDEZES => adat.rendezes = Some(ertek),
            KULCS_FORDITOTT => adat.forditott = Some(ertek),
            _ => {}
        }
    }
    adat
}

/// Atomikusan frissíti a megadott kulcsokat a beállításfájlban, az ismeretlen sorokat megtartva.
pub fn kiir(gyorstar: &Path, valtozasok: &[(&str, TaroltErtek)]) -> Result<(), String> {
    if valtozasok.is_empty() {
        return Ok(());
    }
    std::fs::create_dir_all(gyorstar).map_err(|hiba| hiba.to_string())?;
    let cel = gyorstar.join(BEALLITAS_FAJL);
    let meglevo = std::fs::read_to_string(&cel).unwrap_or_default();

    let mut uj_ertekek: HashMap<&str, String> = HashMap::new();
    for (kulcs, ertek) in valtozasok {
        let szoveg = match ertek {
            TaroltErtek::Logikai(true) => "true".to_owned(),
            TaroltErtek::Logikai(false) => "false".to_owned(),
            TaroltErtek::Szoveg(s) => s.clone(),
        };
        uj_ertekek.insert(*kulcs, szoveg);
    }

    let mut kimenet = Vec::new();
    for sor in meglevo.lines() {
        let tisztitott = sor.trim();
        if !tisztitott.is_empty() && !tisztitott.starts_with('#') && !tisztitott.starts_with(';') {
            if let Some((kulcs, _)) = tisztitott.split_once('=') {
                let kulcs = kulcs.trim();
                if let Some(uj) = uj_ertekek.remove(kulcs) {
                    kimenet.push(format!("{kulcs}={uj}"));
                    continue;
                }
            }
        }
        kimenet.push(sor.to_owned());
    }
    let mut maradek: Vec<(&str, String)> = uj_ertekek.into_iter().collect();
    maradek.sort_by(|a, b| a.0.cmp(b.0));
    for (kulcs, ertek) in maradek {
        kimenet.push(format!("{kulcs}={ertek}"));
    }

    let mut bajtok = kimenet.join("\n");
    if !bajtok.is_empty() {
        bajtok.push('\n');
    }
    let ideiglenes = gyorstar.join(format!("{BEALLITAS_FAJL}.tmp.{}", std::process::id()));
    std::fs::write(&ideiglenes, bajtok.as_bytes()).map_err(|hiba| hiba.to_string())?;
    // A `std::fs::rename` a meglévő célt Windowson is felülírja (a std dokumentált
    // viselkedése: "replacing the original file if `to` already exists"), ezért a csere
    // egy lépés, a régi fájlt nem kell előbb törölni.
    std::fs::rename(&ideiglenes, &cel).map_err(|hiba| hiba.to_string())?;
    Ok(())
}

enum MentesUzenet {
    Ir(Vec<(&'static str, TaroltErtek)>),
    #[cfg(test)]
    Szinkron(Sender<()>),
}

/// Sorosított háttérszálon író beállításmentő, hogy a felület szála sose végezzen lemezműveletet.
pub struct BeallitasIro {
    ki: Sender<MentesUzenet>,
}

impl BeallitasIro {
    /// Elindítja a háttér-mentő szálat a cél adatmappával.
    pub fn indit(gyorstar: PathBuf) -> Self {
        let (ki, be) = mpsc::channel::<MentesUzenet>();
        std::thread::spawn(move || {
            for uzenet in be {
                match uzenet {
                    MentesUzenet::Ir(valtozasok) => {
                        if let Err(hiba) = kiir(&gyorstar, &valtozasok) {
                            naplo(&format!("beallitas-mentesi hiba: {hiba}"));
                        }
                    }
                    #[cfg(test)]
                    MentesUzenet::Szinkron(ack) => {
                        let _ = ack.send(());
                    }
                }
            }
        });
        Self { ki }
    }

    /// Sorba teszi a beállításváltozások háttérbeli mentését.
    pub fn ment(&self, valtozasok: Vec<(&'static str, TaroltErtek)>) {
        if valtozasok.is_empty() {
            return;
        }
        if self.ki.send(MentesUzenet::Ir(valtozasok)).is_err() {
            naplo("a beallitasmento szal leallt");
        }
    }

    #[cfg(test)]
    pub fn kivar(&self) {
        let (ack_ki, ack_be) = mpsc::channel();
        if self.ki.send(MentesUzenet::Szinkron(ack_ki)).is_ok() {
            let _ = ack_be.recv();
        }
    }
}

/// A rendszermappák XDG-kulcsa és alapneve az egyszerűsített fa sorrendjében
/// (`picasa-mappanezet.md`: Képek, Zene, Videók, Dokumentumok, Asztal).
const FA_RENDSZERMAPPAK: [(&str, &str); 5] = [
    ("XDG_PICTURES_DIR", "Pictures"),
    ("XDG_MUSIC_DIR", "Music"),
    ("XDG_VIDEOS_DIR", "Videos"),
    ("XDG_DOCUMENTS_DIR", "Documents"),
    ("XDG_DESKTOP_DIR", "Desktop"),
];

fn sajat_mappa() -> Option<PathBuf> {
    std::env::var_os("HOME")
        .or_else(|| std::env::var_os("USERPROFILE"))
        .map(PathBuf::from)
}

/// Egy XDG-kulcs beállított értéke: környezeti változó, ennek híján `user-dirs.dirs`.
fn xdg_beallitasok(home: Option<&Path>) -> impl Fn(&str) -> Option<PathBuf> {
    let fajlbol = xdg_felhasznaloi_mappak(home);
    move |kulcs| {
        std::env::var_os(kulcs)
            .map(PathBuf::from)
            .or_else(|| fajlbol.get(kulcs).cloned())
    }
}

fn rendszermappa(
    home: Option<&Path>,
    beallitott: &impl Fn(&str) -> Option<PathBuf>,
    (kulcs, alapnev): (&str, &str),
) -> Option<PathBuf> {
    beallitott(kulcs)
        .or_else(|| home.map(|sajat| sajat.join(alapnev)))
        .filter(|ut| ut.is_dir())
}

/// Feloldja a létező rendszermappákat (`Desktop`, `Documents`, `Pictures`). Háttérszálon hívandó.
pub fn rendszermappak_feloldasa() -> RendszerMappak {
    let home = sajat_mappa();
    let beallitott = xdg_beallitasok(home.as_deref());
    let feloldott = |mappa| {
        rendszermappa(home.as_deref(), &beallitott, mappa)
            .map(|ut| ut.to_string_lossy().into_owned())
    };
    RendszerMappak {
        desktop: feloldott(("XDG_DESKTOP_DIR", "Desktop")),
        mydocs: feloldott(("XDG_DOCUMENTS_DIR", "Documents")),
        mypics: feloldott(("XDG_PICTURES_DIR", "Pictures")),
    }
}

/// Az egyszerűsített fa rendszermappái. Háttérszálon hívandó.
pub fn fa_rendszermappak() -> Vec<String> {
    let home = sajat_mappa();
    fa_rendszermappak_ebbol(home.as_deref(), xdg_beallitasok(home.as_deref()))
}

/// A létezők a rögzített sorrendben; a saját mappára állított (kikapcsolt) bejegyzés kimarad.
fn fa_rendszermappak_ebbol(
    home: Option<&Path>,
    beallitott: impl Fn(&str) -> Option<PathBuf>,
) -> Vec<String> {
    FA_RENDSZERMAPPAK
        .iter()
        .filter_map(|&mappa| rendszermappa(home, &beallitott, mappa))
        .filter(|ut| Some(ut.as_path()) != home)
        .map(|ut| ut.to_string_lossy().into_owned())
        .collect()
}

fn xdg_felhasznaloi_mappak(home: Option<&Path>) -> HashMap<String, PathBuf> {
    let mut terkep = HashMap::new();
    let Some(home_ut) = home else {
        return terkep;
    };
    let konfig_ut = std::env::var_os("XDG_CONFIG_HOME")
        .map(PathBuf::from)
        .unwrap_or_else(|| home_ut.join(".config"))
        .join("user-dirs.dirs");
    let Ok(tartalom) = std::fs::read_to_string(konfig_ut) else {
        return terkep;
    };
    for sor in tartalom.lines() {
        let tisztitott = sor.trim();
        if tisztitott.is_empty() || tisztitott.starts_with('#') {
            continue;
        }
        let Some((kulcs, ertek)) = tisztitott.split_once('=') else {
            continue;
        };
        let ertek = ertek.trim().trim_matches('"');
        let feloldott = if let Some(maradek) = ertek.strip_prefix("$HOME/") {
            home_ut.join(maradek)
        } else if ertek == "$HOME" {
            home_ut.to_path_buf()
        } else {
            PathBuf::from(ertek)
        };
        terkep.insert(kulcs.trim().to_owned(), feloldott);
    }
    terkep
}

/// Beolvassa a figyelt gyökereket a `watchedfolders.txt`-ből, vagy visszaesik a fő gyökérre.
pub fn figyelt_gyokerek_beolvas(gyorstar: &Path, gyoker: &Path) -> Vec<String> {
    let watched_fajl = gyorstar.join("watchedfolders.txt");
    if let Ok(bajtok) = std::fs::read(watched_fajl) {
        if let Ok(lista) = pr_scan::watched::read_watched_folders(&bajtok) {
            if !lista.is_empty() {
                return lista;
            }
        }
    }
    let gyoker_str = gyoker.to_string_lossy().into_owned();
    if gyoker_str.chars().count() >= 3 {
        vec![gyoker_str]
    } else {
        Vec::new()
    }
}

#[cfg(test)]
mod tesztek {
    use super::*;

    #[test]
    fn a_rendszermappak_a_spec_sorrendjeben_a_letezok_a_sajatmappa_nelkul() -> Result<(), String> {
        let sajat = Path::new(env!("CARGO_MANIFEST_DIR"))
            .ancestors()
            .nth(2)
            .ok_or_else(|| "nem található a munkafa gyökere".to_string())?
            .join(".tmp")
            .join(format!("pr-342-rendszer-{}", std::process::id()));
        for nev in ["Pictures", "Filmek", "Documents", "Desktop"] {
            std::fs::create_dir_all(sajat.join(nev)).map_err(|hiba| hiba.to_string())?;
        }

        let kapott = fa_rendszermappak_ebbol(Some(&sajat), |kulcs| match kulcs {
            // a `$HOME/` érték a user-dirs.dirs szerint kikapcsolt mappa
            "XDG_MUSIC_DIR" => Some(sajat.clone()),
            "XDG_VIDEOS_DIR" => Some(sajat.join("Filmek")),
            _ => None,
        });

        let vart: Vec<String> = ["Pictures", "Filmek", "Documents", "Desktop"]
            .iter()
            .map(|nev| sajat.join(nev).to_string_lossy().into_owned())
            .collect();
        let _ = std::fs::remove_dir_all(&sajat);
        assert_eq!(kapott, vart);
        Ok(())
    }

    #[test]
    fn az_ures_figyelt_lista_mentett_ures_erteket_jelent() -> Result<(), String> {
        let tarolo = Path::new(env!("CARGO_MANIFEST_DIR"))
            .ancestors()
            .nth(2)
            .ok_or_else(|| "nem található a munkafa gyökere".to_string())?
            .join(".tmp")
            .join(format!("pr-360-ures-figyelt-{}", std::process::id()));
        std::fs::create_dir_all(&tarolo).map_err(|hiba| hiba.to_string())?;
        std::fs::write(tarolo.join("watchedfolders.txt"), []).map_err(|hiba| hiba.to_string())?;
        let kapott = figyelt_gyokerek_beolvas(&tarolo, Path::new("/keptar"));
        let _ = std::fs::remove_dir_all(&tarolo);
        assert!(kapott.is_empty());
        Ok(())
    }
}
