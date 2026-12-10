use super::*;
use std::fs;
use std::path::{Path, PathBuf};
use std::time::SystemTime;

use slint::platform::software_renderer::MinimalSoftwareWindow;
use slint::platform::{PointerEventButton, WindowEvent};
use slint::{ComponentHandle, LogicalPosition};

struct Probamappa {
    gyoker: PathBuf,
}

impl Probamappa {
    fn uj(nev: &str) -> Result<Self, String> {
        let gyoker = Path::new(env!("CARGO_MANIFEST_DIR"))
            .ancestors()
            .nth(2)
            .ok_or("nincs meg a munkafa gyökere")?
            .join(".tmp")
            .join(format!("picarust-atvetel-{nev}-{}", std::process::id()));
        let io = |hiba: std::io::Error| hiba.to_string();
        let google = gyoker.join("Home/.wine/drive_c/users/teszt/AppData/Local/Google");
        let picasa2 = google.join("Picasa2");
        let albums = google.join("Picasa2Albums");
        let fotok = gyoker.join("Fotok");
        fs::create_dir_all(&picasa2).map_err(io)?;
        fs::create_dir_all(&albums).map_err(io)?;
        fs::create_dir_all(&fotok).map_err(io)?;
        fs::write(picasa2.join("imagedata_0.pmp"), b"pmp").map_err(io)?;
        fs::write(
            albums.join("WatchedFolders.txt"),
            format!("{}\n", fotok.display()),
        )
        .map_err(io)?;
        fs::write(fotok.join("kep.jpg"), b"jpg").map_err(io)?;
        Ok(Self { gyoker })
    }
}

impl Drop for Probamappa {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.gyoker);
    }
}

type Bejegyzes = (PathBuf, Option<Vec<u8>>, SystemTime);

fn pillanatkep(ut: &Path) -> Result<Vec<Bejegyzes>, String> {
    let io = |hiba: std::io::Error| hiba.to_string();
    let adatok = fs::metadata(ut).map_err(io)?;
    let ido = adatok.modified().map_err(io)?;
    if !adatok.is_dir() {
        return Ok(vec![(ut.to_owned(), Some(fs::read(ut).map_err(io)?), ido)]);
    }
    let mut gyerekek = fs::read_dir(ut)
        .map_err(io)?
        .map(|bejegyzes| bejegyzes.map(|b| b.path()).map_err(io))
        .collect::<Result<Vec<_>, _>>()?;
    gyerekek.sort();
    let mut ki = vec![(ut.to_owned(), None, ido)];
    for gyerek in gyerekek {
        ki.extend(pillanatkep(&gyerek)?);
    }
    Ok(ki)
}

fn kattints_import_gombra(app: &crate::AppWindow) {
    let position = LogicalPosition::new(
        app.get_picasa_import_gomb_x(),
        app.get_picasa_import_gomb_y(),
    );
    let button = PointerEventButton::Left;
    app.window()
        .dispatch_event(WindowEvent::PointerMoved { position });
    app.window()
        .dispatch_event(WindowEvent::PointerPressed { position, button });
    app.window()
        .dispatch_event(WindowEvent::PointerReleased { position, button });
}

fn varj_import_hibara(
    ablak: &MinimalSoftwareWindow,
    app: &crate::AppWindow,
    vart_cimsor: &str,
) -> bool {
    let hatarido = std::time::Instant::now() + std::time::Duration::from_secs(10);
    while std::time::Instant::now() < hatarido {
        slint::platform::update_timers_and_animations();
        let meret = ablak.size();
        let szelesseg = meret.width as usize;
        let magassag = meret.height as usize;
        let mut puffer = vec![slint::Rgb8Pixel::default(); szelesseg * magassag];
        ablak.request_redraw();
        ablak.draw_if_needed(|rajzolo| {
            rajzolo.render(&mut puffer, szelesseg);
        });
        if app.get_picasa_import_headline().as_str() == vart_cimsor {
            return true;
        }
        std::thread::sleep(std::time::Duration::from_millis(5));
    }
    false
}

#[test]
fn a_hibas_adatmappa_nem_hoz_letre_indexet_es_semmit_nem_modosit() -> Result<(), String> {
    let proba = Probamappa::uj("irhato")?;
    let (_ablak, app) = crate::ures_allapot::tesztek::probaablak()?;
    let _picasa = crate::picasa_atvetel_felulet::teszthez_bekot(
        &app,
        proba.gyoker.join("gyorstar"),
        None,
        KeresesiKornyezet {
            home: Some(proba.gyoker.join("Home").to_string_lossy().into_owned()),
            ..KeresesiKornyezet::default()
        },
        UtvonalLekepzes::Azonos,
    );
    app.set_picasa_dialog_mode("adat".into());
    app.set_picasa_dialog_open(true);
    app.set_picasa_source_folder(
        proba
            .gyoker
            .join("Home/.wine/drive_c/users/teszt/AppData/Local/Google/Picasa2")
            .to_string_lossy()
            .into_owned()
            .into(),
    );
    let picasa2 = proba
        .gyoker
        .join("Home/.wine/drive_c/users/teszt/AppData/Local/Google/Picasa2");
    let index_fajl = proba
        .gyoker
        .join("gyorstar")
        .join(crate::munkasok::INDEX_FAJL);
    let elotte = pillanatkep(&proba.gyoker)?;

    kattints_import_gombra(&app);
    let vart = format!(
        "Az átvétel nem fejeződött be: Nem található thumbindex.db névindex a db3 \
         könyvtárban: {}. Ellenőrizze, hogy a teljes Picasa adatbázis-mappát (db3) \
         átmásolta-e; ha a fájl valóban hiányzik, indítsa el az eredeti Picasát azon a \
         gépen, hogy újraépítse az adatbázist, majd próbálja meg újra az importot.",
        picasa2.display()
    );
    assert!(
        varj_import_hibara(&_ablak, &app, &vart),
        "a valódi Import gomb útja nem a PicasaPy hibaszövegét jelezte: {:?}",
        app.get_picasa_import_headline()
    );
    assert!(
        !index_fajl.exists(),
        "hibás db3-nál nem jöhet létre a PicaRust-index"
    );
    assert_eq!(
        pillanatkep(&proba.gyoker)?,
        elotte,
        "az Import gomb UI-útja módosította a Picasa forrását vagy a próbakönyvtárat (a gyorstárat is beleértve)"
    );
    Ok(())
}
