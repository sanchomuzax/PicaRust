//! A menüsor bekötésének tesztjei: a billentyűnevek, a parancsok és a valódi egér- és
//! billentyűeseményekkel hajtott felület. A felület sorai a `megjelent` jelzéssel mondják el,
//! mit és hova rajzoltak ki; a tesztek ide kattintanak, és ezt vetik össze a modellel.
use slint::{platform::Key, ComponentHandle, Model, Rgb8Pixel, SharedString};
use std::collections::BTreeSet;

use super::*;
use crate::gyorsbill::KOTESEK;
use crate::menusor::{bejar, fomenuk, MUKODO_TETELEK};
use crate::{MenuAllapot, NezetMenuAllapot};

#[path = "betu_felulet_tesztek.rs"]
mod betu; // a beágyazott Open Sans szélességei ugyanezen a próbapadon (#419)
#[path = "diavetites_felulet_tesztek.rs"]
mod diavetites;
#[path = "menusor_gyorsbillentyu_tesztek.rs"]
mod gyorsbillentyu;
#[path = "helyimenu_felulet_tesztek.rs"]
mod helyi_menu; // a helyi menük tesztjei ugyanezen a próbapadon (#357)
#[path = "idorend_felulet_tesztek.rs"]
mod idorend;
#[path = "menusor_mappakezelo_tesztek.rs"]
mod mappakezelo;
#[path = "menusor_modell_tesztek.rs"]
mod modell;
#[path = "menusor_probapad_tesztek.rs"]
mod probapad;
#[path = "rejtett_kepek_felulet_tesztek.rs"]
mod rejtett_kepek;
#[path = "menusor_sajat_tesztek.rs"]
pub(crate) mod sajat;
#[path = "menusor_szin_tesztek.rs"]
mod szinkeres;
#[path = "szovegmenu_felulet_tesztek.rs"]
mod szovegmenu;
#[path = "megnyitas_ezzel_felulet_tesztek.rs"]
mod tarsitas; // a Társítás (Megnyitás ezzel) tesztjei (#332)
use probapad::{esemeny, Proba, Rajzolt, MAGAS, SZELES};

/// A feltételes tételek, amelyek a PicaRustban nem látszanak: nincs tesztüzem és nincs
/// további nyelv.
const REJTETT: [&str; 2] = ["menuHelpSendLog", "menuLanguageAdditionalChoices"];

// ---------------------------------------------------------------- modell és bekötés

#[test]
fn a_billentyuesemeny_a_kotestabla_nevet_adja() {
    let k = |key: Key| SharedString::from(key);
    let eset = |szoveg: SharedString, c: bool, s: bool, a: bool| billentyu_neve(&szoveg, c, s, a);
    assert_eq!(
        eset("a".into(), true, false, false).as_deref(),
        Some("Ctrl+A")
    );
    assert_eq!(
        eset("O".into(), true, true, false).as_deref(),
        Some("Ctrl+Shift+O")
    );
    assert_eq!(
        eset("1".into(), true, false, false).as_deref(),
        Some("Ctrl+1")
    );
    assert_eq!(eset(k(Key::F2), false, false, false).as_deref(), Some("F2"));
    assert_eq!(
        eset(k(Key::Return), false, false, true).as_deref(),
        Some("Alt+Enter")
    );
    assert_eq!(
        eset(k(Key::Backtab), true, true, false).as_deref(),
        Some("Ctrl+Shift+Tab")
    );
    assert_eq!(
        eset(k(Key::Home), false, true, false).as_deref(),
        Some("Shift+Home")
    );
    // AltGr (Ctrl+Alt) karaktert ír, nem parancs; a módosító maga sem az
    assert_eq!(eset("v".into(), true, false, true), None);
    assert_eq!(eset(k(Key::Control), true, false, false), None);
    assert_eq!(eset("".into(), false, false, false), None);
}

#[test]
fn a_kotestabla_minden_billentyuje_eloallithato() -> Result<(), String> {
    for kotes in KOTESEK {
        let (szoveg, ctrl, shift, alt) = esemeny(kotes.billentyu)?;
        assert_eq!(
            billentyu_neve(&szoveg, ctrl, shift, alt).as_deref(),
            Some(kotes.billentyu)
        );
    }
    Ok(())
}

#[test]
fn a_parancsos_tetelek_a_modell_mukodo_listaja() {
    let parancsos: Vec<&str> = bejar()
        .iter()
        .map(|hely| hely.tetel.azonosito)
        .filter(|azonosito| tetel_parancsa(azonosito).is_some())
        .collect();
    assert_eq!(parancsos, MUKODO_TETELEK);
}

#[test]
fn a_menuteteles_billentyu_ugyanazt_hivja_mint_a_menupont() {
    assert!(
        tetel_parancsa("select-all").is_some(),
        "a menüpontnak valós kijelölési parancsot kell adnia"
    );
    assert!(
        KOTESEK.iter().any(|kotes| {
            kotes.billentyu == "Ctrl+A"
                && kotes.menutetelek.contains(&"select-all")
                && billentyu_parancsa(kotes).is_some()
        }),
        "a Ctrl+A kötésnek valós kijelölési parancsot kell adnia"
    );
    for kotes in KOTESEK {
        for azonosito in kotes.menutetelek {
            let vart = match kotes.parancsazonosito {
                // albumban a „Törlés” pont billentyűje kivesz az albumból (#990)
                crate::gyorsbill::ParancsAzonosito::EltavolitasAlbumbol => {
                    Some(super::Parancs::AlbumbolKivetel)
                }
                crate::gyorsbill::ParancsAzonosito::EltavolitasEmberekAlbumbol => None,
                // a PicasaPy menüpontja csak nyit, az Alt+Enter be is zár (#905)
                crate::gyorsbill::ParancsAzonosito::Tulajdonsagok => {
                    Some(super::Parancs::Tulajdonsagok(true))
                }
                _ => tetel_parancsa(azonosito),
            };
            assert_eq!(
                billentyu_parancsa(kotes),
                vart,
                "{} / {azonosito}",
                kotes.billentyu
            );
        }
    }
}

#[test]
fn a_kijelolesi_mappamenupontok_ugyanazt_a_parancsot_hivjak_mint_a_szerkesztes_menu() {
    assert_eq!(
        tetel_parancsa("folderMenuSelectAll"),
        tetel_parancsa("select-all")
    );
    assert_eq!(
        tetel_parancsa("folderMenuClearSelection"),
        tetel_parancsa("c-lear-selection")
    );
    assert_eq!(
        tetel_parancsa("folderMenuInvertSelection"),
        tetel_parancsa("menuEditInvertSelection")
    );
    assert!(tetel_parancsa("folderMenuSelectAll").is_some());
    assert!(tetel_parancsa("folderMenuClearSelection").is_some());
    assert!(tetel_parancsa("folderMenuInvertSelection").is_some());
}

#[test]
fn a_menusor_lathato_felirataiban_nincs_picasapy() -> Result<(), String> {
    let proba = Proba::uj()?;
    let (cimek, panelek) = super::menuk(&super::ProgramAllapot::olvas(&proba.app));
    for cim in cimek {
        assert!(!cim.felirat.contains("PicasaPy"), "{}", cim.felirat);
    }
    for tetel in panelek.iter().flat_map(|panel| panel.tetelek.iter()) {
        assert!(!tetel.felirat.contains("PicasaPy"), "{}", tetel.felirat);
    }
    Ok(())
}

#[test]
fn a_nezet_tulajdonsag_pipaja_a_fiok_nyitott_allapotat_mutatja() -> Result<(), String> {
    let proba = Proba::uj()?;
    let tulajdonsag = proba.app.global::<crate::TulajdonsagAllapot>();
    tulajdonsag.set_nyitva(false);
    assert!(!super::pipa::pipalt(
        "menuViewProperties",
        &super::ProgramAllapot::olvas(&proba.app)
    ));

    tulajdonsag.set_nyitva(true);
    assert!(super::pipa::pipalt(
        "menuViewProperties",
        &super::ProgramAllapot::olvas(&proba.app)
    ));
    Ok(())
}

#[test]
fn csak_a_modellben_felsorolt_feltetetes_tetel_rejtett() {
    let felteteles: Vec<&str> = bejar()
        .iter()
        .filter(|h| !h.tetel.feltetel.is_empty())
        .map(|h| h.tetel.azonosito)
        .collect();
    assert_eq!(
        felteteles,
        ["menuLanguageAdditionalChoices", "menuHelpSendLog"],
        "új feltételes tétel: dönteni kell, látszik-e"
    );
}

#[test]
fn a_menu_legfeljebb_ket_szint_mely_almenut_tartalmaz() {
    // a felület három egymás melletti panelt tud: főmenü, almenü, al-almenü
    assert!(bejar().iter().all(|h| h.szint <= 3));
}

#[test]
fn a_fo_ag_bekoti_a_menusort() {
    assert!(include_str!("felulet_futtat.rs").contains("menusor_felulet::bekot(app)"));
}

/// A nyitott menüsor engedélyezett, nem almenü tételei és a pipáltak.
fn engedelyezett_es_pipalt(proba: &Proba) -> (BTreeSet<String>, BTreeSet<String>) {
    let panelek = proba.app.global::<MenuAllapot>().get_panelek();
    let tetelek = || {
        panelek
            .iter()
            .flat_map(|p| p.tetelek.iter().collect::<Vec<_>>())
            .filter(|t| !t.elvalaszto)
    };
    (
        tetelek()
            .filter(|t| !t.tiltott && t.almenu < 0)
            .map(|t| t.azonosito.to_string())
            .collect(),
        tetelek()
            .filter(|t| t.pipalt)
            .map(|t| t.azonosito.to_string())
            .collect(),
    )
}

fn halmaz(elemek: &[&str]) -> BTreeSet<String> {
    elemek.iter().map(|e| e.to_string()).collect()
}

fn szavak_halmaza(elemek: &str) -> BTreeSet<String> {
    elemek.split_whitespace().map(str::to_owned).collect()
}

/// A menüsor alapállapotban engedélyezett tételei: kép nélkül az Asztal és a Képek gyorsmappa
/// tiltott; a Mappakezelő a Nézőben szürke.
const MAPPANEZET_ELO: [&str; 11] = [
    "menuViewFlatFolderView",
    "menuViewTreeView",
    "menuViewSortByDate",
    "menuViewSortByRecent",
    "menuViewSortBySize",
    "menuViewSortByName",
    "menuViewSortReverse",
    "menuViewShortcutMyDocuments",
    "menuViewShortcutMyComputer",
    "menuViewAlbumThumbnails",
    "menuViewSimplifiedTreeView",
];

#[test]
fn a_tiltas_es_a_pipa_a_program_allapotat_koveti() -> Result<(), String> {
    let proba = Proba::uj()?;
    proba.menut_nyit(2)?;
    let (elo, pipalt) = engedelyezett_es_pipalt(&proba);
    let mut vart_elo = halmaz(&MAPPANEZET_ELO);
    vart_elo.extend(szavak_halmaza(concat!(
        "select-all select-starred menuEditInvertSelection menuFileExit menuFileImportFrom menuViewSlideshow ",
        "menuViewTimeline menuFolderSlideshow menuFileAddFolder menuFolderEditDescription ",
        "menuToolsFolderManager menuToolsAdjustTimestamp menuToolsDedup menuToolsDedupManager menuToolsSearchRed menuToolsSearchOrange ",
        "menuToolsSearchYellow menuToolsSearchGreen menuToolsSearchBlue ",
        "menuToolsSearchPurple menuToolsSearchBlack menuToolsOptions menuToolsImportFromPicasa ",
        "menuViewHidden menuViewProperties menuPictureProperties ",
        "menuViewThumbCaptionNone menuViewThumbCaptionFilename ",
        "menuViewThumbCaptionCaption menuViewThumbCaptionTags ",
        "menuViewThumbCaptionResolution menuViewSmallThumbnails menuViewNormalThumbnails ",
        "menuFolderLocate menuFolderSortByDate menuFolderSortByName menuFolderSortBySize ",
        "menuFolderSortByChanged menuFolderSortReverse refresh-thumbnails"
    )));
    // A PicasaPy az Új album sort sehol nem szürkíti: mappa nélkül az OK ad hibát (#602).
    vart_elo.insert("menuFileNewAlbum".to_string());
    assert_eq!(elo, vart_elo, "könyvtárban");
    assert_eq!(
        pipalt,
        halmaz(&[
            "menuViewLibraryView",
            "menuViewNormalThumbnails",
            "menuViewFlatFolderView",
            "menuViewSortByDate",
            "menuViewThumbCaptionNone",
            "menuViewThumbnailsOnly",
            "menuLanguageHungarian",
        ])
    );

    proba.app.set_nezo_nyitva(true);
    proba.menut_nyit(2)?;
    let (elo, pipalt) = engedelyezett_es_pipalt(&proba);
    vart_elo.remove("select-all");
    vart_elo.remove("menuEditInvertSelection");
    vart_elo.remove("menuViewTimeline");
    // a Mappakezelő két belépési pontja a Nézőben szürke, mint a PicasaPy-ban
    vart_elo.remove("menuFileAddFolder");
    vart_elo.remove("menuToolsFolderManager");
    vart_elo.insert("menuViewLibraryView".to_string());
    // a Nézőben a mutatott kép kereshető a lemezen és menthető másolatba
    vart_elo.extend(["menuFileLocate", "menuFileSaveAs", "menuFileSaveCopy"].map(String::from));
    // a Nézőben a látott kép exportálható, kijelölés nélkül is (#738)
    vart_elo.insert("menuFileExport".to_string());
    vart_elo.insert("menuFileDelete".to_string());
    // a Nézőben az Átnevezés mindkét tétele a mutatott képre él (#599)
    vart_elo.insert("menuFileRename".to_string());
    vart_elo.insert("menuBatchRename".to_string());
    assert_eq!(elo, vart_elo, "nézőben");
    assert_eq!(
        pipalt,
        halmaz(&[
            "menuViewLibraryView",
            "menuViewEditView",
            "menuViewFlatFolderView",
            "menuViewSortByDate",
            "menuViewThumbCaptionNone",
            "menuViewThumbnailsOnly",
            "menuLanguageHungarian",
        ])
    );
    assert!(!elo.contains("menuToolsFolderManager"));

    proba.menut_nyit(0)?;
    let (elo, _) = engedelyezett_es_pipalt(&proba);
    assert!(!elo.contains("menuFileAddFolder"));
    Ok(())
}

#[test]
fn az_ures_aktiv_mappaban_az_osszes_kijelolese_tiltott() -> Result<(), String> {
    let proba = Proba::uj()?;
    let mappak = proba.app.get_mappak();
    let mut aktiv = mappak.row_data(0).ok_or("hiányzik az aktív mappa")?;
    aktiv.db = 0;
    mappak.set_row_data(0, aktiv);
    proba.app.set_aktiv_mappa(0);

    let sorok = proba.menut_nyit(1)?;
    let select_all = proba.keresd(&sorok, "select-all")?;
    assert!(proba.tetel(select_all.panel, select_all.sor)?.tiltott);
    Ok(())
}

#[test]
fn a_belyegfelirat_menu_tetelei_a_parancsfeloldoba_kotottek() {
    for azonosito in [
        "menuViewThumbCaptionNone",
        "menuViewThumbCaptionFilename",
        "menuViewThumbCaptionCaption",
        "menuViewThumbCaptionResolution",
        "menuViewThumbCaptionTags",
    ] {
        assert!(
            tetel_parancsa(azonosito).is_some(),
            "a(z) {azonosito} feliratmódnak nincs menüparancsa"
        );
    }
}

#[test]
fn a_belyegfelirat_menu_pipaja_a_kivalasztott_modot_mutatja() -> Result<(), String> {
    let proba = Proba::uj()?;
    proba.app.set_belyegfelirat_mod("tags".into());
    proba.menut_nyit(2)?;
    let (_, pipalt) = engedelyezett_es_pipalt(&proba);

    assert!(pipalt.contains("menuViewThumbCaptionTags"));
    assert!(!pipalt.contains("menuViewThumbCaptionNone"));
    Ok(())
}

// ---------------------------------------------------------------- viselkedés

#[test]
fn a_kilepes_kattintasra_kilep() -> Result<(), String> {
    let proba = Proba::uj()?;
    let sorok = proba.menut_nyit(0)?;
    let kilepes = proba.keresd(&sorok, "menuFileExit")?;
    proba.sorra_kattint(&kilepes);
    assert_eq!(proba.kilepesek.get(), 1);
    assert_eq!(proba.nyitott(), -1, "a menü nyitva maradt");
    Ok(())
}

#[test]
fn a_konyvtarnezet_a_nezobol_visszavisz() -> Result<(), String> {
    let proba = Proba::uj()?;
    proba.app.set_nezo_nyitva(true);
    proba.rajz();
    let sorok = proba.menut_nyit(2)?;
    proba.sorra_kattint(&proba.keresd(&sorok, "menuViewLibraryView")?);
    assert_eq!(proba.visszak.get(), 1);
    assert!(!proba.app.get_nezo_nyitva());
    assert_eq!(proba.nyitott(), -1);
    assert_eq!(proba.kilepesek.get(), 0);
    Ok(())
}

/// Minden tiltott sorra és elválasztóra kattint, az almenükben is.
fn tiltottakra_kattint(proba: &Proba, sorok: &[Rajzolt], fomenu: i32) -> Result<usize, String> {
    let mut kattintott = 0;
    for sor in sorok {
        let tetel = proba.tetel(sor.panel, sor.sor)?;
        if tetel.almenu >= 0 || (!tetel.tiltott && !tetel.elvalaszto) {
            continue;
        }
        let elotte = proba.lenyomat();
        proba.sorra_kattint(sor);
        assert_eq!(proba.lenyomat(), elotte, "{}", tetel.felirat);
        assert_eq!(
            proba.nyitott(),
            fomenu,
            "a tiltott sor bezárta a menüt: {}",
            tetel.felirat
        );
        kattintott += 1;
    }
    let almenuk: Vec<Rajzolt> = sorok
        .iter()
        .filter(|s| proba.tetel(s.panel, s.sor).is_ok_and(|t| t.almenu >= 0))
        .cloned()
        .collect();
    for almenu in almenuk {
        let panel = proba.tetel(almenu.panel, almenu.sor)?.almenu;
        proba.al_almenut_bezar();
        proba.rajzoltak.borrow_mut().clear();
        proba.sorra_kattint(&almenu);
        assert_eq!(proba.nyitott(), fomenu, "az almenü bezárta a menüt");
        kattintott += tiltottakra_kattint(proba, &proba.panel_sorai(panel), fomenu)?;
    }
    Ok(kattintott)
}

#[test]
fn a_tiltott_tetelre_kattintas_semmit_nem_valtoztat() -> Result<(), String> {
    let proba = Proba::uj()?;
    let mut kattintott = 0;
    for sorszam in 0..fomenuk().len() {
        let sorok = proba.menut_nyit(sorszam)?;
        kattintott += tiltottakra_kattint(&proba, &sorok, sorszam as i32)?;
    }
    assert!(kattintott > 150, "kevés tiltott sor: {kattintott}");
    assert_eq!(proba.kilepesek.get(), 0);
    assert_eq!(proba.visszak.get(), 0);
    assert!(proba.nezet_valasztasok.borrow().is_empty());
    Ok(())
}

#[test]
fn esc_elobb_a_nyitott_menut_zarja_a_nezot_csak_utana() -> Result<(), String> {
    let proba = Proba::uj()?;
    proba.app.set_nezo_nyitva(true);
    proba.rajz();
    proba.menut_nyit(0)?;
    proba.billentyuzik("Esc")?;
    assert_eq!(proba.nyitott(), -1, "az Esc nem zárta a menüt");
    assert!(proba.app.get_nezo_nyitva(), "az Esc a nézőt is bezárta");
    assert_eq!(proba.visszak.get(), 0);

    proba.billentyuzik("Esc")?;
    assert!(!proba.app.get_nezo_nyitva());
    assert_eq!(proba.visszak.get(), 1);
    Ok(())
}

#[test]
fn ctrl_home_es_ctrl_end_a_konyvtar_elejere_es_az_utolso_mappahoz_visz() -> Result<(), String> {
    let proba = Proba::uj()?;
    proba.billentyuzik("Ctrl+End")?;
    proba.billentyuzik("Ctrl+Home")?;
    assert_eq!(*proba.konyvtar_szelek.borrow(), [true, false]);
    // csak görgetés: az oldalsáv sorára nem kattint (a fa gyökerét az becsukná)
    assert!(proba.mappa_valasztasok.borrow().is_empty());

    // nézőben a rács görgetése nem él
    proba.app.set_nezo_nyitva(true);
    proba.billentyuzik("Ctrl+End")?;
    assert_eq!(*proba.konyvtar_szelek.borrow(), [true, false]);
    Ok(())
}

#[test]
fn nyitott_menunel_a_billentyuparancs_nem_fut() -> Result<(), String> {
    let proba = Proba::uj()?;
    proba.menut_nyit(0)?;
    proba.billentyuzik("Ctrl+End")?;
    assert!(proba.konyvtar_szelek.borrow().is_empty());
    assert!(proba.mappa_valasztasok.borrow().is_empty());
    assert_eq!(proba.nyitott(), 0);
    Ok(())
}

#[test]
fn a_menun_kivuli_kattintas_zar_es_nem_jut_at() -> Result<(), String> {
    let proba = Proba::uj()?;
    proba.menut_nyit(7)?;
    // az oldalsáv első mappasora a Mappák fejléc alatt: nyitott menü mellett nem választ
    let (x, y) = (60.0, proba.app.get_mappafejlec_y() + 22.0 + 11.0);
    proba.kattint(x, y);
    assert_eq!(proba.nyitott(), -1);
    assert!(proba.mappa_valasztasok.borrow().is_empty());

    proba.kattint(x, y);
    assert_eq!(*proba.mappa_valasztasok.borrow(), [0]);
    Ok(())
}

#[test]
fn a_cimre_ujra_kattintva_a_menu_becsukodik() -> Result<(), String> {
    let proba = Proba::uj()?;
    proba.menut_nyit(1)?;
    proba.sorra_kattint(&proba.cimek[1].clone());
    assert_eq!(proba.nyitott(), -1);
    Ok(())
}

#[test]
fn nyitott_menunel_a_masik_cimre_mutatva_atvalt() -> Result<(), String> {
    let proba = Proba::uj()?;
    proba.menut_nyit(0)?;
    let nezet = proba.cimek[2].clone();
    proba.mutat(nezet.x + 10.0, nezet.y + 10.0);
    slint::platform::update_timers_and_animations();
    assert_eq!(proba.nyitott(), 2);

    // csukott menüsoron a mutató nem nyit
    proba.app.global::<MenuAllapot>().invoke_zarj();
    proba.mutat(500.0, 400.0);
    proba.mutat(nezet.x + 10.0, nezet.y + 10.0);
    slint::platform::update_timers_and_animations();
    assert_eq!(proba.nyitott(), -1);
    Ok(())
}

#[test]
fn az_almenu_lebegtetesre_kesleltetve_nyilik() -> Result<(), String> {
    let proba = Proba::uj()?;
    let sorok = proba.menut_nyit(2)?;
    let mappanezet = proba.keresd(&sorok, "menuViewFolderView")?;
    proba.mutat(mappanezet.x + 12.0, mappanezet.y + 10.0);
    slint::platform::update_timers_and_animations();
    assert_eq!(proba.app.global::<MenuAllapot>().get_al1(), -1);

    std::thread::sleep(std::time::Duration::from_millis(400));
    slint::platform::update_timers_and_animations();
    assert!(proba.app.global::<MenuAllapot>().get_al1() >= 0);
    Ok(())
}

#[test]
fn a_mappanezet_menupontjai_az_oldalsav_nezetmenujenek_muveletet_hivjak() -> Result<(), String> {
    let proba = Proba::uj()?;
    // itt mind a 13 tétel engedélyezett, az Asztal és a Képek gyorsmappa is
    proba.app.set_nezet_menu(NezetMenuAllapot {
        shortcut_desktop_aktiv: true,
        shortcut_mypics_aktiv: true,
        ..proba.app.get_nezet_menu()
    });
    let tetelek: Vec<&str> = MUKODO_TETELEK
        .iter()
        .copied()
        .filter(|a| matches!(tetel_parancsa(a), Some(Parancs::Mappanezet(_))))
        .collect();
    assert_eq!(tetelek.len(), 13);
    for azonosito in tetelek {
        let nezet = proba.menut_nyit(2)?;
        let mappanezet = proba.keresd(&nezet, "menuViewFolderView")?;
        let panel = proba.tetel(mappanezet.panel, mappanezet.sor)?.almenu;
        proba.sorra_kattint(&mappanezet);
        let mut sorok = proba.panel_sorai(panel);
        if azonosito.starts_with("menuViewShortcut") {
            let gyors = proba.keresd(&sorok, "menuViewFolderViewShortcuts")?;
            let al = proba.tetel(gyors.panel, gyors.sor)?.almenu;
            proba.sorra_kattint(&gyors);
            sorok = proba.panel_sorai(al);
        }
        proba.nezet_valasztasok.borrow_mut().clear();
        proba.sorra_kattint(&proba.keresd(&sorok, azonosito)?);
        assert_eq!(*proba.nezet_valasztasok.borrow(), [azonosito]);
        assert_eq!(proba.nyitott(), -1, "{azonosito}: a menü nyitva maradt");
    }
    assert_eq!(proba.kilepesek.get(), 0);
    assert_eq!(proba.visszak.get(), 0);
    Ok(())
}

/// Az oldalsáv nézetmenüjét nyitó gomb a hasáb Mappák fejlécén.
fn fejlec_gomb(app: &AppWindow) -> (f32, f32) {
    (218.0, app.get_mappafejlec_y() + 11.0)
}

#[test]
fn az_oldalsav_nyitott_nezetmenujenel_csak_az_esc_hat() -> Result<(), String> {
    let proba = Proba::uj()?;
    let gomb = fejlec_gomb(&proba.app);
    proba.kattint(gomb.0, gomb.1);
    assert!(proba.app.get_nezet_menu_nyitva());

    proba.billentyuzik("Ctrl+End")?;
    assert!(proba.konyvtar_szelek.borrow().is_empty());
    assert!(proba.app.get_nezet_menu_nyitva());

    proba.billentyuzik("Esc")?;
    assert!(
        !proba.app.get_nezet_menu_nyitva(),
        "az Esc nem zárta a menüt"
    );
    assert_eq!(proba.visszak.get(), 0);

    proba.billentyuzik("Ctrl+End")?;
    assert_eq!(*proba.konyvtar_szelek.borrow(), [true]);
    Ok(())
}

#[test]
fn az_oldalsav_nezetmenuje_es_a_menusor_menuje_nem_nyilik_egyszerre() -> Result<(), String> {
    let proba = Proba::uj()?;
    let fajl = proba.cimek[0].clone();
    let gomb = fejlec_gomb(&proba.app);
    proba.kattint(gomb.0, gomb.1);
    // a menün kívüli kattintás a menüsor címén is csak zár
    proba.sorra_kattint(&fajl);
    assert!(!proba.app.get_nezet_menu_nyitva());
    assert_eq!(proba.nyitott(), -1);

    // nyitott főmenünél a hasáb gombja a főmenüt zárja, és nem jut át
    proba.sorra_kattint(&fajl);
    assert_eq!(proba.nyitott(), 0);
    proba.app.global::<MenuAllapot>().invoke_zarj();
    proba.menut_nyit(7)?;
    proba.kattint(gomb.0, gomb.1);
    assert_eq!(proba.nyitott(), -1);
    assert!(!proba.app.get_nezet_menu_nyitva());
    Ok(())
}

// ---------------------------------------------------------------- képernyőkép-mód

#[test]
fn a_megnevezett_menu_azonositoval_es_felirattal_is_nyithato() -> Result<(), String> {
    let proba = Proba::uj()?;
    nyisd(&proba.app, "menuView")?;
    assert_eq!(proba.nyitott(), 2);
    nyisd(&proba.app, "súgó")?;
    assert_eq!(proba.nyitott(), 7);
    assert!(nyisd(&proba.app, "nincs ilyen").is_err());
    Ok(())
}

#[test]
fn a_menu_kapcsolo_a_beallitasba_kerul() -> Result<(), String> {
    let argumentumok = ["--menu", "menuView", "--gyorstar", "gyorstar"];
    let beallitas = crate::beallitas::Beallitas::ertelmez(argumentumok.map(String::from))?;
    assert_eq!(beallitas.kepernyokep_menu.as_deref(), Some("menuView"));
    Ok(())
}

#[test]
fn a_kepernyokep_a_megnevezett_menut_lenyitva_rajzolja() -> Result<(), String> {
    let alap = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../.tmp")
        .join(format!("picarust-menu-{}", std::process::id()));
    std::fs::create_dir_all(alap.join("keptar")).map_err(|h| h.to_string())?;
    let cel = crate::kepernyokep::KepernyokepCel {
        gyoker: alap.join("keptar"),
        gyorstar: alap.join("gyorstar"),
        kimenet: alap.join("nezet.png"),
        szelesseg: SZELES as u32,
        magassag: MAGAS as u32,
        aktiv_mappa: None,
        allapot: None,
        nezo_id: None,
        kereses: None,
        kijelolt: None,
        cella_meret: 144,
        felirat_mod: crate::belyegfelirat::ALAPMOD.to_string(),
    };
    let eredmeny = crate::kepernyokep::keszit_menuvel(&cel, Some("menuView"))
        .and_then(|()| image::open(&cel.kimenet).map_err(|h| h.to_string()));
    let ismeretlen = crate::kepernyokep::keszit_menuvel(&cel, Some("nincs ilyen"));
    std::fs::remove_dir_all(&alap).map_err(|h| h.to_string())?;

    // a lenyitott panel fehér az oldalsáv szürkéje fölött
    let kep = eredmeny?.into_rgb8();
    let feher = (100..600)
        .flat_map(|y| (160..225).map(move |x| (x, y)))
        .filter(|&(x, y)| *kep.get_pixel(x, y) == image::Rgb([255, 255, 255]))
        .count();
    assert!(feher > 10_000, "nem látszik a lenyitott menü: {feher}");
    assert!(ismeretlen.is_err());
    Ok(())
}

#[test]
fn a_nyitott_menu_a_sav_alatt_rajzol_a_zart_nem() -> Result<(), String> {
    let proba = Proba::uj()?;
    let feher = Rgb8Pixel::new(255, 255, 255);
    let sav = Rgb8Pixel::new(0xea, 0xea, 0xea);
    let zart = proba.rajz();
    assert_eq!(
        zart[5 * SZELES + 700],
        sav,
        "nincs menüsor az ablak tetején"
    );

    nyisd(&proba.app, "menuView")?;
    let nyitott = proba.rajz();
    let nezet = proba.cimek[2].clone();
    // a panel bal széle a Nézet cím alatt; az oldalsáv szürkéje helyén fehér
    let pont = 500 * SZELES + nezet.x as usize + 4;
    assert_ne!(zart[pont], feher);
    assert_eq!(nyitott[pont], feher);
    Ok(())
}
#[path = "menusor_460_tesztek.rs"]
mod jegy_460;

#[path = "menusor_legutobbi_kep_tesztek.rs"]
mod menusor_legutobbi_kep;
#[path = "menusor_rendezes_935_tesztek.rs"]
mod rendezes_935;
#[path = "menusor_torles_tesztek.rs"]
mod torles;

#[path = "menusor_vagolap_988_tesztek.rs"]
mod vagolap_988;

/// A menüsorról indított mappa-rendezés tesztillesztője.
pub(crate) fn mappa_rendezesi_menu_eredmeny(
    mappa: &std::path::Path,
    gyorstar: std::path::PathBuf,
    azonosito: &str,
) -> Result<crate::munkasok::Mappa, String> {
    use std::sync::mpsc;
    use std::time::Duration;

    let proba = probapad::Proba::uj()?;
    let mut mappak: Vec<crate::MappaElem> = proba.app.get_mappak().iter().collect();
    mappak[0].ut = mappa.to_string_lossy().into_owned().into();
    proba
        .app
        .set_mappak(slint::ModelRc::new(slint::VecModel::from(mappak)));
    proba.app.set_aktiv_mappa(0);
    let (ki, tar) = mpsc::channel();
    let _orzo = crate::felulet::mappa_rendezes_felulet::bekot(ki, gyorstar, None);
    rendezes_935::menupont_kattintas(&proba, azonosito, false, None)?;
    match tar.recv_timeout(Duration::from_secs(5)) {
        Ok(crate::felulet::racs_felulet::FeluletiEsemeny::MappaRendezesKesz(mappa)) => Ok(mappa),
        Ok(crate::felulet::racs_felulet::FeluletiEsemeny::MappaRendezesHiba(hiba)) => Err(hiba),
        Ok(_) => Err("nem rendezési esemény érkezett a menükattintás után".to_owned()),
        Err(hiba) => Err(format!("a menükattintás után nem készült rendezés: {hiba}")),
    }
}

/// A másodpéldány-keresés két belépési pontja (#995): a Ctrl+F6 és az Eszközök,
/// Kísérleti almenü tétele ugyanazt a kapcsolót hívja, mint a keresési beállítások
/// másodpéldány-tétele (1). A mód maga a keresősáv próbáiban védett.
#[test]
fn a_ctrl_f6_es_a_menu_tetele_a_masodpeldany_modot_kapcsolja() {
    let Ok(proba) = Proba::uj() else {
        panic!("a próbapad nem indult")
    };
    let hivasok = std::rc::Rc::new(std::cell::RefCell::new(Vec::new()));
    let jegyzet = std::rc::Rc::clone(&hivasok);
    proba
        .app
        .global::<KeresoAllapot>()
        .on_opcio_nyomva(move |s| jegyzet.borrow_mut().push(s));
    assert!(proba.billentyuzik("Ctrl+F6").is_ok(), "Ctrl+F6 leütése");
    assert!(proba.billentyuzik("Ctrl+F6").is_ok(), "Ctrl+F6 újra");
    assert_eq!(*hivasok.borrow(), vec![1, 1], "a billentyű kapcsol");
    let Ok(eszkozok) = proba.menut_nyit(6) else {
        panic!("az Eszközök menü nem nyílt")
    };
    let Ok(nyito) = proba.keresd(&eszkozok, "menuToolsExperimental") else {
        panic!("nincs Kísérleti almenü")
    };
    let Ok(nyito_tetel) = proba.tetel(nyito.panel, nyito.sor) else {
        panic!("a Kísérleti sor nem olvasható")
    };
    proba.sorra_kattint(&nyito);
    let sorok = proba.panel_sorai(nyito_tetel.almenu);
    let Ok(tetel) = proba.keresd(&sorok, "menuToolsDedup") else {
        panic!("nincs másodpéldány-tétel a Kísérleti almenüben")
    };
    let Ok(adat) = proba.tetel(tetel.panel, tetel.sor) else {
        panic!("a másodpéldány-sor nem olvasható")
    };
    assert!(!adat.tiltott, "a tétel nem lehet szürke");
    proba.sorra_kattint(&tetel);
    assert_eq!(*hivasok.borrow(), vec![1, 1, 1], "a menütétel is kapcsol");
}
