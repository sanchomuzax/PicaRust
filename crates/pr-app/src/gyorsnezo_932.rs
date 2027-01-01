//! A fájlból indított gyorsnéző állapota és háttérben mentett vezérlői (#932).

use std::cell::RefCell;
use std::path::{Path, PathBuf};
use std::rc::Rc;
use std::sync::mpsc::{self, Sender};
use std::thread::JoinHandle;
use std::time::Duration;

use slint::{ComponentHandle, Timer, TimerMode};

use crate::racsmodell::{Allapot, RacsModell};
use crate::{AppWindow, GyorsNezoAllapot, HibasavAllapot};

/// A PicasaPy (és az eredeti Picasa) kulcsa a gyorsnéző teljes képernyős indulásához.
const KULCS_TELJES_KEPERNYOS_INDULAS: &str = "ViewerFullscreenStartup";
/// Ennyit vár a felület a háttérolvasásra, hogy az ablak a megjelenés előtt beálljon.
const BEALLITAS_HATARIDO: Duration = Duration::from_millis(500);

#[path = "gyorsnezo_932_teljes_kep.rs"]
mod teljes_kep;
#[cfg(test)]
pub(crate) use teljes_kep::horog;

enum Mentendo {
    Csillag { kep: PathBuf, csillagos: bool },
    Forgatas { kep: PathBuf, irany: i32 },
}

/// A háttéríró válasza a felület szálára.
enum Valasz {
    Forgatva { kep: PathBuf, negyedes: u8 },
    Sikertelen { muvelet: Mentendo, hiba: String },
}

pub(crate) struct Orzo {
    ki: Rc<RefCell<Option<Sender<Mentendo>>>>,
    szal: Option<JoinHandle<()>>,
    _idozito: Timer,
}

impl Drop for Orzo {
    fn drop(&mut self) {
        drop(self.ki.borrow_mut().take());
        if let Some(szal) = self.szal.take() {
            if szal.join().is_err() {
                crate::naplo("a gyorsnéző mentőszála hibával állt le");
            }
        }
    }
}

/// Igaz, ha a gyorsnéző teljes képernyőn indul. A beállításfájlt háttérszál olvassa.
pub(crate) fn teljes_kepernyos_indulas(gyorstar: &Path) -> bool {
    let (ki, be) = mpsc::channel();
    let gyorstar = gyorstar.to_path_buf();
    std::thread::spawn(move || {
        let ertek = crate::beallitas_tar::ertek(&gyorstar, KULCS_TELJES_KEPERNYOS_INDULAS);
        let _ = ki.send(teljes_kepernyos_ertek(ertek.as_deref()));
    });
    be.recv_timeout(BEALLITAS_HATARIDO).unwrap_or(true)
}

/// Csak a kikapcsolt érték indít ablakban, a hiányzó kulcs is teljes képernyő (PicasaPy
/// `coerce_viewer_fullscreen_startup`).
fn teljes_kepernyos_ertek(ertek: Option<&str>) -> bool {
    !ertek.is_some_and(|ertek| {
        ["0", "false", "no", "off", ""]
            .iter()
            .any(|kikapcsolt| ertek.trim().eq_ignore_ascii_case(kikapcsolt))
    })
}

/// A képcserénél frissíti a gyorsnéző gombjait is, a PicasaPy mappahatáros lapozása szerint.
pub(crate) fn kep_megnyitva(app: &AppWindow, allapot: &RefCell<Allapot>) {
    let allapot = allapot.borrow();
    let Some(id) = allapot.nezo_horgony() else {
        return;
    };
    let Some(foto) = allapot.fotok.get(id) else {
        return;
    };
    let gyorskep = app.global::<GyorsNezoAllapot>();
    lapozogombok_beallit(&gyorskep, &allapot);
    gyorskep.set_csillagos(allapot.csillag_e(&foto.ut));
    gyorskep.set_forgatas_helyi(false);
    gyorskep.set_nagyitas(0.0);
    gyorskep.set_fajl_szel(0);
    gyorskep.set_fajl_mag(0);
}

fn lapozogombok_beallit(gyorskep: &GyorsNezoAllapot, allapot: &Allapot) {
    gyorskep.set_elozo_van(allapot.nezo_szomszed(-1).is_some());
    gyorskep.set_kovetkezo_van(allapot.nezo_szomszed(1).is_some());
}

/// A képlista változása (törlés, beolvasás) után a nagy kép maradhat, a szomszédai mégis mások.
pub(crate) fn lapozogombok_frissit(app: &AppWindow, allapot: &RefCell<Allapot>) {
    lapozogombok_beallit(&app.global::<GyorsNezoAllapot>(), &allapot.borrow());
}

/// Beköti a csillagot és a forgatást; a `.picasa.ini`-t egyetlen háttéríró kezeli.
pub(crate) fn bekot(
    app: &AppWindow,
    allapot: &Rc<RefCell<Allapot>>,
    modell: &Rc<RacsModell>,
) -> Orzo {
    let (ki, be) = mpsc::channel();
    let ki = Rc::new(RefCell::new(Some(ki)));
    let (valasz_ki, valasz_be) = mpsc::channel();
    let szal = std::thread::spawn(move || {
        for muvelet in be {
            match mentes(&muvelet) {
                Ok(Some((kep, negyedes))) => {
                    let _ = valasz_ki.send(Valasz::Forgatva { kep, negyedes });
                }
                Ok(None) => {}
                Err(hiba) => {
                    crate::naplo(&format!("gyorsnéző mentési hiba: {hiba}"));
                    let _ = valasz_ki.send(Valasz::Sikertelen { muvelet, hiba });
                }
            }
        }
    });

    let csillag_allapot = Rc::clone(allapot);
    let valasz_modell = Rc::clone(modell);
    let modell = Rc::clone(modell);
    let (csillag_ki, gyenge) = (Rc::clone(&ki), app.as_weak());
    app.global::<GyorsNezoAllapot>()
        .on_csillag_kattintas(move || {
            let Some((kep, csillagos)) = csillagot_valt(&csillag_allapot) else {
                return;
            };
            modell.ujraepit();
            if let Some(app) = gyenge.upgrade() {
                app.global::<GyorsNezoAllapot>().set_csillagos(csillagos);
            }
            if let Some(ki) = csillag_ki.borrow().as_ref() {
                let _ = ki.send(Mentendo::Csillag { kep, csillagos });
            }
        });

    let forgatas_allapot = Rc::clone(allapot);
    let forgatas_keres = Rc::clone(&ki);
    let gyenge = app.as_weak();
    app.global::<GyorsNezoAllapot>().on_forgatas(move |irany| {
        let Some(app) = gyenge.upgrade() else { return };
        let Some((kep, video)) = nezo_adat(&forgatas_allapot) else {
            return;
        };
        if video {
            return;
        }
        app.global::<GyorsNezoAllapot>().set_forgatas_helyi(true);
        if let Some(ki) = forgatas_keres.borrow().as_ref() {
            let _ = ki.send(Mentendo::Forgatas { kep, irany });
        }
    });

    let allapot = Rc::clone(allapot);
    let gyenge = app.as_weak();
    let valaszok = Rc::new(RefCell::new(valasz_be));
    let mut teljes = teljes_kep::TeljesKep::default();
    let idozito = Timer::default();
    idozito.start(TimerMode::Repeated, Duration::from_millis(20), move || {
        let Some(app) = gyenge.upgrade() else { return };
        teljes.utem(&app, &allapot);
        let Ok(valaszok) = valaszok.try_borrow() else {
            return;
        };
        while let Ok(valasz) = valaszok.try_recv() {
            valaszt_alkalmaz(&app, &allapot, &valasz_modell, valasz);
        }
    });
    Orzo {
        ki,
        szal: Some(szal),
        _idozito: idozito,
    }
}

/// A felület a háttéríró válasza szerint: új forgatás, vagy hiba és a lemez szerinti állapot.
fn valaszt_alkalmaz(
    app: &AppWindow,
    allapot: &RefCell<Allapot>,
    modell: &RacsModell,
    valasz: Valasz,
) {
    let gyorskep = app.global::<GyorsNezoAllapot>();
    let (muvelet, hiba) = match valasz {
        Valasz::Forgatva { kep, negyedes } => {
            if gyorskep.get_aktiv() && nezo_ut(allapot).as_ref() == Some(&kep) {
                app.set_nezo_forgatas(i32::from(negyedes));
            }
            return;
        }
        Valasz::Sikertelen { muvelet, hiba } => (muvelet, hiba),
    };
    let uzenet = match muvelet {
        Mentendo::Forgatas { kep, .. } => {
            // a nézet újra a lemez szerinti állást követi
            if nezo_ut(allapot).as_ref() == Some(&kep) {
                gyorskep.set_forgatas_helyi(false);
            }
            format!("A forgatás nem menthető: {hiba}")
        }
        Mentendo::Csillag { kep, csillagos } => {
            // a csillag visszaáll, ha azóta nem váltották újra
            if allapot.borrow().csillag_e(&kep) == csillagos {
                allapot.borrow_mut().csillag_kapcsol(&kep);
                modell.ujraepit();
                if nezo_ut(allapot).as_ref() == Some(&kep) {
                    gyorskep.set_csillagos(!csillagos);
                }
            }
            format!("A csillag nem menthető: {hiba}")
        }
    };
    app.global::<HibasavAllapot>().set_szoveg(uzenet.into());
}

fn csillagot_valt(allapot: &RefCell<Allapot>) -> Option<(PathBuf, bool)> {
    let mut allapot = allapot.borrow_mut();
    let id = allapot.nezo_horgony()?;
    let kep = allapot.fotok.get(id)?.ut.clone();
    let csillagos = !allapot.csillag_e(&kep);
    allapot.csillag_kapcsol(&kep);
    Some((kep, csillagos))
}

fn nezo_ut(allapot: &RefCell<Allapot>) -> Option<PathBuf> {
    nezo_adat(allapot).map(|(ut, _)| ut)
}

fn nezo_adat(allapot: &RefCell<Allapot>) -> Option<(PathBuf, bool)> {
    let allapot = allapot.borrow();
    let id = allapot.nezo_horgony()?;
    allapot.fotok.get(id).map(|foto| {
        (
            foto.ut.clone(),
            pr_scan::fajltipusok::media_fajta(&foto.ut) == Some(pr_scan::fajltipusok::Fajta::Video),
        )
    })
}

fn mentes(muvelet: &Mentendo) -> Result<Option<(PathBuf, u8)>, String> {
    if let Mentendo::Forgatas { kep, irany } = muvelet {
        if pr_scan::fajltipusok::media_fajta(kep) == Some(pr_scan::fajltipusok::Fajta::Video) {
            return Ok(None);
        }
        let jelenlegi = crate::belyeg_szerkesztes::Szerkesztesek::uj()
            .olvas(kep)
            .forgatas();
        let negyedes = (i32::from(jelenlegi) + irany).rem_euclid(4) as u8;
        forgatas_mentese(kep, negyedes)?;
        return Ok(Some((kep.clone(), negyedes)));
    }
    let Mentendo::Csillag { kep, csillagos } = muvelet else {
        return Err("ismeretlen gyorsnéző mentési művelet".into());
    };
    let ertek = csillagos.then(|| "yes".to_owned());
    let mappa = kep
        .parent()
        .ok_or_else(|| "a képnek nincs szülőmappája".to_string())?;
    let nev = kep
        .file_name()
        .map(|nev| nev.to_string_lossy().into_owned())
        .ok_or_else(|| "a képnek nincs fájlneve".to_string())?;
    pr_ini::iras::dokumentum_frissit(&mappa.join(".picasa.ini"), true, |dokumentum| {
        match ertek.as_deref() {
            Some(ertek) => dokumentum.ertek_beallitva(&nev, "star", ertek),
            None => dokumentum.kulcs_torolve_szakaszt_megtartva(&nev, "star"),
        }
    })
    .map(|_| None)
    .map_err(|hiba| hiba.to_string())
}

fn forgatas_mentese(kep: &Path, negyedes: u8) -> Result<(), String> {
    let backuphash = crate::szerkeszto::aktualis_backuphash().map_err(|hiba| hiba.to_string())?;
    let mappa = kep
        .parent()
        .ok_or_else(|| "a képnek nincs szülőmappája".to_string())?;
    let nev = kep
        .file_name()
        .map(|nev| nev.to_string_lossy().into_owned())
        .ok_or_else(|| "a képnek nincs fájlneve".to_string())?;
    pr_ini::iras::dokumentum_frissit(&mappa.join(".picasa.ini"), true, |dokumentum| {
        dokumentum
            .ertek_beallitva(&nev, "rotate", &format!("rotate({negyedes})"))?
            .ertek_beallitva(&nev, "backuphash", &backuphash)
    })
    .map(|_| ())
    .map_err(|hiba| hiba.to_string())
}

#[cfg(test)]
mod tesztek {
    use super::*;

    #[test]
    fn a_teljes_kepernyos_indulast_csak_a_kikapcsolt_ertek_tiltja() {
        for ertek in ["0", "false", " No ", "OFF", ""] {
            assert!(!teljes_kepernyos_ertek(Some(ertek)), "{ertek:?}");
        }
        for ertek in [None, Some("1"), Some("true"), Some("yes"), Some("talan")] {
            assert!(teljes_kepernyos_ertek(ertek), "{ertek:?}");
        }
    }

    #[test]
    fn a_video_gyorsnezo_forgatasa_nem_ir_ini_sort() -> Result<(), String> {
        let alap = crate::kepernyokep::racs_tesztek::TesztMappa::uj("932-video-forgatas")?;
        let video = alap.0.join("klip.mp4");
        std::fs::write(&video, b"tesztvideo").map_err(|hiba| hiba.to_string())?;

        mentes(&Mentendo::Forgatas {
            kep: video.clone(),
            irany: 1,
        })?;
        let mappa = video
            .parent()
            .ok_or_else(|| "a videónak nincs szülőmappája".to_string())?;
        assert!(!mappa.join(".picasa.ini").exists());
        Ok(())
    }

    #[test]
    fn a_csillag_levetele_ures_kepszakaszt_hagy() -> Result<(), String> {
        let alap = crate::kepernyokep::racs_tesztek::TesztMappa::uj("1026-csillag")?;
        let kep = alap.0.join("7.jpg");
        std::fs::write(&kep, b"tesztkep").map_err(|hiba| hiba.to_string())?;
        std::fs::write(alap.0.join(".picasa.ini"), b"[7.jpg]\r\nstar=yes\r\n")
            .map_err(|hiba| hiba.to_string())?;

        mentes(&Mentendo::Csillag {
            kep,
            csillagos: false,
        })?;

        let bajtok = std::fs::read(alap.0.join(".picasa.ini")).map_err(|hiba| hiba.to_string())?;
        assert_eq!(bajtok, b"[7.jpg]\r\n");
        Ok(())
    }
}
