//! Az effektfülek csempéi (#547): a feliratok, a kattintás és a csempeképek
//! háttérszála. A csempekép az épp nyitott fotó kicsinyítve, a rajta lévő
//! lánccal és a csempe effektjével (PicasaPy `effect_thumbnails.py`).

use std::cell::{Cell, RefCell};
use std::path::{Path, PathBuf};
use std::rc::Rc;
use std::sync::mpsc::{self, Receiver, Sender};
use std::sync::Arc;

use image::imageops::FilterType;
use image::RgbImage;
use pr_thumbs::belyegkep::Pixelek;
use slint::{ComponentHandle, Model, ModelRc, VecModel};

use crate::effekt_katalogus::{self, Csempe, Valtozat};
use crate::munkasok::Eredmeny;
use crate::racsmodell::{kep_slintbe, Allapot};
use crate::szerkeszto::Szerkeszto;
use crate::{AppWindow, EffektAllapot, EffektCsempeAdat};

/// A forrás és a kész csempekép hosszabbik éle (PicasaPy `_SOURCE_EDGE`, `_THUMB_EDGE`).
const FORRAS_EL: u32 = 200;
const CSEMPE_EL: u32 = 80;

/// Mihez készül egy csempekép: a kép, a lánca és a látható fül.
#[derive(Clone, PartialEq, Eq)]
struct Kulcs {
    id: usize,
    lanc: String,
    ful: i32,
}

struct Kerelem {
    kulcs: Kulcs,
    eredeti: Arc<RgbImage>,
    foto: PathBuf,
}

/// Egy elkészült csempekép.
pub struct Csempekep {
    kulcs: Kulcs,
    sorszam: usize,
    shift: bool,
    kep: Pixelek,
}

#[cfg(test)]
impl Csempekep {
    /// Próbához: egy tetszőleges kérésre válaszoló, egyszínű csempekép.
    pub(crate) fn proba(id: usize, lanc: &str, ful: i32, sorszam: usize, szin: [u8; 3]) -> Self {
        Self {
            kulcs: Kulcs {
                id,
                lanc: lanc.to_owned(),
                ful,
            },
            sorszam,
            shift: false,
            kep: Pixelek::from(RgbImage::from_pixel(8, 6, image::Rgb(szin))),
        }
    }
}

/// A csempeképek háttérszála és a felület szálának nyilvántartása.
#[derive(Clone)]
pub(crate) struct CsempeMunkas {
    /// `None`: a folyamatban lévő számolás eldobandó.
    ki: Sender<Option<Kerelem>>,
    /// Amit utoljára kértünk.
    kert: RefCell<Option<Kulcs>>,
    /// Melyik fül és kép csempéi vannak a felületen.
    lathato: Cell<Option<(i32, Option<usize>)>>,
}

impl CsempeMunkas {
    pub(crate) fn indit(eredmeny_ki: Sender<Eredmeny>) -> Self {
        let (ki, be) = mpsc::channel::<Option<Kerelem>>();
        std::thread::spawn(move || {
            // a látható fülre a felhasználó vár, ezért nem a legalacsonyabb szint
            crate::prioritas::sajat_szal(crate::prioritas::HATTER);
            let mut varakozo = None;
            loop {
                let mut uzenet = match varakozo.take() {
                    Some(uzenet) => uzenet,
                    None => match be.recv() {
                        Ok(uzenet) => uzenet,
                        Err(_) => break,
                    },
                };
                while let Ok(ujabb) = be.try_recv() {
                    uzenet = ujabb;
                }
                if let Some(kerelem) = uzenet {
                    varakozo = szamol(&kerelem, &be, &eredmeny_ki);
                }
            }
        });
        Self {
            ki,
            kert: RefCell::new(None),
            lathato: Cell::new(None),
        }
    }

    fn elvet(&self) {
        self.lathato.set(None);
        if self.kert.borrow_mut().take().is_some() {
            let _ = self.ki.send(None);
        }
    }
}

/// Sorra kiszámolja a fül csempéit; új üzenetnél abbahagyja, és azt adja vissza.
fn szamol(
    kerelem: &Kerelem,
    be: &Receiver<Option<Kerelem>>,
    eredmeny_ki: &Sender<Eredmeny>,
) -> Option<Option<Kerelem>> {
    let forras = kicsinyit(&kerelem.eredeti, FORRAS_EL);
    let arany = elonezeti_arany(&forras, &kerelem.foto);
    let alap = alkalmaz(&forras, &kerelem.kulcs.lanc, arany);
    let csempek = effekt_katalogus::ful_csempei(kerelem.kulcs.ful);
    for (sorszam, csempe) in csempek.iter().enumerate() {
        let valtozatok = [(false, Some(&csempe.alap)), (true, csempe.shift.as_ref())];
        for (shift, valtozat) in valtozatok {
            let Some(valtozat) = valtozat else { continue };
            if let Ok(ujabb) = be.try_recv() {
                return Some(ujabb);
            }
            let kep = alkalmaz(&alap, valtozat.bejegyzes, arany);
            let csempekep = Csempekep {
                kulcs: kerelem.kulcs.clone(),
                sorszam,
                shift,
                kep: Pixelek::from(kicsinyit(&kep, CSEMPE_EL)),
            };
            if eredmeny_ki.send(Eredmeny::EffektCsempe(csempekep)).is_err() {
                return None;
            }
        }
    }
    None
}

/// Az előnézet sosem állhat meg egy hibás láncon: ilyenkor a kép változatlan.
fn alkalmaz(kep: &RgbImage, lanc: &str, arany: f32) -> RgbImage {
    crate::szerkeszto::render(kep, &skalazott(lanc, arany)).unwrap_or_else(|_| kep.clone())
}

/// A hosszabbik élt a megadott méretre hozza.
fn kicsinyit(kep: &RgbImage, el: u32) -> RgbImage {
    let hosszabb = kep.width().max(kep.height()).max(1);
    let meret = |oldal: u32| ((oldal * el + hosszabb / 2) / hosszabb).max(1);
    image::imageops::resize(
        kep,
        meret(kep.width()),
        meret(kep.height()),
        FilterType::Triangle,
    )
}

/// A kicsinyített és a teljes kép aránya; ismeretlen méretnél 1.
fn elonezeti_arany(forras: &RgbImage, foto: &Path) -> f32 {
    image::image_dimensions(foto).map_or(1.0, |(szel, mag)| {
        let teljes = szel.max(mag).max(1);
        (forras.width().max(forras.height()) as f32 / teljes as f32).min(1.0)
    })
}

/// A két keret vastagságát a kicsinyített képhez méri (PicasaPy `elonezeti_arany`).
fn skalazott(lanc: &str, arany: f32) -> String {
    lanc.split(';')
        .map(|tag| {
            let Some((nev, ertekek)) = tag.split_once('=') else {
                return tag.to_owned();
            };
            let border = nev.trim().eq_ignore_ascii_case("border");
            if !border && !nev.trim().eq_ignore_ascii_case("museummatte") {
                return tag.to_owned();
            }
            let mezok: Vec<String> = ertekek
                .split(',')
                .enumerate()
                .map(|(i, mezo)| match mezo.parse::<f32>() {
                    Ok(ertek) if i == 1 || i == 2 => {
                        let ertek = if border { ertek.trunc() } else { ertek };
                        format!("{:.6}", (ertek * arany).trunc().max(0.0))
                    }
                    _ => mezo.to_owned(),
                })
                .collect();
            format!("{nev}={}", mezok.join(","))
        })
        .collect::<Vec<_>>()
        .join(";")
}

fn felulet_adat(csempe: &Csempe) -> EffektCsempeAdat {
    let shift = csempe.shift.as_ref();
    EffektCsempeAdat {
        sor1: csempe.alap.sorok[0].into(),
        sor2: csempe.alap.sorok[1].into(),
        shift_sor1: shift.map_or("", |v| v.sorok[0]).into(),
        shift_sor2: shift.map_or("", |v| v.sorok[1]).into(),
        sugo: csempe.alap.sugo.into(),
        shift_sugo: shift.map_or("", |v| v.sugo).into(),
        van_shift: shift.is_some(),
        jelveny: csempe.alap.jelveny(),
        shift_jelveny: shift.is_some_and(Valtozat::jelveny),
        ..EffektCsempeAdat::default()
    }
}

/// A felület ütemében: a látható fül feliratait beállítja, és ha a kép, a lánc
/// vagy a fül változott, új csempeképeket kér. Csak memóriából dolgozik.
pub(crate) fn utem(
    app: &AppWindow,
    szerkeszto: &Rc<RefCell<Szerkeszto>>,
    allapot: &Rc<RefCell<Allapot>>,
    munkas: &CsempeMunkas,
) {
    let effekt = app.global::<EffektAllapot>();
    let ful = effekt.get_ful();
    if !app.get_nezo_nyitva() || ful < effekt_katalogus::ELSO_FUL {
        munkas.elvet();
        return;
    }
    let szerkeszto = szerkeszto.borrow();
    let id = szerkeszto.kep_id();
    if munkas.lathato.get() != Some((ful, id)) {
        munkas.elvet();
        let adatok: Vec<EffektCsempeAdat> = effekt_katalogus::ful_csempei(ful)
            .iter()
            .map(felulet_adat)
            .collect();
        effekt.set_csempek(ModelRc::new(VecModel::from(adatok)));
        munkas.lathato.set(Some((ful, id)));
    }
    let (Some(id), Some(eredeti)) = (id, szerkeszto.eredeti()) else {
        // betöltés közben: a megérkező kép akkor is új kérés, ha a sorszám és a lánc ugyanaz
        if munkas.kert.borrow_mut().take().is_some() {
            let _ = munkas.ki.send(None);
        }
        return;
    };
    let kulcs = Kulcs {
        id,
        lanc: szerkeszto.lanc().to_owned(),
        ful,
    };
    if munkas.kert.borrow().as_ref() == Some(&kulcs) {
        return;
    }
    let Some(foto) = allapot.borrow().fotok.get(id).map(|foto| foto.ut.clone()) else {
        return;
    };
    *munkas.kert.borrow_mut() = Some(kulcs.clone());
    let _ = munkas.ki.send(Some(Kerelem {
        kulcs,
        eredeti,
        foto,
    }));
}

/// Beteszi az elkészült csempeképet, ha még a látható fülhöz, képhez és lánchoz szól.
pub(crate) fn erkezett(app: &AppWindow, szerkeszto: &Szerkeszto, csempe: Csempekep) {
    let effekt = app.global::<EffektAllapot>();
    let kulcs = &csempe.kulcs;
    if effekt.get_ful() != kulcs.ful
        || szerkeszto.kep_id() != Some(kulcs.id)
        || szerkeszto.lanc() != kulcs.lanc
    {
        return;
    }
    let modell = effekt.get_csempek();
    let Some(mut adat) = modell.row_data(csempe.sorszam) else {
        return;
    };
    if csempe.shift {
        adat.shift_kep = kep_slintbe(&csempe.kep);
    } else {
        adat.kep = kep_slintbe(&csempe.kep);
    }
    modell.set_row_data(csempe.sorszam, adat);
}

/// A csempe kattintása: az effekt alapértékes bejegyzése a lánc végére kerül,
/// egy visszavonható lépésként.
pub(crate) fn kattintas(szerkeszto: &mut Szerkeszto, ful: i32, sorszam: i32, shift: bool) -> bool {
    let csempe = usize::try_from(sorszam)
        .ok()
        .and_then(|sorszam| effekt_katalogus::ful_csempei(ful).get(sorszam));
    let Some(csempe) = csempe else {
        return false;
    };
    let valtozat = csempe.valtozat(shift);
    szerkeszto.lancot_fuz(valtozat.bejegyzes, valtozat.kulcs);
    true
}

#[cfg(test)]
mod tesztek {
    use super::*;

    #[test]
    fn effekt_a_keretvastagsag_a_csempekephez_igazodik() {
        assert_eq!(
            skalazott(
                "sepia=1;Border=1,20.000000,5.900000,0.000000,00000000;",
                0.25
            ),
            "sepia=1;Border=1,5.000000,1.000000,0.000000,00000000;"
        );
        assert_eq!(
            skalazott("MuseumMatte=1,25.000000,40.000000,001a0e03;", 0.1),
            "MuseumMatte=1,2.000000,4.000000,001a0e03;"
        );
    }

    #[test]
    fn effekt_kattintas_csak_letezo_csempere_hat() {
        let mut szerkeszto = Szerkeszto::betolt(0, "sepia=1".to_owned());
        assert!(!kattintas(&mut szerkeszto, 0, 0, false));
        assert!(!kattintas(&mut szerkeszto, 2, -1, false));
        assert!(!kattintas(&mut szerkeszto, 2, 99, false));
        assert_eq!(szerkeszto.lanc(), "sepia=1");
        // az ismételt kattintás is új réteg, a hiányzó elválasztó pótlásával
        assert!(kattintas(&mut szerkeszto, 2, 1, false));
        assert!(kattintas(&mut szerkeszto, 2, 1, false));
        assert_eq!(szerkeszto.lanc(), "sepia=1;sepia=1;sepia=1;");
    }
}
