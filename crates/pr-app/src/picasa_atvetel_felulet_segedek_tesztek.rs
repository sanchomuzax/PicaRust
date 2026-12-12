//! A Picasa-párbeszéd felületi próbáinak közös segédei.

use std::cell::RefCell;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::mpsc::{Receiver, RecvTimeoutError};
use std::time::{Duration, Instant};

use slint::platform::software_renderer::MinimalSoftwareWindow;
use slint::platform::{PointerEventButton, WindowEvent};
use slint::{ComponentHandle, LogicalPosition, Model, PhysicalSize, Rgb8Pixel};

use crate::menusor;
use crate::picasa_atvetel::KeresesiKornyezet;
use crate::ures_allapot::tesztek::HATTERVARAS_FELSO_KORLAT;
use crate::{AppWindow, MenuAllapot};

pub(crate) type RajzoltSor = (i32, i32, f32, f32, f32, f32);
static TESZT_SORSZAM: AtomicUsize = AtomicUsize::new(0);

pub(crate) struct TesztPicasa {
    pub(crate) gyoker: PathBuf,
    pub(crate) gyorstar: PathBuf,
    pub(crate) adatmappa: String,
}

impl TesztPicasa {
    pub(crate) fn uj(indulasi_ajanlat_megvolt: bool) -> Result<Self, String> {
        let sorszam = TESZT_SORSZAM.fetch_add(1, Ordering::SeqCst);
        let gyoker = Path::new(env!("CARGO_MANIFEST_DIR"))
            .ancestors()
            .nth(2)
            .ok_or("nem található a munkafa gyökere")?
            .join(".tmp")
            .join(format!("pr-333-adatablak-{}-{sorszam}", std::process::id()));
        if gyoker.exists() {
            std::fs::remove_dir_all(&gyoker).map_err(|hiba| hiba.to_string())?;
        }
        std::fs::create_dir_all(&gyoker).map_err(|hiba| hiba.to_string())?;
        let gyorstar = gyoker.join("gyorstar");
        std::fs::create_dir_all(&gyorstar).map_err(|hiba| hiba.to_string())?;
        if indulasi_ajanlat_megvolt {
            std::fs::write(
                gyorstar.join("beallitasok.ini"),
                "discovery/startupOfferDone=true\n",
            )
            .map_err(|hiba| hiba.to_string())?;
        }

        let google = gyoker.join("Google");
        let adatmappa = google.join("Picasa2");
        let albums = google.join("Picasa2Albums");
        std::fs::create_dir_all(&adatmappa).map_err(|hiba| hiba.to_string())?;
        std::fs::create_dir_all(&albums).map_err(|hiba| hiba.to_string())?;
        std::fs::write(
            albums.join("WatchedFolders.txt"),
            "/minta/fotok\r\n/minta/nem-letezik\n/minta/fotok\n  \n",
        )
        .map_err(|hiba| hiba.to_string())?;
        Ok(Self {
            gyoker,
            gyorstar,
            adatmappa: adatmappa.to_string_lossy().into_owned(),
        })
    }

    pub(crate) fn kornyezet(&self) -> KeresesiKornyezet {
        KeresesiKornyezet {
            kezi_jeloltek: vec![self.gyoker.join("Google").to_string_lossy().into_owned()],
            ..KeresesiKornyezet::default()
        }
    }

    pub(crate) fn atveteli_mappak(&self) -> Result<(String, String, String, String), String> {
        let jeloltek = self.gyoker.join("atveteli-jeloltek");
        let ervenyes = jeloltek.join("ervenyes");
        let mar_figyelt = jeloltek.join("mar-figyelt");
        let alatta = mar_figyelt.join("alfolder");
        let hianyzo = jeloltek.join("nem-letezik");
        for mappa in [&ervenyes, &alatta] {
            std::fs::create_dir_all(mappa).map_err(|hiba| hiba.to_string())?;
        }

        let picasa2albums = Path::new(&self.adatmappa)
            .parent()
            .ok_or("hiányzik a Google mappa")?
            .join("Picasa2Albums");
        let watched = format!(
            "{}\n{}\n{}\n  \n",
            ervenyes.display(),
            alatta.display(),
            hianyzo.display()
        );
        std::fs::write(picasa2albums.join("WatchedFolders.txt"), watched)
            .map_err(|hiba| hiba.to_string())?;
        std::fs::write(
            self.gyorstar.join("watchedfolders.txt"),
            pr_scan::watched::write_watched_folders(&[mar_figyelt.to_string_lossy().into_owned()]),
        )
        .map_err(|hiba| hiba.to_string())?;

        Ok((
            ervenyes.to_string_lossy().into_owned(),
            mar_figyelt.to_string_lossy().into_owned(),
            alatta.to_string_lossy().into_owned(),
            hianyzo.to_string_lossy().into_owned(),
        ))
    }
}

impl Drop for TesztPicasa {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.gyoker);
    }
}

pub(crate) fn rajz(ablak: &MinimalSoftwareWindow) {
    let meret = ablak.size();
    let szelesseg = meret.width as usize;
    let magassag = meret.height as usize;
    let mut puffer = vec![Rgb8Pixel::default(); szelesseg * magassag];
    ablak.request_redraw();
    ablak.draw_if_needed(|rajzolo| {
        rajzolo.render(&mut puffer, szelesseg);
    });
}

pub(crate) fn varj_sorra(
    ablak: &MinimalSoftwareWindow,
    sorok: &RefCell<Vec<RajzoltSor>>,
    panel: i32,
    sor: i32,
) {
    let hatarido = Instant::now() + HATTERVARAS_FELSO_KORLAT;
    loop {
        slint::platform::update_timers_and_animations();
        rajz(ablak);
        if sorok
            .borrow()
            .iter()
            .any(|(rajz_panel, rajz_sor, ..)| *rajz_panel == panel && *rajz_sor == sor)
            || Instant::now() >= hatarido
        {
            return;
        }
        std::thread::sleep(Duration::from_millis(5));
    }
}

pub(crate) fn varj_feltetel(ablak: &MinimalSoftwareWindow, feltetel: impl Fn() -> bool) -> bool {
    let hatarido = Instant::now() + HATTERVARAS_FELSO_KORLAT;
    loop {
        slint::platform::update_timers_and_animations();
        rajz(ablak);
        if feltetel() {
            return true;
        }
        if Instant::now() >= hatarido {
            return false;
        }
        std::thread::sleep(Duration::from_millis(5));
    }
}

/// A háttérszál üzenetére vár: az üzenet érkeztekor azonnal visszatér, a közös felső korlát
/// csak a hiányzó üzenetet jelzi.
pub(crate) fn varj_uzenetre<T>(fogado: &Receiver<T>) -> Result<T, RecvTimeoutError> {
    fogado.recv_timeout(HATTERVARAS_FELSO_KORLAT)
}

#[test]
fn a_hattereredmeny_varasa_tuleri_a_harom_masodpercet() -> Result<(), String> {
    let (ablak, _app) = crate::ures_allapot::tesztek::probaablak()?;
    let (kuldo, fogado) = std::sync::mpsc::channel();
    let munkas = std::thread::spawn(move || {
        std::thread::sleep(Duration::from_millis(4_500));
        let _ = kuldo.send(());
    });

    let megerkezett = varj_feltetel(&ablak, || fogado.try_recv().is_ok());
    munkas
        .join()
        .map_err(|_| "a háttérszál hibával leállt".to_string())?;
    assert!(
        megerkezett,
        "a 3 másodpercnél később érkező háttéresemény nem jutott el a felületig"
    );
    Ok(())
}

/// A megadott ideig pörgeti az időzítőket: a háttérszálak üzenetei feldolgozódnak, és az
/// utánuk nem várt változások (például egy késve érkező hibaüzenet) látszanak.
pub(crate) fn pumpal(ablak: &MinimalSoftwareWindow, ido: Duration) {
    let hatarido = Instant::now() + ido;
    while Instant::now() < hatarido {
        slint::platform::update_timers_and_animations();
        rajz(ablak);
        std::thread::sleep(Duration::from_millis(5));
    }
}

pub(crate) fn kattint(app: &AppWindow, x: f32, y: f32) {
    let position = LogicalPosition::new(x, y);
    let button = PointerEventButton::Left;
    app.window()
        .dispatch_event(WindowEvent::PointerMoved { position });
    app.window()
        .dispatch_event(WindowEvent::PointerPressed { position, button });
    app.window()
        .dispatch_event(WindowEvent::PointerReleased { position, button });
}

pub(crate) fn picasa_menu_gomb_kattint(
    app: &AppWindow,
    ablak: &MinimalSoftwareWindow,
    rajzoltak: &RefCell<Vec<RajzoltSor>>,
    magassag: u32,
) -> Result<(), String> {
    ablak.set_size(PhysicalSize::new(1000, magassag));
    let cim = menusor::fomenuk()
        .iter()
        .position(|tetel| tetel.azonosito == "menuTools")
        .ok_or("nem található az Eszközök főmenü")?;
    let menu = app.global::<MenuAllapot>();
    rajzoltak.borrow_mut().clear();
    menu.invoke_nyisd(cim as i32);
    rajz(ablak);

    let panel = menu
        .get_cimek()
        .row_data(cim)
        .ok_or("nem rajzolódott ki az Eszközök főmenü")?
        .panel;
    let tetel_sor = menu
        .get_panelek()
        .row_data(panel as usize)
        .and_then(|p| {
            (0..p.tetelek.row_count()).find(|sor| {
                p.tetelek
                    .row_data(*sor)
                    .is_some_and(|tetel| tetel.azonosito == "menuToolsImportFromPicasa")
            })
        })
        .ok_or("nem látható a Picasa-adatimport menüpont")?;
    varj_sorra(ablak, rajzoltak, panel, tetel_sor as i32);
    let (x, y, szelesseg, m) = rajzoltak
        .borrow()
        .iter()
        .find(|(rajz_panel, rajz_sor, ..)| *rajz_panel == panel && *rajz_sor == tetel_sor as i32)
        .map(|(_, _, x, y, szelesseg, m)| (*x, *y, *szelesseg, *m))
        .ok_or("a Picasa-adatimport menüpont geometriája nem érkezett meg")?;
    kattint(app, x + szelesseg / 2.0, y + m / 2.0);
    rajz(ablak);
    Ok(())
}

pub(crate) fn picasa_ajanlat_gomb_kattint(app: &AppWindow, halasztas: bool) {
    let (gomb_x, gomb_y) = if halasztas {
        (
            app.get_picasa_halasztas_gomb_x(),
            app.get_picasa_halasztas_gomb_y(),
        )
    } else {
        (
            app.get_picasa_atvetel_gomb_x(),
            app.get_picasa_atvetel_gomb_y(),
        )
    };
    kattint(app, gomb_x, gomb_y);
}
