//! A bezárási és kilépési útvonal olvasatlan-törlési és határidő-tesztjei (#521).

use std::cell::Cell;
use std::collections::HashSet;
use std::path::{Path, PathBuf};
use std::rc::Rc;
use std::time::{Duration, Instant};

use pr_index::Index;
use slint::platform::WindowEvent;
use slint::ComponentHandle;

use super::{alap_mappak, Proba};
use crate::felulet::oldalsav_felulet;
use crate::MenuAllapot;

fn olvasatlan_mappa_elokeszites(p: &Proba, mappa: &Path) -> Result<(), String> {
    let index_ut = p._gyorstar.0.join(crate::munkasok::INDEX_FAJL);
    let mut index = Index::megnyit(&index_ut).map_err(|hiba| hiba.to_string())?;
    index
        .frissit(&alap_mappak())
        .map_err(|hiba| hiba.to_string())?;
    index
        .olvasatlanra_allit(mappa)
        .map_err(|hiba| hiba.to_string())?;
    drop(index);
    p.kezelo
        .oldalsav_kezelo
        .borrow_mut()
        .olvasatlan_betoltese(&HashSet::from([mappa.to_path_buf()]));
    Ok(())
}

fn index_zarolasa(
    index_ut: &Path,
) -> Result<(std::sync::mpsc::Sender<()>, std::thread::JoinHandle<()>), String> {
    let (zar_kesz_ki, zar_kesz_be) = std::sync::mpsc::channel();
    let (felold_ki, felold_be) = std::sync::mpsc::channel();
    let index_ut = index_ut.to_path_buf();
    let index_zarolo = std::thread::spawn(move || {
        let _sor = crate::index_sor::sorra_var(&index_ut);
        let _ = zar_kesz_ki.send(());
        let _ = felold_be.recv();
    });
    zar_kesz_be
        .recv_timeout(Duration::from_secs(15))
        .map_err(|hiba| format!("az indexsor zárolása nem indult el: {hiba}"))?;
    Ok((felold_ki, index_zarolo))
}

#[test]
fn a_bezaras_megvarja_az_olvasatlan_torleset_foglalt_indexsornal() -> Result<(), String> {
    let p = Proba::uj("olvasatlan_torles_bezaras", alap_mappak(), &[])?;
    let mappa = PathBuf::from("/teszt/keptar/zeta");
    olvasatlan_mappa_elokeszites(&p, &mappa)?;

    let index_ut = p._gyorstar.0.join(crate::munkasok::INDEX_FAJL);
    let (felold_ki, index_zarolo) = index_zarolasa(&index_ut)?;
    p.kezelo
        .oldalsav_kezelo
        .borrow_mut()
        .olvasatlan_torlese(&mappa.to_string_lossy());
    let feloldo = std::thread::spawn(move || {
        std::thread::sleep(Duration::from_millis(250));
        let _ = felold_ki.send(());
    });
    p.app.window().dispatch_event(WindowEvent::CloseRequested);
    let maradt = Index::megnyit(&p._gyorstar.0.join(crate::munkasok::INDEX_FAJL))
        .and_then(|index| index.olvasatlan_mappak())
        .map_err(|hiba| hiba.to_string())?;
    feloldo
        .join()
        .map_err(|_| "az indexsor feloldó szála pánikolt")?;
    index_zarolo
        .join()
        .map_err(|_| "az indexsort zároló szál pánikolt")?;

    assert!(
        !maradt.contains(&mappa),
        "a bezárás előtt nem fejeződött be az indexbeli olvasatlan-törlés"
    );
    Ok(())
}

#[test]
fn a_kilepes_megvarja_az_olvasatlan_torleset_a_kilepes_menupontnal() -> Result<(), String> {
    let p = Proba::uj("olvasatlan_torles_kilepes_menu", alap_mappak(), &[])?;
    let kilepett = Rc::new(Cell::new(false));
    let kilepett_jelzo = Rc::clone(&kilepett);
    crate::menusor_felulet::bekot_kilepessel(&p.app, move || kilepett_jelzo.set(true));

    let mappa = PathBuf::from("/teszt/keptar/zeta");
    olvasatlan_mappa_elokeszites(&p, &mappa)?;
    let (kilepo_iro, kilepo_torles) = p.kezelo.oldalsav_kezelo.borrow().kilepo_varakozasok();

    let index_ut = p._gyorstar.0.join(crate::munkasok::INDEX_FAJL);
    let (felold_ki, index_zarolo) = index_zarolasa(&index_ut)?;
    p.kezelo
        .oldalsav_kezelo
        .borrow_mut()
        .olvasatlan_torlese(&mappa.to_string_lossy());
    let feloldo = std::thread::spawn(move || {
        std::thread::sleep(Duration::from_millis(250));
        let _ = felold_ki.send(());
    });

    oldalsav_felulet::esemenyhurokkal_kilepes(
        || {
            p.app
                .global::<MenuAllapot>()
                .invoke_valaszt("menuFileExit".into());
            Ok(())
        },
        kilepo_iro.as_deref(),
        kilepo_torles.as_ref(),
        None,
    )
    .map_err(|hiba| hiba.to_string())?;

    let maradt = Index::megnyit(&p._gyorstar.0.join(crate::munkasok::INDEX_FAJL))
        .and_then(|index| index.olvasatlan_mappak())
        .map_err(|hiba| hiba.to_string())?;
    feloldo
        .join()
        .map_err(|_| "az indexsor feloldó szála pánikolt")?;
    index_zarolo
        .join()
        .map_err(|_| "az indexsort zároló szál pánikolt")?;

    assert!(kilepett.get(), "a Kilépés menüpont nem indult el");
    assert!(
        !maradt.contains(&mappa),
        "a Kilépés menüpont előtt nem fejeződött be az indexbeli olvasatlan-törlés"
    );
    Ok(())
}

#[test]
fn a_kilepes_hatarideje_egyutt_legfeljebb_ket_masodperc_foglalt_indexsornal() -> Result<(), String>
{
    assert_eq!(
        crate::beallitas_tar::KILEPESI_MENTES_HATARIDO,
        Duration::from_secs(2),
        "a bezárási határidő két másodperc marad"
    );
    let p = Proba::uj("kilepes_kozos_hatarido", alap_mappak(), &[])?;
    let iro = p
        .kezelo
        .oldalsav_kezelo
        .borrow()
        .iro
        .clone()
        .ok_or("nincs beállításíró")?;
    iro.kesleltet(Duration::from_millis(1100));
    p.app.invoke_nezet_menu_valasztva("menuViewTreeView".into());

    let mappa = PathBuf::from("/teszt/keptar/zeta");
    olvasatlan_mappa_elokeszites(&p, &mappa)?;
    let varakozas = p
        .kezelo
        .oldalsav_kezelo
        .borrow()
        .olvasatlan_torles_varakozas();
    let index_ut = p._gyorstar.0.join(crate::munkasok::INDEX_FAJL);
    let (felold_ki, index_zarolo) = index_zarolasa(&index_ut)?;

    p.kezelo
        .oldalsav_kezelo
        .borrow_mut()
        .olvasatlan_torlese(&mappa.to_string_lossy());

    let kezdet = Instant::now();
    p.app.window().dispatch_event(WindowEvent::CloseRequested);
    oldalsav_felulet::varj_kilepeskor(Some(&iro), varakozas.as_ref(), None);
    let osszesen = kezdet.elapsed();

    let _ = felold_ki.send(());
    index_zarolo
        .join()
        .map_err(|_| "az indexsort zároló szál pánikolt")?;
    iro.kivar();
    if let Some(varakozas) = varakozas {
        varakozas.kivar();
    }

    assert!(
        osszesen >= Duration::from_millis(1900),
        "a kilépés nem várta meg a határidőt: {osszesen:?}"
    );
    assert!(
        osszesen <= Duration::from_millis(2000),
        "a beállításmentés és a törlés külön-külön várt a határidőre: {osszesen:?}"
    );
    Ok(())
}

#[test]
fn a_fuggoben_olvasatlan_mentese_a_beallitas_varakozasa_alatt_elindul_538() -> Result<(), String> {
    let p = Proba::uj("kilepes_olvasottsag_mentese_beallitas", alap_mappak(), &[])?;
    let iro = p
        .kezelo
        .oldalsav_kezelo
        .borrow()
        .iro
        .clone()
        .ok_or("nincs beállításíró")?;
    let varakozas = p
        .kezelo
        .oldalsav_kezelo
        .borrow()
        .olvasatlan_torles_varakozas()
        .ok_or("nincs olvasatlan-törlési várakozás")?;
    let index_ut = p._gyorstar.0.join(crate::munkasok::INDEX_FAJL);
    let mappa = PathBuf::from("/teszt/keptar/zeta");
    let kep = mappa.join("kilepes-kozbeni-kep.jpg");
    olvasatlan_mappa_elokeszites(&p, &mappa)?;
    {
        let mut oldalsav = p.kezelo.oldalsav_kezelo.borrow_mut();
        oldalsav.uj_kepek_erkeztek(std::slice::from_ref(&kep));
        oldalsav.olvasatlan_torlese(&mappa.to_string_lossy());
    }

    // a beállításíró a teljes kilépési keretnél tovább foglalt; a kilépő szál jelzi a kiírást
    let kiirva = crate::olvasatlan_torles::teszt_kilepo_iras_jelzo(&index_ut);
    iro.kesleltet(Duration::from_millis(2500));
    iro.ment(vec![(
        crate::beallitas_tar::KULCS_OLDALSAV_SZELESSEG,
        crate::mappalista_nezet::TaroltErtek::Szoveg("300".to_owned()),
    )]);
    let kezdet = Instant::now();
    oldalsav_felulet::varj_kilepeskor(Some(&iro), Some(&varakozas), None);
    let eltelt = kezdet.elapsed();

    let mentett = crate::olvasatlan_torles::fuggoben_olvasott_beolvas(&index_ut);
    let kiirva = kiirva
        .recv_timeout(Duration::from_secs(10))
        .map_err(|hiba| format!("a kilépő szál nem írta ki a függő fájlt: {hiba}"))?;
    varakozas.kivar();
    iro.kivar();
    assert!(
        eltelt <= Duration::from_millis(2000),
        "a közös bezárási határidő túllépett: {eltelt:?}"
    );
    let kiiras_ideje = kiirva.saturating_duration_since(kezdet);
    assert!(
        kiiras_ideje < crate::beallitas_tar::KILEPESI_VARAKOZASI_KERET,
        "a TSV a beállításíró várakozása alatt íródjon ki, ne utána: {kiiras_ideje:?}"
    );
    assert_eq!(
        mentett,
        vec![crate::olvasatlan_torles::FuggobenOlvasott {
            mappa,
            kepek: vec![kep],
            ujabb_kep: false,
        }],
        "a TSV mentésének el kell indulnia a beállításíró várakozása előtt"
    );
    Ok(())
}
