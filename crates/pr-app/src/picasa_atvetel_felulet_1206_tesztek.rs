//! Az Import a Picasából ablak a valódi Picasa-elrendezéssel (#1206): az adatbázis a `Picasa2`
//! `db3` almappájában áll, a figyelt mappák is átjönnek, és az ablak a PicasaPy saját
//! betűkészletével mért képét követi.

use super::minta_tesztek::picasapy_meres_minta_ir;
use super::*;
use crate::kepernyokep::{kepek_osszevetese, picasapy_referencia_fajl};
use crate::picasa_atvetel::{AdatImportAllapot, AdatImportEredmeny};
use image::imageops::crop_imm;
use image::RgbImage;
use std::io::Write;

type Terulet = (u32, u32, u32, u32);

/// A felismert mappa a `db3`, az Importálás gomb után a Picasa figyelt mappái a listára
/// kerülnek, a képtár újraolvasást kap, és az ablak kimondja, mi lett velük.
#[test]
fn a_valodi_elrendezesbol_az_adat_es_a_figyelt_mappa_is_atjon_1206() -> Result<(), String> {
    let minta = TesztPicasa::uj(true)?;
    let (ervenyes, mar_figyelt, alatta, hianyzo) = minta.atveteli_mappak()?;
    let db3 = Path::new(&minta.adatmappa).join("db3");
    let fotok = minta.gyoker.join("fotok");
    for mappa in [&db3, &fotok] {
        std::fs::create_dir_all(mappa).map_err(|hiba| hiba.to_string())?;
    }
    picasapy_meres_minta_ir(&db3, &fotok)?;
    for nev in ["a.jpg", "b.jpg", "c.mp4"] {
        std::fs::write(fotok.join(nev), nev).map_err(|hiba| hiba.to_string())?;
    }
    let ujratoltesek = Rc::new(std::cell::Cell::new(0));
    let (ablak, app) = probaablak()?;
    let _picasa = teszthez_bekot_ujratoltes(
        &app,
        minta.gyorstar.clone(),
        None,
        minta.kornyezet(),
        UtvonalLekepzes::Alapertelmezett,
        {
            let ujratoltesek = Rc::clone(&ujratoltesek);
            move || ujratoltesek.set(ujratoltesek.get() + 1)
        },
    );

    adatablak_megnyitasa(&app, "");
    let vart_mappa = db3.to_string_lossy().into_owned();
    assert!(
        varj_feltetel(&ablak, || app.get_picasa_source_folder() == vart_mappa),
        "a felismert mappa nem a db3: {:?}",
        app.get_picasa_source_folder()
    );
    import_kattintas(&app);

    let vart = "Mappák: 2 figyelt mappa átvéve, 1 most nem érhető el.";
    assert!(
        varj_feltetel(&ablak, || app.get_picasa_import_mappak() == vart),
        "{:?} / {:?}",
        app.get_picasa_import_headline(),
        app.get_picasa_import_mappak()
    );
    assert_eq!(app.get_picasa_import_headline(), "Kész.");
    let bajtok = std::fs::read(minta.gyorstar.join("watchedfolders.txt"))
        .map_err(|hiba| hiba.to_string())?;
    let lista = pr_scan::watched::read_watched_folders(&bajtok).map_err(|hiba| hiba.to_string())?;
    assert_eq!(lista, [mar_figyelt, ervenyes, alatta]);
    assert!(!lista.contains(&hianyzo));
    assert!(
        ujratoltesek.get() >= 2,
        "a felvett mappák nem kértek újraolvasást: {}",
        ujratoltesek.get()
    );
    Ok(())
}

/// A mező a `Picasa2` és a `db3` alakot is elfogadja; más mappa változatlan marad.
#[test]
fn a_db3_almappat_a_program_maga_talalja_meg_1206() -> Result<(), String> {
    use super::super::fajlmuveletek::{db3_mappa, google_mappa};
    let minta = TesztPicasa::uj(true)?;
    let picasa2 = PathBuf::from(&minta.adatmappa);
    let google = picasa2.parent().map(Path::to_path_buf);
    assert_eq!(db3_mappa(&picasa2), picasa2, "db3 nélkül változatlan");
    let db3 = picasa2.join("DB3");
    std::fs::create_dir_all(&db3).map_err(|hiba| hiba.to_string())?;
    assert_eq!(db3_mappa(&picasa2), db3);
    assert_eq!(db3_mappa(&db3), db3);
    assert_eq!(google_mappa(&db3), google.as_deref());
    assert_eq!(google_mappa(&picasa2), google.as_deref());
    // ha maga a megadott mappa az adatbázis, az nyer
    std::fs::write(picasa2.join("ThumbIndex.db"), b"x").map_err(|hiba| hiba.to_string())?;
    assert_eq!(db3_mappa(&picasa2), picasa2);
    Ok(())
}

fn ablakkep(ablak: &MinimalSoftwareWindow) -> Result<RgbImage, String> {
    let nyers = rajzol(ablak)
        .iter()
        .flat_map(|p| [p.r, p.g, p.b])
        .collect::<Vec<_>>();
    let teljes = RgbImage::from_raw(SZELES as u32, MAGAS as u32, nyers)
        .ok_or("a kirajzolt kép mérete nem jó")?;
    Ok(crop_imm(&teljes, 190, 135, 620, 410).to_image())
}

fn elteres(
    sajat: &RgbImage,
    minta: &RgbImage,
    (x, y, szel, mag): Terulet,
) -> Result<(usize, usize), String> {
    let mert = kepek_osszevetese(
        &crop_imm(sajat, x, y, szel, mag).to_image(),
        &crop_imm(minta, x, y, szel, mag).to_image(),
        64,
    )?;
    Ok((mert.eltero_pixel, mert.osszes_pixel))
}

/// Az ablak minden eleme külön is a helyén van; üres háttér egyik területen sem menne át.
#[test]
fn az_ablak_elemei_a_picasapy_kepet_kovetik_1206() -> Result<(), String> {
    const GOMBOK: [(&str, Terulet); 2] =
        [("import", (441, 371, 80, 25)), ("ok", (526, 371, 80, 25))];
    let (ablak, app) = probaablak()?;
    ablak.set_size(PhysicalSize::new(SZELES as u32, MAGAS as u32));
    app.set_picasa_data_title("Import a Picasából".into());
    app.set_picasa_dialog_mode("adat".into());
    app.set_picasa_source_folder("/minta/Google/Picasa2/db3".into());
    app.set_picasa_dialog_open(true);
    let kezdo = AdatImportAllapot::default();
    let mut kesz = AdatImportAllapot::default();
    kesz.sikeres_befejezes(AdatImportEredmeny {
        mappak: 3,
        kulcsszo: 12,
        hely: 4,
        arc: 2,
        kihagyott: 5,
        videodatum: 1,
        videodatum_hiba: 0,
    });
    let mut hiba = AdatImportAllapot::default();
    hiba.hibaval_leallt("próbahiba");
    let sor = |y: u32| {
        [
            ("cimke", (14, y + 4, 106, 17)),
            ("mezo", (167, y, 351, 25)),
            ("mezo-szoveg", (170, y + 3, 156, 19)),
            ("tallozas", (526, y, 80, 25)),
        ]
    };
    let esetek: [(&str, &AdatImportAllapot, Vec<(&str, Terulet)>); 3] = [
        (
            "",
            &kezdo,
            [("cimsor", (14, 14, 536, 34))]
                .into_iter()
                .chain(sor(56))
                .collect(),
        ),
        (
            "-kesz",
            &kesz,
            sor(39)
                .into_iter()
                .chain([
                    ("eredmeny", (14, 72, 240, 17)),
                    ("video", (14, 97, 196, 17)),
                    ("kihagyott", (14, 122, 330, 17)),
                ])
                .collect(),
        ),
        (
            "-hiba",
            &hiba,
            [("cimsor", (14, 14, 230, 17))]
                .into_iter()
                .chain(sor(39))
                .collect(),
        ),
    ];
    let mut hibak = String::new();
    for (nev, allapot, teruletek) in esetek {
        megjelenites::adatimport_feluletet_frissit(&app, allapot);
        let sajat = ablakkep(&ablak)?;
        let ut = picasapy_referencia_fajl(&format!("picasapy-atvetel/picasapy-data{nev}.png"))?;
        let minta = image::open(ut).map_err(|h| h.to_string())?.into_rgb8();
        let ures = RgbImage::from_pixel(620, 410, image::Rgb([234; 3]));
        let teljes = [("ablak", (0, 0, 620, 410))];
        for (elem, terulet) in teruletek.iter().chain(&GOMBOK).chain(&teljes) {
            let (eltero, osszes) = elteres(&sajat, &minta, *terulet)?;
            let (x, y, szel, mag) = *terulet;
            let sor = format!(
                "FELULETHUSEG: atvetel{nev}-{elem} terulet={x},{y},{szel}x{mag} kuszob=64 eltero={eltero}/{osszes}\n"
            );
            std::io::stdout()
                .write_all(sor.as_bytes())
                .map_err(|h| h.to_string())?;
            if eltero * 20 > osszes {
                hibak.push_str(&sor);
            }
            let (ures_eltero, _) = elteres(&ures, &minta, *terulet)?;
            assert!(
                *elem == "ablak" || ures_eltero * 20 > osszes,
                "{nev}-{elem}: az üres háttér is átmenne, {ures_eltero}/{osszes}"
            );
        }
    }
    if hibak.is_empty() {
        Ok(())
    } else {
        Err(hibak)
    }
}

/// A hosszú út nem lóg ki a mezőből a Tallózás gomb alá, és a vége látszik.
#[test]
fn a_hosszu_ut_a_mezoben_marad_es_a_vege_latszik_1206() -> Result<(), String> {
    let (ablak, app) = probaablak()?;
    ablak.set_size(PhysicalSize::new(SZELES as u32, MAGAS as u32));
    app.set_picasa_dialog_mode("adat".into());
    app.set_picasa_dialog_open(true);
    megjelenites::adatimport_feluletet_frissit(&app, &AdatImportAllapot::default());
    let vege = r"\Google\Picasa2\db3";
    let mut rajz = |ut: String| {
        app.set_picasa_source_folder(ut.into());
        ablakkep(&ablak)
    };
    let hosszu = rajz(format!(
        r"C:\Users\{}{vege}",
        "nagyon.hosszu.nev.".repeat(6)
    ))?;
    let masik = rajz(format!(
        r"D:\Users\{}{vege}",
        "masik.hosszabb.nev.".repeat(6)
    ))?;
    let ures = rajz(String::new())?;
    // a mezőn kívül, a gombig és a gombon semmi nem változik
    let kivul = (518, 56, 102, 25);
    assert_eq!(elteres(&hosszu, &ures, kivul)?.0, 0, "a szöveg kilóg");
    // a mező jobb széle a közös végződést mutatja
    let jobb = (420, 57, 96, 23);
    assert_eq!(elteres(&hosszu, &masik, jobb)?.0, 0, "nem a vége látszik");
    assert!(elteres(&hosszu, &ures, jobb)?.0 > 50, "a mező vége üres");
    Ok(())
}
