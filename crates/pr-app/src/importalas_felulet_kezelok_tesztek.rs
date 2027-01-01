use super::super::tesztek::{billentyu, fajl_rendszer_proba, kattint, Eredmeny};
use crate::exportalas::{exportal_jelzo, uj_leallitas_jelzo, Beallitasok, JELZO_PROBA_ZAR};
use crate::felulet::athelyezes_felulet::ExportInditas;
use crate::felulet::csoportos_szerkesztes_felulet::teszt_kovetkezo_munkat_lassit;
use crate::felulet::racs_tesztek::Proba;
use crate::felulet_generalt::ImportalasAllapot;
use crate::{AthelyezesAllapot, MenuAllapot};
use slint::platform::{Key, WindowEvent};
use slint::ComponentHandle;
use std::fs;
use std::time::{Duration, Instant};
/// Kilépési kérdés futó háttérmunka alatt, felületi exporttal is (#1007).
#[test]
fn a_futo_hattermunka_kozbeni_ablakbezaras_megerositest_ker() -> Eredmeny {
    let _zar = JELZO_PROBA_ZAR.lock().unwrap_or_else(|e| e.into_inner());
    let (_tar, keptar, _gyorstar, mut p) = fajl_rendszer_proba("fut-hatter-bezaras")?;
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
    p.app.global::<AthelyezesAllapot>().set_mappa_mozog(true);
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
    fs::copy(album.join("dup1.jpg"), album.join("dup2.jpg")).map_err(|e| e.to_string())?;
    let (forras, cel) = (keptar.join("export-forras"), keptar.join("export-cel"));
    for mappa in [&forras, &cel] {
        fs::create_dir_all(mappa).map_err(|e| e.to_string())?;
    }
    let kep = image::RgbImage::from_fn(1600, 1200, |x, y| {
        image::Rgb([x as u8, y as u8, (x + y) as u8])
    });
    kep.save(forras.join("k00.jpg"))
        .map_err(|e| e.to_string())?;
    for n in 1..60 {
        fs::copy(forras.join("k00.jpg"), forras.join(format!("k{n:02}.jpg")))
            .map_err(|e| e.to_string())?;
    }
    let utak = (0..60)
        .map(|n| forras.join(format!("k{n:02}.jpg")))
        .collect();
    let ir = |ut: &std::path::Path, sz: &str| fs::write(ut, sz).map_err(|e| e.to_string());
    ir(&forras.join(".picasa.ini"), "[k00.jpg]\ncaption=Első\n")?;
    ir(&cel.join("k59.jpg"), "régi tartalom")?;
    ir(
        &cel.join(".picasa.ini"),
        "[k59.jpg]\ncaption=Régi felirat\n",
    )?;
    let beallitasok = Beallitasok {
        max_meret: Some(800),
        ..Default::default()
    };
    p.kezelo.athelyezes.export_indit(
        &p.app,
        ExportInditas {
            utak,
            cel: cel.clone(),
            hely: keptar.to_string_lossy().into_owned(),
            urithet: true,
            beallitasok,
            gyorstar: None,
        },
        true,
    );
    let veg = Instant::now() + Duration::from_secs(10);
    while !cel.join("k00.jpg").exists() {
        assert!(Instant::now() < veg, "nem indult");
        std::thread::sleep(Duration::from_millis(10));
    }
    p.app
        .global::<MenuAllapot>()
        .invoke_valasztva("menuFileExit".into());
    assert!(kerdes(&p), "nincs kérdés");
    kattint(&mut p, 631.0, 445.0);
    assert!(!kerdes(&p) && latszik(&p), "Folytatás");
    bezar(&mut p);
    kattint(&mut p, 542.0, 445.0);
    assert!(!latszik(&p), "Kilépés most");
    let _ = super::export_bevarasa(Duration::from_millis(200));
    assert!(
        super::export_bevarasa(Duration::from_secs(10)),
        "nem állt le"
    );
    assert!(
        olvas(&cel.join("k59.jpg"))? == "régi tartalom",
        "nem állt le időben"
    );
    let ini = olvas(&cel.join(".picasa.ini"))?;
    assert!(
        ini.contains("caption=Első") && ini.contains("Régi felirat"),
        "{ini}"
    );
    let _ = p.app.window().show();
    p.kep_kattintas(0, &[])?;
    p.kezelo.utem(&p.app);
    let (indult_ki, indult_be) = std::sync::mpsc::channel();
    let (enged_ki, enged_be) = std::sync::mpsc::channel();
    teszt_kovetkezo_munkat_lassit(indult_ki, enged_be);
    p.app
        .global::<MenuAllapot>()
        .invoke_csoportos_kerve("jelCsillagozas".into());
    indult_be
        .recv_timeout(Duration::from_secs(5))
        .map_err(|e| e.to_string())?;
    bezar(&mut p);
    assert!(kerdes(&p), "nincs kérdés");
    kattint(&mut p, 542.0, 445.0);
    assert!(!latszik(&p), "Kilépés most");
    enged_ki.send(()).map_err(|e| e.to_string())?;
    drop(p);
    assert!(
        olvas(&album.join(".picasa.ini"))?.contains("star=yes"),
        "nem készült el"
    );
    let cel2 = keptar.join("kilepes-cel");
    fs::create_dir_all(&cel2).map_err(|e| e.to_string())?;
    let jelzo = uj_leallitas_jelzo();
    let szal = {
        let (cel2, utak) = (
            cel2.clone(),
            vec![album.join("dup1.jpg"), album.join("dup2.jpg")],
        );
        std::thread::spawn(move || {
            let mut haladas = |kesz: usize, _: usize| {
                if kesz == 1 {
                    std::thread::sleep(Duration::from_millis(600));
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
    std::thread::sleep(Duration::from_millis(100));
    let kezdet = Instant::now();
    super::esemenyhurokkal_kilepes_importtal(|| Ok(()), None, None, None, None)
        .map_err(|e| e.to_string())?;
    assert!(
        kezdet.elapsed() >= Duration::from_millis(400),
        "nem várta be az exportot"
    );
    let j = szal
        .join()
        .map_err(|_| "az export szála elszállt".to_owned())?;
    assert_eq!(j.kesz.len(), 2, "az export nem fejeződött be");
    Ok(())
}
