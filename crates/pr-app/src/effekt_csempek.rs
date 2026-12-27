//! Az effektfülek csempéi (#547): a feliratok, a kattintás és a csempeképek
//! háttérszála. A csempekép az épp nyitott fotó kicsinyítve, a rajta lévő
//! lánccal, a szerkesztő vágásával és a csempe effektjével (PicasaPy
//! `effect_thumbnails.py`).

use std::cell::RefCell;
use std::panic::{catch_unwind, AssertUnwindSafe};
use std::path::{Path, PathBuf};
use std::rc::Rc;
use std::sync::mpsc::{self, Receiver, Sender};
use std::sync::Arc;

use image::imageops::FilterType;
use image::RgbImage;
use pr_render::vagas::{alkalmaz_vagassal, tenyleges_lepesek};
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

/// Mihez készül egy csempekép: a kép, a lánca és a látható fül. A fotó útvonala is
/// kell: törlés vagy mappaváltozás után ugyanaz a sorszám már másik fotóé.
#[derive(Clone, PartialEq, Eq)]
struct Kulcs {
    id: usize,
    foto: Option<PathBuf>,
    lanc: String,
    crop: Option<String>,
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
    pub(crate) fn proba(
        (id, foto): (usize, &Path),
        lanc: &str,
        ful: i32,
        sorszam: usize,
        szin: [u8; 3],
    ) -> Self {
        Self {
            kulcs: Kulcs {
                id,
                foto: Some(foto.to_owned()),
                lanc: lanc.to_owned(),
                crop: None,
                ful,
            },
            sorszam,
            shift: false,
            kep: Pixelek::from(RgbImage::from_pixel(8, 6, image::Rgb(szin))),
        }
    }

    /// Próbához: ugyanaz a válasz egy másik vágásra.
    pub(crate) fn vagassal(self, crop: &str) -> Self {
        let kulcs = Kulcs {
            crop: Some(crop.to_owned()),
            ..self.kulcs
        };
        Self { kulcs, ..self }
    }
}

/// A látható csempék gazdája: a fül, a kép sorszáma és a fotó útvonala.
type Lathato = (i32, Option<usize>, Option<PathBuf>);

/// A csempeképek háttérszála és a felület szálának nyilvántartása.
#[derive(Clone)]
pub(crate) struct CsempeMunkas {
    /// `None`: a folyamatban lévő számolás eldobandó.
    ki: Sender<Option<Kerelem>>,
    /// Amit utoljára kértünk.
    kert: RefCell<Option<Kulcs>>,
    /// Melyik fül és kép csempéi vannak a felületen.
    lathato: RefCell<Option<Lathato>>,
}

impl CsempeMunkas {
    pub(crate) fn indit(eredmeny_ki: Sender<Eredmeny>) -> Self {
        Self::indit_figyelve(eredmeny_ki, |_| {})
    }

    /// A `feldolgozva` minden feldolgozott kérés után megkapja, hogy a számolás összeomlott-e:
    /// a próba ebből tudja, hogy a szál már túl van a kérésen, időre várás nélkül.
    fn indit_figyelve(
        eredmeny_ki: Sender<Eredmeny>,
        feldolgozva: impl Fn(bool) + Send + 'static,
    ) -> Self {
        let (ki, be) = mpsc::channel::<Option<Kerelem>>();
        std::thread::spawn(move || {
            // a látható fülre a felhasználó vár, ezért nem a legalacsonyabb szint
            crate::prioritas::sajat_szal(crate::prioritas::HATTER);
            let mut varakozo = None;
            let mut forrasok = ForrasTar::default();
            let tar = crate::szerkeszto_tar::csempe();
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
                    // az összeomló számolás csak ezt a kérést viszi el, a szálat nem (#658)
                    let szamolas = catch_unwind(AssertUnwindSafe(|| {
                        szamol(&kerelem, &be, &eredmeny_ki, &tar, &mut forrasok)
                    }));
                    feldolgozva(szamolas.is_err());
                    varakozo = szamolas.unwrap_or_else(|_| {
                        crate::naplo("az effektcsempék számolása váratlanul leállt");
                        None
                    });
                }
            }
        });
        Self {
            ki,
            kert: RefCell::new(None),
            lathato: RefCell::new(None),
        }
    }

    fn elvet(&self) {
        *self.lathato.borrow_mut() = None;
        if self.kert.borrow_mut().take().is_some() {
            let _ = self.ki.send(None);
        }
    }
}

/// A legutóbbi fotó kicsinyített forrása: amíg a kép ugyanaz, a csempék alapképe a
/// részeredmény-tárból folytatható (#658).
#[derive(Default)]
struct ForrasTar(Option<(Arc<RgbImage>, PathBuf, Arc<RgbImage>, f64)>);

impl ForrasTar {
    fn forras(&mut self, kerelem: &Kerelem) -> (Arc<RgbImage>, f64) {
        if let Some((eredeti, foto, forras, arany)) = &self.0 {
            if Arc::ptr_eq(eredeti, &kerelem.eredeti) && *foto == kerelem.foto {
                return (Arc::clone(forras), *arany);
            }
        }
        let forras = Arc::new(kicsinyit(&kerelem.eredeti, FORRAS_EL));
        let arany = elonezeti_arany(&forras, &kerelem.foto);
        self.0 = Some((
            Arc::clone(&kerelem.eredeti),
            kerelem.foto.clone(),
            Arc::clone(&forras),
            arany,
        ));
        (forras, arany)
    }
}

/// Sorra kiszámolja a fül csempéit; új üzenetnél abbahagyja, és azt adja vissza. A lánc közös
/// alapképe a `tar` részeredményeiből készül: egy új effekt után csak az az egy lépés fut le.
fn szamol(
    kerelem: &Kerelem,
    be: &Receiver<Option<Kerelem>>,
    eredmeny_ki: &Sender<Eredmeny>,
    tar: &pr_render::reszeredmeny::Reszeredmenyek,
    forrasok: &mut ForrasTar,
) -> Option<Option<Kerelem>> {
    #[cfg(test)]
    assert!(
        !kerelem
            .kulcs
            .lanc
            .contains(crate::szerkeszto_tar::TESZT_OSSZEOMLAS),
        "próbához kért összeomlás"
    );
    let (forras, arany) = forrasok.forras(kerelem);
    let crop = kerelem.kulcs.crop.as_deref();
    // az alapkép hosszú lánca közben érkező új kérés a lépések között megszakítja a számolást
    let ujabb = RefCell::new(None);
    let megszakit = || {
        if ujabb.borrow().is_none() {
            *ujabb.borrow_mut() = be.try_recv().ok();
        }
        ujabb.borrow().is_some()
    };
    let lepesek = tenyleges_lepesek(&kerelem.kulcs.lanc, crop);
    let Some(alap) = tar.alkalmaz(&forras, &lepesek, arany, &megszakit) else {
        return ujabb.into_inner();
    };
    if let Some(ujabb) = ujabb.into_inner() {
        return Some(ujabb);
    }
    let alap = alap.kep;
    let csempek = effekt_katalogus::ful_csempei(kerelem.kulcs.ful);
    for (sorszam, csempe) in csempek.iter().enumerate() {
        let valtozatok = [(false, Some(&csempe.alap)), (true, csempe.shift.as_ref())];
        for (shift, valtozat) in valtozatok {
            let Some(valtozat) = valtozat else { continue };
            if let Ok(ujabb) = be.try_recv() {
                return Some(ujabb);
            }
            let kep = alkalmaz(&alap, valtozat.bejegyzes, None, arany);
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

/// A lánc a `crop=` szerinti vágással, a keretek a kicsinyítés arányában. Az előnézet
/// sosem állhat meg egy hibás láncon: a nem futó lépés kimarad.
fn alkalmaz(kep: &RgbImage, lanc: &str, crop: Option<&str>, arany: f64) -> RgbImage {
    alkalmaz_vagassal(&tenyleges_lepesek(lanc, crop), kep, arany)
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

/// A kicsinyített és a teljes kép hosszabb élének aránya, legfeljebb 1; ismeretlen
/// méretnél 1 (PicasaPy `_elonezeti_arany`). Lemezt olvas, ezért háttérszálról hívható.
pub(crate) fn elonezeti_arany(forras: &RgbImage, foto: &Path) -> f64 {
    image::image_dimensions(foto).map_or(1.0, |(szel, mag)| {
        let teljes = szel.max(mag).max(1);
        (f64::from(forras.width().max(forras.height())) / f64::from(teljes)).min(1.0)
    })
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
    let regi = app.get_nezo_nyitva()
        && effekt_katalogus::regi_effekt_a_lancban(&szerkeszto.borrow().lanc());
    if effekt.get_regi_jelzes() != regi {
        effekt.set_regi_jelzes(regi);
    }
    if !app.get_nezo_nyitva() || ful < effekt_katalogus::ELSO_FUL {
        munkas.elvet();
        return;
    }
    let szerkeszto = szerkeszto.borrow();
    let id = szerkeszto.kep_id();
    let lathato = Some((ful, id, szerkeszto.foto_ut().map(Path::to_owned)));
    if *munkas.lathato.borrow() != lathato {
        munkas.elvet();
        let adatok: Vec<EffektCsempeAdat> = effekt_katalogus::ful_csempei(ful)
            .iter()
            .map(felulet_adat)
            .collect();
        effekt.set_csempek(ModelRc::new(VecModel::from(adatok)));
        *munkas.lathato.borrow_mut() = lathato;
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
        foto: szerkeszto.foto_ut().map(Path::to_owned),
        lanc: szerkeszto.lanc().to_owned(),
        crop: szerkeszto.crop().map(str::to_owned),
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

/// A néző bezárásakor a panel alaphelyzetbe kerül, hogy az új kép az első fülön nyíljon.
pub(crate) fn alaphelyzet(app: &AppWindow) {
    let effekt = app.global::<EffektAllapot>();
    effekt.set_ful(0);
    effekt.set_regi_jelzes(false);
    effekt.set_shift(false);
    effekt.set_csempek(ModelRc::default());
}

/// Beteszi az elkészült csempeképet, ha még a látható fülhöz, képhez és lánchoz szól.
pub(crate) fn erkezett(app: &AppWindow, szerkeszto: &Szerkeszto, csempe: Csempekep) {
    let effekt = app.global::<EffektAllapot>();
    let kulcs = &csempe.kulcs;
    if effekt.get_ful() != kulcs.ful
        || szerkeszto.kep_id() != Some(kulcs.id)
        || szerkeszto.foto_ut() != kulcs.foto.as_deref()
        || szerkeszto.lanc() != kulcs.lanc
        || szerkeszto.crop() != kulcs.crop.as_deref()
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
    if crate::effekt_parameterek::parameterezheto(valtozat.kulcs) {
        return szerkeszto.effekt_piszkozat_kezdese(valtozat.kulcs, valtozat.bejegyzes);
    }
    szerkeszto.lancot_fuz(valtozat.bejegyzes, valtozat.kulcs);
    true
}

#[cfg(test)]
mod tesztek {
    use super::*;
    use crate::kepernyokep::picasapy_referencia_fajl;
    use crate::kepernyokep::racs_tesztek::TesztMappa;
    use image::Rgb;
    use std::collections::BTreeSet;

    const PIROS: Rgb<u8> = Rgb([200, 40, 40]);
    const ZOLD: Rgb<u8> = Rgb([40, 170, 70]);
    /// A kép jobb, illetve bal fele `rect64` alakban.
    const JOBB_FEL: &str = "80000000ffffffff";
    const BAL_FEL: &str = "000000007fffffff";

    /// A 3. fül alapváltozatainak csempeképei egy bal felén piros, jobb felén zöld fotóról,
    /// a megadott vágással és szerkesztési lánccal.
    fn csempekepek(nev: &str, crop: Option<&str>, lanc: &str) -> Result<Vec<Pixelek>, String> {
        let mappa = TesztMappa::uj(nev)?;
        let foto = mappa.0.join("kep.png");
        let eredeti = RgbImage::from_fn(320, 200, |x, _| if x < 160 { PIROS } else { ZOLD });
        eredeti.save(&foto).map_err(|hiba| hiba.to_string())?;
        Ok(hatterszal_kepei(2, lanc, crop, foto, eredeti)
            .into_iter()
            .filter(|csempe| !csempe.shift)
            .map(|csempe| csempe.kep)
            .collect())
    }

    /// A háttérszál számolása egy fülre: minden elküldött csempekép.
    fn hatterszal_kepei(
        ful: i32,
        lanc: &str,
        crop: Option<&str>,
        foto: PathBuf,
        eredeti: RgbImage,
    ) -> Vec<Csempekep> {
        let kerelem = Kerelem {
            kulcs: Kulcs {
                id: 0,
                foto: Some(foto.clone()),
                lanc: lanc.to_owned(),
                crop: crop.map(str::to_owned),
                ful,
            },
            eredeti: Arc::new(eredeti),
            foto,
        };
        let (_kerelem_ki, be) = mpsc::channel();
        let (ki, eredmenyek) = mpsc::channel();
        let tar = pr_render::reszeredmeny::Reszeredmenyek::uj(1 << 24);
        let _ = szamol(&kerelem, &be, &ki, &tar, &mut ForrasTar::default());
        drop(ki);
        eredmenyek
            .iter()
            .filter_map(|eredmeny| match eredmeny {
                Eredmeny::EffektCsempe(csempe) => Some(csempe),
                _ => None,
            })
            .collect()
    }

    /// Azok az effektek, amelyeknek a mintafotón, alapértékkel nincs látható hatásuk, az
    /// indokkal. A PicasaPy ugyanezen a fotón ugyanígy változatlan (mérve 2026-12-16).
    const HATASTALAN: [(&str, &str); 10] = [
        (
            "blur",
            "0,1-es alapérték: a 80 képpontos csempén nem látszik",
        ),
        ("dir_brite", "a csúszkák alapértéke 0"),
        ("dir_sat", "a csúszkák alapértéke 0"),
        ("dir_sharp", "a csúszkák alapértéke 0"),
        ("radtint", "az alapértelmezett fehér árnyalat semleges"),
        ("shadow", "a csúszkák alapértéke 0"),
        ("triple", "a csúszkák alapértéke 0"),
        ("triple2", "a csúszkák alapértéke semleges"),
        ("triple3", "a csúszkák alapértéke 0"),
        ("whitept", "az alapértelmezett fehér fehérpont semleges"),
    ];

    /// Igaz, ha a képpontok legalább 1%-a valamelyik csatornán 4-nél többel tér el.
    fn lathatoan_elter(kep: &Pixelek, eredeti: &RgbImage) -> bool {
        if (kep.szel, kep.mag) != eredeti.dimensions() {
            return true;
        }
        let eltero = kep
            .rgb
            .chunks(3)
            .zip(eredeti.as_raw().chunks(3))
            .filter(|(egyik, masik)| egyik.iter().zip(*masik).any(|(a, b)| a.abs_diff(*b) > 4))
            .count();
        eltero * 100 >= kep.rgb.len() / 3
    }

    #[test]
    fn effekt_minden_csempe_kepe_elter_az_eredetitol() -> Result<(), String> {
        let minta = picasapy_referencia_fajl("picasapy-effektfulek/minta.jpg")?;
        let eredeti = image::open(&minta)
            .map_err(|hiba| hiba.to_string())?
            .into_rgb8();
        let hatas_nelkul = kicsinyit(&kicsinyit(&eredeti, FORRAS_EL), CSEMPE_EL);
        let mut valtozatlan = BTreeSet::new();
        let mut vizsgalt = 0;
        for ful in effekt_katalogus::ELSO_FUL..effekt_katalogus::ELSO_FUL + 4 {
            let csempek = effekt_katalogus::ful_csempei(ful);
            for kesz in hatterszal_kepei(ful, "", None, minta.clone(), eredeti.clone()) {
                let csempe = csempek.get(kesz.sorszam).ok_or("ismeretlen csempe")?;
                vizsgalt += 1;
                if !lathatoan_elter(&kesz.kep, &hatas_nelkul) {
                    valtozatlan.insert(csempe.valtozat(kesz.shift).kulcs);
                }
            }
        }
        let valtozatok: usize = (effekt_katalogus::ELSO_FUL..effekt_katalogus::ELSO_FUL + 4)
            .flat_map(effekt_katalogus::ful_csempei)
            .map(|csempe| 1 + usize::from(csempe.shift.is_some()))
            .sum();
        assert_eq!(vizsgalt, valtozatok, "minden változathoz készül csempekép");
        let kivetelek: BTreeSet<&str> = HATASTALAN.iter().map(|(kulcs, _)| *kulcs).collect();
        assert_eq!(valtozatlan, kivetelek);
        Ok(())
    }

    fn keppont(kep: &Pixelek, x: u32, y: u32) -> Option<[u8; 3]> {
        let eltolas = ((y * kep.szel + x) * 3) as usize;
        kep.rgb.get(eltolas..eltolas + 3)?.try_into().ok()
    }

    /// A szépia csempe egyszínű forrásból várt színe.
    fn szepia(szin: Rgb<u8>) -> Result<[u8; 3], String> {
        let kep = pr_render::alkalmaz("sepia=1;", &RgbImage::from_pixel(4, 4, szin))
            .map_err(|hiba| hiba.to_string())?;
        Ok(kep.get_pixel(1, 1).0)
    }

    #[test]
    fn effekt_csempekep_a_vagott_reszt_mutatja() -> Result<(), String> {
        // a kapott vágás a hatályos, a lánc elavult `crop64` értéke helyett is
        let lanc = format!("crop64=1,{BAL_FEL};");
        let crop = format!("rect64({JOBB_FEL})");
        let kepek = csempekepek("547-vagott", Some(&crop), &lanc)?;
        assert_eq!(kepek.len(), 12);
        for kep in &kepek {
            assert_eq!(
                (kep.szel, kep.mag),
                (64, 80),
                "a vágott rész álló képarányú"
            );
        }
        let vart = szepia(ZOLD)?;
        let szepia_kep = kepek.get(1).ok_or("nincs szépia csempe")?;
        for y in 0..80 {
            // a bal szélső két oszlopba az átméretezés még belekever a pirosból
            for x in 2..64 {
                let kapott = keppont(szepia_kep, x, y).ok_or("kilóg a képpont")?;
                assert!(
                    (0..3).all(|c| kapott[c].abs_diff(vart[c]) <= 2),
                    "({x}, {y}): {kapott:?}, várt {vart:?}"
                );
            }
        }
        Ok(())
    }

    #[test]
    fn effekt_csempekep_vagas_nelkul_a_teljes_kep() -> Result<(), String> {
        // vágás nélkül a lánc `crop64` lépése csak előzmény
        let lanc = format!("crop64=1,{JOBB_FEL};");
        for (nev, lanc) in [("547-ures", String::new()), ("547-elozmeny", lanc)] {
            let kepek = csempekepek(nev, None, &lanc)?;
            let kep = kepek.get(1).ok_or("nincs szépia csempe")?;
            assert_eq!((kep.szel, kep.mag), (80, 50), "{nev}");
            assert_eq!(keppont(kep, 10, 25), Some(szepia(PIROS)?), "{nev}");
            assert_eq!(keppont(kep, 70, 25), Some(szepia(ZOLD)?), "{nev}");
        }
        Ok(())
    }

    #[test]
    fn effekt_a_keretvastagsag_a_csempekephez_igazodik() -> Result<(), String> {
        let kep = RgbImage::from_pixel(64, 48, ZOLD);
        for (teljes, arany, kicsi) in [
            (
                "Border=1,20.000000,5.900000,0.000000,00000000;",
                0.25,
                "Border=1,5.000000,1.000000,0.000000,00000000;",
            ),
            (
                "MuseumMatte=1,25.000000,40.000000,001a0e03;",
                0.1,
                "MuseumMatte=1,2.000000,4.000000,001a0e03;",
            ),
        ] {
            let vart = pr_render::alkalmaz(kicsi, &kep).map_err(|hiba| hiba.to_string())?;
            assert_eq!(alkalmaz(&kep, teljes, None, arany), vart, "{teljes}");
        }
        Ok(())
    }

    /// Egy kérés a háttérszálnak a 3. fülre, a megadott lánccal.
    fn kerelem(eredeti: &Arc<RgbImage>, foto: &Path, lanc: &str) -> Kerelem {
        Kerelem {
            kulcs: Kulcs {
                id: 0,
                foto: Some(foto.to_owned()),
                lanc: lanc.to_owned(),
                crop: None,
                ful: 2,
            },
            eredeti: Arc::clone(eredeti),
            foto: foto.to_owned(),
        }
    }

    #[test]
    fn effekt_az_uj_lepes_utan_a_csempek_alapkepe_csak_egy_lepest_szamol_658() -> Result<(), String>
    {
        let mappa = TesztMappa::uj("658-csempe-tar")?;
        let foto = mappa.0.join("kep.png");
        let eredeti = Arc::new(RgbImage::from_fn(320, 200, |x, y| {
            Rgb([(x % 256) as u8, (y % 256) as u8, 90])
        }));
        eredeti.save(&foto).map_err(|hiba| hiba.to_string())?;
        let tar = pr_render::reszeredmeny::Reszeredmenyek::uj(1 << 24);
        let mut forrasok = ForrasTar::default();
        let (_kerelem_ki, be) = mpsc::channel();
        let mut elozo = 0;
        for (lanc, vart_lepes) in [
            ("sepia=1;bw=1;warm=1;", 3),
            ("sepia=1;bw=1;warm=1;Invert=1;", 1),
            ("sepia=1;bw=1;warm=1;", 0),
            ("sepia=1;bw=1;", 0),
        ] {
            let (ki, eredmenyek) = mpsc::channel();
            let _ = szamol(
                &kerelem(&eredeti, &foto, lanc),
                &be,
                &ki,
                &tar,
                &mut forrasok,
            );
            drop(ki);
            assert_eq!(tar.szamolt_lepesek() - elozo, vart_lepes, "{lanc}");
            elozo = tar.szamolt_lepesek();
            // a tárból folytatott csempekép ugyanaz, mint a teljes lánc újraszámolásával
            let forras = kicsinyit(&eredeti, FORRAS_EL);
            let alap = alkalmaz(&forras, lanc, None, elonezeti_arany(&forras, &foto));
            let vart = Pixelek::from(kicsinyit(
                &alkalmaz(&alap, "sepia=1;", None, 1.0),
                CSEMPE_EL,
            ));
            let szepia = eredmenyek
                .iter()
                .find_map(|eredmeny| match eredmeny {
                    Eredmeny::EffektCsempe(csempe) if csempe.sorszam == 1 && !csempe.shift => {
                        Some(csempe.kep)
                    }
                    _ => None,
                })
                .ok_or("nincs szépia csempe")?;
            assert_eq!(szepia.rgb, vart.rgb, "{lanc}");
        }
        Ok(())
    }

    #[test]
    fn effekt_az_osszeomlo_csempeszamolas_utan_a_szal_tovabb_dolgozik_658() -> Result<(), String> {
        let mappa = TesztMappa::uj("658-csempe-osszeomlas")?;
        let foto = mappa.0.join("kep.png");
        let eredeti = Arc::new(RgbImage::from_pixel(64, 48, ZOLD));
        eredeti.save(&foto).map_err(|hiba| hiba.to_string())?;
        let (ki, eredmenyek) = mpsc::channel();
        let (feldolgozva_ki, feldolgozva) = mpsc::channel();
        let munkas = CsempeMunkas::indit_figyelve(ki, move |osszeomlott| {
            let _ = feldolgozva_ki.send(osszeomlott);
        });
        let varakozas = std::time::Duration::from_secs(60);
        let osszeomlo = kerelem(&eredeti, &foto, crate::szerkeszto_tar::TESZT_OSSZEOMLAS);
        munkas
            .ki
            .send(Some(osszeomlo))
            .map_err(|_| "a csempeszál nem fogad kérést".to_owned())?;
        // a szál maga jelzi, hogy túl van az összeomló kérésen: a következő kérés csak ezután
        // megy, így nem írhatja felül, és az összeomlás biztosan megtörtént
        assert_eq!(
            feldolgozva.recv_timeout(varakozas),
            Ok(true),
            "az első kérés számolásának össze kell omlania"
        );
        assert!(
            eredmenyek.try_recv().is_err(),
            "az összeomlott kérés nem ad csempeképet"
        );
        munkas
            .ki
            .send(Some(kerelem(&eredeti, &foto, "sepia=1;")))
            .map_err(|_| "a csempeszál az összeomlás után nem fogad kérést".to_owned())?;
        let elso = eredmenyek
            .recv_timeout(varakozas)
            .map_err(|hiba| format!("az összeomlás után nem készült csempekép: {hiba}"))?;
        assert!(matches!(elso, Eredmeny::EffektCsempe(csempe) if csempe.kulcs.lanc == "sepia=1;"));
        assert_eq!(
            feldolgozva.recv_timeout(varakozas),
            Ok(false),
            "a következő kérés számolása épen lefut"
        );
        Ok(())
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

    #[test]
    fn tdd550_parameterezheto_csempe_nem_rogzit_azonnal() {
        let mut szerkeszto = Szerkeszto::betolt(0, "autocolor=1;".to_owned());

        assert!(kattintas(&mut szerkeszto, 3, 2, false));
        assert!(szerkeszto.effekt_piszkozat_aktiv());
        assert_eq!(
            szerkeszto.lanc(),
            "autocolor=1;",
            "a Holga-szerű csempe előbb a paraméterpanelt nyissa meg, ne írja a láncot"
        );
    }
}
