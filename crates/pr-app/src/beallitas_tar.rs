//! A nézetbeállítások, rendszermappák és figyelt gyökerek lemezkezelése (háttérszálon hívandó).

use std::cell::Cell;
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::{mpsc, mpsc::Sender, Mutex, PoisonError};
use std::time::Duration;

use pr_scan::scanlist::ScanList;

/// A nézetbeállítások mentésének maximális várakozási ideje bezáráskor.
pub(crate) const KILEPESI_MENTES_HATARIDO: Duration = Duration::from_secs(2);

/// A bezárás közös várakozási kerete: a határidőből 50 ezredmásodperc az eseménykezelő saját
/// idejére marad, így a teljes kilépés a várakozással együtt sem lépi át a határidőt.
pub(crate) const KILEPESI_VARAKOZASI_KERET: Duration =
    KILEPESI_MENTES_HATARIDO.saturating_sub(Duration::from_millis(50));

use crate::belyegfelirat::BEALLITAS_KULCS as KULCS_BELYEGFELIRAT;
use crate::mappalista_nezet::{
    RendszerMappak, TaroltBeallitas, TaroltErtek, KULCS_BELYEGKEPEK, KULCS_EGYSZERUSITETT,
    KULCS_FA_NEZET, KULCS_FORDITOTT, KULCS_GYOKER, KULCS_MAPPA_RENDEZES, KULCS_RENDEZES,
};
use crate::naplo;
use crate::rendszermappak_windows::ValodiMappak;

/// A nézetbeállításokat tároló INI-fájl neve a felhasználói adatmappában.
pub const BEALLITAS_FAJL: &str = "beallitasok.ini";
/// Több szál is ír: zár nélkül az egyik a másik közben mentett kulcsait írná vissza.
static IRASI_ZAR: Mutex<()> = Mutex::new(());
/// A mappapanel szélességének programbeállítás-kulcsa.
pub(crate) const KULCS_OLDALSAV_SZELESSEG: &str = "view/folderPaneWidth";
/// A néző Enter-gombjának egykattintásos lapozási beállítása.
pub(crate) const KULCS_EGY_KATTINTAS_KILEPES: &str = "view/singleClickExit";
/// A néző képaláírás-sávja látszik-e (#610, PicasaPy `view/captionVisible`).
pub(crate) const KULCS_KEPALAIRAS_SAV: &str = "view/captionVisible";
/// A néző bal fiókja nyitva van-e (#1001, PicasaPy `view/editorControlsVisible`).
pub(crate) const KULCS_BAL_FIOK: &str = "view/editorControlsVisible";
/// A rejtett képek és mappák láthatóságának tárolt értéke.
pub(crate) const KULCS_REJTETT_KEPEK: &str = "view/showHidden";
/// A bélyegképek mérete képpontban (PicasaPy `view/thumbScale`, alapérték 144).
pub(crate) const KULCS_CELLA_MERET: &str = "view/thumbScale";
/// A rejtett gyűjtemény tárolt jelszólenyomata.
pub(crate) const KULCS_REJTETT_JELSZO: &str = "view/hiddenPasswordHash";
pub(crate) const KULCS_UTOLSO_MAPPA: &str = "session/lastFolder";
/// A színválasztó öt legutóbbi színének QSettings-kulcsai.
pub(crate) const KULCS_SZIN_MRU: [&str; 5] = [
    "picker/mru_0",
    "picker/mru_1",
    "picker/mru_2",
    "picker/mru_3",
    "picker/mru_4",
];
#[path = "beallitas_opciok.rs"]
mod opciok;
pub(crate) use opciok::{
    gyujtemenyek, logikai_ertek, tarolt_beallitas_ful, TaroltBeallitasOpciok,
    KULCS_ALBUM_KIVETEL_KIHAGYASA, KULCS_EFFEKTEK, KULCS_FRISSITES_ELLENORZES,
    KULCS_GYORSITOTAR_TORLES, KULCS_NYELV_VARAKOZO, KULCS_SEGEDJELOLESEK, KULCS_TORLES_MEGEROSITES,
    KULCS_UTOLSO_BEALLITAS_FUL,
};

/// A felirat átvételének "Ne kérdezze meg újra" jelölője (`ConfirmDialog`).
pub(crate) const KULCS_FELIRAT_ATVETEL_KIHAGYASA: &str = "confirm/copyCaptionOverwrite/remember";

/// A tartós tárolóból beolvasott, birtokolt beállításértékek.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct TaroltMappalistaAdat {
    pub(crate) oldalsav_szelesseg: Option<String>,
    pub felirat_mod: Option<String>,
    pub(crate) single_click_exit: Option<String>,
    pub(crate) caption_visible: Option<String>,
    pub(crate) bal_fiok_nyitva: Option<String>,
    pub fa_nezet: Option<String>,
    pub egyszerusitett: Option<String>,
    pub belyegkepek: Option<String>,
    pub gyoker: Option<String>,
    pub rendezes: Option<String>,
    pub forditott: Option<String>,
    pub mappa_rendezes: Option<String>,
    pub(crate) rejtettek_latszanak: Option<String>,
    pub(crate) rejtett_jelszo_lenyomat: Option<String>,
    pub(crate) cella_meret: Option<String>,
    pub(crate) szin_mru: [Option<String>; 5],
    pub(crate) felirat_atvetel_kihagyva: Option<String>,
    pub(crate) utolso_mappa: Option<String>,
    pub(crate) opciok: Box<TaroltBeallitasOpciok>,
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
            mappa_rendezes: self.mappa_rendezes.as_deref(),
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

/// Egy kulcs tárolt értéke a beállításfájlból. Háttérszálon hívandó.
pub(crate) fn ertek(gyorstar: &Path, kulcs: &str) -> Option<String> {
    let tartalom = std::fs::read_to_string(gyorstar.join(BEALLITAS_FAJL)).ok()?;
    tartalom
        .lines()
        .map(str::trim)
        .filter(|sor| !sor.starts_with('#') && !sor.starts_with(';'))
        .filter_map(|sor| sor.split_once('='))
        .filter(|(talalt, _)| talalt.trim() == kulcs)
        .map(|(_, ertek)| ertek.trim().to_owned())
        .next_back()
}

/// A tárolt bélyegképméret: hiányzó vagy hibás értéknél 144, a csúszka
/// tartományán kívül a közelebbi határ (PicasaPy `thumbScale`).
pub(crate) fn tarolt_cella_meret(ertek: Option<&str>) -> u16 {
    ertek
        .and_then(|ertek| ertek.trim().parse::<i64>().ok())
        .map_or(144, |meret| {
            meret.clamp(
                i64::from(crate::beallitas::MIN_BELYEGMERET),
                i64::from(crate::beallitas::MAX_BELYEGMERET),
            ) as u16
        })
}

/// A csúszkáról vagy menüből érkező méret kerekítve, a tartomány határai közé vágva.
pub(crate) fn kerekitett_cella_meret(meret: f32) -> u16 {
    use crate::beallitas::{MAX_BELYEGMERET as MAX, MIN_BELYEGMERET as MIN};
    meret.round().clamp(f32::from(MIN), f32::from(MAX)) as u16
}

pub(crate) fn utvonal_dekodol(ertek: &str) -> String {
    let parok = [("%0A", "\n"), ("%0D", "\r"), ("%20", " "), ("%25", "%")];
    parok
        .iter()
        .fold(ertek.to_owned(), |s, (a, b)| s.replace(a, b))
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
        if let Some(index) = KULCS_SZIN_MRU.iter().position(|mru| *mru == kulcs) {
            adat.szin_mru[index] = Some(ertek);
            continue;
        }
        match kulcs {
            KULCS_OLDALSAV_SZELESSEG => adat.oldalsav_szelesseg = Some(ertek),
            KULCS_BELYEGFELIRAT => adat.felirat_mod = Some(ertek),
            KULCS_EGY_KATTINTAS_KILEPES => adat.single_click_exit = Some(ertek),
            KULCS_KEPALAIRAS_SAV => adat.caption_visible = Some(ertek),
            KULCS_BAL_FIOK => adat.bal_fiok_nyitva = Some(ertek),
            KULCS_FA_NEZET => adat.fa_nezet = Some(ertek),
            KULCS_EGYSZERUSITETT => adat.egyszerusitett = Some(ertek),
            KULCS_BELYEGKEPEK => adat.belyegkepek = Some(ertek),
            KULCS_GYOKER => adat.gyoker = Some(ertek),
            KULCS_RENDEZES => adat.rendezes = Some(ertek),
            KULCS_FORDITOTT => adat.forditott = Some(ertek),
            KULCS_MAPPA_RENDEZES => adat.mappa_rendezes = Some(ertek),
            KULCS_REJTETT_KEPEK => adat.rejtettek_latszanak = Some(ertek),
            KULCS_REJTETT_JELSZO => adat.rejtett_jelszo_lenyomat = Some(ertek),
            KULCS_CELLA_MERET => adat.cella_meret = Some(ertek),
            KULCS_FELIRAT_ATVETEL_KIHAGYASA => adat.felirat_atvetel_kihagyva = Some(ertek),
            KULCS_UTOLSO_MAPPA => adat.utolso_mappa = Some(utvonal_dekodol(&ertek)),
            _ => {
                let _ = opciok::ertelmez_kulcs(&mut adat.opciok, kulcs, &ertek);
            }
        }
    }
    adat
}

/// Atomikusan frissíti a megadott kulcsokat a beállításfájlban, az ismeretlen sorokat megtartva.
pub fn kiir(gyorstar: &Path, valtozasok: &[(&str, TaroltErtek)]) -> Result<(), String> {
    kiir_es_torol(gyorstar, valtozasok, &[])
}

/// Atomikusan frissíti a megadott kulcsokat és eltávolítja a törlendőket a beállításfájlból.
pub(crate) fn kiir_es_torol(
    gyorstar: &Path,
    valtozasok: &[(&str, TaroltErtek)],
    torlendo: &[&str],
) -> Result<(), String> {
    if valtozasok.is_empty() && torlendo.is_empty() {
        return Ok(());
    }
    let _zar = IRASI_ZAR.lock().unwrap_or_else(PoisonError::into_inner);
    let cel = gyorstar.join(BEALLITAS_FAJL);
    if valtozasok.is_empty() && !cel.exists() {
        return Ok(());
    }
    std::fs::create_dir_all(gyorstar).map_err(|hiba| hiba.to_string())?;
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
                if torlendo.contains(&kulcs) {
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
    std::fs::rename(&ideiglenes, &cel).map_err(|hiba| hiba.to_string())?;
    Ok(())
}

enum MentesUzenet {
    Frissit {
        valtozasok: Vec<(&'static str, TaroltErtek)>,
        torlendo: Vec<&'static str>,
    },
    Szinkron(Sender<()>),
    #[cfg(test)]
    Kesleltetes(Duration),
}

/// Sorosított háttérszálon író beállításmentő, hogy a felület szála sose végezzen lemezműveletet.
pub struct BeallitasIro {
    ki: Sender<MentesUzenet>,
    mappa: PathBuf,
    /// Igaz, amíg van olyan sorba tett mentés, amelyre kilépéskor még nem vártunk.
    varando: Cell<bool>,
}

impl BeallitasIro {
    /// Elindítja a háttér-mentő szálat a cél adatmappával.
    pub fn indit(gyorstar: PathBuf) -> Self {
        let (ki, be) = mpsc::channel::<MentesUzenet>();
        let mappa = gyorstar.clone();
        std::thread::spawn(move || {
            for uzenet in be {
                match uzenet {
                    MentesUzenet::Frissit {
                        valtozasok,
                        torlendo,
                    } => {
                        let eredmeny = if torlendo.is_empty() {
                            kiir(&gyorstar, &valtozasok)
                        } else {
                            kiir_es_torol(&gyorstar, &valtozasok, &torlendo)
                        };
                        if let Err(hiba) = eredmeny {
                            naplo(&format!("beallitas-mentesi hiba: {hiba}"));
                        }
                    }
                    MentesUzenet::Szinkron(ack) => {
                        let _ = ack.send(());
                    }
                    #[cfg(test)]
                    MentesUzenet::Kesleltetes(ido) => {
                        std::thread::sleep(ido);
                    }
                }
            }
        });
        Self {
            ki,
            mappa,
            varando: Cell::new(false),
        }
    }

    /// A háttérfeladat számára külön várakozójelzővel másolja az író csatornáját.
    pub(crate) fn masolat(&self) -> Self {
        Self {
            ki: self.ki.clone(),
            mappa: self.mappa.clone(),
            varando: Cell::new(false),
        }
    }

    /// Az adatmappa, amelybe ír (a háttérszálak innen olvassák a beállítást).
    pub(crate) fn mappa(&self) -> &Path {
        &self.mappa
    }

    /// Sorba teszi a beállításváltozások háttérbeli mentését.
    pub fn ment(&self, valtozasok: Vec<(&'static str, TaroltErtek)>) {
        self.ment_es_torol(valtozasok, Vec::new());
    }

    /// A bélyegméret mentését teszi sorba a háttéríróhoz (#542).
    pub(crate) fn cella_meretet_ment(&self, meret: u16) {
        self.ment(vec![(
            KULCS_CELLA_MERET,
            TaroltErtek::Szoveg(meret.to_string()),
        )]);
    }

    /// Sorba teszi a kulcsok együttes frissítését és törlését a háttérben.
    pub(crate) fn ment_es_torol(
        &self,
        valtozasok: Vec<(&'static str, TaroltErtek)>,
        torlendo: Vec<&'static str>,
    ) {
        if valtozasok.is_empty() && torlendo.is_empty() {
            return;
        }
        if self
            .ki
            .send(MentesUzenet::Frissit {
                valtozasok,
                torlendo,
            })
            .is_err()
        {
            naplo("a beallitasmento szal leallt");
            return;
        }
        self.varando.set(true);
    }

    /// Kilépéskor megvárja a sorban álló mentéseket, legfeljebb a megadott ideig.
    ///
    /// Több kilépési út is hívja (bezárási esemény, az eseményhurok vége, eldobás), de egy
    /// mentésre csak az első vár, így a kilépés együtt sem tart tovább a határidőnél.
    /// `None`: nem volt mire várni; `Some(false)`: a határidő lejárt.
    pub fn varj_kilepeskor(&self, hatarido: Duration) -> Option<bool> {
        if !self.varando.replace(false) {
            return None;
        }
        let kesz = self.varj_hataridovel(hatarido);
        if !kesz {
            naplo("a beallitasok mentese bezaraskor tullepte a hataridot");
        }
        Some(kesz)
    }

    /// Megvárja a sorba tett mentések lefutását a megadott határidőn belül.
    pub fn varj_hataridovel(&self, hatarido: Duration) -> bool {
        let (ack_ki, ack_be) = mpsc::channel();
        if self.ki.send(MentesUzenet::Szinkron(ack_ki)).is_err() {
            return false;
        }
        ack_be.recv_timeout(hatarido).is_ok()
    }

    #[cfg(test)]
    pub fn kivar(&self) {
        let _ = self.varj_hataridovel(Duration::from_secs(5));
    }

    #[cfg(test)]
    pub fn kesleltet(&self, ido: Duration) {
        let _ = self.ki.send(MentesUzenet::Kesleltetes(ido));
    }
}

impl Drop for BeallitasIro {
    fn drop(&mut self) {
        let _ = self.varj_kilepeskor(KILEPESI_MENTES_HATARIDO);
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

pub(crate) fn sajat_mappa() -> Option<PathBuf> {
    std::env::var_os("HOME")
        .or_else(|| std::env::var_os("USERPROFILE"))
        .map(PathBuf::from)
}

/// Egy XDG-kulcs beállított értéke: környezeti változó, ennek híján Windowson a rendszer valódi
/// (például a OneDrive-ra átirányított) mappája, máshol a `user-dirs.dirs` (#662).
fn xdg_beallitasok(home: Option<&Path>) -> impl Fn(&str) -> Option<PathBuf> {
    forrasok_sorrendben(
        |kulcs| std::env::var_os(kulcs).map(PathBuf::from),
        crate::rendszermappak_windows::rendszer().clone(),
        xdg_felhasznaloi_mappak(home),
    )
}

/// A rendszermappa forrásai sorrendben: környezeti változó, a rendszer valódi mappája, végül a
/// `user-dirs.dirs` bejegyzése.
fn forrasok_sorrendben(
    kornyezet: impl Fn(&str) -> Option<PathBuf>,
    valodi: ValodiMappak,
    fajlbol: HashMap<String, PathBuf>,
) -> impl Fn(&str) -> Option<PathBuf> {
    move |kulcs| {
        kornyezet(kulcs)
            .or_else(|| valodi.xdg_kulcsra(kulcs))
            .or_else(|| fajlbol.get(kulcs).cloned())
    }
}

fn rendszermappa(
    home: Option<&Path>,
    beallitott: &impl Fn(&str) -> Option<PathBuf>,
    (kulcs, alapnev): (&str, &str),
) -> Option<PathBuf> {
    beallitott(kulcs).filter(|ut| ut.is_dir()).or_else(|| {
        home.map(|sajat| sajat.join(alapnev))
            .filter(|ut| ut.is_dir())
    })
}

/// Feloldja a létező rendszermappákat (`Desktop`, `Documents`, `Pictures`). Háttérszálon hívandó.
pub fn rendszermappak_feloldasa() -> RendszerMappak {
    let home = sajat_mappa();
    rendszermappak_ebbol(home.as_deref(), xdg_beallitasok(home.as_deref()))
}

fn rendszermappak_ebbol(
    home: Option<&Path>,
    beallitott: impl Fn(&str) -> Option<PathBuf>,
) -> RendszerMappak {
    let feloldott =
        |mappa| rendszermappa(home, &beallitott, mappa).map(|ut| ut.to_string_lossy().into_owned());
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

/// A Mappakezelő bejárási listájának fájlneve az adatmappában.
pub const SCANLIST_FAJL: &str = "scanlist.txt";

/// A scanlist olvasásától az új tartalom cseréjéig közös zár a mappaműveletek íróinak.
static SCANLIST_IRASI_ZAR: Mutex<()> = Mutex::new(());

pub(crate) fn scanlista_iras_zar() -> std::sync::MutexGuard<'static, ()> {
    SCANLIST_IRASI_ZAR
        .lock()
        .unwrap_or_else(PoisonError::into_inner)
}

/// A mentett bejárási lista; hiányzó vagy olvashatatlan fájlnál üres. Háttérszálon hívandó.
pub fn scanlista_beolvas(gyorstar: &Path) -> ScanList {
    std::fs::read(gyorstar.join(SCANLIST_FAJL))
        .ok()
        .and_then(|bajtok| pr_scan::scanlist::read_scan_list(&bajtok).ok())
        .unwrap_or_default()
}

/// Beolvassa a figyelt gyökereket a `watchedfolders.txt`-ből, vagy visszaesik a fő gyökérre.
pub fn figyelt_gyokerek_beolvas(gyorstar: &Path, gyoker: &Path) -> Vec<String> {
    let watched_fajl = gyorstar.join("watchedfolders.txt");
    if let Ok(bajtok) = std::fs::read(watched_fajl) {
        if let Ok(lista) = pr_scan::watched::read_watched_folders(&bajtok) {
            return lista;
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
#[path = "beallitas_tar_tesztek.rs"]
mod tesztek;
