//! A WebExport és FTP-közzététel felületi, interaktív és képpróbás tesztjei (#991).

use std::cell::RefCell;
use std::collections::HashMap;
use std::io::{BufRead, BufReader, Read, Write};
use std::net::TcpListener;
use std::path::{Path, PathBuf};
use std::rc::Rc;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use image::{Rgb, RgbImage};
use slint::platform::software_renderer::MinimalSoftwareWindow;
use slint::platform::{Key, PointerEventButton, WindowEvent};
use slint::{ComponentHandle, LogicalPosition, PhysicalSize, Rgb8Pixel};

use crate::feladat::Sorban;
use crate::felulet::albumtagsag_felulet::menu::{vegrehajt as album_vegrehajt, AlbumMuvelet};
use crate::kepernyokep::{picasapy_referencia_fajl, png_osszevetese};
use crate::mappalista_nezet::TaroltErtek;
use crate::menusor_felulet::{elerheto, tetel_parancsa, vegrehajt, Parancs};
use crate::racsmodell::Allapot;
use crate::tipusok::{Foto, Mappa};
use crate::ures_allapot::tesztek::probaablak;
use crate::webexport_ftp::{FtpFiokTar, IniBeallitasTar, TitokTar};
use crate::{webexport_felulet::*, AppWindow, HelyiMenuAllapot, MappaElem, WebExportAllapot};

struct Ideiglenes(PathBuf);

impl Ideiglenes {
    fn uj(nev: &str) -> Result<Self, String> {
        static SZ: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(1);
        let ns = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map(|d| d.as_nanos())
            .unwrap_or(0);
        let sz = SZ.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
        let ut = std::env::temp_dir().join(format!("picasapy-weui-{nev}-{ns}-{sz}"));
        std::fs::create_dir_all(&ut).map_err(|h| h.to_string())?;
        Ok(Self(ut))
    }

    fn path(&self) -> &Path {
        &self.0
    }
}

impl Drop for Ideiglenes {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

#[derive(Default)]
struct KozosMemoriaTitok(Mutex<HashMap<(String, String), String>>);

struct MemoriaTitokKliens(Arc<KozosMemoriaTitok>);

impl TitokTar for MemoriaTitokKliens {
    fn jelszo_olvas(&self, szolg: &str, fiok: &str) -> Result<Option<String>, String> {
        let g = self.0 .0.lock().map_err(|h| h.to_string())?;
        Ok(g.get(&(szolg.to_owned(), fiok.to_owned())).cloned())
    }

    fn jelszo_ment(&self, szolg: &str, fiok: &str, jelszo: &str) -> Result<(), String> {
        let mut g = self.0 .0.lock().map_err(|h| h.to_string())?;
        g.insert((szolg.to_owned(), fiok.to_owned()), jelszo.to_owned());
        Ok(())
    }

    fn jelszo_torol(&self, szolg: &str, fiok: &str) -> Result<(), String> {
        let mut g = self.0 .0.lock().map_err(|h| h.to_string())?;
        g.remove(&(szolg.to_owned(), fiok.to_owned()));
        Ok(())
    }
}

#[path = "webexport_biztonsag_tesztek.rs"]
mod biztonsag;
#[path = "webexport_991_felulet_tesztek.rs"]
mod felulet_991;

fn hiba(e: impl std::fmt::Display) -> String {
    e.to_string()
}

fn teszt_mappa_allapottal(
    keptar: &Path,
    nev: &str,
    kepek: usize,
) -> Result<(Rc<RefCell<Allapot>>, PathBuf), String> {
    let mappa_ut = keptar.join(nev);
    std::fs::create_dir_all(&mappa_ut).map_err(hiba)?;
    let mut fotok = Vec::new();
    for i in 0..kepek {
        let f_ut = mappa_ut.join(format!("kep-{i}.jpg"));
        let img = RgbImage::from_pixel(320, 240, Rgb([60, 120, 180]));
        img.save(&f_ut).map_err(hiba)?;
        let meret = std::fs::metadata(&f_ut).map_err(hiba)?.len();
        fotok.push(Foto {
            ut: f_ut,
            meret,
            mtime_ns: 1_700_000_000_000_000_000,
        });
    }
    let mut allapot = Allapot::uj(4, Arc::new(Sorban::uj()));
    allapot.hozzaad(
        Mappa {
            ut: mappa_ut.clone(),
            nev: nev.to_owned(),
            fotok,
        },
        kepek,
    );
    Ok((Rc::new(RefCell::new(allapot)), mappa_ut))
}

fn rajz(ablak: &MinimalSoftwareWindow) -> RgbImage {
    slint::platform::update_timers_and_animations();
    let (szel, mag) = (ablak.size().width, ablak.size().height);
    let mut puffer = vec![Rgb8Pixel::default(); (szel * mag) as usize];
    ablak.request_redraw();
    ablak.draw_if_needed(|rajzolo| {
        rajzolo.render(&mut puffer, szel as usize);
    });
    RgbImage::from_fn(szel, mag, |x, y| {
        let p = puffer[(y * szel + x) as usize];
        Rgb([p.r, p.g, p.b])
    })
}

fn kattint(ablak: &MinimalSoftwareWindow, x: f32, y: f32) {
    let pos = LogicalPosition::new(x, y);
    ablak.dispatch_event(WindowEvent::PointerMoved { position: pos });
    ablak.dispatch_event(WindowEvent::PointerPressed {
        position: pos,
        button: PointerEventButton::Left,
    });
    ablak.dispatch_event(WindowEvent::PointerReleased {
        position: pos,
        button: PointerEventButton::Left,
    });
    slint::platform::update_timers_and_animations();
}

fn gepel(ablak: &MinimalSoftwareWindow, szoveg: &str) {
    for c in szoveg.chars() {
        let s: slint::SharedString = c.to_string().into();
        ablak.dispatch_event(WindowEvent::KeyPressed { text: s.clone() });
        ablak.dispatch_event(WindowEvent::KeyReleased { text: s });
    }
    slint::platform::update_timers_and_animations();
}

fn kivalaszt_es_gepel(ablak: &MinimalSoftwareWindow, x: f32, y: f32, szoveg: &str) {
    kattint(ablak, x, y);
    let ctrl: slint::SharedString = Key::Control.into();
    ablak.dispatch_event(WindowEvent::KeyPressed { text: ctrl.clone() });
    let a: slint::SharedString = "a".into();
    ablak.dispatch_event(WindowEvent::KeyPressed { text: a.clone() });
    ablak.dispatch_event(WindowEvent::KeyReleased { text: a });
    ablak.dispatch_event(WindowEvent::KeyReleased { text: ctrl });
    let del: slint::SharedString = Key::Delete.into();
    ablak.dispatch_event(WindowEvent::KeyPressed { text: del.clone() });
    ablak.dispatch_event(WindowEvent::KeyReleased { text: del });
    gepel(ablak, szoveg);
}

fn varj_feltetelre(
    app: &AppWindow,
    ablak: &MinimalSoftwareWindow,
    vezeto: &WebExportVezeteke,
    mut feltetel: impl FnMut(&AppWindow) -> bool,
) -> Result<(), String> {
    let hatarido = Instant::now() + Duration::from_secs(10);
    while Instant::now() < hatarido {
        slint::platform::update_timers_and_animations();
        vezeto.utem_most(app);
        let _ = rajz(ablak);
        if feltetel(app) {
            return Ok(());
        }
        std::thread::sleep(Duration::from_millis(10));
    }
    Err("időtúllépés a webexport műveletre várva".to_owned())
}

#[test]
fn a_menupontok_parancsa_es_engedelyezese_a_picasapy_szerinti() -> Result<(), String> {
    assert_eq!(
        tetel_parancsa("menuFolderWebExport"),
        Some(Parancs::WebExport(WebExportCel::Megnyitott))
    );
    assert_eq!(
        tetel_parancsa("folderMenuExportAsHtml"),
        Some(Parancs::WebExport(WebExportCel::HelyiMappa))
    );
    assert_eq!(
        tetel_parancsa("menuToolsPublishFtp"),
        Some(Parancs::WebExport(WebExportCel::Ftp))
    );

    let (_ablak, app) = probaablak()?;
    assert!(elerheto(&app, "menuFolderWebExport"));
    assert!(elerheto(&app, "folderMenuExportAsHtml"));
    // Windowson nincs kulcstár-kötés, ott a pont szürke
    assert_eq!(elerheto(&app, "menuToolsPublishFtp"), !cfg!(windows));
    assert!(elerheto(&app, "albumMenuExportAsHtml"));
    assert!(elerheto(&app, "recentMenuExportAsHtml"));
    Ok(())
}

#[test]
fn egeres_webexport_html_es_tallozas_platformfuggetlenul() -> Result<(), String> {
    let (ablak, app) = probaablak()?;
    let tmp = Ideiglenes::uj("html-flow")?;
    let gyorstar = tmp.path().join("gyorstar");
    let keptar = tmp.path().join("keptar");
    let cel_1 = tmp.path().join("kimenet-1");
    let cel_2 = tmp.path().join("kimenet-2");
    std::fs::create_dir_all(&gyorstar).map_err(hiba)?;
    let (allapot, mappa_ut) = teszt_mappa_allapottal(&keptar, "2024-nyar", 2)?;

    app.set_mappak(slint::ModelRc::new(slint::VecModel::from(vec![
        MappaElem {
            nev: "2024-nyar".into(),
            ut: mappa_ut.to_string_lossy().into_owned().into(),
            db: 2,
            ..MappaElem::default()
        },
    ])));
    app.set_aktiv_mappa(0);

    let valasztott = cel_2.clone();
    let kornyezet = WebExportKornyezet {
        gyorstar: Some(gyorstar.clone()),
        mappa_valaszto: Arc::new(move |_, _| Ok(Some(valasztott.clone()))),
        titok_forras: Arc::new(|| Box::new(MemoriaTitokKliens(Default::default()))),
        ..WebExportKornyezet::default()
    };
    let vez = bekot(&app, allapot, None, kornyezet);

    for ablak_mag in [675u32, 680u32, 685u32] {
        ablak.set_size(PhysicalSize::new(1000, ablak_mag));
        vegrehajt(&app, Parancs::WebExport(WebExportCel::Megnyitott), &|| {});
        varj_feltetelre(&app, &ablak, &vez, |a| {
            !a.global::<WebExportAllapot>().get_celmappa().is_empty()
        })?;
        let f = app.global::<WebExportAllapot>();
        assert!(f.get_nyitva());
        assert!(!f.get_ftp_mod());

        let (lx, ly) = (f.get_lap_x(), f.get_lap_y());
        // Mappa tallózása valódi egérkattintással
        kattint(&ablak, lx + 710.0, ly + 157.0);
        varj_feltetelre(&app, &ablak, &vez, |a| {
            a.global::<WebExportAllapot>().get_celmappa().as_str() == cel_2.to_string_lossy()
        })?;

        // Sablonválasztás kattintással (3. sor -> 3. sablon fehér)
        kattint(&ablak, lx + 120.0, ly + 286.0);
        assert_eq!(f.get_sablon_id().as_str(), "feher");

        // Szimbolikus Mégse gomb bezárja a párbeszédet
        kattint(&ablak, lx + 720.0, ly + 494.0);
        assert!(!app.global::<WebExportAllapot>().get_nyitva());
    }

    // Valós export lefuttatása a Tallózás által adott célmappába
    ablak.set_size(PhysicalSize::new(1000, 680));
    vegrehajt(&app, Parancs::WebExport(WebExportCel::Megnyitott), &|| {});
    varj_feltetelre(&app, &ablak, &vez, |a| {
        !a.global::<WebExportAllapot>().get_celmappa().is_empty()
    })?;
    let f = app.global::<WebExportAllapot>();
    f.set_celmappa(cel_1.to_string_lossy().into_owned().into());
    let (lx, ly) = (f.get_lap_x(), f.get_lap_y());
    kattint(&ablak, lx + 643.0, ly + 494.0);
    varj_feltetelre(&app, &ablak, &vez, |a| {
        !a.global::<WebExportAllapot>().get_kesz_mappa().is_empty()
            || !a.global::<WebExportAllapot>().get_hiba_uzenet().is_empty()
    })?;

    let f = app.global::<WebExportAllapot>();
    assert_eq!(f.get_hiba_uzenet().as_str(), "");
    assert_eq!(f.get_kesz_mappa().as_str(), cel_1.to_string_lossy());
    assert!(cel_1.join("index.html").is_file());
    assert!(cel_1.join("index0.html").is_file());
    assert!(cel_1.join("thumbnail").join("kep-0.jpg").is_file());
    assert!(cel_1.join("image").join("kep-0.jpg").is_file());
    assert!(f.get_kesz_oldalak() >= 3);

    // Jobb kattintásos mappa-parancs is nyitja a célzott mappát
    f.set_nyitva(false);
    app.global::<HelyiMenuAllapot>()
        .set_mappa_ut(mappa_ut.to_string_lossy().into_owned().into());
    vegrehajt(&app, Parancs::WebExport(WebExportCel::HelyiMappa), &|| {});
    varj_feltetelre(&app, &ablak, &vez, |a| {
        a.global::<WebExportAllapot>().get_nyitva()
    })?;

    // Album helyi menüjéből indított export is nyílik
    let f = app.global::<WebExportAllapot>();
    f.set_nyitva(false);
    app.global::<HelyiMenuAllapot>()
        .set_album_token(Default::default());
    album_vegrehajt(&app, AlbumMuvelet::ExportAsHtml);
    varj_feltetelre(&app, &ablak, &vez, |a| {
        a.global::<WebExportAllapot>().get_nyitva()
    })?;
    Ok(())
}

#[test]
fn a_betoltes_alatti_tallozas_es_valasztas_nem_vesz_el_991() -> Result<(), String> {
    let (_ablak, app) = probaablak()?;
    let tmp = Ideiglenes::uj("verseny")?;
    let gyorstar = tmp.path().join("gyorstar");
    std::fs::create_dir_all(&gyorstar).map_err(hiba)?;
    crate::beallitas_tar::kiir(
        &gyorstar,
        &[(KULCS_MERET, TaroltErtek::Szoveg("1".to_owned()))],
    )
    .map_err(hiba)?;
    let (allapot, _) = teszt_mappa_allapottal(tmp.path(), "2024-nyar", 1)?;
    let cel = tmp.path().join("valasztott");
    let valasztott = cel.clone();
    // a betöltés a zsilip nyitásáig a kulcstárnál vár, tehát biztosan a Tallózás után fejeződik be
    let zsilip = Arc::new(Mutex::new(()));
    let zart = zsilip.lock().map_err(hiba)?;
    let betoltesi_zsilip = Arc::clone(&zsilip);
    let vez = bekot(
        &app,
        allapot,
        None,
        WebExportKornyezet {
            gyorstar: Some(gyorstar),
            mappa_valaszto: Arc::new(move |_, _| Ok(Some(valasztott.clone()))),
            titok_forras: Arc::new(move || {
                let _nyitva = betoltesi_zsilip.lock();
                Box::new(MemoriaTitokKliens(Default::default()))
            }),
            ..WebExportKornyezet::default()
        },
    );
    vegrehajt(&app, Parancs::WebExport(WebExportCel::Megnyitott), &|| {});
    let f = app.global::<WebExportAllapot>();
    f.invoke_tallozas_kerve();
    f.set_film_index(1);
    f.set_sablon_id("feher".into());
    drop(zart);
    // a két háttérmunka tetszőleges sorrendben érhet be: a próba mindkettő eredményét megvárja
    let hatarido = Instant::now() + Duration::from_secs(10);
    let kesz = || f.get_meret_index() == 1 && f.get_celmappa().as_str() == cel.to_string_lossy();
    while !kesz() && Instant::now() < hatarido {
        vez.utem_most(&app);
        std::thread::sleep(Duration::from_millis(5));
    }
    assert_eq!(f.get_meret_index(), 1, "a mentett méret elveszett");
    assert_eq!(f.get_celmappa().as_str(), cel.to_string_lossy());
    assert_eq!(f.get_film_index(), 1);
    assert_eq!(f.get_sablon_id().as_str(), "feher");
    Ok(())
}

#[test]
fn a_rejtett_es_a_keresesen_kivuli_kep_nem_exportalodik_991() -> Result<(), String> {
    let (ablak, app) = probaablak()?;
    let tmp = Ideiglenes::uj("rejtett")?;
    let (allapot, mappa_ut) = teszt_mappa_allapottal(tmp.path(), "2024-nyar", 4)?;
    app.set_mappak(slint::ModelRc::new(slint::VecModel::from(vec![
        MappaElem {
            nev: "2024-nyar".into(),
            ut: mappa_ut.to_string_lossy().into_owned().into(),
            fajta: "folder".into(),
            ..MappaElem::default()
        },
    ])));
    app.set_aktiv_mappa(0);
    std::fs::write(
        mappa_ut.join(".picasa.ini"),
        "[kep-0.jpg]\r\ncaption=nyari felirat\r\nkeywords=titkos-kulcsszo\r\n",
    )
    .map_err(hiba)?;
    let vez = bekot(
        &app,
        Rc::clone(&allapot),
        None,
        WebExportKornyezet {
            titok_forras: Arc::new(|| Box::new(MemoriaTitokKliens(Default::default()))),
            ..WebExportKornyezet::default()
        },
    );
    allapot
        .borrow_mut()
        .rejtettek_beallit([mappa_ut.join("kep-1.jpg")].into_iter().collect());

    let exportal = |cel: WebExportCel, nev: &str| -> Result<Vec<String>, String> {
        vegrehajt(&app, Parancs::WebExport(cel), &|| {});
        let f = app.global::<WebExportAllapot>();
        let ki = tmp.path().join(nev);
        f.set_celmappa(ki.to_string_lossy().into_owned().into());
        let _ = rajz(&ablak);
        f.invoke_export_kerve();
        varj_feltetelre(&app, &ablak, &vez, |a| {
            let f = a.global::<WebExportAllapot>();
            !f.get_kesz_mappa().is_empty() || !f.get_hiba_uzenet().is_empty()
        })?;
        assert_eq!(f.get_hiba_uzenet().as_str(), "");
        f.set_nyitva(false);
        // a felirat az oldalra kerül, a kulcsszó és az ini nem
        let kimenet = biztonsag::pillanatkep(&ki)?;
        let van = |szo: &str| {
            kimenet
                .iter()
                .any(|(_, tartalom)| tartalom.windows(szo.len()).any(|a| a == szo.as_bytes()))
        };
        assert!(van("nyari felirat"));
        assert!(!van("titkos-kulcsszo"), "a kulcsszó kikerült");
        assert!(!kimenet.iter().any(|(ut, _)| ut.ends_with(".picasa.ini")));
        let mut nevek = Vec::new();
        for bejegyzes in std::fs::read_dir(ki.join("image")).map_err(hiba)? {
            nevek.push(
                bejegyzes
                    .map_err(hiba)?
                    .file_name()
                    .to_string_lossy()
                    .into_owned(),
            );
        }
        nevek.sort();
        Ok(nevek)
    };

    let lathato = ["kep-0.jpg", "kep-2.jpg", "kep-3.jpg"];
    assert_eq!(exportal(WebExportCel::Megnyitott, "megnyitott")?, lathato);
    app.global::<HelyiMenuAllapot>()
        .set_mappa_ut(mappa_ut.to_string_lossy().into_owned().into());
    assert_eq!(exportal(WebExportCel::HelyiMappa, "helyi")?, lathato);

    let talalatok = [0, 1, 3].map(|i| mappa_ut.join(format!("kep-{i}.jpg")));
    allapot
        .borrow_mut()
        .szurd(Some(talalatok.into_iter().collect()));
    assert_eq!(
        exportal(WebExportCel::Megnyitott, "kereses")?,
        ["kep-0.jpg", "kep-3.jpg"]
    );
    Ok(())
}

#[test]
fn az_esc_a_cimmezobol_is_zarja_a_parbeszedet_991() -> Result<(), String> {
    let (ablak, app) = probaablak()?;
    ablak.set_size(PhysicalSize::new(1000, 680));
    let tmp = Ideiglenes::uj("esc")?;
    let (allapot, _) = teszt_mappa_allapottal(tmp.path(), "2024-nyar", 1)?;
    let _vez = bekot(&app, allapot, None, WebExportKornyezet::default());
    vegrehajt(&app, Parancs::WebExport(WebExportCel::Megnyitott), &|| {});
    let _ = rajz(&ablak);
    let f = app.global::<WebExportAllapot>();
    kattint(&ablak, f.get_lap_x() + 60.0, f.get_lap_y() + 99.0);
    gepel(&ablak, "x");
    assert!(f.get_album_cim().contains('x'), "a mező nem kapott fókuszt");
    let esc: slint::SharedString = Key::Escape.into();
    ablak.dispatch_event(WindowEvent::KeyPressed { text: esc.clone() });
    ablak.dispatch_event(WindowEvent::KeyReleased { text: esc });
    assert!(!f.get_nyitva(), "az Esc nem zárta be a párbeszédet");
    Ok(())
}

#[test]
fn ftp_fiok_kezeles_es_kozzetetel_valodi_eger_es_billentyuzettel() -> Result<(), String> {
    const JELSZO: &str = "Jelszo-Q7x-titok";
    let (ablak, app) = probaablak()?;
    ablak.set_size(PhysicalSize::new(1000, 680));
    let tmp = Ideiglenes::uj("ftp-ui")?;
    let gyorstar = tmp.path().join("gyorstar");
    let keptar = tmp.path().join("keptar");
    std::fs::create_dir_all(&gyorstar).map_err(hiba)?;
    let (allapot, _) = teszt_mappa_allapottal(&keptar, "2024-nyar", 1)?;
    let titok_kozos = Arc::new(KozosMemoriaTitok::default());

    let listener = TcpListener::bind("127.0.0.1:0").map_err(hiba)?;
    let port = listener.local_addr().map_err(hiba)?.port();
    let feltoltott = Arc::new(Mutex::new(Vec::<String>::new()));
    let feltoltott_klon = Arc::clone(&feltoltott);
    let szal = std::thread::spawn(move || {
        let Ok((mut ctrl, _)) = listener.accept() else {
            return;
        };
        let _ = ctrl.write_all(b"220 Teszt FTP\r\n");
        let Ok(c2) = ctrl.try_clone() else { return };
        let mut r = BufReader::new(c2);
        let mut dirs = std::collections::HashSet::<String>::new();
        let mut cur = Vec::<String>::new();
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
            } else if let Some(d) = p.strip_prefix("CWD ") {
                if d == "/" {
                    cur.clear();
                    let _ = ctrl.write_all(b"250 OK\r\n");
                } else {
                    let mut n = cur.clone();
                    n.push(d.to_owned());
                    if dirs.contains(&n.join("/")) {
                        cur = n;
                        let _ = ctrl.write_all(b"250 OK\r\n");
                    } else {
                        let _ = ctrl.write_all(b"550 NO\r\n");
                    }
                }
            } else if let Some(d) = p.strip_prefix("MKD ") {
                let mut n = cur.clone();
                n.push(d.to_owned());
                dirs.insert(n.join("/"));
                let _ = ctrl.write_all(b"257 OK\r\n");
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
            } else if let Some(fnm) = p.strip_prefix("STOR ") {
                let _ = ctrl.write_all(b"150 GO\r\n");
                if let Some(l) = dl.take() {
                    if let Ok((mut s2, _)) = l.accept() {
                        let mut b = Vec::new();
                        let _ = s2.read_to_end(&mut b);
                        if let Ok(mut g) = feltoltott_klon.lock() {
                            g.push(fnm.to_owned());
                        }
                    }
                }
                let _ = ctrl.write_all(b"226 OK\r\n");
            } else if p == "QUIT" {
                let _ = ctrl.write_all(b"221 BYE\r\n");
                break;
            }
        }
    });

    let tk = Arc::clone(&titok_kozos);
    let vez = bekot(
        &app,
        allapot,
        None,
        WebExportKornyezet {
            gyorstar: Some(gyorstar.clone()),
            titok_forras: Arc::new(move || Box::new(MemoriaTitokKliens(Arc::clone(&tk)))),
            ftp_port: port,
            ftp_idotullepes: Duration::from_secs(5),
            ..WebExportKornyezet::default()
        },
    );

    // Windowson a menüpont szürke, a párbeszéd ott is próbálható
    app.global::<WebExportAllapot>()
        .invoke_nyitas_kerve(true, Default::default());
    // Fiók hiányában az FTP-fiók kezelő automatikusan kinyílik
    varj_feltetelre(&app, &ablak, &vez, |a| {
        a.global::<WebExportAllapot>().get_ftp_szerkeszto_nyitva()
    })?;
    let f = app.global::<WebExportAllapot>();
    let (fx, fy) = (f.get_ftp_lap_x(), f.get_ftp_lap_y());
    kivalaszt_es_gepel(&ablak, fx + 80.0, fy + 72.0, "Helyi FTP");
    kivalaszt_es_gepel(&ablak, fx + 80.0, fy + 130.0, "127.0.0.1");
    kivalaszt_es_gepel(&ablak, fx + 80.0, fy + 188.0, "teszt");
    kivalaszt_es_gepel(&ablak, fx + 80.0, fy + 246.0, JELSZO);
    kivalaszt_es_gepel(&ablak, fx + 80.0, fy + 304.0, "/ftp");
    kattint(&ablak, fx + 350.0, fy + 365.0);

    varj_feltetelre(&app, &ablak, &vez, |a| {
        !a.global::<WebExportAllapot>().get_ftp_szerkeszto_nyitva()
    })?;
    let f = app.global::<WebExportAllapot>();
    assert_eq!(f.get_ftp_fiokok().row_count(), 1);

    let (lx, ly) = (f.get_lap_x(), f.get_lap_y());
    // Az xml sablon kiválasztása az FTP legördülőjében, majd Közzététel kattintás
    kattint(&ablak, lx + 635.0, ly + 360.0);
    varj_feltetelre(&app, &ablak, &vez, |a| {
        !a.global::<WebExportAllapot>().get_kesz_fiok().is_empty()
            || !a.global::<WebExportAllapot>().get_hiba_uzenet().is_empty()
    })?;
    let _ = szal.join();

    let f = app.global::<WebExportAllapot>();
    assert_eq!(f.get_hiba_uzenet().as_str(), "");
    assert_eq!(f.get_kesz_fiok().as_str(), "Helyi FTP");
    let lista = feltoltott.lock().map_err(hiba)?;
    assert!(lista.contains(&"index.html".to_owned()));

    let ini = IniBeallitasTar::uj(gyorstar);
    let tk_olvas = MemoriaTitokKliens(titok_kozos);
    let tar = FtpFiokTar::uj(&ini, &tk_olvas);
    let fiokok = tar.listaz();
    assert_eq!(fiokok.len(), 1);

    // a jelszó a kulcstárban van, a lemezre (ini, napló, gyorstár) semmi nem vitte ki
    let azonosito = &fiokok.first().ok_or("nincs mentett fiók")?.account_id;
    assert_eq!(tar.jelszo(azonosito)?.as_deref(), Some(JELSZO));
    assert_eq!(f.get_ftp_fiok_jelszo().as_str(), "");
    let keresett = JELSZO.as_bytes();
    for (ut, tartalom) in biztonsag::pillanatkep(tmp.path())? {
        assert!(
            !tartalom.windows(keresett.len()).any(|a| a == keresett),
            "a jelszó lemezre került: {}",
            ut.display()
        );
    }
    Ok(())
}

#[test]
fn a_parbeszedek_felulethusege_a_picasapy_kepeihez_991() -> Result<(), String> {
    let (ablak, app) = probaablak()?;
    ablak.set_size(PhysicalSize::new(1000, 680));
    let tmp = Ideiglenes::uj("felulethuseg")?;
    let mappa = tmp.path().join("meres");
    std::fs::create_dir_all(&mappa).map_err(hiba)?;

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

    let f = app.global::<WebExportAllapot>();
    f.set_album_cim("2024-nyar".into());
    f.set_celmappa("/tmp/picasapy-webexport/home/Pictures/Picasa HTML exportok/2024-nyar".into());
    f.set_meret_index(3);
    f.set_film_index(0);

    let mer = |nev: &str,
               ref_fajl: &str,
               (x, y, szel, mag): (u32, u32, u32, u32),
               (rx, ry): (u32, u32),
               hatar_szazalek: usize,
               ures_kivagas: Option<(u32, u32, u32, u32)>|
     -> Result<(), String> {
        let img = rajz(&ablak);
        let sajat = image::imageops::crop_imm(&img, x, y, szel, mag).to_image();
        let ref_ut = picasapy_referencia_fajl(&format!("picasapy-webexport-991/{ref_fajl}"))?;
        let referencia = image::open(&ref_ut).map_err(hiba)?.into_rgb8();
        let vart = image::imageops::crop_imm(&referencia, rx, ry, szel, mag).to_image();
        let alap = *vart.get_pixel(3, 3);
        let ures = RgbImage::from_pixel(szel, mag, alap);

        let ut_s = mappa.join(format!("{nev}-sajat.png"));
        let ut_v = mappa.join(format!("{nev}-vart.png"));
        let ut_u = mappa.join(format!("{nev}-ures.png"));
        sajat.save(&ut_s).map_err(hiba)?;
        vart.save(&ut_v).map_err(hiba)?;
        ures.save(&ut_u).map_err(hiba)?;

        let eredmeny = png_osszevetese(&ut_s, &ut_v, 64)?;
        let (doboz, doboz_osszes) = if let Some((ux, uy, usz, um)) = ures_kivagas {
            let v_sub = image::imageops::crop_imm(&vart, ux, uy, usz, um).to_image();
            let u_sub = RgbImage::from_pixel(usz, um, alap);
            let u_sub_s = mappa.join(format!("{nev}-ures-sub.png"));
            let v_sub_s = mappa.join(format!("{nev}-vart-sub.png"));
            u_sub.save(&u_sub_s).map_err(hiba)?;
            v_sub.save(&v_sub_s).map_err(hiba)?;
            let e = png_osszevetese(&u_sub_s, &v_sub_s, 64)?;
            (e.eltero_pixel, e.osszes_pixel)
        } else {
            let e = png_osszevetese(&ut_u, &ut_v, 64)?;
            (e.eltero_pixel, e.osszes_pixel)
        };
        let osszes = eredmeny.osszes_pixel;
        writeln!(
            std::io::stdout(),
            "FELULETHUSEG: {nev} terulet={x},{y},{szel}x{mag} kuszob=64 eltero={}/{osszes}\n\
             ELLENPROBA: {nev} ures_doboz={doboz}/{doboz_osszes}",
            eredmeny.eltero_pixel,
        )
        .map_err(hiba)?;
        if eredmeny.eltero_pixel * 100 > osszes * hatar_szazalek {
            return Err(format!("{nev}: az elteres {hatar_szazalek}% folott van"));
        }
        if doboz * 100 <= doboz_osszes * hatar_szazalek {
            return Err(format!("{nev}: az ures doboz ellenproba atmenne"));
        }
        Ok(())
    };

    // 1. HTML mód (szürke sablon, 760x521)
    f.set_ftp_mod(false);
    f.set_sablon_id("szurke".into());
    f.set_ftp_szerkeszto_nyitva(false);
    f.set_megszakitas_kerdes(false);
    f.set_nyitva(true);
    vez.utem_most(&app);
    let _ = rajz(&ablak);
    mer(
        "webexport-html",
        "webexport-html.png",
        (120, 80, 760, 521),
        (0, 0),
        5,
        None,
    )?;

    // 2. HTML XML-sablon kiválasztás (760x521)
    f.set_sablon_id("xml".into());
    vez.utem_most(&app);
    mer(
        "webexport-xml",
        "webexport-xml.png",
        (120, 80, 760, 521),
        (0, 0),
        5,
        None,
    )?;

    // 3. Megszakítás megerősítése (332x99 a párbeszéd közepén)
    f.set_megszakitas_kerdes(true);
    let _ = rajz(&ablak);
    mer(
        "webexport-cancel",
        "webexport-cancel.png",
        (120, 80, 760, 521),
        (0, 0),
        5,
        Some((214, 212, 332, 99)),
    )?;
    // a kérdés doboza a teljes lapnak kis része: külön is mérve
    let kerdes = (f.get_megse_lap_x() as u32, f.get_megse_lap_y() as u32);
    mer(
        "webexport-cancel-doboz",
        "webexport-cancel.png",
        (kerdes.0, kerdes.1, 332, 99),
        (214, 212),
        5,
        None,
    )?;
    f.set_megszakitas_kerdes(false);

    // 4. FTP-mód (fehér sablon, üres fióklista, 760x387)
    f.set_ftp_mod(true);
    f.set_sablon_id("feher".into());
    vez.utem_most(&app);
    let _ = rajz(&ablak);
    mer(
        "webexport-ftp",
        "webexport-ftp.png",
        (120, 147, 760, 387),
        (0, 0),
        5,
        Some((12, 12, 170, 315)),
    )?;

    // 5. FTP-fiókok kezelése overlay (390x385)
    f.set_ftp_szerkesztett_id(Default::default());
    f.set_ftp_fiok_gyoker("/".into());
    f.set_ftp_szerkeszto_nyitva(true);
    let _ = rajz(&ablak);
    mer(
        "ftp-account-dialog",
        "ftp-account-dialog.png",
        (120, 147, 760, 387),
        (0, 0),
        5,
        Some((185, 345, 390, 40)),
    )?;
    let fiokok = (f.get_ftp_lap_x() as u32, f.get_ftp_lap_y() as u32);
    mer(
        "ftp-account-dialog-doboz",
        "ftp-account-dialog.png",
        (fiokok.0, fiokok.1, 390, 385),
        (185, 1),
        2,
        None,
    )?;
    Ok(())
}
