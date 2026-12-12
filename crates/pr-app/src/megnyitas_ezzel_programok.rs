//! A fájltípus felismerése és a hozzá társított programok listája (#332), a PicasaPy
//! `fileops/open_with.py` rendje szerint. A bemenet a társítási fájlok már beolvasott tartalma.

use std::collections::BTreeMap;
use std::path::Path;

/// A Python `mimetypes.suffix_map` sorai: az összevont utótag (kis- és nagybetűtől függetlenül)
/// egy tárolót és egy tömörítést jelöl, a típust a tároló kiterjesztése adja.
const OSSZEVONT_UTOTAGOK: [(&str, &str); 6] = [
    ("svgz", "svg"),
    ("tgz", "tar"),
    ("taz", "tar"),
    ("tz", "tar"),
    ("tbz2", "tar"),
    ("txz", "tar"),
];

/// A Python `mimetypes.encodings_map` utótagjai, betűre pontosan: az ilyen utótag lekerül, a
/// típust az alatta álló kiterjesztés adja.
const TOMORITO_UTOTAGOK: [&str; 5] = ["gz", "Z", "bz2", "xz", "br"];

/// A Python `mimetypes` beépített táblájának a Picasa képeire és videóira, valamint az összevont
/// utótagok célpontjaira (`svg`, `tar`) mért sorai.
const BEEPITETT: [(&str, &str); 21] = [
    ("svg", "image/svg+xml"),
    ("tar", "application/x-tar"),
    ("jpg", "image/jpeg"),
    ("jpeg", "image/jpeg"),
    ("jpe", "image/jpeg"),
    ("tif", "image/tiff"),
    ("tiff", "image/tiff"),
    ("bmp", "image/bmp"),
    ("gif", "image/gif"),
    ("png", "image/png"),
    ("heic", "image/heic"),
    ("heif", "image/heif"),
    ("avif", "image/avif"),
    ("3g2", "audio/3gpp2"),
    ("3gp", "audio/3gpp"),
    ("avi", "video/x-msvideo"),
    ("mp4", "video/mp4"),
    ("mpeg", "video/mpeg"),
    ("mpg", "video/mpeg"),
    ("mov", "video/quicktime"),
    ("webm", "video/webm"),
];

/// Kiterjesztés (pont nélkül) és MIME-típus.
#[derive(Debug, Clone)]
pub struct TipusTabla {
    tipusok: BTreeMap<String, String>,
}

impl TipusTabla {
    /// Csak a beépített sorok.
    pub fn beepitett() -> Self {
        Self {
            tipusok: BEEPITETT
                .iter()
                .map(|&(kiterjesztes, tipus)| (kiterjesztes.to_owned(), tipus.to_owned()))
                .collect(),
        }
    }

    /// A rendszer típustáblájának (`/etc/mime.types`) sorai a meglévők fölé; a későbbi sor nyer.
    pub fn with_rendszer<K, V>(self, sorok: impl IntoIterator<Item = (K, V)>) -> Self
    where
        K: Into<String>,
        V: Into<String>,
    {
        let mut tipusok = self.tipusok;
        tipusok.extend(sorok.into_iter().map(|(k, v)| (k.into(), v.into())));
        Self { tipusok }
    }

    /// A fájl MIME-típusa a Python `mimetypes.guess_type` rendje szerint: az összevont és a
    /// tömörítő utótag feloldása után a kisbetűsített kiterjesztés számít.
    pub fn tipus(&self, ut: &Path) -> Option<&str> {
        let nev = ut.file_name()?.to_string_lossy();
        self.tipusok
            .get(&tipust_ado_kiterjesztes(&nev)?.to_lowercase())
            .map(String::as_str)
    }

    /// Az ismert kiterjesztések száma.
    pub fn darab(&self) -> usize {
        self.tipusok.len()
    }
}

/// A fájlnévnek az a kiterjesztése (pont nélkül), amely a típust adja. A név eleji pontok nem
/// kezdenek kiterjesztést (`.jpg` rejtett fájl, kiterjesztés nélkül). Tömörítő utótag csak egy
/// kerül le, és az alatta álló összevont utótag már nem oldódik fel.
fn tipust_ado_kiterjesztes(nev: &str) -> Option<&str> {
    let (torzs, vege) = nev.trim_start_matches('.').rsplit_once('.')?;
    let tarolo = OSSZEVONT_UTOTAGOK
        .iter()
        .find(|(utotag, _)| utotag.eq_ignore_ascii_case(vege))
        .map(|&(_, tarolo)| tarolo);
    if tarolo.is_some() {
        tarolo
    } else if TOMORITO_UTOTAGOK.contains(&vege) {
        torzs.rsplit_once('.').map(|(_, alatta)| alatta)
    } else {
        Some(vege)
    }
}

/// Egy `mimeapps.list` két olvasott szakasza: MIME-típus és `;`-vel tagolt azonosítók.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct MimeApps {
    /// `[Default Applications]`
    pub alapertelmezett: BTreeMap<String, String>,
    /// `[Added Associations]`
    pub hozzaadott: BTreeMap<String, String>,
}

/// Egy `.desktop` fájl `[Desktop Entry]` szakasza.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct DesktopFajl {
    /// A fájl neve, például `gimp.desktop`.
    pub azonosito: String,
    pub mezok: BTreeMap<String, String>,
}

/// A rendszer társításai; minden lista elöl a magasabb prioritású forrással.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Programlista {
    pub mimeapps: Vec<MimeApps>,
    /// A `mimeinfo.cache` fájlok `[MIME Cache]` szakasza.
    pub gyorsitotarak: Vec<BTreeMap<String, String>>,
    /// Az azonos azonosítójú bejegyzések közül csak az első számít.
    pub bejegyzesek: Vec<DesktopFajl>,
    /// Windowson a képhez a regisztrációs adatbázisból feloldott programok (#395), a héj
    /// sorrendjében. Máshol üres.
    pub regisztralt: Vec<Program>,
}

/// Egy társított, megjeleníthető program.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Program {
    pub azonosito: String,
    pub nev: String,
    /// Az `Exec` sor.
    pub exec: String,
}

impl Programlista {
    /// A MIME-típus megjeleníthető programjai prioritás szerint; a nevek a `nyelv` (a `LANG`
    /// értéke) szerint.
    pub(super) fn programok(&self, tipus: &str, nyelv: &str) -> Vec<Program> {
        self.azonositok(tipus)
            .into_iter()
            .filter_map(|azonosito| self.program(azonosito, nyelv))
            .collect()
    }

    /// A típushoz rendelt azonosítók ismétlés nélkül: forrásonként az alapértelmezettek, majd
    /// a hozzáadottak, a legvégén a gyorsítótárak. A lemezolvasó csak ezek `.desktop` fájlját
    /// keresi meg.
    pub fn azonositok(&self, tipus: &str) -> Vec<&str> {
        let tarsitasok = self
            .mimeapps
            .iter()
            .flat_map(|m| [m.alapertelmezett.get(tipus), m.hozzaadott.get(tipus)]);
        let gyorsitott = self.gyorsitotarak.iter().map(|g| g.get(tipus));
        let mut ki: Vec<&str> = Vec::new();
        for azonosito in tarsitasok
            .chain(gyorsitott)
            .flatten()
            .flat_map(|lista| lista.split(';'))
            .map(levagott)
        {
            if !azonosito.is_empty() && !ki.contains(&azonosito) {
                ki.push(azonosito);
            }
        }
        ki
    }

    /// Az azonosítóhoz tartozó program, ha a bejegyzése megjeleníthető és van indító sora.
    fn program(&self, azonosito: &str, nyelv: &str) -> Option<Program> {
        let mezok = &self
            .bejegyzesek
            .iter()
            .find(|b| b.azonosito == azonosito)?
            .mezok;
        let mezo = |kulcs: &str| mezok.get(kulcs).map(String::as_str);
        let rejtett = [mezo("NoDisplay"), mezo("Hidden")].contains(&Some("true"));
        if mezo("Type") != Some("Application") || rejtett {
            return None;
        }
        let exec = mezo("Exec").filter(|exec| !exec.is_empty())?;
        Some(Program {
            azonosito: azonosito.to_owned(),
            nev: lokalizalt_nev(mezok, nyelv).unwrap_or(azonosito).to_owned(),
            exec: exec.to_owned(),
        })
    }
}

/// A `Name[nyelv_ORSZÁG]`, a `Name[nyelv]`, végül a `Name` első nem üres értéke.
fn lokalizalt_nev<'a>(mezok: &'a BTreeMap<String, String>, nyelv: &str) -> Option<&'a str> {
    let teljes = nyelv.split(['.', '@']).next().unwrap_or_default();
    let rovid = teljes.split('_').next().unwrap_or_default();
    [teljes, rovid]
        .into_iter()
        .filter(|kod| !kod.is_empty())
        .map(|kod| format!("Name[{kod}]"))
        .chain(["Name".to_owned()])
        .filter_map(|kulcs| mezok.get(&kulcs))
        .map(|ertek| levagott(ertek))
        .find(|ertek| !ertek.is_empty())
}

/// A Python térköze: az elválasztó vezérlőjelek is annak számítanak.
pub fn terkoz(jel: char) -> bool {
    jel.is_whitespace() || matches!(jel, '\u{1c}'..='\u{1f}')
}

/// A Python `str.strip` szerinti levágás.
pub fn levagott(szoveg: &str) -> &str {
    szoveg.trim_matches(terkoz)
}
