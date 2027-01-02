//! A #991 második szeletének javítási próbái: hibás ékezetes SVG melletti betöltés és
//! a mappasor helyi menüjének album-nézeti szűrése.

use std::collections::HashSet;
use std::sync::atomic::{AtomicBool, Ordering as AtomicOrdering};

use pr_index::mappa_rendezes::MappaRendezesiSor;

use super::*;
use crate::albumlista::{self, AlbumDefinicio, AlbumFotoAdat, AlbumMappaAdat};
use crate::felulet::oldalsav_felulet::OldalsavKezelo;
use crate::kijeloles::Kijeloles;
use crate::mappalista_nezet::{RendszerMappak, TaroltBeallitas};
use crate::oldalsav::Valtas;
use crate::racsmodell::RacsModell;
use crate::ures_allapot::tesztek::{vagolap_ir, vagolap_olvas};
use crate::{MenuAllapot, SzovegMenuAllapot};

#[test]
fn hibas_ekezetes_svg_mellett_is_betoltodnek_a_sablonok_beallitasok_es_fiokok_991(
) -> Result<(), String> {
    let (ablak, app) = probaablak()?;
    ablak.set_size(PhysicalSize::new(1000, 680));
    let tmp = Ideiglenes::uj("hibas-svg")?;
    let gyorstar = tmp.path().join("gyorstar");
    std::fs::create_dir_all(&gyorstar).map_err(hiba)?;
    crate::beallitas_tar::kiir(
        &gyorstar,
        &[
            (KULCS_MERET, TaroltErtek::Szoveg("2".to_owned())),
            (KULCS_SABLON_ID, TaroltErtek::Szoveg("fekete".to_owned())),
        ],
    )
    .map_err(hiba)?;
    let ini = IniBeallitasTar::uj(gyorstar.clone());
    let titok = Arc::new(KozosMemoriaTitok::default());
    let tk_ment = MemoriaTitokKliens(Arc::clone(&titok));
    FtpFiokTar::uj(&ini, &tk_ment).ment("", ("Fiók", "127.0.0.1", "user", "/"), "pw")?;

    let egyeni = tmp.path().join("sablonok");
    for (mappa, svg) in [
        (
            "hibas-1",
            "<svg xmlns=\"http://www.w3.org/2000/svg\" viewBox=\"0 0 160 100\"><rect a=é/></svg>",
        ),
        (
            "hibas-2",
            "<svg xmlns=\"http://www.w3.org/2000/svg\" viewBox=\"0 0 160 100\"><rect á/></svg>",
        ),
        (
            "jo-gradiens",
            "<svg xmlns=\"http://www.w3.org/2000/svg\" viewBox=\"0 0 160 100\" width=\"160\" height=\"100\">\
             <defs><linearGradient id=\"g\"><stop offset=\"0\" stop-color=\"#2060e0\"/>\
             <stop offset=\"1\" stop-color=\"#20c060\"/></linearGradient></defs>\
             <rect x=\"0\" y=\"0\" width=\"160\" height=\"100\" fill=\"url(#g)\"/></svg>",
        ),
    ] {
        let dir = egyeni.join(mappa);
        std::fs::create_dir_all(&dir).map_err(hiba)?;
        std::fs::write(
            dir.join("index.tpl"),
            format!("#templatefile -n \"{mappa}\"\n"),
        )
        .map_err(hiba)?;
        std::fs::write(dir.join("preview.svg"), svg).map_err(hiba)?;
    }

    let (allapot, _) = teszt_mappa_allapottal(tmp.path(), "2024-nyar", 1)?;
    let tk_klon = Arc::clone(&titok);
    let vez = bekot(
        &app,
        allapot,
        None,
        WebExportKornyezet {
            gyorstar: Some(gyorstar),
            egyeni_sablon_mappa: Some(egyeni),
            titok_forras: Arc::new(move || Box::new(MemoriaTitokKliens(Arc::clone(&tk_klon)))),
            ..WebExportKornyezet::default()
        },
    );
    vegrehajt(&app, Parancs::WebExport(WebExportCel::Megnyitott), &|| {});
    varj_feltetelre(&app, &ablak, &vez, |a| {
        let f = a.global::<WebExportAllapot>();
        f.get_html_sablonok().row_count() == 10 && f.get_ftp_fiokok().row_count() == 1
    })?;

    let f = app.global::<WebExportAllapot>();
    assert_eq!(f.get_meret_index(), 2);
    assert_eq!(f.get_sablon_id().as_str(), "fekete");

    // Hibás SVG kiválasztása sem pánikol, csak üres előnézetet ad
    for hibas in ["hibas-1", "hibas-2"] {
        f.invoke_html_sablon_valasztva(hibas.into());
        vez.utem_most(&app);
        let _ = rajz(&ablak);
        assert_eq!(f.get_egyeni_elonezet().size().width, 0);
    }

    // A gradienses SVG előnézet is kirajzolódik (a Slint saját SVG-betöltőjével)
    f.invoke_html_sablon_valasztva("jo-gradiens".into());
    varj_feltetelre(&app, &ablak, &vez, |a| {
        a.global::<WebExportAllapot>()
            .get_egyeni_elonezet()
            .size()
            .width
            > 0
    })?;
    let kep = rajz(&ablak);
    let (lx, ly) = (f.get_lap_x() as u32, f.get_lap_y() as u32);
    let van_szin = (lx + 480..lx + 720)
        .step_by(8)
        .flat_map(|x| (ly + 215..ly + 360).step_by(8).map(move |y| (x, y)))
        .any(|(x, y)| {
            let p = kep.get_pixel(x, y);
            p[2] > 150 || p[1] > 150
        });
    assert!(van_szin, "a gradienses SVG előnézete nem rajzolódott ki");
    Ok(())
}

#[test]
fn mappasor_helyi_menu_export_szuri_a_zart_gyujtemeny_es_rejtett_kepeket_991() -> Result<(), String>
{
    let (ablak, app) = probaablak()?;
    ablak.set_size(PhysicalSize::new(1000, 680));
    let tmp = Ideiglenes::uj("mappasor-zart")?;
    let gyorstar = tmp.path().join("gyorstar");
    std::fs::create_dir_all(&gyorstar).map_err(hiba)?;
    let nyitott_m = tmp.path().join("nyitott-m");
    let zart_m = tmp.path().join("zart-m");
    let album_m = tmp.path().join("album-m");
    for m in [&nyitott_m, &zart_m, &album_m] {
        std::fs::create_dir_all(m).map_err(hiba)?;
    }
    let egy_kep = nyitott_m.join("lathato.jpg");
    let rejtett_kep = nyitott_m.join("rejtett.jpg");
    let zart_kep = zart_m.join("zart.jpg");
    let alb_kep = album_m.join("alb.jpg");
    for ut in [&egy_kep, &rejtett_kep, &zart_kep, &alb_kep] {
        RgbImage::from_pixel(200, 150, Rgb([50, 150, 50]))
            .save(ut)
            .map_err(hiba)?;
    }

    let mappak_model = Rc::new(slint::VecModel::default());
    let mut oldalsav = OldalsavKezelo::uj(
        &TaroltBeallitas::default(),
        Rc::clone(&mappak_model),
        RendszerMappak::default(),
        Vec::new(),
        None,
    );
    app.set_mappak(slint::ModelRc::from(mappak_model));
    app.set_albumok(slint::ModelRc::from(Rc::clone(&oldalsav.albumok.lista)));
    oldalsav.modell.frissit_adatok(vec![
        MappaRendezesiSor {
            nev: "nyitott-m".to_owned(),
            ut: nyitott_m.to_string_lossy().into_owned(),
            kep_db: 2,
            datum: None,
            osszmeret: 200,
            utolso_valtozas: 1,
            kategoria: Some("Egy".to_owned()),
        },
        MappaRendezesiSor {
            nev: "zart-m".to_owned(),
            ut: zart_m.to_string_lossy().into_owned(),
            kep_db: 1,
            datum: None,
            osszmeret: 100,
            utolso_valtozas: 1,
            kategoria: Some("Kettő".to_owned()),
        },
        MappaRendezesiSor {
            nev: "album-m".to_owned(),
            ut: album_m.to_string_lossy().into_owned(),
            kep_db: 1,
            datum: None,
            osszmeret: 100,
            utolso_valtozas: 1,
            kategoria: Some("Egy".to_owned()),
        },
    ]);
    oldalsav
        .modell
        .gyujtemeny_valtas(Valtas::Bezart("Kettő".to_owned(), true));
    let zart = oldalsav.modell.zart_mappak();
    assert_eq!(zart, HashSet::from([zart_m.clone()]));
    std::fs::write(nyitott_m.join(".picasa.ini"), "[rejtett.jpg]\nhidden=yes\n").map_err(hiba)?;

    oldalsav.albumok.albumlista = albumlista::osszeallit(
        &[AlbumMappaAdat {
            albumok: vec![AlbumDefinicio::uj("alb1", Some("Album"))],
            fotok: vec![AlbumFotoAdat {
                ut: alb_kep.clone(),
                modositva_ns: 1,
                felvetel_mp: None,
                kezi_datum_mp: None,
                csillagos: false,
                album_tokenek: vec!["alb1".to_owned()],
                albumorder: None,
            }],
        }],
        0,
    )
    .rejtettekkel(HashSet::from([rejtett_kep.clone()]));

    let mut allapot = Allapot::uj(4, Arc::new(Sorban::uj()));
    for (i, (m_ut, nev, f_utak)) in [
        (&nyitott_m, "nyitott-m", vec![egy_kep, rejtett_kep]),
        (&zart_m, "zart-m", vec![zart_kep]),
        (&album_m, "album-m", vec![alb_kep]),
    ]
    .into_iter()
    .enumerate()
    {
        let fotok = f_utak
            .into_iter()
            .map(|ut| Foto {
                ut,
                meret: 100,
                mtime_ns: 1,
            })
            .collect();
        allapot.hozzaad(
            Mappa {
                ut: m_ut.clone(),
                nev: nev.to_owned(),
                fotok,
            },
            i + 1,
        );
    }
    let allapot_rc = Rc::new(RefCell::new(allapot));
    let modell = RacsModell::uj(Rc::clone(&allapot_rc));
    let mut kijeloles = Kijeloles::default();
    oldalsav.albumok.album_valasztas(
        &app,
        &mut allapot_rc.borrow_mut(),
        &mut kijeloles,
        &modell,
        "alb1",
    );
    oldalsav.szinkronizal(&app);

    crate::menusor_felulet::bekot_kilepessel(&app, || {});
    crate::helyimenu_felulet::bekot(&app);
    let rajzoltak: Rc<RefCell<Vec<(String, f32, f32)>>> = Rc::default();
    let jegyzet = Rc::clone(&rajzoltak);
    app.global::<MenuAllapot>().on_megjelent(
        move |_, _, felirat: slint::SharedString, _, x, y, sz, m| {
            jegyzet
                .borrow_mut()
                .push((felirat.into(), x + sz / 2.0, y + m / 2.0));
        },
    );
    app.global::<MenuAllapot>().set_jelentsen(true);

    let vez = bekot(
        &app,
        allapot_rc,
        Some(Rc::new(RefCell::new(oldalsav))),
        WebExportKornyezet {
            gyorstar: Some(gyorstar),
            titok_forras: Arc::new(|| Box::new(MemoriaTitokKliens(Default::default()))),
            ..WebExportKornyezet::default()
        },
    );

    // Albumnézetben a nyitott gyűjteményhez tartozó, nem az albumban lévő mappa helyi menüjéből
    // jobb kattintással indítva csak a nem rejtett képe exportálódik.
    let _ = rajz(&ablak);
    let nyitott_str = nyitott_m.to_string_lossy();
    let m_idx = (0..app.get_mappak().row_count())
        .find(|&i| {
            app.get_mappak()
                .row_data(i)
                .is_some_and(|e| e.ut.as_str() == nyitott_str.as_ref())
        })
        .ok_or("hiányzó nyitott-m mappasor")?;
    let my = app.get_mappafejlec_y() + 33.0 + 22.0 * (m_idx as f32);
    rajzoltak.borrow_mut().clear();
    let pos = LogicalPosition::new(60.0, my);
    ablak.dispatch_event(WindowEvent::PointerMoved { position: pos });
    ablak.dispatch_event(WindowEvent::PointerPressed {
        position: pos,
        button: PointerEventButton::Right,
    });
    ablak.dispatch_event(WindowEvent::PointerReleased {
        position: pos,
        button: PointerEventButton::Right,
    });
    let _ = rajz(&ablak);
    let (_, ex, ey) = rajzoltak
        .borrow()
        .iter()
        .find(|(nev, _, _)| nev == "Exportálás HTML-oldalként...")
        .cloned()
        .ok_or("hiányzó mappasor helyi menü Exportálás HTML-oldalként...")?;
    kattint(&ablak, ex, ey);
    varj_feltetelre(&app, &ablak, &vez, |a| {
        a.global::<WebExportAllapot>().get_nyitva()
    })?;
    let cel_nyitott = tmp.path().join("ki-nyitott");
    let f = app.global::<WebExportAllapot>();
    f.set_celmappa(cel_nyitott.to_string_lossy().into_owned().into());
    let _ = rajz(&ablak);
    kattint(
        &ablak,
        f.get_lap_x() + f.get_lap_szel() - 156.0 + 39.0,
        f.get_lap_y() + f.get_lap_mag() - 41.0 + 14.0,
    );
    varj_feltetelre(&app, &ablak, &vez, |a| {
        let f = a.global::<WebExportAllapot>();
        !f.get_futasban() && !(f.get_kesz_mappa().is_empty() && f.get_hiba_uzenet().is_empty())
    })?;
    assert_eq!(f.get_hiba_uzenet().as_str(), "");
    assert!(cel_nyitott.join("image").join("lathato.jpg").is_file());
    assert!(!cel_nyitott.join("image").join("rejtett.jpg").exists());

    // Zárt gyűjteményhez tartozó mappa `folder:` ága albumnézetben egyetlen képet sem adhat ki.
    f.set_nyitva(false);
    app.global::<HelyiMenuAllapot>()
        .set_mappa_ut(zart_m.to_string_lossy().into_owned().into());
    vegrehajt(&app, Parancs::WebExport(WebExportCel::HelyiMappa), &|| {});
    varj_feltetelre(&app, &ablak, &vez, |a| {
        a.global::<WebExportAllapot>().get_nyitva()
    })?;
    let cel_zart = tmp.path().join("ki-zart");
    f.set_celmappa(cel_zart.to_string_lossy().into_owned().into());
    let _ = rajz(&ablak);
    kattint(
        &ablak,
        f.get_lap_x() + f.get_lap_szel() - 156.0 + 39.0,
        f.get_lap_y() + f.get_lap_mag() - 41.0 + 14.0,
    );
    assert_eq!(f.get_hiba_uzenet().as_str(), "Nincs exportálható kép.");
    assert!(!cel_zart.exists());
    Ok(())
}

#[test]
fn ftp_jelszomezobol_ctrl_insert_shift_delete_es_cmd_nem_masol_991() -> Result<(), String> {
    vagolap_ir(None);
    let (ablak, app) = probaablak()?;
    ablak.set_size(PhysicalSize::new(1000, 680));
    crate::menusor_felulet::bekot_kilepessel(&app, || {});

    let tmp = Ideiglenes::uj("ftp-pw-shortcuts")?;
    let (allapot, _) = teszt_mappa_allapottal(tmp.path(), "2024-nyar", 1)?;
    let vez = bekot(
        &app,
        allapot,
        None,
        WebExportKornyezet {
            titok_forras: Arc::new(|| Box::new(MemoriaTitokKliens(Default::default()))),
            ..WebExportKornyezet::default()
        },
    );

    app.global::<WebExportAllapot>()
        .invoke_nyitas_kerve(true, Default::default());
    varj_feltetelre(&app, &ablak, &vez, |a| {
        a.global::<WebExportAllapot>().get_ftp_szerkeszto_nyitva()
    })?;

    let f = app.global::<WebExportAllapot>();
    let (fx, fy) = (f.get_ftp_lap_x(), f.get_ftp_lap_y());
    kivalaszt_es_gepel(&ablak, fx + 80.0, fy + 246.0, "TitokJelszo991");
    assert_eq!(f.get_ftp_fiok_jelszo().as_str(), "TitokJelszo991");

    let mindent_kijelol = || {
        let ctrl: slint::SharedString = Key::Control.into();
        let a: slint::SharedString = "a".into();
        ablak.dispatch_event(WindowEvent::KeyPressed { text: ctrl.clone() });
        ablak.dispatch_event(WindowEvent::KeyPressed { text: a.clone() });
        ablak.dispatch_event(WindowEvent::KeyReleased { text: a });
        ablak.dispatch_event(WindowEvent::KeyReleased { text: ctrl });
    };
    let modosito_es_bill = |modosito: Key, bill: slint::SharedString| {
        let m: slint::SharedString = modosito.into();
        ablak.dispatch_event(WindowEvent::KeyPressed { text: m.clone() });
        ablak.dispatch_event(WindowEvent::KeyPressed { text: bill.clone() });
        ablak.dispatch_event(WindowEvent::KeyReleased { text: bill });
        ablak.dispatch_event(WindowEvent::KeyReleased { text: m });
        slint::platform::update_timers_and_animations();
    };

    for (nev, modosito, bill) in [
        ("Ctrl+Insert", Key::Control, Key::Insert.into()),
        ("Shift+Delete", Key::Shift, Key::Delete.into()),
        ("Cmd+C", Key::Meta, "c".into()),
        ("Cmd+X", Key::Meta, "x".into()),
    ] {
        vagolap_ir(Some("marad"));
        mindent_kijelol();
        modosito_es_bill(modosito, bill);
        assert_eq!(
            vagolap_olvas().as_deref(),
            Some("marad"),
            "{nev} a vágólapra másolta a jelszót"
        );
        assert_eq!(
            f.get_ftp_fiok_jelszo().as_str(),
            "TitokJelszo991",
            "{nev} módosította a jelszómezőt"
        );
    }
    Ok(())
}

#[test]
fn szovegmenu_jelszo_koveti_a_fokuszt_ket_mezoben_991() -> Result<(), String> {
    vagolap_ir(None);
    let (ablak, app) = probaablak()?;
    ablak.set_size(PhysicalSize::new(1000, 680));
    crate::menusor_felulet::bekot_kilepessel(&app, || {});
    crate::helyimenu_felulet::bekot(&app);

    let tmp = Ideiglenes::uj("szoveg-jelszo-fokusz")?;
    let (allapot, _) = teszt_mappa_allapottal(tmp.path(), "2024-nyar", 1)?;
    let vez = bekot(
        &app,
        allapot,
        None,
        WebExportKornyezet {
            titok_forras: Arc::new(|| Box::new(MemoriaTitokKliens(Default::default()))),
            ..WebExportKornyezet::default()
        },
    );

    app.global::<WebExportAllapot>()
        .invoke_nyitas_kerve(true, Default::default());
    varj_feltetelre(&app, &ablak, &vez, |a| {
        a.global::<WebExportAllapot>().get_ftp_szerkeszto_nyitva()
    })?;

    let f = app.global::<WebExportAllapot>();
    let (fx, fy) = (f.get_ftp_lap_x(), f.get_ftp_lap_y());
    kivalaszt_es_gepel(&ablak, fx + 80.0, fy + 188.0, "felhasznalo");
    kivalaszt_es_gepel(&ablak, fx + 80.0, fy + 246.0, "titok");

    // Kijelölés és jobb kattintás a jelszómezőben: a SzovegMenuAllapot.jelszo igaz,
    // a Másolás és a Kivágás tiltott
    let ctrl: slint::SharedString = Key::Control.into();
    let a: slint::SharedString = "a".into();
    ablak.dispatch_event(WindowEvent::KeyPressed { text: ctrl.clone() });
    ablak.dispatch_event(WindowEvent::KeyPressed { text: a.clone() });
    ablak.dispatch_event(WindowEvent::KeyReleased { text: a });
    ablak.dispatch_event(WindowEvent::KeyReleased { text: ctrl });

    let pos = LogicalPosition::new(fx + 80.0, fy + 246.0);
    ablak.dispatch_event(WindowEvent::PointerMoved { position: pos });
    ablak.dispatch_event(WindowEvent::PointerPressed {
        position: pos,
        button: PointerEventButton::Right,
    });
    ablak.dispatch_event(WindowEvent::PointerReleased {
        position: pos,
        button: PointerEventButton::Right,
    });
    let _ = rajz(&ablak);
    assert!(app.global::<SzovegMenuAllapot>().get_jelszo());
    assert!(!elerheto(&app, "textMenuCopy"));
    assert!(!elerheto(&app, "textMenuCut"));

    // Helyi menü bezárása, majd kattintás a másik (nem jelszó) mezőbe jobb kattintás nélkül
    let esc: slint::SharedString = Key::Escape.into();
    ablak.dispatch_event(WindowEvent::KeyPressed { text: esc.clone() });
    ablak.dispatch_event(WindowEvent::KeyReleased { text: esc });
    kattint(&ablak, fx + 80.0, fy + 188.0);
    let _ = rajz(&ablak);

    assert!(
        !app.global::<SzovegMenuAllapot>().get_jelszo(),
        "a másik mezőbe kattintás után is beragadt a SzovegMenuAllapot.jelszo"
    );
    assert!(
        elerheto(&app, "textMenuCopy"),
        "a másik mezőben szürke maradt a Másolás"
    );
    assert!(
        elerheto(&app, "textMenuCut"),
        "a másik mezőben szürke maradt a Kivágás"
    );

    // Visszakattintva a jelszómezőbe újra tiltott lesz, jobb kattintás nélkül is
    kattint(&ablak, fx + 80.0, fy + 246.0);
    let _ = rajz(&ablak);
    assert!(app.global::<SzovegMenuAllapot>().get_jelszo());
    assert!(!elerheto(&app, "textMenuCopy"));
    assert!(!elerheto(&app, "textMenuCut"));
    Ok(())
}

#[test]
fn ftp_fiok_mentes_elutasitja_a_vezerlokaraktert_feluleten_991() -> Result<(), String> {
    let (ablak, app) = probaablak()?;
    ablak.set_size(PhysicalSize::new(1000, 680));
    let tmp = Ideiglenes::uj("ftp-ctrl-ui")?;
    let gyorstar = tmp.path().join("gyorstar");
    std::fs::create_dir_all(&gyorstar).map_err(hiba)?;
    let (allapot, _) = teszt_mappa_allapottal(tmp.path(), "2024-nyar", 1)?;

    let vez = bekot(
        &app,
        allapot,
        None,
        WebExportKornyezet {
            gyorstar: Some(gyorstar),
            titok_forras: Arc::new(|| Box::new(MemoriaTitokKliens(Default::default()))),
            ..WebExportKornyezet::default()
        },
    );
    app.global::<WebExportAllapot>()
        .invoke_nyitas_kerve(true, Default::default());
    varj_feltetelre(&app, &ablak, &vez, |a| {
        a.global::<WebExportAllapot>().get_ftp_szerkeszto_nyitva()
    })?;

    let f = app.global::<WebExportAllapot>();
    for (nev, host, jelszo) in [
        ("Teszt\tNev", "127.0.0.1", "pw"),
        ("Teszt", "127.0.0.1\n", "pw"),
        ("Teszt", "127.0.0.1", "pw\x1b[31m"),
    ] {
        f.set_ftp_fiok_nev(nev.into());
        f.set_ftp_fiok_kiszolgalo(host.into());
        f.set_ftp_fiok_felhasznalo("user".into());
        f.set_ftp_fiok_gyoker("/".into());
        f.set_ftp_fiok_jelszo(jelszo.into());
        f.set_ftp_fiok_hiba(Default::default());
        f.invoke_ftp_mentes_kerve();
        varj_feltetelre(&app, &ablak, &vez, |a| {
            !a.global::<WebExportAllapot>()
                .get_ftp_fiok_hiba()
                .is_empty()
                || !a.global::<WebExportAllapot>().get_ftp_szerkeszto_nyitva()
        })?;
        assert!(
            f.get_ftp_szerkeszto_nyitva(),
            "hibás bemenetnél bezárult a szerkesztő"
        );
        assert!(
            !f.get_ftp_fiok_hiba().is_empty(),
            "a vezérlőkarakteres bemenet nem adott hibát"
        );
        assert_eq!(f.get_ftp_fiokok().row_count(), 0);
    }
    Ok(())
}

#[test]
fn ftp_mentes_fut_visszaall_ha_a_hatterszal_valasz_nelkul_kilep_991() -> Result<(), String> {
    struct EloszorPanikoloTitok {
        panikoljon: Arc<AtomicBool>,
        tarolo: Arc<KozosMemoriaTitok>,
    }

    impl TitokTar for EloszorPanikoloTitok {
        fn jelszo_olvas(&self, szolg: &str, fiok: &str) -> Result<Option<String>, String> {
            MemoriaTitokKliens(Arc::clone(&self.tarolo)).jelszo_olvas(szolg, fiok)
        }

        fn jelszo_ment(&self, szolg: &str, fiok: &str, jelszo: &str) -> Result<(), String> {
            if self.panikoljon.swap(false, AtomicOrdering::SeqCst) {
                std::panic::resume_unwind(Box::new("szándékos kulcstár-megszakítás"));
            }
            MemoriaTitokKliens(Arc::clone(&self.tarolo)).jelszo_ment(szolg, fiok, jelszo)
        }

        fn jelszo_torol(&self, szolg: &str, fiok: &str) -> Result<(), String> {
            MemoriaTitokKliens(Arc::clone(&self.tarolo)).jelszo_torol(szolg, fiok)
        }
    }

    let (ablak, app) = probaablak()?;
    ablak.set_size(PhysicalSize::new(1000, 680));
    let tmp = Ideiglenes::uj("ftp-panic-recover")?;
    let gyorstar = tmp.path().join("gyorstar");
    std::fs::create_dir_all(&gyorstar).map_err(hiba)?;
    let (allapot, _) = teszt_mappa_allapottal(tmp.path(), "2024-nyar", 1)?;

    let panikoljon = Arc::new(AtomicBool::new(true));
    let tarolo = Arc::new(KozosMemoriaTitok::default());
    let p_klon = Arc::clone(&panikoljon);
    let t_klon = Arc::clone(&tarolo);
    let vez = bekot(
        &app,
        allapot,
        None,
        WebExportKornyezet {
            gyorstar: Some(gyorstar),
            titok_forras: Arc::new(move || {
                Box::new(EloszorPanikoloTitok {
                    panikoljon: Arc::clone(&p_klon),
                    tarolo: Arc::clone(&t_klon),
                })
            }),
            ..WebExportKornyezet::default()
        },
    );

    app.global::<WebExportAllapot>()
        .invoke_nyitas_kerve(true, Default::default());
    varj_feltetelre(&app, &ablak, &vez, |a| {
        a.global::<WebExportAllapot>().get_ftp_szerkeszto_nyitva()
    })?;

    let f = app.global::<WebExportAllapot>();
    f.set_ftp_fiok_nev("Teszt".into());
    f.set_ftp_fiok_kiszolgalo("127.0.0.1".into());
    f.set_ftp_fiok_felhasznalo("user".into());
    f.set_ftp_fiok_gyoker("/".into());
    f.set_ftp_fiok_jelszo("pw".into());

    // Első mentés: a háttérszál válasz nélkül pánikolva kilép
    f.invoke_ftp_mentes_kerve();
    let hatarido = Instant::now() + Duration::from_secs(5);
    while Instant::now() < hatarido {
        vez.utem_most(&app);
        let m = vez.kozos.munkamenet.borrow();
        if !m.ftp_mentes_fut && m.csatornak.is_empty() {
            break;
        }
        drop(m);
        std::thread::sleep(Duration::from_millis(10));
    }
    assert!(
        !vez.kozos.munkamenet.borrow().ftp_mentes_fut,
        "a megszakadt háttérszál után az ftp_mentes_fut beragadt"
    );

    // Második mentés: az újabb hívásnak már el kell indulnia és sikerülnie kell
    f.invoke_ftp_mentes_kerve();
    varj_feltetelre(&app, &ablak, &vez, |a| {
        a.global::<WebExportAllapot>().get_ftp_fiokok().row_count() == 1
    })?;
    assert!(!f.get_ftp_szerkeszto_nyitva());
    Ok(())
}

#[test]
fn ftp_fiok_torles_kulcstarhibanal_elhagyja_a_torolt_fiokot_991() -> Result<(), String> {
    let (ablak, app) = probaablak()?;
    ablak.set_size(PhysicalSize::new(1000, 680));
    let tmp = Ideiglenes::uj("ftp-del-editor")?;
    let gyorstar = tmp.path().join("gyorstar");
    std::fs::create_dir_all(&gyorstar).map_err(hiba)?;
    let (allapot, _) = teszt_mappa_allapottal(tmp.path(), "2024-nyar", 1)?;

    struct HibasTorles(Arc<KozosMemoriaTitok>);
    impl TitokTar for HibasTorles {
        fn jelszo_olvas(&self, szolg: &str, fiok: &str) -> Result<Option<String>, String> {
            MemoriaTitokKliens(Arc::clone(&self.0)).jelszo_olvas(szolg, fiok)
        }
        fn jelszo_ment(&self, szolg: &str, fiok: &str, jelszo: &str) -> Result<(), String> {
            MemoriaTitokKliens(Arc::clone(&self.0)).jelszo_ment(szolg, fiok, jelszo)
        }
        fn jelszo_torol(&self, _szolg: &str, _fiok: &str) -> Result<(), String> {
            Err("kulcstár hiba".to_owned())
        }
    }

    let titok = Arc::new(KozosMemoriaTitok::default());
    let tk = Arc::clone(&titok);
    let vez = bekot(
        &app,
        allapot,
        None,
        WebExportKornyezet {
            gyorstar: Some(gyorstar.clone()),
            titok_forras: Arc::new(move || Box::new(HibasTorles(Arc::clone(&tk)))),
            ..WebExportKornyezet::default()
        },
    );

    let ini = IniBeallitasTar::uj(gyorstar);
    let tk_ment = MemoriaTitokKliens(titok);
    let fiok = FtpFiokTar::uj(&ini, &tk_ment).ment("", ("T", "127.0.0.1", "u", "/"), "pw")?;

    app.global::<WebExportAllapot>()
        .invoke_nyitas_kerve(true, Default::default());
    varj_feltetelre(&app, &ablak, &vez, |a| {
        a.global::<WebExportAllapot>().get_ftp_fiokok().row_count() == 1
    })?;
    app.global::<WebExportAllapot>()
        .invoke_ftp_kezeles_kerve(fiok.account_id.into());
    varj_feltetelre(&app, &ablak, &vez, |a| {
        a.global::<WebExportAllapot>().get_ftp_szerkeszto_nyitva()
    })?;
    let f = app.global::<WebExportAllapot>();
    assert!(!f.get_ftp_szerkesztett_id().is_empty());
    assert_eq!(f.get_ftp_fiok_nev().as_str(), "T");

    let _ = rajz(&ablak);
    let (fx, fy) = (f.get_ftp_lap_x(), f.get_ftp_lap_y());
    kattint(&ablak, fx + 70.0, fy + 365.0);
    varj_feltetelre(&app, &ablak, &vez, |a| {
        !a.global::<WebExportAllapot>()
            .get_ftp_fiok_hiba()
            .is_empty()
    })?;

    assert!(
        f.get_ftp_szerkesztett_id().is_empty(),
        "a szerkesztő a törölt fiók azonosítóján maradt"
    );
    assert_eq!(f.get_ftp_fiok_nev().as_str(), "");
    assert_eq!(f.get_ftp_fiok_kiszolgalo().as_str(), "");
    assert_eq!(f.get_ftp_fiok_felhasznalo().as_str(), "");
    assert_eq!(f.get_ftp_fiok_gyoker().as_str(), "/");
    assert_eq!(f.get_ftp_fiokok().row_count(), 0);
    // A Törlés gomb innentől tiltott: az újabb kattintás nem küld újabb törlést
    kattint(&ablak, fx + 70.0, fy + 365.0);
    assert!(!vez.kozos.munkamenet.borrow().ftp_mentes_fut);
    Ok(())
}
