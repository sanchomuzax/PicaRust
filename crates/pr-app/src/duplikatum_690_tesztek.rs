use std::collections::{HashMap, HashSet};
use std::ffi::OsStr;
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{mpsc, Arc};
use std::time::{Duration, Instant};

use image::{ImageFormat, Rgb, RgbImage};
use pr_index::Index;
use slint::{ComponentHandle, Model};

use super::belso_tesztek::MunkaMappa;
use super::hatter::{
    belyegkepek_adagokban, igazoltan_atkerult, keres_hatterszalon, vedett_belyegek, HatokorCel,
    KepAdat,
};
use super::{CsoportAllapot, DuplikatumKezelo, HatterUzenet, MuveletKerelem};
use crate::felulet::felulet_indulo::InduloAllapot;
use crate::felulet::racs_tesztek::Proba;
use crate::felulet_generalt::DuplikatumAllapot;
use crate::munkasok::INDEX_FAJL;
use crate::racsmodell::Allapot;
use crate::ures_allapot::tesztek::probaablak;

fn csoport(utak: Vec<PathBuf>) -> CsoportAllapot {
    CsoportAllapot {
        tavolsag: None,
        kivalasztott: 0,
        utak,
    }
}
fn varj(mut feltetel: impl FnMut() -> bool) -> Result<(), String> {
    let hatarido = Instant::now() + Duration::from_secs(10);
    while !feltetel() {
        if Instant::now() >= hatarido {
            return Err("időtúllépés".to_owned());
        }
        std::thread::sleep(Duration::from_millis(2));
    }
    Ok(())
}
fn kesz(generacio: u64, megszakitva: bool) -> HatterUzenet {
    HatterUzenet::KeresesKesz {
        generacio,
        pontos: Vec::new(),
        hasonlo: Vec::new(),
        megszakitva,
        hiba: None,
        belyegek: HashMap::new(),
    }
}

#[test]
fn a_talalat_elobb_jo_mint_a_belyegkepek() -> Result<(), String> {
    let munka = MunkaMappa::uj("talalat-elobb")?;
    let minta =
        Path::new(env!("CARGO_MANIFEST_DIR")).join("referencia/picasapy-dedup/minta/a1.jpg");
    let mut kepek = Vec::new();
    for nev in ["a1.jpg", "a2.jpg"] {
        let ut = munka.0.join(nev);
        fs::copy(&minta, &ut).map_err(|h| h.to_string())?;
        let adat = fs::metadata(&ut).map_err(|h| h.to_string())?;
        kepek.push(KepAdat {
            ut,
            mtime_ns: pr_scan::modositasi_ido_ns(&adat),
            meret: adat.len(),
        });
    }
    let (ki, be) = mpsc::channel();
    let stop = Arc::new(AtomicBool::new(false));
    keres_hatterszalon(1, HatokorCel::Kijeloles(kepek), false, None, stop, ki);
    let uzenetek: Vec<_> = be.try_iter().collect();
    let hely = |keres: bool| {
        uzenetek.iter().position(|u| {
            matches!(u, HatterUzenet::KeresesKesz { .. }) == keres
                && matches!(u, HatterUzenet::Belyegek { .. }) != keres
        })
    };
    assert!(
        hely(true) < hely(false),
        "a sorrend rossz: {}",
        uzenetek.len()
    );
    assert!(
        uzenetek.iter().any(|u| matches!(u,
            HatterUzenet::KeresesKesz { pontos, belyegek, .. }
            if pontos.len() == 1 && belyegek.is_empty())),
        "a találat nem bélyegkép nélkül érkezett"
    );
    Ok(())
}

#[test]
fn a_sorban_allo_keres_eltunt_megtartandoja_uzenetet_ad() -> Result<(), String> {
    let munka = MunkaMappa::uj("atfedo-keres")?;
    let (marad, masik) = (munka.0.join("marad.jpg"), munka.0.join("masik.jpg"));
    fs::write(&marad, b"kep").map_err(|h| h.to_string())?;
    fs::write(&masik, b"kep").map_err(|h| h.to_string())?;
    let (_ablak, app) = probaablak()?;
    let mut kezelo = DuplikatumKezelo::uj(&app);
    kezelo.muvelet_folyamatban = true;
    let kerelem = |megtartando: PathBuf, torlendok: Vec<PathBuf>| MuveletKerelem {
        megtartando,
        torlendok,
        kukaba: false,
        gyorstar: None,
    };
    let kozos = PathBuf::from("kozos.jpg");
    kezelo.varakozo_muveletek.extend([
        kerelem(marad.clone(), vec![kozos.clone(), masik.clone()]),
        kerelem(kozos.clone(), vec![munka.0.join("harmadik.jpg")]),
        kerelem(marad.clone(), vec![kozos.clone()]),
    ]);
    kezelo
        .hatter_ki
        .send(HatterUzenet::MuveletKesz {
            feloldott: HashSet::from([kozos.clone()]),
            hibak: Vec::new(),
            frissek: Vec::new(),
        })
        .map_err(|h| h.to_string())?;
    kezelo.utem(&app);
    assert!(kezelo.varakozo_muveletek.is_empty());
    assert!(!kezelo.mar_kert(&csoport(vec![marad, kozos.clone()])));
    assert_eq!(
        app.global::<DuplikatumAllapot>().get_hiba_szoveg().as_str(),
        format!(
            "A megtartandó fájl nem található, a csoport változatlan maradt: {}",
            kozos.display()
        )
    );
    varj(|| {
        kezelo.utem(&app);
        !kezelo.muvelet_folyamatban
    })?;
    assert!(!masik.exists(), "a másik törlendő nem került át");
    Ok(())
}

#[test]
fn a_megszakitott_kereses_utan_a_szerkesztett_belyegkep_potlodik() -> Result<(), String> {
    let munka = MunkaMappa::uj("megszakitott-belyeg")?;
    let ut = munka.0.join("kep.png");
    RgbImage::from_fn(160, 80, |x, _| Rgb([x as u8, 30, 30]))
        .save_with_format(&ut, ImageFormat::Png)
        .map_err(|h| h.to_string())?;
    fs::write(
        munka.0.join(".picasa.ini"),
        b"[kep.png]\r\nfilters=bw=1;\r\nrotate=rotate(1)\r\n",
    )
    .map_err(|h| h.to_string())?;
    let adat = fs::metadata(&ut).map_err(|h| h.to_string())?;
    let (_ablak, app) = probaablak()?;
    let mut kezelo = DuplikatumKezelo::uj(&app);
    kezelo.generacio = 5;
    kezelo.gyorstar = Some(munka.0.join("gyorstar"));
    kezelo.kulcsok = HashMap::from([(ut.clone(), (pr_scan::modositasi_ido_ns(&adat), adat.len()))]);
    kezelo.csoportok = vec![csoport(vec![ut.clone(), ut.clone()])];
    kezelo
        .hatter_ki
        .send(kesz(5, true))
        .map_err(|h| h.to_string())?;
    varj(|| {
        kezelo.utem(&app);
        kezelo.belyegek.contains_key(&ut)
    })?;
    let kep = &kezelo.belyegek[&ut];
    assert!(kep.size().height > kep.size().width);
    Ok(())
}

#[test]
fn a_megse_a_kesz_kereses_utan_nem_allitja_le_a_belyegkepeket() -> Result<(), String> {
    let (_ablak, app) = probaablak()?;
    let mut kezelo = DuplikatumKezelo::uj(&app);
    let stop = Arc::new(AtomicBool::new(false));
    kezelo.megszakit = Some(Arc::clone(&stop));
    kezelo.megse();
    assert!(!stop.load(Ordering::SeqCst));
    kezelo.keres_folyamatban = true;
    kezelo.megse();
    assert!(stop.load(Ordering::SeqCst));
    vedett_belyegek(|| std::panic::resume_unwind(Box::new("próba")));
    Ok(())
}

#[test]
fn a_kesobb_erkezo_belyegkep_a_meglevo_sorba_kerul() -> Result<(), String> {
    let (_ablak, app) = probaablak()?;
    let mut kezelo = DuplikatumKezelo::uj(&app);
    let ut = PathBuf::from("kep.jpg");
    kezelo.csoportok = vec![csoport(vec![ut.clone(), PathBuf::from("masik.jpg")])];
    kezelo.slint_csoportok_frissit(&app);
    let g = app.global::<DuplikatumAllapot>();
    let elotte = g.get_csoportok();
    kezelo
        .hatter_ki
        .send(HatterUzenet::Belyegek {
            generacio: kezelo.generacio,
            belyegek: HashMap::from([(
                ut,
                pr_thumbs::belyegkep::Pixelek {
                    szel: 8,
                    mag: 8,
                    rgb: [220, 30, 40].repeat(64),
                },
            )]),
        })
        .map_err(|h| h.to_string())?;
    kezelo.utem(&app);
    assert!(
        g.get_csoportok() == elotte,
        "a csoportok listája kicserélődött"
    );
    let sor = elotte.row_data(0).ok_or("nincs csoport")?;
    let meret = |i| sor.kepek.row_data(i).map(|kep| kep.belyegkep.size().width);
    assert_eq!((meret(0), meret(1)), (Some(8), Some(0)));
    Ok(())
}

#[test]
fn a_nyitott_parbeszed_felirata_koveti_a_kijelolest() -> Result<(), String> {
    let mut proba = Proba::uj(680)?;
    let g = proba.app.global::<DuplikatumAllapot>();
    let kijelolt_cellak = |proba: &Proba| -> Vec<usize> {
        (0..6)
            .filter(|&i| {
                proba
                    .kezelo
                    .modell
                    .row_data(1 + i / 4)
                    .and_then(|sor| sor.cellak.row_data(i % 4))
                    .is_some_and(|cella| cella.kijelolt)
            })
            .collect()
    };

    // Zárt párbeszédnél a `kijeloles_kovetese` nem írja felül a feliratot.
    g.set_kijeloles_felirat("marad".into());
    proba.app.invoke_kep_kattintas(0, false, false);
    proba.app.invoke_kep_kattintas(1, true, false);
    proba.kezelo.utem(&proba.app);
    assert_eq!(kijelolt_cellak(&proba), vec![0, 1]);
    assert_eq!(g.get_kijeloles_felirat().as_str(), "marad");

    // Nyitott párbeszédnél a `kijeloles_kovetese` a rács valódi kijelölését követi.
    proba.app.invoke_kijeloles_torles();
    proba.kezelo.utem(&proba.app);
    g.invoke_nyitas_kerve();
    proba.kezelo.utem(&proba.app);
    assert!(g.get_nyitva());
    assert_eq!(g.get_kijeloles_felirat().as_str(), "Kijelölt képek (nincs)");

    for (muvelet, vart_kijelolt, vart_felirat) in [
        (Some((0, false)), vec![0], "Kijelölt képek (nincs)"),
        (Some((1, true)), vec![0, 1], "Kijelölt képek (2)"),
        (Some((2, true)), vec![0, 1, 2], "Kijelölt képek (3)"),
        (None, vec![], "Kijelölt képek (nincs)"),
    ] {
        match muvelet {
            Some((id, ctrl)) => proba.app.invoke_kep_kattintas(id, ctrl, false),
            None => proba.app.invoke_kijeloles_torles(),
        }
        proba.kezelo.utem(&proba.app);
        assert_eq!(kijelolt_cellak(&proba), vart_kijelolt);
        assert_eq!(g.get_kijeloles_felirat().as_str(), vart_felirat);
    }

    g.invoke_bezaras_kerve();
    proba.kezelo.utem(&proba.app);
    Ok(())
}

fn felig_sikerult_athelyezes_proba(mappa_nev: &str, mozgo_nev: &OsStr) -> Result<(), String> {
    let munka = MunkaMappa::uj(mappa_nev)?;
    let lib = munka.0.join("Képtár");
    let gyorstar = munka.0.join("gyorstar");
    let mappa = lib.join("Mappa");
    fs::create_dir_all(&mappa).map_err(|h| h.to_string())?;
    fs::create_dir_all(&gyorstar).map_err(|h| h.to_string())?;

    let marad = mappa.join("marad.jpg");
    let mozgo = mappa.join(mozgo_nev);
    for ut in [&marad, &mozgo] {
        fs::write(ut, b"kep").map_err(|h| h.to_string())?;
    }
    let ini_tartalom = format!("[{}]\r\nstar=yes\r\n", mozgo_nev.to_string_lossy());
    fs::write(mappa.join(".picasa.ini"), ini_tartalom.as_bytes()).map_err(|h| h.to_string())?;

    // a célmappa ini-je helyén mappa áll: a kép átkerül, az adatai nem írhatók ki
    let cel = mappa.join(crate::duplikatum::DUPLIKATUMOK_ALMAPPA);
    fs::create_dir_all(cel.join(".picasa.ini").join("tele")).map_err(|h| h.to_string())?;

    let kezd_mappak = pr_scan::fa_beolvas(&lib);
    let mut index = Index::megnyit(&gyorstar.join(INDEX_FAJL)).map_err(|h| h.to_string())?;
    index.frissit(&kezd_mappak).map_err(|h| h.to_string())?;
    drop(index);

    let mut proba = Proba::uj_gyorstarral(680, gyorstar.clone())?;
    let munkak = Arc::clone(&proba.kezelo.munkak);
    *proba.kezelo.allapot.borrow_mut() = Allapot::uj(4, munkak);
    proba.kezelo.modell.ujraepit();
    proba.kezelo.indulo = InduloAllapot::default();
    proba
        .kezelo
        .olvasd_be(&gyorstar, std::slice::from_ref(&lib), true);
    proba
        .kezelo
        .varj_indulora(&proba.app, Duration::from_secs(15))?;

    proba.kezelo.duplikatum.csoportok = vec![csoport(vec![marad.clone(), mozgo.clone()])];
    proba.kezelo.duplikatum.slint_csoportok_frissit(&proba.app);
    proba
        .kezelo
        .duplikatum
        .duplikatumok_mappaba(&proba.app, 0, Some(&gyorstar));

    varj(|| {
        proba.kezelo.duplikatum.utem(&proba.app);
        !proba.kezelo.duplikatum.muvelet_folyamatban
    })?;

    let cel_fajl = cel.join(mozgo_nev);
    assert!(
        !mozgo.exists() && cel_fajl.is_file(),
        "a fájl nem került át a célba"
    );
    assert!(
        proba.kezelo.duplikatum.csoportok.is_empty(),
        "az elvitt kép a csoportban maradt"
    );
    assert_eq!(
        proba
            .app
            .global::<DuplikatumAllapot>()
            .get_csoportok()
            .row_count(),
        0,
        "a felületi csoportlista nem ürült ki"
    );
    let hiba = proba.app.global::<DuplikatumAllapot>().get_hiba_szoveg();
    assert!(!hiba.is_empty(), "az adatok hibája nem látszik");

    let friss_kepek: HashSet<PathBuf> = proba
        .kezelo
        .duplikatum
        .frissek
        .iter()
        .flat_map(|(_, mappak)| {
            mappak
                .iter()
                .flat_map(|m| m.fotok.iter().map(|f| f.ut.clone()))
        })
        .collect();
    assert_eq!(
        friss_kepek,
        HashSet::from([marad.clone(), cel_fajl.clone()]),
        "a frissített képek listája nem egyezik"
    );

    // A főablak üteme átveszi a frissített mappákat, így a rács is frissül.
    proba.kezelo.utem(&proba.app);
    let racs_kepek: HashSet<PathBuf> = proba
        .kezelo
        .allapot
        .borrow()
        .fotok
        .iter()
        .map(|f| f.ut.clone())
        .collect();
    assert_eq!(
        racs_kepek,
        HashSet::from([marad.clone(), cel_fajl.clone()]),
        "a rács nem frissült a félig sikerült áthelyezés után"
    );

    let index = Index::megnyit(&gyorstar.join(INDEX_FAJL)).map_err(|h| h.to_string())?;
    let index_kepek: HashSet<PathBuf> = index
        .osszes_kep(true)
        .map_err(|h| h.to_string())?
        .into_iter()
        .map(|k| k.ut)
        .collect();
    assert_eq!(
        index_kepek,
        HashSet::from([marad, cel_fajl]),
        "az index nem frissült a félig sikerült áthelyezés után"
    );
    Ok(())
}

#[test]
fn a_felig_sikerult_athelyezes_utan_a_kep_kikerul_a_csoportbol() -> Result<(), String> {
    felig_sikerult_athelyezes_proba("felig-athelyezett", OsStr::new("mozgo.jpg"))
}

#[cfg(unix)]
#[test]
fn a_felig_sikerult_athelyezes_nem_utf8_fajlnevnel_is_frissiti_a_listat() -> Result<(), String> {
    use std::os::unix::ffi::OsStrExt;
    felig_sikerult_athelyezes_proba(
        "felig-athelyezett-nem-utf8",
        OsStr::from_bytes(b"mozgo-\xff.jpg"),
    )
}

#[test]
fn a_belyegkepek_a_csoportok_sorrendjeben_tolodnek() -> Result<(), String> {
    let munka = MunkaMappa::uj("belyeg-sorrend")?;
    let minta =
        Path::new(env!("CARGO_MANIFEST_DIR")).join("referencia/picasapy-dedup/minta/a1.jpg");
    // fordított névsorrend: az első adag az első nyolc út, nem a névsor eleje
    let utak: Vec<PathBuf> = (0..10)
        .map(|i| {
            let ut = munka.0.join(format!("kep{:02}.jpg", 9 - i));
            fs::copy(&minta, &ut).map_err(|h| h.to_string())?;
            Ok(ut)
        })
        .collect::<Result<_, String>>()?;
    let mut adagok: Vec<HashSet<PathBuf>> = Vec::new();
    let teljes = belyegkepek_adagokban(
        &utak,
        &HashMap::new(),
        None,
        || false,
        |adag| adagok.push(adag.into_keys().collect()),
    );
    assert!(teljes);
    assert_eq!(adagok.len(), 2, "nem két adag érkezett");
    assert_eq!(adagok[0], utak[..8].iter().cloned().collect());
    assert_eq!(adagok[1], utak[8..].iter().cloned().collect());
    Ok(())
}

#[test]
fn csak_az_igazoltan_atkerult_kep_kerul_ki_a_listabol() -> Result<(), String> {
    let munka = MunkaMappa::uj("igazolt-atkerules")?;
    let ut = munka.0.join("mozgo.jpg");
    fs::write(&ut, b"kep").map_err(|h| h.to_string())?;
    assert!(
        !igazoltan_atkerult(&ut, false),
        "a helyén álló kép átkerült képnek látszik"
    );
    fs::remove_file(&ut).map_err(|h| h.to_string())?;
    assert!(
        !igazoltan_atkerult(&ut, false),
        "leszakadt meghajtónál is kikerülne a kép"
    );
    let cel = munka.0.join(crate::duplikatum::DUPLIKATUMOK_ALMAPPA);
    fs::create_dir_all(&cel).map_err(|h| h.to_string())?;
    fs::write(cel.join("mozgo.jpg"), b"kep").map_err(|h| h.to_string())?;
    assert!(
        igazoltan_atkerult(&ut, false),
        "az átkerült kép nem igazolt"
    );
    assert!(
        !igazoltan_atkerult(&ut, true),
        "kukába törlésnél is igazolna"
    );
    Ok(())
}

#[test]
fn a_megtartando_kattintas_a_gorgetett_sort_nem_ugratja_vissza() -> Result<(), String> {
    use slint::platform::{PointerEventButton, WindowEvent};
    use slint::{LogicalPosition, Rgb8Pixel};
    let (ablak, app) = probaablak()?;
    let mut kezelo = DuplikatumKezelo::uj(&app);
    kezelo.csoportok = vec![csoport(
        (0..12)
            .map(|i| PathBuf::from(format!("kep{i}.jpg")))
            .collect(),
    )];
    kezelo.slint_csoportok_frissit(&app);
    let g = app.global::<DuplikatumAllapot>();
    g.set_hatokor_index(1);
    g.set_nyitva(true);
    let rajz = |ablak: &slint::platform::software_renderer::MinimalSoftwareWindow| {
        slint::platform::update_timers_and_animations();
        let mut puffer = vec![Rgb8Pixel::default(); 1000 * 680];
        ablak.request_redraw();
        ablak.draw_if_needed(|r| {
            r.render(&mut puffer, 1000);
        });
        puffer
    };
    let esemenyt = |x: f32, fajta: u8| {
        let position = LogicalPosition::new(x, 250.0);
        let button = PointerEventButton::Left;
        app.window().dispatch_event(match fajta {
            0 => WindowEvent::PointerPressed { position, button },
            1 => WindowEvent::PointerMoved { position },
            _ => WindowEvent::PointerReleased { position, button },
        });
        slint::platform::update_timers_and_animations();
    };
    rajz(&ablak);
    app.window().dispatch_event(WindowEvent::PointerScrolled {
        position: LogicalPosition::new(400.0, 250.0),
        delta_x: -300.0,
        delta_y: 0.0,
    });
    slint::platform::update_timers_and_animations();
    let gorgetett = rajz(&ablak);
    esemenyt(230.0, 0);
    esemenyt(230.0, 2);
    let Some(super::DuplikatumEsemeny::Megtartando(ci, ki)) = kezelo.kovetkezo_esemeny() else {
        return Err("a kattintás nem választott megtartandó képet".to_owned());
    };
    assert!(ki > 0, "a sor nem mozdult el, a {ki}. kép jött");
    kezelo.megtartando(&app, ci, ki);
    assert_eq!(kezelo.csoportok[0].kivalasztott, ki as usize);
    let kattintott = rajz(&ablak);
    let eltero = (220..300)
        .flat_map(|y| (330..790).map(move |x| y * 1000 + x))
        .filter(|&i| gorgetett[i] != kattintott[i])
        .count();
    assert_eq!(eltero, 0, "a sor elmozdult a kattintásra");
    // eltűnt csoport után a következő, ugyancsak hosszú sor az első képénél kezdődik
    let uj_utak = (0..16).map(|i| PathBuf::from(format!("uj{i:02}.jpg")));
    kezelo.csoportok = vec![csoport(uj_utak.collect())];
    kezelo.slint_csoportok_frissit(&app);
    rajz(&ablak);
    esemenyt(230.0, 0);
    esemenyt(230.0, 2);
    let Some(super::DuplikatumEsemeny::Megtartando(ci, ki)) = kezelo.kovetkezo_esemeny() else {
        return Err("az új soron a kattintás nem választott képet".to_owned());
    };
    assert_eq!((ci, ki), (0, 0), "az új sor örökölte az előző görgetését");
    Ok(())
}
