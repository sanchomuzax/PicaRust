//! Az importálás panel és eszköztárgomb képernyőkép-mérése a PicasaPy-hoz (#629).

use std::fs;
use std::io::Write;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::{Duration, Instant};

use image::{Rgb, RgbImage};
use slint::{ComponentHandle, Model, PhysicalSize};

use crate::felulet::felulet_indulo::InduloAllapot;
use crate::felulet::racs_tesztek::Proba;
use crate::felulet_generalt::ImportalasAllapot;
use crate::importalas::Forras;
use crate::kepernyokep::{kepek_osszevetese, keszit, picasapy_referencia_fajl, KepernyokepCel};
use crate::racsmodell::Allapot;

struct MeresiMappa(PathBuf);

impl Drop for MeresiMappa {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

fn ment_jpg(ut: &Path, szel: u32, mag: u32, szin: [u8; 3]) -> Result<(), String> {
    if let Some(szulo) = ut.parent() {
        fs::create_dir_all(szulo).map_err(|e| e.to_string())?;
    }
    RgbImage::from_pixel(szel, mag, Rgb(szin))
        .save(ut)
        .map_err(|e| e.to_string())
}

fn rajzol(proba: &mut Proba, szel: u32, mag: u32) -> Result<image::RgbImage, String> {
    slint::platform::update_timers_and_animations();
    proba.ablak.request_redraw();
    let mut puffer = vec![slint::Rgb8Pixel::default(); (szel * mag) as usize];
    proba.ablak.draw_if_needed(|rajzolo| {
        rajzolo.render(&mut puffer, szel as usize);
    });
    let nyers: Vec<u8> = puffer.iter().flat_map(|p| [p.r, p.g, p.b]).collect();
    image::RgbImage::from_raw(szel, mag, nyers).ok_or_else(|| "rossz képméret".to_owned())
}

fn varj(proba: &mut Proba, mit: &str, feltetel: impl Fn(&Proba) -> bool) -> Result<(), String> {
    let veg = Instant::now() + Duration::from_secs(20);
    while !feltetel(proba) {
        if Instant::now() > veg {
            return Err(format!("időtúllépés: {mit}"));
        }
        std::thread::sleep(Duration::from_millis(15));
        slint::platform::update_timers_and_animations();
        proba.kezelo.utem(&proba.app);
    }
    Ok(())
}

fn merj_teruletet(
    allapot: &str,
    alap: &image::RgbImage,
    rust: &image::RgbImage,
    (x, y, szel, mag): (u32, u32, u32, u32),
) -> Result<(), String> {
    let alap_resz = image::imageops::crop_imm(alap, x, y, szel, mag).to_image();
    let rust_resz = image::imageops::crop_imm(rust, x, y, szel, mag).to_image();
    let elteres = kepek_osszevetese(&alap_resz, &rust_resz, 64)?;
    writeln!(
        std::io::stdout().lock(),
        "FELULETHUSEG: {allapot} terulet={x},{y},{szel}x{mag} kuszob=64 eltero={}/{}",
        elteres.eltero_pixel,
        elteres.osszes_pixel
    )
    .map_err(|hiba| hiba.to_string())?;
    assert!(
        elteres.eltero_pixel * 100 <= elteres.osszes_pixel * 5,
        "{allapot} eltérése 5% fölött (64-es küszöb): {}/{} (terulet={x},{y},{szel}x{mag})",
        elteres.eltero_pixel,
        elteres.osszes_pixel
    );
    Ok(())
}

#[test]
fn az_eszkoztar_importalas_gomb_husege_5_szazalek_alatt() -> Result<(), String> {
    let munkafa = Path::new(env!("CARGO_MANIFEST_DIR"))
        .ancestors()
        .nth(2)
        .ok_or_else(|| "hiányzik a munkafa gyökere".to_string())?;
    let ideiglenes = munkafa.join(".tmp").join("importalas-toolbar-meres");
    let _torol = MeresiMappa(ideiglenes.clone());
    let _ = fs::remove_dir_all(&ideiglenes);
    let keptar = ideiglenes.join("keptar");
    let gyorstar = ideiglenes.join("gyorstar");
    fs::create_dir_all(&keptar).map_err(|e| e.to_string())?;
    fs::create_dir_all(&gyorstar).map_err(|e| e.to_string())?;
    let rust_ut = ideiglenes.join("picarust-toolbar.png");

    keszit(&KepernyokepCel {
        gyoker: keptar,
        gyorstar,
        kimenet: rust_ut.clone(),
        szelesseg: 1000,
        magassag: 680,
        aktiv_mappa: None,
        allapot: None,
        nezo_id: None,
        kereses: None,
        kijelolt: None,
        cella_meret: 144,
        felirat_mod: "none".to_string(),
    })?;

    let py_ut = picasapy_referencia_fajl("picasapy-importalas/picasapy-toolbar.png")?;
    let py = image::open(&py_ut).map_err(|e| e.to_string())?.to_rgb8();
    let rust = image::open(&rust_ut).map_err(|e| e.to_string())?.to_rgb8();
    merj_teruletet("import-eszkoztar-gomb", &py, &rust, (6, 38, 111, 22))?;
    Ok(())
}

#[test]
fn az_importalas_panel_husege_5_szazalek_alatt() -> Result<(), String> {
    let munkafa = Path::new(env!("CARGO_MANIFEST_DIR"))
        .ancestors()
        .nth(2)
        .ok_or_else(|| "hiányzik a munkafa gyökere".to_string())?;
    let ideiglenes = munkafa.join(".tmp").join("importalas-panel-meres");
    let _torol = MeresiMappa(ideiglenes.clone());
    let _ = fs::remove_dir_all(&ideiglenes);
    let keptar = ideiglenes.join("keptar");
    let gyorstar = ideiglenes.join("gyorstar");
    let forras = ideiglenes.join("forras");
    let cel = ideiglenes.join("cel");
    fs::create_dir_all(&keptar).map_err(|e| e.to_string())?;
    fs::create_dir_all(&gyorstar).map_err(|e| e.to_string())?;
    fs::create_dir_all(&forras).map_err(|e| e.to_string())?;
    fs::create_dir_all(&cel).map_err(|e| e.to_string())?;
    crate::beallitas_tar::kiir(
        &gyorstar,
        &[(
            "import/defaultdestination",
            crate::mappalista_nezet::TaroltErtek::Szoveg(String::new()),
        )],
    )?;
    ment_jpg(&keptar.join("Album1").join("dup1.jpg"), 240, 180, [40, 100, 170])?;
    ment_jpg(&forras.join("dup1.jpg"), 240, 180, [40, 100, 170])?;
    ment_jpg(&forras.join("uj1.jpg"), 240, 180, [190, 45, 45])?;
    ment_jpg(&forras.join("uj2.jpg"), 180, 240, [45, 160, 65])?;

    let mut proba = Proba::uj(800)?;
    proba.ablak.set_size(PhysicalSize::new(1000, 800));
    let munkak = Arc::clone(&proba.kezelo.munkak);
    *proba.kezelo.allapot.borrow_mut() = Allapot::uj(4, munkak);
    proba.kezelo.modell.ujraepit();
    proba.kezelo.indulo = InduloAllapot::default();
    proba.kezelo.olvasd_be(&gyorstar, std::slice::from_ref(&keptar), true);
    proba
        .kezelo
        .varj_indulora(&proba.app, Duration::from_secs(20))?;
    proba.kezelo.importalas.teszthez_beallit(
        keptar,
        Some(gyorstar),
        None,
        None,
        None,
        Some(Arc::new(Vec::new)),
    );

    proba.app.global::<ImportalasAllapot>().invoke_nyitas_kerve();
    std::thread::sleep(Duration::from_millis(80));
    slint::platform::update_timers_and_animations();
    proba.kezelo.utem(&proba.app);
    let rust_ures = rajzol(&mut proba, 1000, 800)?;

    let py_ures = image::open(picasapy_referencia_fajl(
        "picasapy-importalas/picasapy-importalas-ures.png",
    )?)
    .map_err(|e| e.to_string())?
    .to_rgb8();

    merj_teruletet("import-ures-leiras", &py_ures, &rust_ures, (10, 74, 700, 17))?;
    merj_teruletet("import-ures-fajltipus", &py_ures, &rust_ures, (10, 136, 300, 21))?;
    merj_teruletet("import-ures-duplikatum", &py_ures, &rust_ures, (10, 165, 220, 29))?;
    merj_teruletet("import-ures-elonezet", &py_ures, &rust_ures, (10, 229, 455, 452))?;

    // Forras beolvasva + kezi mappanev "Nyaralas"
    proba.kezelo.importalas.teszthez_forrast_beallit(
        &proba.app,
        Forras::Mappa(forras.to_string_lossy().into_owned()),
        Some(&cel.to_string_lossy()),
    );
    varj(&mut proba, "forras kepek betoltve", |p| {
        let g = p.app.global::<ImportalasAllapot>();
        !g.get_beolvasas_fut()
            && g.get_talalt_db() == 3
            && g.get_van_nagy_kep()
            && g.get_kepek().row_data(0).is_some_and(|e| e.van_belyeg)
    })?;
    proba
        .app
        .global::<ImportalasAllapot>()
        .invoke_kezi_mappanev_valtozott("Nyaralas".into());
    slint::platform::update_timers_and_animations();
    proba.kezelo.utem(&proba.app);
    let rust_forras = rajzol(&mut proba, 1000, 800)?;

    let py_forras = image::open(picasapy_referencia_fajl(
        "picasapy-importalas/picasapy-importalas-forras.png",
    )?)
    .map_err(|e| e.to_string())?
    .to_rgb8();

    merj_teruletet("import-forras-valogatas", &py_forras, &rust_forras, (10, 275, 240, 29))?;
    merj_teruletet("import-forras-belyeg-1", &py_forras, &rust_forras, (16, 320, 72, 72))?;
    merj_teruletet("import-forras-nagykep", &py_forras, &rust_forras, (195, 360, 260, 290))?;
    merj_teruletet("import-forras-import-all", &py_forras, &rust_forras, (621, 656, 143, 29))?;

    // Ideiglenes KIADASKEP kiiras a megtekinteshez (kesobb kikerul)
    let png_ut = ideiglenes.join("kiadaskep-forras.png");
    rust_forras.save(&png_ut).map_err(|e| e.to_string())?;
    let png_bajtok = fs::read(&png_ut).map_err(|e| e.to_string())?;
    let hex: String = png_bajtok.iter().map(|b| format!("{b:02x}")).collect();
    let mut ki = std::io::stdout().lock();
    for (sorszam, darab) in hex.as_bytes().chunks(4000).enumerate() {
        let darab_szoveg = std::str::from_utf8(darab).map_err(|e| e.to_string())?;
        writeln!(ki, "KIADASKEP importalas {sorszam} {darab_szoveg}")
            .map_err(|e| e.to_string())?;
    }
    Ok(())
}
