//! A régi Picasa telepítések és a `Picasa2` adatmappa keresésének modellje (#333).
//!
//! A PicasaPy `src/picasapy/scanner/discovery.py` és `DiscoveryController._felderites()`
//! sorrendjét, kis-nagybetű-független keresését és duplikátum-szűrését követi.
//! Lemezre nem ír és nem olvas közvetlenül: a könyvtárbejárást a [`KonyvtarForras`]
//! adja át a hívónak.

use std::collections::HashSet;

use pr_scan::config_files::find_config_file;

use super::{JavasoltMappa, PicasaTelepites};

const PICASA2_DIR_NAME: &str = "Picasa2";
const PICASA2ALBUMS_DIR_NAME: &str = "Picasa2Albums";
const GOOGLE_DIR_NAME: &str = "Google";
const WATCHED_FOLDERS_NAME: &str = "WatchedFolders.txt";

const WINE_APPDATA_RELATIV: [&str; 2] = ["AppData/Local", "Local Settings/Application Data"];
const WINDOWS_OLD_RELATIV: [(&str, &str); 2] = [
    ("Documents and Settings", "Local Settings/Application Data"),
    ("Users", "AppData/Local"),
];

/// Egy könyvtárbejegyzés leírása a felderítő számára.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct KonyvtarBejegyzes {
    /// A bejegyzés fájl- vagy mappaneve.
    pub nev: String,
    /// Igaz, ha a bejegyzés könyvtár (vagy könyvtárra mutató link).
    pub konyvtar_e: bool,
    /// Igaz, ha a bejegyzés közönséges fájl.
    pub fajl_e: bool,
}

/// Absztrakt, csak olvasó könyvtárforrás a felderítéshez.
pub trait KonyvtarForras {
    /// Igaz, ha a megadott útvonal létező könyvtár.
    fn konyvtar_e(&self, utvonal: &str) -> bool;

    /// A megadott könyvtár közvetlen bejegyzései (nem létező könyvtárra üres).
    fn bejegyzesek(&self, utvonal: &str) -> Vec<KonyvtarBejegyzes>;

    /// A megadott fájl tartalma, ha olvasható.
    fn fajl_tartalom(&self, _utvonal: &str) -> Option<String> {
        None
    }

    /// A megadott fájl bájtjai: `Ok(None)`, ha a fájl nem létezik, `Err`, ha létezik, de nem
    /// olvasható. A PicasaPy `read_path_list` is csak a hiányzó fájlt tekinti üres listának.
    ///
    /// # Errors
    /// Az olvasás hibaüzenetét adja vissza.
    fn fajl_bajtok(&self, utvonal: &str) -> Result<Option<Vec<u8>>, String> {
        Ok(self.fajl_tartalom(utvonal).map(String::into_bytes))
    }
}

/// A PicasaPy által használt útvonal-leképezés.
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub enum UtvonalLekepzes {
    /// A helyi útvonalakat változatlanul hagyja.
    Azonos,
    /// Linuxon a Wine `Z:\` gyökerét a helyi `/` gyökérre írja, Windowson változatlan.
    #[default]
    Alapertelmezett,
}

/// A keresési helyek környezeti paraméterei.
#[derive(Clone, Debug, Default, Eq, PartialEq)]
pub struct KeresesiKornyezet {
    /// Igaz, ha natív Windows környezetet vizsgálunk (`sys.platform == "win32"`).
    pub windows_e: bool,
    /// A natív `%LOCALAPPDATA%` értéke.
    pub localappdata: Option<String>,
    /// A felhasználói `$HOME` mappa (a `~/.wine` prefixhez).
    pub home: Option<String>,
    /// Az egyedi `WINEPREFIX` mappa, ha be van állítva.
    pub wineprefix: Option<String>,
    /// A `Windows.old` gyökere (`None` esetén `"C:/Windows.old"`).
    pub windows_old: Option<String>,
    /// Kézzel megadott kiegészítő jelöltek (`extra_candidates`).
    pub kezi_jeloltek: Vec<String>,
}

/// Meglévő Picasa-telepítések felderítése a PicasaPy sorrendje szerint.
///
/// Keresési sorrend:
/// 1. Natív Windows `%LOCALAPPDATA%` (ha `windows_e` igaz),
/// 2. Wine-prefixek (`~/.wine`, majd `WINEPREFIX`, felhasználónként `AppData/Local` és
///    `Local Settings/Application Data`),
/// 3. Korábbi Windows (`C:/Windows.old` vagy egyedi `windows_old`),
/// 4. Kézzel megadott jelöltek (`kezi_jeloltek`).
///
/// A duplikátumokat a `picasa2_albums_mappa` (vagy ennek hiányában a `picasa2_mappa`) kulcsa
/// alapján szűri ki, az első találatot megtartva.
#[must_use]
pub fn felderit_telepiteseket(
    forras: &dyn KonyvtarForras,
    kornyezet: &KeresesiKornyezet,
) -> Vec<PicasaTelepites> {
    let mut eredmenyek = Vec::new();
    let mut latott = HashSet::new();

    if kornyezet.windows_e {
        if let Some(localappdata) = kornyezet.localappdata.as_deref().filter(|s| !s.is_empty()) {
            if let Some(telepites) = telepites_appdatabol(forras, "Windows", localappdata) {
                hozzaad_egyedileg(&mut eredmenyek, &mut latott, telepites, kornyezet.windows_e);
            }
        }
    }

    for (cimke, appdata) in wine_jeloltek(
        forras,
        kornyezet.home.as_deref(),
        kornyezet.wineprefix.as_deref(),
    ) {
        if let Some(telepites) = telepites_appdatabol(forras, &cimke, &appdata) {
            hozzaad_egyedileg(&mut eredmenyek, &mut latott, telepites, kornyezet.windows_e);
        }
    }

    let windows_old_gyoker = kornyezet
        .windows_old
        .as_deref()
        .filter(|s| !s.is_empty())
        .unwrap_or("C:/Windows.old");
    for (cimke, appdata) in windows_old_jeloltek(forras, windows_old_gyoker) {
        if let Some(telepites) = telepites_appdatabol(forras, &cimke, &appdata) {
            hozzaad_egyedileg(&mut eredmenyek, &mut latott, telepites, kornyezet.windows_e);
        }
    }

    for jelolt in &kornyezet.kezi_jeloltek {
        if let Some(telepites) = telepites_kezibol(forras, jelolt) {
            hozzaad_egyedileg(&mut eredmenyek, &mut latott, telepites, kornyezet.windows_e);
        }
    }

    eredmenyek
}

/// Több telepítés javasolt mappáinak egyesítése sorrendtartó duplikátum-szűréssel.
#[must_use]
pub fn javaslatok_osszeallitasa(telepitesek_utjai: &[Vec<String>]) -> Vec<JavasoltMappa> {
    let mut javaslatok = Vec::new();
    let mut latott = HashSet::new();
    let windows_e = cfg!(windows);
    for lista in telepitesek_utjai {
        for utvonal in lista {
            if utvonal.is_empty() || !latott.insert(utvonal_kulcs(utvonal, windows_e)) {
                continue;
            }
            javaslatok.push(JavasoltMappa {
                utvonal: utvonal.clone(),
                kijelolve: true,
            });
        }
    }
    javaslatok
}

/// A talált telepítések `WatchedFolders.txt` fájljaiból állít össze ajánlatot.
///
/// A fájl olvasását a hívó által adott forrás végzi, a sorokat a `pr-scan` `read_path_list`
/// értelmezi (`utf-8-sig`, `splitlines`, `strip`), ahogy a PicasaPy. A nem leképezhető útvonal
/// kimarad, a duplikátumokat az útvonal-objektumokhoz hasonlóan normalizálja, és az eredeti
/// sorrendet megtartja. A mappa meglétét nem vizsgálja, ahogy a PicasaPy sem.
///
/// # Errors
/// A fájl olvasási vagy UTF-8 hibája: a PicasaPy `discoveryFailed("interactive", ...)` esete.
pub fn watched_folders_javaslatok(
    forras: &dyn KonyvtarForras,
    telepitesek: &[PicasaTelepites],
    lekepzes: UtvonalLekepzes,
) -> Result<Vec<JavasoltMappa>, String> {
    let windows_e = cfg!(windows);
    let mut javaslatok = Vec::new();
    let mut latott = HashSet::new();

    for telepites in telepitesek {
        let Some(fajl) = telepites.watched_folders_fajl.as_deref() else {
            continue;
        };
        let Some(bajtok) = forras
            .fajl_bajtok(fajl)
            .map_err(|hiba| format!("{fajl}: {hiba}"))?
        else {
            continue;
        };
        let sorok = pr_scan::config_files::read_path_list(&bajtok)
            .map_err(|hiba| format!("{fajl}: {hiba}"))?;
        for sor in sorok {
            let Some(utvonal) = watched_utvonal_atirasa(&sor, lekepzes, windows_e) else {
                continue;
            };
            let kulcs = utvonal_kulcs(&utvonal, windows_e);
            if latott.insert(kulcs) {
                javaslatok.push(JavasoltMappa {
                    utvonal,
                    kijelolve: true,
                });
            }
        }
    }
    Ok(javaslatok)
}

fn watched_utvonal_atirasa(
    utvonal: &str,
    lekepzes: UtvonalLekepzes,
    windows_e: bool,
) -> Option<String> {
    let windows_alak = utvonal.replace('\\', "/");
    match (lekepzes, windows_e) {
        (UtvonalLekepzes::Azonos, _) | (UtvonalLekepzes::Alapertelmezett, true) => {
            if windows_meghajto_e(&windows_alak) {
                Some(normalizal_windows_utvonal(&windows_alak))
            } else {
                Some(pure_posix_path(&windows_alak))
            }
        }
        (UtvonalLekepzes::Alapertelmezett, false) => {
            if !windows_meghajto_e(&windows_alak) {
                return None;
            }
            let (meghajto, maradek) = windows_alak.split_once(':')?;
            if !meghajto.eq_ignore_ascii_case("Z") {
                return None;
            }
            let maradek = normalizal_posix_utvonal(maradek);
            Some(format!("/{}", maradek.trim_start_matches('/')))
        }
    }
}

fn windows_meghajto_e(utvonal: &str) -> bool {
    let bajtok = utvonal.as_bytes();
    bajtok.len() >= 2
        && bajtok[0].is_ascii_alphabetic()
        && bajtok[1] == b':'
        && (bajtok.len() == 2 || matches!(bajtok[2], b'/' | b'\\'))
}

fn pure_posix_path(utvonal: &str) -> String {
    let slash_db = utvonal.bytes().take_while(|b| *b == b'/').count();
    let elotag = match slash_db {
        0 => "",
        2 => "//",
        _ => "/",
    };
    let elemek: Vec<&str> = utvonal
        .split('/')
        .filter(|elem| !elem.is_empty() && *elem != ".")
        .collect();
    if !elotag.is_empty() {
        format!("{elotag}{}", elemek.join("/"))
    } else if elemek.is_empty() {
        ".".to_string()
    } else {
        elemek.join("/")
    }
}

fn normalizal_posix_utvonal(utvonal: &str) -> String {
    let abszolut = utvonal.starts_with('/');
    let elemek: Vec<&str> = utvonal
        .split('/')
        .filter(|elem| !elem.is_empty() && *elem != ".")
        .collect();
    let osszefuzott = elemek.join("/");
    if abszolut {
        format!("/{osszefuzott}")
    } else {
        osszefuzott
    }
}

fn normalizal_windows_utvonal(utvonal: &str) -> String {
    let Some((meghajto, maradek)) = utvonal.split_once(':') else {
        return utvonal.replace('/', "\\");
    };
    let gyokeres = maradek.starts_with('/');
    let elemek: Vec<&str> = maradek
        .split('/')
        .filter(|elem| !elem.is_empty() && *elem != ".")
        .collect();
    if elemek.is_empty() {
        if gyokeres {
            format!("{meghajto}:\\")
        } else {
            format!("{meghajto}:")
        }
    } else {
        format!("{meghajto}:\\{}", elemek.join("\\"))
    }
}

pub(crate) fn utvonal_kulcs(utvonal: &str, windows_e: bool) -> String {
    if utvonal.is_empty() {
        return String::new();
    }
    if windows_e {
        let windows_alak = utvonal.replace('\\', "/");
        if windows_meghajto_e(&windows_alak) {
            normalizal_windows_utvonal(&windows_alak).to_lowercase()
        } else {
            pure_posix_path(&windows_alak)
                .replace('/', "\\")
                .to_lowercase()
        }
    } else {
        normalizal_posix_utvonal(utvonal)
    }
}

fn hozzaad_egyedileg(
    eredmenyek: &mut Vec<PicasaTelepites>,
    latott: &mut HashSet<String>,
    telepites: PicasaTelepites,
    windows_e: bool,
) {
    let kulcs = telepites
        .picasa2_albums_mappa
        .as_deref()
        .or(telepites.picasa2_mappa.as_deref());
    if let Some(k) = kulcs {
        if !latott.insert(utvonal_kulcs(k, windows_e)) {
            return;
        }
    }
    eredmenyek.push(telepites);
}

fn telepites_appdatabol(
    forras: &dyn KonyvtarForras,
    cimke: &str,
    appdata: &str,
) -> Option<PicasaTelepites> {
    let google = alkonyvtar_ci(forras, appdata, GOOGLE_DIR_NAME)?;
    telepites_googlebol(forras, cimke, &google)
}

fn telepites_googlebol(
    forras: &dyn KonyvtarForras,
    cimke: &str,
    google: &str,
) -> Option<PicasaTelepites> {
    let picasa2 = alkonyvtar_ci(forras, google, PICASA2_DIR_NAME);
    let picasa2albums = alkonyvtar_ci(forras, google, PICASA2ALBUMS_DIR_NAME);
    if picasa2.is_none() && picasa2albums.is_none() {
        return None;
    }
    let watched = picasa2albums
        .as_deref()
        .and_then(|mappa| watched_folders_keres(forras, mappa));
    Some(PicasaTelepites {
        cimke: cimke.to_string(),
        picasa2_mappa: picasa2,
        picasa2_albums_mappa: picasa2albums,
        watched_folders_fajl: watched,
    })
}

fn telepites_kezibol(forras: &dyn KonyvtarForras, mappa: &str) -> Option<PicasaTelepites> {
    if mappa.is_empty() || !forras.konyvtar_e(mappa) {
        return None;
    }
    let tiszta = utvonal_tisztit(mappa);
    let cimke = format!("Kézi mappa ({tiszta})");
    if let Some(watched) = watched_folders_keres(forras, &tiszta) {
        return Some(PicasaTelepites {
            cimke,
            picasa2_mappa: None,
            picasa2_albums_mappa: Some(tiszta),
            watched_folders_fajl: Some(watched),
        });
    }
    if let Some(telepites) = telepites_googlebol(forras, &cimke, &tiszta) {
        return Some(telepites);
    }
    telepites_appdatabol(forras, &cimke, &tiszta)
}

fn wine_jeloltek(
    forras: &dyn KonyvtarForras,
    home: Option<&str>,
    wineprefix: Option<&str>,
) -> Vec<(String, String)> {
    let mut prefixek = Vec::new();
    let mut alap_wine = None;
    if let Some(h) = home.filter(|s| !s.is_empty()) {
        let wine = csatlakozik(h, ".wine");
        if forras.konyvtar_e(&wine) {
            prefixek.push(("Wine (~/.wine)".to_string(), wine.clone()));
        }
        alap_wine = Some(wine);
    }
    if let Some(wp) = wineprefix.filter(|s| !s.is_empty()) {
        let tiszta_wp = utvonal_tisztit(wp);
        if forras.konyvtar_e(&tiszta_wp) && alap_wine.as_deref() != Some(tiszta_wp.as_str()) {
            prefixek.push((format!("Wine ({tiszta_wp})"), tiszta_wp));
        }
    }

    let mut jeloltek = Vec::new();
    for (prefix_cimke, prefix) in prefixek {
        let users_dir = csatlakozik(&csatlakozik(&prefix, "drive_c"), "users");
        if !forras.konyvtar_e(&users_dir) {
            continue;
        }
        for felhasznalo in rendezett_alkonyvtarak(forras, &users_dir) {
            let user_ut = csatlakozik(&users_dir, &felhasznalo);
            for rel in WINE_APPDATA_RELATIV {
                let appdata = csatlakozik_tobb(&user_ut, rel);
                if forras.konyvtar_e(&appdata) {
                    jeloltek.push((format!("{prefix_cimke}, {felhasznalo}"), appdata));
                }
            }
        }
    }
    jeloltek
}

fn windows_old_jeloltek(forras: &dyn KonyvtarForras, gyoker: &str) -> Vec<(String, String)> {
    if !forras.konyvtar_e(gyoker) {
        return Vec::new();
    }
    let mut jeloltek = Vec::new();
    for (elotag, maradek) in WINDOWS_OLD_RELATIV {
        let profilok_gyokere = csatlakozik(gyoker, elotag);
        if !forras.konyvtar_e(&profilok_gyokere) {
            continue;
        }
        for profil in rendezett_alkonyvtarak(forras, &profilok_gyokere) {
            let appdata = csatlakozik_tobb(&csatlakozik(&profilok_gyokere, &profil), maradek);
            if forras.konyvtar_e(&appdata) {
                jeloltek.push((format!("Korábbi Windows ({profil})"), appdata));
            }
        }
    }
    jeloltek
}

fn rendezett_alkonyvtarak(forras: &dyn KonyvtarForras, szulo: &str) -> Vec<String> {
    let mut nevek: Vec<String> = forras
        .bejegyzesek(szulo)
        .into_iter()
        .filter(|b| b.konyvtar_e)
        .map(|b| b.nev)
        .collect();
    nevek.sort();
    nevek
}

fn alkonyvtar_ci(forras: &dyn KonyvtarForras, szulo: &str, nev: &str) -> Option<String> {
    if !forras.konyvtar_e(szulo) {
        return None;
    }
    let cel = nev.to_lowercase();
    rendezett_alkonyvtarak(forras, szulo)
        .into_iter()
        .find(|n| n.to_lowercase() == cel)
        .map(|n| csatlakozik(szulo, &n))
}

fn watched_folders_keres(forras: &dyn KonyvtarForras, mappa: &str) -> Option<String> {
    if !forras.konyvtar_e(mappa) {
        return None;
    }
    let fajlnevek: Vec<String> = forras
        .bejegyzesek(mappa)
        .into_iter()
        .filter(|b| b.fajl_e)
        .map(|b| b.nev)
        .collect();
    find_config_file(&fajlnevek, WATCHED_FOLDERS_NAME).map(|nev| csatlakozik(mappa, nev))
}

fn utvonal_tisztit(ut: &str) -> String {
    if ut == "/" {
        "/".to_string()
    } else {
        ut.trim_end_matches(['/', '\\']).to_string()
    }
}

fn csatlakozik(alap: &str, resz: &str) -> String {
    let sep = if alap.contains('\\') && !alap.contains('/') {
        '\\'
    } else {
        '/'
    };
    if alap == "/" {
        format!("/{resz}")
    } else {
        let tiszta = alap.trim_end_matches(['/', '\\']);
        format!("{tiszta}{sep}{resz}")
    }
}

fn csatlakozik_tobb(alap: &str, relativ: &str) -> String {
    let mut eredmeny = alap.to_string();
    for resz in relativ.split('/') {
        eredmeny = csatlakozik(&eredmeny, resz);
    }
    eredmeny
}
