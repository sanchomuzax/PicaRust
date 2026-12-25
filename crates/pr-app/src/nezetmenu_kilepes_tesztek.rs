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
        osszesen >= crate::beallitas_tar::KILEPESI_MENTES_HATARIDO * 19 / 20,
        "a kilépés nem várta meg a határidőt: {osszesen:?}"
    );
    assert!(
        osszesen <= crate::beallitas_tar::KILEPESI_MENTES_HATARIDO * 5 / 4,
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
        eltelt <= crate::beallitas_tar::KILEPESI_MENTES_HATARIDO * 5 / 4,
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

/// #664: a Kilépés menüpont bezárási esemény nélkül lép ki, ezért a hurok utáni egyetlen kör a
/// teljes határidőt kivárja, nem hagy tartalékot egy nem létező következő körnek.
#[test]
fn a_bezarasi_esemeny_nelkuli_kilepes_a_teljes_hataridot_kivarja_664() -> Result<(), String> {
    let p = Proba::uj("kilepes_menupont_teljes_hatarido", alap_mappak(), &[])?;
    let mappa = PathBuf::from("/teszt/keptar/zeta");
    olvasatlan_mappa_elokeszites(&p, &mappa)?;
    let (iro, varakozas) = p.kezelo.oldalsav_kezelo.borrow().kilepo_varakozasok();
    let index_ut = p._gyorstar.0.join(crate::munkasok::INDEX_FAJL);
    let (felold_ki, index_zarolo) = index_zarolasa(&index_ut)?;
    p.kezelo
        .oldalsav_kezelo
        .borrow_mut()
        .olvasatlan_torlese(&mappa.to_string_lossy());

    let kezdet = Instant::now();
    oldalsav_felulet::esemenyhurokkal_kilepes(|| Ok(()), iro.as_deref(), varakozas.as_ref(), None)
        .map_err(|hiba| hiba.to_string())?;
    let osszesen = kezdet.elapsed();

    let _ = felold_ki.send(());
    index_zarolo
        .join()
        .map_err(|_| "az indexsort zároló szál pánikolt")?;
    if let Some(varakozas) = varakozas {
        varakozas.kivar();
    }

    assert!(
        osszesen >= crate::beallitas_tar::KILEPESI_MENTES_HATARIDO * 19 / 20,
        "a menüpontos kilépés nem várta ki a határidőt: {osszesen:?}"
    );
    assert!(
        osszesen <= crate::beallitas_tar::KILEPESI_MENTES_HATARIDO * 5 / 4,
        "a menüpontos kilépés túllépte a határidőt: {osszesen:?}"
    );
    Ok(())
}

/// #664, lelet 1.4: az olvasatlan-törlésre a bezárási esemény és az eseményhurok utáni kör együtt
/// sem vár tovább a határidőnél, akkor sem, ha a kettő között új megnyitás érkezik.
#[test]
fn a_ket_kilepesi_kor_egyutt_sem_var_tovabb_a_hataridonel_664() -> Result<(), String> {
    let p = Proba::uj("kilepes_ket_kor_kozos_hatarido", alap_mappak(), &[])?;
    let elso = PathBuf::from("/teszt/keptar/zeta");
    let masodik = PathBuf::from("/teszt/Kepek/nyar");
    let kep = masodik.join("kesoi.jpg");
    olvasatlan_mappa_elokeszites(&p, &elso)?;
    olvasatlan_mappa_elokeszites(&p, &masodik)?;
    let (iro, varakozas) = p.kezelo.oldalsav_kezelo.borrow().kilepo_varakozasok();
    let index_ut = p._gyorstar.0.join(crate::munkasok::INDEX_FAJL);
    let (felold_ki, index_zarolo) = index_zarolasa(&index_ut)?;
    p.kezelo
        .oldalsav_kezelo
        .borrow_mut()
        .olvasatlan_torlese(&elso.to_string_lossy());

    let kezdet = Instant::now();
    p.app.window().dispatch_event(WindowEvent::CloseRequested);
    {
        let mut oldalsav = p.kezelo.oldalsav_kezelo.borrow_mut();
        oldalsav.uj_kepek_erkeztek(std::slice::from_ref(&kep));
        oldalsav.olvasatlan_torlese(&masodik.to_string_lossy());
    }
    oldalsav_felulet::varj_kilepeskor(iro.as_deref(), varakozas.as_ref(), None);
    let osszesen = kezdet.elapsed();
    let mentett = crate::olvasatlan_torles::fuggoben_olvasott_beolvas(&index_ut);

    let _ = felold_ki.send(());
    index_zarolo
        .join()
        .map_err(|_| "az indexsort zároló szál pánikolt")?;
    if let Some(varakozas) = varakozas {
        varakozas.kivar();
    }

    assert!(
        osszesen <= crate::beallitas_tar::KILEPESI_MENTES_HATARIDO * 5 / 4,
        "a két kör külön határidőt kapott: {osszesen:?}"
    );
    assert!(
        mentett
            .iter()
            .any(|tetel| tetel.mappa == masodik && tetel.kepek == [kep.clone()]),
        "a két kör között érkezett megnyitás a bezárás végére a függő fájlban van: {mentett:?}"
    );
    Ok(())
}

/// #664, lelet 1.2: a közös határidő csak az olvasatlan-törlésé. Ha az első kör elhasználta, a
/// beállításíró a második körben akkor is friss keretet kap.
#[test]
fn a_masodik_kor_friss_kerettel_varja_a_beallitasmentest_664() -> Result<(), String> {
    let p = Proba::uj("kilepes_masodik_kor_beallitas", alap_mappak(), &[])?;
    let (iro, varakozas) = p.kezelo.oldalsav_kezelo.borrow().kilepo_varakozasok();
    let iro = iro.ok_or("nincs beállításíró")?;
    let varakozas = varakozas.ok_or("nincs olvasatlan-törlési várakozás")?;
    // az első kör elhasználta az olvasatlan-törlés keretét
    varakozas.kozos_kilepesi_hatar(Instant::now());
    let kesleltetes = Duration::from_millis(700);

    let kezdet = Instant::now();
    iro.kesleltet(kesleltetes);
    iro.ment(vec![(
        crate::beallitas_tar::KULCS_OLDALSAV_SZELESSEG,
        crate::mappalista_nezet::TaroltErtek::Szoveg("300".to_owned()),
    )]);
    oldalsav_felulet::varj_kilepeskor(Some(&iro), Some(&varakozas), None);
    let eltelt = kezdet.elapsed();
    iro.kivar();

    assert!(
        eltelt >= kesleltetes,
        "a második kör nem várta meg a beállításmentést: {eltelt:?}"
    );
    Ok(())
}

/// #719: a teljes felületi kilépési láncban (CloseRequested + eseményhurok utáni kör) a
/// második körben nyitott mappa függő sora már a várakozás visszatérésekor a lemezen van, akkor
/// is, ha az első kör beállításírása elhasználta a közös határidőt.
#[test]
fn a_teljes_kilepesi_lanc_masodik_korben_varakozas_visszateresekor_kiirja_a_sort_719(
) -> Result<(), String> {
    let p = Proba::uj("kilepes_teljes_lanc_719", alap_mappak(), &[])?;
    let elso = PathBuf::from("/teszt/keptar/zeta");
    let masodik = PathBuf::from("/teszt/Kepek/nyar");
    let kep = masodik.join("kesoi.jpg");
    olvasatlan_mappa_elokeszites(&p, &elso)?;
    olvasatlan_mappa_elokeszites(&p, &masodik)?;
    let (iro, varakozas) = p.kezelo.oldalsav_kezelo.borrow().kilepo_varakozasok();
    let iro = iro.ok_or("nincs beállításíró")?;
    let varakozas = varakozas.ok_or("nincs olvasatlan-törlési várakozás")?;
    let index_ut = p._gyorstar.0.join(crate::munkasok::INDEX_FAJL);
    let (felold_ki, index_zarolo) = index_zarolasa(&index_ut)?;

    p.kezelo
        .oldalsav_kezelo
        .borrow_mut()
        .olvasatlan_torlese(&elso.to_string_lossy());
    iro.kesleltet(Duration::from_millis(2200));
    p.app.invoke_nezet_menu_valasztva("menuViewTreeView".into());

    p.app.window().dispatch_event(WindowEvent::CloseRequested);
    {
        let mut oldalsav = p.kezelo.oldalsav_kezelo.borrow_mut();
        oldalsav.uj_kepek_erkeztek(std::slice::from_ref(&kep));
        oldalsav.olvasatlan_torlese(&masodik.to_string_lossy());
    }
    oldalsav_felulet::esemenyhurokkal_kilepes(|| Ok(()), Some(&iro), Some(&varakozas), None)
        .map_err(|hiba| hiba.to_string())?;

    // már a várakozás visszatérésekor (a munkaszál bevárása és az indexsor feloldása előtt) a lemezen van
    let mentett = crate::olvasatlan_torles::fuggoben_olvasott_beolvas(&index_ut);

    let _ = felold_ki.send(());
    index_zarolo
        .join()
        .map_err(|_| "az indexsort zároló szál pánikolt")?;
    iro.kivar();
    varakozas.kivar();

    assert!(
        mentett
            .iter()
            .any(|tetel| tetel.mappa == masodik && tetel.kepek == [kep.clone()]),
        "a második kör mentőszála nem írt a várakozás visszatéréséig: {mentett:?}"
    );
    Ok(())
}

/// #719: a teljes felületi kilépési láncban az újabb kép jelzőjénél régebbi megnyitás kilépő
/// mentése nem törli az `U` jelzőt.
#[test]
fn regi_megnyitas_teljes_kilepesi_lancban_megorzi_az_ujabb_kep_jelzojet_719() -> Result<(), String>
{
    let p = Proba::uj("kilepes_regi_megnyitas_u_719", alap_mappak(), &[])?;
    let mappa = PathBuf::from("/teszt/keptar/zeta");
    let kep = PathBuf::from("/teszt/keptar/zeta/000.jpg");
    olvasatlan_mappa_elokeszites(&p, &mappa)?;
    let (iro, varakozas) = p.kezelo.oldalsav_kezelo.borrow().kilepo_varakozasok();
    let varakozas = varakozas.ok_or("nincs olvasatlan-törlési várakozás")?;
    let index_ut = p._gyorstar.0.join(crate::munkasok::INDEX_FAJL);

    crate::olvasatlan_torles::tesztek::teszt_fuggoben_olvasott_ir(
        &index_ut,
        &[(mappa.clone(), vec![kep.clone()])],
    )
    .map_err(|hiba| hiba.to_string())?;
    let (felold_ki, index_zarolo) = index_zarolasa(&index_ut)?;
    p.kezelo
        .oldalsav_kezelo
        .borrow_mut()
        .olvasatlan_torlese(&mappa.to_string_lossy());
    crate::olvasatlan_torles::fuggoben_olvasott_ujabb_kep_jelol(
        &index_ut,
        &[crate::olvasatlan_torles::FuggobenOlvasott {
            mappa: mappa.clone(),
            kepek: vec![kep.clone()],
            ujabb_kep: true,
        }],
    )
    .map_err(|hiba| hiba.to_string())?;

    let kiirva = crate::olvasatlan_torles::teszt_kilepo_iras_jelzo(&index_ut);
    p.app.window().dispatch_event(WindowEvent::CloseRequested);
    kiirva
        .recv_timeout(Duration::from_secs(10))
        .map_err(|hiba| format!("a kilépő szál nem írt: {hiba}"))?;
    oldalsav_felulet::esemenyhurokkal_kilepes(|| Ok(()), iro.as_deref(), Some(&varakozas), None)
        .map_err(|hiba| hiba.to_string())?;

    let mentett_zar_alatt = crate::olvasatlan_torles::fuggoben_olvasott_beolvas(&index_ut);
    let _ = felold_ki.send(());
    index_zarolo
        .join()
        .map_err(|_| "az indexsort zároló szál pánikolt")?;
    varakozas.kivar();

    assert_eq!(
        mentett_zar_alatt,
        vec![crate::olvasatlan_torles::FuggobenOlvasott {
            mappa,
            kepek: vec![kep],
            ujabb_kep: true,
        }],
        "a régebbi megnyitás kilépési mentése nem törölheti az újabb U jelzőt"
    );
    Ok(())
}
