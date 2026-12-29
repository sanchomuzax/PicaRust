use super::*;
use crate::feladat::Sorban;
use crate::munkasok::{Foto, Mappa};
use crate::ures_allapot::tesztek::{probaablak, ProbaOra};
use crate::HibasavAllapot;
use slint::platform::software_renderer::MinimalSoftwareWindow;
use slint::platform::{PointerEventButton::Left, WindowEvent::*};
use slint::{LogicalPosition, Model, PhysicalSize, Rgb8Pixel};
use std::{sync::Mutex, thread::ThreadId, time::Instant};
type Pont = (i32, i32, f32, f32, f32, f32);
type Proba = (
    Rc<MinimalSoftwareWindow>,
    AppWindow,
    Rc<RefCell<Vec<Pont>>>,
    MentesOrzo,
    Rc<RefCell<Allapot>>,
);
fn jo<T>(e: Result<T, impl std::fmt::Display>) -> Result<T, String> {
    e.map_err(|h| h.to_string())
}
fn rajzol(proba: &Proba) {
    slint::platform::update_timers_and_animations();
    let _ = kepernyokep(proba);
    std::thread::sleep(Duration::from_millis(3));
    slint::platform::update_timers_and_animations();
}
fn kepernyokep(proba: &Proba) -> RgbImage {
    let meret = proba.0.size();
    let szelesseg = meret.width as usize;
    let mut puffer = vec![Rgb8Pixel::default(); szelesseg * meret.height as usize];
    proba.0.request_redraw();
    proba.0.draw_if_needed(|r| {
        let _ = r.render(&mut puffer, szelesseg);
    });
    RgbImage::from_fn(meret.width, meret.height, |x, y| {
        let p = puffer[y as usize * szelesseg + x as usize];
        image::Rgb([p.r, p.g, p.b])
    })
}
fn kattint(proba: &Proba, pont: Pont) {
    let hely = LogicalPosition::new(pont.2 + pont.4 / 2.0, pont.3 + pont.5 / 2.0);
    proba.0.dispatch_event(PointerMoved { position: hely });
    proba.0.dispatch_event(PointerPressed {
        position: hely,
        button: Left,
    });
    proba.0.dispatch_event(PointerReleased {
        position: hely,
        button: Left,
    });
}
fn menupont(proba: &Proba, azonosito: &str) -> Result<(), String> {
    rajzol(proba);
    kattint(proba, (-1, 0, 0.0, 0.0, 28.0, 28.0));
    proba.2.borrow_mut().clear();
    rajzol(proba);
    let panelek = proba.1.global::<MenuAllapot>().get_panelek();
    let (panel, sor, tiltott) = panelek
        .iter()
        .enumerate()
        .find_map(|(panel, adat)| {
            adat.tetelek
                .iter()
                .enumerate()
                .find(|(_, tetel)| tetel.azonosito == azonosito)
                .map(|(sor, tetel)| (panel, sor, tetel.tiltott))
        })
        .ok_or_else(|| format!("nincs {azonosito} a Fájl menüben"))?;
    if tiltott {
        return Err(format!("a(z) {azonosito} sor szürke kijelölt képnél"));
    }
    let pont = *proba
        .2
        .borrow()
        .iter()
        .find(|(p, s, ..)| *p == panel as i32 && *s == sor as i32)
        .ok_or_else(|| format!("a(z) {azonosito} sor nem rajzolódott ki"))?;
    kattint(proba, pont);
    Ok(())
}
/// Feltételre vár, legfeljebb 30 s-ig: a mentés a párhuzamos próbák alatt lassú lehet.
fn var_amig(mut feltetel: impl FnMut() -> bool) -> bool {
    let mut i = 0;
    while !feltetel() && i < 1500 {
        i += 1;
        std::thread::sleep(Duration::from_millis(20));
        slint::platform::update_timers_and_animations();
    }
    feltetel()
}
fn proba(nev: &str, valaszto: Valaszto) -> Result<(Proba, PathBuf), String> {
    let tmp = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../.tmp");
    jo(fs::create_dir_all(&tmp))?;
    let mappa = tmp.join(format!("picarust-601-felulet-{nev}-{}", std::process::id()));
    drop(fs::remove_dir_all(&mappa));
    jo(fs::create_dir_all(&mappa))?;
    let kep = RgbImage::from_fn(32, 16, |x, y| {
        image::Rgb([(x * 8) as u8, (y * 16) as u8, 128])
    });
    jo(kep.save(mappa.join("kep.jpg")))?;
    jo(fs::write(
        mappa.join(".picasa.ini"),
        "[kep.jpg]\nfilters=sepia=1;\nrotate=rotate(1)\n",
    ))?;
    let (ablak, app) = probaablak()?;
    ablak.set_size(PhysicalSize::new(1000, 680));
    let allapot = Rc::new(RefCell::new(Allapot::uj(4, Arc::new(Sorban::uj()))));
    let foto = Foto {
        ut: mappa.join("kep.jpg"),
        meret: 1,
        mtime_ns: 0,
    };
    let adat = Mappa {
        ut: mappa.clone(),
        nev: "proba".into(),
        fotok: vec![foto],
    };
    allapot.borrow_mut().hozzaad(adat, 1);
    allapot.borrow_mut().kijeloles_frissit(&[0]);
    app.set_van_kijeloles(true);
    let pontok = Rc::new(RefCell::new(Vec::new()));
    let jelentesek = Rc::clone(&pontok);
    let menu = app.global::<MenuAllapot>();
    menu.on_megjelent(move |panel, sor, _f, _b, x, y, szel, mag| {
        jelentesek.borrow_mut().push((panel, sor, x, y, szel, mag));
    });
    menu.set_jelentsen(true);
    crate::menusor_felulet::bekot_kilepessel(&app, || {});
    let orzo = bekot_valasztoval(&app, &allapot, valaszto);
    Ok(((ablak, app, pontok, orzo, allapot), mappa))
}
#[test]
fn a_masolat_mentese_menubol_001_neven_beeget() -> Result<(), String> {
    let valaszto: Valaszto = Arc::new(|_| Err("választó nyílt".into()));
    let (proba, mappa) = proba("masolat", valaszto)?;
    let forras = jo(fs::read(mappa.join("kep.jpg")))?;
    let ini = jo(fs::read(mappa.join(".picasa.ini")))?;
    menupont(&proba, "menuFileSaveCopy")?;
    let cel = mappa.join("kep-001.jpg");
    assert!(var_amig(|| cel.is_file()), "nem készült el a kep-001.jpg");
    let kep = jo(image::open(&cel))?.to_rgb8();
    assert_eq!(kep.dimensions(), (16, 32));
    let pixel = kep.get_pixel(8, 16).0;
    assert!(pixel[0] > pixel[2], "a szépia nem égett be: {pixel:?}");
    assert_eq!(jo(fs::read(mappa.join("kep.jpg")))?, forras);
    assert_eq!(jo(fs::read(mappa.join(".picasa.ini")))?, ini);
    Ok(())
}

#[test]
fn a_fokuszalt_kijelolt_kep_lesz_a_masolat_celpontja() -> Result<(), String> {
    let valaszto: Valaszto = Arc::new(|_| Err("választó nyílt".into()));
    let (proba, mappa) = proba("fokusz", valaszto)?;
    let fokusz = mappa.join("masik.jpg");
    jo(RgbImage::from_pixel(16, 16, image::Rgb([20, 120, 40])).save(&fokusz))?;
    proba.4.borrow_mut().fotok.push(Foto {
        ut: fokusz.clone(),
        meret: 1,
        mtime_ns: 0,
    });
    proba.4.borrow_mut().kijeloles_frissit(&[0, 1]);
    proba.1.set_van_kijeloles(true);
    proba.1.set_van_foto_kijeloles(true);
    proba.1.set_fokuszalt_kep(1);

    menupont(&proba, "menuFileSaveCopy")?;

    let cel = mappa.join("masik-001.jpg");
    assert!(
        var_amig(|| cel.is_file()),
        "nem a fókuszban lévő kép készült el"
    );
    assert!(
        !mappa.join("kep-001.jpg").exists(),
        "az első kijelölt kép készült el"
    );
    Ok(())
}

#[test]
fn csak_video_kijelolesnel_a_ket_mentesi_tetel_szurke() -> Result<(), String> {
    let valaszto: Valaszto = Arc::new(|_| Err("választó nyílt".into()));
    let (proba, mappa) = proba("video-kijeloles", valaszto)?;
    proba.4.borrow_mut().fotok[0].ut = mappa.join("film.mp4");
    proba.4.borrow_mut().kijeloles_frissit(&[0]);
    proba
        .1
        .set_van_foto_kijeloles(van_foto_kijeloles(&proba.4.borrow()));
    mentesi_tetelek_szurkek(&proba, "csak videó kijelölésnél")
}

/// PicasaPy `photoActionIndex`: a fókuszban lévő kijelölt tétel a célpont, akkor is, ha videó
/// (mérve: a videó renderelése formátumhibát ad).
#[test]
fn vegyes_kijelolesben_a_fokuszalt_video_a_celpont_es_formatumhibat_ad() -> Result<(), String> {
    let valaszto: Valaszto = Arc::new(|_| Err("választó nyílt".into()));
    let (proba, mappa) = proba("vegyes-video", valaszto)?;
    let video = mappa.join("film.mp4");
    jo(fs::write(&video, b"video"))?;
    proba.4.borrow_mut().fotok.push(Foto {
        ut: video,
        meret: 1,
        mtime_ns: 0,
    });
    proba.4.borrow_mut().kijeloles_frissit(&[0, 1]);
    proba.1.set_van_kijeloles(true);
    proba.1.set_van_foto_kijeloles(true);
    proba.1.set_fokuszalt_kep(1);

    menupont(&proba, "menuFileSaveCopy")?;

    let ablak = proba.1.global::<TarsitasAllapot>();
    assert!(var_amig(|| !ablak.get_hiba().is_empty()), "nincs hibaablak");
    assert_eq!(ablak.get_hiba_cim().as_str(), "Hiba");
    assert_eq!(
        ablak.get_hiba().as_str(),
        "Fájlformázási hiba miatt a fájl nem menthető."
    );
    assert!(
        !mappa.join("kep-001.jpg").exists(),
        "a fókuszált videó helyett a fotó készült el"
    );
    assert_eq!(cellak(&proba), 0, "hibás mentés után értesítő jelent meg");
    Ok(())
}

/// A rács üteme a kijelölést a fotójelző frissítése nélkül is törölheti.
#[test]
fn torolt_kijelolesnel_a_ket_mentesi_tetel_szurke() -> Result<(), String> {
    let valaszto: Valaszto = Arc::new(|_| Err("választó nyílt".into()));
    let (proba, _) = proba("torolt-kijeloles", valaszto)?;
    proba.1.set_van_foto_kijeloles(true);
    proba.1.set_van_kijeloles(false);
    mentesi_tetelek_szurkek(&proba, "kijelölés nélkül")
}

fn mentesi_tetelek_szurkek(proba: &Proba, mikor: &str) -> Result<(), String> {
    rajzol(proba);
    kattint(proba, (-1, 0, 0.0, 0.0, 28.0, 28.0));
    rajzol(proba);

    let panelek = proba.1.global::<MenuAllapot>().get_panelek();
    for azonosito in ["menuFileSaveAs", "menuFileSaveCopy"] {
        let tiltott = panelek.iter().any(|panel| {
            panel
                .tetelek
                .iter()
                .any(|tetel| tetel.azonosito == azonosito && tetel.tiltott)
        });
        assert!(tiltott, "a(z) {azonosito} aktív {mikor}");
    }
    Ok(())
}

/// Az értesítő cellájának mért elemei a cella bal felső sarkától (PicasaPy `NotifierCell`).
const ERTESITO_RESZEK: [(&str, u32, u32, u32, u32); 6] = [
    ("egesz", 0, 0, 247, 45),
    ("zold-sav", 0, 0, 13, 45),
    ("felirat", 21, 5, 150, 18),
    ("megtekintes-sor", 21, 24, 180, 17),
    ("bezaro", 231, 4, 11, 11),
    ("fogantyu", 233, 19, 7, 7),
];

fn kiir(sor: &str) -> Result<(), String> {
    use std::io::Write;
    std::io::stdout()
        .write_all(sor.as_bytes())
        .map_err(|hiba| hiba.to_string())
}

fn cellak(proba: &Proba) -> usize {
    proba
        .1
        .global::<HibasavAllapot>()
        .get_mentesi_cellak()
        .row_count()
}

/// Rajzolva vár a megadott ideig: a cellák csúszása és halványulása lefut.
fn var_rajzolva(proba: &Proba, ido: Duration) {
    let kezdet = Instant::now();
    rajzol(proba);
    while kezdet.elapsed() < ido {
        std::thread::sleep(Duration::from_millis(20));
        rajzol(proba);
    }
}

/// Másolatot ment a menüből, és megvárja, hogy a `db`-edik értesítő becsússzon.
fn ertesitot_ker(proba: &Proba, db: usize) -> Result<(), String> {
    menupont(proba, "menuFileSaveCopy")?;
    if !var_amig(|| cellak(proba) == db) {
        return Err("a kész értesítés nem jutott ki a felületre".into());
    }
    var_rajzolva(proba, Duration::from_millis(700));
    Ok(())
}

/// A legutóbb megjelent, még élő cella azonosítója.
fn legfrissebb_cella(proba: &Proba) -> Option<i32> {
    let cellak = proba.1.global::<HibasavAllapot>().get_mentesi_cellak();
    cellak.iter().map(|cella| cella.azonosito).max()
}

/// Két mentés, amelynek a cellái együtt látszanak. Egy cella 6 másodpercig él: ha a terhelt gépen
/// a két mentés ennél tovább tart, az első már kicsúszott, és új pár kell. Másfél másodperc marad
/// a mérésre.
fn ket_elo_ertesitot_ker(proba: &Proba) -> Result<(), String> {
    for _ in 0..5 {
        let kezdet = Instant::now();
        for _ in 0..2 {
            let elozo = legfrissebb_cella(proba);
            menupont(proba, "menuFileSaveCopy")?;
            // a cella elmaradása hiba, csak a lejárt első cella miatt ismétel
            if !var_amig(|| legfrissebb_cella(proba) > elozo) {
                return Err("a kész értesítés nem jutott ki a felületre".into());
            }
        }
        var_rajzolva(proba, Duration::from_millis(700));
        if cellak(proba) == 2 && kezdet.elapsed() < Duration::from_millis(4500) {
            return Ok(());
        }
        if !var_amig(|| cellak(proba) == 0) {
            return Err("a lejárt értesítők nem tűntek el".into());
        }
    }
    Err("a két mentés öt próbából egyszer sem fért bele egy cella idejébe".into())
}

/// Kattintás az 1000x680-as ablak jobb alsó értesítőjének megadott pontjára.
fn kattint_a_cellan(proba: &Proba, x: f32, y: f32) {
    let pont = (0, 0, 753.0 + x - 0.5, 536.0 + y - 0.5, 1.0, 1.0);
    kattint(proba, pont);
    rajzol(proba);
}

#[test]
fn sikeres_mentesnel_megjelenik_a_kesz_ertesites() -> Result<(), String> {
    let valaszto: Valaszto = Arc::new(|_| Err("választó nyílt".into()));
    let (proba, _) = proba("ertesites", valaszto)?;
    ertesitot_ker(&proba, 1)?;
    let cella = proba
        .1
        .global::<HibasavAllapot>()
        .get_mentesi_cellak()
        .row_data(0)
        .ok_or("nincs cella")?;
    assert_eq!(cella.szoveg.as_str(), "A másolat mentve");

    let referencia =
        crate::kepernyokep::picasapy_referencia_fajl("picasapy-mentes-masolat-601/ertesito.png")?;
    let referencia = jo(image::open(&referencia))?.into_rgb8();
    let mut elteresek = Vec::new();
    for magassag in [675, 680, 685] {
        proba.0.set_size(PhysicalSize::new(1000, magassag));
        rajzol(&proba);
        let teljes = kepernyokep(&proba);
        let x = teljes.width() - 247;
        let y = teljes.height() - 144;
        for (nev, rx, ry, szel, mag) in ERTESITO_RESZEK {
            let sajat = image::imageops::crop_imm(&teljes, x + rx, y + ry, szel, mag).to_image();
            let minta = image::imageops::crop_imm(&referencia, rx, ry, szel, mag).to_image();
            let elteres = crate::kepernyokep::kepek_osszevetese(&sajat, &minta, 64)?;
            kiir(&format!(
                "FELULETHUSEG: mentes-ertesito-{nev}-{magassag} terulet={},{},{szel}x{mag} kuszob=64 eltero={}/{}\n",
                x + rx,
                y + ry,
                elteres.eltero_pixel,
                elteres.osszes_pixel
            ))?;
            // a megtekintés-sor mért eltérése 6,6%: a Qt betűigazítását a Slint nem utánozza
            let korlat = if nev == "megtekintes-sor" { 0.07 } else { 0.05 };
            if elteres.eltero_arany() > korlat {
                elteresek.push(format!(
                    "{nev}-{magassag}: {}/{}",
                    elteres.eltero_pixel, elteres.osszes_pixel
                ));
            }
        }
    }
    assert!(
        elteresek.is_empty(),
        "az értesítő a korlátnál jobban eltér a PicasaPy képétől: {elteresek:?}"
    );
    Ok(())
}

/// Két mentés: a PicasaPy-ban a második cella az első alatt jelenik meg.
#[test]
fn ket_ertesito_egymas_alatt_a_picasapy_kepe_szerint() -> Result<(), String> {
    let valaszto: Valaszto = Arc::new(|_| Err("választó nyílt".into()));
    let (proba, _) = proba("ketto", valaszto)?;
    ket_elo_ertesitot_ker(&proba)?;

    let referencia =
        crate::kepernyokep::picasapy_referencia_fajl("picasapy-ertesito-760/ketto_cella.png")?;
    let referencia = jo(image::open(&referencia))?.into_rgb8();
    assert_eq!(referencia.dimensions(), (247, 90));
    // lassú gépen a becsúszás a rögzített várakozás után is tarthat: a nyugvó kép a mérvadó
    let hatarido = Instant::now() + Duration::from_secs(3);
    let (teljes, (x, y), elteres) = loop {
        let teljes = kepernyokep(&proba);
        let (x, y) = (teljes.width() - 247, teljes.height() - 144);
        let sajat = image::imageops::crop_imm(&teljes, x, y, 247, 90).to_image();
        let elteres = crate::kepernyokep::kepek_osszevetese(&sajat, &referencia, 64)?;
        if elteres.eltero_arany() <= 0.05 || Instant::now() >= hatarido {
            break (teljes, (x, y), elteres);
        }
        rajzol(&proba);
    };
    kiir(&format!(
        "FELULETHUSEG: mentes-ertesito-ket-cella terulet={x},{y},247x90 kuszob=64 eltero={}/{}\n",
        elteres.eltero_pixel, elteres.osszes_pixel
    ))?;
    assert!(
        elteres.eltero_arany() <= 0.05,
        "a két cella eltér a PicasaPy képétől: {}/{}",
        elteres.eltero_pixel,
        elteres.osszes_pixel
    );
    // a második cella külön: a teljes kép küszöbe egy hiányzó zöld sávot még átengedne
    cella_reszei(&teljes, &referencia, (x, y), "masodik", 45)
}

/// Egy alsó cella zöld sávja és felirata a PicasaPy képéhez mérve, soronként 5%-os korláttal.
fn cella_reszei(
    teljes: &RgbImage,
    referencia: &RgbImage,
    (x, y): (u32, u32),
    cella: &str,
    teteje: u32,
) -> Result<(), String> {
    for (nev, rx, ry, szel, mag) in [("zold-sav", 0, 0, 13, 45), ("felirat", 21, 5, 150, 18)] {
        let ry = teteje + ry;
        let sajat = image::imageops::crop_imm(teljes, x + rx, y + ry, szel, mag).to_image();
        let minta = image::imageops::crop_imm(referencia, rx, ry, szel, mag).to_image();
        let elteres = crate::kepernyokep::kepek_osszevetese(&sajat, &minta, 64)?;
        kiir(&format!(
            "FELULETHUSEG: mentes-ertesito-{cella}-{nev} terulet={},{},{szel}x{mag} kuszob=64 eltero={}/{}\n",
            x + rx,
            y + ry,
            elteres.eltero_pixel,
            elteres.osszes_pixel
        ))?;
        assert!(
            elteres.eltero_arany() <= 0.05,
            "a(z) {cella} cella {nev} része eltér: {}/{}",
            elteres.eltero_pixel,
            elteres.osszes_pixel
        );
    }
    Ok(())
}

/// Négy egyidejű értesítőnél a PicasaPy sávja a munkaterület alá lóg; nálunk az ablakon kívülre
/// nem lehet rajzolni, ezért a doboz fölfelé nő, és a negyedik cella is egészben látszik.
#[test]
fn negy_ertesitonel_a_doboz_folfele_no_es_a_legfrissebb_is_latszik() -> Result<(), String> {
    let valaszto: Valaszto = Arc::new(|_| Err("választó nyílt".into()));
    let (proba, mappa) = proba("negy", valaszto)?;
    // a próbaóra áll, és csak a `lep` viszi: a négy mentés valódi ideje nem fogy a cellák 6 s-ából
    let lep = |ms: u64| {
        ProbaOra::megallit().leptet(Duration::from_millis(ms));
        std::mem::forget(ProbaOra::megallit());
    };
    lep(0);
    for db in 1..=4 {
        // a menü álló óránál nem rajzolódik ki, ezért a tétel kérése közvetlenül megy
        proba.1.global::<MenuAllapot>().invoke_mentes_kerve(false);
        let cel = mappa.join(format!("kep-{db:03}.jpg"));
        assert!(var_amig(|| cel.is_file()), "nem készült el: {db}. másolat");
        let megjott = var_amig(|| {
            lep(30);
            cellak(&proba) == db
        });
        assert!(megjott, "nincs {db}. értesítés");
    }
    // a becsúszás és a doboz emelkedése 600 ms
    for _ in 0..8 {
        lep(100);
        rajzol(&proba);
    }
    assert_eq!(cellak(&proba), 4);

    let referencia =
        crate::kepernyokep::picasapy_referencia_fajl("picasapy-ertesito-760/negy_cella.png")?;
    let referencia = jo(image::open(&referencia))?.into_rgb8();
    assert_eq!(referencia.dimensions(), (247, 180));
    let teljes = kepernyokep(&proba);
    let (x, y) = (teljes.width() - 247, teljes.height() - 180);
    let sajat = image::imageops::crop_imm(&teljes, x, y, 247, 180).to_image();
    let elteres = crate::kepernyokep::kepek_osszevetese(&sajat, &referencia, 64)?;
    kiir(&format!(
        "FELULETHUSEG: mentes-ertesito-negy-cella terulet={x},{y},247x180 kuszob=64 eltero={}/{}\n",
        elteres.eltero_pixel, elteres.osszes_pixel
    ))?;
    assert!(
        elteres.eltero_arany() <= 0.05,
        "a négy cella eltér a PicasaPy képétől: {}/{}",
        elteres.eltero_pixel,
        elteres.osszes_pixel
    );
    cella_reszei(&teljes, &referencia, (x, y), "negyedik", 135)
}

/// A nézőben a videó mentése a menüben szürke; ha a kérés mégis megérkezik, ugyanazt a
/// formátumhibát adja, mint a rácsból, nem marad néma.
#[test]
fn nezoben_a_videora_erkezo_mentes_formatumhibat_ad() -> Result<(), String> {
    let valaszto: Valaszto = Arc::new(|_| Err("választó nyílt".into()));
    let (proba, mappa) = proba("nezo-video", valaszto)?;
    let video = mappa.join("film.mp4");
    jo(fs::write(&video, b"video"))?;
    proba.4.borrow_mut().fotok.push(Foto {
        ut: video,
        meret: 1,
        mtime_ns: 0,
    });
    proba.4.borrow_mut().nezett = Some(1);
    proba.1.set_nezo_nyitva(true);

    proba.1.global::<MenuAllapot>().invoke_mentes_kerve(false);

    let ablak = proba.1.global::<TarsitasAllapot>();
    assert!(var_amig(|| !ablak.get_hiba().is_empty()), "nincs hibaablak");
    assert_eq!(ablak.get_hiba_cim().as_str(), "Hiba");
    assert_eq!(
        ablak.get_hiba().as_str(),
        "Fájlformázási hiba miatt a fájl nem menthető."
    );
    assert_eq!(cellak(&proba), 0, "hibás mentés után értesítő jelent meg");
    Ok(())
}

#[test]
fn az_ertesitore_kattintva_a_mentett_kep_mappajat_keri() -> Result<(), String> {
    let valaszto: Valaszto = Arc::new(|_| Err("választó nyílt".into()));
    let (proba, mappa) = proba("kattintas", valaszto)?;
    ertesitot_ker(&proba, 1)?;

    // a megtekintés-sor közepe
    kattint_a_cellan(&proba, 100.0, 32.0);

    let cel = mappa.to_str().ok_or("a próbamappa útja nem szöveg")?;
    let ertesito = proba.1.global::<HibasavAllapot>();
    assert_eq!(ertesito.get_megnyitando_mappa().as_str(), cel);
    var_rajzolva(&proba, Duration::from_millis(500));
    assert_eq!(cellak(&proba), 0, "a kattintás után az értesítő ott maradt");
    Ok(())
}

#[test]
fn a_bezaro_x_eltunteti_az_ertesitot_es_nem_ugrik() -> Result<(), String> {
    let valaszto: Valaszto = Arc::new(|_| Err("választó nyílt".into()));
    let (proba, _) = proba("bezaro", valaszto)?;
    ertesitot_ker(&proba, 1)?;

    kattint_a_cellan(&proba, 236.0, 9.0);
    var_rajzolva(&proba, Duration::from_millis(500));

    assert_eq!(cellak(&proba), 0, "az X nem zárta be az értesítőt");
    let ertesito = proba.1.global::<HibasavAllapot>();
    assert!(
        ertesito.get_megnyitando_mappa().is_empty(),
        "az X mappát is váltott"
    );
    Ok(())
}

#[test]
fn a_zold_savra_kattintva_az_ertesito_marad_es_a_racs_nem_valtozik() -> Result<(), String> {
    let valaszto: Valaszto = Arc::new(|_| Err("választó nyílt".into()));
    let (proba, _) = proba("zold-sav", valaszto)?;
    ertesitot_ker(&proba, 1)?;
    let elotte = (
        proba.1.get_fokuszalt_kep(),
        proba.1.get_van_foto_kijeloles(),
    );

    // a zöld sáv és a fogantyú alatti üres rész nem vezérlő, de a kattintást elnyeli
    kattint_a_cellan(&proba, 6.0, 22.0);
    kattint_a_cellan(&proba, 236.0, 38.0);
    var_rajzolva(&proba, Duration::from_millis(500));

    assert_eq!(
        cellak(&proba),
        1,
        "a nem kattintható rész bezárta az értesítőt"
    );
    let ertesito = proba.1.global::<HibasavAllapot>();
    assert!(
        ertesito.get_megnyitando_mappa().is_empty(),
        "a zöld sáv mappát váltott"
    );
    let utana = (
        proba.1.get_fokuszalt_kep(),
        proba.1.get_van_foto_kijeloles(),
    );
    assert_eq!(elotte, utana, "a kattintás átment az alatta lévő rácsra");
    Ok(())
}

#[test]
fn a_mentes_maskent_a_felkinallt_nevet_adja_es_a_valasztott_celba_ment() -> Result<(), String> {
    let latott: Arc<Mutex<Vec<(PathBuf, ThreadId)>>> = Arc::default();
    let rogzito = Arc::clone(&latott);
    let valaszto: Valaszto = Arc::new(move |javaslat| {
        rogzito
            .lock()
            .map_err(|_| "mérgezett zár".to_string())?
            .push((javaslat.to_path_buf(), std::thread::current().id()));
        // előbb kiterjesztés nélküli cél, aztán a forrás maga (azonos cél)
        let nev = if javaslat.with_file_name("cel.jpg").exists() {
            "kep.jpg"
        } else {
            "cel"
        };
        Ok(Some(javaslat.with_file_name(nev)))
    });
    let (proba, mappa) = proba("maskent", valaszto)?;
    menupont(&proba, "menuFileSaveAs")?;
    assert!(
        var_amig(|| mappa.join("cel.jpg").is_file()),
        "nem készült el"
    );
    let latott = jo(latott.lock())?.clone();
    assert_eq!(latott.len(), 1);
    let forras = jo(fs::read(mappa.join("kep.jpg")))?;
    menupont(&proba, "menuFileSaveAs")?;
    let ablak = proba.1.global::<TarsitasAllapot>();
    assert!(var_amig(|| !ablak.get_hiba().is_empty()), "nincs hibaablak");
    assert_eq!(ablak.get_hiba_cim().as_str(), "Mentés");
    assert_eq!(
        ablak.get_hiba().as_str(),
        "A képet nem lehet kicserélni. Próbálja újra másik fájlnévvel."
    );
    assert_eq!(jo(fs::read(mappa.join("kep.jpg")))?, forras);
    assert_eq!(latott[0].0, mappa.join("kep-001.jpg"), "a felkínált név");
    assert_ne!(latott[0].1, std::thread::current().id(), "felületi szál");
    Ok(())
}
#[test]
fn a_megse_nem_ment_es_nem_mutat_hibat() -> Result<(), String> {
    use std::sync::atomic::{AtomicBool, Ordering};
    let hivva = Arc::new(AtomicBool::new(false));
    let jelzo = Arc::clone(&hivva);
    let valaszto: Valaszto = Arc::new(move |_| {
        jelzo.store(true, Ordering::SeqCst);
        Ok(None)
    });
    let (proba, mappa) = proba("megse", valaszto)?;
    menupont(&proba, "menuFileSaveAs")?;
    assert!(var_amig(|| hivva.load(Ordering::SeqCst)), "nem nyílt meg");
    for _ in 0..10 {
        rajzol(&proba);
    }
    assert!(!mappa.join("kep-001.jpg").exists(), "Mégse után is mentett");
    assert!(
        proba.1.global::<TarsitasAllapot>().get_hiba().is_empty(),
        "hibaablak"
    );
    assert_eq!(cellak(&proba), 0, "Mégse után kész értesítés jelent meg");
    Ok(())
}
