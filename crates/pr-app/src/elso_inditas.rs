//! Az első indítás beolvasási kérdésének felület nélküli része (#410): mikor kell kérdezni, mit
//! kínál fel, hogyan lép tovább a „Folytatás”, és mit ír le a választás.
//!
//! A mérce a PicasaPy `app/initial_scan.py`, `InitialScanDialog.qml` és a vezérlő
//! `needsInitialScan` / `applyInitialScan` tagja; a mappák kiszámítása a
//! [`pr_scan::elso_inditas`] modellé. Ami itt a lemezhez nyúl, háttérszálon hívandó. Írni csak a
//! program saját adatmappájába ír.

use std::path::{Path, PathBuf};

use pr_scan::elso_inditas::{
    elso_inditas_allapot, kezdo_mappak, kihagyas_beallitva, Csatolas, CsatolasiGyoker,
    ElsoInditasValasztas, PlatformBemenet, XdgMappak, KIHAGYAS_BEALLITAS_KULCSA,
};
use pr_scan::watched::{read_watched_folders, write_watched_folders};

use crate::naplo;

#[path = "elso_inditas_meghajtok.rs"]
pub(crate) mod meghajtok;

use meghajtok::Meghajtolista;

/// A figyelt mappák listája a program adatmappájában.
pub(crate) const FIGYELT_FAJL: &str = "watchedfolders.txt";

/// A futtató gép adatai, amelyekből a felkínált mappák és a migrációjelzés adódik.
#[derive(Debug, Clone, Default)]
pub(crate) struct Kornyezet {
    pub windows: bool,
    pub home: String,
    pub username: Option<String>,
    /// Az `XDG_DOCUMENTS_DIR`, `XDG_PICTURES_DIR` és `XDG_DESKTOP_DIR` környezeti változó.
    pub xdg: [Option<String>; 3],
    /// A Windows meghajtógyökereit adó függvény.
    pub meghajtok: Meghajtolista,
    /// A `/media` és `/run/media` alatti saját csatolások.
    pub csatolasok: Vec<(CsatolasiGyoker, String)>,
    pub wineprefix: Option<PathBuf>,
    /// A natív Windows-Picasa adatainak helye; más rendszeren nincs.
    pub localappdata: Option<PathBuf>,
    pub windows_old: PathBuf,
}

/// Az XDG-változók (Dokumentumok, Képek, Asztal), a hiányzók helyén a rendszer valódi
/// mappájával: Windowson a szűk keresés így a OneDrive-ra átirányított mappát kínálja, nem a
/// `USERPROFILE` alattit (#662).
fn xdg_valodi_mappakkal(
    valtozok: [Option<String>; 3],
    valodi: &crate::rendszermappak_windows::ValodiMappak,
) -> [Option<String>; 3] {
    let szoveg = |ut: &Option<PathBuf>| ut.as_ref().map(|ut| ut.to_string_lossy().into_owned());
    let [dokumentumok, kepek, asztal] = valtozok;
    [
        dokumentumok.or_else(|| szoveg(&valodi.dokumentumok)),
        kepek.or_else(|| szoveg(&valodi.kepek)),
        asztal.or_else(|| szoveg(&valodi.asztal)),
    ]
}

fn valtozo(nev: &str) -> Option<String> {
    std::env::var_os(nev).map(|ertek| ertek.to_string_lossy().into_owned())
}

fn nem_ures_ut(nev: &str) -> Option<PathBuf> {
    std::env::var_os(nev)
        .filter(|ertek| !ertek.is_empty())
        .map(PathBuf::from)
}

impl Kornyezet {
    /// A futó rendszer adatai. Lemezt olvas, ezért háttérszálon hívandó.
    pub(crate) fn rendszer() -> Self {
        let windows = cfg!(windows);
        let home = valtozo(if windows { "USERPROFILE" } else { "HOME" }).unwrap_or_default();
        let meghajtok = if windows {
            Meghajtolista::uj(meghajtok::logikai_meghajtok)
        } else {
            Meghajtolista::default()
        };
        let csatolasok = if windows {
            Vec::new()
        } else {
            csatolasok(&home)
        };
        Self {
            windows,
            username: valtozo("USERNAME"),
            xdg: xdg_valodi_mappakkal(
                ["XDG_DOCUMENTS_DIR", "XDG_PICTURES_DIR", "XDG_DESKTOP_DIR"].map(valtozo),
                crate::rendszermappak_windows::rendszer(),
            ),
            meghajtok,
            csatolasok,
            wineprefix: nem_ures_ut("WINEPREFIX"),
            localappdata: nem_ures_ut("LOCALAPPDATA").filter(|_| windows),
            windows_old: PathBuf::from("C:/Windows.old"),
            home,
        }
    }

    /// Próba-gép a megadott home mappával, minden más forrás nélkül.
    #[cfg(test)]
    pub(crate) fn proba(home: &Path) -> Self {
        Self {
            windows: cfg!(windows),
            home: home.to_string_lossy().into_owned(),
            meghajtok: {
                let home = home.to_string_lossy().into_owned();
                Meghajtolista::uj(move || vec![home.clone()])
            },
            windows_old: home.join("nincs-windows-old"),
            ..Self::default()
        }
    }

    /// A választás mappái, a PicasaPy `folders_for_choice` szerint. Lemezt olvas.
    pub(crate) fn mappak(&self, valasztas: ElsoInditasValasztas) -> Vec<String> {
        // csak a Windows széles keresése kéri le a meghajtókat
        let lista = match valasztas {
            ElsoInditasValasztas::Szeles if self.windows => self.meghajtok.lekerdez(),
            _ => Vec::new(),
        };
        let meghajtok: Vec<&str> = lista.iter().map(String::as_str).collect();
        let csatolasok: Vec<Csatolas<'_>> = self
            .csatolasok
            .iter()
            .map(|(gyoker, utvonal)| Csatolas {
                gyoker: *gyoker,
                utvonal,
            })
            .collect();
        let platform = if self.windows {
            PlatformBemenet::Windows {
                home: &self.home,
                username: self.username.as_deref(),
                meghajtok: &meghajtok,
            }
        } else {
            PlatformBemenet::Linux {
                home: &self.home,
                csatolasok: &csatolasok,
            }
        };
        let [dokumentumok, kepek, asztal] = &self.xdg;
        let xdg = XdgMappak {
            dokumentumok: dokumentumok.as_deref(),
            kepek: kepek.as_deref(),
            asztal: asztal.as_deref(),
        };
        let letezik = |ut: &str| Path::new(ut).is_dir();
        kezdo_mappak(valasztas, platform, xdg, letezik, felhasznalo_home).unwrap_or_else(|_| {
            naplo("első indítás: egy XDG-mappa ~név alakja nem oldható fel");
            Vec::new()
        })
    }

    /// Van-e korábbi Picasa-telepítés (PicasaPy `discover_installations`): natív Windows-adat,
    /// Wine-profil vagy `Windows.old` alatti profil. Lemezt olvas.
    pub(crate) fn van_korabbi_telepites(&self) -> bool {
        if self.localappdata.as_deref().is_some_and(picasa_adat_van) {
            return true;
        }
        let wine = Path::new(&self.home).join(".wine");
        let prefixek = [Some(wine), self.wineprefix.clone()];
        let wine_profilok = prefixek.into_iter().flatten().flat_map(|prefix| {
            profil_appdatak(
                &prefix.join("drive_c").join("users"),
                &["AppData/Local", "Local Settings/Application Data"],
            )
        });
        let regi = [
            ("Documents and Settings", "Local Settings/Application Data"),
            ("Users", "AppData/Local"),
        ]
        .into_iter()
        .flat_map(|(profilok, appdata)| {
            profil_appdatak(&self.windows_old.join(profilok), &[appdata])
        });
        wine_profilok.chain(regi).any(|ut| picasa_adat_van(&ut))
    }
}

/// A felhasználó csatolásai a `/media` és a `/run/media` alatt; a `/mnt` szándékosan kimarad.
fn csatolasok(home: &str) -> Vec<(CsatolasiGyoker, String)> {
    let Some(felhasznalo) = Path::new(home).file_name() else {
        return Vec::new();
    };
    [
        (CsatolasiGyoker::Media, "/media"),
        (CsatolasiGyoker::RunMedia, "/run/media"),
    ]
    .into_iter()
    .flat_map(|(gyoker, szulo)| {
        almappak(&Path::new(szulo).join(felhasznalo))
            .into_iter()
            .map(move |ut| (gyoker, ut.to_string_lossy().into_owned()))
    })
    .collect()
}

/// A közvetlen almappák név szerint; a nem olvasható mappa üres.
fn almappak(ut: &Path) -> Vec<PathBuf> {
    let Ok(bejegyzesek) = std::fs::read_dir(ut) else {
        return Vec::new();
    };
    let mut mappak: Vec<PathBuf> = bejegyzesek
        .flatten()
        .map(|bejegyzes| bejegyzes.path())
        .filter(|ut| ut.is_dir())
        .collect();
    mappak.sort();
    mappak
}

/// A `~név` home mappája a `/etc/passwd` alapján.
fn felhasznalo_home(nev: &str) -> Option<String> {
    let tartalom = std::fs::read_to_string("/etc/passwd").ok()?;
    tartalom.lines().find_map(|sor| {
        let mezok: Vec<&str> = sor.split(':').collect();
        (mezok.first() == Some(&nev))
            .then(|| mezok.get(5).map(|home| (*home).to_owned()))
            .flatten()
    })
}

fn profil_appdatak(profilok: &Path, relativ: &[&str]) -> Vec<PathBuf> {
    almappak(profilok)
        .iter()
        .flat_map(|profil| relativ.iter().map(move |ut| profil.join(ut)))
        .collect()
}

/// Az adott nevű almappa, a kis- és nagybetűtől függetlenül.
fn almappa_nevvel(ut: &Path, nev: &str) -> Option<PathBuf> {
    almappak(ut).into_iter().find(|al| {
        al.file_name()
            .is_some_and(|talalt| talalt.to_string_lossy().eq_ignore_ascii_case(nev))
    })
}

/// Igaz, ha a `%LocalAppData%`-szerű mappa alatt van `Google/Picasa2` vagy `Picasa2Albums`.
fn picasa_adat_van(appdata: &Path) -> bool {
    almappa_nevvel(appdata, "Google").is_some_and(|google| {
        ["Picasa2", "Picasa2Albums"]
            .iter()
            .any(|nev| almappa_nevvel(&google, nev).is_some())
    })
}

/// A kérdés tartalma: a szövegkészlet és a két választás előre látható hatóköre.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Kerdes {
    pub migracio: bool,
    pub szuk: Vec<String>,
    pub szeles: Vec<String>,
}

/// Az indulás teendője.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum Terv {
    /// A megadott mappák beolvasása indulhat; a lista lehet üres is.
    Indulj(Vec<PathBuf>),
    /// A létező parancssori gyökér: csak ez olvasódik, a mentett figyelt mappák nem.
    Parancssor(PathBuf),
    /// Előbb a felhasználó dönt.
    Kerdezz(Kerdes),
}

fn figyelt_mappak(gyorstar: &Path) -> Vec<String> {
    std::fs::read(gyorstar.join(FIGYELT_FAJL))
        .ok()
        .and_then(|bajtok| read_watched_folders(&bajtok).ok())
        .unwrap_or_default()
}

/// A PicasaPy `needsInitialScan` döntése: kérdés csak figyelt mappa és kihagyás nélkül.
pub(crate) fn terv(gyorstar: &Path, kornyezet: &Kornyezet) -> Terv {
    let figyelt = figyelt_mappak(gyorstar);
    let kihagyas = kihagyas_beallitva(
        crate::beallitas_tar::ertek(gyorstar, KIHAGYAS_BEALLITAS_KULCSA).as_deref(),
    );
    if !elso_inditas_allapot(&figyelt, kihagyas, false).kerdes_szukseges {
        return Terv::Indulj(figyelt.into_iter().map(PathBuf::from).collect());
    }
    Terv::Kerdezz(Kerdes {
        migracio: kornyezet.van_korabbi_telepites(),
        szuk: kornyezet.mappak(ElsoInditasValasztas::Szuku),
        szeles: kornyezet.mappak(ElsoInditasValasztas::Szeles),
    })
}

/// Az indulás teendője a parancssorban megadott gyökérrel (PicasaPy `parse_launch_arguments` és
/// `_resolve_roots`): csak a létező mappa számít gyökérnek, és az kérdés nélkül indít; a mentett
/// figyelt mappák nem olvasódnak mellette (`tuple(argv[1:])`). A nem létező
/// útvonalat a PicasaPy figyelmen kívül hagyja, így úgy indul, mintha a kapcsoló nem volna: a
/// mentett mappákkal, vagy ha nincs és nincs kihagyás, a kérdéssel. Lemezt olvas.
pub(crate) fn indulasi_terv(
    gyorstar: &Path,
    parancssori_gyoker: Option<&Path>,
    kornyezet: impl FnOnce() -> Kornyezet,
) -> Terv {
    if let Some(gyoker) = parancssori_gyoker.filter(|ut| ut.is_dir()) {
        return Terv::Parancssor(gyoker.to_path_buf());
    }
    terv(gyorstar, &kornyezet())
}

/// A választott mappákat figyelt mappaként elmenti (PicasaPy `addWatchedFolder` soronként: a
/// nem létező és az ismételt mappa kimarad), és visszaadja a felvetteket.
pub(crate) fn alkalmaz(gyorstar: &Path, mappak: &[String]) -> Result<Vec<PathBuf>, String> {
    let felvett = mappak.iter().enumerate().filter(|(sorszam, mappa)| {
        !mappak[..*sorszam].contains(mappa) && Path::new(mappa.as_str()).is_dir()
    });
    let felvett: Vec<String> = felvett.map(|(_, mappa)| mappa.clone()).collect();
    if !felvett.is_empty() {
        // a korábban eltávolított mappa is látszik, ha most újra kiválasztották (#1083)
        crate::munkasok::figyelt_gyokerek::sirkovek_torlese(gyorstar, &felvett)?;
        let cel = gyorstar.join(FIGYELT_FAJL);
        let ideiglenes = gyorstar.join(format!("{FIGYELT_FAJL}.tmp.{}", std::process::id()));
        std::fs::create_dir_all(gyorstar)
            .and_then(|()| std::fs::write(&ideiglenes, write_watched_folders(&felvett)))
            .and_then(|()| std::fs::rename(&ideiglenes, &cel))
            .map_err(|hiba| format!("a figyelt mappák listája nem menthető: {hiba}"))?;
    }
    Ok(felvett.into_iter().map(PathBuf::from).collect())
}

/// A párbeszéd lépése és választása.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct Parbeszed {
    /// A korábbi telepítés szövegkészlete látszik.
    pub migracios_lepes: bool,
    /// A „frissítés” után a végső „Folytatás” az átvételt is kéri.
    pub frissites_valasztva: bool,
    /// A második választás áll.
    pub szeles: bool,
}

/// A „Folytatás” eredménye.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Folytatas {
    /// A párbeszéd nyitva marad a következő lépéssel.
    Nyitva(Parbeszed),
    /// A párbeszéd bezárul, a választás érvényes.
    Alkalmaz {
        valasztas: ElsoInditasValasztas,
        import_kell: bool,
    },
}

impl Parbeszed {
    pub(crate) fn uj(migracio: bool) -> Self {
        Self {
            migracios_lepes: migracio,
            frissites_valasztva: false,
            szeles: false,
        }
    }

    /// A PicasaPy `acceptChoice`: a migrációs „frissítés” a keresési kérdésre vált át, a
    /// migrációs „újrakeresés” a teljes gépet veszi.
    pub(crate) fn folytat(self) -> Folytatas {
        if self.migracios_lepes && !self.szeles {
            return Folytatas::Nyitva(Self {
                migracios_lepes: false,
                frissites_valasztva: true,
                szeles: false,
            });
        }
        Folytatas::Alkalmaz {
            valasztas: if self.szeles {
                ElsoInditasValasztas::Szeles
            } else {
                ElsoInditasValasztas::Szuku
            },
            import_kell: !self.migracios_lepes && self.frissites_valasztva,
        }
    }
}

#[cfg(test)]
#[path = "elso_inditas_tesztek.rs"]
pub(crate) mod tesztek;
