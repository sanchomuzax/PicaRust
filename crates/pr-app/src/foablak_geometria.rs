//! A főablak helyének és méretének mentése és visszaállítása (#1014).
//!
//! A PicasaPy záráskor a beállításokba írja a geometriát, induláskor pedig
//! visszaállítja. Nagyra nyitott vagy teljes képernyős zárásnál csak a jelző
//! íródik, a korábbi normál geometria megmarad. A mentett hely és méret az
//! asztal szerint igazodik, hogy lecsatolt kijelző után se maradjon az ablak a
//! képernyőn kívül. A beállításfájl olvasása háttérszálon fut, az alkalmazás
//! a felület szálán történik.

use std::path::Path;
use std::rc::Rc;
use std::sync::mpsc;
use std::time::Duration;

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
/// Ennyi képpontnyi ablaknak kell az asztalon belül maradnia, hogy a címsor
/// egérrel megfogható legyen, ahogy a PicasaPyban is.
const LATHATO_SAV: i32 = 48;
/// Az ablak legkisebb mérete: szélesség és magasság.
const LEGKISEBB_ABLAK: (i32, i32) = (400, 300);
/// A rendelkezésre álló asztal határa: hely és méret. A Slint felülete nem
/// adja meg a virtuális asztal méretét, ezért ez bőkezű határ több kijelzőre
/// is, de a képernyőn messze kívül eső mentett helyet az asztal szélére húzza.
const ASZTAL: (i32, i32, i32, i32) = (0, 0, 7680, 4320);

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct Geometria {
    x: i32,
    y: i32,
    szelesseg: i32,
    magassag: i32,
}

impl Geometria {
    fn ertelmes(self) -> bool {
        (LEGKISEBB_MERET..=LEGNAGYOBB_MERET).contains(&self.szelesseg)
            && (LEGKISEBB_MERET..=LEGNAGYOBB_MERET).contains(&self.magassag)
            && (-LEGNAGYOBB_HELY..=LEGNAGYOBB_HELY).contains(&self.x)
            && (-LEGNAGYOBB_HELY..=LEGNAGYOBB_HELY).contains(&self.y)
    }
}

/// A mentett állapot: a geometria és a nagyra nyitott jelző egymástól
/// függetlenül áll vissza, ahogy a PicasaPyban is.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct Mentett {
    geometria: Option<Geometria>,
    maximalizalt: bool,
}

fn ertelmez(tartalom: &str) -> Mentett {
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
    let geometria = match (szam(0), szam(1), szam(2), szam(3)) {
        (Some(x), Some(y), Some(szelesseg), Some(magassag)) => {
            let geometria = Geometria {
                x,
                y,
                szelesseg,
                magassag,
            };
            geometria.ertelmes().then_some(geometria)
        }
        _ => None,
    };
    Mentett {
        geometria,
        maximalizalt: matches!(ertekek[4], Some("true")),
    }
}

/// A mentett geometria igazítása a rendelkezésre álló asztal szerint, a PicasaPy
/// lépései szerint: a méret az asztal méretére vágva, de a
/// legkisebb ablakméret alá soha, utána a hely úgy igazítva, hogy fogható
/// sáv maradjon az asztalon, a címsor pedig ne kerüljön az asztal fölé.
fn asztal_szerint_igazit(geometria: Geometria, asztal: (i32, i32, i32, i32)) -> Option<Geometria> {
    let (asztal_x, asztal_y, asztal_szelesseg, asztal_magassag) = asztal;
    if asztal_szelesseg <= 0
        || asztal_magassag <= 0
        || geometria.szelesseg < LEGKISEBB_MERET
        || geometria.magassag < LEGKISEBB_MERET
    {
        return None;
    }
    let szelesseg = geometria
        .szelesseg
        .min(asztal_szelesseg)
        .max(LEGKISEBB_ABLAK.0);
    let magassag = geometria
        .magassag
        .min(asztal_magassag)
        .max(LEGKISEBB_ABLAK.1);
    let x = geometria
        .x
        .min(asztal_x + asztal_szelesseg - LATHATO_SAV)
        .max(asztal_x + LATHATO_SAV - szelesseg);
    let y = geometria
        .y
        .min(asztal_y + asztal_magassag - LATHATO_SAV)
        .max(asztal_y);
    Some(Geometria {
        x,
        y,
        szelesseg,
        magassag,
    })
}

/// A mentett állapot alkalmazása az ablakra, a felület szálán. A nagyra
/// nyitott jelző geometria nélkül is visszaáll, például az első zárás után,
/// ha az ablak nagyra nyitva záródott.
fn alkalmaz(app: &AppWindow, mentett: Mentett) {
    let ablak = app.window();
    if let Some(geometria) = mentett
        .geometria
        .and_then(|geometria| asztal_szerint_igazit(geometria, ASZTAL))
    {
        ablak.set_position(LogicalPosition::new(geometria.x as f32, geometria.y as f32));
        ablak.set_size(LogicalSize::new(
            geometria.szelesseg as f32,
            geometria.magassag as f32,
        ));
    }
    if mentett.maximalizalt {
        ablak.set_maximized(true);
    }
}

/// A beállításfájl olvasása és értelmezése. Csak háttérszálon futhat, a
/// felület szála lemezműveletet nem végez.
fn olvas(gyorstar: &Path) -> Mentett {
    match std::fs::read_to_string(gyorstar.join(BEALLITAS_FAJL)) {
        Ok(tartalom) => ertelmez(&tartalom),
        Err(_) => Mentett {
            geometria: None,
            maximalizalt: false,
        },
    }
}

/// Induláskor visszaállítja a mentett helyet, méretet és nagyra nyitott
/// állapotot. Az olvasás háttérszálon fut, az eredményt az időzítő alkalmazza
/// a felület szálán, majd megáll. A hívó tartja életben az időzítőt.
/// Hiányzó vagy hibás mentésnél az alapértelmezett geometria marad.
pub(crate) fn visszaallit(app: &AppWindow, gyorstar: &Path) -> Rc<slint::Timer> {
    let (ki, be) = mpsc::channel();
    let gyorstar = gyorstar.to_path_buf();
    std::thread::spawn(move || {
        let _ = ki.send(olvas(&gyorstar));
    });
    let gyenge = app.as_weak();
    let idozito = Rc::new(slint::Timer::default());
    let sajat = Rc::clone(&idozito);
    idozito.start(
        slint::TimerMode::Repeated,
        Duration::from_millis(10),
        move || match be.try_recv() {
            Ok(mentett) => {
                sajat.stop();
                if let Some(app) = gyenge.upgrade() {
                    alkalmaz(&app, mentett);
                }
            }
            Err(mpsc::TryRecvError::Empty) => {}
            Err(mpsc::TryRecvError::Disconnected) => sajat.stop(),
        },
    );
    idozito
}

fn mentendo(geometria: Geometria, maximalizalt: bool) -> Vec<(&'static str, TaroltErtek)> {
    let mut valtozasok = vec![(KULCS_MAXIMALIZALT, TaroltErtek::Logikai(maximalizalt))];
    if !maximalizalt && geometria.ertelmes() {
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
    iro.ment(mentendo(
        Geometria {
            x: hely.x.round() as i32,
            y: hely.y.round() as i32,
            szelesseg: meret.width.round() as i32,
            magassag: meret.height.round() as i32,
        },
        ablak.is_maximized() || ablak.is_fullscreen(),
    ));
}

#[cfg(test)]
mod tesztek {
    use super::*;
    use crate::beallitas_tar;
    use slint::platform::WindowEvent;
    use std::time::Instant;

    fn mappa(nev: &str) -> Result<std::path::PathBuf, String> {
        let ut = std::env::temp_dir().join(format!("picarust-1014-{nev}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&ut);
        std::fs::create_dir_all(&ut).map_err(|hiba| hiba.to_string())?;
        Ok(ut)
    }

    /// Az időzítőt lépteti, amíg a feltétel nem teljesül vagy a határidő le
    /// nem jár. A háttérszál eredménye csak így ér a felületre.
    fn varj(feltetel: impl Fn() -> bool) {
        let hatarido = Instant::now() + crate::ures_allapot::tesztek::HATTERVARAS_FELSO_KORLAT;
        while !feltetel() && Instant::now() < hatarido {
            std::thread::sleep(Duration::from_millis(5));
            slint::platform::update_timers_and_animations();
        }
        assert!(feltetel(), "a feltétel a határidőn belül nem teljesült");
    }

    #[test]
    fn hibas_vagy_torpe_mentes_nem_all_vissza() {
        assert_eq!(
            ertelmez("window/x=nem-szam\nwindow/y=10\nwindow/width=900\nwindow/height=700\n")
                .geometria,
            None
        );
        assert_eq!(
            ertelmez("window/x=0\nwindow/y=0\nwindow/width=50\nwindow/height=40\n").geometria,
            None
        );
        assert_eq!(
            ertelmez(""),
            Mentett {
                geometria: None,
                maximalizalt: false
            }
        );
    }

    #[test]
    fn maximalizalt_zaraskor_a_normal_geometria_megmarad() {
        let valtozasok = mentendo(
            Geometria {
                x: 0,
                y: 0,
                szelesseg: 1920,
                magassag: 1080,
            },
            true,
        );
        assert_eq!(
            valtozasok,
            vec![(KULCS_MAXIMALIZALT, TaroltErtek::Logikai(true))]
        );
    }

    #[test]
    fn kepernyon_kivuli_hely_az_asztal_szelere_huzodik() {
        let asztal = (0, 0, 1920, 1080);
        // lecsatolt kijelzőre mentett hely: fogható sáv marad az asztalon
        assert_eq!(
            asztal_szerint_igazit(
                Geometria {
                    x: 30000,
                    y: 40,
                    szelesseg: 900,
                    magassag: 700,
                },
                asztal,
            ),
            Some(Geometria {
                x: 1920 - LATHATO_SAV,
                y: 40,
                szelesseg: 900,
                magassag: 700,
            })
        );
        // a címsor nem kerül az asztal fölé, balra is marad fogható sáv
        assert_eq!(
            asztal_szerint_igazit(
                Geometria {
                    x: -5000,
                    y: -500,
                    szelesseg: 900,
                    magassag: 700,
                },
                asztal,
            ),
            Some(Geometria {
                x: LATHATO_SAV - 900,
                y: 0,
                szelesseg: 900,
                magassag: 700,
            })
        );
        // a túl nagy mentett méret az asztal méretére vágódik
        assert_eq!(
            asztal_szerint_igazit(
                Geometria {
                    x: 0,
                    y: 0,
                    szelesseg: 5000,
                    magassag: 4000,
                },
                asztal,
            ),
            Some(Geometria {
                x: 0,
                y: 0,
                szelesseg: 1920,
                magassag: 1080,
            })
        );
        // az asztalon lévő mentés változatlan marad
        assert_eq!(
            asztal_szerint_igazit(
                Geometria {
                    x: 60,
                    y: 40,
                    szelesseg: 900,
                    magassag: 700,
                },
                asztal,
            ),
            Some(Geometria {
                x: 60,
                y: 40,
                szelesseg: 900,
                magassag: 700,
            })
        );
    }

    #[test]
    fn geometria_nelkul_is_visszaall_a_maximalizalt_jelzo() {
        // az első zárás nagyra nyitva történt, geometria sosem íródott
        let gyorstar = mappa("csak-jelzo");
        assert!(gyorstar.is_ok(), "a próba mappa nem jött létre");
        let Some(gyorstar) = gyorstar.ok() else {
            return;
        };
        assert!(
            beallitas_tar::kiir(
                &gyorstar,
                &[(KULCS_MAXIMALIZALT, TaroltErtek::Logikai(true))],
            )
            .is_ok(),
            "a próba beállítás nem íródott ki"
        );
        let par = crate::ures_allapot::tesztek::probaablak();
        assert!(par.is_ok(), "a próbaablak nem indult");
        let Some((_ablak, app)) = par.ok() else {
            return;
        };
        assert!(!app.window().is_maximized());
        let _idozito = visszaallit(&app, &gyorstar);
        varj(|| app.window().is_maximized());
        let _ = std::fs::remove_dir_all(&gyorstar);
    }

    #[test]
    fn a_beallitas_olvasasa_hatterszalon_fut() {
        let gyorstar = mappa("hatterszal");
        assert!(gyorstar.is_ok(), "a próba mappa nem jött létre");
        let Some(gyorstar) = gyorstar.ok() else {
            return;
        };
        assert!(
            beallitas_tar::kiir(
                &gyorstar,
                &[
                    (KULCS_X, TaroltErtek::Szoveg("60".to_owned())),
                    (KULCS_Y, TaroltErtek::Szoveg("40".to_owned())),
                    (KULCS_SZELESSEG, TaroltErtek::Szoveg("900".to_owned())),
                    (KULCS_MAGASSAG, TaroltErtek::Szoveg("700".to_owned())),
                    (KULCS_MAXIMALIZALT, TaroltErtek::Logikai(false)),
                ],
            )
            .is_ok(),
            "a próba beállítás nem íródott ki"
        );
        let par = crate::ures_allapot::tesztek::probaablak();
        assert!(par.is_ok(), "a próbaablak nem indult");
        let Some((_ablak, app)) = par.ok() else {
            return;
        };
        let _idozito = visszaallit(&app, &gyorstar);
        // az alkalmazás csak az időzítő ütemében történik, a hívás maga nem
        // olvas és nem állít: a hely az ütem előtt még az alapértelmezett
        assert_ne!(app.window().position().x, 60);
        varj(|| app.window().position().x == 60 && app.window().position().y == 40);
        assert_eq!(app.window().size().width, 900);
        assert_eq!(app.window().size().height, 700);
        let _ = std::fs::remove_dir_all(&gyorstar);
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
        let _idozito = visszaallit(&app, &gyorstar);
        varj(|| app.window().position().x == 60);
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
        let _uj_idozito = visszaallit(&uj_app, &gyorstar);
        varj(|| uj_app.window().position().x == 120);
        assert_eq!(uj_app.window().position().y, 90);
        assert_eq!(uj_app.window().size().width, 1100);
        assert_eq!(uj_app.window().size().height, 760);
        assert!(!uj_app.window().is_maximized());
        let _ = std::fs::remove_dir_all(&gyorstar);
        Ok(())
    }
}
