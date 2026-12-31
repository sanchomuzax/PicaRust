//! A Képernyővédő ablaka (#996), a PicasaPy `ScreensaverDialog.qml` és
//! `screensaver_controller.py` szerint: az ablak és a mentés szelete.
//! Megnyitja az Eszközök menü tétele, nézőben szürke. A forráslista az
//! indexből, háttérszálon, csak olvasva frissül minden nyitáskor.
//! Minden változás azonnal mentődik a `screensaver/` kulcsokkal.
//! A hozzáadás menüből, az előnézet és a tétlen indítás a következő szelet.

use std::cell::{Cell, RefCell};
use std::path::{Path, PathBuf};
use std::rc::Rc;
use std::sync::mpsc;
use std::time::Duration;

use slint::{ComponentHandle, Model, ModelRc, Timer, TimerMode, VecModel};

use crate::beallitas_tar::{self, BeallitasIro};
use crate::felulet_generalt::{KepernyovedoAllapot, KepernyovedoForras};
use crate::mappalista_nezet::TaroltErtek;
use crate::AppWindow;

pub(crate) const KULCS_FORRASOK: &str = "screensaver/sources";
pub(crate) const KULCS_KEPEK: &str = "screensaver/photoPaths";
pub(crate) const KULCS_HATAS: &str = "screensaver/effect";
pub(crate) const KULCS_MASODPERC: &str = "screensaver/seconds";
pub(crate) const KULCS_FELIRAT: &str = "screensaver/showCaptions";
pub(crate) const KULCS_TETLEN: &str = "screensaver/idleMinutes";
/// A hatások kulcsai a PicasaPy sorrendjében; a feliratok a felületen állnak.
const HATASOK: [&str; 5] = [
    "cut",
    "dissolve",
    "dissolveblack",
    "dissolvewhite",
    "kenburns",
];
const KIJELOLT_FORRAS: &str = "photos:selected";

/// A tárolt értékek; a források esetén a hiányzó kulcs az alap értéket jelenti.
#[derive(Clone)]
struct Tarolt {
    forrasok: Option<Vec<String>>,
    kepek: Vec<String>,
    hatas: String,
    masodperc: i32,
    felirat: bool,
    tetlen: i32,
}

impl Default for Tarolt {
    fn default() -> Self {
        Self {
            forrasok: None,
            kepek: Vec::new(),
            hatas: "dissolve".to_owned(),
            masodperc: 3,
            felirat: true,
            tetlen: 10,
        }
    }
}

/// Egy indexből olvasott mappa forrás; `gyoker` igaz, ha maga a figyelt gyökér.
#[derive(Clone)]
struct MappaForras {
    kulcs: String,
    nev: String,
    db: i32,
    gyoker: bool,
}

pub(crate) fn lista_kodol(elemek: &[String]) -> String {
    elemek
        .iter()
        .map(|elem| {
            elem.replace('%', "%25")
                .replace(' ', "%20")
                .replace(';', "%3B")
                .replace('\n', "%0A")
                .replace('\r', "%0D")
        })
        .collect::<Vec<_>>()
        .join(";")
}
pub(crate) fn lista_dekodol(ertek: &str) -> Vec<String> {
    ertek
        .split(';')
        .filter(|elem| !elem.is_empty())
        .map(|elem| {
            elem.replace("%20", " ")
                .replace("%3B", ";")
                .replace("%0A", "\n")
                .replace("%0D", "\r")
                .replace("%25", "%")
        })
        .collect()
}
fn szam(ertek: Option<String>, alap: i32, also: i32, felso: i32) -> i32 {
    ertek
        .and_then(|ertek| ertek.trim().parse::<i32>().ok())
        .filter(|ertek| (also..=felso).contains(ertek))
        .unwrap_or(alap)
}

/// A beállításfájl értékeiből a tárolt állapot, a PicasaPy alapértékeivel.
fn taroltbol(ertekek: impl Fn(&str) -> Option<String>) -> Tarolt {
    Tarolt {
        forrasok: ertekek(KULCS_FORRASOK).map(|ertek| lista_dekodol(&ertek)),
        kepek: ertekek(KULCS_KEPEK)
            .map(|ertek| lista_dekodol(&ertek))
            .unwrap_or_default(),
        hatas: ertekek(KULCS_HATAS)
            .filter(|ertek| HATASOK.contains(&ertek.as_str()))
            .unwrap_or_else(|| "dissolve".to_owned()),
        masodperc: szam(ertekek(KULCS_MASODPERC), 3, 1, 30),
        felirat: ertekek(KULCS_FELIRAT).is_none_or(|ertek| matches!(ertek.trim(), "true" | "1")),
        tetlen: szam(ertekek(KULCS_TETLEN), 10, 1, 120),
    }
}

/// A mappa források az indexből, háttérszálon, csak olvasva, a PicasaPy
/// `sorted_folder_rows` dátum sorrendjében. A rejtett mappák és a képszám
/// a Rejtett képek kapcsoló szerint látszanak, az elérhetetlen kimarad.
/// Index hiba esetén naplósor készül és `None` jön: a régi lista megmarad.
fn mappa_forrasok(gyorstar: &Path, gyoker: &Path) -> Option<Vec<MappaForras>> {
    // A figyelt gyökerek tartaléka a fő gyökér, mint máshol is.
    let figyelt: Vec<PathBuf> = beallitas_tar::figyelt_gyokerek_beolvas(gyorstar, gyoker)
        .iter()
        .map(PathBuf::from)
        .collect();
    let rejtettek = beallitas_tar::ertek(gyorstar, beallitas_tar::KULCS_REJTETT_KEPEK)
        .is_some_and(|ertek| matches!(ertek.trim(), "true" | "1"));
    let sorok = pr_index::Index::megnyit_olvasasra(&gyorstar.join(crate::munkasok::INDEX_FAJL))
        .and_then(|index| index.mappa_rendezesi_sorok(rejtettek));
    let sorok = match sorok {
        Ok(sorok) => sorok,
        Err(hiba) => {
            crate::naplo(&format!("képernyővédő forráslista indexhiba: {hiba}"));
            return None;
        }
    };
    Some(
        pr_index::mappa_rendezes::rendezett_mappa_sorok(&sorok, "date", false)
            .into_iter()
            .filter(|sor| sor.kep_db > 0 && Path::new(&sor.ut).is_dir())
            .map(|sor| MappaForras {
                gyoker: figyelt.iter().any(|gyoker| gyoker == Path::new(&sor.ut)),
                kulcs: format!("folder:{}", sor.ut),
                nev: sor.nev,
                db: i32::try_from(sor.kep_db).unwrap_or(i32::MAX),
            })
            .collect(),
    )
}

struct Bekotes {
    iro: Option<Rc<BeallitasIro>>,
    gyorstar: Option<PathBuf>,
    gyoker: PathBuf,
    ki: mpsc::Sender<(u64, Tarolt, Option<Vec<MappaForras>>)>,
    nemzedek: Cell<u64>,
    modositott: Cell<bool>,
    album_jel: RefCell<String>,
    forras_kesz: Cell<bool>,
    /// A betöltött értékek és mappa források; betöltés előtt üres.
    tarolt: RefCell<Option<Tarolt>>,
    mappak: RefCell<Vec<MappaForras>>,
    /// A lista modellje megmarad, csak a tartalma cserélődik (`set_vec`),
    /// hogy a saját kattintásból indított frissítés ne akadjon össze (#905).
    modell: Rc<VecModel<KepernyovedoForras>>,
    _idozito: Timer,
}

thread_local! {
    static BEKOTES: RefCell<Option<Bekotes>> = const { RefCell::new(None) };
}

fn tarolt() -> Option<Tarolt> {
    BEKOTES.with(|b| b.borrow().as_ref().and_then(|b| b.tarolt.borrow().clone()))
}

fn ment(kulcs: &'static str, ertek: String) {
    BEKOTES.with(|b| {
        if let Some(iro) = b.borrow().as_ref().and_then(|b| b.iro.as_ref()) {
            iro.ment(vec![(kulcs, TaroltErtek::Szoveg(ertek))]);
        }
    });
}

fn modosit(muvelet: impl FnOnce(&mut Tarolt)) {
    BEKOTES.with(|b| {
        if let Some(bekotes) = b.borrow().as_ref() {
            if let Some(tarolt) = bekotes.tarolt.borrow_mut().as_mut() {
                muvelet(tarolt);
                bekotes.modositott.set(true);
            }
        }
    });
}

/// Olvasás háttérszálon minden nyitáskor. A válasz
/// sorszámot kap: a régi olvasás nem írja felül az új választ, és az olvasás
/// alatti módosítást sem.
pub(crate) fn frissites(app: &AppWindow) {
    let indit = BEKOTES.with(|b| {
        let bekotes = b.borrow();
        let bekotes = bekotes.as_ref()?;
        let nemzedek = bekotes.nemzedek.get() + 1;
        bekotes.nemzedek.set(nemzedek);
        bekotes.modositott.set(false);
        Some((
            nemzedek,
            bekotes.gyorstar.clone(),
            bekotes.gyoker.clone(),
            bekotes.ki.clone(),
            bekotes.iro.as_ref().map(|iro| iro.masolat()),
        ))
    });
    let Some((nemzedek, gyorstar, gyoker, ki, iro)) = indit else {
        return;
    };
    app.global::<KepernyovedoAllapot>().set_betoltes(true);
    match gyorstar {
        Some(gyorstar) => {
            std::thread::spawn(move || {
                if let Some(iro) = iro {
                    iro.varj_hataridovel(Duration::from_secs(5));
                }
                let tarolt = taroltbol(|kulcs| beallitas_tar::ertek(&gyorstar, kulcs));
                let _ = ki.send((nemzedek, tarolt, mappa_forrasok(&gyorstar, &gyoker)));
            });
        }
        None => {
            let _ = ki.send((nemzedek, Tarolt::default(), Some(Vec::new())));
        }
    }
}

/// A választható források: indexbeli mappák, albumok, a tárolt kijelölt képek.
fn forras_sorok(app: &AppWindow, tarolt: &Tarolt) -> Vec<KepernyovedoForras> {
    // Mentés nélkül a figyelt gyökér jelölt, híján az összes mappa.
    let van_gyoker = BEKOTES.with(|b| {
        b.borrow()
            .as_ref()
            .is_some_and(|bekotes| bekotes.mappak.borrow().iter().any(|mappa| mappa.gyoker))
    });
    let mut sorok: Vec<KepernyovedoForras> = BEKOTES.with(|b| {
        b.borrow()
            .as_ref()
            .map(|bekotes| {
                bekotes
                    .mappak
                    .borrow()
                    .iter()
                    .map(|mappa| KepernyovedoForras {
                        kivalasztva: tarolt
                            .forrasok
                            .as_ref()
                            .map_or(!van_gyoker || mappa.gyoker, |forrasok| {
                                forrasok.contains(&mappa.kulcs)
                            }),
                        kulcs: mappa.kulcs.clone().into(),
                        nev: mappa.nev.clone().into(),
                        db: mappa.db,
                    })
                    .collect()
            })
            .unwrap_or_default()
    });
    for album in app.get_albumok().iter() {
        let kulcs = format!("album:{}", album.token);
        // Csak felhasználói album kerülhet a források közé, beépített nem.
        if album.db > 0 && !album.token.is_empty() && !album.kulonleges {
            sorok.push(KepernyovedoForras {
                kivalasztva: tarolt
                    .forrasok
                    .as_ref()
                    .is_some_and(|forrasok| forrasok.contains(&kulcs)),
                kulcs: kulcs.into(),
                nev: album.nev,
                db: album.db,
            });
        }
    }
    if !tarolt.kepek.is_empty() {
        sorok.push(KepernyovedoForras {
            kivalasztva: tarolt
                .forrasok
                .as_ref()
                .is_some_and(|forrasok| forrasok.iter().any(|kulcs| kulcs == KIJELOLT_FORRAS)),
            kulcs: KIJELOLT_FORRAS.into(),
            nev: "Kijelölt képek".into(),
            db: i32::try_from(tarolt.kepek.len()).unwrap_or(i32::MAX),
        });
    }
    sorok
}

fn felulet_frissit(app: &AppWindow) {
    let tarolt = tarolt().unwrap_or_default();
    let allapot = app.global::<KepernyovedoAllapot>();
    BEKOTES.with(|b| {
        if let Some(bekotes) = b.borrow().as_ref() {
            bekotes.modell.set_vec(forras_sorok(app, &tarolt));
        }
    });
    allapot.set_hatas_index(
        HATASOK
            .iter()
            .position(|hatas| *hatas == tarolt.hatas)
            .and_then(|hely| i32::try_from(hely).ok())
            .unwrap_or(1),
    );
    allapot.set_masodperc(tarolt.masodperc);
    allapot.set_felirat(tarolt.felirat);
    allapot.set_tetlen_perc(tarolt.tetlen);
}

pub(crate) fn nyitas(app: &AppWindow) {
    if app.get_nezo_nyitva() {
        return;
    }
    frissites(app);
    felulet_frissit(app);
    app.global::<KepernyovedoAllapot>().set_nyitva(true);
}

pub(crate) fn bekot(
    app: &AppWindow,
    gyoker: PathBuf,
    gyorstar: Option<PathBuf>,
    iro: Option<Rc<BeallitasIro>>,
) {
    let (ki, be) = mpsc::channel::<(u64, Tarolt, Option<Vec<MappaForras>>)>();
    let modell = Rc::new(VecModel::default());
    app.global::<KepernyovedoAllapot>()
        .set_forrasok(ModelRc::from(Rc::clone(&modell)));
    let gyenge = app.as_weak();
    let idozito = Timer::default();
    idozito.start(TimerMode::Repeated, Duration::from_millis(30), move || {
        let mut valasz = None;
        while let Ok(uzenet) = be.try_recv() {
            valasz = Some(uzenet);
        }
        if let Some((nemzedek, betoltott, mappak)) = valasz {
            let friss = BEKOTES.with(|b| {
                let bekotes = b.borrow();
                let bekotes = bekotes.as_ref()?;
                if nemzedek != bekotes.nemzedek.get() {
                    return None;
                }
                if !bekotes.modositott.get() {
                    *bekotes.tarolt.borrow_mut() = Some(betoltott);
                }
                let hiba = mappak.is_none();
                bekotes.forras_kesz.set(!hiba);
                if let Some(mappak) = mappak {
                    *bekotes.mappak.borrow_mut() = mappak;
                }
                Some(hiba)
            });
            if let Some(hiba) = friss {
                if let Some(app) = gyenge.upgrade() {
                    app.global::<KepernyovedoAllapot>().set_betoltes(false);
                    app.global::<KepernyovedoAllapot>().set_forras_hiba(hiba);
                    if app.global::<KepernyovedoAllapot>().get_nyitva() {
                        felulet_frissit(&app);
                    }
                }
            }
        }
        // Az albumlista változása nyitott ablaknál is frissít, lemezművelet nélkül.
        if let Some(app) = gyenge.upgrade() {
            if app.global::<KepernyovedoAllapot>().get_nyitva() {
                let jel: String = app
                    .get_albumok()
                    .iter()
                    .map(|a| format!("{}|{}|{}|{};", a.token, a.nev, a.db, a.kulonleges))
                    .collect();
                let valtozott = BEKOTES.with(|b| {
                    b.borrow()
                        .as_ref()
                        .is_some_and(|bekotes| bekotes.album_jel.replace(jel.clone()) != jel)
                });
                if valtozott {
                    felulet_frissit(&app);
                }
            }
        }
    });
    BEKOTES.with(|b| {
        *b.borrow_mut() = Some(Bekotes {
            iro,
            gyorstar,
            gyoker,
            ki,
            nemzedek: Cell::new(0),
            modositott: Cell::new(false),
            album_jel: RefCell::new(String::new()),
            forras_kesz: Cell::new(false),
            tarolt: RefCell::new(None),
            mappak: RefCell::new(Vec::new()),
            modell,
            _idozito: idozito,
        })
    });
    let allapot = app.global::<KepernyovedoAllapot>();
    let gyenge = app.as_weak();
    allapot.on_forras_valtas(move |kulcs, kivalasztva| {
        let Some(app) = gyenge.upgrade() else { return };
        let Some(mut tarolt) = tarolt() else { return };
        let kesz = BEKOTES.with(|b| b.borrow().as_ref().is_some_and(|b| b.forras_kesz.get()));
        if tarolt.forrasok.is_none() && !kesz {
            return;
        }
        if tarolt.forrasok.is_none() {
            tarolt.forrasok = Some(
                forras_sorok(&app, &tarolt)
                    .iter()
                    .filter(|sor| sor.kivalasztva)
                    .map(|sor| sor.kulcs.to_string())
                    .collect(),
            );
        }
        let Some(forrasok) = tarolt.forrasok.as_mut() else {
            return;
        };
        if kivalasztva {
            if !forrasok.iter().any(|sor| sor == kulcs.as_str()) {
                forrasok.push(kulcs.to_string());
            }
        } else {
            forrasok.retain(|sor| sor != kulcs.as_str());
        }
        // Ismeretlen kulcs megmarad: hiba vagy betöltetlen lista nem töröl mentettet.
        ment(KULCS_FORRASOK, lista_kodol(forrasok));
        let mentett = forrasok.clone();
        modosit(|tarolt| tarolt.forrasok = Some(mentett));
        felulet_frissit(&app);
    });
    let gyenge = app.as_weak();
    allapot.on_hatas_valtas(move |hely| {
        if tarolt().is_none() {
            return;
        }
        if let Some(hatas) = usize::try_from(hely)
            .ok()
            .and_then(|hely| HATASOK.get(hely))
        {
            ment(KULCS_HATAS, (*hatas).to_owned());
            modosit(|tarolt| tarolt.hatas = (*hatas).to_owned());
            if let Some(app) = gyenge.upgrade() {
                app.global::<KepernyovedoAllapot>().set_hatas_index(hely);
            }
        }
    });
    let gyenge = app.as_weak();
    allapot.on_masodperc_valtas(move |masodperc| {
        if tarolt().is_none() {
            return;
        }
        if (1..=30).contains(&masodperc) && tarolt().is_none_or(|t| t.masodperc != masodperc) {
            ment(KULCS_MASODPERC, masodperc.to_string());
            modosit(|tarolt| tarolt.masodperc = masodperc);
            if let Some(app) = gyenge.upgrade() {
                app.global::<KepernyovedoAllapot>().set_masodperc(masodperc);
            }
        }
    });
    let gyenge = app.as_weak();
    allapot.on_felirat_valtas(move |felirat| {
        if tarolt().is_none() {
            return;
        }
        ment(KULCS_FELIRAT, felirat.to_string());
        modosit(|tarolt| tarolt.felirat = felirat);
        if let Some(app) = gyenge.upgrade() {
            app.global::<KepernyovedoAllapot>().set_felirat(felirat);
        }
    });
    let gyenge = app.as_weak();
    allapot.on_bezar(move || {
        if let Some(app) = gyenge.upgrade() {
            app.global::<KepernyovedoAllapot>().set_nyitva(false);
        }
    });
}

#[cfg(test)]
#[path = "kepernyovedo_tesztek.rs"]
mod tesztek;
