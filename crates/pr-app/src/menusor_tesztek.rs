//! A főmenüsor modelljének tesztjei.
//!
//! A `tests/data/menusor_kinyeres.tsv` a kinyerő (`tests/menusor_kinyero.py`) kimenete: a
//! Rust táblától független másolat, ezért a tábla szerkesztése (tétel kihagyása, két tétel
//! cseréje, felirat elírása, gyorsbillentyű cseréje) itt bukik meg. A funkcióleltárral való
//! összevetés a PicasaPy QML-jéből külön, a kinyerőtől független úton készült sorokat használ.

use super::*;
use std::collections::{BTreeMap, BTreeSet};

const KINYERES: &str = include_str!("../tests/data/menusor_kinyeres.tsv");
const FUNKCIOLELTAR: &str = include_str!("../../../docs/leltar/funkcioleltar.csv");
const NEZET_KOD: &str = include_str!("../ui/app.slint");
const FELULET_KOD: &str = include_str!("felulet.rs");
const NEZO_FELULET_KOD: &str = include_str!("nezo_felulet.rs");

const FEJLEC: &str =
    "szint\tfajta\tazonosito\tangol\tmagyar\tgyorsbillentyu\tallapot\tjelzok\tfeltetel\tforras";

/// A nyolc főmenü a PicasaPy menüsorában (Main.qml, MainMenuBar, PicasaMenuBar), a Picasa
/// mért sorrendjében (`docs/specs/picasa-menusor-csoportok.md` 1. szakasz).
const FOMENUK_ELVART: [(&str, &str, &str); 8] = [
    ("PicasaFileMenu", "File", "Fájl"),
    ("PicasaEditMenu", "Edit", "Szerkesztés"),
    ("PicasaViewMenu", "View", "Nézet"),
    ("PicasaFolderMenu", "Folder", "Mappa"),
    ("PicasaPictureMenu", "Picture", "Kép"),
    ("PicasaCreateMenu", "Create", "Létrehozás"),
    ("PicasaToolsMenu", "Tools", "Eszközök"),
    ("PicasaHelpMenu", "Help", "Súgó"),
];

/// A Nézet almenüjeként beágyazott, külön QML fájlban élő menü.
const BEAGYAZOTT_FORRAS: &str = "PicasaFolderViewMenu";

/// A PicasaPy mérése: azonos szinten, de különböző menükben ugyanazt a billentyűt hirdető
/// tételek. A felirat mindkét helyen ugyanarra az egyetlen `Shortcut` elemre mutat
/// (`MainKeyboardShortcuts.qml` `Ctrl+3` és `Ctrl+4`, `PicasaMenuBar.qml` `Ctrl+Return`),
/// tehát Qt-szinten nincs kétértelmű billentyű; a kettősség a PicasaPyban is megvan, és a
/// modell őrzi. A Ctrl+3 és a Ctrl+4 mindkét helyen ugyanazt a parancsot hívja
/// (`viewAndEditRequested`, `slideshowRequested`); a Ctrl+Enter a kijelölt képet vagy,
/// kijelölés nélkül, a megnyitott mappát keresi meg a lemezen.
const PICASAPY_UTKOZESEK: [(usize, &str, [&str; 2]); 3] = [
    (1, "Ctrl+3", ["menuViewEditView", "menuPictureViewAndEdit"]),
    (1, "Ctrl+4", ["menuViewSlideshow", "menuFolderSlideshow"]),
    (1, "Ctrl+Enter", ["menuFileLocate", "menuFolderLocate"]),
];

fn fajta_neve(fajta: Fajta) -> &'static str {
    match fajta {
        Fajta::Fomenu => "fomenu",
        Fajta::Almenu => "almenu",
        Fajta::Parancs => "parancs",
        Fajta::Elvalaszto => "elvalaszto",
        Fajta::Dinamikus => "dinamikus",
    }
}

fn allapot_neve(allapot: Allapot) -> &'static str {
    match allapot {
        Allapot::Elo => "elo",
        Allapot::Helyfoglalo => "helyfoglalo",
        Allapot::Nyugdijazott => "nyugdijazott",
    }
}

fn jelzok(tetel: &Tetel) -> String {
    let mut jelek = Vec::new();
    if tetel.sajat {
        jelek.push("sajat");
    }
    if tetel.kapcsolhato {
        jelek.push("kapcsolhato");
    }
    jelek.join(",")
}

fn tetel_sora(hely: &Hely) -> String {
    let t = hely.tetel;
    [
        hely.szint.to_string(),
        fajta_neve(t.fajta).to_string(),
        t.azonosito.to_string(),
        t.angol.to_string(),
        t.magyar.to_string(),
        t.gyorsbillentyu.to_string(),
        allapot_neve(t.allapot).to_string(),
        jelzok(t),
        t.feltetel.to_string(),
        hely.forras.to_string(),
    ]
    .join("\t")
}

fn valtozat_sora(szint: usize, valtozat: &Valtozat) -> String {
    [
        szint.to_string(),
        "valtozat".to_string(),
        String::new(),
        valtozat.angol.to_string(),
        valtozat.magyar.to_string(),
        String::new(),
        String::new(),
        String::new(),
        valtozat.feltetel.to_string(),
        String::new(),
    ]
    .join("\t")
}

/// A teljes tábla a kinyerő TSV-formátumában: tétel, utána a felirat-változatai, utána a gyerekei.
fn tsv_sorok() -> Vec<String> {
    let mut sorok = vec![FEJLEC.to_string()];
    for hely in bejar() {
        sorok.push(tetel_sora(&hely));
        for valtozat in hely.tetel.valtozatok {
            sorok.push(valtozat_sora(hely.szint + 1, valtozat));
        }
    }
    sorok
}

fn elso_elteres(tenyleges: &[String], elvart: &[&str]) -> Option<String> {
    for (sorszam, par) in tenyleges.iter().zip(elvart.iter()).enumerate() {
        if par.0 != par.1 {
            return Some(format!(
                "a(z) {}. sor eltér\n  tábla:  {:?}\n  kinyerő: {:?}",
                sorszam + 1,
                par.0,
                par.1
            ));
        }
    }
    if tenyleges.len() != elvart.len() {
        return Some(format!(
            "a sorok száma eltér: a tábla {}, a kinyerő {}",
            tenyleges.len(),
            elvart.len()
        ));
    }
    None
}

#[test]
fn a_tabla_egyezik_a_kinyero_kimenetevel() -> Result<(), String> {
    let elvart: Vec<&str> = KINYERES.lines().collect();
    match elso_elteres(&tsv_sorok(), &elvart) {
        Some(hiba) => Err(hiba),
        None => Ok(()),
    }
}

#[test]
fn a_kinyeres_fajlja_egysoros_rekordokbol_all_vissza_sortoresre_vegzodve() {
    assert!(
        KINYERES.ends_with('\n'),
        "a fájl végén sortörésnek kell állnia"
    );
    assert!(
        !KINYERES.contains('\r'),
        "a fájl nem tartalmazhat kocsivissza jelet"
    );
    for (sorszam, sor) in KINYERES.lines().enumerate() {
        assert_eq!(
            sor.split('\t').count(),
            FEJLEC.split('\t').count(),
            "a(z) {}. sor oszlopszáma hibás: {sor:?}",
            sorszam + 1
        );
    }
}

#[test]
fn a_nyolc_fomenu_a_picasapy_sorrendjeben_all() {
    let tenyleges: Vec<(&str, String, String)> = fomenuk()
        .iter()
        .map(|menu| {
            // a Mappa menü alap felirata `F&older`; a `&` gyorsbetűt a felirat hordozza
            let tiszta = |szoveg: &str| szoveg.replace('&', "");
            (menu.forras, tiszta(menu.angol), tiszta(menu.magyar))
        })
        .collect();
    let elvart: Vec<(&str, String, String)> = FOMENUK_ELVART
        .iter()
        .map(|(forras, angol, magyar)| (*forras, angol.to_string(), magyar.to_string()))
        .collect();
    assert_eq!(tenyleges, elvart);
    assert!(fomenuk().iter().all(|menu| menu.fajta == Fajta::Fomenu));
}

#[test]
fn a_mappa_menu_albumnezetben_album_nevet_visel() -> Result<(), String> {
    let mappa = fomenuk()
        .iter()
        .find(|menu| menu.forras == "PicasaFolderMenu")
        .ok_or("hiányzik a Mappa menü")?;
    assert_eq!(mappa.angol, "F&older");
    assert_eq!(mappa.valtozatok.len(), 1);
    assert_eq!(mappa.valtozatok[0].angol, "&Album");
    assert_eq!(
        mappa.valtozatok[0].feltetel,
        "bar.currentAlbumToken !== \"\""
    );
    Ok(())
}

#[test]
fn a_torles_tetel_felirata_a_nezettel_valtozik_a_billentyu_marad() -> Result<(), String> {
    let torles = keres("menuFileDelete").ok_or("hiányzik a Törlés tétel")?;
    assert_eq!(torles.angol, "Delete from Disk");
    assert_eq!(torles.gyorsbillentyu, "Delete");
    let valtozatok: Vec<(&str, &str)> = torles
        .valtozatok
        .iter()
        .map(|valtozat| (valtozat.feltetel, valtozat.angol))
        .collect();
    assert_eq!(
        valtozatok,
        [
            ("bar.currentPersonName !== \"\"", "Remove from People Album"),
            ("bar.currentAlbumToken !== \"\"", "Remove from Album"),
        ]
    );
    Ok(())
}

#[test]
fn a_naplo_atado_tetel_csak_tesztuzemben_latszik() -> Result<(), String> {
    let naplo = keres("menuHelpSendLog").ok_or("hiányzik a naplóátadás tétel")?;
    assert!(
        naplo.feltetel.contains("tesztuzemEnabled"),
        "{}",
        naplo.feltetel
    );
    assert!(naplo.sajat);
    Ok(())
}

#[test]
fn a_nyelvmenu_tovabbi_nyelvei_futasidoben_epulnek() -> Result<(), String> {
    let nyelvek = keres("menuToolsLanguage").ok_or("hiányzik a Nyelv almenü")?;
    let fajtak: Vec<Fajta> = nyelvek.gyerekek.iter().map(|gyerek| gyerek.fajta).collect();
    assert_eq!(
        fajtak,
        [
            Fajta::Parancs,
            Fajta::Parancs,
            Fajta::Parancs,
            Fajta::Dinamikus
        ]
    );
    let dinamikus = &nyelvek.gyerekek[3];
    assert!(!dinamikus.feltetel.is_empty());
    assert_eq!(dinamikus.gyerekek.len(), 1);
    Ok(())
}

#[test]
fn a_nem_litera_feliratok_csak_a_futasidoben_kesz_tetelek() {
    let kulonosek: BTreeSet<&str> = bejar()
        .iter()
        .flat_map(|hely| {
            let sajat = std::iter::once((hely.tetel.azonosito, hely.tetel.angol));
            let valtozatok = hely
                .tetel
                .valtozatok
                .iter()
                .map(|valtozat| (hely.tetel.azonosito, valtozat.angol));
            sajat.chain(valtozatok)
        })
        .filter(|(_, felirat)| felirat.starts_with('<'))
        .map(|(azonosito, _)| azonosito)
        .collect();
    let vart: BTreeSet<&str> = [
        "menuLanguageEnglish",
        "menuLanguageHungarian",
        "menuLanguage",
    ]
    .into_iter()
    .collect();
    assert_eq!(kulonosek, vart);
}

#[test]
fn az_azonositok_egyediek_a_teljes_menusoron() {
    let mut latott: BTreeMap<&str, usize> = BTreeMap::new();
    for hely in bejar() {
        if !hely.tetel.azonosito.is_empty() {
            *latott.entry(hely.tetel.azonosito).or_default() += 1;
        }
    }
    let ismetlodok: Vec<&str> = latott
        .iter()
        .filter(|(_, darab)| **darab > 1)
        .map(|(azonosito, _)| *azonosito)
        .collect();
    assert!(
        ismetlodok.is_empty(),
        "ismétlődő azonosítók: {ismetlodok:?}"
    );
    assert!(
        bejar()
            .iter()
            .filter(|hely| hely.tetel.fajta != Fajta::Elvalaszto)
            .all(|hely| !hely.tetel.azonosito.is_empty()),
        "azonosító nélküli tétel"
    );
}

#[test]
fn az_elvalaszto_nem_all_a_menu_szelen_es_nem_all_ketszer_egymas_utan() {
    for hely in bejar() {
        let gyerekek = hely.tetel.gyerekek;
        if gyerekek.is_empty() {
            continue;
        }
        let elso = gyerekek.first().map(|t| t.fajta);
        let utolso = gyerekek.last().map(|t| t.fajta);
        assert_ne!(
            elso,
            Some(Fajta::Elvalaszto),
            "{}: elválasztóval kezdődik",
            hely.tetel.azonosito
        );
        assert_ne!(
            utolso,
            Some(Fajta::Elvalaszto),
            "{}: elválasztóval végződik",
            hely.tetel.azonosito
        );
        for par in gyerekek.windows(2) {
            assert!(
                !(par[0].fajta == Fajta::Elvalaszto && par[1].fajta == Fajta::Elvalaszto),
                "{}: két elválasztó egymás mellett",
                hely.tetel.azonosito
            );
        }
    }
}

#[test]
fn minden_felirat_valtozatnak_van_feltetele_es_felirata() {
    let mut valtozatok = 0;
    for hely in bejar() {
        for valtozat in hely.tetel.valtozatok {
            valtozatok += 1;
            assert!(
                !valtozat.feltetel.trim().is_empty(),
                "{}: feltétel nélküli változat: {valtozat:?}",
                hely.tetel.azonosito
            );
            assert!(
                !valtozat.angol.is_empty() && !valtozat.magyar.is_empty(),
                "{}: üres változatfelirat: {valtozat:?}",
                hely.tetel.azonosito
            );
        }
    }
    assert_eq!(valtozatok, 8, "a feltételes feliratok száma megváltozott");
}

#[test]
fn az_elvalasztonak_nincs_felirata_es_billentyuje() {
    for hely in bejar() {
        if hely.tetel.fajta == Fajta::Elvalaszto {
            assert_eq!(hely.tetel, &ELVALASZTO);
        }
    }
}

#[test]
fn a_gyorsbillentyuk_egy_menun_belul_nem_utkoznek() {
    let mut hibak = Vec::new();
    for hely in bejar() {
        let mut latott: BTreeMap<&str, &str> = BTreeMap::new();
        for gyerek in hely.tetel.gyerekek {
            if gyerek.gyorsbillentyu.is_empty() {
                continue;
            }
            if let Some(elozo) = latott.insert(gyerek.gyorsbillentyu, gyerek.azonosito) {
                hibak.push(format!(
                    "{}: {} és {} is {}",
                    hely.tetel.azonosito, elozo, gyerek.azonosito, gyerek.gyorsbillentyu
                ));
            }
        }
    }
    assert!(hibak.is_empty(), "{hibak:#?}");
}

#[test]
fn a_menuk_kozti_billentyuutkozesek_megegyeznek_a_picasapy_meresevel() {
    let mut csoportok: BTreeMap<(usize, &str), Vec<&str>> = BTreeMap::new();
    for hely in bejar() {
        if !hely.tetel.gyorsbillentyu.is_empty() {
            csoportok
                .entry((hely.szint, hely.tetel.gyorsbillentyu))
                .or_default()
                .push(hely.tetel.azonosito);
        }
    }
    let tenyleges: Vec<(usize, &str, Vec<&str>)> = csoportok
        .into_iter()
        .filter(|(_, tetelek)| tetelek.len() > 1)
        .map(|((szint, billentyu), tetelek)| (szint, billentyu, tetelek))
        .collect();
    let elvart: Vec<(usize, &str, Vec<&str>)> = PICASAPY_UTKOZESEK
        .iter()
        .map(|(szint, billentyu, tetelek)| (*szint, *billentyu, tetelek.to_vec()))
        .collect();
    assert_eq!(tenyleges, elvart);
}

/// Egy CSV mező-táblázata; az idézőjeles mezők vesszőt és `""` párt is tartalmazhatnak.
fn csv_rekordok(szoveg: &str) -> Vec<Vec<String>> {
    let mut rekordok = Vec::new();
    let mut rekord = Vec::new();
    let mut mezo = String::new();
    let mut idezojelben = false;
    let mut karakterek = szoveg.chars().peekable();
    while let Some(c) = karakterek.next() {
        match (c, idezojelben) {
            ('"', true) => {
                if karakterek.peek() == Some(&'"') {
                    mezo.push('"');
                    karakterek.next();
                } else {
                    idezojelben = false;
                }
            }
            ('"', false) => idezojelben = true,
            (',', false) => rekord.push(std::mem::take(&mut mezo)),
            ('\n', false) => {
                rekord.push(std::mem::take(&mut mezo));
                rekordok.push(std::mem::take(&mut rekord));
            }
            ('\r', false) => {}
            (egyeb, _) => mezo.push(egyeb),
        }
    }
    if !mezo.is_empty() || !rekord.is_empty() {
        rekord.push(mezo);
        rekordok.push(rekord);
    }
    rekordok
}

/// A funkcióleltár egy sora: azonosító, típus, név.
struct LeltarSor {
    azonosito: String,
    tipus: String,
    nev: String,
}

fn leltar_sorok() -> Vec<LeltarSor> {
    csv_rekordok(FUNKCIOLELTAR)
        .into_iter()
        .skip(1)
        .filter(|rekord| rekord.len() >= 4)
        .map(|rekord| LeltarSor {
            azonosito: rekord[0].clone(),
            tipus: rekord[2].clone(),
            nev: rekord[3].clone(),
        })
        .collect()
}

fn fomenu_forrasok() -> BTreeSet<&'static str> {
    FOMENUK_ELVART
        .iter()
        .map(|(forras, _, _)| *forras)
        .chain(std::iter::once(BEAGYAZOTT_FORRAS))
        .collect()
}

/// `menuitem:<forrás>:<kulcs>` vagy `picasamenuitem:<forrás>:<kulcs>` -> (forrás, kulcs)
fn leltar_kulcs(azonosito: &str) -> Option<(&str, &str)> {
    let mut reszek = azonosito.splitn(3, ':');
    let fajta = reszek.next()?;
    let forras = reszek.next()?;
    let kulcs = reszek.next()?;
    matches!(fajta, "menuitem" | "picasamenuitem").then_some((forras, kulcs))
}

/// A leltár `menu` tételei, amelyek a főmenük QML fájljaiból származnak: (forrás, kulcs) és név.
fn leltar_fomenu_tetelek() -> BTreeMap<(String, String), String> {
    let forrasok = fomenu_forrasok();
    leltar_sorok()
        .into_iter()
        .filter(|sor| sor.tipus == "menu")
        .filter_map(|sor| {
            let (forras, kulcs) = leltar_kulcs(&sor.azonosito)?;
            forrasok
                .contains(forras)
                .then(|| ((forras.to_string(), kulcs.to_string()), sor.nev.clone()))
        })
        .collect()
}

fn modell_parancsok() -> BTreeSet<(String, String)> {
    bejar()
        .into_iter()
        .filter(|hely| hely.tetel.fajta == Fajta::Parancs)
        .map(|hely| (hely.forras.to_string(), hely.tetel.azonosito.to_string()))
        .collect()
}

#[test]
fn a_funkcioleltar_minden_fomenu_tetele_megvan_a_modellben() {
    let leltar = leltar_fomenu_tetelek();
    assert!(
        leltar.len() > 100,
        "a leltár főmenü-tételei nem olvashatók ki: {}",
        leltar.len()
    );
    let modell = modell_parancsok();
    let hianyzik: Vec<String> = leltar
        .iter()
        .filter(|(kulcs, _)| !modell.contains(*kulcs))
        .map(|((forras, kulcs), nev)| format!("{forras}:{kulcs} ({nev})"))
        .collect();
    assert!(hianyzik.is_empty(), "a modellből hiányzik: {hianyzik:#?}");
}

#[test]
fn a_modell_minden_parancsa_szerepel_a_funkcioleltarban() {
    let leltar = leltar_fomenu_tetelek();
    let tobblet: Vec<String> = modell_parancsok()
        .into_iter()
        .filter(|kulcs| !leltar.contains_key(kulcs))
        .map(|(forras, kulcs)| format!("{forras}:{kulcs}"))
        .collect();
    assert!(
        tobblet.is_empty(),
        "a leltárban nincs ilyen tétel: {tobblet:#?}"
    );
}

#[test]
fn a_leltar_billentyusorai_egyeznek_a_modell_gyorsbillentyuivel() {
    let forrasok = fomenu_forrasok();
    let mut modell: BTreeMap<(String, String), &str> = BTreeMap::new();
    for hely in bejar() {
        if hely.tetel.fajta == Fajta::Parancs {
            modell.insert(
                (hely.forras.to_string(), hely.tetel.azonosito.to_string()),
                hely.tetel.gyorsbillentyu,
            );
        }
    }
    let mut leltar: BTreeMap<(String, String), String> = BTreeMap::new();
    for sor in leltar_sorok()
        .into_iter()
        .filter(|sor| sor.tipus == "billentyu")
    {
        let Some(ures) = sor.azonosito.strip_prefix("billentyu:") else {
            continue;
        };
        let Some((forras, kulcs)) = leltar_kulcs(ures) else {
            continue;
        };
        if !forrasok.contains(forras) {
            continue;
        }
        let billentyu = sor.nev.rsplit(": ").next().unwrap_or_default().to_string();
        leltar.insert((forras.to_string(), kulcs.to_string()), billentyu);
    }
    assert!(
        leltar.len() >= 20,
        "a leltár billentyűsorai nem olvashatók: {}",
        leltar.len()
    );
    let eltero: Vec<String> = leltar
        .iter()
        .filter(|(kulcs, billentyu)| modell.get(*kulcs) != Some(&billentyu.as_str()))
        .map(|((forras, kulcs), billentyu)| {
            format!(
                "{forras}:{kulcs}: leltár {billentyu:?}, modell {:?}",
                modell.get(&(forras.clone(), kulcs.clone()))
            )
        })
        .collect();
    assert!(eltero.is_empty(), "{eltero:#?}");
    // a modell többlete a leltárhoz képest: a változó feliratú Törlés tétel billentyűje, amelyet
    // a leltár szöveges elemzője a nem szó szerinti felirat miatt nem lát
    let tobblet: BTreeSet<&str> = modell
        .iter()
        .filter(|(kulcs, billentyu)| !billentyu.is_empty() && !leltar.contains_key(*kulcs))
        .map(|((_, kulcs), _)| kulcs.as_str())
        .collect();
    assert_eq!(tobblet, BTreeSet::from(["menuFileDelete"]));
}

#[test]
fn a_kilepes_a_konyvtarba_visszalepes_es_a_mappanezet_tetelei_tartoznak_mukodo_kodhoz() {
    let vart = [
        "menuFileNewAlbum",
        "menuFileAddFolder",
        "menuFileImportFrom",
        "menuFileMoveToNewFolder",
        "menuFileRename",
        "menuFileSave",
        "menuFileSaveAs",
        "menuFileSaveCopy",
        "menuFileExport",
        "menuFileLocate",
        "menuFileDelete",
        "menuFileExit",
        "select-all",
        "menuEditInvertSelection",
        "c-lear-selection",
        "menuViewLibraryView",
        "menuViewSmallThumbnails",
        "menuViewNormalThumbnails",
        "menuViewSlideshow",
        "menuViewTimeline",
        "menuViewHidden",
        "menuViewThumbCaptionNone",
        "menuViewThumbCaptionFilename",
        "menuViewThumbCaptionCaption",
        "menuViewThumbCaptionTags",
        "menuViewThumbCaptionResolution",
        "menuViewFlatFolderView",
        "menuViewTreeView",
        "menuViewSortByDate",
        "menuViewSortByRecent",
        "menuViewSortBySize",
        "menuViewSortByName",
        "menuViewSortReverse",
        "menuViewShortcutDesktop",
        "menuViewShortcutMyDocuments",
        "menuViewShortcutMyPictures",
        "menuViewShortcutMyComputer",
        "menuViewAlbumThumbnails",
        "menuViewSimplifiedTreeView",
        "menuFolderSlideshow",
        "menuFolderLocate",
        "menuBatchRename",
        "menuToolsFolderManager",
        "menuToolsDedupManager",
        "menuToolsSearchRed",
        "menuToolsSearchOrange",
        "menuToolsSearchYellow",
        "menuToolsSearchGreen",
        "menuToolsSearchBlue",
        "menuToolsSearchPurple",
        "menuToolsSearchBlack",
        "menuToolsOptions",
        "menuToolsImportFromPicasa",
    ];
    let mukodok: Vec<&str> = bejar()
        .iter()
        .filter(|hely| hely.tetel.mukodik())
        .map(|hely| hely.tetel.azonosito)
        .collect();
    assert_eq!(mukodok, vart);
    assert_eq!(MUKODO_TETELEK, vart);
    // a parancsok a pr-app forrásában: kijelölés, Esc, feliratmód és Mappanézet
    assert!(
        NEZET_KOD.contains("Key.Escape"),
        "az app.slint nem kezeli az Esc billentyűt"
    );
    assert!(
        NEZET_KOD.contains("root.vissza()"),
        "az app.slint nem hívja a vissza() kezelőt"
    );
    assert!(
        FELULET_KOD.contains("nezo_felulet::bekot_visszahivasok("),
        "a felulet.rs nem köti be a néző kezelőit"
    );
    assert!(
        NEZO_FELULET_KOD.contains("app.on_vissza("),
        "a nezo_felulet.rs nem köti be a vissza() kezelőt"
    );
    assert!(
        NEZET_KOD.contains("root.nezet-menu-valasztva("),
        "az app.slint nem hívja a nezet-menu-valasztva kezelőt"
    );
    assert!(
        FELULET_KOD.contains("racs_felulet::bekot_nezet_menu("),
        "a felulet.rs nem köti be a rács Nézet menüjét"
    );
    assert!(
        include_str!("racs_felulet.rs").contains("app.on_nezet_menu_valasztva("),
        "a racs_felulet.rs nem köti be a nezet_menu_valasztva kezelőt"
    );
}

#[test]
fn a_mukodo_tetelek_listaja_csak_letezo_tetelt_nevez() {
    for azonosito in MUKODO_TETELEK {
        assert!(
            keres(azonosito).is_some(),
            "ismeretlen azonosító: {azonosito}"
        );
    }
}

use crate::felulet_generalt::BeallitasokAllapot;
use crate::menusor_felulet::{bekot_kilepessel, tetel_parancsa, vegrehajt, Parancs};
use crate::ures_allapot::tesztek::probaablak;
use crate::AppWindow;
use slint::platform::{Key, PointerEventButton, WindowEvent};
use slint::{ComponentHandle, LogicalPosition, SharedString};

fn kattint(app: &AppWindow, x: f32, y: f32) {
    let position = LogicalPosition::new(x, y);
    let button = PointerEventButton::Left;
    app.window()
        .dispatch_event(WindowEvent::PointerMoved { position });
    app.window()
        .dispatch_event(WindowEvent::PointerPressed { position, button });
    app.window()
        .dispatch_event(WindowEvent::PointerReleased { position, button });
}

#[test]
fn beallitasok_ok_elfogad_esc_eldob() -> Result<(), String> {
    std::thread::spawn(move || -> Result<(), String> {
        let (_ablak, app) = probaablak()?;
        bekot_kilepessel(&app, || {});
        let meret = app.window().size();
        let w = (meret.width as f32).max(1.0);
        let h = (meret.height as f32).max(1.0);
        let panel_w = (w - 24.0).min(680.0);
        let panel_h = (h - 24.0).min(488.0);
        let px = ((w - panel_w) / 2.0).floor();
        let py = ((h - panel_h) / 2.0).floor();
        let tx = px;
        let ty = py + 28.0;
        let tw = panel_w;
        let th = panel_h - 28.0;
        let egy_x = tx + 188.0 + 10.0;
        let egy_y = ty + 43.0 + 54.0 + 12.0;
        let ok_x = tx + tw - 115.0 + 19.0;
        let ok_y = ty + th - 41.0 + 14.0;
        let megse_x = tx + tw - 69.0 + 28.0;
        let megse_y = ok_y;

        let allapot = app.global::<BeallitasokAllapot>();
        assert_eq!(
            tetel_parancsa("menuToolsOptions"),
            Some(Parancs::Beallitasok)
        );
        app.set_nezo_egy_kattintas_kilepes(true);
        vegrehajt(&app, Parancs::Beallitasok, &|| {});
        assert!(allapot.get_nyitva() && allapot.get_ful() == 0);
        assert!(
            allapot.get_p_egy_kattintas(),
            "a tárolt érték nem töltődött be"
        );
        kattint(&app, ok_x, ok_y);
        assert!(!allapot.get_nyitva(), "az első OK nem zárta be");
        assert!(
            app.get_nezo_egy_kattintas_kilepes(),
            "az elfogadás kikapcsolta"
        );
        vegrehajt(&app, Parancs::Beallitasok, &|| {});
        kattint(&app, egy_x, egy_y);
        assert!(!allapot.get_p_egy_kattintas(), "a piszkozat nem kapcsolt");
        assert!(allapot.get_egy_kattintas(), "elfogadás előtt átvette");
        kattint(&app, egy_x, egy_y);
        assert!(
            allapot.get_p_egy_kattintas(),
            "a piszkozat nem kapcsolt vissza"
        );
        kattint(&app, ok_x, ok_y);
        assert!(!allapot.get_nyitva(), "az OK nem zárta be");
        assert!(allapot.get_egy_kattintas(), "az OK nem fogadta el");
        assert!(app.get_nezo_egy_kattintas_kilepes(), "nem hat a nézőre");
        vegrehajt(&app, Parancs::Beallitasok, &|| {});
        kattint(&app, egy_x, egy_y);
        assert!(!allapot.get_p_egy_kattintas(), "a piszkozat nem kapcsolt");
        let esc: SharedString = Key::Escape.into();
        app.window()
            .dispatch_event(WindowEvent::KeyPressed { text: esc });
        assert!(!allapot.get_nyitva(), "az Esc nem zárta be");
        vegrehajt(&app, Parancs::Beallitasok, &|| {});
        assert!(allapot.get_p_egy_kattintas(), "az Esc nem dobta el");
        kattint(&app, egy_x, egy_y);
        kattint(&app, megse_x, megse_y);
        assert!(!allapot.get_nyitva(), "a Mégse nem zárta be");
        vegrehajt(&app, Parancs::Beallitasok, &|| {});
        assert!(allapot.get_p_egy_kattintas(), "a Mégse nem dobta el");
        kattint(&app, egy_x, egy_y);
        let enter: SharedString = Key::Return.into();
        app.window()
            .dispatch_event(WindowEvent::KeyPressed { text: enter });
        assert!(!allapot.get_nyitva(), "az Enter nem zárta be");
        assert!(
            !app.get_nezo_egy_kattintas_kilepes(),
            "az Enter nem fogadta el"
        );
        Ok(())
    })
    .join()
    .map_err(|_| "a Slint-próbaszál pánikolt".to_owned())?
}
