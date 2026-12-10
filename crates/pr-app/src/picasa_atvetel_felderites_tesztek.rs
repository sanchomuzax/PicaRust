use std::collections::BTreeMap;

use super::meres;
use super::*;

struct MemoriaKonyvtarForras {
    /// Gyokerrel egyutt az osszes letezo konyvtar es annak kozvetlen bejegyzesei.
    mappak: BTreeMap<String, Vec<KonyvtarBejegyzes>>,
    /// A próbában olvasható fájlok tartalma.
    tartalmak: BTreeMap<String, String>,
}

impl MemoriaKonyvtarForras {
    fn uj() -> Self {
        Self {
            mappak: BTreeMap::new(),
            tartalmak: BTreeMap::new(),
        }
    }

    fn konyvtar(&mut self, ut: &str) {
        let tiszta = ut.trim_end_matches('/');
        self.mappak.entry(tiszta.to_owned()).or_default();
        if let Some((szulo, nev)) = tiszta.rsplit_once('/') {
            if !szulo.is_empty() && !nev.is_empty() {
                self.konyvtar(szulo);
                let lista = self.mappak.entry(szulo.to_owned()).or_default();
                if !lista.iter().any(|e| e.nev == nev && e.konyvtar_e) {
                    lista.push(KonyvtarBejegyzes {
                        nev: nev.to_owned(),
                        konyvtar_e: true,
                        fajl_e: false,
                    });
                }
            }
        }
    }

    fn fajl(&mut self, ut: &str) {
        if let Some((szulo, nev)) = ut.rsplit_once('/') {
            self.konyvtar(szulo);
            let lista = self.mappak.entry(szulo.to_owned()).or_default();
            if !lista.iter().any(|e| e.nev == nev && e.fajl_e) {
                lista.push(KonyvtarBejegyzes {
                    nev: nev.to_owned(),
                    konyvtar_e: false,
                    fajl_e: true,
                });
            }
        }
    }

    fn fajltartalom(&mut self, ut: &str, tartalom: &str) {
        self.fajl(ut);
        self.tartalmak.insert(ut.to_owned(), tartalom.to_owned());
    }
}

impl KonyvtarForras for MemoriaKonyvtarForras {
    fn konyvtar_e(&self, utvonal: &str) -> bool {
        self.mappak.contains_key(utvonal.trim_end_matches('/'))
    }

    fn bejegyzesek(&self, utvonal: &str) -> Vec<KonyvtarBejegyzes> {
        self.mappak
            .get(utvonal.trim_end_matches('/'))
            .cloned()
            .unwrap_or_default()
    }

    fn fajl_tartalom(&self, utvonal: &str) -> Option<String> {
        self.tartalmak.get(utvonal).cloned()
    }
}

struct WindowsKonyvtarForras(MemoriaKonyvtarForras);

impl WindowsKonyvtarForras {
    fn kulcs(utvonal: &str) -> String {
        utvonal
            .replace('\\', "/")
            .split('/')
            .filter(|elem| !elem.is_empty() && *elem != ".")
            .collect::<Vec<_>>()
            .join("/")
            .to_lowercase()
    }
}

impl KonyvtarForras for WindowsKonyvtarForras {
    fn konyvtar_e(&self, utvonal: &str) -> bool {
        let keresett = Self::kulcs(utvonal);
        self.0
            .mappak
            .keys()
            .any(|letezo| Self::kulcs(letezo) == keresett)
    }

    fn bejegyzesek(&self, utvonal: &str) -> Vec<KonyvtarBejegyzes> {
        let keresett = Self::kulcs(utvonal);
        self.0
            .mappak
            .iter()
            .find(|(letezo, _)| Self::kulcs(letezo) == keresett)
            .map(|(_, bejegyzesek)| bejegyzesek.clone())
            .unwrap_or_default()
    }

    fn fajl_tartalom(&self, utvonal: &str) -> Option<String> {
        let keresett = Self::kulcs(utvonal);
        self.0
            .tartalmak
            .iter()
            .find(|(letezo, _)| Self::kulcs(letezo) == keresett)
            .map(|(_, tartalom)| tartalom.clone())
    }
}

fn minta_kornyezet(windows_e: bool) -> (MemoriaKonyvtarForras, KeresesiKornyezet) {
    let mut fs = MemoriaKonyvtarForras::uj();
    // Nativ Windows
    fs.konyvtar("$/WinLocalAppData/Google/Picasa2");
    fs.fajl("$/WinLocalAppData/Google/Picasa2Albums/WatchedFolders.txt");
    // Wine (~/.wine)
    fs.konyvtar("$/Home/.wine/drive_c/users/anna/Local Settings/Application Data/Google/Picasa2");
    fs.fajl("$/Home/.wine/drive_c/users/anna/Local Settings/Application Data/Google/Picasa2Albums/WatchedFolders.txt");
    fs.fajl(
        "$/Home/.wine/drive_c/users/bela/AppData/Local/Google/Picasa2Albums/WatchedFolders.txt",
    );
    // Kulon WINEPREFIX kisbetus nevekkel
    fs.konyvtar("$/CustomPrefix/drive_c/users/kata/AppData/Local/google/picasa2");
    // Korabbi Windows (Windows.old)
    fs.konyvtar(
        "$/WindowsOld/Documents and Settings/xpuser/Local Settings/Application Data/Google/Picasa2",
    );
    fs.fajl("$/WindowsOld/Users/vistauser/AppData/Local/Google/Picasa2Albums/watchedfolders.txt");
    // Kezi jeloltek + duplikatum anna mappajara
    fs.fajl("$/ExtraDirect/Picasa2Albums/WatchedFolders.txt");
    fs.konyvtar("$/ExtraGoogle/Picasa2");
    fs.konyvtar("$/ExtraGoogle/Picasa2Albums");
    fs.konyvtar("$/ExtraAppData/Google/Picasa2");

    let kornyezet = KeresesiKornyezet {
        windows_e,
        localappdata: windows_e.then(|| "$/WinLocalAppData".to_string()),
        home: Some("$/Home".to_string()),
        wineprefix: Some("$/CustomPrefix".to_string()),
        windows_old: Some("$/WindowsOld".to_string()),
        kezi_jeloltek: vec![
            "$/ExtraDirect/Picasa2Albums".to_string(),
            "$/ExtraGoogle".to_string(),
            "$/ExtraAppData".to_string(),
            "$/Home/.wine/drive_c/users/anna/Local Settings/Application Data/Google/Picasa2Albums"
                .to_string(),
        ],
    };
    (fs, kornyezet)
}

type TelepitesSor = (String, Option<String>, Option<String>, Option<String>);

fn sorozatba(telepitesek: &[PicasaTelepites]) -> Vec<TelepitesSor> {
    telepitesek
        .iter()
        .map(|t| {
            (
                t.cimke.clone(),
                t.picasa2_mappa.clone(),
                t.picasa2_albums_mappa.clone(),
                t.watched_folders_fajl.clone(),
            )
        })
        .collect()
}

#[test]
fn a_keresesi_helyek_sorrendje_es_duplikatumszurese_a_picasapy_minta_szerinti() {
    // src/picasapy/scanner/discovery.py:69-282
    let (fs_linux, korny_linux) = minta_kornyezet(false);
    let kapott_linux = felderit_telepiteseket(&fs_linux, &korny_linux);
    let vart_linux: Vec<_> = meres::DISCOVERY_LINUX_MINTA
        .iter()
        .map(|(c, p2, p2a, wf)| {
            (
                (*c).to_string(),
                p2.map(str::to_string),
                p2a.map(str::to_string),
                wf.map(str::to_string),
            )
        })
        .collect();
    assert_eq!(sorozatba(&kapott_linux), vart_linux);

    let (fs_win, korny_win) = minta_kornyezet(true);
    let kapott_win = felderit_telepiteseket(&fs_win, &korny_win);
    let vart_win: Vec<_> = meres::DISCOVERY_WINDOWS_MINTA
        .iter()
        .map(|(c, p2, p2a, wf)| {
            (
                (*c).to_string(),
                p2.map(str::to_string),
                p2a.map(str::to_string),
                wf.map(str::to_string),
            )
        })
        .collect();
    assert_eq!(sorozatba(&kapott_win), vart_win);
}

#[test]
fn a_windowsos_telepites_duplikatumai_utvonalbetu_tol_fuggetlenek() {
    let mut fs = MemoriaKonyvtarForras::uj();
    fs.konyvtar("C:/Users/felhasznalo/AppData/Local/Google/Picasa2");
    let fs = WindowsKonyvtarForras(fs);
    let kornyezet = KeresesiKornyezet {
        windows_e: true,
        localappdata: Some("C:/Users/felhasznalo/AppData/Local".to_string()),
        home: None,
        wineprefix: None,
        windows_old: Some("C:/nincs".to_string()),
        kezi_jeloltek: vec![r"c:\users\FELHASZNALO\appdata\local".to_string()],
    };

    let telepitesek = felderit_telepiteseket(&fs, &kornyezet);

    assert_eq!(telepitesek.len(), 1);
}

#[test]
fn ures_vagy_hianyzo_helyeken_nincs_talalat_es_alapertelmezett_windows_old_fut() {
    // discovery.py:273-275 (C:/Windows.old) es ures mappa esete
    let mut fs = MemoriaKonyvtarForras::uj();
    fs.konyvtar("C:/Windows.old/Users/regi/AppData/Local/Google/Picasa2");
    let kornyezet = KeresesiKornyezet {
        windows_e: false,
        localappdata: None,
        home: Some("$/ures_home".to_string()),
        wineprefix: None,
        windows_old: None,
        kezi_jeloltek: vec!["$/nincs_ilyen".to_string()],
    };
    let talalatok = felderit_telepiteseket(&fs, &kornyezet);
    assert_eq!(talalatok.len(), 1);
    assert_eq!(talalatok[0].cimke, "Korábbi Windows (regi)");
    assert_eq!(
        talalatok[0].picasa2_mappa.as_deref(),
        Some("C:/Windows.old/Users/regi/AppData/Local/Google/Picasa2")
    );
}

#[test]
fn a_javaslatok_osszeallitasa_kiszuri_az_ismetlodeseket_es_megorzi_a_sorrendet() {
    // discovery_controller.py:122-130 (_felderites)
    let javaslatok = javaslatok_osszeallitasa(&[
        vec!["/fotok/a".to_string(), "/fotok/b".to_string()],
        vec![
            "/fotok/b".to_string(),
            "".to_string(),
            "/fotok/c".to_string(),
        ],
    ]);
    assert_eq!(javaslatok.len(), meres::DEDUP_COUNT + 1);
    assert_eq!(
        javaslatok,
        vec![
            PicasaAtvetel::javaslat("/fotok/a"),
            PicasaAtvetel::javaslat("/fotok/b"),
            PicasaAtvetel::javaslat("/fotok/c"),
        ]
    );
}

#[test]
fn a_javaslatlista_a_path_azonossagaval_szuri_a_duplikatumot() {
    let mappak = javaslatok_osszeallitasa(&[
        vec!["/fotok/elso".to_string(), "/fotok/masodik".to_string()],
        vec![
            "/fotok/./masodik/".to_string(),
            "/fotok/../fotok/elso".to_string(),
        ],
    ]);

    assert_eq!(
        mappak,
        vec![
            PicasaAtvetel::javaslat("/fotok/elso"),
            PicasaAtvetel::javaslat("/fotok/masodik"),
            PicasaAtvetel::javaslat("/fotok/../fotok/elso"),
        ]
    );
}

#[test]
fn a_watched_folders_tartalmabol_allitja_ossze_a_picasapy_ajanlatot() -> Result<(), String> {
    let mut fs = MemoriaKonyvtarForras::uj();
    fs.konyvtar("/minta/Google/Picasa2");
    fs.konyvtar("/minta/Google/Picasa2Albums");
    fs.fajltartalom(
        "/minta/Google/Picasa2Albums/WatchedFolders.txt",
        "\u{feff}/minta/fotok\r\n/minta/nem-letezik\n/minta/fotok\n  \n",
    );
    let telepitesek = felderit_telepiteseket(
        &fs,
        &KeresesiKornyezet {
            kezi_jeloltek: vec!["/minta/Google".to_string()],
            ..KeresesiKornyezet::default()
        },
    );

    let javaslatok = watched_folders_javaslatok(&fs, &telepitesek, UtvonalLekepzes::Azonos)?;

    assert_eq!(
        javaslatok,
        vec![
            PicasaAtvetel::javaslat("/minta/fotok"),
            PicasaAtvetel::javaslat("/minta/nem-letezik"),
        ],
        "a mért PicasaPy-minta két egyedi útvonalat mutat, a nem létezőt is megtartja"
    );
    Ok(())
}

#[test]
fn az_alapertelmezett_lekepezes_a_wine_z_gyokeret_es_a_nem_talalhato_utakat_kezeli(
) -> Result<(), String> {
    let mut fs = MemoriaKonyvtarForras::uj();
    fs.fajltartalom(
        "/minta/WatchedFolders.txt",
        "Z:\\minta\\fotok\r\nz:/minta/fotok\nD:\\masik\n",
    );
    let telepitesek = [PicasaTelepites {
        cimke: "Minta".to_string(),
        picasa2_mappa: Some("/minta/Picasa2".to_string()),
        picasa2_albums_mappa: None,
        watched_folders_fajl: Some("/minta/WatchedFolders.txt".to_string()),
    }];

    let javaslatok =
        watched_folders_javaslatok(&fs, &telepitesek, UtvonalLekepzes::Alapertelmezett)?;

    let vart = if cfg!(windows) {
        vec![
            PicasaAtvetel::javaslat("Z:\\minta\\fotok"),
            PicasaAtvetel::javaslat("D:\\masik"),
        ]
    } else {
        vec![PicasaAtvetel::javaslat("/minta/fotok")]
    };
    assert_eq!(javaslatok, vart);
    Ok(())
}

#[test]
fn a_wine_z_meghajto_meghajto_gyokeret_es_ismetelt_elvalasztot_normalizal() -> Result<(), String> {
    let mut fs = MemoriaKonyvtarForras::uj();
    fs.fajltartalom("/minta/WatchedFolders.txt", "Z:\r\nZ:\\a\\\\b\n");
    let telepitesek = [PicasaTelepites {
        cimke: "Minta".to_string(),
        picasa2_mappa: Some("/minta/Picasa2".to_string()),
        picasa2_albums_mappa: None,
        watched_folders_fajl: Some("/minta/WatchedFolders.txt".to_string()),
    }];

    let javaslatok =
        watched_folders_javaslatok(&fs, &telepitesek, UtvonalLekepzes::Alapertelmezett)?;

    assert_eq!(
        javaslatok,
        if cfg!(windows) {
            vec![
                PicasaAtvetel::javaslat("Z:"),
                PicasaAtvetel::javaslat("Z:\\a\\b"),
            ]
        } else {
            vec![
                PicasaAtvetel::javaslat("/"),
                PicasaAtvetel::javaslat("/a/b"),
            ]
        }
    );
    Ok(())
}

#[test]
fn a_watched_folders_a_picasapy_path_azonossagaval_szuri_a_duplikatumot() -> Result<(), String> {
    let mut fs = MemoriaKonyvtarForras::uj();
    fs.fajltartalom(
        "/minta/WatchedFolders.txt",
        if cfg!(windows) {
            "C:\\Photos\nc:/photos/.\nC:/PHOTOS\n"
        } else {
            "/minta/fotok\n/minta//./fotok/\n/minta/Fotok\n"
        },
    );
    let telepitesek = [PicasaTelepites {
        cimke: "Minta".to_string(),
        picasa2_mappa: Some("/minta/Picasa2".to_string()),
        picasa2_albums_mappa: None,
        watched_folders_fajl: Some("/minta/WatchedFolders.txt".to_string()),
    }];

    let javaslatok = watched_folders_javaslatok(&fs, &telepitesek, UtvonalLekepzes::Azonos)?;

    let vart = if cfg!(windows) {
        vec![PicasaAtvetel::javaslat("C:\\Photos")]
    } else {
        vec![
            PicasaAtvetel::javaslat("/minta/fotok"),
            PicasaAtvetel::javaslat("/minta/Fotok"),
        ]
    };
    assert_eq!(javaslatok, vart);
    Ok(())
}

/// Olyan forrás, amelynek a `WatchedFolders.txt`-je a megadott módon olvasódik.
struct FajlValaszForras(Result<Option<Vec<u8>>, String>);

impl KonyvtarForras for FajlValaszForras {
    fn konyvtar_e(&self, _utvonal: &str) -> bool {
        false
    }

    fn bejegyzesek(&self, _utvonal: &str) -> Vec<KonyvtarBejegyzes> {
        Vec::new()
    }

    fn fajl_bajtok(&self, _utvonal: &str) -> Result<Option<Vec<u8>>, String> {
        self.0.clone()
    }
}

fn watched_telepites() -> [PicasaTelepites; 1] {
    [PicasaTelepites {
        cimke: "Minta".to_string(),
        picasa2_mappa: None,
        picasa2_albums_mappa: None,
        watched_folders_fajl: Some("/minta/WatchedFolders.txt".to_string()),
    }]
}

#[test]
fn a_hibas_utf8_watched_folders_hibakent_marad() {
    let forras = FajlValaszForras(Ok(Some(vec![0xff, 0xfe, b'a', b'\n'])));

    let eredmeny =
        watched_folders_javaslatok(&forras, &watched_telepites(), UtvonalLekepzes::Azonos);

    assert!(
        eredmeny.is_err_and(|hiba| hiba.starts_with("/minta/WatchedFolders.txt:")),
        "a hibás UTF-8 fájl nem hibaként tért vissza"
    );
}

#[test]
fn az_olvasasi_hiba_hibakent_marad_a_hianyzo_fajl_ures_lista() -> Result<(), String> {
    let olvashatatlan = FajlValaszForras(Err("Permission denied".to_string()));
    let hianyzo = FajlValaszForras(Ok(None));

    let hiba = watched_folders_javaslatok(
        &olvashatatlan,
        &watched_telepites(),
        UtvonalLekepzes::Azonos,
    );
    let ures = watched_folders_javaslatok(&hianyzo, &watched_telepites(), UtvonalLekepzes::Azonos)?;

    assert!(hiba.is_err_and(|hiba| hiba.contains("Permission denied")));
    assert!(ures.is_empty());
    Ok(())
}

#[test]
fn az_utvonal_hatar_esetek_a_picasapy_path_remapper_viselkedeset_kovetik() -> Result<(), String> {
    // A PicasaPy `src/picasapy/pmpimport/remap.py` futtatásával mért esetek (`PathRemapper`):
    // - alapertelmezett_lekepezes() Linuxon (`{"Z:\\": "/"}`):
    //   "Z:fotok" -> None, "Z:" -> "/", "Z:\\" -> "/", "Z:\\fotok" -> "/fotok"
    let mut fs_alapertelmezett = MemoriaKonyvtarForras::uj();
    fs_alapertelmezett.fajltartalom(
        "/minta/WatchedFolders.txt",
        "Z:fotok\nZ:fotok\\kep\nZ:\\\nZ:\\fotok\nC:foo\n",
    );
    let alapertelmezett = watched_folders_javaslatok(
        &fs_alapertelmezett,
        &watched_telepites(),
        UtvonalLekepzes::Alapertelmezett,
    )?;
    let vart_alap = if cfg!(windows) {
        vec![
            PicasaAtvetel::javaslat("Z:fotok"),
            PicasaAtvetel::javaslat("Z:fotok/kep"),
            PicasaAtvetel::javaslat("Z:\\"),
            PicasaAtvetel::javaslat("Z:\\fotok"),
            PicasaAtvetel::javaslat("C:foo"),
        ]
    } else {
        vec![
            PicasaAtvetel::javaslat("/"),
            PicasaAtvetel::javaslat("/fotok"),
        ]
    };
    assert_eq!(alapertelmezett, vart_alap);

    // - azonos_lekepezes() (és Windows alapértelmezett):
    //   "C:foo" -> "C:foo", "C:foo\\bar" -> "C:foo/bar", "Z:fotok" -> "Z:fotok",
    //   "C:\\" -> "C:\\", "C:/" -> "C:\\", "C:\\." -> "C:\\", "C:" -> "C:",
    //   "relativ\\ut" -> "relativ/ut", "\\gyoker\\ut" -> "/gyoker/ut",
    //   "\\\\server\\share\\dir" -> "//server/share/dir"
    let mut fs_azonos = MemoriaKonyvtarForras::uj();
    fs_azonos.fajltartalom(
        "/minta/WatchedFolders.txt",
        "C:foo\nC:foo\\bar\nZ:fotok\nC:\\\nC:/\nC:\\.\nC:\nrelativ\\ut\n\\gyoker\\ut\n\\\\server\\share\\dir\n",
    );
    let azonos =
        watched_folders_javaslatok(&fs_azonos, &watched_telepites(), UtvonalLekepzes::Azonos)?;
    assert_eq!(
        azonos,
        vec![
            PicasaAtvetel::javaslat("C:foo"),
            PicasaAtvetel::javaslat("C:foo/bar"),
            PicasaAtvetel::javaslat("Z:fotok"),
            PicasaAtvetel::javaslat("C:\\"),
            PicasaAtvetel::javaslat("C:"),
            PicasaAtvetel::javaslat("relativ/ut"),
            PicasaAtvetel::javaslat("/gyoker/ut"),
            PicasaAtvetel::javaslat("//server/share/dir"),
        ]
    );
    Ok(())
}
