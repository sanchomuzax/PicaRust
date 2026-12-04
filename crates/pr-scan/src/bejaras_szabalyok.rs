//! A képtár bejárásának szabályai a PicasaPy bejárója szerint (#238).
//!
//! A mérce a PicasaPy `scanner/walker.py` és `scanner/name_filters.py` fájlja; az elvárt
//! eredményeket a `tests/meres_szabalyok.py` futtatott PicasaPy-kimenete adja.
//!
//! 1. **Rejtett almappák.** A ponttal kezdődő nevű almappa kimarad a tartalmával együtt, a
//!    szimbolikus link is a saját nevével dönt. A rejtett fájl számít (`.titkos.jpg` kép), a
//!    bejárás gyökerét a neve nem zárja ki.
//! 2. **Szimbolikus linkek.** A mappára mutató linket követi, és az eredményben a link
//!    útvonala szerepel, nem a célé. A fájlra mutató link fájlként számít, a méretet és az
//!    időt a cél adja. A törött link kimarad. A bejárt mappák `(eszköz, inode)` azonosítóját
//!    nyilvántartja, ezért a körös vagy ismétlődő célú link kimarad, és a névsor szerint
//!    elsőként elért útvonal nyer. A PicasaPy itt sem fut végtelen ciklusba (mérve); az
//!    egyetlen eltérés, hogy ő figyelmeztetést naplóz, ez a csomag nem naplóz.
//! 3. **Névszűrő.** A [`NevSzuro`] a PicasaPy gyári `NameFilters` értékeit adja: a mappa
//!    teljes nevét hasonlítja kis- és nagybetű nélkül (nem részleges egyezés), és az
//!    útvonal-előtagok alatti fák kimaradnak.
//! 4. **Ini-only mappa.** A [`BejarasBeallitas::ini_mappak`] kapcsolóval a csak `.picasa.ini`
//!    (vagy `Picasa.ini`) fájlt tartalmazó mappa is bekerül, kép nélkül. Kapcsoló nélkül nem.
//!
//! Nem része a bejárásnak, szándékosan: a PicasaPy kizárólistája (`exclude`), a kihagyás-
//! predikátum, a hibás bejegyzések listája, és a megszakadt írások ideiglenes fájljainak
//! törlése (a csomag csak olvas). A gyökér útvonalát a hívó adja meg, a PicasaPy feloldja.

use std::collections::HashSet;
use std::ffi::OsString;
use std::fs::DirEntry;
use std::path::{Path, PathBuf};

use crate::fajltipusok::{media_fajta, media_fajta_engedelyezessel, Csoport};
use crate::{Foto, Mappa};

const GYARI_KONYVTAR_SZUROK: [&str; 8] = [
    "windows",
    "winnt",
    "temp",
    "Program Files",
    "Originals",
    ".picasaoriginals",
    "thumbs",
    "RECYCLER",
];
const INI_NEVEK: [&str; 2] = [".picasa.ini", "Picasa.ini"];

/// A PicasaPy kis- és nagybetűtől független névösszevetése (`str.casefold`).
///
/// A gyári nevekre számító alakokat fedi (`ß`, `ſ`, `ς`, az `ff`, `fi`, `fl`, `st` ligatúrák),
/// a többi jelet kisbetűsíti. A teljes Unicode-tábla ritka, nem ASCII-ra képződő esetei
/// (például `ŉ`) csak két nem ASCII név egyezésére hatnának.
fn casefold(szoveg: &str) -> String {
    let mut ki = String::with_capacity(szoveg.len());
    for jel in szoveg.chars() {
        match jel {
            '\u{df}' | '\u{1e9e}' => ki.push_str("ss"),
            '\u{17f}' => ki.push('s'),
            '\u{3c2}' => ki.push('\u{3c3}'),
            '\u{fb00}' => ki.push_str("ff"),
            '\u{fb01}' => ki.push_str("fi"),
            '\u{fb02}' => ki.push_str("fl"),
            '\u{fb03}' => ki.push_str("ffi"),
            '\u{fb04}' => ki.push_str("ffl"),
            '\u{fb05}' | '\u{fb06}' => ki.push_str("st"),
            _ => ki.extend(jel.to_lowercase()),
        }
    }
    ki
}

/// Az útvonal feloldva, mint a Python `Path.resolve()`: a nem létező végű útvonalnál a
/// legmélyebb létező előtagot oldja fel, a maradékot változatlanul hagyja.
fn feloldott_utvonal(ut: &Path) -> PathBuf {
    if let Ok(feloldott) = std::fs::canonicalize(ut) {
        return feloldott;
    }
    match (ut.parent(), ut.file_name()) {
        (Some(szulo), Some(nev)) => feloldott_utvonal(szulo).join(nev),
        _ => ut.to_path_buf(),
    }
}

fn kisbetu_egyezes(a: &std::ffi::OsStr, b: &std::ffi::OsStr) -> bool {
    let a = a.to_string_lossy();
    let b = b.to_string_lossy();
    if a.is_ascii() && b.is_ascii() {
        a.eq_ignore_ascii_case(&b)
    } else {
        casefold(&a) == casefold(&b)
    }
}

fn utvonal_elotagja(ut: &Path, elotag: &Path) -> bool {
    let mut reszek = ut.components();
    elotag.components().all(|elotag_resz| {
        reszek
            .next()
            .is_some_and(|resz| kisbetu_egyezes(resz.as_os_str(), elotag_resz.as_os_str()))
    })
}

fn egyezik_a_nevekkel(nev: &str, nevek: &[String]) -> bool {
    if nev.is_ascii() {
        nevek.iter().any(|szuro| szuro.eq_ignore_ascii_case(nev))
    } else {
        let nev = casefold(nev);
        nevek.contains(&nev)
    }
}

/// A PicasaPy `NameFilters` bejárást érintő része: mappanév-szűrők, kivételek, útvonal-előtagok.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NevSzuro {
    konyvtar_szurok: Vec<String>,
    konyvtar_hosszak: u32,
    konyvtar_kivetelek: Vec<String>,
    utvonal_elotagok: Vec<PathBuf>,
}

impl NevSzuro {
    fn uj(konyvtar_szurok: &[&str], elotagok: &[PathBuf]) -> Self {
        let konyvtar_szurok = konyvtar_szurok
            .iter()
            .map(|nev| casefold(nev))
            .collect::<Vec<_>>();
        let konyvtar_hosszak = konyvtar_szurok
            .iter()
            .filter(|nev| nev.len() < u32::BITS as usize)
            .fold(0, |hosszak, nev| hosszak | (1 << nev.len()));
        Self {
            konyvtar_szurok,
            konyvtar_hosszak,
            konyvtar_kivetelek: Vec::new(),
            utvonal_elotagok: elotagok
                .iter()
                .map(|elotag| feloldott_utvonal(elotag))
                .collect(),
        }
    }

    /// Nem szűr semmit: a PicasaPy `NameFilters()` értéke.
    pub fn ures() -> Self {
        Self::uj(&[], &[])
    }

    /// A gyári szűrő a futó felhasználó otthonával (`HOME`, Windowson `USERPROFILE`).
    pub fn alapertelmezett() -> Self {
        let otthon = std::env::var_os("HOME")
            .or_else(|| std::env::var_os("USERPROFILE"))
            .filter(|ertek| !ertek.is_empty())
            .map(PathBuf::from);
        Self::alapertelmezett_otthonnal(otthon.as_deref())
    }

    /// A PicasaPy gyári `default_name_filters()` értéke, a `~` feloldott helyével.
    ///
    /// Gyári mappanevek: `windows`, `winnt`, `temp`, `Program Files`, `Originals`,
    /// `.picasaoriginals`, `thumbs`, `RECYCLER`. Gyári útvonal-előtagok: `~/.cache`,
    /// `~/.local/share/Trash`, `/proc`, `/sys`, `/usr`. Otthon nélkül a két `~` előtag nincs.
    pub fn alapertelmezett_otthonnal(otthon: Option<&Path>) -> Self {
        let mut elotagok: Vec<PathBuf> = ["/proc", "/sys", "/usr"].map(PathBuf::from).into();
        if let Some(otthon) = otthon {
            elotagok.push(otthon.join(".cache"));
            elotagok.push(otthon.join(".local/share/Trash"));
        }
        Self::uj(&GYARI_KONYVTAR_SZUROK, &elotagok)
    }

    /// A megadott mappanevek a szűrő ellenére bejárhatók (a PicasaPy `directory_includes`).
    #[must_use]
    pub fn kivetellel(mut self, nevek: &[&str]) -> Self {
        self.konyvtar_kivetelek
            .extend(nevek.iter().map(|nev| casefold(nev)));
        self
    }

    /// Igaz, ha a mappa saját neve (nem útvonal) teljesen egyezik egy szűrővel, kis- és
    /// nagybetűtől függetlenül, és egy kivétel sem írja felül.
    pub fn konyvtar_kizart(&self, nev: &str) -> bool {
        if nev.is_ascii()
            && (nev.len() >= u32::BITS as usize || self.konyvtar_hosszak & (1 << nev.len()) == 0)
        {
            return false;
        }
        egyezik_a_nevekkel(nev, &self.konyvtar_szurok)
            && !egyezik_a_nevekkel(nev, &self.konyvtar_kivetelek)
    }

    /// Igaz, ha a feloldott útvonal valamelyik előtag alatt van (komponenshatáron, kis- és
    /// nagybetűtől függetlenül, a PicasaPy-hoz hasonlóan Linuxon is).
    pub fn utvonal_kizart(&self, ut: &Path) -> bool {
        self.feloldott_kizart(&feloldott_utvonal(ut))
    }

    pub(crate) fn feloldott_kizart(&self, feloldott: &Path) -> bool {
        self.utvonal_elotagok
            .iter()
            .any(|elotag| utvonal_elotagja(feloldott, elotag))
    }

    pub(crate) fn van_kizaro_elotag_alatta(&self, ut: &Path) -> bool {
        self.utvonal_elotagok
            .iter()
            .any(|elotag| utvonal_elotagja(elotag, ut))
    }
}

/// A bejárás kapcsolói; az alapérték a PicasaPy `scan_tree` alapértelmezése.
#[derive(Debug, Clone)]
pub struct BejarasBeallitas {
    /// A kikapcsolt fájltípus-csoportok.
    pub kikapcsolt: Vec<Csoport>,
    /// Igaz esetén a csak `.picasa.ini`-t tartalmazó mappa is bekerül (`include_ini_only`).
    pub ini_mappak: bool,
    pub szuro: NevSzuro,
}

impl BejarasBeallitas {
    pub fn alap() -> Self {
        Self {
            kikapcsolt: Vec::new(),
            ini_mappak: false,
            szuro: NevSzuro::alapertelmezett(),
        }
    }

    #[must_use]
    pub fn ini_mappakkal(self, ini_mappak: bool) -> Self {
        Self { ini_mappak, ..self }
    }

    #[must_use]
    pub fn szurovel(self, szuro: NevSzuro) -> Self {
        Self { szuro, ..self }
    }
}

#[cfg(unix)]
type Azonosito = (u64, u64);

#[cfg(unix)]
fn azonosito(adat: &std::fs::Metadata, _ut: &Path) -> Azonosito {
    use std::os::unix::fs::MetadataExt;
    (adat.dev(), adat.ino())
}

#[cfg(not(unix))]
type Azonosito = PathBuf;

#[cfg(not(unix))]
fn azonosito(_adat: &std::fs::Metadata, ut: &Path) -> Azonosito {
    feloldott_utvonal(ut)
}

struct Almappa {
    nev: OsString,
    szimlink: bool,
}

fn foto(ut: &Path) -> Option<Foto> {
    // A metadata követi a linket: a törött link itt esik ki.
    let adat = std::fs::metadata(ut).ok()?;
    Some(Foto {
        ut: ut.to_path_buf(),
        meret: adat.len(),
        mtime_ns: crate::modositasi_ido_ns(&adat),
    })
}

/// Mappa-e a bejegyzés, a linket követve; a hibát a PicasaPy-hoz hasonlóan "nem mappa"-nak veszi.
fn mappa_e(bejegyzes: &DirEntry) -> (bool, bool) {
    match bejegyzes.file_type() {
        Ok(fajta) if fajta.is_dir() => (true, false),
        Ok(fajta) if fajta.is_symlink() => (
            std::fs::metadata(bejegyzes.path()).is_ok_and(|adat| adat.is_dir()),
            true,
        ),
        Ok(_) => (false, false),
        Err(_) => (false, true),
    }
}

struct Bejaras<'a> {
    beallitas: &'a BejarasBeallitas,
    latott: HashSet<Azonosito>,
    ki: Vec<Mappa>,
}

impl Bejaras<'_> {
    /// Egy mappa és a fája. A `feloldott` az útvonal ismert, feloldott alakja; linken át
    /// elért mappánál és alatta `None`, ott minden szűrés előtt fel kell oldani.
    fn mappa(&mut self, ut: &Path, feloldott: Option<&Path>, kikapcsolt: &[Csoport]) {
        let kizart = match feloldott {
            Some(feloldott) => self.beallitas.szuro.feloldott_kizart(feloldott),
            None => self.beallitas.szuro.utvonal_kizart(ut),
        };
        if kizart {
            return;
        }
        let Ok(adat) = std::fs::metadata(ut) else {
            return;
        };
        if !self.latott.insert(azonosito(&adat, ut)) {
            return;
        }
        let Ok(bejegyzesek) = std::fs::read_dir(ut) else {
            return;
        };
        let mut fajlok = Vec::new();
        let mut almappak = Vec::new();
        for bejegyzes in bejegyzesek.flatten() {
            let (mappa, szimlink) = mappa_e(&bejegyzes);
            if mappa {
                almappak.push(Almappa {
                    nev: bejegyzes.file_name(),
                    szimlink,
                });
            } else {
                fajlok.push(bejegyzes.file_name());
            }
        }
        if let Some(mappa) = self.mappa_tartalma(ut, &fajlok, kikapcsolt) {
            self.ki.push(mappa);
        }
        almappak.sort_by(|a, b| a.nev.cmp(&b.nev));
        for almappa in almappak {
            let nev = almappa.nev.to_string_lossy();
            if nev.starts_with('.') || self.beallitas.szuro.konyvtar_kizart(&nev) {
                continue;
            }
            // A feloldottság csak nem-link bejegyzésen öröklődik.
            let gyerek_feloldott = feloldott
                .filter(|_| !almappa.szimlink)
                .map(|feloldott| feloldott.join(&almappa.nev));
            self.mappa(
                &ut.join(&almappa.nev),
                gyerek_feloldott.as_deref(),
                kikapcsolt,
            );
        }
    }

    /// A mappa találata, ha a PicasaPy `_scan_folder` szerint bekerül.
    fn mappa_tartalma(
        &self,
        ut: &Path,
        fajlok: &[OsString],
        kikapcsolt: &[Csoport],
    ) -> Option<Mappa> {
        let (mut van_media, mut van_kikapcsolt_media, mut van_ini) = (false, false, false);
        let mut fotok = Vec::new();
        for nev in fajlok {
            van_ini |= INI_NEVEK.iter().any(|ini| nev == ini);
            let nev_ut = Path::new(nev);
            if media_fajta_engedelyezessel(nev_ut, kikapcsolt).is_some() {
                van_media = true;
                fotok.extend(foto(&ut.join(nev)));
            } else if media_fajta(nev_ut).is_some() {
                van_kikapcsolt_media = true;
            }
        }
        let bekerul = if van_media {
            !fotok.is_empty()
        } else {
            (self.beallitas.ini_mappak && van_ini) || van_kikapcsolt_media
        };
        fotok.sort_by(|a, b| a.ut.cmp(&b.ut));
        bekerul.then(|| Mappa {
            ut: ut.to_path_buf(),
            nev: ut.file_name().map_or_else(
                || ut.display().to_string(),
                |nev| nev.to_string_lossy().into_owned(),
            ),
            fotok,
        })
    }
}

/// A mappa és alfái bejárása a megadott szabályokkal; a találatok útvonal szerint rendezettek.
/// A nem létező vagy olvashatatlan gyökérre üres listát ad.
pub fn fa_beolvas_beallitasokkal(ut: &Path, beallitas: &BejarasBeallitas) -> Vec<Mappa> {
    let mut bejaras = Bejaras {
        beallitas,
        latott: HashSet::new(),
        ki: Vec::new(),
    };
    bejaras.mappa(ut, Some(&feloldott_utvonal(ut)), &beallitas.kikapcsolt);
    bejaras.ki
}

/// Igaz, ha a gyári bejárási szabályok szerint a fában van olyan mappa, amelyben kép nincs,
/// csak `.picasa.ini`. Kikapcsolt fájltípus nélkül kép nélküli találat csak ini miatt keletkezik.
pub(crate) fn van_csak_inis_mappa(ut: &Path) -> bool {
    fa_beolvas_beallitasokkal(ut, &BejarasBeallitas::alap().ini_mappakkal(true))
        .iter()
        .any(|mappa| mappa.fotok.is_empty())
}

#[cfg(all(test, unix))]
#[path = "almappak_tesztek.rs"]
mod almappak_tesztek;
