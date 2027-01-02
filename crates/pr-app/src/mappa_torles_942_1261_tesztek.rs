//! Lecsatolt mappa elrejtése és megjelenítése a menüből (#1261, PicasaPy #4597).

use std::path::Path;

use slint::{ComponentHandle, Model};

use super::{hibaszoveg, keptar, Eredmeny942, Proba};
use crate::felulet::mappalista_felulet_tesztek::TesztGyorstar;
use crate::felulet_generalt::HibasavAllapot;
use crate::munkasok::figyelt_gyokerek::feloldott_utvonal;

const OFFLINE_UJRA_UZENET: &str = "A mappa nem jeleníthető meg újra, amíg nem érhető el (például lecsatolt meghajtó). A mappa rejtett marad.";
const IRHATATLAN_UJRA_UZENET: &str = "A mappát nem sikerült újra megjeleníteni, mert a .picasa.ini fájlja nem írható. A mappa rejtett marad.";

fn elerhetetlen_e(proba: &Proba, mappa: &Path) -> bool {
    let ut = mappa.to_string_lossy();
    proba
        .app
        .get_mappak()
        .iter()
        .any(|sor| sor.ut.as_str() == ut.as_ref() && sor.elerhetetlen)
}

/// Lecsatolt mappa elrejtése a helyi menüből némán függőbe kerül, a Rejtett képek
/// bekapcsolása után a megjelenítése mindkét menüből a PicasaPy `offline-unhide`
/// tájékoztatóját adja, és a mappa rejtett marad (#1261).
#[test]
fn a_lecsatolt_mappa_rejtese_es_megjelenitese_a_menubol_1261() -> Eredmeny942 {
    let gyoker = keptar("1261-lecsatolt-menu", &["2025-tel"])?;
    let kulso_gyoker = TesztGyorstar::uj("1261-lecsatolt-kulso")?;
    let kulso = kulso_gyoker.0.join("meghajto");
    let almappa = kulso.join("almappa");
    std::fs::create_dir_all(&almappa).map_err(hibaszoveg)?;
    std::fs::copy(
        gyoker.0.join("2025-tel").join("kep.jpg"),
        almappa.join("kep.jpg"),
    )
    .map_err(hibaszoveg)?;
    let kulso_el = kulso_gyoker.0.join("meghajto-el");

    let gyorstar = TesztGyorstar::uj("1261-lecsatolt-menu-adat")?;
    let kuka = TesztGyorstar::uj("1261-lecsatolt-menu-kuka")?;
    let figyelt = [
        feloldott_utvonal(&gyoker.0).to_string_lossy().into_owned(),
        feloldott_utvonal(&kulso).to_string_lossy().into_owned(),
    ];
    std::fs::write(
        gyorstar.0.join("watchedfolders.txt"),
        pr_scan::watched::write_watched_folders(&figyelt),
    )
    .map_err(hibaszoveg)?;

    let mut proba = Proba::indit(&gyoker.0, &gyorstar.0, &kuka.0, 2)?;
    proba.var("a két induló kép és betöltés vége", |p| {
        p.kezelo.kesz_az_indulas() && p.lathato() == 2
    })?;
    let almappa_ut = feloldott_utvonal(&almappa);

    // a külső meghajtó leválik: üres csatolási pont marad, az almappa nem létezik
    crate::lomtar::atnevez_kivarva(&kulso, &kulso_el).map_err(hibaszoveg)?;
    std::fs::create_dir(&kulso).map_err(hibaszoveg)?;
    proba.var("a lecsatolt almappa jelölése", |p| {
        elerhetetlen_e(p, &almappa_ut)
    })?;
    assert!(
        proba.app.global::<HibasavAllapot>().get_szoveg().is_empty(),
        "üres csatolási pontnál hibasáv jelent meg"
    );

    // 1. elrejtés a helyi menüből: szó nélkül elrejtődik, függőbe kerül
    proba.helyi_menubol("almappa", "folderMenuHideFolder")?;
    proba.var("a lecsatolt mappa elrejtve", |p| {
        p.mappak() == ["2025-tel"] && p.lathato() == 1
    })?;
    assert!(
        proba.app.global::<HibasavAllapot>().get_szoveg().is_empty(),
        "lecsatolt mappa elrejtésére hibasáv jelent meg"
    );
    proba.var("a függő elrejtés mentve", |_| {
        crate::rejtett_mappak_pending::olvas(&gyorstar.0)
            .is_ok_and(|fuggoben| fuggoben.contains(almappa_ut.to_string_lossy().as_ref()))
    })?;

    // 2. rejtett képek bekapcsolása után megjelenítés a helyi menüből és a főmenüből
    proba
        .app
        .invoke_nezet_menu_valasztva("menuViewHidden".into());
    proba.var("a rejtett lecsatolt mappa látszik a listán", |p| {
        p.mappak() == ["2025-tel", "almappa"]
    })?;

    proba.helyi_menubol("almappa", "folderMenuHideFolder")?;
    proba.var("a helyi menü offline-unhide tájékoztatója", |p| {
        let sav = p.app.global::<HibasavAllapot>();
        sav.get_szoveg() == OFFLINE_UJRA_UZENET && sav.get_ertesites_szoveg() == sav.get_szoveg()
    })?;

    proba.app.global::<HibasavAllapot>().set_szoveg("".into());
    proba
        .app
        .global::<HibasavAllapot>()
        .set_ertesites_szoveg("".into());
    proba.valaszd_a_mappat("almappa")?;
    proba.fomenubol("menuFolderShow")?;
    proba.var("a főmenü offline-unhide tájékoztatója", |p| {
        let sav = p.app.global::<HibasavAllapot>();
        sav.get_szoveg() == OFFLINE_UJRA_UZENET && sav.get_ertesites_szoveg() == sav.get_szoveg()
    })?;

    // a mappa továbbra is rejtett marad, és a függő elrejtés sem vész el: nélküle az újraindítás
    // után előjönne
    assert!(
        crate::rejtett_mappak_pending::olvas(&gyorstar.0)
            .map_err(hibaszoveg)?
            .contains(almappa_ut.to_string_lossy().as_ref()),
        "a megjelenítési kísérlet törölte a függő elrejtést"
    );
    proba
        .app
        .invoke_nezet_menu_valasztva("menuViewHidden".into());
    proba.var("a lecsatolt mappa rejtve maradt", |p| {
        p.mappak() == ["2025-tel"] && p.lathato() == 1
    })?;
    Ok(())
}

/// Ha a rejtett mappa közvetlenül a megjelenítés előtt válik elérhetetlenné, mielőtt a figyelő
/// megjelölné, a háttéríró ága sem ad `.picasa.ini`-írási hibát (#1261).
#[test]
fn a_frissen_eltunt_rejtett_mappa_megjelenitese_offline_uzenetet_ad_1261() -> Eredmeny942 {
    let gyoker = keptar("1261-friss-lecsatolt", &["2026-nyar"])?;
    let kulso_gyoker = TesztGyorstar::uj("1261-friss-kulso")?;
    let cel = kulso_gyoker.0.join("2025-tel");
    std::fs::create_dir_all(&cel).map_err(hibaszoveg)?;
    std::fs::copy(
        gyoker.0.join("2026-nyar").join("kep.jpg"),
        cel.join("kep.jpg"),
    )
    .map_err(hibaszoveg)?;
    std::fs::write(
        cel.join(".picasa.ini"),
        "[Picasa]\r\nP2category=Hidden Folders\r\n",
    )
    .map_err(hibaszoveg)?;

    let gyorstar = TesztGyorstar::uj("1261-friss-lecsatolt-adat")?;
    let kuka = TesztGyorstar::uj("1261-friss-lecsatolt-kuka")?;
    let figyelt = [
        feloldott_utvonal(&gyoker.0).to_string_lossy().into_owned(),
        feloldott_utvonal(&cel).to_string_lossy().into_owned(),
    ];
    std::fs::write(
        gyorstar.0.join("watchedfolders.txt"),
        pr_scan::watched::write_watched_folders(&figyelt),
    )
    .map_err(hibaszoveg)?;

    let mut proba = Proba::indit(&gyoker.0, &gyorstar.0, &kuka.0, 1)?;
    proba.var("a látható mappa", |p| {
        p.kezelo.kesz_az_indulas() && p.lathato() == 1
    })?;
    proba.kezelo.figyelo_olvasas.figyelo_leallit();

    proba
        .app
        .invoke_nezet_menu_valasztva("menuViewHidden".into());
    proba.var("a rejtett mappa megjelenik", |p| {
        p.mappak() == ["2025-tel", "2026-nyar"]
    })?;
    proba.valaszd_a_mappat("2025-tel")?;
    let cel_ut = feloldott_utvonal(&cel);
    assert!(!elerhetetlen_e(&proba, &cel_ut));

    // a figyelő áll: a felületen még elérhetőnek látszik, de a lemezen már nincs meg
    crate::lomtar::atnevez_kivarva(&cel, &kulso_gyoker.0.join("el")).map_err(hibaszoveg)?;
    proba.fomenubol("menuFolderShow")?;
    proba.var(
        "az offline-unhide tájékoztató a háttérírótól",
        |p| {
            let sav = p.app.global::<HibasavAllapot>();
            let szoveg = sav.get_szoveg();
            !szoveg.is_empty() && szoveg != IRHATATLAN_UJRA_UZENET
        },
    )?;
    let sav = proba.app.global::<HibasavAllapot>();
    assert_eq!(sav.get_szoveg().as_str(), OFFLINE_UJRA_UZENET);
    assert_eq!(sav.get_ertesites_szoveg(), sav.get_szoveg());
    assert!(!proba.fomenu_tiltott("menuFolderShow")?);
    Ok(())
}
