//! A menüsor és a kötéstábla összevetése. A parancsszámok a spec 3.3 szakaszának
//! rekordtáblájából jönnek, nem a `KOTESEK` táblából.

use std::collections::BTreeSet;

use super::tesztek::{nezo, parancs, racs};
use super::{felold, Allapot, Hatokor, ParancsAzonosito, KOTESEK};
use crate::{helyimenu, menusor};

const SPEC: &str = include_str!("../../../docs/specs/picasa-gyorsbillentyuk.md");

/// A menümodell tételazonosítója és a spec 3.3 rekordcíme.
const MENU_REKORDOK: &[(&str, &str)] = &[
    ("menuFileNewAlbum", "0xd6d960"),
    ("menuFileAddFile", "0xd6d99c"),
    ("menuFileImportFrom", "0xd6d9b0"),
    ("menuFileOpenInEditor", "0xd6d9ec"),
    ("menuFileRename", "0xd6da28"),
    ("menuFileSave", "0xd6da50"),
    ("menuFileExport", "0xd6dab4"),
    ("menuFileLocate", "0xd6dadc"),
    ("menuFileDelete", "0xd6daf0"),
    ("menuFilePrint", "0xd6db18"),
    ("menuFileEmail", "0xd6db2c"),
    ("menuEditCut", "0xd6db80"),
    ("menuEditCopy", "0xd6db94"),
    ("menuEditPaste", "0xd6dba8"),
    ("select-all", "0xd6dc48"),
    ("menuEditInvertSelection", "0xd6dc70"),
    ("c-lear-selection", "0xd6dc84"),
    ("menuViewSmallThumbnails", "0xd6dfb4"),
    ("menuViewNormalThumbnails", "0xd6dfc8"),
    ("menuViewEditView", "0xd6dfdc"),
    ("menuViewTags", "0xd6e018"),
    ("menuViewSlideshow", "0xd6e07c"),
    ("menuViewTimeline", "0xd6e090"),
    ("menuFolderSlideshow", "0xd6e1d4"),
    ("menuFolderPrintContactSheet", "0xd6e274"),
    ("menuFolderLocate", "0xd6e2b0"),
    ("menuBatchRename", "0xd6e318"),
    ("menuPictureViewAndEdit", "0xd6e498"),
    ("menuPictureProperties", "0xd6e560"),
    ("menuHelpContents", "0xd6e9b8"),
];

/// A menüsávban billentyű nélküli két rekord (Kép, Forgatás jobbra és balra): a PicasaPy Kép
/// menüjében nincs felső szintű forgatás-tétel, a billentyűt a kép és a néző helyi menüje írja ki.
const HELYIMENU_REKORDOK: &[(&str, &str)] = &[
    ("contextMenuRotateRight", "0xd6e340"),
    ("viewerMenuRotateRight", "0xd6e340"),
    ("contextMenuRotateLeft", "0xd6e354"),
    ("viewerMenuRotateLeft", "0xd6e354"),
];

/// A menüsáv rácsban feloldott tételei a spec rekordja szerint.
const RACSBAN_VART: &[(&str, ParancsAzonosito)] = {
    use ParancsAzonosito as P;
    &[
        ("menuFileNewAlbum", P::UjAlbum),
        ("menuFileAddFile", P::FajlHozzaadasa),
        ("menuFileImportFrom", P::Importalas),
        ("menuFileOpenInEditor", P::FajlSzerkesztobenMegnyitasa),
        ("menuFileRename", P::Atnevezes),
        ("menuFileSave", P::Mentes),
        ("menuFileExport", P::KepExportalasa),
        ("menuFileLocate", P::FajlLemezenKeresese),
        ("menuFileDelete", P::LemezrolTorles),
        ("menuFilePrint", P::Nyomtatas),
        ("menuFileEmail", P::Email),
        ("menuEditCut", P::Kivagas),
        ("menuEditCopy", P::Masolas),
        ("menuEditPaste", P::Beillesztes),
        ("select-all", P::OsszesKijelolese),
        ("menuEditInvertSelection", P::KijelolesMegforditasa),
        ("c-lear-selection", P::KijelolesTorlese),
        ("menuViewSmallThumbnails", P::KisIndexkepek),
        ("menuViewNormalThumbnails", P::NormalIndexkepek),
        ("menuViewEditView", P::SzerkesztesiNezet),
        ("menuViewTags", P::CimkekPanel),
        ("menuViewSlideshow", P::Diavetites),
        ("menuViewTimeline", P::Idorend),
        ("menuFolderSlideshow", P::Diavetites),
        ("menuFolderPrintContactSheet", P::IndexkepekNyomtatasa),
        ("menuFolderLocate", P::FajlLemezenKeresese),
        ("menuBatchRename", P::Atnevezes),
        // Spec 10.3 (`0x005e624f`, `thumbui/fullview`): a `Ctrl+3`-ra a Nézet menü rekordja felel.
        ("menuPictureViewAndEdit", P::SzerkesztesiNezet),
        ("menuPictureProperties", P::Tulajdonsagok),
        ("menuHelpContents", P::Sugo),
    ]
};

#[derive(Debug, Clone, Copy)]
struct SpecRekord {
    rekord: &'static str,
    billentyu: &'static str,
    cmd: &'static str,
}

fn spec_rekordok() -> Vec<SpecRekord> {
    SPEC.lines()
        .skip_while(|sor| !sor.starts_with("### 3.3"))
        .skip(1)
        .take_while(|sor| !sor.starts_with("### "))
        .filter(|sor| sor.starts_with("| `0xd6"))
        .filter_map(|sor| {
            let cellak: Vec<&'static str> = sor
                .split('|')
                .map(|cella| cella.trim().trim_matches('`'))
                .collect();
            match cellak.as_slice() {
                [_, rekord, _, _, billentyu, cmd, _] => Some(SpecRekord {
                    rekord,
                    billentyu,
                    cmd,
                }),
                _ => None,
            }
        })
        .collect()
}

/// A spec `cmd` száma és a modell parancsa. A `0x9c9a` itt a lemezmappabeli jelentés; a
/// `0x9c6d` a `0x9c9f` ágára fut (`paritas-ellenorzes.md`, `0x005cbbd1`).
fn cmd_parancsa(cmd: &str) -> Option<ParancsAzonosito> {
    use ParancsAzonosito as P;
    Some(match cmd {
        "0x9d67" => P::UjAlbum,
        "0xe101" => P::FajlHozzaadasa,
        "0x9c91" => P::Importalas,
        "0x9c9b" => P::FajlSzerkesztobenMegnyitasa,
        "0x9d4f" => P::Atnevezes,
        "0xe103" => P::Mentes,
        "0x9c81" => P::KepExportalasa,
        "0x9c99" => P::FajlLemezenKeresese,
        "0x9c9a" => P::LemezrolTorles,
        "0xe107" => P::Nyomtatas,
        "0x9c97" => P::Email,
        "0x9d39" => P::Kivagas,
        "0x9d3b" => P::Masolas,
        "0x9d3c" => P::Beillesztes,
        "0x9ca2" => P::ForgatasJobbra,
        "0x9ca3" => P::ForgatasBalra,
        "0x9cb8" => P::OsszesKijelolese,
        "0x9c47" => P::KijelolesMegforditasa,
        "0x9c90" => P::KijelolesTorlese,
        "0x9c9d" => P::KisIndexkepek,
        "0x9c9c" => P::NormalIndexkepek,
        "0x9c8f" => P::SzerkesztesiNezet,
        "0x9d2c" => P::CimkekPanel,
        "0x9c9f" | "0x9c6d" => P::Diavetites,
        "0x9ccc" => P::Idorend,
        "0x9cd0" => P::IndexkepekNyomtatasa,
        "0x9cba" => P::MappaLemezenKeresese,
        // A 3.3 két külön parancsrekordot ír azonos billentyűhöz.
        "0x9ca0" => P::KepNezeteSzerkesztese,
        "0x9ca8" => P::Tulajdonsagok,
        "0x9cac" => P::Sugo,
        _ => return None,
    })
}

/// Az az állapot, amelyben a menütétel a saját parancsát jelenti. Az alap a rács lemezmappában,
/// egy kijelölt képpel; a mappakeresés kijelölés nélkül áll. A két Ctrl+3 rekord a rácshoz
/// tartozik; billentyűleütéskor a korábban felsorolt Nézet-menü parancsa az elsődleges.
fn tetel_allapota(azonosito: &str) -> Allapot {
    match azonosito {
        "menuFolderLocate" => Allapot {
            kijelolt_sorok: 0,
            ..racs()
        },
        _ => racs(),
    }
}

fn billentyus_menutetelek() -> Vec<&'static menusor::Tetel> {
    menusor::bejar()
        .into_iter()
        .map(|hely| hely.tetel)
        .filter(|tetel| !tetel.gyorsbillentyu.is_empty())
        .collect()
}

/// Az az állapot, amelyben a spec rekordja a saját parancsát jelenti.
fn rekord_allapota(cim: &str) -> Allapot {
    MENU_REKORDOK
        .iter()
        .find(|(_, rekord)| *rekord == cim)
        .map_or_else(racs, |(tetel, _)| tetel_allapota(tetel))
}

#[test]
fn a_spec_rekordtablaja_es_a_menutetelek_megfeleltethetok() {
    let rekordok = spec_rekordok();
    assert_eq!(rekordok.len(), 32);

    let arva: Vec<&str> = rekordok
        .iter()
        .map(|rekord| rekord.rekord)
        .filter(|rekord| {
            !MENU_REKORDOK
                .iter()
                .chain(HELYIMENU_REKORDOK)
                .any(|(_, cim)| cim == rekord)
        })
        .collect();
    assert_eq!(arva, Vec::<&str>::new(), "tétel nélküli rekord");

    let menubol: BTreeSet<&str> = billentyus_menutetelek()
        .iter()
        .map(|tetel| tetel.azonosito)
        .collect();
    let megfeleltetett: BTreeSet<&str> = MENU_REKORDOK.iter().map(|(tetel, _)| *tetel).collect();
    assert_eq!(menubol, megfeleltetett);
}

/// A billentyűfeloldást a `felold` útvonalon ellenőrzi; a Kép-menürekord rács-hatókörét külön
/// teszt őrzi.
#[test]
fn minden_spec_rekord_billentyuje_a_spec_szerinti_elsodleges_parancsra_oldodik_fel() {
    for rekord in spec_rekordok() {
        let vart = cmd_parancsa(rekord.cmd);
        assert!(vart.is_some(), "ismeretlen cmd: {}", rekord.cmd);
        let allapot = rekord_allapota(rekord.rekord);
        let billentyure = if rekord.cmd == "0x9ca0" {
            Some(ParancsAzonosito::SzerkesztesiNezet)
        } else {
            vart
        };
        assert_eq!(
            parancs(rekord.billentyu, allapot),
            billentyure,
            "feloldási eltérés: {} ({})",
            rekord.rekord,
            rekord.billentyu
        );
    }
}

#[test]
fn a_forgatas_helyi_menu_tetelei_a_spec_parancsara_oldodnek_fel() {
    let rekordok = spec_rekordok();
    for (tetel, cim) in HELYIMENU_REKORDOK {
        let rekord = rekordok.iter().find(|rekord| rekord.rekord == *cim);
        assert!(rekord.is_some(), "nincs spec-rekord: {cim}");
        let Some(rekord) = rekord else { continue };
        assert_eq!(
            helyimenu::keres(tetel).map(|hely| hely.tetel.gyorsbillentyu),
            Some(rekord.billentyu),
            "{tetel}"
        );
        let allapot = if tetel.starts_with("viewer") {
            nezo()
        } else {
            racs()
        };
        assert_eq!(
            parancs(rekord.billentyu, allapot),
            cmd_parancsa(rekord.cmd),
            "{tetel}"
        );
    }
}

#[test]
fn minden_menutetel_billentyuje_a_spec_szerinti_elso_parancsra_oldodik_fel() {
    let rekordok = spec_rekordok();
    let mut vizsgalt = 0_usize;
    for tetel in billentyus_menutetelek() {
        let azonosito = tetel.azonosito;
        let rekord = MENU_REKORDOK
            .iter()
            .find(|(menu, _)| *menu == azonosito)
            .and_then(|(_, cim)| rekordok.iter().find(|rekord| rekord.rekord == *cim));
        assert!(rekord.is_some(), "nincs spec-rekord: {azonosito}");
        let Some(rekord) = rekord else { continue };
        assert_eq!(tetel.gyorsbillentyu, rekord.billentyu, "{azonosito}");

        let vart = cmd_parancsa(rekord.cmd);
        assert!(vart.is_some(), "ismeretlen cmd: {}", rekord.cmd);
        let feloldott_vart = if azonosito == "menuPictureViewAndEdit" {
            // A spec 10.3 Ctrl+3 ága a korábbi Nézet-menürekordot hajtja végre.
            Some(ParancsAzonosito::SzerkesztesiNezet)
        } else {
            vart
        };
        let allapot = tetel_allapota(azonosito);
        let kotes = felold(tetel.gyorsbillentyu, allapot);
        assert_eq!(
            kotes.map(|kotes| kotes.parancsazonosito),
            feloldott_vart,
            "feloldási eltérés: {azonosito}"
        );
        if azonosito != "menuPictureViewAndEdit" {
            assert!(
                kotes.is_some_and(|kotes| kotes.menutetelek.contains(&azonosito)),
                "a feloldott kötés nem ismeri a tételt: {azonosito}"
            );
        }
        vizsgalt += 1;
    }
    assert_eq!(vizsgalt, MENU_REKORDOK.len());
}

#[test]
fn a_menu_minden_billentyuje_egyertelmu_a_racsban() {
    let menubol: BTreeSet<&str> = billentyus_menutetelek()
        .iter()
        .map(|tetel| tetel.azonosito)
        .collect();
    let tablabol: BTreeSet<&str> = RACSBAN_VART.iter().map(|(tetel, _)| *tetel).collect();
    assert_eq!(menubol, tablabol);
    assert_eq!(RACSBAN_VART.len(), tablabol.len(), "ismétlődő tétel");

    for tetel in billentyus_menutetelek() {
        let vart = RACSBAN_VART
            .iter()
            .find(|(azonosito, _)| *azonosito == tetel.azonosito)
            .map(|(_, parancsazonosito)| *parancsazonosito);
        assert_eq!(
            parancs(tetel.gyorsbillentyu, racs()),
            vart,
            "{} ({})",
            tetel.azonosito,
            tetel.gyorsbillentyu
        );
    }
}

#[test]
fn a_kep_menu_ctrl3_kotese_a_konyvtari_racsra_mutat() {
    let tetel = menusor::keres("menuPictureViewAndEdit");
    assert_eq!(tetel.map(|tetel| tetel.gyorsbillentyu), Some("Ctrl+3"));
    let kotes = KOTESEK.iter().find(|kotes| {
        kotes.billentyu == "Ctrl+3"
            && kotes.parancsazonosito == ParancsAzonosito::KepNezeteSzerkesztese
    });
    assert_eq!(kotes.map(|kotes| kotes.hatokor), Some(Hatokor::Racs));
    assert_eq!(
        felold("Ctrl+3", racs()).map(|kotes| kotes.parancsazonosito),
        Some(ParancsAzonosito::SzerkesztesiNezet),
        "a korábbi Nézet-menürekord az elsődleges billentyűművelet"
    );
    assert_eq!(parancs("Ctrl+3", nezo()), None);
}

#[test]
fn a_kotesek_menutetel_hivatkozasai_a_menusorra_mutatnak() {
    let mut hivatkozott = BTreeSet::new();
    for kotes in KOTESEK {
        for azonosito in kotes.menutetelek {
            let tetel = menusor::keres(azonosito);
            assert_eq!(
                tetel.map(|tetel| tetel.gyorsbillentyu),
                Some(kotes.billentyu),
                "{azonosito}"
            );
            hivatkozott.insert(*azonosito);
        }
    }
    let menubol: BTreeSet<&str> = billentyus_menutetelek()
        .iter()
        .map(|tetel| tetel.azonosito)
        .collect();
    assert_eq!(hivatkozott, menubol);
}
