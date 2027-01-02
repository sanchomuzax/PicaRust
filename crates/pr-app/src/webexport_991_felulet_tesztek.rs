//! A #991 felületi nyitott pontjainak tesztjei: egyéni preview.svg, jelszómező
//! helyi menüjének másolásvédelme, zárt gyűjtemény albumexport-szűrése,
//! FTP-törlés hibajelzése és mentési/visszatöltési paritás.

use std::collections::HashSet;

use pr_index::mappa_rendezes::MappaRendezesiSor;

use super::*;
use crate::albumlista::{self, AlbumDefinicio, AlbumFotoAdat, AlbumMappaAdat};
use crate::felulet::oldalsav_felulet::OldalsavKezelo;
use crate::mappalista_nezet::{RendszerMappak, TaroltBeallitas};
use crate::oldalsav::Valtas;
use crate::ures_allapot::tesztek::{vagolap_ir, vagolap_olvas};
use crate::{MenuAllapot, MenuTetel};

#[path = "webexport_991_javitas_tesztek.rs"]
mod javitas;

#[derive(Default)]
struct TorlesHibasTitok(Arc<KozosMemoriaTitok>);

impl TitokTar for TorlesHibasTitok {
    fn jelszo_olvas(&self, szolg: &str, fiok: &str) -> Result<Option<String>, String> {
        let g = self.0 .0.lock().map_err(|h| h.to_string())?;
        Ok(g.get(&(szolg.to_owned(), fiok.to_owned())).cloned())
    }

    fn jelszo_ment(&self, szolg: &str, fiok: &str, jelszo: &str) -> Result<(), String> {
        let mut g = self.0 .0.lock().map_err(|h| h.to_string())?;
        g.insert((szolg.to_owned(), fiok.to_owned()), jelszo.to_owned());
        Ok(())
    }

    fn jelszo_torol(&self, _szolg: &str, _fiok: &str) -> Result<(), String> {
        Err("a rendszer kulcstára nem törölhető".to_owned())
    }
}

#[test]
fn egyeni_sablon_preview_svg_megjelenik_991() -> Result<(), String> {
    let (ablak, app) = probaablak()?;
    ablak.set_size(PhysicalSize::new(1000, 680));
    let tmp = Ideiglenes::uj("egyeni-svg")?;
    let egyeni = tmp.path().join("sablonok");
    let sajat = egyeni.join("sajat-svg");
    std::fs::create_dir_all(&sajat).map_err(hiba)?;
    std::fs::write(
        sajat.join("index.tpl"),
        "#templatefile -v \"1.0\" -n \"Sajat SVG\" -d \"Sajat leiras\"\n",
    )
    .map_err(hiba)?;
    std::fs::write(
        sajat.join("preview.svg"),
        "<svg xmlns=\"http://www.w3.org/2000/svg\" viewBox=\"0 0 160 100\" width=\"160\" height=\"100\">\
         <rect x=\"0\" y=\"0\" width=\"160\" height=\"100\" fill=\"#e02020\"/></svg>",
    )
    .map_err(hiba)?;

    let (allapot, _) = teszt_mappa_allapottal(tmp.path(), "2024-nyar", 1)?;
    let vez = bekot(
        &app,
        allapot,
        None,
        WebExportKornyezet {
            egyeni_sablon_mappa: Some(egyeni),
            titok_forras: Arc::new(|| Box::new(MemoriaTitokKliens(Default::default()))),
            ..WebExportKornyezet::default()
        },
    );
    vegrehajt(&app, Parancs::WebExport(WebExportCel::Megnyitott), &|| {});
    varj_feltetelre(&app, &ablak, &vez, |a| {
        a.global::<WebExportAllapot>()
            .get_html_sablonok()
            .row_count()
            == 8
    })
    .map_err(|h| {
        format!(
            "{h} (html_sablonok={})",
            app.global::<WebExportAllapot>()
                .get_html_sablonok()
                .row_count()
        )
    })?;

    let f = app.global::<WebExportAllapot>();
    f.invoke_html_sablon_valasztva("sajat-svg".into());
    varj_feltetelre(&app, &ablak, &vez, |a| {
        a.global::<WebExportAllapot>()
            .get_egyeni_elonezet()
            .size()
            .width
            > 0
    })
    .map_err(|h| {
        format!(
            "{h} (nyitva={}, sablon_id={}, size={:?})",
            f.get_nyitva(),
            f.get_sablon_id(),
            f.get_egyeni_elonezet().size()
        )
    })?;

    let kep = rajz(&ablak);
    let (lx, ly) = (f.get_lap_x() as u32, f.get_lap_y() as u32);
    let van_piros = (lx + 480..lx + 720)
        .step_by(8)
        .flat_map(|x| (ly + 215..ly + 360).step_by(8).map(move |y| (x, y)))
        .any(|(x, y)| {
            let p = kep.get_pixel(x, y);
            p[0] > 180 && p[1] < 60 && p[2] < 60
        });
    assert!(
        van_piros,
        "az egyéni sablon preview.svg előnézete nem jelent meg a felületen"
    );
    Ok(())
}

#[test]
fn ftp_jelszomezobol_a_helyi_menu_es_billentyu_nem_masol_nyilt_jelszot_991() -> Result<(), String> {
    vagolap_ir(None);
    let (ablak, app) = probaablak()?;
    ablak.set_size(PhysicalSize::new(1000, 680));
    crate::menusor_felulet::bekot_kilepessel(&app, || {});
    type RajzoltSor = (i32, i32, String, f32, f32);
    let rajzoltak: Rc<RefCell<Vec<RajzoltSor>>> = Rc::default();
    let jegyzet = Rc::clone(&rajzoltak);
    app.global::<MenuAllapot>().on_megjelent(
        move |panel, sor, felirat: slint::SharedString, _, x, y, sz, m| {
            jegyzet
                .borrow_mut()
                .push((panel, sor, felirat.into(), x + sz / 2.0, y + m / 2.0));
        },
    );
    app.global::<MenuAllapot>().set_jelentsen(true);

    let tmp = Ideiglenes::uj("ftp-pw-copy")?;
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

    // Ctrl+A, majd Ctrl+C es Ctrl+X sem teheti a vagolapra a jelszot
    vagolap_ir(Some("marad"));
    let ctrl: slint::SharedString = Key::Control.into();
    for betu in ["a", "c", "x"] {
        ablak.dispatch_event(WindowEvent::KeyPressed { text: ctrl.clone() });
        let s: slint::SharedString = betu.into();
        ablak.dispatch_event(WindowEvent::KeyPressed { text: s.clone() });
        ablak.dispatch_event(WindowEvent::KeyReleased { text: s });
        ablak.dispatch_event(WindowEvent::KeyReleased { text: ctrl.clone() });
    }
    slint::platform::update_timers_and_animations();
    assert_eq!(vagolap_olvas().as_deref(), Some("marad"));
    assert_eq!(f.get_ftp_fiok_jelszo().as_str(), "TitokJelszo991");

    // Jobb kattintas a jelszomezon: a Kivagas es a Masolas szurke
    rajzoltak.borrow_mut().clear();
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
    std::thread::sleep(Duration::from_millis(5));
    slint::platform::update_timers_and_animations();

    let panel_id = app.global::<HelyiMenuAllapot>().get_panel();
    let panelek = app.global::<MenuAllapot>().get_panelek();
    let panel = panelek
        .row_data(usize::try_from(panel_id).map_err(hiba)?)
        .ok_or("hiányzó helyi menü panel")?;
    let tetel_allapot = |felirat: &str| -> Result<MenuTetel, String> {
        (0..panel.tetelek.row_count())
            .filter_map(|i| panel.tetelek.row_data(i))
            .find(|t| t.felirat == felirat)
            .ok_or_else(|| format!("hiányzó menüsor: {felirat}"))
    };
    assert!(
        tetel_allapot("Másolás")?.tiltott,
        "a jelszómező helyi menüjében a Másolás nem szürke"
    );
    assert!(
        tetel_allapot("Kivágás")?.tiltott,
        "a jelszómező helyi menüjében a Kivágás nem szürke"
    );
    let sor = rajzoltak
        .borrow()
        .iter()
        .find(|(_, _, nev, _, _)| nev == "Másolás")
        .cloned()
        .ok_or("a Másolás sor nem rajzolódott ki")?;
    kattint(&ablak, sor.3, sor.4);
    assert_eq!(vagolap_olvas().as_deref(), Some("marad"));
    Ok(())
}

#[test]
fn ftp_fiok_torlese_jelszohibanal_jelzi_a_hibat_991() -> Result<(), String> {
    let (ablak, app) = probaablak()?;
    ablak.set_size(PhysicalSize::new(1000, 680));
    let tmp = Ideiglenes::uj("ftp-del-err")?;
    let gyorstar = tmp.path().join("gyorstar");
    std::fs::create_dir_all(&gyorstar).map_err(hiba)?;
    let (allapot, _) = teszt_mappa_allapottal(tmp.path(), "2024-nyar", 1)?;

    let titok = Arc::new(KozosMemoriaTitok::default());
    let tk_klon = Arc::clone(&titok);
    let vez = bekot(
        &app,
        allapot,
        None,
        WebExportKornyezet {
            gyorstar: Some(gyorstar.clone()),
            titok_forras: Arc::new(move || Box::new(TorlesHibasTitok(Arc::clone(&tk_klon)))),
            ..WebExportKornyezet::default()
        },
    );

    let ini = IniBeallitasTar::uj(gyorstar);
    let tk_ment = MemoriaTitokKliens(titok);
    let tar = FtpFiokTar::uj(&ini, &tk_ment);
    let fiok = tar.ment("", ("Teszt", "127.0.0.1", "user", "/"), "titok")?;

    app.global::<WebExportAllapot>()
        .invoke_nyitas_kerve(true, Default::default());
    varj_feltetelre(&app, &ablak, &vez, |a| {
        a.global::<WebExportAllapot>().get_ftp_fiokok().row_count() == 1
    })?;

    let f = app.global::<WebExportAllapot>();
    f.invoke_ftp_kezeles_kerve(fiok.account_id.clone().into());
    let _ = rajz(&ablak);
    assert!(f.get_ftp_szerkeszto_nyitva());
    let (fx, fy) = (f.get_ftp_lap_x(), f.get_ftp_lap_y());
    // Törlés gomb (x: 43..98, y: height-35..height-6)
    kattint(&ablak, fx + 70.0, fy + 365.0);
    varj_feltetelre(&app, &ablak, &vez, |a| {
        !a.global::<WebExportAllapot>()
            .get_ftp_fiok_hiba()
            .is_empty()
    })?;
    assert_eq!(f.get_ftp_fiokok().row_count(), 0);
    Ok(())
}

#[test]
fn album_helyi_menu_export_kiszuri_a_zart_gyujtemeny_tagjat_991() -> Result<(), String> {
    let (ablak, app) = probaablak()?;
    ablak.set_size(PhysicalSize::new(1000, 680));
    let tmp = Ideiglenes::uj("album-zart")?;
    let gyorstar = tmp.path().join("gyorstar");
    std::fs::create_dir_all(&gyorstar).map_err(hiba)?;
    let egy_mappa = tmp.path().join("egy");
    let ketto_mappa = tmp.path().join("ketto");
    std::fs::create_dir_all(&egy_mappa).map_err(hiba)?;
    std::fs::create_dir_all(&ketto_mappa).map_err(hiba)?;
    let nyitott_kep = egy_mappa.join("nyitott.jpg");
    let zart_kep = ketto_mappa.join("zart.jpg");
    RgbImage::from_pixel(200, 150, Rgb([50, 150, 50]))
        .save(&nyitott_kep)
        .map_err(hiba)?;
    RgbImage::from_pixel(200, 150, Rgb([150, 50, 50]))
        .save(&zart_kep)
        .map_err(hiba)?;

    let mut oldalsav = OldalsavKezelo::uj(
        &TaroltBeallitas::default(),
        Rc::new(slint::VecModel::default()),
        RendszerMappak::default(),
        Vec::new(),
        None,
    );
    app.set_albumok(slint::ModelRc::from(Rc::clone(&oldalsav.albumok.lista)));
    oldalsav.modell.frissit_adatok(vec![
        MappaRendezesiSor {
            nev: "egy".to_owned(),
            ut: egy_mappa.to_string_lossy().into_owned(),
            kep_db: 1,
            datum: None,
            osszmeret: 100,
            utolso_valtozas: 1,
            kategoria: Some("Egy".to_owned()),
        },
        MappaRendezesiSor {
            nev: "ketto".to_owned(),
            ut: ketto_mappa.to_string_lossy().into_owned(),
            kep_db: 1,
            datum: None,
            osszmeret: 100,
            utolso_valtozas: 1,
            kategoria: Some("Kettő".to_owned()),
        },
    ]);
    oldalsav
        .modell
        .gyujtemeny_valtas(Valtas::Bezart("Kettő".to_owned(), true));
    let zart = oldalsav.modell.zart_mappak();
    assert_eq!(zart, HashSet::from([ketto_mappa.clone()]));

    let album_foto = |ut: &Path| AlbumFotoAdat {
        ut: ut.to_path_buf(),
        modositva_ns: 1,
        felvetel_mp: None,
        kezi_datum_mp: None,
        csillagos: false,
        album_tokenek: vec!["alb1".to_owned()],
        albumorder: None,
    };
    oldalsav.albumok.albumlista = albumlista::osszeallit(
        &[AlbumMappaAdat {
            albumok: vec![AlbumDefinicio::uj("alb1", Some("Közös album"))],
            fotok: vec![album_foto(&nyitott_kep), album_foto(&zart_kep)],
        }],
        0,
    );
    oldalsav.szinkronizal(&app);

    let mut allapot = Allapot::uj(4, Arc::new(Sorban::uj()));
    allapot.hozzaad(
        Mappa {
            ut: egy_mappa,
            nev: "egy".to_owned(),
            fotok: vec![Foto {
                ut: nyitott_kep,
                meret: 100,
                mtime_ns: 1,
            }],
        },
        1,
    );
    allapot.hozzaad(
        Mappa {
            ut: ketto_mappa,
            nev: "ketto".to_owned(),
            fotok: vec![Foto {
                ut: zart_kep,
                meret: 100,
                mtime_ns: 1,
            }],
        },
        2,
    );
    allapot.zart_mappak_beallit(zart);
    assert_eq!(allapot.lathato_db(), 1, "a rácsnak 1 képet kell mutatnia");

    let allapot_rc = Rc::new(RefCell::new(allapot));
    let oldalsav_rc = Rc::new(RefCell::new(oldalsav));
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
        Some(oldalsav_rc),
        WebExportKornyezet {
            gyorstar: Some(gyorstar),
            titok_forras: Arc::new(|| Box::new(MemoriaTitokKliens(Default::default()))),
            ..WebExportKornyezet::default()
        },
    );

    let _ = rajz(&ablak);
    let album_idx = (0..app.get_albumok().row_count())
        .find(|&i| {
            app.get_albumok()
                .row_data(i)
                .is_some_and(|e| e.token == "alb1")
        })
        .ok_or("hiányzó alb1 sor")?;
    let album_y =
        29.0 + 35.0 + 22.0 + app.get_albumsorok_kezdete() + 22.0 * (album_idx as f32) + 11.0;
    rajzoltak.borrow_mut().clear();
    let pos = LogicalPosition::new(60.0, album_y);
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
        .ok_or("hiányzó album helyi menü Exportálás HTML-oldalként...")?;
    kattint(&ablak, ex, ey);

    varj_feltetelre(&app, &ablak, &vez, |a| {
        a.global::<WebExportAllapot>().get_nyitva()
    })?;
    let cel = tmp.path().join("kimenet-album");
    let f = app.global::<WebExportAllapot>();
    f.set_celmappa(cel.to_string_lossy().into_owned().into());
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
    assert!(cel.join("image").join("nyitott.jpg").is_file());
    assert!(
        !cel.join("image").join("zart.jpg").exists(),
        "a zárt gyűjteménybeli albumtag is exportálódott"
    );
    Ok(())
}

#[test]
fn webexport_mentes_es_visszatoltes_ftp_nem_irja_felul_a_htmlt_991() -> Result<(), String> {
    let (ablak, app) = probaablak()?;
    ablak.set_size(PhysicalSize::new(1000, 680));
    let tmp = Ideiglenes::uj("mentes-5714")?;
    let gyorstar = tmp.path().join("gyorstar");
    let keptar = tmp.path().join("keptar");
    let cel = tmp.path().join("html-ki");
    std::fs::create_dir_all(&gyorstar).map_err(hiba)?;
    let (allapot, _) = teszt_mappa_allapottal(&keptar, "2024-nyar", 1)?;

    let titok = Arc::new(KozosMemoriaTitok::default());
    let listener = TcpListener::bind("127.0.0.1:0").map_err(hiba)?;
    let port = listener.local_addr().map_err(hiba)?.port();
    let szal = std::thread::spawn(move || {
        let Ok((mut ctrl, _)) = listener.accept() else {
            return;
        };
        let _ = ctrl.write_all(b"220 OK\r\n");
        let Ok(c2) = ctrl.try_clone() else { return };
        let mut r = BufReader::new(c2);
        let mut dl: Option<TcpListener> = None;
        loop {
            let mut s = String::new();
            if r.read_line(&mut s).unwrap_or(0) == 0 {
                break;
            }
            let p = s.trim_end_matches(&['\r', '\n'][..]);
            if p.starts_with("USER ") {
                let _ = ctrl.write_all(b"331 PW\r\n");
            } else if p.starts_with("PASS ") {
                let _ = ctrl.write_all(b"230 OK\r\n");
            } else if p == "TYPE I" {
                let _ = ctrl.write_all(b"200 OK\r\n");
            } else if p.starts_with("CWD ") {
                let _ = ctrl.write_all(b"250 OK\r\n");
            } else if p == "PASV" {
                if let Ok(l) = TcpListener::bind("127.0.0.1:0") {
                    if let Ok(a) = l.local_addr() {
                        let pt = a.port();
                        dl = Some(l);
                        let _ = ctrl.write_all(
                            format!("227 P (127,0,0,1,{},{})\r\n", pt >> 8, pt & 255).as_bytes(),
                        );
                    }
                }
            } else if p.starts_with("STOR ") {
                let _ = ctrl.write_all(b"150 GO\r\n");
                if let Some(l) = dl.take() {
                    if let Ok((mut s2, _)) = l.accept() {
                        let mut b = Vec::new();
                        let _ = s2.read_to_end(&mut b);
                    }
                }
                let _ = ctrl.write_all(b"226 OK\r\n");
            } else if p == "QUIT" {
                let _ = ctrl.write_all(b"221 BYE\r\n");
                break;
            }
        }
    });

    let tk1 = Arc::clone(&titok);
    let vez = bekot(
        &app,
        Rc::clone(&allapot),
        None,
        WebExportKornyezet {
            gyorstar: Some(gyorstar.clone()),
            titok_forras: Arc::new(move || Box::new(MemoriaTitokKliens(Arc::clone(&tk1)))),
            ftp_port: port,
            ftp_idotullepes: Duration::from_secs(5),
            ..WebExportKornyezet::default()
        },
    );

    // Eloszor HTML export mentett beallitasokkal
    vegrehajt(&app, Parancs::WebExport(WebExportCel::Megnyitott), &|| {});
    varj_feltetelre(&app, &ablak, &vez, |a| {
        !a.global::<WebExportAllapot>().get_celmappa().is_empty()
    })?;
    let f = app.global::<WebExportAllapot>();
    f.set_celmappa(cel.to_string_lossy().into_owned().into());
    f.set_meret_index(2);
    f.set_film_index(1);
    f.set_sablon_id("fekete".into());
    f.invoke_export_kerve();
    varj_feltetelre(&app, &ablak, &vez, |a| {
        !a.global::<WebExportAllapot>().get_kesz_mappa().is_empty()
    })?;

    // FTP kozzetetel mas beallitasokkal
    let ini = IniBeallitasTar::uj(gyorstar.clone());
    let tk_ment = MemoriaTitokKliens(Arc::clone(&titok));
    let tar = FtpFiokTar::uj(&ini, &tk_ment);
    let fiok = tar.ment("", ("FTP", "127.0.0.1", "u", "/"), "pw")?;
    tar.kivalaszt(&fiok.account_id)?;

    f.set_nyitva(false);
    f.invoke_nyitas_kerve(true, Default::default());
    varj_feltetelre(&app, &ablak, &vez, |a| {
        !a.global::<WebExportAllapot>()
            .get_kivalasztott_ftp_id()
            .is_empty()
    })?;
    f.set_meret_index(4);
    f.set_film_index(0);
    f.set_sablon_id("xml".into());
    f.invoke_export_kerve();
    varj_feltetelre(&app, &ablak, &vez, |a| {
        !a.global::<WebExportAllapot>().get_kesz_fiok().is_empty()
            || !a.global::<WebExportAllapot>().get_hiba_uzenet().is_empty()
    })?;
    let _ = szal.join();
    assert_eq!(f.get_hiba_uzenet().as_str(), "");

    // Ujra HTML mod nyitasakor a HTML-ben mentett ertekek jonnek vissza
    f.set_nyitva(false);
    f.set_celmappa(Default::default());
    vegrehajt(&app, Parancs::WebExport(WebExportCel::Megnyitott), &|| {});
    varj_feltetelre(&app, &ablak, &vez, |a| {
        !a.global::<WebExportAllapot>().get_celmappa().is_empty()
    })?;
    assert_eq!(f.get_meret_index(), 2);
    assert_eq!(f.get_film_index(), 1);
    assert_eq!(f.get_sablon_id().as_str(), "fekete");
    assert_eq!(f.get_celmappa().as_str(), cel.to_string_lossy());
    Ok(())
}

#[test]
fn megszakitas_megerosito_gombja_leallitja_a_futo_exportot_991() -> Result<(), String> {
    use std::sync::{Condvar, Mutex};

    let (ablak, app) = probaablak()?;
    let tmp = Ideiglenes::uj("megszakitas-gomb")?;
    let cel = tmp.path().join("kimenet");
    let (allapot, _) = teszt_mappa_allapottal(tmp.path(), "2024-nyar", 2)?;

    let zsilip = Arc::new((Mutex::new(false), Condvar::new()));
    let zsilip_klon = Arc::clone(&zsilip);
    let vez = bekot(
        &app,
        allapot,
        None,
        WebExportKornyezet {
            titok_forras: Arc::new(|| Box::new(MemoriaTitokKliens(Default::default()))),
            haladas_zsilip: Some(Arc::new(move || {
                let (zart, jel) = &*zsilip_klon;
                if let Ok(mut kesz) = zart.lock() {
                    let hatar = std::time::Instant::now() + Duration::from_secs(5);
                    while !*kesz {
                        let maradt = hatar.saturating_duration_since(std::time::Instant::now());
                        if maradt.is_zero() {
                            break;
                        }
                        let Ok((uj_kesz, ido)) = jel.wait_timeout(kesz, maradt) else {
                            break;
                        };
                        kesz = uj_kesz;
                        if ido.timed_out() {
                            break;
                        }
                    }
                }
            })),
            ..WebExportKornyezet::default()
        },
    );

    for magassag in [675_u32, 680_u32, 685_u32] {
        ablak.set_size(PhysicalSize::new(1000, magassag));
        if let Ok(mut kesz) = zsilip.0.lock() {
            *kesz = false;
        }
        let _ = std::fs::remove_dir_all(&cel);

        vegrehajt(&app, Parancs::WebExport(WebExportCel::Megnyitott), &|| {});
        varj_feltetelre(&app, &ablak, &vez, |a| {
            a.global::<WebExportAllapot>()
                .get_html_sablonok()
                .row_count()
                >= 7
        })?;

        let f = app.global::<WebExportAllapot>();
        f.set_celmappa(cel.to_string_lossy().into_owned().into());
        let _ = rajz(&ablak);
        kattint(
            &ablak,
            f.get_lap_x() + f.get_lap_szel() - 156.0 + 39.0,
            f.get_lap_y() + f.get_lap_mag() - 41.0 + 14.0,
        );
        varj_feltetelre(&app, &ablak, &vez, |a| {
            let x = a.global::<WebExportAllapot>();
            x.get_futasban() && x.get_haladas_kesz() >= 1
        })?;

        let _ = rajz(&ablak);
        kattint(
            &ablak,
            f.get_lap_x() + f.get_lap_szel() - 69.0 + 28.0,
            f.get_lap_y() + f.get_lap_mag() - 41.0 + 14.0,
        );
        varj_feltetelre(&app, &ablak, &vez, |a| {
            a.global::<WebExportAllapot>().get_megszakitas_kerdes()
        })?;

        let _ = rajz(&ablak);
        kattint(
            &ablak,
            f.get_megse_lap_x() + 28.0 + 71.0,
            f.get_megse_lap_y() + 64.0 + 14.0,
        );
        if let Ok(mut kesz) = zsilip.0.lock() {
            *kesz = true;
            zsilip.1.notify_all();
        }

        varj_feltetelre(&app, &ablak, &vez, |a| {
            !a.global::<WebExportAllapot>().get_futasban()
        })?;
        assert!(!f.get_megszakitas_kerdes());
        assert_eq!(f.get_kesz_oldalak(), 0);
        assert!(f.get_kesz_mappa().is_empty());
        assert!(!cel.join("index.html").exists());
        f.set_nyitva(false);
    }
    Ok(())
}
