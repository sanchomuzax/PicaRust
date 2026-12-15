//! A menüsor bekötésének tesztjei: a billentyűnevek, a parancsok és a valódi egér- és
//! billentyűeseményekkel hajtott felület. A felület sorai a `megjelent` jelzéssel mondják el,
//! mit és hova rajzoltak ki; a tesztek ide kattintanak, és ezt vetik össze a modellel.

use std::collections::BTreeSet;

use slint::{platform::Key, ComponentHandle, Model, Rgb8Pixel, SharedString};

use super::*;
use crate::gyorsbill::KOTESEK;
use crate::menusor::{bejar, fomenuk, Fajta, Tetel, MUKODO_TETELEK};
use crate::{MenuAllapot, NezetMenuAllapot};

#[path = "diavetites_felulet_tesztek.rs"]
mod diavetites;
#[path = "menusor_mappakezelo_tesztek.rs"]
mod mappakezelo;
#[path = "menusor_probapad_tesztek.rs"]
mod probapad;
// a helyi menük tesztjei ugyanezen a próbapadon (#357)
#[path = "betu_felulet_tesztek.rs"]
mod betu; // a beágyazott Open Sans szélességei ugyanezen a próbapadon (#419)
#[path = "menusor_gyorsbillentyu_tesztek.rs"]
mod gyorsbillentyu;
#[path = "helyimenu_felulet_tesztek.rs"]
mod helyi_menu;
#[path = "idorend_felulet_tesztek.rs"]
mod idorend;
#[path = "menusor_szin_tesztek.rs"]
mod szinkeres;
// a Társítás (Megnyitás ezzel) tesztjei ugyanezen a próbapadon (#332)
#[path = "megnyitas_ezzel_felulet_tesztek.rs"]
mod tarsitas;
use probapad::{esemeny, Proba, Rajzolt, MAGAS, SZELES};

/// A feltételes tételek, amelyek a PicaRustban nem látszanak: nincs tesztüzem és nincs
/// további nyelv.
const REJTETT: [&str; 2] = ["menuHelpSendLog", "menuLanguageAdditionalChoices"];

fn mnemonik_nelkul_vart(felirat: &str) -> String {
    felirat.replace('&', "")
}

/// A modellből várt sorok: felirat és billentyűfelirat, az elválasztó üres pár.
fn vart_sorok(tetelek: &[Tetel]) -> Vec<(String, String)> {
    tetelek
        .iter()
        .filter(|t| !REJTETT.contains(&t.azonosito))
        .map(|t| {
            (
                mnemonik_nelkul_vart(&crate::programnev::felirat(t.magyar)),
                t.gyorsbillentyu.to_string(),
            )
        })
        .collect()
}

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
            assert_eq!(
                billentyu_parancsa(kotes),
                tetel_parancsa(azonosito),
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
fn a_felteteles_fomenupont_a_meresi_listaban_szelesiti_a_menut() -> Result<(), String> {
    let proba = Proba::uj()?;
    let (_, panelek) = super::menuk(&super::ProgramAllapot::olvas(&proba.app));
    let lathato: Vec<String> = panelek
        .iter()
        .flat_map(|panel| panel.tetelek.iter())
        .map(|tetel| tetel.azonosito.to_string())
        .collect();
    let meres: Vec<String> = panelek
        .iter()
        .flat_map(|panel| panel.meres_tetelek.iter())
        .map(|tetel| tetel.azonosito.to_string())
        .collect();

    assert!(
        !lathato.iter().any(|id| id == "menuHelpSendLog"),
        "a tesztüzemhez kötött tétel nem látszhat"
    );
    assert!(
        meres.iter().any(|id| id == "menuHelpSendLog"),
        "a rejtett főmenütétel szélessége nem számít bele a PicasaPy szabálya szerint"
    );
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
    assert!(include_str!("felulet.rs").contains("menusor_felulet::bekot(&app)"));
}

// ---------------------------------------------------------------- megjelenés

#[test]
fn a_savon_a_nyolc_fomenu_a_modell_sorrendjeben_latszik() -> Result<(), String> {
    let proba = Proba::uj()?;
    let latott: Vec<&str> = proba.cimek.iter().map(|c| c.felirat.as_str()).collect();
    assert_eq!(
        latott,
        [
            "Fájl",
            "Szerkesztés",
            "Nézet",
            "Mappa",
            "Kép",
            "Létrehozás",
            "Eszközök",
            "Súgó"
        ]
    );
    let vart: Vec<String> = fomenuk()
        .iter()
        .map(|m| mnemonik_nelkul_vart(m.magyar))
        .collect();
    assert_eq!(latott, vart);
    // balról jobbra, egy sorban
    assert!(proba.cimek.windows(2).all(|p| p[0].x < p[1].x));
    Ok(())
}

/// A panel kirajzolt sorai egyeznek a modellel; az almenüket valódi kattintás nyitja.
fn panelt_ellenoriz(
    proba: &Proba,
    sorok: &[Rajzolt],
    tetelek: &'static [Tetel],
    utvonal: &str,
) -> Result<usize, String> {
    let latott: Vec<(String, String)> = sorok
        .iter()
        .map(|r| (r.felirat.clone(), r.billentyu.clone()))
        .collect();
    assert_eq!(latott, vart_sorok(tetelek), "{utvonal}");
    assert!(
        sorok.windows(2).all(|p| p[0].y < p[1].y),
        "{utvonal}: a sorok nem egymás alatt állnak"
    );
    assert!(
        sorok
            .iter()
            .all(|r| r.x >= 0.0 && r.x + r.szelesseg <= SZELES as f32 + 0.5),
        "{utvonal}: a panel kilóg az ablakból"
    );
    assert!(
        sorok
            .iter()
            .all(|r| r.y >= 0.0 && r.y + r.magassag <= MAGAS as f32 + 0.5),
        "{utvonal}: a panel alja kilóg az ablakból"
    );

    let mut ellenorzott = sorok.len();
    let lathatok = tetelek.iter().filter(|t| !REJTETT.contains(&t.azonosito));
    for (sor, tetel) in sorok.iter().zip(lathatok) {
        if tetel.fajta != Fajta::Almenu {
            continue;
        }
        let panel = proba.tetel(sor.panel, sor.sor)?.almenu;
        assert!(panel >= 0, "{utvonal}: {} nem almenü", tetel.magyar);
        proba.al_almenut_bezar();
        proba.rajzoltak.borrow_mut().clear();
        proba.sorra_kattint(sor);
        let alsorok = proba.panel_sorai(panel);
        ellenorzott += panelt_ellenoriz(
            proba,
            &alsorok,
            tetel.gyerekek,
            &format!("{utvonal} > {}", tetel.magyar),
        )?;
    }
    Ok(ellenorzott)
}

#[test]
fn minden_menu_es_almenu_a_modell_feliratait_es_sorrendjet_mutatja() -> Result<(), String> {
    let proba = Proba::uj()?;
    let mut ellenorzott = 0;
    for (sorszam, menu) in fomenuk().iter().enumerate() {
        let sorok = proba.menut_nyit(sorszam)?;
        ellenorzott += panelt_ellenoriz(&proba, &sorok, menu.gyerekek, menu.magyar)?;
    }
    // a teljes fa: főmenük és rejtett tételek (és a dinamikus sablon) nélkül
    let vart = bejar()
        .iter()
        .filter(|h| h.szint > 0)
        .filter(|h| !REJTETT.contains(&h.tetel.azonosito) && h.tetel.azonosito != "menuLanguage")
        .count();
    assert_eq!(ellenorzott, vart);
    Ok(())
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
        "select-all menuEditInvertSelection menuFileExit menuViewSlideshow ",
        "menuViewTimeline menuFolderSlideshow menuFileAddFolder ",
        "menuToolsFolderManager menuToolsSearchRed menuToolsSearchOrange ",
        "menuToolsSearchYellow menuToolsSearchGreen menuToolsSearchBlue ",
        "menuToolsSearchPurple menuToolsSearchBlack menuToolsImportFromPicasa ",
        "menuViewThumbCaptionNone menuViewThumbCaptionFilename ",
        "menuViewThumbCaptionCaption menuViewThumbCaptionTags ",
        "menuViewThumbCaptionResolution"
    )));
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
        .filter(|a| a.starts_with("menuView"))
        .filter(|a| {
            !matches!(
                *a,
                "menuViewLibraryView" | "menuViewSlideshow" | "menuViewTimeline"
            )
        })
        .filter(|a| !a.starts_with("menuViewThumbCaption"))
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
