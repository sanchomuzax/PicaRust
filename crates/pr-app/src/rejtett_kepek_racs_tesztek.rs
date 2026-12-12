//! A rejtett nézet valódi menükattintásos próbái.

use super::Proba;
use crate::beallitas_tar::{self, BeallitasIro};
use crate::gyujtemeny_jelszo::{GyujtemenyAllapot, Jelszo, Lenyomat};
use crate::munkasok::{Foto, Mappa};
use crate::felulet_generalt::RejtettJelszoAllapot;
use slint::{ComponentHandle, Model};
use std::path::PathBuf;
use std::time::{Duration, Instant};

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
        .rejtettek_beallit(std::collections::HashSet::from([PathBuf::from("album/2.jpg")]));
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
    // A párbeszéd 420 px-es doboza és a 92x29 px-es Megnyitás-gomb helye a Slint-elrendezésből.
    let vart_x = ((ablak.width as f32 - 420.0) / 2.0).max(12.0) + 14.0 + 300.0;
    let vart_y = ((ablak.height as f32 - 190.0) / 2.0).max(12.0) + 12.0 + 91.0;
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
            (geometria.size.width == 92.0
                && geometria.size.height == 29.0
                && (eredet.x - vart_x).abs() < 1.0
                && (eredet.y - vart_y).abs() < 1.0)
                .then(|| {
                    (
                        eredet.x,
                        eredet.y,
                        geometria.size.width,
                        geometria.size.height,
                    )
                })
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
    let allapot = std::rc::Rc::clone(&proba.kezelo.allapot);
    assert_eq!(allapot.borrow().lathato_db(), 5);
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
        mentes_megvarasa(&proba);
        assert_eq!(
            beallitas_tar::beolvas(&gyoker).rejtettek_latszanak.as_deref(),
            Some("true")
        );

        rejtett_menupont_kattintasa(&mut proba)?;
        assert!(!proba
            .app
            .global::<RejtettJelszoAllapot>()
            .get_rejtettek_latszanak());
        assert_eq!(allapot.borrow().lathato_db(), 5);
        mentes_megvarasa(&proba);
        assert_eq!(
            beallitas_tar::beolvas(&gyoker).rejtettek_latszanak.as_deref(),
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
        albumok: vec![crate::albumlista::AlbumDefinicio::uj("album-461", Some("Album"))],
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
        beallitas_tar::beolvas(&gyoker).rejtettek_latszanak.as_deref(),
        Some("true"),
        "a zárolt indulás nem törölheti a tárolt kapcsolót"
    );

    rejtett_menupont_kattintasa(&mut proba)?;
    assert!(proba
        .app
        .global::<RejtettJelszoAllapot>()
        .get_nyitva());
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
    crate::albumok_olvasas::AlbumForras::uj(&gyorstar).olvas(std::slice::from_ref(&mappa));
    proba.kezelo.gyorstar = Some(gyorstar.clone());
    proba
        .kezelo
        .oldalsav_kezelo
        .borrow_mut()
        .alkalmaz_mappak(&proba.app, std::slice::from_ref(&mappa));
    assert_eq!(proba.app.get_mappak().row_count(), 1);

    rejtett_menupont_kattintasa(&mut proba)?;
    rejtett_menupont_kattintasa(&mut proba)?;
    let hatarido = Instant::now() + Duration::from_secs(3);
    while proba.app.get_mappak().row_count() != 0 {
        proba.kezelo.utem(&proba.app);
        if Instant::now() >= hatarido {
            return Err("a háttérben újraolvasott rejtett mappa látható maradt".to_owned());
        }
        std::thread::sleep(Duration::from_millis(50));
    }
    Ok(())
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
            proba
                .app
                .global::<RejtettJelszoAllapot>()
                .get_nyitva(),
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
            proba
                .app
                .global::<RejtettJelszoAllapot>()
                .get_nyitva(),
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
            !proba
                .app
                .global::<RejtettJelszoAllapot>()
                .get_nyitva(),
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
            beallitas_tar::beolvas(&gyoker).rejtettek_latszanak.as_deref(),
            Some("false")
        );

        rejtett_menupont_kattintasa(&mut proba)?;
        assert!(proba
            .app
            .global::<RejtettJelszoAllapot>()
            .get_rejtettek_latszanak());
        assert!(
            !proba
                .app
                .global::<RejtettJelszoAllapot>()
                .get_nyitva(),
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
