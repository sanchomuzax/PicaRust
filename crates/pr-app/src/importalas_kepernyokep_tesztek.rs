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

/// A sötét, 12 képpontos feliratok szorosan körülvágott területei. A felirat a PicasaPy helyén ül
/// (a tintadoboza képpontra ott van), de a betűk raszterizálása eltér: a Qt (FreeType) függőlegesen
/// a képpontrácsra igazítja a betűt (a 8,57 képpont magas nagybetű 9 éles sor), vízszintesen tört
/// helyre teszi; a Slint függőlegesen nem igazít (a vízszintes szárak két sorra kenődnek),
/// vízszintesen egész képpontra tesz. Tömör, sötét feliraton ez 7-13% a 64-es küszöbön. Külön
/// százalékos küszöb nincs rájuk: a próba kiírja a mért arányt, a felirat helyét és kiterjedését
/// pedig a tintadoboz egyezése őrzi; az ok a jegyen áll (#629).
const TINTADOBOZOS: [&str; 6] = [
    "import-forras-forras-felirat",
    "import-ures-forras-utvonal",
    // ugyanaz a „(nincs kiválasztva)” szöveg, mint a forrásnál: az eltérő képpontok száma is egyezik
    "import-ures-cel-utvonal",
    "import-forras-tipp",
    // a buboréksúgó teljes területe egyetlen 12 képpontos, sötét felirat (#685)
    "import-opciok-buboreksugo",
    // az import előtti kérdés egyetlen 12 képpontos sora (a gombok külön 5% alatt mérnek, #777)
    "import-bezaras-elott-szoveg",
];

/// A területen belüli sötét (betű) képpontok befoglaló doboza: bal, felső, jobb, alsó.
fn tintadoboz(
    kep: &image::RgbImage,
    (x, y, szel, mag): (u32, u32, u32, u32),
) -> Option<(u32, u32, u32, u32)> {
    let mut doboz: Option<(u32, u32, u32, u32)> = None;
    for sor in 0..mag {
        for oszlop in 0..szel {
            let [r, g, b] = kep.get_pixel(x + oszlop, y + sor).0;
            if u32::from(r) + u32::from(g) + u32::from(b) >= 384 {
                continue;
            }
            doboz = Some(match doboz {
                None => (oszlop, sor, oszlop, sor),
                Some((bal, fent, jobb, lent)) => (
                    bal.min(oszlop),
                    fent.min(sor),
                    jobb.max(oszlop),
                    lent.max(sor),
                ),
            });
        }
    }
    doboz
}

/// A felirat ugyanott és ugyanakkora-e a két képen: a tintadoboz élei legfeljebb 1 képpontot térnek el.
fn tintadoboz_egyezik(
    allapot: &str,
    alap: &image::RgbImage,
    rust: &image::RgbImage,
    terulet: (u32, u32, u32, u32),
    bukasok: &mut Vec<String>,
) {
    let (alap_doboz, rust_doboz) = (tintadoboz(alap, terulet), tintadoboz(rust, terulet));
    let egyezik = match (alap_doboz, rust_doboz) {
        (Some(a), Some(r)) => [(a.0, r.0), (a.1, r.1), (a.2, r.2), (a.3, r.3)]
            .iter()
            .all(|(egyik, masik)| egyik.abs_diff(*masik) <= 1),
        _ => false,
    };
    if !egyezik {
        bukasok.push(format!(
            "{allapot}: a felirat tintadoboza eltér (PicasaPy {alap_doboz:?}, PicaRust {rust_doboz:?})"
        ));
    }
}

/// A teljes párbeszéd a PicasaPy `importSourceDialog` eleme szerint (`geometria.txt`): a kiragadott
/// területek mellett ez is 5 százalék alatt marad, így a kimaradt részek sem térhetnek el.
const TELJES_PARBESZED: (u32, u32, u32, u32) = (0, 64, 1013, 631);

fn merj_teruletet(
    allapot: &str,
    alap: &image::RgbImage,
    rust: &image::RgbImage,
    (x, y, szel, mag): (u32, u32, u32, u32),
    bukasok: &mut Vec<String>,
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
    if TINTADOBOZOS.contains(&allapot) {
        tintadoboz_egyezik(allapot, alap, rust, (x, y, szel, mag), bukasok);
    } else if elteres.eltero_pixel * 100 > elteres.osszes_pixel * 5 {
        bukasok.push(format!(
            "{allapot} eltérése 5% fölött (64-es küszöb): {}/{} (terulet={x},{y},{szel}x{mag})",
            elteres.eltero_pixel, elteres.osszes_pixel
        ));
    }
    Ok(())
}

/// A PicasaPy-ról csak kivágásként mentett referencia mérése: a kivágás a saját helyére kerül egy
/// üres vászonra, így a mérés sora a valódi képernyőhelyet mutatja.
fn merj_kivagast(
    allapot: &str,
    referencia: &str,
    rust: &RgbImage,
    (x, y, szel, mag): (u32, u32, u32, u32),
    bukasok: &mut Vec<String>,
) -> Result<(), String> {
    let kivagas = image::open(picasapy_referencia_fajl(referencia)?)
        .map_err(|e| e.to_string())?
        .to_rgb8();
    if kivagas.dimensions() != (szel, mag) {
        return Err(format!(
            "{allapot}: a referencia mérete {:?}",
            kivagas.dimensions()
        ));
    }
    let mut vaszon = RgbImage::new(rust.width(), rust.height());
    image::imageops::replace(&mut vaszon, &kivagas, i64::from(x), i64::from(y));
    merj_teruletet(allapot, &vaszon, rust, (x, y, szel, mag), bukasok)
}

/// Beállít egy forrásmappát, és megvárja, amíg mind a `darab` bélyegkép megérkezik.
fn forras_belyegekkel(
    proba: &mut Proba,
    forras: &Path,
    cel: &Path,
    darab: usize,
) -> Result<(), String> {
    proba.kezelo.importalas.teszthez_forrast_beallit(
        &proba.app,
        Forras::Mappa(forras.to_string_lossy().into_owned()),
        Some(&cel.to_string_lossy()),
    );
    varj(proba, "a forrás minden bélyegképe", |p| {
        let g = p.app.global::<ImportalasAllapot>();
        let kepek = g.get_kepek();
        !g.get_beolvasas_fut()
            && kepek.row_count() == darab
            && (0..darab).all(|i| kepek.row_data(i).is_some_and(|e| e.van_belyeg))
    })
}

fn mutato(proba: &Proba, x: f32, y: f32) {
    proba
        .ablak
        .dispatch_event(slint::platform::WindowEvent::PointerMoved {
            position: slint::LogicalPosition::new(x, y),
        });
}

/// Az elem meglétét pontos színnel nézi: a 64-es küszöbű összevetés egy halvány elem hiányát nem
/// veszi észre (a fehér háttértől csak 17-36 értékkel tér el).
fn szin_ellenorzes(
    elem: &str,
    kep: &RgbImage,
    pontok: &[(u32, u32)],
    vart: u8,
    turas: u8,
    bukasok: &mut Vec<String>,
) {
    for &(x, y) in pontok {
        let szin = kep.get_pixel(x, y).0;
        if szin.iter().any(|csatorna| csatorna.abs_diff(vart) > turas) {
            bukasok.push(format!(
                "{elem}: a ({x}, {y}) képpont {szin:?}, a várt szürke {vart} (±{turas})"
            ));
        }
    }
}

/// Az "Opciók" gomb buboréksúgója, a bélyegrács görgetősávja és a videó/RAW helykitöltő (#685).
fn kiegeszito_merese(
    proba: &mut Proba,
    ideiglenes: &Path,
    cel: &Path,
    bukasok: &mut Vec<String>,
) -> Result<(), String> {
    proba
        .app
        .global::<ImportalasAllapot>()
        .set_foablak_bezaras_kerdes(false);
    mutato(proba, 973.0, 179.0);
    slint::platform::update_timers_and_animations();
    std::thread::sleep(Duration::from_millis(700));
    let rust_sugo = rajzol(proba, 1013, 800)?;
    merj_kivagast(
        "import-opciok-buboreksugo",
        "picasapy-importalas/picasapy-import-sugo-opciok.png",
        &rust_sugo,
        (927, 141, 86, 20),
        bukasok,
    )?;
    mutato(proba, 5.0, 400.0);

    let tizennegy = ideiglenes.join("forras14");
    ment_jpg(&tizennegy.join("dup1.jpg"), 240, 180, [40, 100, 170])?;
    for sorszam in 0..13_u8 {
        ment_jpg(
            &tizennegy.join(format!("uj{sorszam:02}.jpg")),
            240,
            180,
            [10 + sorszam * 15, 80, 120],
        )?;
    }
    forras_belyegekkel(proba, &tizennegy, cel, 14)?;
    let rust_racs = rajzol(proba, 1013, 800)?;
    merj_kivagast(
        "import-belyegracs-gorgetosav",
        "picasapy-importalas/picasapy-import-gorgetosav.png",
        &rust_racs,
        (172, 316, 10, 365),
        bukasok,
    )?;
    // a fogantyú közepe és a sín a fogantyú alatt
    let fogantyu = [(177, 336), (177, 416)];
    szin_ellenorzes(
        "görgetősáv fogantyúja",
        &rust_racs,
        &fogantyu,
        219,
        3,
        bukasok,
    );
    szin_ellenorzes(
        "görgetősáv sínje",
        &rust_racs,
        &[(177, 636)],
        238,
        1,
        bukasok,
    );
    let video = ideiglenes.join("forras-video");
    fs::create_dir_all(&video).map_err(|e| e.to_string())?;
    fs::write(video.join("minta.mp4"), b"video without a frame").map_err(|e| e.to_string())?;
    fs::write(video.join("minta.nef"), b"raw without a preview").map_err(|e| e.to_string())?;
    forras_belyegekkel(proba, &video, cel, 2)?;
    let rust_video = rajzol(proba, 1013, 800)?;
    // a két cella helykitöltője
    let helykitolto = [(36, 331), (116, 331)];
    szin_ellenorzes(
        "videó és RAW helykitöltője",
        &rust_video,
        &helykitolto,
        232,
        0,
        bukasok,
    );
    merj_kivagast(
        "import-video-raw-helykitolto",
        "picasapy-importalas/picasapy-import-video-raw.png",
        &rust_video,
        (16, 295, 152, 72),
        bukasok,
    )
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
    let mut bukasok = Vec::new();
    merj_teruletet(
        "import-eszkoztar-gomb",
        &py,
        &rust,
        (6, 38, 111, 22),
        &mut bukasok,
    )?;
    assert!(bukasok.is_empty(), "{}", bukasok.join("\n"));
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
    // A PicasaPy képén a korábbi célmappák listája látszik; a célmező üres marad.
    let korabbi_cel =
        crate::importalas_felulet_beallitas::lista_kodol(&[cel.to_string_lossy().into_owned()]);
    crate::beallitas_tar::kiir(
        &gyorstar,
        &[
            (
                "import/defaultdestination",
                crate::mappalista_nezet::TaroltErtek::Szoveg(String::new()),
            ),
            (
                "import/recentdestinations",
                crate::mappalista_nezet::TaroltErtek::Szoveg(korabbi_cel),
            ),
        ],
    )?;
    ment_jpg(
        &keptar.join("Album1").join("dup1.jpg"),
        240,
        180,
        [40, 100, 170],
    )?;
    ment_jpg(&forras.join("dup1.jpg"), 240, 180, [40, 100, 170])?;
    ment_jpg(&forras.join("uj1.jpg"), 240, 180, [190, 45, 45])?;
    ment_jpg(&forras.join("uj2.jpg"), 180, 240, [45, 160, 65])?;

    let mut proba = Proba::uj(800)?;
    proba.ablak.set_size(PhysicalSize::new(1013, 800));
    let munkak = Arc::clone(&proba.kezelo.munkak);
    *proba.kezelo.allapot.borrow_mut() = Allapot::uj(4, munkak);
    proba.kezelo.modell.ujraepit();
    proba.kezelo.indulo = InduloAllapot::default();
    proba
        .kezelo
        .olvasd_be(&gyorstar, std::slice::from_ref(&keptar), true);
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

    proba
        .app
        .global::<ImportalasAllapot>()
        .invoke_nyitas_kerve();
    varj(&mut proba, "beállítások betöltve", |p| {
        p.kezelo.importalas.teszthez_beallitas_betoltve()
    })?;
    // A PicasaPy képén a cél üres (`destFolder = ""`); az alapértelmezett cél a tárolt üres
    // értéknél is a képek mappája lenne.
    proba
        .kezelo
        .importalas
        .teszthez_celt_beallit(&proba.app, "");
    let rust_ures = rajzol(&mut proba, 1013, 800)?;

    let py_ures = image::open(picasapy_referencia_fajl(
        "picasapy-importalas/picasapy-importalas-ures.png",
    )?)
    .map_err(|e| e.to_string())?
    .to_rgb8();

    let mut bukasok = Vec::new();
    for (nev, terulet) in [
        ("import-ures-leiras", (10, 74, 700, 17)),
        ("import-ures-fajltipus", (10, 136, 300, 21)),
        ("import-ures-duplikatum", (10, 165, 220, 29)),
        ("import-ures-elonezet", (10, 229, 455, 452)),
        // forrás nélkül az útvonal helyén a PicasaPy „(nincs kiválasztva)” szövege áll
        ("import-ures-forras-utvonal", (57, 105, 100, 17)),
        ("import-ures-forras-tallozas", (929, 99, 74, 29)),
        // a jobb oszlop sorai között a PicasaPy a fölös magasságot arányosan osztja szét
        ("import-ures-cel-tallozas", (929, 230, 74, 29)),
        ("import-ures-cel-utvonal", (473, 274, 110, 17)),
        ("import-ures-elnevezes", (473, 323, 400, 106)),
        ("import-ures-masolas-utan", (473, 494, 250, 131)),
        ("import-ures-teljes", TELJES_PARBESZED),
    ] {
        merj_teruletet(nev, &py_ures, &rust_ures, terulet, &mut bukasok)?;
    }

    // Forrás beolvasva és kézi mappanév beállítva.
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
    let rust_forras = rajzol(&mut proba, 1013, 800)?;

    let py_forras = image::open(picasapy_referencia_fajl(
        "picasapy-importalas/picasapy-importalas-forras.png",
    )?)
    .map_err(|e| e.to_string())?
    .to_rgb8();

    for (nev, terulet) in [
        ("import-forras-forras-felirat", (10, 105, 44, 17)),
        ("import-forras-forras-tallozas", (929, 99, 74, 29)),
        ("import-forras-cel-tallozas", (929, 313, 74, 29)),
        ("import-forras-tipp", (497, 437, 345, 17)),
        ("import-forras-cel-felirat", (473, 319, 26, 17)),
        ("import-forras-bezaras", (938, 656, 65, 29)),
        ("import-forras-valogatas", (10, 275, 240, 29)),
        ("import-forras-belyeg-1", (16, 320, 72, 72)),
        ("import-forras-nagykep", (195, 360, 260, 290)),
        ("import-forras-import-gombok", (621, 656, 309, 29)),
        ("import-forras-nagy-gombok", (196, 322, 221, 29)),
        ("import-forras-cel-listak", (583, 317, 338, 21)),
        ("import-forras-elnevezes", (473, 379, 400, 106)),
        ("import-forras-masolas-utan", (473, 529, 250, 116)),
        ("import-forras-teljes", TELJES_PARBESZED),
    ] {
        merj_teruletet(nev, &py_forras, &rust_forras, terulet, &mut bukasok)?;
    }

    // A második bélyegkép (az első új kép) kijelölve: kék keret és kijelölésjel.
    proba
        .app
        .global::<ImportalasAllapot>()
        .invoke_kep_kattintva(1, false);
    varj(&mut proba, "a kijelölt kép nagy előnézete", |p| {
        let g = p.app.global::<ImportalasAllapot>();
        g.get_aktualis_index() == 1 && g.get_van_nagy_kep()
    })?;
    let rust_kijelolt = rajzol(&mut proba, 1013, 800)?;
    let py_kijelolt = image::open(picasapy_referencia_fajl(
        "picasapy-importalas/picasapy-importalas-kijelolt.png",
    )?)
    .map_err(|e| e.to_string())?
    .to_rgb8();
    for (nev, terulet) in [
        ("import-kijelolt-belyeg-2", (92, 320, 72, 72)),
        ("import-kijelolt-nagykep", (195, 360, 260, 290)),
        ("import-kijelolt-teljes", TELJES_PARBESZED),
    ] {
        merj_teruletet(nev, &py_kijelolt, &rust_kijelolt, terulet, &mut bukasok)?;
    }

    proba
        .app
        .global::<ImportalasAllapot>()
        .set_foablak_bezaras_kerdes(true);
    let rust_bezaras = rajzol(&mut proba, 1013, 800)?;
    let rust_bezaras = image::imageops::crop_imm(&rust_bezaras, 341, 334, 332, 134).to_image();
    let py_bezaras = image::open(picasapy_referencia_fajl(
        "picasapy-importalas/picasapy-import-bezaras.png",
    )?)
    .map_err(|e| e.to_string())?
    .to_rgb8();
    merj_teruletet(
        "futo-import-bezaras",
        &py_bezaras,
        &rust_bezaras,
        (0, 0, 332, 134),
        &mut bukasok,
    )?;

    proba
        .app
        .global::<ImportalasAllapot>()
        .set_foablak_bezaras_kerdes(false);
    proba
        .app
        .global::<ImportalasAllapot>()
        .set_bezaras_elotti_kerdes(true);
    let rust_bezaras_elott = rajzol(&mut proba, 1013, 800)?;
    let py_bezaras_elott = image::open(picasapy_referencia_fajl(
        "picasapy-importalas/picasapy-import-bezaras-elott.png",
    )?)
    .map_err(|e| e.to_string())?
    .to_rgb8();
    let mut vaszon_elott = RgbImage::new(rust_bezaras_elott.width(), rust_bezaras_elott.height());
    image::imageops::replace(&mut vaszon_elott, &py_bezaras_elott, 341, 365);
    merj_teruletet(
        "import-bezaras-elott-szoveg",
        &vaszon_elott,
        &rust_bezaras_elott,
        (341, 365, 332, 30),
        &mut bukasok,
    )?;
    merj_teruletet(
        "import-bezaras-elott-gombok",
        &vaszon_elott,
        &rust_bezaras_elott,
        (341, 395, 332, 40),
        &mut bukasok,
    )?;
    proba
        .app
        .global::<ImportalasAllapot>()
        .set_bezaras_elotti_kerdes(false);

    kiegeszito_merese(&mut proba, &ideiglenes, &cel, &mut bukasok)?;

    assert!(bukasok.is_empty(), "{}", bukasok.join("\n"));
    Ok(())
}

/// A kilépési kérdés ablaka a PicasaPy `exitConfirm` párbeszédével mérve (#1007):
/// a referenciát a `tests/kilepesi_kerdes_kep_picasapy_1007.py` készíti, a
/// integrátor futtatja és teszi be, a próba a teljes párbeszédet méri, 5 százalék a határ.
#[test]
fn a_kilepesi_kerdes_husege_5_szazalek_alatt() -> Result<(), String> {
    let mut proba = Proba::uj(800)?;
    proba.ablak.set_size(PhysicalSize::new(1013, 800));
    proba
        .app
        .global::<ImportalasAllapot>()
        .set_foablak_bezaras_kerdes(true);
    let rust = rajzol(&mut proba, 1013, 800)?;
    let mut bukasok = Vec::new();
    merj_kivagast(
        "kilepesi-kerdes-1007",
        "picasapy-kilepesi-kerdes-1007/picasapy-kilepes-kerdes.png",
        &rust,
        (341, 334, 332, 134),
        &mut bukasok,
    )?;
    assert!(bukasok.is_empty(), "{}", bukasok.join("\n"));
    Ok(())
}
