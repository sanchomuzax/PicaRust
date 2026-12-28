//! A kép helyi menüjének albumtagsága (#990): felvétel meglévő albumba és kivétel a
//! nyitott albumból, a PicasaPy útja szerint. Az írás háttérszálon,
//! mappánként egy ini fájl frissítésével történik.

use std::cell::RefCell;
use std::collections::BTreeMap;
use std::path::PathBuf;
use std::rc::Rc;
use std::sync::mpsc::Sender;

use slint::{ComponentHandle, Model};

use super::racs_felulet::FeluletiEsemeny;
use crate::beallitas_tar::{BeallitasIro, KULCS_ALBUM_KIVETEL_KIHAGYASA};
use crate::felulet_generalt::BeallitasokAllapot;
use crate::mappalista_nezet::TaroltErtek;
use crate::racsmodell::Allapot;
use crate::{naplo, AppWindow, HelyiMenuAllapot};

struct Bekotes {
    allapot: Rc<RefCell<Allapot>>,
    ki: Sender<FeluletiEsemeny>,
    iro: Option<Rc<BeallitasIro>>,
    varo: RefCell<Option<(Vec<PathBuf>, String)>>,
}

thread_local! {
    static BEKOTES: RefCell<Option<Bekotes>> = const { RefCell::new(None) };
}

pub(crate) fn bekot(
    app: &AppWindow,
    allapot: Rc<RefCell<Allapot>>,
    ki: Sender<FeluletiEsemeny>,
    iro: Option<Rc<BeallitasIro>>,
) {
    BEKOTES.with(|bekotes| {
        *bekotes.borrow_mut() = Some(Bekotes {
            allapot,
            ki,
            iro,
            varo: RefCell::new(None),
        })
    });
    let gyenge = app.as_weak();
    app.global::<HelyiMenuAllapot>()
        .on_album_kivetel_valasz(move |igen, kihagy| {
            let Some(app) = gyenge.upgrade() else { return };
            app.global::<HelyiMenuAllapot>()
                .set_album_kivetel_kerdes(false);
            let varo =
                BEKOTES.with(|b| b.borrow().as_ref().and_then(|b| b.varo.borrow_mut().take()));
            if igen {
                if let Some((utak, token)) = varo {
                    if kihagy {
                        ne_kerdezzen_tobbet(&app);
                    }
                    indit(utak, token, Vec::new(), false);
                }
            }
        });
}

/// A „Ne kérdezze meg újra” jelölő (PicasaPy `removeFromAlbum`): a beállítás azonnal él, és
/// a háttérben a beállításfájlba is bekerül.
fn ne_kerdezzen_tobbet(app: &AppWindow) {
    let beallitasok = app.global::<BeallitasokAllapot>();
    beallitasok.set_album_kivetel_kerdes_nelkul(true);
    beallitasok.set_p_album_kivetel_kerdes_nelkul(true);
    BEKOTES.with(|bekotes| {
        if let Some(iro) = bekotes.borrow().as_ref().and_then(|b| b.iro.as_ref()) {
            iro.ment(vec![(
                KULCS_ALBUM_KIVETEL_KIHAGYASA,
                TaroltErtek::Logikai(true),
            )]);
        }
    });
}

fn kijelolt_utak() -> Vec<PathBuf> {
    BEKOTES.with(|b| {
        b.borrow()
            .as_ref()
            .and_then(|b| b.allapot.try_borrow().ok().map(|a| a.kijelolt_utak()))
            .unwrap_or_default()
    })
}

/// A hozzáadás célképei: nézőben a látott kép, rácsban a kijelölés (PicasaPy `photoActionRows`).
fn celkepek(app: &AppWindow) -> Vec<PathBuf> {
    if !app.get_nezo_nyitva() {
        return kijelolt_utak();
    }
    BEKOTES.with(|b| {
        b.borrow()
            .as_ref()
            .and_then(|b| b.allapot.try_borrow().ok().map(|a| a.nezo_celkep_ut()))
            .flatten()
            .into_iter()
            .collect()
    })
}

pub(crate) fn hozzaad(app: &AppWindow, token: &str) {
    let nev = app
        .get_albumok()
        .iter()
        .find(|album| album.token == token)
        .map(|album| album.nev.to_string())
        .unwrap_or_default();
    if nev.is_empty() {
        return;
    }
    indit(
        celkepek(app),
        token.to_owned(),
        vec![("name".into(), nev)],
        true,
    );
}

pub(crate) fn kivesz(app: &AppWindow) {
    let token = app.get_aktiv_album().to_string();
    let utak = kijelolt_utak();
    if token.is_empty() || utak.is_empty() {
        return;
    }
    if app
        .global::<BeallitasokAllapot>()
        .get_album_kivetel_kerdes_nelkul()
    {
        indit(utak, token, Vec::new(), false);
        return;
    }
    let (szoveg, gomb) = if utak.len() == 1 {
        (
            "Biztosan eltávolítja a kijelölt képet a jelenlegi albumból?".to_owned(),
            "Kép eltávolítása",
        )
    } else {
        (
            format!(
                "Biztosan eltávolítja a kijelölt {} képet a jelenlegi albumból?",
                utak.len()
            ),
            "Képek eltávolítása",
        )
    };
    BEKOTES.with(|bekotes| {
        if let Some(bekotes) = &*bekotes.borrow() {
            *bekotes.varo.borrow_mut() = Some((utak, token));
        }
    });
    let helyi = app.global::<HelyiMenuAllapot>();
    helyi.set_album_kivetel_szoveg(szoveg.into());
    helyi.set_album_kivetel_gomb(gomb.into());
    helyi.set_album_kivetel_kerdes(true);
}

fn indit(utak: Vec<PathBuf>, token: String, mut adatok: Vec<(String, String)>, hozzaadas: bool) {
    if utak.is_empty() || token.is_empty() {
        return;
    }
    let mut mappak: BTreeMap<PathBuf, Vec<String>> = BTreeMap::new();
    for ut in &utak {
        if let (Some(mappa), Some(kep)) = (ut.parent(), ut.file_name().and_then(|n| n.to_str())) {
            mappak
                .entry(mappa.to_path_buf())
                .or_default()
                .push(kep.to_owned());
        }
    }
    BEKOTES.with(|bekotes| {
        let bekotes = bekotes.borrow();
        let Some(bekotes) = &*bekotes else { return };
        let ki = bekotes.ki.clone();
        std::thread::spawn(move || {
            if hozzaadas {
                for mappa in mappak.keys() {
                    let Ok(nyers) = std::fs::read(mappa.join(".picasa.ini")) else {
                        continue;
                    };
                    let Ok(dokumentum) = pr_ini::IniDocument::parse(&nyers) else {
                        continue;
                    };
                    for album in pr_ini::mezok::albums(&dokumentum).filter(|a| a.token == token) {
                        for (kulcs, ertek) in [
                            ("name", album.name),
                            ("date", album.date),
                            ("location", album.location),
                            ("description", album.description),
                        ] {
                            if let Some(ertek) = ertek.filter(|v| !v.trim().is_empty()) {
                                if !adatok.iter().any(|(k, _)| k == kulcs) {
                                    adatok.push((kulcs.into(), ertek.into()));
                                }
                            }
                        }
                    }
                }
            }
            let adatok: Vec<(&str, &str)> = adatok
                .iter()
                .map(|(k, v)| (k.as_str(), v.as_str()))
                .collect();
            for (mappa, kepek) in mappak {
                let ini = mappa.join(".picasa.ini");
                let eredmeny = pr_ini::iras::dokumentum_frissit(&ini, true, |dokumentum| {
                    let mut uj = dokumentum.clone();
                    for kep in &kepek {
                        uj = if hozzaadas {
                            uj.albumhoz_adva(kep, &token, &adatok)?
                        } else {
                            uj.albumbol_kiveve(kep, &token)?
                        };
                    }
                    Ok(uj)
                });
                match eredmeny {
                    Ok(_) => {
                        let _ = ki.send(FeluletiEsemeny::MappaUjraolvasas(mappa));
                    }
                    Err(hiba) => {
                        let uzenet = format!("Az albumtagság írása nem sikerült: {hiba}");
                        naplo(&uzenet);
                        let _ = ki.send(FeluletiEsemeny::MappaRendezesHiba(uzenet));
                    }
                }
            }
        });
    });
}

/// A kattintásos próba környezete: egy kép a mappában, egy meglévő album, bekötött kezelő.
#[cfg(test)]
pub(crate) fn proba_kornyezet(app: &AppWindow) -> Result<(PathBuf, PathBuf), String> {
    let alap = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../.tmp")
        .join(format!("pr-990-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&alap);
    std::fs::create_dir_all(&alap).map_err(|h| h.to_string())?;
    let ini = alap.join(".picasa.ini");
    std::fs::write(&ini, "[.album:alb-nyar]\nname=Nyár\ntoken=alb-nyar\ndate=2026\n[a.jpg]\nstar=yes\n[b.jpg]\nstar=yes\n")
        .map_err(|h| h.to_string())?;
    let mut allapot = Allapot::uj(4, std::sync::Arc::new(crate::feladat::Sorban::uj()));
    allapot.fotok = ["a.jpg", "b.jpg"]
        .into_iter()
        .map(|nev| crate::tipusok::Foto {
            ut: alap.join(nev),
            meret: 1,
            mtime_ns: 0,
        })
        .collect();
    allapot.kijeloles_frissit(&[0, 1]);
    let (ki, _be) = std::sync::mpsc::channel();
    bekot(app, Rc::new(RefCell::new(allapot)), ki, None);
    app.set_albumok(slint::ModelRc::new(slint::VecModel::from(vec![
        crate::AlbumElem {
            token: "alb-nyar".into(),
            nev: "Nyár".into(),
            db: 0,
            kulonleges: false,
            mutat_darab: true,
        },
    ])));
    Ok((alap, ini))
}

/// Vár, amíg az ini szövege a feltételt teljesíti, legfeljebb öt másodpercig.
#[cfg(test)]
pub(crate) fn ini_var(
    ini: &std::path::Path,
    feltetel: &dyn Fn(&str) -> bool,
) -> Result<String, String> {
    for _ in 0..100 {
        let szoveg = std::fs::read_to_string(ini).map_err(|h| h.to_string())?;
        if feltetel(&szoveg) {
            return Ok(szoveg);
        }
        std::thread::sleep(std::time::Duration::from_millis(50));
    }
    std::fs::read_to_string(ini).map_err(|h| h.to_string())
}
