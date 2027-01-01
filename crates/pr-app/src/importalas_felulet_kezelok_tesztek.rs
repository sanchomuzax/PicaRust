use super::super::tesztek::{billentyu, fajl_rendszer_proba, kattint, Eredmeny};
use crate::exportalas::{exportal_jelzo, uj_leallitas_jelzo, Beallitasok};
use crate::felulet::csoportos_szerkesztes_felulet::{
    bekot_kezelo, jelek::Csillagozas, teszt_kovetkezo_munkat_lassit,
};
use crate::felulet::racs_felulet::FeluletiEsemeny;
use crate::felulet::racs_tesztek::Proba;
use crate::felulet_generalt::ImportalasAllapot;
use crate::{AthelyezesAllapot, MenuAllapot};
use slint::platform::{Key, WindowEvent};
use slint::ComponentHandle;
use std::fs;
use std::sync::Arc;
/// Kilépési kérdés futó háttérmunka alatt, állapotra várva, folyamatszintű zár nélkül (#1007).
#[test]
fn a_futo_hattermunka_kozbeni_ablakbezaras_megerositest_ker() -> Eredmeny {
    let (_tar, keptar, gyorstar, mut p) = fajl_rendszer_proba("fut-hatter-bezaras")?;
    let album = keptar.join("Album1");
    fn imp(p: &Proba) -> ImportalasAllapot<'_> {
        p.app.global::<ImportalasAllapot>()
    }
    fn kerdes(p: &Proba) -> bool {
        imp(p).get_foablak_bezaras_kerdes()
    }
    let bezar = |p: &mut Proba| p.app.window().dispatch_event(WindowEvent::CloseRequested);
    let olvas = |ut: &std::path::Path| fs::read_to_string(ut).map_err(|e| e.to_string());
    let latszik = |p: &Proba| p.app.window().is_visible();
    let ir = |ut: &std::path::Path, sz: &str| fs::write(ut, sz).map_err(|e| e.to_string());
    // nyitott célválasztó mellett még nem fut semmi: nincs kérdés (#1007)
    p.app.global::<AthelyezesAllapot>().set_mappa_mozog(true);
    super::mappa_valasztas_allit(true);
    bezar(&mut p);
    assert!(!kerdes(&p) && !latszik(&p), "választó alatt kérdezett");
    super::mappa_valasztas_allit(false);
    let _ = p.app.window().show();
    imp(&p).set_nyitva(true);
    imp(&p).set_all_engedelyezett(true);
    bezar(&mut p);
    assert!(imp(&p).get_bezaras_elotti_kerdes(), "nincs kérdés");
    imp(&p).invoke_bezaras_elotti_kilepes();
    assert!(kerdes(&p) && latszik(&p), "nincs kérdés");
    billentyu(&mut p, Key::Escape, false);
    assert!(!kerdes(&p) && !imp(&p).get_nyitva(), "Esc");
    imp(&p).set_nyitva(false);
    imp(&p).set_all_engedelyezett(false);
    p.app.global::<AthelyezesAllapot>().set_mappa_mozog(false);
    // futó export: a haladás jelzi az indulást és állapotra vár, nem időre
    fs::copy(album.join("dup1.jpg"), album.join("dup2.jpg")).map_err(|e| e.to_string())?;
    let (forras, cel) = (keptar.join("export-forras"), keptar.join("export-cel"));
    for mappa in [&forras, &cel] {
        fs::create_dir_all(mappa).map_err(|e| e.to_string())?;
    }
    for nev in ["k00.jpg", "k01.jpg"] {
        fs::copy(album.join("dup1.jpg"), forras.join(nev)).map_err(|e| e.to_string())?;
    }
    ir(&forras.join(".picasa.ini"), "[k00.jpg]\ncaption=Első\n")?;
    ir(&cel.join("k01.jpg"), "régi tartalom")?;
    ir(
        &cel.join(".picasa.ini"),
        "[k01.jpg]\ncaption=Régi felirat\n",
    )?;
    let (indult_ki, indult_be) = std::sync::mpsc::channel();
    let (enged_ki, enged_be) = std::sync::mpsc::channel();
    let jelzo = uj_leallitas_jelzo();
    let szal = {
        let (cel, utak) = (
            cel.clone(),
            vec![forras.join("k00.jpg"), forras.join("k01.jpg")],
        );
        std::thread::spawn(move || {
            let mut haladas = |kesz: usize, _: usize| {
                if kesz == 1 {
                    let _ = indult_ki.send(());
                    let _ = enged_be.recv();
                }
            };
            exportal_jelzo(
                utak,
                None,
                &cel,
                &Beallitasok::default(),
                true,
                &mut haladas,
                jelzo,
            )
        })
    };
    indult_be.recv().map_err(|e| e.to_string())?;
    p.app
        .global::<MenuAllapot>()
        .invoke_valasztva("menuFileExit".into());
    assert!(kerdes(&p), "nincs kérdés");
    kattint(&mut p, 631.0, 445.0);
    assert!(!kerdes(&p) && latszik(&p), "Folytatás");
    bezar(&mut p);
    kattint(&mut p, 542.0, 445.0);
    assert!(!latszik(&p), "Kilépés most");
    enged_ki.send(()).map_err(|e| e.to_string())?;
    let j = szal
        .join()
        .map_err(|_| "az export szála elszállt".to_owned())?;
    assert_eq!(j.kesz.len(), 1, "nem állt le kép határán");
    assert!(
        olvas(&cel.join("k01.jpg"))? == "régi tartalom",
        "régi fájl elveszett"
    );
    let ini = olvas(&cel.join(".picasa.ini"))?;
    assert!(
        ini.contains("caption=Első") && ini.contains("Régi felirat"),
        "{ini}"
    );
    assert!(!cel.join(".picasa.ini.bak").exists(), ".bak maradt");
    // szépia két mappában fut, mögötte melegítés vár: kilépéskor mindkettő befejeződik
    let _ = p.app.window().show();
    let album2 = keptar.join("Album2");
    fs::create_dir_all(&album2).map_err(|e| e.to_string())?;
    fs::copy(album.join("dup1.jpg"), album2.join("dup2.jpg")).map_err(|e| e.to_string())?;
    p.kezelo.allapot.borrow_mut().hozzaad(
        crate::munkasok::Mappa {
            ut: album2.clone(),
            nev: "Album2".into(),
            fotok: vec![crate::munkasok::Foto {
                ut: album2.join("dup2.jpg"),
                meret: 1,
                mtime_ns: 0,
            }],
        },
        1,
    );
    let orzo = bekot_kezelo(&p.app, &p.kezelo, &gyorstar);
    p.kezelo.kijeloles.kattintas(0, false, false, None);
    p.kezelo.kijeloles.kattintas(1, true, false, None);
    p.kezelo.kijeloles_frissites(&p.app);
    p.kezelo.utem(&p.app);
    let (indult_ki, indult_be) = std::sync::mpsc::channel();
    let (enged_ki, enged_be) = std::sync::mpsc::channel();
    teszt_kovetkezo_munkat_lassit(indult_ki, enged_be);
    p.app
        .global::<MenuAllapot>()
        .invoke_csoportos_kerve("menuBatchSepia".into());
    indult_be.recv().map_err(|e| e.to_string())?;
    p.app
        .global::<MenuAllapot>()
        .invoke_csoportos_kerve("menuBatchWarmify".into());
    bezar(&mut p);
    assert!(kerdes(&p), "nincs kérdés");
    kattint(&mut p, 542.0, 445.0);
    assert!(!latszik(&p), "Kilépés most");
    enged_ki.send(()).map_err(|e| e.to_string())?;
    drop(orzo);
    for mappa in [&album, &album2] {
        let ini = olvas(&mappa.join(".picasa.ini"))?;
        assert!(ini.contains("sepia=1;") && ini.contains("warm=1;"), "{ini}");
    }
    // valódi, blokkolt mappaáthelyezés mögött sorban álló csillagozás az új helyre íródik
    let _ = p.app.window().show();
    let cel_mappa = keptar.join("Cel");
    fs::create_dir_all(&cel_mappa).map_err(|e| e.to_string())?;
    let orzo = bekot_kezelo(&p.app, &p.kezelo, &gyorstar);
    p.kezelo.kijeloles.kattintas(0, false, false, None);
    p.kezelo.kijeloles_frissites(&p.app);
    p.kezelo.utem(&p.app);
    let (indult_ki, indult_be) = std::sync::mpsc::channel();
    let (enged_ki, enged_be) = std::sync::mpsc::channel();
    teszt_kovetkezo_munkat_lassit(indult_ki, enged_be);
    p.app
        .global::<MenuAllapot>()
        .invoke_csoportos_kerve("menuBatchBlackWhite".into());
    indult_be.recv().map_err(|e| e.to_string())?;
    let valasztott = cel_mappa.clone();
    p.kezelo
        .athelyezes
        .teszt_mappa_valaszto(Arc::new(move |_: &str, _: &str| {
            // a nyitott választó alatt a program a csillagozást elutasítja, nem állítja sorba
            std::thread::sleep(std::time::Duration::from_millis(200));
            Ok(Some(valasztott.clone()))
        }));
    p.kezelo
        .mappa_athelyezes_kerelem(&p.app, album.clone(), false);
    let hatarido = std::time::Instant::now() + std::time::Duration::from_secs(20);
    while !p.kezelo.athelyezes.teszt_mappa_mozgat() {
        assert!(
            std::time::Instant::now() < hatarido,
            "a célválasztó nem zárult le"
        );
        std::thread::sleep(std::time::Duration::from_millis(5));
    }
    p.kezelo.utem(&p.app);
    let _ = p
        .kezelo
        .felulet_ki
        .send(FeluletiEsemeny::CsillagozasKerelem(
            Csillagozas::Hozzaad,
            vec![album.join("dup1.jpg")],
        ));
    p.kezelo.utem(&p.app);
    bezar(&mut p);
    assert!(kerdes(&p), "nincs kérdés");
    kattint(&mut p, 542.0, 445.0);
    assert!(!latszik(&p), "Kilépés most");
    enged_ki.send(()).map_err(|e| e.to_string())?;
    drop(orzo);
    drop(p);
    let ini = olvas(&cel_mappa.join("Album1").join(".picasa.ini"))?;
    assert!(ini.contains("star=yes") && ini.contains("bw=1;"), "{ini}");
    // az eseményhurok utáni bevárás állapotra vár
    let cel2 = keptar.join("kilepes-cel");
    fs::create_dir_all(&cel2).map_err(|e| e.to_string())?;
    let (indult_ki, indult_be) = std::sync::mpsc::channel();
    let (enged_ki, enged_be) = std::sync::mpsc::channel();
    let jelzo = uj_leallitas_jelzo();
    let szal = {
        let (cel2, utak) = (cel2.clone(), vec![album2.join("dup2.jpg")]);
        std::thread::spawn(move || {
            let mut haladas = |kesz: usize, _: usize| {
                if kesz == 1 {
                    let _ = indult_ki.send(());
                    let _ = enged_be.recv();
                }
            };
            exportal_jelzo(
                utak,
                None,
                &cel2,
                &Beallitasok::default(),
                true,
                &mut haladas,
                jelzo,
            )
        })
    };
    let enged = std::thread::spawn(move || {
        let _ = indult_be.recv();
        let _ = enged_ki.send(());
    });
    super::esemenyhurokkal_kilepes_importtal(|| Ok(()), None, None, None, None)
        .map_err(|e| e.to_string())?;
    let _ = enged.join();
    let j = szal
        .join()
        .map_err(|_| "az export szála elszállt".to_owned())?;
    assert_eq!(j.kesz.len(), 1, "az export nem fejeződött be");
    Ok(())
}
