//! A rejtett nézet valódi menükattintásos próbái.

use super::Proba;
use crate::beallitas_tar::{self, BeallitasIro};
use crate::felulet_generalt::RejtettJelszoAllapot;
use crate::gyujtemeny_jelszo::{GyujtemenyAllapot, Jelszo, Lenyomat};
use crate::munkasok::{Foto, Mappa};
use slint::{ComponentHandle, Model};
use std::path::PathBuf;
use std::time::{Duration, Instant, SystemTime};

include!("../tests/data/racs_keptar_mintak.rs");

fn proba() -> Result<(Proba, PathBuf), String> {
    let gyoker = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .ancestors()
        .nth(2)
        .ok_or("nem található a munkafa gyökere")?
        .join(".tmp")
        .join(format!("pr-461-rejtett-{}", std::process::id()));
    if gyoker.exists() {
        std::fs::remove_dir_all(&gyoker).map_err(|hiba| hiba.to_string())?;
    }
    std::fs::create_dir_all(&gyoker).map_err(|hiba| hiba.to_string())?;
    let proba = Proba::uj_beallitassal(680, Some(BeallitasIro::indit(gyoker.clone())))?;
    proba
        .kezelo
        .allapot
        .borrow_mut()
        .rejtettek_beallit(std::collections::HashSet::from([PathBuf::from(
            "album/2.jpg",
        )]));
    Ok((proba, gyoker))
}

fn mentes_megvarasa(proba: &Proba) {
    if let Some(iro) = proba.kezelo.oldalsav_kezelo.borrow().iro.as_ref() {
        assert!(iro.varj_hataridovel(Duration::from_secs(2)));
    }
}

fn rejtett_menupont_kattintasa(proba: &mut Proba) -> Result<(), String> {
    let menu = proba.app.global::<crate::MenuAllapot>();
    let hely = menu
        .get_panelek()
        .iter()
        .enumerate()
        .find_map(|(panel, adat)| {
            adat.tetelek
                .iter()
                .position(|tetel| tetel.azonosito == "menuViewHidden")
                .map(|sor| (panel as i32, sor as i32))
        })
        .ok_or("hiányzik a Rejtett képek menüpont")?;
    proba.menupontok.borrow_mut().clear();
    menu.invoke_nyisd(2);
    let hatarido = Instant::now() + Duration::from_secs(3);
    loop {
        proba.menut_rajzol();
        let pont = proba
            .menupontok
            .borrow()
            .iter()
            .find(|(panel, sor, ..)| (*panel, *sor) == hely)
            .copied();
        if let Some((_, _, x, y, szelesseg, magassag)) = pont {
            proba.kattint(x + szelesseg / 2.0, y + magassag / 2.0, &[]);
            return Ok(());
        }
        if Instant::now() >= hatarido {
            return Err("a Rejtett képek menüpont nem rajzolódott ki".to_owned());
        }
        std::thread::sleep(Duration::from_millis(50));
    }
}

fn jelszo_gomb_helye(proba: &Proba) -> Result<(f32, f32, f32, f32), String> {
    use slint::private_unstable_api::re_exports::{
        vtable::VRc, ItemRc, ItemTreeNode, TouchArea, WindowInner,
    };

    slint::platform::update_timers_and_animations();
    proba.ablak.request_redraw();
    let mut puffer = vec![slint::Rgb8Pixel::default(); 1000 * proba.ablak.size().height as usize];
    proba.ablak.draw_if_needed(|rajzolo| {
        rajzolo.render(&mut puffer, 1000);
    });
    let ablak = proba.ablak.size();
    // A párbeszéd 432x204 px-es teljes dobozához és a gomb Slint-geometriájához igazodik.
    let vart_x = ((ablak.width as f32 - 432.0) / 2.0).max(12.0) + 6.0;
    let vart_y = ((ablak.height as f32 - 204.0) / 2.0 + 30.0).max(42.0) + 7.0 + 96.0;
    let komponens = WindowInner::from_pub(proba.app.window()).component();
    let komponens_pin = VRc::borrow_pin(&komponens);
    komponens_pin
        .as_ref()
        .get_item_tree()
        .as_slice()
        .iter()
        .enumerate()
        .filter_map(|(index, csomopont)| {
            if !matches!(csomopont, ItemTreeNode::Item { .. }) {
                return None;
            }
            let elem = ItemRc::new(komponens.clone(), u32::try_from(index).ok()?);
            elem.downcast::<TouchArea>()?;
            let geometria = elem.geometry();
            let eredet = elem.map_to_window(geometria.origin);
            (geometria.size.width == 78.0
                && geometria.size.height == 29.0
                && (eredet.x - vart_x).abs() < 1.0
                && (eredet.y - vart_y).abs() < 1.0)
                .then_some((
                    eredet.x,
                    eredet.y,
                    geometria.size.width,
                    geometria.size.height,
                ))
        })
        .next()
        .ok_or_else(|| {
            format!("a jelszópárbeszéd Megnyitás gombja nem található itt: {vart_x},{vart_y}")
        })
}

fn jelszo_gombra_kattint(proba: &mut Proba) -> Result<(), String> {
    let (x, y, szelesseg, magassag) = jelszo_gomb_helye(proba)?;
    proba.kattint(x + szelesseg / 2.0, y + magassag / 2.0, &[]);
    Ok(())
}

fn jelszo_megse_gomb_helye(proba: &Proba) -> Result<(f32, f32, f32, f32), String> {
    use slint::private_unstable_api::re_exports::{
        vtable::VRc, ItemRc, ItemTreeNode, TouchArea, WindowInner,
    };

    let komponens = WindowInner::from_pub(proba.app.window()).component();
    let komponens_pin = VRc::borrow_pin(&komponens);
    komponens_pin
        .as_ref()
        .get_item_tree()
        .as_slice()
        .iter()
        .enumerate()
        .filter_map(|(index, csomopont)| {
            if !matches!(csomopont, ItemTreeNode::Item { .. }) {
                return None;
            }
            let elem = ItemRc::new(komponens.clone(), u32::try_from(index).ok()?);
            elem.downcast::<TouchArea>()?;
            let geometria = elem.geometry();
            if geometria.size.width != 80.0 || geometria.size.height != 27.0 {
                return None;
            }
            let eredet = elem.map_to_window(geometria.origin);
            Some((
                eredet.x,
                eredet.y,
                geometria.size.width,
                geometria.size.height,
            ))
        })
        .next()
        .ok_or_else(|| "a jelszópárbeszéd Mégse gombjának kattintási területe hiányzik".to_owned())
}

fn racsban_latszo_nevek(proba: &Proba) -> Vec<String> {
    let sorok = proba.app.get_sorok();
    let idk: Vec<usize> = (0..sorok.row_count())
        .filter_map(|i| sorok.row_data(i))
        .flat_map(|sor| {
            (0..sor.cellak.row_count())
                .filter_map(|c| sor.cellak.row_data(c))
                .filter_map(|cella| usize::try_from(cella.id).ok())
                .collect::<Vec<_>>()
        })
        .collect();
    let allapot = proba.kezelo.allapot.borrow();
    idk.into_iter()
        .filter_map(|id| allapot.fotok.get(id))
        .filter_map(|foto| foto.ut.file_name())
        .map(|nev| nev.to_string_lossy().into_owned())
        .collect()
}

fn mappalistaban_latszo_utak(proba: &Proba) -> Vec<String> {
    let mappak = proba.app.get_mappak();
    (0..mappak.row_count())
        .filter_map(|i| mappak.row_data(i))
        .filter(|mappa| mappa.fajta.as_str() == "folder")
        .map(|mappa| mappa.ut.to_string())
        .collect()
}

fn mappalistat_feltolt(proba: &mut Proba) {
    let lathato_ut = PathBuf::from("mappak/lathato");
    let rejtett_ut = PathBuf::from("mappak/rejtett");
    let mappak = [
        Mappa {
            ut: lathato_ut.clone(),
            nev: "lathato".to_owned(),
            fotok: vec![Foto {
                ut: lathato_ut.join("testver.jpg"),
                meret: 1,
                mtime_ns: 0,
            }],
        },
        Mappa {
            ut: rejtett_ut.clone(),
            nev: "rejtett".to_owned(),
            fotok: vec![Foto {
                ut: rejtett_ut.join("titkos.jpg"),
                meret: 1,
                mtime_ns: 0,
            }],
        },
    ];
    let mut oldalsav = proba.kezelo.oldalsav_kezelo.borrow_mut();
    oldalsav.alkalmaz_mappak(&proba.app, &mappak);
    oldalsav.rejtett_mappak_beallit(&proba.app, std::collections::HashSet::from([rejtett_ut]));
    oldalsav.rejtettek_latszanak(&proba.app, false);
}

fn jelszo_ellenorzes_megvarasa(proba: &mut Proba) -> Result<(), String> {
    let hatarido = Instant::now() + Duration::from_secs(3);
    let felulet = proba.app.global::<RejtettJelszoAllapot>();
    let mut elindult = felulet.get_folyamatban();
    loop {
        elindult |= felulet.get_folyamatban();
        proba.kezelo.utem(&proba.app);
        elindult |= felulet.get_folyamatban();
        if elindult && !felulet.get_folyamatban() {
            return Ok(());
        }
        if Instant::now() >= hatarido {
            return Err(if elindult {
                "a jelszó ellenőrzése nem fejeződött be".to_owned()
            } else {
                "a valódi kattintás nem indította el a jelszó ellenőrzését".to_owned()
            });
        }
        std::thread::sleep(Duration::from_millis(50));
    }
}

#[test]
fn a_rejtett_kepek_menu_kattintasa_a_racsban_lathatova_teszi_es_elmenti() -> Result<(), String> {
    let (mut proba, gyoker) = proba()?;
    let _tak = Torles(&gyoker);
    mappalistat_feltolt(&mut proba);
    let allapot = std::rc::Rc::clone(&proba.kezelo.allapot);
    assert_eq!(allapot.borrow().lathato_db(), 5);
    let kezdo_racs = racsban_latszo_nevek(&proba);
    assert_eq!(kezdo_racs.len(), 5);
    assert!(!kezdo_racs.iter().any(|nev| nev == "2.jpg"));
    assert_eq!(mappalistaban_latszo_utak(&proba), ["mappak/lathato"]);
    assert!(!proba
        .app
        .global::<RejtettJelszoAllapot>()
        .get_rejtettek_latszanak());

    for magassag in [675, 680, 685] {
        proba
            .ablak
            .set_size(slint::PhysicalSize::new(1000, magassag));
        rejtett_menupont_kattintasa(&mut proba)?;
        assert!(proba
            .app
            .global::<RejtettJelszoAllapot>()
            .get_rejtettek_latszanak());
        assert_eq!(allapot.borrow().lathato_db(), 6);
        let latszo_racs = racsban_latszo_nevek(&proba);
        assert_eq!(latszo_racs.len(), 6);
        assert!(latszo_racs.iter().any(|nev| nev == "2.jpg"));
        let mut latszo_mappak = mappalistaban_latszo_utak(&proba);
        latszo_mappak.sort();
        assert_eq!(latszo_mappak, ["mappak/lathato", "mappak/rejtett"]);
        mentes_megvarasa(&proba);
        assert_eq!(
            beallitas_tar::beolvas(&gyoker)
                .rejtettek_latszanak
                .as_deref(),
            Some("true")
        );

        rejtett_menupont_kattintasa(&mut proba)?;
        assert!(!proba
            .app
            .global::<RejtettJelszoAllapot>()
            .get_rejtettek_latszanak());
        assert_eq!(allapot.borrow().lathato_db(), 5);
        let rejtett_racs = racsban_latszo_nevek(&proba);
        assert_eq!(rejtett_racs.len(), 5);
        assert!(!rejtett_racs.iter().any(|nev| nev == "2.jpg"));
        assert_eq!(mappalistaban_latszo_utak(&proba), ["mappak/lathato"]);
        mentes_megvarasa(&proba);
        assert_eq!(
            beallitas_tar::beolvas(&gyoker)
                .rejtettek_latszanak
                .as_deref(),
            Some("false")
        );
    }
    Ok(())
}

#[test]
fn a_rejtett_kepek_menu_az_albumracsban_is_szuri_a_rejtett_kepeket() -> Result<(), String> {
    let (mut proba, gyoker) = proba()?;
    let _tak = Torles(&gyoker);
    let adatok = crate::albumlista::AlbumMappaAdat {
        albumok: vec![crate::albumlista::AlbumDefinicio::uj(
            "album-461",
            Some("Album"),
        )],
        fotok: (0..6)
            .map(|index| crate::albumlista::AlbumFotoAdat {
                ut: PathBuf::from(format!("album/{index}.jpg")),
                modositva_ns: 0,
                felvetel_mp: None,
                kezi_datum_mp: None,
                csillagos: false,
                album_tokenek: vec!["album-461".to_owned()],
                albumorder: None,
            })
            .collect(),
    };
    let lista = crate::albumlista::osszeallit(&[adatok], 0).rejtettekkel(
        std::collections::HashSet::from([PathBuf::from("album/2.jpg")]),
    );
    let oldalsav = std::rc::Rc::clone(&proba.kezelo.oldalsav_kezelo);
    let modell = std::rc::Rc::clone(&proba.kezelo.modell);
    oldalsav.borrow_mut().albumok.alkalmaz(&proba.app, lista);
    let mut allapot = proba.kezelo.allapot.borrow_mut();
    oldalsav.borrow_mut().albumok.album_valasztas(
        &proba.app,
        &mut allapot,
        &mut proba.kezelo.kijeloles,
        &modell,
        "album-461",
    );
    assert_eq!(allapot.lathato_db(), 5);
    drop(allapot);

    for magassag in [675, 680, 685] {
        proba
            .ablak
            .set_size(slint::PhysicalSize::new(1000, magassag));
        rejtett_menupont_kattintasa(&mut proba)?;
        assert_eq!(proba.kezelo.allapot.borrow().lathato_db(), 6);
        rejtett_menupont_kattintasa(&mut proba)?;
        assert_eq!(proba.kezelo.allapot.borrow().lathato_db(), 5);
    }
    Ok(())
}

#[test]
fn indulaskor_betolti_a_rejtett_jelszot_es_a_tarolt_kapcsolot() -> Result<(), String> {
    let (mut proba, gyoker) = proba()?;
    let _tak = Torles(&gyoker);
    let lenyomat = Lenyomat::picasa(&Jelszo::uj("titok"));
    std::fs::write(
        gyoker.join(beallitas_tar::BEALLITAS_FAJL),
        format!(
            "view/showHidden=true\nview/hiddenPasswordHash={}\n",
            lenyomat.szoveg()
        ),
    )
    .map_err(|hiba| hiba.to_string())?;
    let indulo = crate::munkasok::InduloBeallitas {
        tarolt: beallitas_tar::beolvas(&gyoker),
        ..crate::munkasok::InduloBeallitas::default()
    };

    crate::felulet::racs_felulet::alkalmaz_indulo_beallitas(&mut proba.kezelo, &proba.app, indulo);

    assert_eq!(
        proba.kezelo.rejtett_jelszo.borrow().lenyomat.szoveg(),
        lenyomat.szoveg()
    );
    assert!(!proba
        .app
        .global::<RejtettJelszoAllapot>()
        .get_rejtettek_latszanak());
    assert_eq!(proba.kezelo.allapot.borrow().lathato_db(), 5);
    mentes_megvarasa(&proba);
    assert_eq!(
        beallitas_tar::beolvas(&gyoker)
            .rejtettek_latszanak
            .as_deref(),
        Some("true"),
        "a zárolt indulás nem törölheti a tárolt kapcsolót"
    );

    rejtett_menupont_kattintasa(&mut proba)?;
    assert!(proba.app.global::<RejtettJelszoAllapot>().get_nyitva());
    Ok(())
}

#[test]
fn jelszoablak_megnyitasa_utan_azonnal_a_jelszo_mezobe_lehet_gepelni() -> Result<(), String> {
    let (mut proba, gyoker) = proba()?;
    let _tak = Torles(&gyoker);
    *proba.kezelo.rejtett_jelszo.borrow_mut() = GyujtemenyAllapot {
        lenyomat: Lenyomat::picasa(&Jelszo::uj("titok")),
        ..GyujtemenyAllapot::default()
    };

    rejtett_menupont_kattintasa(&mut proba)?;
    jelszo_gomb_helye(&proba)?;
    proba
        .app
        .window()
        .dispatch_event(slint::platform::WindowEvent::KeyPressed { text: "x".into() });
    proba
        .app
        .window()
        .dispatch_event(slint::platform::WindowEvent::KeyReleased { text: "x".into() });

    assert_eq!(
        proba
            .app
            .global::<RejtettJelszoAllapot>()
            .get_jelszo()
            .as_str(),
        "x",
        "a megnyitott jelszókapu nem adta a billentyűfókuszt a jelszómezőnek"
    );
    Ok(())
}

#[test]
fn a_jelszo_zarasa_a_lathatosagi_jelzotol_fuggetlenul_kikapcsolja_a_tarolt_nezetet(
) -> Result<(), String> {
    let (mut proba, gyoker) = proba()?;
    let _tak = Torles(&gyoker);
    crate::felulet::rejtett_kepek_felulet::indulo_beallitas(
        &mut proba.kezelo,
        &proba.app,
        (Some("true".to_owned()), None),
    );
    assert!(proba
        .app
        .global::<RejtettJelszoAllapot>()
        .get_rejtettek_latszanak());

    *proba.kezelo.rejtett_jelszo.borrow_mut() = GyujtemenyAllapot {
        lenyomat: Lenyomat::picasa(&Jelszo::uj("titok")),
        ..GyujtemenyAllapot::default()
    };
    proba.kezelo.rejtett_tarolt = false;
    proba
        .felulet_ki
        .send(super::FeluletiEsemeny::RejtettJelszoImport)
        .map_err(|hiba| hiba.to_string())?;
    proba.kezelo.utem(&proba.app);

    assert!(!proba
        .app
        .global::<RejtettJelszoAllapot>()
        .get_rejtettek_latszanak());
    assert_eq!(proba.kezelo.allapot.borrow().lathato_db(), 5);
    mentes_megvarasa(&proba);
    assert_eq!(
        beallitas_tar::beolvas(&gyoker)
            .rejtettek_latszanak
            .as_deref(),
        Some("false")
    );
    Ok(())
}

#[test]
fn a_kapcsolo_hatterben_ujraolvassa_a_rejtett_mappakat() -> Result<(), String> {
    let (mut proba, gyorstar) = proba()?;
    let _tak = Torles(&gyorstar);
    let mappa_ut = gyorstar.join("konyvtar").join("rejtett");
    std::fs::create_dir_all(&mappa_ut).map_err(|hiba| hiba.to_string())?;
    std::fs::write(
        mappa_ut.join(".picasa.ini"),
        "[Picasa]\nP2category=Hidden Folders\n",
    )
    .map_err(|hiba| hiba.to_string())?;
    let foto_ut = mappa_ut.join("kep.png");
    image::RgbImage::from_pixel(2, 2, image::Rgb([30, 60, 90]))
        .save(&foto_ut)
        .map_err(|hiba| hiba.to_string())?;
    let metaadat = std::fs::metadata(&foto_ut).map_err(|hiba| hiba.to_string())?;
    let mappa = Mappa {
        ut: mappa_ut.clone(),
        nev: "rejtett".to_owned(),
        fotok: vec![Foto {
            ut: foto_ut,
            meret: metaadat.len(),
            mtime_ns: 0,
        }],
    };
    let testver_ut = gyorstar.join("konyvtar").join("testver");
    std::fs::create_dir_all(&testver_ut).map_err(|hiba| hiba.to_string())?;
    let testver_foto = testver_ut.join("lathato.png");
    image::RgbImage::from_pixel(2, 2, image::Rgb([90, 60, 30]))
        .save(&testver_foto)
        .map_err(|hiba| hiba.to_string())?;
    let testver_meta = std::fs::metadata(&testver_foto).map_err(|hiba| hiba.to_string())?;
    let testver = Mappa {
        ut: testver_ut.clone(),
        nev: "testver".to_owned(),
        fotok: vec![Foto {
            ut: testver_foto,
            meret: testver_meta.len(),
            mtime_ns: 0,
        }],
    };
    crate::albumok_olvasas::AlbumForras::uj(&gyorstar).olvas(std::slice::from_ref(&mappa));
    proba.kezelo.gyorstar = Some(gyorstar.clone());
    proba
        .kezelo
        .oldalsav_kezelo
        .borrow_mut()
        .alkalmaz_mappak(&proba.app, &[mappa.clone(), testver]);
    proba
        .kezelo
        .oldalsav_kezelo
        .borrow_mut()
        .rejtett_mappak_beallit(&proba.app, std::collections::HashSet::from([mappa.ut]));
    assert_eq!(proba.app.get_mappak().row_count(), 1);
    assert_eq!(
        mappalistaban_latszo_utak(&proba),
        [testver_ut.to_string_lossy()]
    );

    rejtett_menupont_kattintasa(&mut proba)?;
    let hatarido = Instant::now() + Duration::from_secs(3);
    while proba.app.get_mappak().row_count() != 2 {
        proba.kezelo.utem(&proba.app);
        if Instant::now() >= hatarido {
            return Err(
                "a bekapcsolt ág nem mutatta meg a rejtett mappát a testvér mellett".to_owned(),
            );
        }
        std::thread::sleep(Duration::from_millis(50));
    }
    assert!(mappalistaban_latszo_utak(&proba)
        .iter()
        .any(|ut| ut.ends_with("rejtett")));
    rejtett_menupont_kattintasa(&mut proba)?;
    let hatarido = Instant::now() + Duration::from_secs(3);
    while proba.app.get_mappak().row_count() != 1 {
        proba.kezelo.utem(&proba.app);
        if Instant::now() >= hatarido {
            return Err(
                "kikapcsolás után a rejtett mappa látható maradt a testvér mellett".to_owned(),
            );
        }
        std::thread::sleep(Duration::from_millis(50));
    }
    assert_eq!(
        mappalistaban_latszo_utak(&proba),
        [testver_ut.to_string_lossy()]
    );
    Ok(())
}

#[test]
fn indulaskor_a_rejtett_mappak_nem_jelennek_meg_a_mappalistaban() -> Result<(), String> {
    let (mut proba, gyorstar) = proba()?;
    let _tak = Torles(&gyorstar);
    let konyvtar = gyorstar.with_file_name(format!("pr-461-konyvtar-{}", std::process::id()));
    if konyvtar.exists() {
        std::fs::remove_dir_all(&konyvtar).map_err(|hiba| hiba.to_string())?;
    }
    std::fs::create_dir_all(&konyvtar).map_err(|hiba| hiba.to_string())?;
    let _konyvtar_tak = Torles(&konyvtar);
    let gyoker = konyvtar.join("konyvtar");
    let rejtett = gyoker.join("rejtett");
    let lathato = gyoker.join("lathato");
    std::fs::create_dir_all(&rejtett).map_err(|hiba| hiba.to_string())?;
    std::fs::create_dir_all(&lathato).map_err(|hiba| hiba.to_string())?;
    std::fs::write(
        rejtett.join(".picasa.ini"),
        "[Picasa]\nP2category=Hidden Folders\n",
    )
    .map_err(|hiba| hiba.to_string())?;
    let foto_ut = rejtett.join("kep.png");
    image::RgbImage::from_pixel(2, 2, image::Rgb([30, 60, 90]))
        .save(&foto_ut)
        .map_err(|hiba| hiba.to_string())?;
    image::RgbImage::from_pixel(2, 2, image::Rgb([90, 60, 30]))
        .save(lathato.join("testver.png"))
        .map_err(|hiba| hiba.to_string())?;
    proba.kezelo.gyorstar = Some(gyorstar.clone());
    proba.kezelo.indulo.kesz = false;

    crate::munkasok::indit_indulo_beolvasas_nezetre(
        gyoker,
        gyorstar.clone(),
        gyorstar.join("arcok.tsv"),
        proba.kezelo.eredmeny_kuldo().clone(),
    );

    let hatarido = Instant::now() + Duration::from_secs(5);
    while !proba.kezelo.indulo.kesz || !proba.kezelo.mappa_sor.is_empty() {
        proba.kezelo.utem(&proba.app);
        if Instant::now() >= hatarido {
            return Err("a képtár induló feldolgozása időtúllépéssel leállt".to_owned());
        }
        std::thread::sleep(Duration::from_millis(50));
    }
    let rejtett_mappak = crate::albumok_olvasas::rejtett_mappak_ujraolvasasa(&gyorstar)?;
    assert!(
        rejtett_mappak.contains(&rejtett),
        "a próba könyvtárát az index nem jelölte rejtettnek: {rejtett_mappak:?}"
    );
    assert_eq!(
        proba.app.get_mappak().row_count(),
        1,
        "a látható testvérmappa sem jelent meg"
    );
    assert_eq!(
        mappalistaban_latszo_utak(&proba),
        [lathato.to_string_lossy()],
        "indulás után a rejtett mappa látható maradt a testvér mellett"
    );
    Ok(())
}

#[test]
fn a_jelszoablak_megse_gombja_nem_kapcsolja_be_a_rejtetteket() -> Result<(), String> {
    let (mut proba, gyoker) = proba()?;
    let _tak = Torles(&gyoker);
    *proba.kezelo.rejtett_jelszo.borrow_mut() = GyujtemenyAllapot {
        lenyomat: Lenyomat::picasa(&Jelszo::uj("titok")),
        ..GyujtemenyAllapot::default()
    };
    rejtett_menupont_kattintasa(&mut proba)?;
    let (x, y, szelesseg, magassag) = jelszo_megse_gomb_helye(&proba)?;
    proba.kattint(x + szelesseg / 2.0, y + magassag / 2.0, &[]);
    proba.kezelo.utem(&proba.app);

    assert!(!proba.app.global::<RejtettJelszoAllapot>().get_nyitva());
    assert!(!proba
        .app
        .global::<RejtettJelszoAllapot>()
        .get_rejtettek_latszanak());
    assert_eq!(proba.kezelo.allapot.borrow().lathato_db(), 5);
    Ok(())
}

#[test]
fn a_jelszoablak_esce_nem_kapcsolja_be_a_rejtetteket() -> Result<(), String> {
    let (mut proba, gyoker) = proba()?;
    let _tak = Torles(&gyoker);
    *proba.kezelo.rejtett_jelszo.borrow_mut() = GyujtemenyAllapot {
        lenyomat: Lenyomat::picasa(&Jelszo::uj("titok")),
        ..GyujtemenyAllapot::default()
    };
    rejtett_menupont_kattintasa(&mut proba)?;
    proba
        .app
        .window()
        .dispatch_event(slint::platform::WindowEvent::KeyPressed {
            text: slint::platform::Key::Escape.into(),
        });
    proba
        .app
        .window()
        .dispatch_event(slint::platform::WindowEvent::KeyReleased {
            text: slint::platform::Key::Escape.into(),
        });
    slint::platform::update_timers_and_animations();
    proba.kezelo.utem(&proba.app);

    assert!(!proba.app.global::<RejtettJelszoAllapot>().get_nyitva());
    assert!(!proba
        .app
        .global::<RejtettJelszoAllapot>()
        .get_rejtettek_latszanak());
    assert_eq!(proba.kezelo.allapot.borrow().lathato_db(), 5);
    Ok(())
}

#[test]
fn a_rejtett_racs_es_jelszo_kapu_kepernyokepe_a_picasapyval_egyezik() -> Result<(), String> {
    let munkafa = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .ancestors()
        .nth(2)
        .ok_or("nem található a munkafa gyökere")?
        .to_path_buf();
    let alap = munkafa
        .join(".tmp")
        .join(format!("pr-461-kepernyokep-{}", std::process::id()));
    if alap.exists() {
        std::fs::remove_dir_all(&alap).map_err(|hiba| hiba.to_string())?;
    }
    std::fs::create_dir_all(&alap).map_err(|hiba| hiba.to_string())?;
    let _tak = Torles(&alap);
    let keptar = alap.join("keptar");
    let gyorstar = alap.join("gyorstar");
    for minta in RACS_MINTA_KEPEK {
        let cel = keptar.join(minta.ut);
        if let Some(szulo) = cel.parent() {
            std::fs::create_dir_all(szulo).map_err(|hiba| hiba.to_string())?;
        }
        std::fs::write(&cel, hex_bajtok(minta.hexa)?).map_err(|hiba| hiba.to_string())?;
        std::fs::File::options()
            .write(true)
            .open(&cel)
            .and_then(|fajl| {
                fajl.set_modified(SystemTime::UNIX_EPOCH + Duration::from_secs(minta.mtime))
            })
            .map_err(|hiba| hiba.to_string())?;
    }
    std::fs::write(
        keptar.join("2024-nyar").join(".picasa.ini"),
        "[kep-0.jpg]\nhidden=yes\n",
    )
    .map_err(|hiba| hiba.to_string())?;
    std::fs::write(
        keptar.join("2025-tel").join(".picasa.ini"),
        "[Picasa]\nP2category=Hidden Folders\n",
    )
    .map_err(|hiba| hiba.to_string())?;

    let picasapy_meres = munkafa.join(".meres/picasapy-rejtett");
    let picasapy_racs = picasapy_meres.join("picasapy-rejtett-racs.png");
    let picasapy_kapu = picasapy_meres.join("picasapy-jelszo-kapu.png");
    if !picasapy_racs.is_file() || !picasapy_kapu.is_file() {
        return Err("hiányzik a futtatott PicasaPy rejtett nézetének képe".to_owned());
    }

    let racs_gyorstar = gyorstar.join("racs");
    beallitas_tar::kiir(
        &racs_gyorstar,
        &[
            (
                crate::mappalista_nezet::KULCS_FA_NEZET,
                crate::mappalista_nezet::TaroltErtek::Logikai(false),
            ),
            (
                crate::mappalista_nezet::KULCS_RENDEZES,
                crate::mappalista_nezet::TaroltErtek::Szoveg("name".to_owned()),
            ),
            (
                beallitas_tar::KULCS_REJTETT_KEPEK,
                crate::mappalista_nezet::TaroltErtek::Logikai(true),
            ),
        ],
    )?;
    let racs_kimenet = gyorstar.join("picarust-rejtett-racs.png");
    let racs_cel = kepernyokep_cel(&keptar, &racs_gyorstar, &racs_kimenet);
    crate::kepernyokep::keszit(&racs_cel)?;
    let racs_elteres = felulethuseg_merese("rejtett-racs", &racs_kimenet, &picasapy_racs)?;
    let kapu_gyorstar = gyorstar.join("kapu");
    let lenyomat = Lenyomat::picasa(&Jelszo::uj("titok"));
    beallitas_tar::kiir(
        &kapu_gyorstar,
        &[
            (
                crate::mappalista_nezet::KULCS_FA_NEZET,
                crate::mappalista_nezet::TaroltErtek::Logikai(false),
            ),
            (
                crate::mappalista_nezet::KULCS_RENDEZES,
                crate::mappalista_nezet::TaroltErtek::Szoveg("name".to_owned()),
            ),
            (
                beallitas_tar::KULCS_REJTETT_KEPEK,
                crate::mappalista_nezet::TaroltErtek::Logikai(true),
            ),
            (
                beallitas_tar::KULCS_REJTETT_JELSZO,
                crate::mappalista_nezet::TaroltErtek::Szoveg(lenyomat.szoveg().to_owned()),
            ),
        ],
    )?;
    let kapu_kimenet = gyorstar.join("picarust-jelszo-kapu.png");
    let kapu_cel = kepernyokep_cel(&keptar, &kapu_gyorstar, &kapu_kimenet);
    crate::kepernyokep::keszit_rejtett_jelszo_kapu(&kapu_cel)?;
    let kapu_elteres = felulethuseg_merese("jelszo-kapu", &kapu_kimenet, &picasapy_kapu)?;
    if !racs_elteres.egyezik(0.05) || !kapu_elteres.egyezik(0.05) {
        return Err(format!(
            "felülethűségi eltérés meghaladja az 5%-ot: rács={}/{}, jelszókapu={}/{}",
            racs_elteres.eltero_pixel,
            racs_elteres.osszes_pixel,
            kapu_elteres.eltero_pixel,
            kapu_elteres.osszes_pixel
        ));
    }
    Ok(())
}

fn kepernyokep_cel(
    keptar: &std::path::Path,
    gyorstar: &std::path::Path,
    kimenet: &std::path::Path,
) -> crate::kepernyokep::KepernyokepCel {
    crate::kepernyokep::KepernyokepCel {
        gyoker: keptar.to_path_buf(),
        gyorstar: gyorstar.to_path_buf(),
        kimenet: kimenet.to_path_buf(),
        szelesseg: 1000,
        magassag: 680,
        aktiv_mappa: Some(0),
        allapot: None,
        nezo_id: None,
        kereses: None,
        kijelolt: None,
        cella_meret: 144,
        // A PicasaPy mérés utolsó beállított módja a felbontás.
        felirat_mod: "resolution".to_owned(),
    }
}

fn hex_bajtok(szoveg: &str) -> Result<Vec<u8>, String> {
    let bajtok = szoveg.as_bytes();
    if !bajtok.len().is_multiple_of(2) {
        return Err("páratlan hosszú hexa adat".to_owned());
    }
    bajtok
        .as_chunks::<2>()
        .0
        .iter()
        .map(|par| {
            let par = std::str::from_utf8(par).map_err(|hiba| hiba.to_string())?;
            u8::from_str_radix(par, 16).map_err(|hiba| hiba.to_string())
        })
        .collect()
}

fn felulethuseg_merese(
    nev: &str,
    rust: &std::path::Path,
    picasapy: &std::path::Path,
) -> Result<crate::kepernyokep::KepElteres, String> {
    let elteres = crate::kepernyokep::png_osszevetese(rust, picasapy, 64)?;
    use std::io::Write;
    writeln!(
        std::io::stdout(),
        "FELULETHUSEG: {nev} terulet=0,0,1000x680 kuszob=64 eltero={}/{}",
        elteres.eltero_pixel,
        elteres.osszes_pixel
    )
    .map_err(|hiba| hiba.to_string())?;
    Ok(elteres)
}

#[test]
fn a_jelszokapu_a_helytelent_elutasitja_es_kikapcsolas_utan_feloldva_marad() -> Result<(), String> {
    let (mut proba, gyoker) = proba()?;
    let _tak = Torles(&gyoker);
    *proba.kezelo.rejtett_jelszo.borrow_mut() = GyujtemenyAllapot {
        lenyomat: Lenyomat::picasa(&Jelszo::uj("titok")),
        ..GyujtemenyAllapot::default()
    };

    for (index, magassag) in [675, 680, 685].into_iter().enumerate() {
        if index > 0 {
            proba.kezelo.rejtett_jelszo.borrow_mut().feloldva = false;
            crate::felulet::rejtett_kepek_felulet::indulo_beallitas(
                &mut proba.kezelo,
                &proba.app,
                (Some("false".to_owned()), None),
            );
        }
        proba
            .ablak
            .set_size(slint::PhysicalSize::new(1000, magassag));
        rejtett_menupont_kattintasa(&mut proba)?;
        assert!(
            proba.app.global::<RejtettJelszoAllapot>().get_nyitva(),
            "jelszó nélkül a kapu nem nyílt meg"
        );
        assert_eq!(proba.kezelo.allapot.borrow().lathato_db(), 5);

        proba
            .app
            .global::<RejtettJelszoAllapot>()
            .set_jelszo("hibas".into());
        jelszo_gombra_kattint(&mut proba)?;
        jelszo_ellenorzes_megvarasa(&mut proba)?;
        assert!(
            proba.app.global::<RejtettJelszoAllapot>().get_nyitva(),
            "a hibás jelszó bezárta a kaput"
        );
        assert!(!proba
            .app
            .global::<RejtettJelszoAllapot>()
            .get_rejtettek_latszanak());
        assert_eq!(proba.kezelo.allapot.borrow().lathato_db(), 5);

        proba
            .app
            .global::<RejtettJelszoAllapot>()
            .set_jelszo("titok".into());
        jelszo_gombra_kattint(&mut proba)?;
        jelszo_ellenorzes_megvarasa(&mut proba)?;
        assert!(
            !proba.app.global::<RejtettJelszoAllapot>().get_nyitva(),
            "a helyes jelszó nem zárta be a kaput"
        );
        assert!(proba
            .app
            .global::<RejtettJelszoAllapot>()
            .get_rejtettek_latszanak());
        assert_eq!(proba.kezelo.allapot.borrow().lathato_db(), 6);
        mentes_megvarasa(&proba);

        rejtett_menupont_kattintasa(&mut proba)?;
        assert!(!proba
            .app
            .global::<RejtettJelszoAllapot>()
            .get_rejtettek_latszanak());
        assert!(
            proba.kezelo.rejtett_jelszo.borrow().feloldva,
            "a kikapcsolás a PicasaPy-tól eltérően visszazárta a jelszót"
        );
        mentes_megvarasa(&proba);
        assert_eq!(
            beallitas_tar::beolvas(&gyoker)
                .rejtettek_latszanak
                .as_deref(),
            Some("false")
        );

        rejtett_menupont_kattintasa(&mut proba)?;
        assert!(proba
            .app
            .global::<RejtettJelszoAllapot>()
            .get_rejtettek_latszanak());
        assert!(
            !proba.app.global::<RejtettJelszoAllapot>().get_nyitva(),
            "a már feloldott jelszót újra kérte"
        );
        rejtett_menupont_kattintasa(&mut proba)?;
    }
    Ok(())
}

struct Torles<'a>(&'a std::path::Path);

impl Drop for Torles<'_> {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(self.0);
    }
}
