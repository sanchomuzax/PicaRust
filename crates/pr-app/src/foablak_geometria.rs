//! A főablak helyének és méretének mentése és visszaállítása (#1014).
//!
//! A PicasaPy záráskor a beállításokba írja a geometriát, induláskor pedig
//! visszaállítja. Nagyra nyitott vagy teljes képernyős zárásnál csak a jelző
//! íródik, a korábbi normál geometria megmarad.

use std::path::Path;

use slint::{ComponentHandle, LogicalPosition, LogicalSize};

use crate::beallitas_tar::{BeallitasIro, BEALLITAS_FAJL};
use crate::mappalista_nezet::TaroltErtek;
use crate::AppWindow;

const KULCS_X: &str = "window/x";
const KULCS_Y: &str = "window/y";
const KULCS_SZELESSEG: &str = "window/width";
const KULCS_MAGASSAG: &str = "window/height";
const KULCS_MAXIMALIZALT: &str = "window/maximized";
/// Ez alatt a mentett méret hibás adatnak számít, ahogy a PicasaPyban is.
const LEGKISEBB_MERET: i32 = 200;
/// Ennél nagyobb mentett érték kézzel átírt vagy hibás beállítás.
const LEGNAGYOBB_MERET: i32 = 16384;
const LEGNAGYOBB_HELY: i32 = 32768;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct Geometria {
    x: i32,
    y: i32,
    szelesseg: i32,
    magassag: i32,
    maximalizalt: bool,
}

impl Geometria {
    fn ertelmes(self) -> bool {
        (LEGKISEBB_MERET..=LEGNAGYOBB_MERET).contains(&self.szelesseg)
            && (LEGKISEBB_MERET..=LEGNAGYOBB_MERET).contains(&self.magassag)
            && self.x.abs() <= LEGNAGYOBB_HELY
            && self.y.abs() <= LEGNAGYOBB_HELY
    }
}

fn ertelmez(tartalom: &str) -> Option<Geometria> {
    let mut ertekek: [Option<&str>; 5] = [None; 5];
    for sor in tartalom.lines() {
        let sor = sor.trim();
        if sor.is_empty() || sor.starts_with('#') || sor.starts_with(';') {
            continue;
        }
        let Some((kulcs, ertek)) = sor.split_once('=') else {
            continue;
        };
        let hely = match kulcs.trim() {
            KULCS_X => 0,
            KULCS_Y => 1,
            KULCS_SZELESSEG => 2,
            KULCS_MAGASSAG => 3,
            KULCS_MAXIMALIZALT => 4,
            _ => continue,
        };
        ertekek[hely] = Some(ertek.trim());
    }
    let szam = |hely: usize| ertekek[hely].and_then(|ertek| ertek.parse::<i32>().ok());
    let geometria = Geometria {
        x: szam(0)?,
        y: szam(1)?,
        szelesseg: szam(2)?,
        magassag: szam(3)?,
        maximalizalt: matches!(ertekek[4], Some("true")),
    };
    geometria.ertelmes().then_some(geometria)
}

/// Induláskor visszaállítja a mentett helyet, méretet és nagyra nyitott állapotot.
/// Hiányzó vagy hibás mentésnél az alapértelmezett geometria marad.
pub(crate) fn visszaallit(app: &AppWindow, gyorstar: &Path) {
    let Ok(tartalom) = std::fs::read_to_string(gyorstar.join(BEALLITAS_FAJL)) else {
        return;
    };
    let Some(geometria) = ertelmez(&tartalom) else {
        return;
    };
    let ablak = app.window();
    ablak.set_position(LogicalPosition::new(geometria.x as f32, geometria.y as f32));
    ablak.set_size(LogicalSize::new(
        geometria.szelesseg as f32,
        geometria.magassag as f32,
    ));
    if geometria.maximalizalt {
        ablak.set_maximized(true);
    }
}

fn mentendo(geometria: Geometria) -> Vec<(&'static str, TaroltErtek)> {
    let mut valtozasok = vec![(
        KULCS_MAXIMALIZALT,
        TaroltErtek::Logikai(geometria.maximalizalt),
    )];
    if !geometria.maximalizalt && geometria.ertelmes() {
        valtozasok.extend([
            (KULCS_X, TaroltErtek::Szoveg(geometria.x.to_string())),
            (KULCS_Y, TaroltErtek::Szoveg(geometria.y.to_string())),
            (
                KULCS_SZELESSEG,
                TaroltErtek::Szoveg(geometria.szelesseg.to_string()),
            ),
            (
                KULCS_MAGASSAG,
                TaroltErtek::Szoveg(geometria.magassag.to_string()),
            ),
        ]);
    }
    valtozasok
}

/// Kilépéskor sorba teszi a geometria mentését a beállításíró háttérszálán.
pub(crate) fn ment(app: &AppWindow, iro: Option<&BeallitasIro>) {
    let Some(iro) = iro else {
        return;
    };
    let ablak = app.window();
    let arany = ablak.scale_factor();
    let hely = ablak.position().to_logical(arany);
    let meret = ablak.size().to_logical(arany);
    iro.ment(mentendo(Geometria {
        x: hely.x.round() as i32,
        y: hely.y.round() as i32,
        szelesseg: meret.width.round() as i32,
        magassag: meret.height.round() as i32,
        maximalizalt: ablak.is_maximized() || ablak.is_fullscreen(),
    }));
}

#[cfg(test)]
mod tesztek {
    use super::*;
    use crate::beallitas_tar;
    use slint::platform::WindowEvent;

    fn mappa(nev: &str) -> Result<std::path::PathBuf, String> {
        let ut = std::env::temp_dir().join(format!("picarust-1014-{nev}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&ut);
        std::fs::create_dir_all(&ut).map_err(|hiba| hiba.to_string())?;
        Ok(ut)
    }

    #[test]
    fn hibas_vagy_torpe_mentes_nem_all_vissza() {
        assert_eq!(
            ertelmez("window/x=nem-szam\nwindow/y=10\nwindow/width=900\nwindow/height=700\n"),
            None
        );
        assert_eq!(
            ertelmez("window/x=0\nwindow/y=0\nwindow/width=50\nwindow/height=40\n"),
            None
        );
        assert_eq!(ertelmez(""), None);
    }

    #[test]
    fn maximalizalt_zaraskor_a_normal_geometria_megmarad() {
        let valtozasok = mentendo(Geometria {
            x: 0,
            y: 0,
            szelesseg: 1920,
            magassag: 1080,
            maximalizalt: true,
        });
        assert_eq!(
            valtozasok,
            vec![(KULCS_MAXIMALIZALT, TaroltErtek::Logikai(true))]
        );
    }

    #[test]
    fn zaras_utan_ujrainditaskor_a_hely_es_a_meret_visszaall() -> Result<(), String> {
        let gyorstar = mappa("kor")?;
        beallitas_tar::kiir(
            &gyorstar,
            &[
                (KULCS_X, TaroltErtek::Szoveg("60".to_owned())),
                (KULCS_Y, TaroltErtek::Szoveg("40".to_owned())),
                (KULCS_SZELESSEG, TaroltErtek::Szoveg("900".to_owned())),
                (KULCS_MAGASSAG, TaroltErtek::Szoveg("700".to_owned())),
                (KULCS_MAXIMALIZALT, TaroltErtek::Logikai(false)),
            ],
        )?;
        let (_ablak, app) = crate::ures_allapot::tesztek::probaablak()?;
        visszaallit(&app, &gyorstar);
        assert_eq!(app.window().position().x, 60);
        assert_eq!(app.window().position().y, 40);
        assert_eq!(app.window().size().width, 900);
        assert_eq!(app.window().size().height, 700);

        // a felhasználó áthelyezi és méretezi az ablakot, majd bezárja
        app.window().set_position(LogicalPosition::new(120.0, 90.0));
        app.window().set_size(LogicalSize::new(1100.0, 760.0));
        app.window().dispatch_event(WindowEvent::CloseRequested);
        let iro = BeallitasIro::indit(gyorstar.clone());
        ment(&app, Some(&iro));
        iro.kivar();
        drop(iro);

        drop(app);
        let uj_app = AppWindow::new().map_err(|hiba| hiba.to_string())?;
        visszaallit(&uj_app, &gyorstar);
        assert_eq!(uj_app.window().position().x, 120);
        assert_eq!(uj_app.window().position().y, 90);
        assert_eq!(uj_app.window().size().width, 1100);
        assert_eq!(uj_app.window().size().height, 760);
        assert!(!uj_app.window().is_maximized());
        let _ = std::fs::remove_dir_all(&gyorstar);
        Ok(())
    }
}
