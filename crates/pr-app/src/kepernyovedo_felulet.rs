//! A Képernyővédő ablaka (#996), a PicasaPy `ScreensaverDialog.qml` és
//! `screensaver_controller.py` szerint. Megnyitja az Eszközök menü tétele, nézőben
//! szürke. A beállításfájl és az index olvasása háttérszálon fut, a változások azonnal
//! mentődnek a `screensaver/` kulcsokkal, az Előnézet a diavetítőt indítja.
//! A menükből való hozzáadás és az Ajándék CD külön szelet.

use std::cell::{Cell, RefCell};
use std::path::PathBuf;
use std::rc::Rc;
use std::sync::mpsc;
use std::time::Duration;

use slint::{ComponentHandle, Model, ModelRc, Timer, TimerMode, VecModel};

use crate::beallitas_tar::{self, BeallitasIro};
use crate::diavetites_felulet::DiavetitesKezelo;
use crate::felulet_generalt::{KepernyovedoAllapot, KepernyovedoForras};
use crate::mappalista_nezet::TaroltErtek;
use crate::{AppWindow, HibasavAllapot};

#[path = "kepernyovedo_billentyu.rs"]
mod billentyu;
#[path = "kepernyovedo_forrasok.rs"]
pub(crate) mod forrasok;
#[path = "kepernyovedo_tamogatas.rs"]
pub(crate) mod tamogatas;
#[path = "kepernyovedo_vetites.rs"]
pub(crate) mod vetites;

use forrasok::{
    lista_kodol, taroltbol, MappaForras, Tarolt, HATASOK, KIJELOLT_FORRAS, KULCS_FELIRAT,
    KULCS_FORRASOK, KULCS_HATAS, KULCS_MASODPERC,
};
use tamogatas::Tetlen;
use vetites::VetitesKeres;

const NINCS_KEP: &str = "A kiválasztott képernyővédő-forrásokban nincs elérhető kép.";

enum Valasz {
    /// A tárolt értékek és a tétlen sor állapota; `nemzedek` a nyitás sorszáma.
    Ertekek {
        nemzedek: u64,
        tarolt: Tarolt,
        tetlen: Tetlen,
    },
    /// Az indexbeli mappák (hiba esetén `None`) és a figyelt gyökerek.
    Forrasok {
        nemzedek: u64,
        mappak: Option<Vec<MappaForras>>,
        gyokerek: Vec<String>,
    },
    /// Az Előnézet képei.
    Vetites {
        nemzedek: u64,
        kepek: Vec<PathBuf>,
        tarolt: Tarolt,
    },
}

struct Bekotes {
    iro: Option<Rc<BeallitasIro>>,
    gyorstar: Option<PathBuf>,
    gyoker: PathBuf,
    ki: mpsc::Sender<Valasz>,
    vetito: Rc<RefCell<DiavetitesKezelo>>,
    nemzedek: Cell<u64>,
    vetites_nemzedek: Cell<u64>,
    modositott: Cell<bool>,
    album_jel: RefCell<String>,
    /// Az indexolvasás sikeres volt, illetve egyáltalán válaszolt már.
    forras_kesz: Cell<bool>,
    forras_valaszolt: Cell<bool>,
    /// Megnyitás az első beolvasás után: alapértékek nem látszanak.
    nyitas_var: Cell<bool>,
    tarolt: RefCell<Option<Tarolt>>,
    mappak: RefCell<Vec<MappaForras>>,
    gyokerek: RefCell<Vec<String>>,
    /// Forrásváltások, amelyek a mappalistára várnak, mert nincs még mentett választás.
    fuggo: RefCell<Vec<(String, bool)>>,
    /// A lista modellje megmarad, csak a tartalma cserélődik (`set_vec`),
    /// hogy a saját kattintásból indított frissítés ne akadjon össze (#905).
    modell: Rc<VecModel<KepernyovedoForras>>,
    _idozito: Timer,
}

thread_local! {
    static BEKOTES: RefCell<Option<Rc<Bekotes>>> = const { RefCell::new(None) };
}

fn bekotes() -> Option<Rc<Bekotes>> {
    BEKOTES.with(|b| b.borrow().clone())
}

#[cfg(test)]
pub(crate) fn betoltott_e() -> bool {
    bekotes().is_some_and(|b| b.tarolt.borrow().is_some())
}

impl Bekotes {
    fn ment(&self, kulcs: &'static str, ertek: String) {
        if let Some(iro) = self.iro.as_ref() {
            iro.ment(vec![(kulcs, TaroltErtek::Szoveg(ertek))]);
        }
    }

    fn modosit(&self, muvelet: impl FnOnce(&mut Tarolt)) {
        if let Some(tarolt) = self.tarolt.borrow_mut().as_mut() {
            muvelet(tarolt);
            self.modositott.set(true);
        }
    }

    /// A jelölt kulcsok: a mentett, mentés híján az alapértelmezett, a függő váltásokkal.
    fn kivalasztott(&self, tarolt: &Tarolt) -> Vec<String> {
        let mut kulcsok = tarolt.forrasok.clone().unwrap_or_else(|| {
            let mappak = self.mappak.borrow();
            let ismert = self.forras_kesz.get().then(|| mappak.as_slice());
            forrasok::alap_kulcsok(ismert, &self.gyokerek.borrow())
        });
        for (kulcs, kivalasztva) in self.fuggo.borrow().iter() {
            valtas(&mut kulcsok, kulcs, *kivalasztva);
        }
        kulcsok
    }
}

fn valtas(kulcsok: &mut Vec<String>, kulcs: &str, kivalasztva: bool) {
    if !kivalasztva {
        kulcsok.retain(|sor| sor != kulcs);
    } else if !kulcsok.iter().any(|sor| sor == kulcs) {
        kulcsok.push(kulcs.to_owned());
    }
}

fn felulet_frissit(app: &AppWindow) {
    let Some(b) = bekotes() else { return };
    let tarolt = b.tarolt.borrow().clone().unwrap_or_default();
    let albumok: Vec<_> = app.get_albumok().iter().collect();
    let kivalasztott = b.kivalasztott(&tarolt);
    let sorok = forrasok::sorok(
        &albumok,
        &b.mappak.borrow(),
        &kivalasztott,
        tarolt.kepek.len(),
    );
    let allapot = app.global::<KepernyovedoAllapot>();
    allapot.set_elonezet_lehet(sorok.iter().any(|sor| sor.kivalasztva && sor.db > 0));
    b.modell.set_vec(sorok);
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

fn tetlen_beallit(app: &AppWindow, tetlen: &Tetlen) {
    let allapot = app.global::<KepernyovedoAllapot>();
    allapot.set_tetlen_uzenet(tetlen.uzenet.as_str().into());
    allapot.set_tetlen_uzenet_sorok(tetlen.sorok);
}

/// Olvasás háttérszálon: előbb a beállításfájl, utána (ha kell) az index. A válasz
/// sorszámot kap: a régi olvasás nem írja felül az új választ.
fn olvas(b: &Bekotes, nemzedek: u64, indexet_is: bool) {
    let ki = b.ki.clone();
    let Some(gyorstar) = b.gyorstar.clone() else {
        let _ = ki.send(Valasz::Ertekek {
            nemzedek,
            tarolt: Tarolt::default(),
            tetlen: Tetlen::default(),
        });
        let _ = ki.send(Valasz::Forrasok {
            nemzedek,
            mappak: Some(Vec::new()),
            gyokerek: Vec::new(),
        });
        return;
    };
    let gyoker = b.gyoker.clone();
    let iro = b.iro.as_ref().map(|iro| iro.masolat());
    std::thread::spawn(move || {
        if let Some(iro) = iro {
            iro.varj_hataridovel(Duration::from_secs(5));
        }
        let _ = ki.send(Valasz::Ertekek {
            nemzedek,
            tarolt: taroltbol(|kulcs| beallitas_tar::ertek(&gyorstar, kulcs)),
            tetlen: tamogatas::jelenlegi(),
        });
        if indexet_is {
            let gyokerek = forrasok::figyelt_gyokerek(&gyorstar, &gyoker);
            let _ = ki.send(Valasz::Forrasok {
                nemzedek,
                mappak: forrasok::mappa_forrasok(&gyorstar, &gyokerek),
                gyokerek,
            });
        }
    });
}

/// Minden nyitáskor újraolvas.
pub(crate) fn frissites(app: &AppWindow) {
    let Some(b) = bekotes() else { return };
    let nemzedek = b.nemzedek.get() + 1;
    b.nemzedek.set(nemzedek);
    b.modositott.set(false);
    app.global::<KepernyovedoAllapot>().set_betoltes(true);
    olvas(&b, nemzedek, true);
}

fn forras_valtas(app: &AppWindow, kulcs: &str, kivalasztva: bool) {
    let Some(b) = bekotes() else { return };
    let Some(tarolt) = b.tarolt.borrow().clone() else {
        return;
    };
    if tarolt.forrasok.is_none() && !b.forras_valaszolt.get() {
        b.fuggo.borrow_mut().push((kulcs.to_owned(), kivalasztva));
    } else {
        let mut kulcsok = b.kivalasztott(&tarolt);
        valtas(&mut kulcsok, kulcs, kivalasztva);
        // Ismeretlen kulcs megmarad: hiba vagy betöltetlen lista nem töröl mentettet.
        b.ment(KULCS_FORRASOK, lista_kodol(&kulcsok));
        b.modosit(|tarolt| tarolt.forrasok = Some(kulcsok));
    }
    felulet_frissit(app);
}

fn valaszt_feldolgoz(app: &AppWindow, b: &Bekotes, valasz: Valasz) {
    let allapot = app.global::<KepernyovedoAllapot>();
    match valasz {
        Valasz::Ertekek {
            nemzedek,
            tarolt,
            tetlen,
        } => {
            if nemzedek != b.nemzedek.get() {
                return;
            }
            if !b.modositott.get() {
                *b.tarolt.borrow_mut() = Some(tarolt);
            }
            tetlen_beallit(app, &tetlen);
            if b.nyitas_var.replace(false) {
                felulet_frissit(app);
                allapot.set_nyitva(true);
            } else if allapot.get_nyitva() {
                felulet_frissit(app);
            }
        }
        Valasz::Forrasok {
            nemzedek,
            mappak,
            gyokerek,
        } => {
            if nemzedek != b.nemzedek.get() {
                return;
            }
            let hiba = mappak.is_none();
            b.forras_kesz.set(!hiba);
            b.forras_valaszolt.set(true);
            if let Some(mappak) = mappak {
                *b.mappak.borrow_mut() = mappak;
            }
            *b.gyokerek.borrow_mut() = gyokerek;
            allapot.set_betoltes(false);
            allapot.set_forras_hiba(hiba);
            // a lista előtt érkezett kattintások most érvényesülnek
            let fuggo = std::mem::take(&mut *b.fuggo.borrow_mut());
            for (kulcs, kivalasztva) in fuggo {
                forras_valtas(app, &kulcs, kivalasztva);
            }
            if allapot.get_nyitva() {
                felulet_frissit(app);
            }
        }
        Valasz::Vetites {
            nemzedek,
            kepek,
            tarolt,
        } => {
            if nemzedek != b.vetites_nemzedek.get() {
                return;
            }
            let masodperc = u8::try_from(tarolt.masodperc).unwrap_or(3);
            let elindult = b.vetito.borrow_mut().indits_kepernyovedo(
                kepek,
                &tarolt.hatas,
                masodperc,
                tarolt.felirat,
            );
            if !elindult {
                app.global::<HibasavAllapot>().set_szoveg(NINCS_KEP.into());
            }
        }
    }
}

/// Az albumlista változása nyitott ablaknál is frissít, lemezművelet nélkül.
fn albumok_figyelese(app: &AppWindow, b: &Bekotes) {
    if !app.global::<KepernyovedoAllapot>().get_nyitva() {
        return;
    }
    let jel: String = app
        .get_albumok()
        .iter()
        .map(|a| format!("{}|{}|{}|{};", a.token, a.nev, a.db, a.kulonleges))
        .collect();
    if b.album_jel.replace(jel.clone()) != jel {
        felulet_frissit(app);
    }
}

/// A mappa kulcsokból a vetítendő mappák: a listában nem szereplő (elérhetetlen) mappa
/// kimarad; index hiba esetén a mentett kulcsok szerint.
fn vetites_keres(b: &Bekotes, tarolt: &Tarolt) -> VetitesKeres {
    let kulcsok = b.kivalasztott(tarolt);
    let mappak = b.mappak.borrow();
    let mut keres = VetitesKeres::default();
    for kulcs in &kulcsok {
        if let Some(ut) = kulcs.strip_prefix("folder:") {
            if !b.forras_kesz.get() || mappak.iter().any(|mappa| mappa.kulcs == *kulcs) {
                keres.mappak.push(PathBuf::from(ut));
            }
        } else if let Some(token) = kulcs.strip_prefix("album:") {
            keres.utak.extend(b.vetito.borrow().album_tagjai(token));
        } else if kulcs == KIJELOLT_FORRAS {
            keres.utak.extend(tarolt.kepek.iter().map(PathBuf::from));
        }
    }
    keres
}

fn elonezet(app: &AppWindow) {
    let Some(b) = bekotes() else { return };
    let allapot = app.global::<KepernyovedoAllapot>();
    let Some(tarolt) = b.tarolt.borrow().clone() else {
        return;
    };
    let Some(gyorstar) = b.gyorstar.clone() else {
        return;
    };
    if !allapot.get_elonezet_lehet() {
        return;
    }
    allapot.set_nyitva(false);
    let nemzedek = b.vetites_nemzedek.get() + 1;
    b.vetites_nemzedek.set(nemzedek);
    let keres = vetites_keres(&b, &tarolt);
    let ki = b.ki.clone();
    std::thread::spawn(move || {
        let _ = ki.send(Valasz::Vetites {
            nemzedek,
            kepek: vetites::gyujt(&gyorstar, &keres),
            tarolt,
        });
    });
}

pub(crate) fn nyitas(app: &AppWindow) {
    let Some(b) = bekotes() else { return };
    if app.get_nezo_nyitva() {
        return;
    }
    let allapot = app.global::<KepernyovedoAllapot>();
    let fokusz = app.global::<crate::felulet_generalt::KepernyovedoFokusz>();
    allapot.set_fokusz_fajta(fokusz.get_ok());
    allapot.set_fokusz_lathato(false);
    allapot.set_hatas_lista(false);
    frissites(app);
    if b.tarolt.borrow().is_some() {
        felulet_frissit(app);
        allapot.set_nyitva(true);
    } else {
        b.nyitas_var.set(true);
    }
}

fn visszahivasok(app: &AppWindow) {
    let allapot = app.global::<KepernyovedoAllapot>();
    let gyenge = app.as_weak();
    allapot.on_forras_valtas(move |kulcs, kivalasztva| {
        if let Some(app) = gyenge.upgrade() {
            forras_valtas(&app, &kulcs, kivalasztva);
        }
    });
    let gyenge = app.as_weak();
    allapot.on_hatas_valtas(move |hely| {
        let (Some(app), Some(b)) = (gyenge.upgrade(), bekotes()) else {
            return;
        };
        if let Some(hatas) = usize::try_from(hely)
            .ok()
            .and_then(|hely| HATASOK.get(hely))
        {
            b.ment(KULCS_HATAS, (*hatas).to_owned());
            b.modosit(|tarolt| tarolt.hatas = (*hatas).to_owned());
            app.global::<KepernyovedoAllapot>().set_hatas_index(hely);
        }
    });
    let gyenge = app.as_weak();
    allapot.on_masodperc_valtas(move |masodperc| {
        let (Some(app), Some(b)) = (gyenge.upgrade(), bekotes()) else {
            return;
        };
        let most = b.tarolt.borrow().as_ref().map(|t| t.masodperc);
        if (1..=30).contains(&masodperc) && most.is_some_and(|most| most != masodperc) {
            b.ment(KULCS_MASODPERC, masodperc.to_string());
            b.modosit(|tarolt| tarolt.masodperc = masodperc);
            app.global::<KepernyovedoAllapot>().set_masodperc(masodperc);
        }
    });
    let gyenge = app.as_weak();
    allapot.on_felirat_valtas(move |felirat| {
        let (Some(app), Some(b)) = (gyenge.upgrade(), bekotes()) else {
            return;
        };
        if b.tarolt.borrow().is_some() {
            b.ment(KULCS_FELIRAT, felirat.to_string());
            b.modosit(|tarolt| tarolt.felirat = felirat);
            app.global::<KepernyovedoAllapot>().set_felirat(felirat);
        }
    });
    let gyenge = app.as_weak();
    allapot.on_elonezet(move || {
        if let Some(app) = gyenge.upgrade() {
            elonezet(&app);
        }
    });
    let gyenge = app.as_weak();
    allapot.on_bezar(move || {
        if let Some(app) = gyenge.upgrade() {
            app.global::<KepernyovedoAllapot>().set_nyitva(false);
        }
    });
    let gyenge = app.as_weak();
    allapot.on_billentyu(move |szoveg, shift| {
        if let Some(app) = gyenge.upgrade() {
            billentyu::billentyu(&app, &szoveg, shift);
        }
    });
}

pub(crate) fn bekot(
    app: &AppWindow,
    gyoker: PathBuf,
    gyorstar: Option<PathBuf>,
    iro: Option<Rc<BeallitasIro>>,
    vetito: Rc<RefCell<DiavetitesKezelo>>,
) {
    let (ki, be) = mpsc::channel::<Valasz>();
    let modell = Rc::new(VecModel::default());
    app.global::<KepernyovedoAllapot>()
        .set_forrasok(ModelRc::from(Rc::clone(&modell)));
    let gyenge = app.as_weak();
    let idozito = Timer::default();
    idozito.start(TimerMode::Repeated, Duration::from_millis(30), move || {
        let (Some(app), Some(b)) = (gyenge.upgrade(), bekotes()) else {
            return;
        };
        while let Ok(valasz) = be.try_recv() {
            valaszt_feldolgoz(&app, &b, valasz);
        }
        albumok_figyelese(&app, &b);
    });
    let b = Rc::new(Bekotes {
        iro,
        gyorstar,
        gyoker,
        ki,
        vetito,
        nemzedek: Cell::new(0),
        vetites_nemzedek: Cell::new(0),
        modositott: Cell::new(false),
        album_jel: RefCell::new(String::new()),
        forras_kesz: Cell::new(false),
        forras_valaszolt: Cell::new(false),
        nyitas_var: Cell::new(false),
        tarolt: RefCell::new(None),
        mappak: RefCell::new(Vec::new()),
        gyokerek: RefCell::new(Vec::new()),
        fuggo: RefCell::new(Vec::new()),
        modell,
        _idozito: idozito,
    });
    // a tárolt értékek már az indulásnál beolvasódnak, az index csak nyitáskor
    olvas(&b, 0, false);
    BEKOTES.with(|hely| *hely.borrow_mut() = Some(b));
    visszahivasok(app);
}

#[cfg(test)]
#[path = "kepernyovedo_tesztek.rs"]
mod tesztek;
