//! A bal oldalsáv és a rács közötti fogantyú valódi egéreseményei és képmérései (#413).

use std::cell::Cell;
use std::io::Write;
use std::path::{Path, PathBuf};
use std::rc::Rc;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::thread;
use std::time::{Duration, Instant, SystemTime};

use slint::platform::software_renderer::MinimalSoftwareWindow;
use slint::platform::{PointerEventButton, WindowEvent};
use slint::{ComponentHandle, LogicalPosition, PhysicalSize, Rgb8Pixel};

use crate::beallitas_tar::{TaroltMappalistaAdat, BEALLITAS_FAJL};
use crate::felulet::Kezelo;
use crate::mappalista_nezet::RendszerMappak;
use crate::munkasok::{Eredmeny, InduloBeallitas};
use crate::ures_allapot::tesztek::{probaablak, ProbaOra, HATTERVARAS_FELSO_KORLAT};
use crate::AppWindow;

const ABLAK_SZELESSEG: usize = 1000;
const ALAP_MAGASSAG: usize = 680;
const FELULET_KUSZOB: u8 = 64;
const FOGANTYU_MINTA_X: usize = 243;
const FOGANTYU_MINTA_Y: usize = 120;

static KOVETKEZO_PROBA: AtomicUsize = AtomicUsize::new(0);

struct TesztGyorstar(PathBuf);

impl TesztGyorstar {
    fn uj() -> Result<Self, String> {
        let gyoker = Path::new(env!("CARGO_MANIFEST_DIR"))
            .ancestors()
            .nth(2)
            .ok_or_else(|| "nem található a munkafa gyökere".to_string())?
            .join(".tmp")
            .join(format!(
                "pr-413-elvalaszto-{}-{}",
                std::process::id(),
                KOVETKEZO_PROBA.fetch_add(1, Ordering::SeqCst)
            ));
        if gyoker.exists() {
            std::fs::remove_dir_all(&gyoker).map_err(|hiba| hiba.to_string())?;
        }
        std::fs::create_dir_all(&gyoker).map_err(|hiba| hiba.to_string())?;
        Ok(Self(gyoker))
    }
}

impl Drop for TesztGyorstar {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

fn rajzol(ablak: &MinimalSoftwareWindow) -> Vec<Rgb8Pixel> {
    slint::platform::update_timers_and_animations();
    let meret = ablak.size();
    let szelesseg = usize::try_from(meret.width).unwrap_or(ABLAK_SZELESSEG);
    let magassag = usize::try_from(meret.height).unwrap_or(ALAP_MAGASSAG);
    let mut puffer = vec![Rgb8Pixel::default(); szelesseg * magassag];
    ablak.request_redraw();
    ablak.draw_if_needed(|rajzolo| {
        rajzolo.render(&mut puffer, szelesseg);
    });
    puffer
}

fn varj_stabil_kepre(ablak: &MinimalSoftwareWindow) -> Result<Vec<Rgb8Pixel>, String> {
    let hatarido = Instant::now() + HATTERVARAS_FELSO_KORLAT;
    let mut elozo = None;
    let mut egyezo = 0;
    while Instant::now() < hatarido {
        let kep = rajzol(ablak);
        if elozo.as_ref() == Some(&kep) {
            egyezo += 1;
            if egyezo >= 4 {
                return Ok(kep);
            }
        } else {
            egyezo = 0;
        }
        elozo = Some(kep);
        thread::sleep(Duration::from_millis(20));
    }
    Err("a fogantyú képe a határidőn belül nem állandósult".to_string())
}

fn varj_ablakot(ablak: &MinimalSoftwareWindow, ido: Duration) {
    let hatarido = Instant::now() + ido;
    while Instant::now() < hatarido {
        let _ = rajzol(ablak);
        thread::sleep(Duration::from_millis(20));
    }
}

fn varj_mentesszamra(
    ablak: &MinimalSoftwareWindow,
    mentesszam: &Cell<usize>,
    vart: usize,
) -> Result<(), String> {
    let hatarido = Instant::now() + Duration::from_secs(3);
    while Instant::now() < hatarido {
        let _ = rajzol(ablak);
        let aktualis = mentesszam.get();
        if aktualis == vart {
            return Ok(());
        }
        if aktualis > vart {
            return Err(format!(
                "a mentés {aktualis} alkalommal futott, nem {vart}-szer"
            ));
        }
        thread::sleep(Duration::from_millis(20));
    }
    Err(format!(
        "3 másodpercen belül nem futott le a {vart}. mentés"
    ))
}

fn varj_mentesszam_valtozatlansagra(
    ablak: &MinimalSoftwareWindow,
    mentesszam: &Cell<usize>,
    vart: usize,
    ido: Duration,
) -> Result<(), String> {
    let hatarido = Instant::now() + ido;
    while Instant::now() < hatarido {
        let _ = rajzol(ablak);
        if mentesszam.get() != vart {
            return Err(format!(
                "a mentések száma {} lett a várt {vart} helyett",
                mentesszam.get()
            ));
        }
        thread::sleep(Duration::from_millis(20));
    }
    Ok(())
}

fn varj_fajl_valtozasra(
    ablak: &MinimalSoftwareWindow,
    ut: &Path,
    eredeti_adat: &[u8],
    eredeti_modositva: SystemTime,
    ido: Duration,
) -> Result<(), String> {
    let hatarido = Instant::now() + ido;
    while Instant::now() < hatarido {
        let _ = rajzol(ablak);
        let adat = std::fs::read(ut).map_err(|hiba| hiba.to_string())?;
        let modositva = std::fs::metadata(ut)
            .and_then(|adat| adat.modified())
            .map_err(|hiba| hiba.to_string())?;
        if adat != eredeti_adat || modositva != eredeti_modositva {
            return Err("a valódi beállításfájl megváltozott".to_string());
        }
        thread::sleep(Duration::from_millis(20));
    }
    Ok(())
}

fn huz(ablak: &MinimalSoftwareWindow, app: &AppWindow, honnan_x: f32, hova_x: f32, y: f32) {
    let honnan = LogicalPosition::new(honnan_x, y);
    let hova = LogicalPosition::new(hova_x, y);
    app.window()
        .dispatch_event(WindowEvent::PointerMoved { position: honnan });
    app.window().dispatch_event(WindowEvent::PointerPressed {
        position: honnan,
        button: PointerEventButton::Left,
    });
    app.window()
        .dispatch_event(WindowEvent::PointerMoved { position: hova });
    app.window().dispatch_event(WindowEvent::PointerReleased {
        position: hova,
        button: PointerEventButton::Left,
    });
    let _ = rajzol(ablak);
}

fn kattintas(ablak: &MinimalSoftwareWindow, app: &AppWindow, x: f32, y: f32) {
    let pont = LogicalPosition::new(x, y);
    app.window()
        .dispatch_event(WindowEvent::PointerMoved { position: pont });
    app.window().dispatch_event(WindowEvent::PointerPressed {
        position: pont,
        button: PointerEventButton::Left,
    });
    app.window().dispatch_event(WindowEvent::PointerReleased {
        position: pont,
        button: PointerEventButton::Left,
    });
    let _ = rajzol(ablak);
}

fn fogantyu_kurzora(
    app: &AppWindow,
    pont_x: f32,
    pont_y: f32,
) -> Option<slint::private_unstable_api::re_exports::MouseCursor> {
    use slint::private_unstable_api::re_exports::{
        vtable::VRc, ItemRc, ItemTreeNode, MouseCursor, TouchArea, WindowInner,
    };

    let window = app.window();
    let item_tree = WindowInner::from_pub(window).component();
    let item_tree_pin = VRc::borrow_pin(&item_tree);
    item_tree_pin
        .as_ref()
        .get_item_tree()
        .as_slice()
        .iter()
        .enumerate()
        .filter_map(|(index, csomopont)| {
            if !matches!(csomopont, ItemTreeNode::Item { .. }) {
                return None;
            }
            let index = u32::try_from(index).ok()?;
            let item = ItemRc::new(item_tree.clone(), index);
            let terulet = item.downcast::<TouchArea>()?;
            let kurzor = terulet.as_pin_ref().mouse_cursor();
            let geometria = item.geometry();
            let eredet = item.map_to_window(geometria.origin);
            let pont_rajta_van = pont_x >= eredet.x
                && pont_x < eredet.x + geometria.size.width
                && pont_y >= eredet.y
                && pont_y < eredet.y + geometria.size.height;
            (kurzor == MouseCursor::EwResize && pont_rajta_van).then_some(kurzor)
        })
        .next()
}

fn fogantyu_szin(pixelek: &[Rgb8Pixel]) -> [u8; 3] {
    let pixel = pixelek[FOGANTYU_MINTA_Y * ABLAK_SZELESSEG + FOGANTYU_MINTA_X];
    [pixel.r, pixel.g, pixel.b]
}

fn ellenoriz_fogantyu_szin(allapot: &str, pixelek: &[Rgb8Pixel], vart: u8) -> [u8; 3] {
    let mert = fogantyu_szin(pixelek);
    let mert_hex = format!("#{:02x}{:02x}{:02x}", mert[0], mert[1], mert[2]);
    let vart_hex = format!("#{vart:02x}{vart:02x}{vart:02x}");
    println!("FELULETSZIN: {allapot} mert={mert_hex} vart={vart_hex} tures=2");
    assert!(
        mert.iter().all(|csatorna| csatorna.abs_diff(vart) <= 2),
        "a fogantyú {allapot} színe {mert_hex}, a várt {vart_hex} ±2"
    );
    mert
}

fn meresi_geometria(ut: &Path) -> Result<(usize, usize, usize, usize), String> {
    let tartalom = std::fs::read_to_string(ut).map_err(|hiba| hiba.to_string())?;
    let mut x = None;
    let mut y = None;
    let mut szelesseg = None;
    let mut magassag = None;
    for sor in tartalom.lines() {
        let Some((kulcs, ertek)) = sor.split_once('=') else {
            continue;
        };
        let ertek = ertek
            .parse::<usize>()
            .map_err(|hiba| format!("hibás PicasaPy splitter-geometria: {hiba}"))?;
        match kulcs {
            "x" => x = Some(ertek),
            "y" => y = Some(ertek),
            "szelesseg" => szelesseg = Some(ertek),
            "magassag" => magassag = Some(ertek),
            _ => {}
        }
    }
    Ok((
        x.ok_or("hiányzó splitter x")?,
        y.ok_or("hiányzó splitter y")?,
        szelesseg.ok_or("hiányzó splitter szélesség")?,
        magassag.ok_or("hiányzó splitter magasság")?,
    ))
}

fn meresi_kivagas(
    pixelek: &[Rgb8Pixel],
    forras_szel: usize,
    cel: &Path,
    x: usize,
    y: usize,
    szelesseg: usize,
    magassag: usize,
) -> Result<(), String> {
    let mut kep = image::RgbImage::new(
        u32::try_from(szelesseg).map_err(|hiba| hiba.to_string())?,
        u32::try_from(magassag).map_err(|hiba| hiba.to_string())?,
    );
    for dy in 0..magassag {
        for dx in 0..szelesseg {
            let pixel = pixelek[(y + dy) * forras_szel + x + dx];
            kep.put_pixel(
                u32::try_from(dx).map_err(|hiba| hiba.to_string())?,
                u32::try_from(dy).map_err(|hiba| hiba.to_string())?,
                image::Rgb([pixel.r, pixel.g, pixel.b]),
            );
        }
    }
    kep.save(cel).map_err(|hiba| hiba.to_string())
}

fn felulethuseg_meres(gyorstar: &Path, pixelek: &[Rgb8Pixel], allapot: &str) -> Result<(), String> {
    let munkafa = Path::new(env!("CARGO_MANIFEST_DIR"))
        .ancestors()
        .nth(2)
        .ok_or_else(|| "nem található a munkafa gyökere".to_string())?;
    // a fő ág képtesztjeihez hasonlóan: környezeti változó, különben a `.meres/` mappa; ha
    // egyik sincs (például a CI-n), az összevetés kimarad, a színpróba ettől függetlenül fut
    let meres = match std::env::var_os("PICARUST_PICASAPY_ELVALASZTO_DIR") {
        Some(mappa) => std::path::PathBuf::from(mappa),
        None => munkafa.join(".meres/picasapy-elvalaszto"),
    };
    if !meres.is_dir() {
        return Ok(());
    }
    let referencia = meres.join(format!("picasapy-splitter-{allapot}-crop.png"));
    let geometria = meres.join("picasapy-splitter-geometria.txt");
    if !referencia.is_file() || !geometria.is_file() {
        return Err(format!(
            "hiányzik a PicasaPy {allapot} állapotának offscreen mérési képe"
        ));
    }
    let (x, y, fogantyu_szel, fogantyu_mag) = meresi_geometria(&geometria)?;
    let picasarust = gyorstar.join(format!("picarust-splitter-{allapot}-crop.png"));
    meresi_kivagas(
        pixelek,
        ABLAK_SZELESSEG,
        &picasarust,
        x,
        y,
        fogantyu_szel,
        fogantyu_mag,
    )?;
    let elteres = crate::kepernyokep::png_osszevetese(&picasarust, &referencia, FELULET_KUSZOB)?;
    let sor = format!(
        "FELULETHUSEG: elvalaszto-{allapot} kuszob={} eltero={}/{}\n",
        FELULET_KUSZOB, elteres.eltero_pixel, elteres.osszes_pixel
    );
    std::io::stdout()
        .lock()
        .write_all(sor.as_bytes())
        .map_err(|hiba| hiba.to_string())?;
    assert!(
        elteres.eltero_pixel * 100 <= elteres.osszes_pixel * 5,
        "a fogantyú {allapot} képe több mint 5%-ban eltér a PicasaPy-referenciától"
    );
    Ok(())
}

fn varj_beallitasra(
    ablak: &MinimalSoftwareWindow,
    ut: &Path,
    vart_sor: &str,
) -> Result<(), String> {
    let hatarido = Instant::now() + HATTERVARAS_FELSO_KORLAT;
    while Instant::now() < hatarido {
        let _ = rajzol(ablak);
        if std::fs::read_to_string(ut)
            .is_ok_and(|tartalom| tartalom.lines().any(|sor| sor.trim() == vart_sor))
        {
            return Ok(());
        }
        thread::sleep(Duration::from_millis(20));
    }
    Err(format!("nem jelent meg a beállításban: {vart_sor}"))
}

#[test]
fn a_fogantyu_kurzorat_eltolo_fogassal_es_harom_ablakmagassagon_lehet_huzni() -> Result<(), String>
{
    let (ablak, app) = probaablak()?;
    let gyorstar = TesztGyorstar::uj()?;
    let kezelo = Kezelo::teszt_uj(
        &app,
        gyorstar.0.join("keptar"),
        gyorstar.0.clone(),
        RendszerMappak::default(),
        Vec::new(),
    );

    assert_eq!(
        fogantyu_kurzora(&app, 243.0, 120.0),
        Some(slint::private_unstable_api::re_exports::MouseCursor::EwResize)
    );
    assert_eq!(
        fogantyu_kurzora(&app, 500.0, 120.0),
        None,
        "az elválasztótól távol nem érvényes a fogantyú kurzora"
    );
    assert!((app.get_oldalsav_szelesseg() - 240.0).abs() <= 0.1);

    for magassag in [675, 680, 685] {
        app.window()
            .set_size(PhysicalSize::new(ABLAK_SZELESSEG as u32, magassag));
        let _ = rajzol(&ablak);
        let start = app.get_oldalsav_szelesseg() + 3.0;
        huz(&ablak, &app, start, 420.0, 120.0);
        assert!(
            (app.get_oldalsav_szelesseg() - 417.0).abs() <= 0.1,
            "{magassag} px-es ablaknál a 3 px-es fogás mellett 417 px kell, nem a fogantyú bal széle"
        );
        huz(&ablak, &app, 420.0, 10.0, 120.0);
        assert!((app.get_oldalsav_szelesseg() - 240.0).abs() <= 0.1);
    }

    huz(&ablak, &app, 243.0, 990.0, 120.0);
    assert!((app.get_oldalsav_szelesseg() - 760.0).abs() <= 0.1);
    huz(&ablak, &app, 763.0, 420.0, 120.0);
    assert!((app.get_oldalsav_szelesseg() - 417.0).abs() <= 0.1);

    drop(kezelo);
    Ok(())
}

#[test]
fn indulo_beallitas_elott_az_ablakszelesseg_nem_indit_mentest() -> Result<(), String> {
    let (ablak, app) = probaablak()?;
    let gyorstar = TesztGyorstar::uj()?;
    let beallitas_ut = gyorstar.0.join(BEALLITAS_FAJL);
    std::fs::write(&beallitas_ut, "view/folderPaneWidth=360\n").map_err(|hiba| hiba.to_string())?;
    varj_ablakot(&ablak, Duration::from_millis(450));
    let mut kezelo =
        Kezelo::teszt_uj_indulo_nelkul(&app, gyorstar.0.join("keptar"), gyorstar.0.clone());
    let eredeti_adat = std::fs::read(&beallitas_ut).map_err(|hiba| hiba.to_string())?;
    let eredeti_modositva = std::fs::metadata(&beallitas_ut)
        .and_then(|adat| adat.modified())
        .map_err(|hiba| hiba.to_string())?;

    app.window()
        .set_size(PhysicalSize::new(1200, ALAP_MAGASSAG as u32));
    varj_fajl_valtozasra(
        &ablak,
        &beallitas_ut,
        &eredeti_adat,
        eredeti_modositva,
        Duration::from_millis(500),
    )?;

    kezelo
        .eredmeny_kuldo()
        .send(Eredmeny::InduloBeallitas(InduloBeallitas {
            tarolt: crate::beallitas_tar::beolvas(&gyorstar.0),
            ..InduloBeallitas::default()
        }))
        .map_err(|hiba| hiba.to_string())?;
    kezelo.kepernyokep_utem(&app);
    assert!(
        (app.get_oldalsav_szelesseg() - 360.0).abs() <= 0.1,
        "az induló 360 px-es beállításnak a korábbi ablakváltozás után is be kell töltődnie"
    );
    varj_fajl_valtozasra(
        &ablak,
        &beallitas_ut,
        &eredeti_adat,
        eredeti_modositva,
        Duration::from_millis(500),
    )?;

    drop(kezelo);
    Ok(())
}

#[test]
fn a_keskenyites_egyetlen_szelessegmentest_indit() -> Result<(), String> {
    let (ablak, app) = probaablak()?;
    let gyorstar = TesztGyorstar::uj()?;
    std::fs::write(
        gyorstar.0.join(BEALLITAS_FAJL),
        "view/folderPaneWidth=800\n",
    )
    .map_err(|hiba| hiba.to_string())?;
    varj_ablakot(&ablak, Duration::from_millis(450));
    let kezelo = Kezelo::teszt_uj(
        &app,
        gyorstar.0.join("keptar"),
        gyorstar.0.clone(),
        RendszerMappak::default(),
        Vec::new(),
    );
    let mentesszam = Rc::new(Cell::new(0));
    let mentesszam_cb = Rc::clone(&mentesszam);
    app.on_oldalsav_szelesseg_mentese(move |_| {
        mentesszam_cb.set(mentesszam_cb.get() + 1);
    });
    varj_ablakot(&ablak, Duration::from_millis(450));
    mentesszam.set(0);

    app.window()
        .set_size(PhysicalSize::new(600, ALAP_MAGASSAG as u32));
    let _ = rajzol(&ablak);
    varj_mentesszamra(&ablak, &mentesszam, 1)?;
    assert!((app.get_oldalsav_szelesseg() - 360.0).abs() <= 0.1);
    varj_mentesszam_valtozatlansagra(&ablak, &mentesszam, 1, Duration::from_millis(500))?;

    drop(kezelo);
    Ok(())
}

#[test]
fn a_mozgas_nelkuli_kattintas_nem_indit_szelessegmentest() -> Result<(), String> {
    let (ablak, app) = probaablak()?;
    let gyorstar = TesztGyorstar::uj()?;
    let beallitas_ut = gyorstar.0.join(BEALLITAS_FAJL);
    std::fs::write(
        &beallitas_ut,
        "; a mozdulatlan kattintas nem írhatja át\nview/folderPaneWidth = 240\n",
    )
    .map_err(|hiba| hiba.to_string())?;
    varj_ablakot(&ablak, Duration::from_millis(450));
    let kezelo = Kezelo::teszt_uj(
        &app,
        gyorstar.0.join("keptar"),
        gyorstar.0.clone(),
        RendszerMappak::default(),
        Vec::new(),
    );
    let eredeti_adat = std::fs::read(&beallitas_ut).map_err(|hiba| hiba.to_string())?;
    let eredeti_modositva = std::fs::metadata(&beallitas_ut)
        .and_then(|adat| adat.modified())
        .map_err(|hiba| hiba.to_string())?;
    for magassag in [675, 680, 685] {
        app.window()
            .set_size(PhysicalSize::new(ABLAK_SZELESSEG as u32, magassag));
        let _ = rajzol(&ablak);
        kattintas(&ablak, &app, 243.0, 120.0);
        app.window().set_size(PhysicalSize::new(1200, magassag));
        varj_fajl_valtozasra(
            &ablak,
            &beallitas_ut,
            &eredeti_adat,
            eredeti_modositva,
            Duration::from_millis(500),
        )?;
    }

    drop(kezelo);
    Ok(())
}

#[test]
fn a_mentes_a_lathato_szelre_kesik_es_uj_ablakon_is_visszajon() -> Result<(), String> {
    let (ablak, app) = probaablak()?;
    let gyorstar = TesztGyorstar::uj()?;
    let beallitas_ut = gyorstar.0.join(BEALLITAS_FAJL);
    let kezelo = Kezelo::teszt_uj(
        &app,
        gyorstar.0.join("keptar"),
        gyorstar.0.clone(),
        RendszerMappak::default(),
        Vec::new(),
    );

    app.window()
        .set_size(PhysicalSize::new(1200, ALAP_MAGASSAG as u32));
    let _ = rajzol(&ablak);
    huz(&ablak, &app, 243.0, 803.0, 120.0);
    assert!((app.get_oldalsav_szelesseg() - 800.0).abs() <= 0.1);
    varj_beallitasra(&ablak, &beallitas_ut, "view/folderPaneWidth=800")?;

    // az időzítő a próbaórán jár: a régi értékre vonatkozó állítás nem függ a falióra-időtől
    let ora = ProbaOra::megallit();
    for magassag in [675, 680, 685] {
        app.window().set_size(PhysicalSize::new(600, magassag));
        let _ = rajzol(&ablak);
    }
    assert!(
        std::fs::read_to_string(&beallitas_ut).is_ok_and(|adat| adat
            .lines()
            .any(|sor| sor.trim() == "view/folderPaneWidth=800")),
        "a 400 ms-os késleltetés előtt még a korábbi érték maradjon"
    );
    ora.leptet(Duration::from_millis(400));
    varj_beallitasra(&ablak, &beallitas_ut, "view/folderPaneWidth=360")?;
    assert!((app.get_oldalsav_szelesseg() - 360.0).abs() <= 0.1);
    drop(kezelo);
    drop(app);

    let uj_app = AppWindow::new().map_err(|hiba| hiba.to_string())?;
    uj_app.show().map_err(|hiba| hiba.to_string())?;
    uj_app.window().set_size(PhysicalSize::new(
        ABLAK_SZELESSEG as u32,
        ALAP_MAGASSAG as u32,
    ));
    assert_eq!(uj_app.window().size().width, ABLAK_SZELESSEG as u32);
    let _ = rajzol(&ablak);
    let uj_kezelo = Kezelo::teszt_uj(
        &uj_app,
        gyorstar.0.join("keptar"),
        gyorstar.0.clone(),
        RendszerMappak::default(),
        Vec::new(),
    );
    assert!((uj_app.get_oldalsav_szelesseg() - 360.0).abs() <= 0.1);

    drop(uj_kezelo);
    Ok(())
}

#[test]
fn a_nyugalmi_hover_es_nyomott_kep_szine_a_picasapyval_egyezik() -> Result<(), String> {
    let (ablak, app) = probaablak()?;
    let gyorstar = TesztGyorstar::uj()?;
    let kezelo = Kezelo::teszt_uj(
        &app,
        gyorstar.0.join("keptar"),
        gyorstar.0.clone(),
        RendszerMappak::default(),
        Vec::new(),
    );

    app.window().dispatch_event(WindowEvent::PointerMoved {
        position: LogicalPosition::new(10.0, 650.0),
    });
    let nyugalmi = varj_stabil_kepre(&ablak)?;
    felulethuseg_meres(&gyorstar.0, &nyugalmi, "idle")?;
    let nyugalmi_szin = ellenoriz_fogantyu_szin("nyugalmi", &nyugalmi, 0xcd);

    app.window().dispatch_event(WindowEvent::PointerMoved {
        position: LogicalPosition::new(243.0, 120.0),
    });
    let hover = varj_stabil_kepre(&ablak)?;
    felulethuseg_meres(&gyorstar.0, &hover, "hover")?;
    let hover_szin = ellenoriz_fogantyu_szin("hover", &hover, 0xb2);

    app.window().dispatch_event(WindowEvent::PointerPressed {
        position: LogicalPosition::new(243.0, 120.0),
        button: PointerEventButton::Left,
    });
    let nyomott = varj_stabil_kepre(&ablak)?;
    felulethuseg_meres(&gyorstar.0, &nyomott, "pressed")?;
    let nyomott_szin = ellenoriz_fogantyu_szin("nyomott", &nyomott, 0x98);
    assert_ne!(
        nyugalmi_szin, hover_szin,
        "nyugalmi és hover színnek el kell térnie"
    );
    assert_ne!(
        hover_szin, nyomott_szin,
        "hover és nyomott színnek el kell térnie"
    );
    assert_ne!(
        nyugalmi_szin, nyomott_szin,
        "nyugalmi és nyomott színnek el kell térnie"
    );
    app.window().dispatch_event(WindowEvent::PointerReleased {
        position: LogicalPosition::new(243.0, 120.0),
        button: PointerEventButton::Left,
    });

    drop(kezelo);
    Ok(())
}

fn erkezik_a_beallitas(
    kezelo: &mut Kezelo,
    app: &AppWindow,
    tarolt: TaroltMappalistaAdat,
) -> Result<(), String> {
    kezelo
        .eredmeny_kuldo()
        .send(Eredmeny::InduloBeallitas(InduloBeallitas {
            tarolt,
            ..InduloBeallitas::default()
        }))
        .map_err(|hiba| hiba.to_string())?;
    kezelo.kepernyokep_utem(app);
    Ok(())
}

/// 360 px a tárolt érték; a háttérszál a húzás előtt olvasta be, de csak utána ér célba.
fn korai_huzas_proba(huzas: &[f32], vart: f32, mentes_utan_erkezik: bool) -> Result<(), String> {
    let (ablak, app) = probaablak()?;
    let gyorstar = TesztGyorstar::uj()?;
    let beallitas_ut = gyorstar.0.join(BEALLITAS_FAJL);
    std::fs::write(&beallitas_ut, "view/folderPaneWidth=360\n").map_err(|h| h.to_string())?;
    let mut kezelo =
        Kezelo::teszt_uj_indulo_nelkul(&app, gyorstar.0.join("keptar"), gyorstar.0.clone());
    let tarolt = crate::beallitas_tar::beolvas(&gyorstar.0);
    let _ = rajzol(&ablak);

    // egyetlen lenyomás, köztes rajzolás nélkül: a nettó változás akár nulla is lehet
    let mut pont = LogicalPosition::new(243.0, 120.0);
    app.window()
        .dispatch_event(WindowEvent::PointerMoved { position: pont });
    app.window().dispatch_event(WindowEvent::PointerPressed {
        position: pont,
        button: PointerEventButton::Left,
    });
    for x in huzas {
        pont = LogicalPosition::new(*x, 120.0);
        app.window()
            .dispatch_event(WindowEvent::PointerMoved { position: pont });
    }
    app.window().dispatch_event(WindowEvent::PointerReleased {
        position: pont,
        button: PointerEventButton::Left,
    });
    let _ = rajzol(&ablak);

    let vart_sor = format!("view/folderPaneWidth={vart:.0}");
    if mentes_utan_erkezik {
        varj_beallitasra(&ablak, &beallitas_ut, &vart_sor)?;
    }
    erkezik_a_beallitas(&mut kezelo, &app, tarolt)?;
    assert!(
        (app.get_oldalsav_szelesseg() - vart).abs() <= 0.1,
        "a késve érkező 360 px nem írhatja felül a húzást: {} px",
        app.get_oldalsav_szelesseg()
    );
    varj_beallitasra(&ablak, &beallitas_ut, &vart_sor)?;
    assert!((app.get_oldalsav_szelesseg() - vart).abs() <= 0.1);

    drop(kezelo);
    Ok(())
}

#[test]
fn a_beallitas_elotti_huzas_nyer_es_mentodik() -> Result<(), String> {
    korai_huzas_proba(&[420.0], 417.0, false)
}

#[test]
fn a_beallitas_elott_mar_mentett_huzast_a_keso_ertek_nem_irja_felul() -> Result<(), String> {
    korai_huzas_proba(&[420.0], 417.0, true)
}

#[test]
fn a_beallitas_elott_oda_vissza_huzott_alapszelesseg_is_mentodik() -> Result<(), String> {
    korai_huzas_proba(&[420.0, 243.0], 240.0, false)
}

#[test]
fn a_szelesseget_nem_valtoztato_korai_huzas_utan_a_tarolt_ertek_ervenyesul() -> Result<(), String> {
    let (ablak, app) = probaablak()?;
    let gyorstar = TesztGyorstar::uj()?;
    let beallitas_ut = gyorstar.0.join(BEALLITAS_FAJL);
    std::fs::write(&beallitas_ut, "view/folderPaneWidth=360\n").map_err(|h| h.to_string())?;
    let mut kezelo =
        Kezelo::teszt_uj_indulo_nelkul(&app, gyorstar.0.join("keptar"), gyorstar.0.clone());
    let eredeti_adat = std::fs::read(&beallitas_ut).map_err(|h| h.to_string())?;
    let eredeti_modositva = std::fs::metadata(&beallitas_ut)
        .and_then(|adat| adat.modified())
        .map_err(|h| h.to_string())?;
    let _ = rajzol(&ablak);

    // a 240 px-es alsó korlátnál balra húzva semmi sem változik
    huz(&ablak, &app, 243.0, 10.0, 120.0);
    let tarolt = crate::beallitas_tar::beolvas(&gyorstar.0);
    erkezik_a_beallitas(&mut kezelo, &app, tarolt)?;
    assert!((app.get_oldalsav_szelesseg() - 360.0).abs() <= 0.1);
    varj_fajl_valtozasra(
        &ablak,
        &beallitas_ut,
        &eredeti_adat,
        eredeti_modositva,
        Duration::from_millis(900),
    )?;

    drop(kezelo);
    Ok(())
}

#[test]
fn az_ablaknal_szelesebb_tarolt_szelesseg_indulaskor_a_fajlban_erintetlen() -> Result<(), String> {
    let (ablak, app) = probaablak()?;
    let gyorstar = TesztGyorstar::uj()?;
    let beallitas_ut = gyorstar.0.join(BEALLITAS_FAJL);
    std::fs::write(&beallitas_ut, "view/folderPaneWidth = 1500\n").map_err(|h| h.to_string())?;
    let eredeti_adat = std::fs::read(&beallitas_ut).map_err(|h| h.to_string())?;
    let eredeti_modositva = std::fs::metadata(&beallitas_ut)
        .and_then(|adat| adat.modified())
        .map_err(|h| h.to_string())?;
    let kezelo = Kezelo::teszt_uj(
        &app,
        gyorstar.0.join("keptar"),
        gyorstar.0.clone(),
        RendszerMappak::default(),
        Vec::new(),
    );

    varj_fajl_valtozasra(
        &ablak,
        &beallitas_ut,
        &eredeti_adat,
        eredeti_modositva,
        Duration::from_millis(900),
    )?;
    // a látható hasáb az 1000 px-es ablakban 760 px, a tárolt 1500 megmarad
    assert!(
        fogantyu_kurzora(&app, 763.0, 120.0).is_some(),
        "a fogantyúnak az ablak szélétől 240 px-re kell állnia"
    );

    drop(kezelo);
    Ok(())
}
