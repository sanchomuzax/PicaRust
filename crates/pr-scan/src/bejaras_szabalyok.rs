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
//! 5. **Olvasási hibák (#306, #316).** A [`crate::fa_beolvas_hibaval`] ugyanezekkel a
//!    szabályokkal jár, de jelzi a nem olvasható mappát és a ki nem deríthető linkcélt
//!    (jogosultság, linkhurok); a megszűnt útvonal, így a törött mappalink, nem az. Jelzi azt is,
//!    ha a névszűrő kihagyott egy almappát: a PicasaPy ebből tudja, hogy a gyökér elérhető.
//!    A kép, amelynek az adata nem olvasható (törött vagy elérhetetlen fájllink, I/O-hiba),
//!    mindkét bejárásban kimarad a találatok közül, a mappa többi képe és az almappái nem. Ha
//!    egy mappának egy képe sem olvasható, mint a listázható, de be nem járható (`r--`) mappának,
//!    a mappa maga is kimarad. A szigorú bejárás a megtalált mappa hibás képeit külön jelzi,
//!    hogy a hívó a korábbi rekordjukat tartsa meg, ahogy a PicasaPy meglévő indexe a hibás kép
//!    sorát (mérve); az induló beolvasásnak nincs korábbi állapota. A két bejárás találata csak
//!    akkor térhet el, ha egy bejegyzés fajtája nem deríthető ki: ezt a szigorú bejárás
//!    ismeretlen mappaként jelzi.
//!
//! 6. **Scanlist-kizárás (#360).** A [`BejarasBeallitas::kizart_mappak`] a scanlist `-` soraiban
//!    kizárt mappák: a mappa és a fája kimarad, mint a PicasaPy `_walk` `_is_under_any` ágánál.
//!    A PicasaPy csak a bejárt gyökérrel azonos vagy alatta lévő kizárást adja át
//!    (`_folder_manager_excludes_for_root`), a gyökér feletti kizárás nem hat. Az összevetés a
//!    feloldott útvonalon megy (a kizárt mappára mutató link is kimarad), Linuxon betűérzékenyen,
//!    Windowson betűfüggetlenül. A scanlist `+` (mindig) és előtag nélküli (egyszer) sora a
//!    bejárást nem szűri, a PicasaPy sem használja.
//!
//! Nem része a bejárásnak, szándékosan: a kihagyás-predikátum, a hibás bejegyzések naplója, és a
//! megszakadt írások ideiglenes fájljainak törlése (a csomag csak olvas). A gyökér útvonalát a
//! hívó adja meg, a PicasaPy feloldja.

use std::collections::HashSet;
use std::ffi::OsString;
use std::fs::DirEntry;
use std::io::ErrorKind;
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
#[must_use]
pub fn feloldott_utvonal(ut: &Path) -> PathBuf {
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

/// Igaz, ha a feloldott útvonal a feloldott gyökérrel azonos vagy alatta van, komponenshatáron:
/// a PicasaPy `resolved == root or root in resolved.parents` összevetése. Windowson a kis- és
/// nagybetű nem számít, mint a `PureWindowsPath` összevetésében.
fn gyoker_alatt(feloldott: &Path, gyoker: &Path, betufuggetlen: bool) -> bool {
    if betufuggetlen {
        utvonal_elotagja(feloldott, gyoker)
    } else {
        feloldott.starts_with(gyoker)
    }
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
    /// A scanlist kizárt (`-`) mappái: ezek és a fájuk kimarad a bejárásból. A hívó adja a
    /// scanlist útvonalait; a bejáró csak a gyökérrel azonos vagy alatta lévőket veszi figyelembe.
    pub kizart_mappak: Vec<PathBuf>,
}

impl BejarasBeallitas {
    pub fn alap() -> Self {
        Self {
            kikapcsolt: Vec::new(),
            ini_mappak: false,
            szuro: NevSzuro::alapertelmezett(),
            kizart_mappak: Vec::new(),
        }
    }

    /// A bejárásból kihagyott, scanlistben kizárt mappák.
    #[must_use]
    pub fn kizartakkal(self, kizart_mappak: Vec<PathBuf>) -> Self {
        Self {
            kizart_mappak,
            ..self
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

/// Egy mappának nem számító bejegyzés.
struct Fajl {
    bejegyzes: DirEntry,
    szimlink: bool,
}

impl Fajl {
    /// A fájl képként. A linket követi, ezért a törött link hibát ad; a nem link bejegyzés
    /// adata a mappalistából jön, mint a PicasaPy `DirEntry.stat()` hívásánál.
    fn foto(&self) -> std::io::Result<Foto> {
        let ut = self.bejegyzes.path();
        let adat = if self.szimlink {
            std::fs::metadata(&ut)?
        } else {
            self.bejegyzes.metadata()?
        };
        Ok(Foto {
            ut,
            meret: adat.len(),
            mtime_ns: crate::modositasi_ido_ns(&adat),
        })
    }
}

/// A képfájl adatának olvasója: a bejárás a [`Fajl::foto`] függvényt használja, a teszt cseréli.
type FotoOlvaso = fn(&Fajl) -> std::io::Result<Foto>;

/// Igaz, ha a hiba azt jelenti, hogy az útvonal megszűnt (nincs meg, vagy nem mappán vezet át).
pub(crate) fn megszunt_ut(hiba: &std::io::Error) -> bool {
    matches!(hiba.kind(), ErrorKind::NotFound | ErrorKind::NotADirectory)
}

/// A bejárás találatai és a hibagyűjtő hívónak szóló jelzések.
#[derive(Default)]
pub(crate) struct Jarat {
    pub(crate) mappak: Vec<Mappa>,
    /// A nem olvasható mappák és a ki nem deríthető linkcélok; a megszűnt útvonal nem az.
    pub(crate) olvashatatlan: Vec<PathBuf>,
    /// A találatok mappáiban listázott képfájlok, amelyek adata nem olvasható.
    pub(crate) hibas_kepek: Vec<PathBuf>,
    /// Igaz, ha a névszűrő legalább egy almappát kihagyott.
    pub(crate) nevszurt: bool,
    /// Igaz, ha a scanlist kizárása a gyökeret vagy egy almappát kihagyta.
    pub(crate) kizarva: bool,
}

struct Bejaro<'a> {
    beallitas: &'a BejarasBeallitas,
    /// Igaz esetén egy bejegyzés fajtájának hibája az egész mappát ismeretlenné teszi; hamis
    /// esetén csak az érintett bejegyzés marad ki.
    szigoru: bool,
    foto_olvaso: FotoOlvaso,
    /// A gyökérrel azonos vagy alatta lévő, feloldott kizárások.
    kizart: Vec<PathBuf>,
    latott: HashSet<Azonosito>,
    jarat: Jarat,
}

impl Bejaro<'_> {
    /// Nyilvántartja a hibás útvonalat, ha a hiba nem azt jelenti, hogy megszűnt.
    fn hiba(&mut self, ut: &Path, hiba: &std::io::Error) {
        if !megszunt_ut(hiba) {
            self.jarat.olvashatatlan.push(ut.to_path_buf());
        }
    }

    /// Mappa-e a bejegyzés (a linket követve), és szimbolikus link-e. A hibát a PicasaPy-hoz
    /// hasonlóan "nem mappa"-nak veszi, a ki nem deríthető linkcélt viszont jelzi is: a
    /// PicasaPy az ilyen helyen megtartja a korábbi képeket. `None`, ha a szigorú bejárás a
    /// bejegyzés fajtáját sem tudja meg.
    fn mappa_e(&mut self, bejegyzes: &DirEntry) -> Option<(bool, bool)> {
        match bejegyzes.file_type() {
            Ok(fajta) if fajta.is_symlink() => {
                let ut = bejegyzes.path();
                let cel = std::fs::metadata(&ut).inspect_err(|hiba| self.hiba(&ut, hiba));
                Some((cel.is_ok_and(|adat| adat.is_dir()), true))
            }
            Ok(fajta) => Some((fajta.is_dir(), false)),
            Err(_) if self.szigoru => None,
            Err(_) => Some((false, true)),
        }
    }

    /// A mappa bejegyzései almappákra és fájlokra bontva. `None`, ha a mappa nem listázható,
    /// vagy a szigorú bejárásnak bármelyik bejegyzése bizonytalan; ilyenkor jelzi is.
    fn listaz(&mut self, ut: &Path) -> Option<(Vec<Almappa>, Vec<Fajl>)> {
        let bejegyzesek = std::fs::read_dir(ut)
            .inspect_err(|hiba| self.hiba(ut, hiba))
            .ok()?;
        let (mut almappak, mut fajlok) = (Vec::new(), Vec::new());
        for bejegyzes in bejegyzesek {
            let besorolt = bejegyzes.ok().and_then(|bejegyzes| {
                let fajta = self.mappa_e(&bejegyzes)?;
                Some((bejegyzes, fajta))
            });
            match besorolt {
                Some((bejegyzes, (true, szimlink))) => almappak.push(Almappa {
                    nev: bejegyzes.file_name(),
                    szimlink,
                }),
                Some((bejegyzes, (false, szimlink))) => fajlok.push(Fajl {
                    bejegyzes,
                    szimlink,
                }),
                None if self.szigoru => {
                    self.jarat.olvashatatlan.push(ut.to_path_buf());
                    return None;
                }
                None => {}
            }
        }
        Some((almappak, fajlok))
    }

    /// Igaz, ha a névszűrő útvonal-előtagja vagy a scanlist kizárása kihagyatja a mappát. A
    /// `feloldott` az útvonal ismert, feloldott alakja; nélküle ez oldja fel.
    fn kizart_e(&mut self, ut: &Path, feloldott: Option<&Path>) -> bool {
        let sajat;
        let feloldott = match feloldott {
            Some(feloldott) => feloldott,
            None => {
                sajat = feloldott_utvonal(ut);
                &sajat
            }
        };
        if self.beallitas.szuro.feloldott_kizart(feloldott) {
            return true;
        }
        let betufuggetlen = cfg!(windows);
        let kizart = self
            .kizart
            .iter()
            .any(|gyoker| gyoker_alatt(feloldott, gyoker, betufuggetlen));
        self.jarat.kizarva |= kizart;
        kizart
    }

    /// Egy mappa és a fája. A `feloldott` az útvonal ismert, feloldott alakja; linken át
    /// elért mappánál és alatta `None`, ott minden szűrés előtt fel kell oldani.
    fn mappa(&mut self, ut: &Path, feloldott: Option<&Path>, kikapcsolt: &[Csoport]) {
        if self.kizart_e(ut, feloldott) {
            return;
        }
        let Ok(adat) = std::fs::metadata(ut).inspect_err(|hiba| self.hiba(ut, hiba)) else {
            return;
        };
        if !self.latott.insert(azonosito(&adat, ut)) {
            return;
        }
        let Some((mut almappak, fajlok)) = self.listaz(ut) else {
            return;
        };
        let talalat = self.mappa_tartalma(ut, fajlok, kikapcsolt);
        self.jarat.mappak.extend(talalat);
        almappak.sort_by(|a, b| a.nev.cmp(&b.nev));
        for almappa in almappak {
            let nev = almappa.nev.to_string_lossy();
            if nev.starts_with('.') {
                continue;
            }
            if self.beallitas.szuro.konyvtar_kizart(&nev) {
                self.jarat.nevszurt = true;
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

    /// A mappa találata, ha a PicasaPy `_scan_folder` szerint bekerül: a képfájlt tartalmazó mappa
    /// csak akkor, ha legalább egy kép adata olvasható, ezért a listázható, de be nem járható
    /// (`r--`) mappa nem kerül be (#316). A bekerülő mappa olvashatatlan adatú képeit a járat a
    /// hibás képek közé veszi.
    fn mappa_tartalma(
        &mut self,
        ut: &Path,
        fajlok: Vec<Fajl>,
        kikapcsolt: &[Csoport],
    ) -> Option<Mappa> {
        let (mut van_media, mut van_kikapcsolt_media, mut van_ini) = (false, false, false);
        let mut fotok = Vec::new();
        let mut hibasak = Vec::new();
        for fajl in fajlok {
            let nev = fajl.bejegyzes.file_name();
            van_ini |= INI_NEVEK.iter().any(|ini| nev == *ini);
            let nev_ut = Path::new(&nev);
            if media_fajta_engedelyezessel(nev_ut, kikapcsolt).is_some() {
                van_media = true;
                match (self.foto_olvaso)(&fajl) {
                    Ok(foto) => fotok.push(foto),
                    Err(_) => hibasak.push(fajl.bejegyzes.path()),
                }
            } else if media_fajta(nev_ut).is_some() {
                van_kikapcsolt_media = true;
            }
        }
        let bekerul = if van_media {
            !fotok.is_empty()
        } else {
            (self.beallitas.ini_mappak && van_ini) || van_kikapcsolt_media
        };
        if !bekerul {
            return None;
        }
        self.jarat.hibas_kepek.append(&mut hibasak);
        fotok.sort_by(|a, b| a.ut.cmp(&b.ut));
        Some(Mappa {
            ut: ut.to_path_buf(),
            nev: ut.file_name().map_or_else(
                || ut.display().to_string(),
                |nev| nev.to_string_lossy().into_owned(),
            ),
            fotok,
        })
    }
}

/// A feloldott gyökérrel azonos vagy alatta lévő kizárások feloldva, mint a PicasaPy
/// `_folder_manager_excludes_for_root`. A gyökér feletti kizárás nem hat a gyökérre.
fn gyokeret_erinto_kizarasok(gyoker: &Path, kizart: &[PathBuf]) -> Vec<PathBuf> {
    let betufuggetlen = cfg!(windows);
    kizart
        .iter()
        .filter(|ut| !ut.as_os_str().is_empty())
        .map(|ut| feloldott_utvonal(ut))
        .filter(|ut| gyoker_alatt(ut, gyoker, betufuggetlen))
        .collect()
}

/// A mappa és alfái bejárása; a `szigoru` kapcsoló a hibagyűjtő hívóé.
pub(crate) fn bejar(ut: &Path, beallitas: &BejarasBeallitas, szigoru: bool) -> Jarat {
    bejar_olvasoval(ut, beallitas, szigoru, Fajl::foto)
}

fn bejar_olvasoval(
    ut: &Path,
    beallitas: &BejarasBeallitas,
    szigoru: bool,
    foto_olvaso: FotoOlvaso,
) -> Jarat {
    let gyoker = feloldott_utvonal(ut);
    let mut bejaro = Bejaro {
        beallitas,
        szigoru,
        foto_olvaso,
        kizart: gyokeret_erinto_kizarasok(&gyoker, &beallitas.kizart_mappak),
        latott: HashSet::new(),
        jarat: Jarat::default(),
    };
    bejaro.mappa(ut, Some(&gyoker), &beallitas.kikapcsolt);
    bejaro.jarat
}

/// A mappa és alfái bejárása a megadott szabályokkal; a találatok útvonal szerint rendezettek.
/// A nem létező vagy olvashatatlan gyökérre üres listát ad.
pub fn fa_beolvas_beallitasokkal(ut: &Path, beallitas: &BejarasBeallitas) -> Vec<Mappa> {
    bejar(ut, beallitas, false).mappak
}

#[cfg(all(test, unix))]
#[path = "almappak_tesztek.rs"]
mod almappak_tesztek;

#[cfg(test)]
#[path = "kizaras_tesztek.rs"]
mod kizaras_tesztek;

#[cfg(test)]
#[path = "stat_hiba_tesztek.rs"]
mod stat_hiba_tesztek;
