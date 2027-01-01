//! Az Eszközök, Geocímke, Geocímkék törlése menüpont bekötése (#992).
//!
//! A PicasaPy menüútja (`PicasaToolsMenu.qml`, `MainDialogs.qml`
//! `clearGeotagConfirm`) mindig kérdez. A cél nézőben a nézett kép,
//! rácsban a kijelölés, üres célnál semmi sem történik. A törlés a
//! `.picasa.ini` `geotag` kulcsát veszi ki mappánként egy háttérszálas
//! írással, a képfájlnak csak a módosítási idejét frissíti, az EXIF helye megmarad, a mappa
//! újraolvasása kérésre indul. A „Ne kérdezze meg újra” jelölő a
//! `confirm/clearGeotag/remember` kulcson él, a PicasaPy szerint az
//! írás előtt mentődik, minden kérdés előtt háttérszálon frissen
//! olvasódik, a hiba a hibasávra kerül (`geoWriteFailed`).
use crate::felulet::racs_felulet::{FeluletiEsemeny, Ujraolvasas};
use crate::helyek_megerosites::{
    indit, ElnyomottKerdesek, HelyMuvelet, InditasDontes, KepHely, Nyelv, Teendo,
};
use crate::mappalista_nezet::TaroltErtek;
use crate::racsmodell::Allapot;
use crate::{naplo, AppWindow, FigyelmeztetoAllapot, HibasavAllapot};
use slint::{ComponentHandle, ModelRc, Timer, TimerMode, VecModel};
use std::sync::mpsc::{self, Receiver, Sender};
use std::{
    cell::RefCell,
    path::{Path, PathBuf},
    rc::Rc,
    time::Duration,
};
/// A `FigyelmeztetoAllapot.ablak` értéke a geocímke-törlés kérdésénél.
const ABLAK: i32 = 6;
/// A „Ne kérdezze meg újra” tárolt kulcsa (`ConfirmDialog` `ask`).
const KULCS: &str = "confirm/clearGeotag/remember";
/// A háttérszál üzenete a felületnek.
enum Uzenet {
    /// A kérdés célképei és a frissen olvasott jelölő állása.
    Kerdes(Vec<PathBuf>, bool),
    /// A törlés kész, a szöveg a hibasávra való hiba, ha volt.
    Kesz(Option<String>),
}
/// A kezelő belső állapota a felület szálán.
#[derive(Default)]
struct Belso {
    /// A kérdés megnyitásakor rögzített célképek.
    fuggo: Vec<PathBuf>,
}
/// A bekötés őre: az időzítő és a háttérszálak, bezáráskor bevárva.
pub(crate) struct Orzo {
    _idozito: Timer,
    szalak: Rc<RefCell<Vec<std::thread::JoinHandle<()>>>>,
}
impl Drop for Orzo {
    fn drop(&mut self) {
        for szal in self.szalak.borrow_mut().drain(..) {
            if szal.join().is_err() {
                naplo("a geocímke-törlés szála elszállt");
            }
        }
    }
}
/// A menüpont célképei: nézőben a nézett kép, rácsban a kijelölés.
fn celkepek(app: &AppWindow, allapot: &Rc<RefCell<Allapot>>) -> Vec<PathBuf> {
    match allapot.try_borrow() {
        Ok(allapot) if app.get_nezo_nyitva() => allapot.nezo_celkep_ut().into_iter().collect(),
        Ok(allapot) => allapot.kijelolt_utak(),
        Err(_) => Vec::new(),
    }
}
/// A kérdés üzenete soronként.
fn sorok(uzenet: &str) -> ModelRc<slint::SharedString> {
    let sorok: Vec<slint::SharedString> = uzenet
        .lines()
        .flat_map(|bekezdes| {
            if bekezdes.is_empty() {
                vec![String::new()]
            } else {
                pr_render::szoveg_tordeles::sorokra(bekezdes, 12.0, 320.0)
            }
        })
        .map(Into::into)
        .collect();
    ModelRc::new(VecModel::from(sorok))
}
/// Egy mappa képeinek `geotag` kulcsát törli egyetlen ini-írással.
fn mappa_torlese(mappa: &Path, kepek: &[PathBuf]) -> Result<(), String> {
    let ini = mappa.join(".picasa.ini");
    // Írásvédett ini előellenőrzése nincs: a PicasaPy `save_document`
    // hívása sem kér ilyet, POSIX-on a csere felülírja, Windowson a
    // csere valódi hibát ad.
    let _sajat = crate::sajat_iras::SajatIras::kezd(&ini);
    let mut valtozott = Vec::new();
    pr_ini::iras::dokumentum_frissit(&ini, true, |regi| {
        // a módosítás ütközésnél újra lefut, a lista az utolsó futásé
        valtozott.clear();
        let mut uj = regi.clone();
        for ut in kepek {
            let nev = ut
                .file_name()
                .map(|nev| nev.to_string_lossy().into_owned())
                .unwrap_or_default();
            uj = uj.kulcs_torolve(&nev, "geotag")?;
            if regi.section(&nev).and_then(|s| s.get("geotag")).is_some() {
                valtozott.push(nev);
            }
        }
        Ok(uj)
    })
    .map(|_| ())
    .map_err(|hiba| {
        let szoveg = hiba.to_string();
        hiba.raw_os_error().map_or(szoveg.clone(), |kod| {
            crate::mentes_eredeti_felulet::os_reszlet(kod, &szoveg, &ini, cfg!(windows))
        })
    })?;
    // a futó Picasa csak a megérintett képet olvassa újra (PicasaPy `update_document`)
    crate::felulet::mappa_rendezes_felulet::kepeket_erint(mappa, &valtozott);
    Ok(())
}
/// A törlés háttérszálon: mappánként egy írás, a jelölő mentése.
fn torles(
    utak: &[PathBuf],
    gyorstar: &Path,
    jelolo: bool,
    felulet_ki: &Sender<FeluletiEsemeny>,
) -> Option<String> {
    let mut csoportok: Vec<(PathBuf, Vec<PathBuf>)> = Vec::new();
    for ut in utak {
        let Some(mappa) = ut.parent() else { continue };
        match csoportok.iter_mut().find(|(jelolt, _)| jelolt == mappa) {
            Some((_, kepek)) => kepek.push(ut.clone()),
            None => csoportok.push((mappa.to_path_buf(), vec![ut.clone()])),
        }
    }
    // A jelölő az írás előtt mentődik, hibától függetlenül, mint a
    // PicasaPy `ConfirmDialog` elfogadása.
    if jelolo {
        if let Err(hiba) =
            crate::beallitas_tar::kiir(gyorstar, &[(KULCS, TaroltErtek::Logikai(true))])
        {
            naplo(&format!("a geocímke-jelölő mentése nem sikerült: {hiba}"));
        }
    }
    for (mappa, kepek) in &csoportok {
        if let Err(hiba) = mappa_torlese(mappa, kepek) {
            return Some(hiba);
        }
        // A PicasaPy mappánként újraolvassa az indexet (`_sync_tree`).
        let _ = felulet_ki.send(FeluletiEsemeny::MappaUjraolvasas(
            mappa.clone(),
            Ujraolvasas::Figyelo,
        ));
    }
    None
}
/// A törlés indítása háttérszálon, az eredmény a csatornán jön vissza.
fn indit_torlest(
    utak: Vec<PathBuf>,
    gyorstar: PathBuf,
    jelolo: bool,
    felulet_ki: Sender<FeluletiEsemeny>,
    ki: &Sender<Uzenet>,
    szalak: &Rc<RefCell<Vec<std::thread::JoinHandle<()>>>>,
) {
    let ki = ki.clone();
    let szal = std::thread::spawn(move || {
        let hiba = torles(&utak, &gyorstar, jelolo, &felulet_ki);
        let _ = ki.send(Uzenet::Kesz(hiba));
    });
    szalak.borrow_mut().push(szal);
}
/// A menüpont és a megerősítő ablak bekötése a főablakba.
pub(crate) fn bekot(
    app: &AppWindow,
    allapot: &Rc<RefCell<Allapot>>,
    gyorstar: &Path,
    felulet_ki: Sender<FeluletiEsemeny>,
) -> Orzo {
    let belso = Rc::new(RefCell::new(Belso::default()));
    let szalak: Rc<RefCell<Vec<std::thread::JoinHandle<()>>>> = Rc::default();
    let (ki, be): (Sender<Uzenet>, Receiver<Uzenet>) = mpsc::channel();
    let gyenge = app.as_weak();
    let belso_idozito = Rc::clone(&belso);
    let (ki_idozito, szalak_idozito) = (ki.clone(), Rc::clone(&szalak));
    let (felulet_idozito, tar_idozito) = (felulet_ki.clone(), gyorstar.to_path_buf());
    let idozito = Timer::default();
    idozito.start(TimerMode::Repeated, Duration::from_millis(50), move || {
        while let Ok(uzenet) = be.try_recv() {
            match uzenet {
                Uzenet::Kerdes(utak, elnyomva) => {
                    let Some(app) = gyenge.upgrade() else {
                        continue;
                    };
                    // az olvasás közben nyílt másik figyelmeztetést nem írja felül, és a
                    // második kérés sem állítja vissza a nyitott kérdést
                    if app.global::<FigyelmeztetoAllapot>().get_ablak() != 0 {
                        continue;
                    }
                    let kepek: Vec<KepHely> =
                        (0..utak.len()).map(|sor| KepHely::uj(sor, false)).collect();
                    let elnyomottak = ElnyomottKerdesek {
                        clear_geotag: elnyomva,
                        ..ElnyomottKerdesek::default()
                    };
                    match indit(HelyMuvelet::MenuGeotagTorles, &kepek, &elnyomottak) {
                        InditasDontes::Azonnal(Teendo::GeotagTorles { .. }) => indit_torlest(
                            utak,
                            tar_idozito.clone(),
                            false,
                            felulet_idozito.clone(),
                            &ki_idozito,
                            &szalak_idozito,
                        ),
                        InditasDontes::MegerositesSzukseges(parbeszed) => {
                            belso_idozito.borrow_mut().fuggo = utak;
                            let ablak = app.global::<FigyelmeztetoAllapot>();
                            ablak.set_sorok(sorok(&parbeszed.uzenet(Nyelv::Magyar)));
                            ablak.set_fokusz(0);
                            ablak.set_kihagy(false);
                            ablak.set_ablak(ABLAK);
                        }
                        _ => {}
                    }
                }
                Uzenet::Kesz(Some(hiba)) => {
                    if let Some(app) = gyenge.upgrade() {
                        app.global::<HibasavAllapot>().set_szoveg(hiba.into());
                    }
                }
                Uzenet::Kesz(None) => {}
            }
        }
    });
    let ablak = app.global::<FigyelmeztetoAllapot>();
    let (gyenge, allapot) = (app.as_weak(), Rc::clone(allapot));
    let (ki_keres, szalak_keres) = (ki.clone(), Rc::clone(&szalak));
    let tar_keres = gyorstar.to_path_buf();
    ablak.on_geocimke_kerve(move || {
        let Some(app) = gyenge.upgrade() else { return };
        if app.global::<FigyelmeztetoAllapot>().get_ablak() == ABLAK {
            return;
        }
        let utak = celkepek(&app, &allapot);
        if utak.is_empty() {
            return;
        }
        // A jelölő minden kérdés előtt frissen olvasódik háttérszálon,
        // ahogy a PicasaPy `ConfirmDialog.qml` 115-116. sora teszi.
        let (ki, tar) = (ki_keres.clone(), tar_keres.clone());
        let olvaso = std::thread::spawn(move || {
            let elnyomva = crate::beallitas_tar::ertek(&tar, KULCS)
                .is_some_and(|ertek| matches!(ertek.trim(), "true" | "1"));
            let _ = ki.send(Uzenet::Kerdes(utak, elnyomva));
        });
        szalak_keres.borrow_mut().push(olvaso);
    });
    let (gyenge, belso_igen) = (app.as_weak(), Rc::clone(&belso));
    let (ki_igen, szalak_igen) = (ki, Rc::clone(&szalak));
    let tar_igen = gyorstar.to_path_buf();
    ablak.on_geocimke_igen(move || {
        let Some(app) = gyenge.upgrade() else { return };
        let jelolo = app.global::<FigyelmeztetoAllapot>().get_kihagy();
        let utak = std::mem::take(&mut belso_igen.borrow_mut().fuggo);
        if !utak.is_empty() {
            indit_torlest(
                utak,
                tar_igen.clone(),
                jelolo,
                felulet_ki.clone(),
                &ki_igen,
                &szalak_igen,
            );
        }
    });
    let belso_elvet = Rc::clone(&belso);
    ablak.on_geocimke_elvet(move || {
        belso_elvet.borrow_mut().fuggo.clear();
    });
    Orzo {
        _idozito: idozito,
        szalak,
    }
}
#[cfg(test)]
#[path = "geocimke_torles_tesztek.rs"]
mod tesztek;
