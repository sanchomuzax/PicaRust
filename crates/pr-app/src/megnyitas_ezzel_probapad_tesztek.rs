//! A Társítás (#332) felületi tesztjeinek próbapadja: a menüsor próbapadja egy négyképes
//! rácssorral, a lemezt olvasó és a programot indító rész helyén hamisakkal, amelyek
//! feljegyzik, mit és melyik szálon kértek tőlük. Programot egyik teszt sem indít.

use std::cell::RefCell;
use std::collections::{BTreeMap, VecDeque};
use std::path::{Path, PathBuf};
use std::rc::Rc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{self, Receiver, Sender};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::thread::ThreadId;
use std::time::{Duration, Instant};

use slint::platform::{PointerEventButton, WindowEvent};
use slint::{ComponentHandle, LogicalPosition, Model, ModelRc, SharedString, VecModel};

use super::super::probapad::{Proba, Rajzolt, SZELES};
use crate::megnyitas_ezzel::{
    DesktopFajl, MimeApps, Parancs, Program, Programlista, Rendszer, TipusTabla,
};
use crate::megnyitas_ezzel_felulet::probamappa::Probamappa;
use crate::megnyitas_ezzel_felulet::{
    bekot_szolgaltatasokkal, Forras, Indito, Orzo, Szolgaltatasok, Tarsitasok,
};
use crate::{Cella, HelyiMenuAllapot, MenuAllapot, Sor, TarsitasAllapot};

pub(super) type Eredmeny = Result<(), String>;

/// A három társított program: azonosító, név, `Exec` sor (a képernyőkép-mérőével azonos).
pub(super) const HAROM: &[(&str, &str, &str)] = &[
    ("eog.desktop", "Képnézegető", "eog %U"),
    ("gimp.desktop", "GIMP", "gimp-2.10 %U"),
    ("ristretto.desktop", "Ristretto", "ristretto"),
];

/// Ugyanez a három program Windowson, a regisztrációs adatbázis parancssoraival.
pub(super) const HAROM_WINDOWS: &[(&str, &str, &str)] = &[
    (
        r"Applications\eog.exe",
        "Képnézegető",
        r#"C:\Programok\eog.exe "%1""#,
    ),
    (
        r"Applications\gimp.exe",
        "GIMP",
        r#""C:\Program Files\GIMP\gimp.exe" "%1""#,
    ),
    ("ristretto", "Ristretto", r"C:\ristretto.exe %1"),
];

pub(super) const ALMENU_HAROMMAL: [&str; 5] =
    ["Képnézegető", "GIMP", "Ristretto", "", "Társítás..."];

/// A rács a 7..11 sorszámú cellákat mutatja; mindegyikhez egy szóközös nevű kép tartozik.
pub(super) fn kep_utja(id: i32) -> PathBuf {
    PathBuf::from("/fotok").join(format!("nyári kép {id}.jpg"))
}

pub(super) fn zar<T>(zarolt: &Mutex<T>) -> MutexGuard<'_, T> {
    zarolt.lock().unwrap_or_else(PoisonError::into_inner)
}

/// Csak a hibás tesztet menti meg a beragadástól, ezért bőven nagyobb, mint egy terhelt gépen,
/// optimalizálás nélkül rajzoló teszt futása. Öt másodpercnél a kapu magától kinyílt, és a
/// „még nem érkezett meg” állítások ingadozva buktak.
const HATARIDO: Duration = Duration::from_secs(120);

/// Amit a hamis olvasó és indító feljegyez, és amivel a teszt a viselkedésüket állítja.
#[derive(Default)]
pub(super) struct Naplo {
    pub(super) olvasasok: Mutex<Vec<(PathBuf, ThreadId)>>,
    pub(super) inditasok: Mutex<Vec<(Parancs, ThreadId)>>,
    pub(super) hianyzik: AtomicBool,
    pub(super) bukik: AtomicBool,
    /// Az olvasások sorban egy-egy kaput kapnak, és a nyitásáig várnak.
    kapuk: Mutex<VecDeque<Receiver<()>>>,
}

impl Naplo {
    /// A következő olvasás addig áll, amíg a visszaadott küldőbe nem küldünk.
    pub(super) fn kapu(&self) -> Sender<()> {
        let (ki, be) = mpsc::channel();
        zar(&self.kapuk).push_back(be);
        ki
    }
}

fn programlista(programok: &[(&str, &str, &str)]) -> Programlista {
    let azonositok: Vec<&str> = programok.iter().map(|p| p.0).collect();
    Programlista {
        mimeapps: vec![MimeApps {
            alapertelmezett: BTreeMap::from([("image/jpeg".into(), azonositok.join(";"))]),
            ..MimeApps::default()
        }],
        gyorsitotarak: Vec::new(),
        regisztralt: programok
            .iter()
            .map(|&(azonosito, nev, exec)| Program {
                azonosito: azonosito.into(),
                nev: nev.into(),
                exec: exec.into(),
            })
            .collect(),
        bejegyzesek: programok
            .iter()
            .map(|&(azonosito, nev, exec)| DesktopFajl {
                azonosito: azonosito.into(),
                mezok: BTreeMap::from([
                    ("Type".into(), "Application".into()),
                    ("Name".into(), nev.into()),
                    ("Exec".into(), exec.into()),
                ]),
            })
            .collect(),
    }
}

struct HamisForras {
    naplo: Arc<Naplo>,
    programok: &'static [(&'static str, &'static str, &'static str)],
}

impl Forras for HamisForras {
    fn olvas(&self, kep: &Path) -> Tarsitasok {
        zar(&self.naplo.olvasasok).push((kep.to_owned(), std::thread::current().id()));
        let kapu = zar(&self.naplo.kapuk).pop_front();
        if let Some(kapu) = kapu {
            let _ = kapu.recv_timeout(HATARIDO);
        }
        // a 7-es képhez csak egy program tartozik: így látszik, melyik kép listája érkezett
        let programok = if kep == kep_utja(7) {
            &HAROM[2..]
        } else {
            self.programok
        };
        Tarsitasok {
            elerheto: !self.naplo.hianyzik.load(Ordering::SeqCst),
            tipusok: TipusTabla::beepitett(),
            programok: programlista(programok),
            nyelv: "hu_HU.UTF-8".into(),
        }
    }
}

struct HamisIndito(Arc<Naplo>);

impl Indito for HamisIndito {
    fn indit(&self, parancs: &Parancs) -> std::io::Result<()> {
        zar(&self.0.inditasok).push((parancs.clone(), std::thread::current().id()));
        if self.0.bukik.load(Ordering::SeqCst) {
            return Err(std::io::Error::from(std::io::ErrorKind::NotFound));
        }
        Ok(())
    }
}

/// A párbeszéd egy kirajzolt eleme.
#[derive(Debug, Clone)]
pub(super) struct Elem {
    pub(super) nev: String,
    pub(super) felirat: String,
    pub(super) x: f32,
    pub(super) y: f32,
    pub(super) szelesseg: f32,
    pub(super) magassag: f32,
}

pub(super) struct Tarsitas {
    pub(super) proba: Proba,
    pub(super) naplo: Arc<Naplo>,
    orzo: Orzo,
    pub(super) elemek: Rc<RefCell<Vec<Elem>>>,
    _mappa: Option<Probamappa>,
}

impl Tarsitas {
    pub(super) fn uj(nev: &str) -> Result<Self, String> {
        Self::programokkal(nev, Rendszer::Egyeb, HAROM)
    }

    pub(super) fn programokkal(
        nev: &str,
        rendszer: Rendszer,
        programok: &'static [(&'static str, &'static str, &'static str)],
    ) -> Result<Self, String> {
        let mappa = Probamappa::uj(nev)?;
        let emlek = mappa.ut().join("tarsitasok.ini");
        let mut tarsitas = Self::emlekkel(emlek, rendszer, programok)?;
        tarsitas._mappa = Some(mappa);
        Ok(tarsitas)
    }

    pub(super) fn emlekkel(
        emlek: PathBuf,
        rendszer: Rendszer,
        programok: &'static [(&'static str, &'static str, &'static str)],
    ) -> Result<Self, String> {
        let proba = Proba::uj()?;
        let naplo = Arc::new(Naplo::default());
        let orzo = bekot_szolgaltatasokkal(
            &proba.app,
            |id| (7..11).contains(&id).then(|| kep_utja(id)),
            Szolgaltatasok {
                rendszer,
                forras: Box::new(HamisForras {
                    naplo: Arc::clone(&naplo),
                    programok,
                }),
                indito: Box::new(HamisIndito(Arc::clone(&naplo))),
                emlek,
            },
        );
        let elemek = Rc::new(RefCell::new(Vec::new()));
        let jegyzet = Rc::clone(&elemek);
        proba.app.global::<TarsitasAllapot>().on_megjelent(
            move |nev: SharedString, felirat: SharedString, x, y, szelesseg, magassag| {
                jegyzet.borrow_mut().push(Elem {
                    nev: nev.into(),
                    felirat: felirat.into(),
                    x,
                    y,
                    szelesseg,
                    magassag,
                });
            },
        );
        let tarsitas = Self {
            proba,
            naplo,
            orzo,
            elemek,
            _mappa: None,
        };
        tarsitas.racs(&[]);
        // a rács mappája meg van nyitva, ahogy a PicasaPy képén (#1000)
        tarsitas.proba.app.set_aktiv_mappa(0);
        Ok(tarsitas)
    }

    /// A rács egy fejlécsora alatt a négy cella, a megadottak kijelölve.
    pub(super) fn racs(&self, kijeloltek: &[i32]) {
        let cellak: Vec<Cella> = (7..11)
            .map(|id| Cella {
                id,
                kijelolt: kijeloltek.contains(&id),
                ..Cella::default()
            })
            .collect();
        let sorok = vec![
            Sor {
                fejlec: true,
                cim: "egy (4)".into(),
                ..Sor::default()
            },
            Sor {
                teteje: crate::elrendezes::FEJLEC_MAGASSAG,
                cellak: ModelRc::new(VecModel::from(cellak)),
                ..Sor::default()
            },
        ];
        self.proba
            .app
            .set_sorok(ModelRc::new(VecModel::from(sorok)));
        self.proba.rajz();
    }

    pub(super) fn allapot(&self) -> TarsitasAllapot<'_> {
        self.proba.app.global::<TarsitasAllapot>()
    }

    pub(super) fn varj(&self, mire: &str, feltetel: impl Fn(&Self) -> bool) -> Eredmeny {
        let kezdet = Instant::now();
        loop {
            self.proba.rajz();
            if feltetel(self) {
                return Ok(());
            }
            if kezdet.elapsed() > HATARIDO {
                return Err(format!("időtúllépés: {mire}"));
            }
        }
    }

    /// Megvárja, hogy a háttérszál minden eddigi kérést elvégezzen, és a felület feldolgozza.
    pub(super) fn szinkron(&self) -> Eredmeny {
        if !self.orzo.szinkron() {
            return Err("a háttérszál nem válaszolt".into());
        }
        for _ in 0..8 {
            self.proba.rajz();
            std::thread::sleep(Duration::from_millis(10));
        }
        Ok(())
    }

    pub(super) fn jobb_kattint(&self, oszlop: u8) {
        self.jobb_kattint_helyen(362.0 + 180.0 * f32::from(oszlop), 306.0);
    }

    /// Jobb kattintás az ablak megadott pontján (a rács egy celláján).
    pub(super) fn jobb_kattint_helyen(&self, x: f32, y: f32) {
        self.proba.rajzoltak.borrow_mut().clear();
        self.proba.mutat(x, y);
        let position = LogicalPosition::new(x, y);
        let button = PointerEventButton::Right;
        let ablak = self.proba.app.window();
        ablak.dispatch_event(WindowEvent::PointerPressed { position, button });
        ablak.dispatch_event(WindowEvent::PointerReleased { position, button });
        self.proba.rajz();
    }

    /// A panel ma érvényes sorai: soronként a legutóbbi kirajzolás helye, a modell felirata.
    pub(super) fn panel(&self, panel: i32) -> Vec<Rajzolt> {
        let panelek = self.proba.app.global::<MenuAllapot>().get_panelek();
        let Some(modell) = usize::try_from(panel)
            .ok()
            .and_then(|panel| panelek.row_data(panel))
        else {
            return Vec::new();
        };
        let rajzolt = self.proba.panel_sorai(panel);
        (0..modell.tetelek.row_count())
            .filter_map(|sor| {
                let sorszam = i32::try_from(sor).ok()?;
                let hely = rajzolt.iter().rev().find(|r| r.sor == sorszam)?;
                Some(Rajzolt {
                    felirat: modell.tetelek.row_data(sor)?.felirat.into(),
                    ..hely.clone()
                })
            })
            .collect()
    }

    pub(super) fn gyokerpanel(&self) -> Vec<Rajzolt> {
        self.panel(self.proba.app.global::<HelyiMenuAllapot>().get_panel())
    }

    pub(super) fn sor(sorok: &[Rajzolt], felirat: &str) -> Result<Rajzolt, String> {
        sorok
            .iter()
            .find(|s| s.felirat == felirat)
            .cloned()
            .ok_or_else(|| format!("nincs ilyen sor: {felirat}; van: {:?}", feliratok(sorok)))
    }

    pub(super) fn kattint_sorra(&self, sorok: &[Rajzolt], felirat: &str) -> Eredmeny {
        self.proba.sorra_kattint(&Self::sor(sorok, felirat)?);
        Ok(())
    }

    /// A kép menüjének Társítás almenüjét kinyitja; a visszaadott sorok a panel sorai.
    pub(super) fn almenu(&self) -> Result<i32, String> {
        let sorok = self.gyokerpanel();
        let tarsitas = Self::sor(&sorok, "Társítás")?;
        let panel = self.proba.tetel(tarsitas.panel, tarsitas.sor)?.almenu;
        self.proba.sorra_kattint(&tarsitas);
        let nyitott = self.proba.app.global::<MenuAllapot>().get_al1();
        if panel < 0 || nyitott < 0 {
            return Err(format!(
                "nem nyílt ki a Társítás almenü: {panel}, {nyitott}"
            ));
        }
        Ok(nyitott)
    }

    /// Jobb kattintás, a lista megérkezése, az almenü kinyitása.
    pub(super) fn almenut_nyit(&self, oszlop: u8) -> Result<Vec<Rajzolt>, String> {
        self.almenut_nyit_helyen(362.0 + 180.0 * f32::from(oszlop), 306.0)
    }

    /// Ugyanez az ablak megadott pontján.
    pub(super) fn almenut_nyit_helyen(&self, x: f32, y: f32) -> Result<Vec<Rajzolt>, String> {
        self.jobb_kattint_helyen(x, y);
        self.szinkron()?;
        let panel = self.almenu()?;
        Ok(self.panel(panel))
    }

    pub(super) fn valasztot_nyit(&self, oszlop: u8) -> Eredmeny {
        let sorok = self.almenut_nyit(oszlop)?;
        self.elemek.borrow_mut().clear();
        self.kattint_sorra(&sorok, "Társítás...")?;
        self.varj("a választó megnyílása", |t| {
            t.allapot().get_nyitva() && t.elem("megnyitas").is_ok()
        })
    }

    pub(super) fn elem(&self, nev: &str) -> Result<Elem, String> {
        self.elemek
            .borrow()
            .iter()
            .rev()
            .find(|e| e.nev == nev)
            .cloned()
            .ok_or_else(|| format!("nem rajzolódott ki: {nev}"))
    }

    pub(super) fn elemre_kattint(&self, nev: &str) -> Eredmeny {
        let elem = self.elem(nev)?;
        self.proba
            .kattint(elem.x + elem.szelesseg / 2.0, elem.y + elem.magassag / 2.0);
        Ok(())
    }

    /// A kirajzolt kép egy képpontja.
    pub(super) fn pixel(&self, x: f32, y: f32) -> Result<[u8; 3], String> {
        let puffer = self.proba.rajz();
        let pont = puffer
            .get(y as usize * SZELES + x as usize)
            .ok_or("a pont a képen kívül van")?;
        Ok([pont.r, pont.g, pont.b])
    }

    pub(super) fn inditasok(&self) -> Vec<Parancs> {
        zar(&self.naplo.inditasok)
            .iter()
            .map(|(parancs, _)| parancs.clone())
            .collect()
    }
}

pub(super) fn feliratok(sorok: &[Rajzolt]) -> Vec<&str> {
    sorok.iter().map(|s| s.felirat.as_str()).collect()
}

pub(super) fn parancs(argv: &[&str], id: i32) -> Parancs {
    Parancs {
        argv: argv
            .iter()
            .map(Into::into)
            .chain([kep_utja(id).into_os_string()])
            .collect(),
        uj_munkamenet: true,
    }
}
