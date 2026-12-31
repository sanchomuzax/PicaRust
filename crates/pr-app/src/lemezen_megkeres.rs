//! Keresés a lemezen: a rendszer fájlkezelőjének parancssora (a PicasaPy `fileops/reveal.py`
//! mintája). Tiszta rész: a rendszert paraméterben kapja, a folyamatindítást az [`Indito`] végzi.

use std::ffi::{OsStr, OsString};
use std::io;
use std::path::{Path, PathBuf};

/// Amelyik rendszer fájlkezelőjét hívjuk.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Platform {
    Windows,
    MacOs,
    Linux,
}

impl Platform {
    /// A futó rendszer.
    pub fn futo() -> Self {
        if cfg!(windows) {
            Self::Windows
        } else if cfg!(target_os = "macos") {
            Self::MacOs
        } else {
            Self::Linux
        }
    }
}

/// Amit a fájlkezelőben meg kell mutatni.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Celpont {
    Kep(PathBuf),
    Mappa(PathBuf),
    /// A fájl megnyitása a rendszer társított programja segítségével (#1000).
    Megnyitas(PathBuf),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
/// Amire a menüpont vagy a billentyű vonatkozik.
pub enum Cel {
    /// A kijelölt képek (a nézőben a mutatott kép).
    Kepek,
    /// Ugyanaz a kép helyi menüjéből: kijelölés híján a jobb kattintott kép.
    HelyiKepek,
    /// A megnyitott mappa.
    Mappa,
    /// A jobb kattintott mappa.
    HelyiMappa,
    /// A kijelölt képek megnyitása a társított programmal, a Fájl menüből vagy
    /// Ctrl+Shift+O-val: a hibák összegző üzenetben jönnek, egyetlen képnél is.
    Megnyitas,
    /// A néző Fájl megnyitása tétele: a mutatott kép, egyedi hibaüzenettel.
    NezoMegnyitas,
    /// A jobb kattintott kép megnyitása a társított programmal.
    HelyiMegnyitas,
    /// A célkép megőrzött eredeti fájlja a fájlkezelőben.
    Eredeti,
    /// A jobb kattintott kép valódi mappája a könyvtárban.
    Picasaban,
}
impl Cel {
    pub(crate) const MIND: [Self; 9] = [
        Self::Kepek,
        Self::HelyiKepek,
        Self::Mappa,
        Self::HelyiMappa,
        Self::Megnyitas,
        Self::NezoMegnyitas,
        Self::HelyiMegnyitas,
        Self::Eredeti,
        Self::Picasaban,
    ];
    /// A `MenuAllapot.lemezen-kerve` visszahívás paramétere.
    pub fn azonosito(self) -> &'static str {
        match self {
            Self::Kepek => "kepek",
            Self::HelyiKepek => "helyi-kepek",
            Self::Mappa => "mappa",
            Self::HelyiMappa => "helyi-mappa",
            Self::Megnyitas => "megnyitas",
            Self::NezoMegnyitas => "nezo-megnyitas",
            Self::HelyiMegnyitas => "helyi-megnyitas",
            Self::Eredeti => "eredeti",
            Self::Picasaban => "picasaban",
        }
    }
}

/// Az eredeti-próba könyvelése (#1000): a nyitott kép- vagy nézőmenü célképéről mit
/// tudunk. A próba háttérszálon fut, a válaszok bármilyen sorrendben érkezhetnek.
#[derive(Debug, Default)]
pub struct EredetiKoveto {
    probalt: Option<PathBuf>,
    ismert: Option<bool>,
}

impl EredetiKoveto {
    /// A nyitott menü célképe (`None`, ha nincs nyitott kép- vagy nézőmenü). Igaz, ha más,
    /// mint az előző: ekkor a tudás elévül, és új próba kell.
    pub fn celkep_valtozott(&mut self, celkep: Option<&Path>) -> bool {
        if self.probalt.as_deref() == celkep {
            return false;
        }
        self.probalt = celkep.map(Path::to_path_buf);
        self.ismert = None;
        true
    }

    /// Egy megérkezett válasz; a korábban nyitott menü késői válasza nem írja felül a
    /// mostani képét.
    pub fn valasz(&mut self, ut: &Path, van: bool) {
        if self.probalt.as_deref() == Some(ut) {
            self.ismert = Some(van);
        }
    }

    /// Van-e a mostani célképnek megőrzött eredetije; `None`, amíg nincs válasz.
    pub fn ismert(&self) -> Option<bool> {
        self.ismert
    }
}

/// A kép megőrzött eredetije a PicasaPy `find_original_backup` szabályával: a két
/// eredeti-mappa közül a régi `Originals` előbb, azonos fájlnévvel. Lemezt olvas, ezért
/// háttérszálról hívandó.
pub fn megorzott_eredeti(ut: &Path) -> Option<PathBuf> {
    let (mappa, nev) = (ut.parent()?, ut.file_name()?);
    ["Originals", ".picasaoriginals"]
        .iter()
        .map(|dir| mappa.join(dir).join(nev))
        .find(|cel| cel.is_file())
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Argumentumok {
    /// Egyetlen, karakterre pontos parancssor-darab (Windows).
    Nyers(OsString),
    Lista(Vec<OsString>),
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Parancssor {
    pub program: &'static str,
    pub argumentumok: Argumentumok,
}

/// A folyamat végének kivárása: a kilépési kód.
pub type Varakozas = Box<dyn FnOnce() -> io::Result<i32> + Send>;

pub trait Indito: Send + Sync {
    fn indit(&self, parancs: &Parancssor) -> io::Result<Varakozas>;
}

/// Egy fájl mappája; puszta fájlnévnél az aktuális mappa.
fn szulo(ut: &Path) -> &Path {
    ut.parent()
        .filter(|szulo| !szulo.as_os_str().is_empty())
        .unwrap_or_else(|| Path::new("."))
}

/// Az Intéző csak a fordított perjelet érti.
fn windowsos(ut: &Path) -> OsString {
    ut.to_str().map_or_else(
        || ut.as_os_str().to_os_string(),
        |szoveg| OsString::from(szoveg.replace('/', "\\")),
    )
}

fn idezve(elotag: &str, ut: &Path) -> Argumentumok {
    let mut sor = OsString::from(elotag);
    sor.push("\"");
    sor.push(windowsos(ut));
    sor.push("\"");
    Argumentumok::Nyers(sor)
}

/// A Windowsos megnyitás parancsa: az `Invoke-Item` viszi a `LiteralPath` kapcsolót,
/// a `Start-Process` nem. Az út egyszeres idézőjel között áll, minden idézőjel
/// kétszer írva, a típusos aposztrófok is, ahogy a Társítás lekérdezése teszi.
fn windows_megnyitas(ut: &Path) -> Argumentumok {
    let mut ut = windowsos(ut).to_string_lossy().into_owned();
    for jel in ['\'', '\u{2018}', '\u{2019}', '\u{201A}', '\u{201B}'] {
        ut = ut.replace(jel, &format!("{jel}{jel}"));
    }
    let parancs = format!("Invoke-Item -LiteralPath '{ut}' -ErrorAction Stop");
    lista(&[
        OsStr::new("-NoProfile"),
        OsStr::new("-NonInteractive"),
        OsStr::new("-Command"),
        OsStr::new(&parancs),
    ])
}

fn lista(elemek: &[&OsStr]) -> Argumentumok {
    Argumentumok::Lista(elemek.iter().map(|elem| (*elem).to_os_string()).collect())
}

pub fn parancssor(platform: Platform, cel: &Celpont) -> Parancssor {
    let (program, argumentumok) = match (platform, cel) {
        (Platform::Windows, Celpont::Kep(ut)) => ("explorer", idezve("/select,", ut)),
        (Platform::Windows, Celpont::Mappa(ut)) => ("explorer", idezve("", ut)),
        (Platform::MacOs, Celpont::Kep(ut)) => ("open", lista(&[OsStr::new("-R"), ut.as_os_str()])),
        (Platform::MacOs, Celpont::Mappa(ut)) => ("open", lista(&[ut.as_os_str()])),
        // Linuxon nincs közös kijelölő parancs: a fájl mappája nyílik meg
        (Platform::Linux, Celpont::Kep(ut)) => ("xdg-open", lista(&[szulo(ut).as_os_str()])),
        (Platform::Linux, Celpont::Mappa(ut)) => ("xdg-open", lista(&[ut.as_os_str()])),
        (Platform::Windows, Celpont::Megnyitas(ut)) => ("powershell.exe", windows_megnyitas(ut)),
        (Platform::MacOs, Celpont::Megnyitas(ut)) => ("open", lista(&[ut.as_os_str()])),
        (Platform::Linux, Celpont::Megnyitas(ut)) => ("xdg-open", lista(&[ut.as_os_str()])),
    };
    Parancssor {
        program,
        argumentumok,
    }
}

/// Mappánként az első kép, a kapott sorrendben (a PicasaPy `revealPhotos` szabálya).
pub fn mappankent_az_elso(kepek: &[PathBuf]) -> Vec<PathBuf> {
    let mut mappak = std::collections::HashSet::new();
    kepek
        .iter()
        .filter(|kep| mappak.insert(szulo(kep)))
        .cloned()
        .collect()
}

/// Az Intéző a sikeres megnyitás után is nem nulla kóddal lép ki, ezért Windowson nem számít.
pub fn kilepes_hibas(platform: Platform, kod: i32) -> bool {
    platform != Platform::Windows && kod != 0
}

/// Az az útvonal, amelyet a hibaüzenet megnevez.
fn cel_utja(platform: Platform, cel: &Celpont) -> &Path {
    match cel {
        Celpont::Kep(ut) if platform == Platform::Linux => szulo(ut),
        Celpont::Kep(ut) | Celpont::Mappa(ut) | Celpont::Megnyitas(ut) => ut,
    }
}

fn nem_indult(program: &str, ut: &Path) -> String {
    format!(
        "A fájlkezelő megnyitása sikertelen ({program} hiányzik?): {}",
        ut.display()
    )
}

fn hibas_kod(kod: i32, ut: &Path) -> String {
    format!(
        "A fájlkezelő megnyitása sikertelen (kilépési kód: {kod}): {}",
        ut.display()
    )
}

/// A megnyitás hibája a PicasaPy `openPhoto` üzenetével.
fn megnyitas_hibaja(ut: &Path) -> String {
    format!("nem sikerült megnyitni: {}", ut.display())
}

/// Sorban elindítja a célpontokhoz tartozó fájlkezelőt, és megvárja mindet. Egy célpont
/// hibája nem állítja meg a többit. Több kép megnyitásának hibáit egyetlen összegzés
/// jelenti, mint a PicasaPy `openPhotosInDefaultEditor` ága: ez az összegző ág
/// (`osszegzo`), egyetlen hibás fájlnál is darabszámot mutató üzenettel (1/1). A néző és a
/// kép helyi menüjének megnyitása egyedi üzenetet ad. Háttérszálról hívandó:
/// a megnyitandó fájl létezése is itt dől el, minden rendszeren.
pub fn futtat(
    platform: Platform,
    celok: &[Celpont],
    osszegzo: bool,
    indito: &dyn Indito,
    jelents: &(dyn Fn(String) + Sync),
) {
    let megnyitasok = celok
        .iter()
        .filter(|cel| matches!(cel, Celpont::Megnyitas(_)))
        .count();
    let hibak = std::sync::Mutex::new(Vec::new());
    let jegyez = |sorszam: usize, megnyitas: bool, uzenet: String| {
        if megnyitas && osszegzo {
            if let Ok(mut hibak) = hibak.lock() {
                hibak.push((sorszam, megnyitas, uzenet));
            }
        } else {
            jelents(uzenet);
        }
    };
    std::thread::scope(|hatokor| {
        for (sorszam, cel) in celok.iter().enumerate() {
            let parancs = parancssor(platform, cel);
            let program = parancs.program;
            let ut = cel_utja(platform, cel);
            let megnyitas = matches!(cel, Celpont::Megnyitas(_));
            if megnyitas && !ut.is_file() && !ut.to_string_lossy().starts_with("\\\\") {
                jegyez(sorszam, true, format!("nincs ilyen fájl: {}", ut.display()));
                continue;
            }
            let hiba = if megnyitas {
                megnyitas_hibaja(ut)
            } else {
                nem_indult(program, ut)
            };
            let Ok(varakozas) = indito.indit(&parancs) else {
                jegyez(sorszam, megnyitas, hiba);
                continue;
            };
            let jegyez = &jegyez;
            let tartalek_hiba = hiba.clone();
            let kivaras = move || match varakozas() {
                Ok(kod) if kod != 0 && (megnyitas || kilepes_hibas(platform, kod)) => {
                    let uzenet = if megnyitas {
                        megnyitas_hibaja(ut)
                    } else {
                        hibas_kod(kod, ut)
                    };
                    jegyez(sorszam, megnyitas, uzenet);
                }
                Ok(_) => {}
                Err(_) => jegyez(sorszam, megnyitas, hiba),
            };
            if std::thread::Builder::new()
                .spawn_scoped(hatokor, kivaras)
                .is_err()
            {
                jegyez(sorszam, megnyitas, tartalek_hiba);
            }
        }
    });
    let hibak = hibak.into_inner().unwrap_or_else(|hiba| hiba.into_inner());
    if osszegzo && !hibak.is_empty() {
        let hiba_db = hibak.len();
        jelents(format!(
            "A rendszer alapértelmezett alkalmazása nem tudta \
            megnyitni a kijelölt fájlok {hiba_db}/{megnyitasok} részét."
        ));
    }
}

#[cfg(test)]
#[path = "lemezen_megkeres_tesztek.rs"]
mod tesztek;
