//! A funkcióleltár (`docs/leltar/funkcioleltar.csv`) billentyűsorai soronként: melyik felületen
//! melyik parancsra kell feloldódniuk, és mely állapotokban nem (#320). Az elvárás a sor PicasaPy
//! `Shortcut`-jának saját `enabled` kapujából és `objectName`-jéből következik, nem a `KOTESEK`
//! táblából; ahol a modell tudatosan eltér, a sor a `PICASAPY_ELTERESEK` tételét nevezi meg. A
//! projektlapon és a többi felületen való eltéréseket a `gyorsbill_picasapy_kapu_tesztek.rs`
//! veti össze. A párbeszédablakok és a szerkesztő-eszköztár sorai nem tartoznak a modellhez.

use std::collections::BTreeSet;

use super::tesztek::{nezo, parancs, projektlap, racs};
use super::{Allapot, Felulet, ParancsAzonosito as P, PICASAPY_ELTERESEK};

const FUNKCIOLELTAR: &str = include_str!("../../../docs/leltar/funkcioleltar.csv");

/// A modell hatáskörébe tartozó QML-fájlok a leltárban.
const MODELL_FORRASOK: [&str; 5] = [
    "MainKeyboardShortcuts",
    "PicasaMenuBar",
    "DocumentTabStrip",
    "PhotoViewerEditWorkflow",
    "TrayBar",
];

/// Az a hely, ahol a leltársor `Shortcut`-ja a PicasaPy-ban él.
#[derive(Debug, Clone, Copy)]
enum H {
    Racs,
    Nezo,
    /// A könyvtár lapja, nyitott projektlap mellett.
    KonyvtarLappal,
    Projektlap,
    Talca,
}

struct LeltarElvaras {
    azonosito: &'static str,
    helyek: &'static [H],
    parancs: P,
    /// PicasaPy-kötés, amelyet a modell a spec alapján szándékosan kihagy.
    picasapy_elteres: Option<&'static str>,
}

const fn sor(azonosito: &'static str, helyek: &'static [H], parancs: P) -> LeltarElvaras {
    LeltarElvaras {
        azonosito,
        helyek,
        parancs,
        picasapy_elteres: None,
    }
}

const fn eltero_sor(
    azonosito: &'static str,
    helyek: &'static [H],
    parancs: P,
    picasapy_elteres: &'static str,
) -> LeltarElvaras {
    LeltarElvaras {
        azonosito,
        helyek,
        parancs,
        picasapy_elteres: Some(picasapy_elteres),
    }
}

const ELVARASOK: &[LeltarElvaras] = &[
    sor(
        "MainKeyboardShortcuts:batchBwShortcut",
        &[H::Racs, H::Nezo],
        P::FeketeFeherEffektus,
    ),
    sor(
        "MainKeyboardShortcuts:batchEnhanceShortcut",
        &[H::Racs, H::Nezo],
        P::AutomatikusJavitas,
    ),
    sor(
        "MainKeyboardShortcuts:clearSimilarShortcut",
        &[H::Racs],
        P::HasonlosagMintaTorlese,
    ),
    sor(
        "MainKeyboardShortcuts:ctrl-5",
        &[H::Racs, H::KonyvtarLappal, H::Projektlap],
        P::Idorend,
    ),
    sor(
        "MainKeyboardShortcuts:dupeSearchShortcut",
        &[H::Racs],
        P::MasodpeldanyKereses,
    ),
    sor(
        "MainKeyboardShortcuts:editViewShortcut",
        &[H::Racs],
        P::SzerkesztesiNezet,
    ),
    sor(
        "MainKeyboardShortcuts:emailShortcut",
        &[H::Racs, H::Nezo],
        P::Email,
    ),
    sor(
        "MainKeyboardShortcuts:findSimilarShortcut",
        &[H::Racs],
        P::HasonloKepKeresese,
    ),
    sor(
        "MainKeyboardShortcuts:flipHorizontalShortcut",
        &[H::Racs, H::Nezo],
        P::VizszintesTukrozes,
    ),
    sor(
        "MainKeyboardShortcuts:flipVerticalShortcut",
        &[H::Racs, H::Nezo],
        P::FuggolegesTukrozes,
    ),
    sor(
        "MainKeyboardShortcuts:helpContextShortcut",
        &[H::Racs, H::Nezo, H::Projektlap],
        P::Temasugo,
    ),
    sor(
        "MainKeyboardShortcuts:helpShortcut",
        &[H::Racs, H::Nezo, H::Projektlap],
        P::Sugo,
    ),
    sor(
        "MainKeyboardShortcuts:openInEditorShortcut",
        &[H::Racs, H::Nezo],
        P::FajlSzerkesztobenMegnyitasa,
    ),
    sor(
        "MainKeyboardShortcuts:placesPanelShortcut",
        &[H::Racs],
        P::Geocimkezes,
    ),
    sor(
        "MainKeyboardShortcuts:refreshCurrentFolderShortcut",
        &[H::Racs],
        P::MappaFrissites,
    ),
    sor(
        "MainKeyboardShortcuts:searchF3Shortcut",
        &[H::Racs],
        P::Keresogomb,
    ),
    sor(
        "MainKeyboardShortcuts:searchShortcut",
        &[H::Racs],
        P::Keresogomb,
    ),
    sor(
        "MainKeyboardShortcuts:shortcutClearSelection",
        &[H::Racs],
        P::KijelolesTorlese,
    ),
    sor(
        "MainKeyboardShortcuts:shortcutCopyFiles",
        &[H::Racs, H::Nezo],
        P::Masolas,
    ),
    sor(
        "MainKeyboardShortcuts:shortcutCutFiles",
        &[H::Racs],
        P::Kivagas,
    ),
    sor(
        "MainKeyboardShortcuts:shortcutDeleteFromDiskGrid",
        &[H::Racs],
        P::LemezrolTorles,
    ),
    sor(
        "MainKeyboardShortcuts:shortcutDeleteFromDiskViewer",
        &[H::Nezo],
        P::LemezrolTorles,
    ),
    sor(
        "MainKeyboardShortcuts:shortcutExportSelection",
        &[H::Racs, H::Nezo],
        P::KepExportalasa,
    ),
    sor(
        "MainKeyboardShortcuts:shortcutInvertSelection",
        &[H::Racs],
        P::KijelolesMegforditasa,
    ),
    sor(
        "MainKeyboardShortcuts:shortcutPasteFiles",
        &[H::Racs],
        P::Beillesztes,
    ),
    eltero_sor(
        "MainKeyboardShortcuts:shortcutPermanentDeleteViewer",
        &[H::Nezo],
        P::VeglegesTorles,
        "shift-delete",
    ),
    sor(
        "MainKeyboardShortcuts:shortcutPropertiesPanel",
        &[H::Racs],
        P::Tulajdonsagok,
    ),
    sor(
        "MainKeyboardShortcuts:shortcutRename",
        &[H::Racs, H::Nezo],
        P::Atnevezes,
    ),
    sor(
        "MainKeyboardShortcuts:shortcutRotateLeft",
        &[H::Racs, H::Nezo],
        P::ForgatasBalra,
    ),
    sor(
        "MainKeyboardShortcuts:shortcutRotateRight",
        &[H::Racs, H::Nezo],
        P::ForgatasJobbra,
    ),
    sor(
        "MainKeyboardShortcuts:shortcutSave",
        &[H::Racs, H::Nezo],
        P::Mentes,
    ),
    sor(
        "MainKeyboardShortcuts:shortcutSelectAll",
        &[H::Racs],
        P::OsszesKijelolese,
    ),
    sor(
        "MainKeyboardShortcuts:shortcutSlideshow",
        &[H::Racs, H::Nezo, H::Projektlap],
        P::Diavetites,
    ),
    sor(
        "MainKeyboardShortcuts:shortcutTagsPanel",
        &[H::Racs],
        P::CimkekPanel,
    ),
    sor(
        "MainKeyboardShortcuts:starToggleCtrl8Shortcut",
        &[H::Racs],
        P::CsillagAllapotValtas,
    ),
    sor(
        "MainKeyboardShortcuts:starToggleShortcut",
        &[H::Racs, H::Nezo],
        P::CsillagAllapotValtas,
    ),
    sor(
        "MainKeyboardShortcuts:tagsPanelAltShortcut",
        &[H::Racs],
        P::CimkekPanel,
    ),
    sor(
        "MainKeyboardShortcuts:toggleRightDrawerShortcut",
        &[H::Racs],
        P::JobbFiokValtas,
    ),
    sor(
        "MainKeyboardShortcuts:viewerFullscreenShortcut",
        &[H::Racs, H::Nezo],
        P::TeljesKepernyoValtas,
    ),
    sor(
        "PicasaMenuBar:shortcutAddFile",
        &[H::Racs],
        P::FajlHozzaadasa,
    ),
    sor(
        "PicasaMenuBar:shortcutDeleteFromDisk",
        &[H::Racs],
        P::LemezrolTorles,
    ),
    sor(
        "PicasaMenuBar:shortcutImportFrom",
        &[H::Racs],
        P::Importalas,
    ),
    sor(
        "PicasaMenuBar:shortcutLocateOnDisk",
        &[H::Racs, H::Nezo],
        P::FajlLemezenKeresese,
    ),
    sor(
        "PicasaMenuBar:shortcutNewAlbum",
        &[H::Racs, H::Nezo, H::Projektlap],
        P::UjAlbum,
    ),
    sor(
        "PicasaMenuBar:shortcutNormalThumbnails",
        &[H::Racs],
        P::NormalIndexkepek,
    ),
    eltero_sor(
        "PicasaMenuBar:shortcutPermanentDeleteFromDisk",
        &[H::Racs],
        P::VeglegesTorles,
        "shift-delete",
    ),
    sor(
        "PicasaMenuBar:shortcutPrint",
        &[H::Racs, H::Nezo],
        P::Nyomtatas,
    ),
    sor(
        "PicasaMenuBar:shortcutPrintContactSheet",
        &[H::Racs],
        P::IndexkepekNyomtatasa,
    ),
    sor(
        "PicasaMenuBar:shortcutSmallThumbnails",
        &[H::Racs],
        P::KisIndexkepek,
    ),
    sor(
        "DocumentTabStrip:closeTabOnCtrlW",
        &[H::Projektlap],
        P::ProjektlapBezarasa,
    ),
    sor(
        "DocumentTabStrip:closeTabOnEscape",
        &[H::Projektlap],
        P::ProjektlapBezarasa,
    ),
    sor(
        "DocumentTabStrip:nextTabOnCtrlRight",
        &[H::KonyvtarLappal, H::Projektlap],
        P::ProjektlapKovetkezo,
    ),
    sor(
        "DocumentTabStrip:nextTabOnCtrlTab",
        &[H::KonyvtarLappal, H::Projektlap],
        P::ProjektlapKovetkezo,
    ),
    sor(
        "DocumentTabStrip:previousTabOnCtrlLeft",
        &[H::KonyvtarLappal, H::Projektlap],
        P::ProjektlapElozo,
    ),
    sor(
        "DocumentTabStrip:previousTabOnCtrlShiftTab",
        &[H::KonyvtarLappal, H::Projektlap],
        P::ProjektlapElozo,
    ),
    sor(
        "PhotoViewerEditWorkflow:toggleEditorDrawerShortcut",
        &[H::Nezo],
        P::BalFiokValtas,
    ),
    sor(
        "TrayBar:trayKeepSelectionShortcut",
        &[H::Racs, H::Talca],
        P::KijelolesMegtartasa,
    ),
];

fn allapot(hely: H) -> Allapot {
    match hely {
        H::Racs => racs(),
        H::Nezo => nezo(),
        H::KonyvtarLappal => Allapot {
            van_nyitott_projektlap: true,
            ..racs()
        },
        H::Projektlap => projektlap(),
        H::Talca => Allapot {
            felulet: Felulet::Talka,
            talcaban_van_kijeloles: true,
            ..racs()
        },
    }
}

/// A modellhez tartozó leltársorok `(azonosító, billentyű)` párjai.
fn leltar_sorai() -> Vec<(&'static str, &'static str)> {
    FUNKCIOLELTAR
        .lines()
        .filter_map(|sor| sor.strip_prefix("shortcut:"))
        .filter(|sor| {
            sor.split(':')
                .next()
                .is_some_and(|fajl| MODELL_FORRASOK.contains(&fajl))
        })
        .filter_map(|sor| {
            let mut cellak = sor.split(',');
            let azonosito = cellak.next()?;
            let billentyu = cellak.nth(2)?.split(" (").next()?;
            Some((azonosito, billentyu))
        })
        .collect()
}

#[test]
fn a_modell_forrasainak_minden_leltarsora_elvarast_kap() {
    let leltarbol: BTreeSet<&str> = leltar_sorai()
        .iter()
        .map(|(azonosito, _)| *azonosito)
        .collect();
    let vartbol: BTreeSet<&str> = ELVARASOK.iter().map(|sor| sor.azonosito).collect();
    assert_eq!(leltar_sorai().len(), 57);
    assert_eq!(ELVARASOK.len(), vartbol.len(), "ismétlődő elvárás");
    assert_eq!(leltarbol, vartbol);
}

#[test]
fn a_leltar_minden_sora_a_sajat_feluleten_a_sajat_parancsara_oldodik_fel() {
    for (azonosito, billentyu) in leltar_sorai() {
        let elvaras = ELVARASOK.iter().find(|sor| sor.azonosito == azonosito);
        assert!(elvaras.is_some(), "nincs elvárás: {azonosito}");
        let Some(sor) = elvaras else { continue };
        assert!(!sor.helyek.is_empty(), "{azonosito}");
        for hely in sor.helyek {
            let kapott = parancs(billentyu, allapot(*hely));
            if let Some(elteres) = picasapy_elteres_helyen(azonosito, *hely, sor) {
                assert!(
                    rogzitett_elteres(elteres, billentyu),
                    "{azonosito}: {elteres}"
                );
                assert_eq!(
                    kapott,
                    None,
                    "spec 3.3 és 5: PicasaPy-only kötés maradjon ki: {azonosito} ({billentyu}) {hely:?}"
                );
            } else {
                assert_eq!(
                    kapott,
                    Some(sor.parancs),
                    "{azonosito} ({billentyu}) {hely:?}"
                );
            }
        }
    }
}

/// A leltársor `enabled` kapujából következő tiltás.
#[derive(Debug, Clone, Copy)]
enum K {
    /// `!slideshowRunning`.
    Vetites,
    /// Csak a nézői ág nézi a vetítést (`nezoiEffektBillentyuEngedelyezve`).
    NezobenVetites,
    /// A kapu a nézőt kizárja (`!viewerOpen`, `!editorActive`).
    NemNezoben,
    /// A kapu csak a nézőben enged (`viewer.visible`).
    NemRacsban,
    /// `libraryActive`.
    Projektlapon,
    /// Kijelölés, fotóművelet vagy aktuális kép kell.
    Celkep,
    /// Mentetlen szerkesztés kell.
    Mentetlen,
    /// `vagolapBeillesztesEngedelyezett`.
    Beillesztes,
    /// Nem üres `currentFolder`.
    Mappa,
    /// `hasProjectTabs`.
    NyitottLap,
    /// `!libraryActive`.
    KonyvtarAktiv,
    /// A QML a nézőben tilt, a modell a megnevezett tétel szerint mégis feloldja.
    NezobenElter(&'static str),
    /// A QML a nézőben is él, a modell a megnevezett tétel szerint nem oldja fel.
    NezobenHianyzik(&'static str),
}

const LELTAR_KAPUK: &[(&str, &[K])] = &[
    (
        "MainKeyboardShortcuts:batchBwShortcut",
        &[K::NezobenVetites],
    ),
    (
        "MainKeyboardShortcuts:batchEnhanceShortcut",
        &[K::NezobenVetites],
    ),
    (
        "MainKeyboardShortcuts:clearSimilarShortcut",
        &[K::NemNezoben],
    ),
    ("MainKeyboardShortcuts:ctrl-5", &[K::NemNezoben, K::Vetites]),
    ("MainKeyboardShortcuts:dupeSearchShortcut", &[K::NemNezoben]),
    ("MainKeyboardShortcuts:editViewShortcut", &[K::NemNezoben]),
    ("MainKeyboardShortcuts:emailShortcut", &[K::Celkep]),
    (
        "MainKeyboardShortcuts:findSimilarShortcut",
        &[K::NemNezoben],
    ),
    ("MainKeyboardShortcuts:flipHorizontalShortcut", &[]),
    ("MainKeyboardShortcuts:flipVerticalShortcut", &[]),
    ("MainKeyboardShortcuts:helpContextShortcut", &[]),
    ("MainKeyboardShortcuts:helpShortcut", &[]),
    ("MainKeyboardShortcuts:openInEditorShortcut", &[K::Celkep]),
    (
        "MainKeyboardShortcuts:placesPanelShortcut",
        &[K::NemNezoben, K::Vetites],
    ),
    (
        "MainKeyboardShortcuts:refreshCurrentFolderShortcut",
        &[K::NemNezoben, K::Projektlapon, K::Mappa],
    ),
    (
        "MainKeyboardShortcuts:searchF3Shortcut",
        &[K::NemNezoben, K::Vetites],
    ),
    ("MainKeyboardShortcuts:searchShortcut", &[K::NemNezoben]),
    (
        "MainKeyboardShortcuts:shortcutClearSelection",
        &[K::NemNezoben],
    ),
    ("MainKeyboardShortcuts:shortcutCopyFiles", &[K::Celkep]),
    (
        "MainKeyboardShortcuts:shortcutCutFiles",
        &[K::NemNezoben, K::Celkep],
    ),
    (
        "MainKeyboardShortcuts:shortcutDeleteFromDiskGrid",
        &[K::Celkep],
    ),
    (
        "MainKeyboardShortcuts:shortcutDeleteFromDiskViewer",
        &[K::Celkep],
    ),
    (
        "MainKeyboardShortcuts:shortcutExportSelection",
        &[K::NezobenElter("nezo-export")],
    ),
    (
        "MainKeyboardShortcuts:shortcutInvertSelection",
        &[K::NemNezoben],
    ),
    (
        "MainKeyboardShortcuts:shortcutPasteFiles",
        &[K::NemNezoben, K::Beillesztes],
    ),
    (
        "MainKeyboardShortcuts:shortcutPermanentDeleteViewer",
        &[K::Celkep],
    ),
    (
        "MainKeyboardShortcuts:shortcutPropertiesPanel",
        &[K::NezobenElter("alt-enter")],
    ),
    ("MainKeyboardShortcuts:shortcutRename", &[K::Vetites]),
    ("MainKeyboardShortcuts:shortcutRotateLeft", &[K::Vetites]),
    ("MainKeyboardShortcuts:shortcutRotateRight", &[K::Vetites]),
    ("MainKeyboardShortcuts:shortcutSave", &[K::Mentetlen]),
    ("MainKeyboardShortcuts:shortcutSelectAll", &[K::NemNezoben]),
    ("MainKeyboardShortcuts:shortcutSlideshow", &[]),
    ("MainKeyboardShortcuts:shortcutTagsPanel", &[K::NemNezoben]),
    (
        "MainKeyboardShortcuts:starToggleCtrl8Shortcut",
        &[K::NemNezoben, K::Vetites],
    ),
    ("MainKeyboardShortcuts:starToggleShortcut", &[K::Vetites]),
    (
        "MainKeyboardShortcuts:tagsPanelAltShortcut",
        &[K::NemNezoben],
    ),
    (
        "MainKeyboardShortcuts:toggleRightDrawerShortcut",
        &[K::NemNezoben],
    ),
    (
        "MainKeyboardShortcuts:viewerFullscreenShortcut",
        &[K::Vetites],
    ),
    ("PicasaMenuBar:shortcutAddFile", &[K::NemNezoben]),
    (
        "PicasaMenuBar:shortcutDeleteFromDisk",
        &[K::NezobenHianyzik("nezo-delete"), K::Celkep],
    ),
    ("PicasaMenuBar:shortcutImportFrom", &[K::NemNezoben]),
    ("PicasaMenuBar:shortcutLocateOnDisk", &[K::Celkep]),
    ("PicasaMenuBar:shortcutNewAlbum", &[]),
    ("PicasaMenuBar:shortcutNormalThumbnails", &[K::NemNezoben]),
    (
        "PicasaMenuBar:shortcutPermanentDeleteFromDisk",
        &[K::Celkep],
    ),
    ("PicasaMenuBar:shortcutPrint", &[K::Celkep]),
    (
        "PicasaMenuBar:shortcutPrintContactSheet",
        &[K::NezobenHianyzik("ctrl-shift-p")],
    ),
    ("PicasaMenuBar:shortcutSmallThumbnails", &[K::NemNezoben]),
    (
        "DocumentTabStrip:closeTabOnCtrlW",
        &[K::NyitottLap, K::KonyvtarAktiv],
    ),
    (
        "DocumentTabStrip:closeTabOnEscape",
        &[K::NyitottLap, K::KonyvtarAktiv],
    ),
    ("DocumentTabStrip:nextTabOnCtrlRight", &[K::NyitottLap]),
    ("DocumentTabStrip:nextTabOnCtrlTab", &[K::NyitottLap]),
    ("DocumentTabStrip:previousTabOnCtrlLeft", &[K::NyitottLap]),
    (
        "DocumentTabStrip:previousTabOnCtrlShiftTab",
        &[K::NyitottLap],
    ),
    (
        "PhotoViewerEditWorkflow:toggleEditorDrawerShortcut",
        &[K::NemRacsban],
    ),
    (
        "TrayBar:trayKeepSelectionShortcut",
        &[K::NemNezoben, K::Celkep],
    ),
];

/// Azok az állapotok, amelyekben a kapu szerint a sor parancsa nem jöhet.
fn tilto_allapotok(kapu: K, helyek: &[H]) -> Vec<Allapot> {
    let modositva = |modosit: fn(Allapot) -> Allapot| -> Vec<Allapot> {
        helyek.iter().map(|hely| modosit(allapot(*hely))).collect()
    };
    match kapu {
        K::Vetites => modositva(|a| Allapot {
            diavetites_fut: true,
            ..a
        }),
        K::NezobenVetites => vec![Allapot {
            diavetites_fut: true,
            ..nezo()
        }],
        K::NemNezoben => vec![nezo()],
        K::NemRacsban => vec![racs()],
        K::Projektlapon => vec![projektlap()],
        K::Celkep => modositva(|a| Allapot {
            kijelolt_sorok: 0,
            nezoben_aktualis_kep: false,
            talcaban_van_kijeloles: false,
            ..a
        }),
        K::Mentetlen => modositva(|a| Allapot {
            mentetlen_szerkesztes_a_celban: false,
            ..a
        }),
        K::Beillesztes => modositva(|a| Allapot {
            beillesztes_engedelyezett: false,
            ..a
        }),
        K::Mappa => modositva(|a| Allapot {
            aktualis_mappa_utvonala_nem_ures: false,
            ..a
        }),
        K::NyitottLap => modositva(|a| Allapot {
            van_nyitott_projektlap: false,
            ..a
        }),
        K::KonyvtarAktiv => modositva(|a| Allapot {
            aktiv_konyvtari_mappa: true,
            ..a
        }),
        K::NezobenElter(_) | K::NezobenHianyzik(_) => Vec::new(),
    }
}

/// Igaz, ha a megnevezett tétel a billentyűt felsorolja.
fn rogzitett_elteres(azonosito: &str, billentyu: &str) -> bool {
    let kanonikus = billentyu.replace("Return", "Enter");
    PICASAPY_ELTERESEK.iter().any(|elteres| {
        elteres.azonosito == azonosito && elteres.billentyu.split(", ").any(|b| b == kanonikus)
    })
}

fn picasapy_elteres_helyen(azonosito: &str, hely: H, sor: &LeltarElvaras) -> Option<&'static str> {
    sor.picasapy_elteres.or_else(|| {
        matches!(
            (azonosito, hely),
            ("TrayBar:trayKeepSelectionShortcut", H::Racs)
        )
        .then_some("talca-felulet")
    })
}

#[test]
fn a_leltar_sorai_a_sajat_qml_kapujuk_tiltasaban_nem_oldodnak_fel() {
    let kapukbol: BTreeSet<&str> = LELTAR_KAPUK.iter().map(|(a, _)| *a).collect();
    let vartbol: BTreeSet<&str> = ELVARASOK.iter().map(|sor| sor.azonosito).collect();
    assert_eq!(LELTAR_KAPUK.len(), kapukbol.len(), "ismétlődő kapu");
    assert_eq!(kapukbol, vartbol);
    for (azonosito, billentyu) in leltar_sorai() {
        let Some(sor) = ELVARASOK.iter().find(|sor| sor.azonosito == azonosito) else {
            continue;
        };
        let kapuk = LELTAR_KAPUK
            .iter()
            .filter(|(a, _)| *a == azonosito)
            .flat_map(|(_, kapuk)| kapuk.iter().copied());
        for kapu in kapuk {
            for hely in sor.helyek {
                if let Some(elteres) = picasapy_elteres_helyen(azonosito, *hely, sor) {
                    assert!(
                        rogzitett_elteres(elteres, billentyu),
                        "{azonosito}: {elteres}"
                    );
                    continue;
                }
                for tiltott in tilto_allapotok(kapu, &[*hely]) {
                    assert_ne!(
                        parancs(billentyu, tiltott),
                        Some(sor.parancs),
                        "{azonosito} ({billentyu}) {kapu:?} {tiltott:?}"
                    );
                }
            }
            match kapu {
                K::NezobenElter(id) => {
                    assert!(rogzitett_elteres(id, billentyu), "{azonosito}: {id}");
                    assert_eq!(
                        parancs(billentyu, nezo()),
                        Some(sor.parancs),
                        "{azonosito}: {id}"
                    );
                }
                K::NezobenHianyzik(id) => {
                    assert!(rogzitett_elteres(id, billentyu), "{azonosito}: {id}");
                    assert_eq!(parancs(billentyu, nezo()), None, "{azonosito}: {id}");
                }
                _ => {}
            }
        }
    }
}

/// A leltár minden modellbeli `Shortcut`-ja tilt szövegmezőben; az egyetlen kivétel a
/// `Ctrl+9`, ahol a modell a `ctrl-9` tétel szerint tilt, a QML nem.
#[test]
fn a_leltar_sorai_szovegmezoben_nem_oldodnak_fel() {
    for (azonosito, billentyu) in leltar_sorai() {
        let Some(sor) = ELVARASOK.iter().find(|sor| sor.azonosito == azonosito) else {
            continue;
        };
        for hely in sor.helyek {
            let mezoben = Allapot {
                szovegmezo_fokuszban: true,
                ..allapot(*hely)
            };
            assert_eq!(parancs(billentyu, mezoben), None, "{azonosito} {hely:?}");
        }
    }
}
