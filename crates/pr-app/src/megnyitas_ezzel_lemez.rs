//! A társítások beolvasása a lemezről (#332), a PicasaPy `fileops/open_with.py` rendje szerint:
//! a `mimeapps.list` előbb a beállítási könyvtárakból, utána az adatkönyvtárak `applications`
//! mappáiból, a `mimeinfo.cache` és a `.desktop` fájlok az utóbbiakból, mindenütt a
//! felhasználóé elöl. A MIME-típusokat a rendszer `mime.types` fájljai egészítik ki (a Python
//! `mimetypes.knownfiles` listája). Csak a háttérszálon hívható.
//!
//! Az ini-olvasó a PicasaPy `RawConfigParser(strict=False)` olvasatát adja; amit az elvet, az
//! itt is `None`.

use std::collections::BTreeMap;
use std::ffi::OsString;
use std::path::{Path, PathBuf};

use super::{lekerdezes, Forras, Tarsitasok};
use crate::megnyitas_ezzel::{
    levagott, terkoz, DesktopFajl, MimeApps, Program, Programlista, Regisztracio, TipusTabla,
};

/// Szakasznév, azon belül kulcs és érték.
pub type Ini = BTreeMap<String, BTreeMap<String, String>>;

/// A Python `mimetypes.knownfiles` listája, ugyanebben a sorrendben (a későbbi sor nyer).
const TIPUSTABLAK: [&str; 9] = [
    "/etc/mime.types",
    "/etc/httpd/mime.types",
    "/etc/httpd/conf/mime.types",
    "/etc/apache/mime.types",
    "/etc/apache2/mime.types",
    "/usr/local/etc/httpd/conf/mime.types",
    "/usr/local/lib/netscape/mime.types",
    "/usr/local/etc/httpd/conf/mime.types",
    "/usr/local/etc/mime.types",
];

/// A beolvasandó helyek.
#[derive(Default)]
pub struct Helyek {
    /// Beállítási könyvtárak, a felhasználóé elöl.
    pub konfig: Vec<PathBuf>,
    /// Adatkönyvtárak, a felhasználóé elöl.
    pub adat: Vec<PathBuf>,
    pub tipustablak: Vec<PathBuf>,
}

impl Helyek {
    /// Az XDG környezeti változók a PicasaPy alapértékeivel; az üres változó nincs megadva.
    pub fn kornyezetbol(valtozo: impl Fn(&str) -> Option<OsString>) -> Self {
        let megadott = |nev: &str| valtozo(nev).filter(|ertek| !ertek.is_empty());
        let otthon = megadott("HOME").map(PathBuf::from).unwrap_or_default();
        Self {
            konfig: konyvtarak(
                megadott("XDG_CONFIG_HOME"),
                otthon.join(".config"),
                megadott("XDG_CONFIG_DIRS"),
                "/etc/xdg",
            ),
            adat: konyvtarak(
                megadott("XDG_DATA_HOME"),
                otthon.join(".local").join("share"),
                megadott("XDG_DATA_DIRS"),
                "/usr/local/share:/usr/share",
            ),
            tipustablak: TIPUSTABLAK.iter().map(PathBuf::from).collect(),
        }
    }
}

fn konyvtarak(
    sajat: Option<OsString>,
    sajat_alap: PathBuf,
    rendszer: Option<OsString>,
    rendszer_alap: &str,
) -> Vec<PathBuf> {
    let rendszer = rendszer.map_or_else(
        || rendszer_alap.to_owned(),
        |lista| lista.to_string_lossy().into_owned(),
    );
    std::iter::once(sajat.map_or(sajat_alap, PathBuf::from))
        .chain(
            rendszer
                .split(':')
                .filter(|ut| !ut.is_empty())
                .map(PathBuf::from),
        )
        .collect()
}

/// A valódi olvasó.
pub struct LemezForras {
    pub helyek: Helyek,
    /// A `LANG` értéke: a programnevek nyelve.
    pub nyelv: String,
    /// A regisztrációs adatbázis kivonata a kiterjesztésre (ponttal); Windowson a héj
    /// társításai innen jönnek, máshol nincs.
    pub regiszter: fn(&str) -> Option<String>,
}

impl LemezForras {
    /// A futó program környezetéből.
    pub fn valodi() -> Self {
        Self {
            helyek: Helyek::kornyezetbol(|nev| std::env::var_os(nev)),
            nyelv: std::env::var("LANG").unwrap_or_default(),
            regiszter: if cfg!(windows) {
                lekerdezes::kivonat
            } else {
                |_| None
            },
        }
    }

    /// A típushoz tartozó társítások; a `.desktop` fájlok közül csak a hivatkozottak.
    fn programlista(&self, tipus: &str) -> Programlista {
        let alkalmazasok = |konyvtar: &PathBuf| konyvtar.join("applications");
        let adat = || self.helyek.adat.iter().map(alkalmazasok);
        let mimeapps = self
            .helyek
            .konfig
            .iter()
            .cloned()
            .chain(adat())
            .filter_map(|konyvtar| ini_fajl(&konyvtar.join("mimeapps.list")))
            .map(|mut ini| MimeApps {
                alapertelmezett: ini.remove("Default Applications").unwrap_or_default(),
                hozzaadott: ini.remove("Added Associations").unwrap_or_default(),
            })
            .collect();
        let gyorsitotarak = adat()
            .filter_map(|konyvtar| ini_fajl(&konyvtar.join("mimeinfo.cache")))
            .filter_map(|mut ini| ini.remove("MIME Cache"))
            .collect();
        let tarsitasok = Programlista {
            mimeapps,
            gyorsitotarak,
            bejegyzesek: Vec::new(),
            regisztralt: Vec::new(),
        };
        let bejegyzesek = tarsitasok
            .azonositok(tipus)
            .into_iter()
            .filter_map(|azonosito| self.bejegyzes(azonosito))
            .collect();
        Programlista {
            bejegyzesek,
            ..tarsitasok
        }
    }

    /// A kép kiterjesztéséhez a regisztrációs adatbázisban társított programok; üres, ha a kép
    /// nevének nincs kiterjesztése, vagy a lekérdezés nem sikerült.
    fn regisztralt(&self, kep: &Path) -> Vec<Program> {
        let Some(kiterjesztes) = kep
            .extension()
            .map(|kiterjesztes| format!(".{}", kiterjesztes.to_string_lossy()))
        else {
            return Vec::new();
        };
        (self.regiszter)(&kiterjesztes)
            .map(|kivonat| Regisztracio::kivonatbol(&kivonat).programok(&kiterjesztes))
            .unwrap_or_default()
    }

    /// Az első adatkönyvtár ilyen nevű fájlja; ha nem olvasható, mezők nélkül (a későbbi,
    /// azonos nevűt így is elfedi).
    fn bejegyzes(&self, azonosito: &str) -> Option<DesktopFajl> {
        let fajl = self
            .helyek
            .adat
            .iter()
            .map(|konyvtar| konyvtar.join("applications").join(azonosito))
            .find(|fajl| fajl.is_file())?;
        let mezok = ini_fajl(&fajl)
            .and_then(|mut ini| ini.remove("Desktop Entry"))
            .unwrap_or_default();
        Some(DesktopFajl {
            azonosito: azonosito.to_owned(),
            mezok,
        })
    }
}

impl Forras for LemezForras {
    fn olvas(&self, kep: &Path) -> Tarsitasok {
        let tipusok = TipusTabla::beepitett().with_rendszer(
            self.helyek
                .tipustablak
                .iter()
                .filter_map(|fajl| std::fs::read_to_string(fajl).ok())
                .flat_map(|tartalom| tipussorok(&tartalom)),
        );
        let programok = Programlista {
            regisztralt: self.regisztralt(kep),
            ..tipusok
                .tipus(kep)
                .map(|tipus| self.programlista(tipus))
                .unwrap_or_default()
        };
        Tarsitasok {
            elerheto: elerheto(kep),
            tipusok,
            programok,
            nyelv: self.nyelv.clone(),
        }
    }
}

/// Meglévő fájl, vagy hálózati útvonal: arra a PicasaPy sem vár, a megnyitó kezelje.
fn elerheto(kep: &Path) -> bool {
    let szoveg = kep.to_string_lossy();
    szoveg.starts_with(r"\\") || szoveg.starts_with("//") || kep.is_file()
}

fn ini_fajl(fajl: &Path) -> Option<Ini> {
    if !fajl.is_file() {
        return None;
    }
    ini(&std::fs::read(fajl).ok()?)
}

/// A Python szöveges olvasásának sorai: `\n`, `\r\n` és `\r` zár sort.
fn sorok(szoveg: &str) -> impl Iterator<Item = &str> {
    szoveg
        .split('\n')
        .flat_map(|sor| sor.strip_suffix('\r').unwrap_or(sor).split('\r'))
}

/// A `mime.types` (kiterjesztés, típus) párjai a Python olvasójának szabályaival: a `#`
/// kezdetű szótól a sor vége megjegyzés.
pub fn tipussorok(tartalom: &str) -> Vec<(String, String)> {
    let mut parok = Vec::new();
    for sor in sorok(tartalom) {
        let mut szavak = sor
            .split(terkoz)
            .filter(|szo| !szo.is_empty())
            .take_while(|szo| !szo.starts_with('#'));
        let Some(tipus) = szavak.next() else { continue };
        parok.extend(szavak.map(|veg| (veg.to_owned(), tipus.to_owned())));
    }
    parok
}

/// A beolvasás alatt álló fájl: a sorok a Python `RawConfigParser` szabályai szerint gyűlnek.
#[derive(Default)]
struct Olvaso {
    szakaszok: BTreeMap<String, BTreeMap<String, Vec<String>>>,
    /// A `[DEFAULT]` szakasz: minden szakaszban látszik, maga nem szakasz.
    alap: BTreeMap<String, Vec<String>>,
    szakasz: Option<String>,
    kulcs: Option<String>,
    behuzas: usize,
    hibas: bool,
}

const ALAP_SZAKASZ: &str = "DEFAULT";

impl Olvaso {
    fn ertekek(&mut self) -> Option<&mut BTreeMap<String, Vec<String>>> {
        match self.szakasz.as_deref() {
            Some(ALAP_SZAKASZ) => Some(&mut self.alap),
            Some(nev) => self.szakaszok.get_mut(nev),
            None => None,
        }
    }

    /// Az előző kulcs értékéhez fűz egy folytatósort; hamis, ha nincs ilyen kulcs.
    fn folytat(&mut self, sor: &str) -> bool {
        let Some(kulcs) = self.kulcs.clone() else {
            return false;
        };
        let Some(ertek) = self.ertekek().and_then(|ertekek| ertekek.get_mut(&kulcs)) else {
            return false;
        };
        ertek.push(sor.to_owned());
        true
    }

    /// Egy sor; `None`, ha a fájl itt elvetendő.
    fn sor(&mut self, sor: &str) -> Option<()> {
        let tartalom = levagott(sor);
        if tartalom.starts_with(['#', ';']) {
            return Some(());
        }
        if tartalom.is_empty() {
            self.folytat("");
            return Some(());
        }
        let behuzas = sor.chars().take_while(|&jel| terkoz(jel)).count();
        if behuzas > self.behuzas && self.folytat(tartalom) {
            return Some(());
        }
        self.behuzas = behuzas;
        if let Some(nev) = fejlec(tartalom) {
            if nev != ALAP_SZAKASZ {
                self.szakaszok.entry(nev.to_owned()).or_default();
            }
            self.szakasz = Some(nev.to_owned());
            self.kulcs = None;
            return Some(());
        }
        // szakasz előtti sornál az olvasás azonnal megáll
        self.szakasz.as_ref()?;
        let Some((kulcs, ertek)) = tartalom
            .split_once(['=', ':'])
            .map(|(kulcs, ertek)| (levagott(kulcs), levagott(ertek)))
            .filter(|(kulcs, _)| !kulcs.is_empty())
        else {
            self.hibas = true;
            return Some(());
        };
        self.ertekek()?
            .insert(kulcs.to_owned(), vec![ertek.to_owned()]);
        self.kulcs = Some(kulcs.to_owned());
        Some(())
    }

    fn kesz(self) -> Option<Ini> {
        if self.hibas {
            return None;
        }
        let osszefuz = |ertekek: BTreeMap<String, Vec<String>>| {
            ertekek.into_iter().map(|(kulcs, sorok)| {
                let ertek = sorok.join("\n");
                (kulcs, ertek.trim_end_matches(terkoz).to_owned())
            })
        };
        let alap: BTreeMap<String, String> = osszefuz(self.alap).collect();
        Some(
            self.szakaszok
                .into_iter()
                .map(|(nev, ertekek)| {
                    let mut egyutt = alap.clone();
                    egyutt.extend(osszefuz(ertekek));
                    (nev, egyutt)
                })
                .collect(),
        )
    }
}

/// A szakaszfejléc neve: a nyitó `[` és az utolsó `]` közti, nem üres rész.
fn fejlec(sor: &str) -> Option<&str> {
    let belso = sor.strip_prefix('[')?;
    let vege = belso.rfind(']').filter(|&vege| vege > 0)?;
    belso.get(..vege)
}

/// A PicasaPy `_ini` olvasata; `None`, ha a fájlt az elveti (nem UTF-8, BOM, szakasz előtti
/// vagy elválasztó nélküli sor, üres kulcs).
pub fn ini(tartalom: &[u8]) -> Option<Ini> {
    let szoveg = std::str::from_utf8(tartalom).ok()?;
    let mut olvaso = Olvaso::default();
    for sor in sorok(szoveg) {
        olvaso.sor(sor)?;
    }
    olvaso.kesz()
}

#[cfg(test)]
#[path = "megnyitas_ezzel_lemez_tesztek.rs"]
mod tesztek;
