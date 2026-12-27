//! A kétképes néző (A/B és A/A, #955) bekötése: módváltás, fókusz, a félbehagyott
//! szerkesztés kérdése és az A/A kilépés kapuja. A nézett kép (`nezett`) mindig a kijelölt
//! fél, ezért a szerkesztő és a mentés útja változatlan: csak a kijelölt kép szakasza íródik.

use std::cell::RefCell;
use std::path::{Path, PathBuf};
use std::rc::Rc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::Sender;
use std::sync::Arc;

use slint::{ComponentHandle, Weak};

use super::super::allapotsor::StatusPrioritas;
use crate::beallitas_tar::{self, BeallitasIro};
use crate::felulet_generalt::KetkepAllapot;
use crate::mappalista_nezet::TaroltErtek;
use crate::munkasok::Eredmeny;
use crate::racsmodell::Allapot;
use crate::szerkeszto::Szerkeszto;
use crate::szerkeszto_munkas::SzerkesztoMunkas;
use crate::{AppWindow, SzovegAllapot, VagasAllapot, VorosszemAllapot};

#[path = "ketkep.rs"]
mod logika;
#[path = "ketkep_masik_fel.rs"]
mod masik_fel;

use logika::{aa_dontes, kezdo_masik, AaDontes, Fel, Mod};

const KULCS_ESZKOZ_NE_KERDEZZEN: &str = "confirm/DoNotAskOnEndEditModality/remember";
const KULCS_AA_NE_KERDEZZEN: &str = "confirm/DoNotAskOnEnd2Up/remember";

/// Egy fél szerkesztése: a `filters=` lánc és a `crop=` érték.
#[derive(Clone, Debug, PartialEq, Eq)]
struct Lanc {
    lanc: String,
    crop: Option<String>,
}

impl Lanc {
    fn a_szerkesztobol(szerkeszto: &Szerkeszto) -> Self {
        Self {
            lanc: szerkeszto.lanc().to_owned(),
            crop: szerkeszto.crop().map(str::to_owned),
        }
    }

    fn kulcs(&self) -> String {
        format!("{}|{}", self.lanc, self.crop.as_deref().unwrap_or(""))
    }
}

/// A futó A/A munkamenet: a belépéskori lánc és a nem kijelölt, csak memóriában álló fél.
#[derive(Clone)]
struct AaMenet {
    ut: PathBuf,
    kiindulas: Lanc,
    masik: Lanc,
}

/// Ami a kérdésre adott válasz után történik.
#[derive(Clone, Copy)]
enum Folytatas {
    Mod(i32),
    Fokusz,
    Lapozas(usize),
    Bezaras,
}

/// A kétképes nézet állása a felület szálán: csak egyszerű adat.
#[derive(Default)]
struct Allas {
    /// A bal (felső) kép, amíg a jobb fél a kijelölt; bal fókusznál a nézett kép az.
    elso: Option<PathBuf>,
    /// A jobb (alsó) kép, ha már elvált a bal szomszédjától (PicasaPy `masodikIndex`).
    masik: Option<PathBuf>,
    aa: Option<AaMenet>,
    folytatas: Option<Folytatas>,
    rajz: masik_fel::Rajzolo,
    ne_kerdezzen_eszkoz: Arc<AtomicBool>,
    ne_kerdezzen_aa: Arc<AtomicBool>,
    betoltve: Arc<AtomicBool>,
}

thread_local! {
    static ALLAS: RefCell<Allas> = RefCell::default();
}

/// A visszahívások közös eszközei.
struct Kornyezet {
    app: Weak<AppWindow>,
    allapot: Rc<RefCell<Allapot>>,
    szerkeszto: Rc<RefCell<Szerkeszto>>,
    munkas: Option<SzerkesztoMunkas>,
    ki: Sender<Eredmeny>,
    prioritas: StatusPrioritas,
    iro: Option<Rc<BeallitasIro>>,
}

/// A kétképes nézet visszahívásai; a tárolt "ne kérdezzen" jelölőket háttérszál olvassa.
pub(super) fn bekot(
    app: &AppWindow,
    allapot: &Rc<RefCell<Allapot>>,
    szerkeszto: &Rc<RefCell<Szerkeszto>>,
    munkas: Option<SzerkesztoMunkas>,
    (ki, prioritas, iro): (
        &Sender<Eredmeny>,
        &StatusPrioritas,
        Option<Rc<BeallitasIro>>,
    ),
) {
    ALLAS.with(|allas| *allas.borrow_mut() = Allas::default());
    if let Some(iro) = iro.as_deref() {
        jelolok_betoltese(iro.mappa().to_path_buf());
    }
    let k = Rc::new(Kornyezet {
        app: app.as_weak(),
        allapot: Rc::clone(allapot),
        szerkeszto: Rc::clone(szerkeszto),
        munkas,
        ki: ki.clone(),
        prioritas: Rc::clone(prioritas),
        iro,
    });
    let global = app.global::<KetkepAllapot>();
    let kerve = Rc::clone(&k);
    global.on_kerve(move |mit| {
        let Some(app) = kerve.app.upgrade() else {
            return;
        };
        match mit {
            0..=2 => mod_keres(&kerve, &app, mit),
            3 => fokusz_keres(&kerve, &app),
            _ => elrendezes_valtas(&app),
        }
    });
    let valasz = Rc::clone(&k);
    global.on_valasz(move |gomb| {
        let Some(app) = valasz.app.upgrade() else {
            return;
        };
        valaszt(&valasz, &app, gomb);
    });
    global.on_kerdez(move |id| {
        let Some(app) = k.app.upgrade() else {
            return false;
        };
        let folytatas = usize::try_from(id).map_or(Folytatas::Bezaras, Folytatas::Lapozas);
        !aa_kapu(&k, &app, folytatas)
    });
}

fn jelolok_betoltese(gyorstar: PathBuf) {
    let (eszkoz, aa, betoltve) = ALLAS.with(|allas| {
        let allas = allas.borrow();
        (
            Arc::clone(&allas.ne_kerdezzen_eszkoz),
            Arc::clone(&allas.ne_kerdezzen_aa),
            Arc::clone(&allas.betoltve),
        )
    });
    std::thread::spawn(move || {
        let igaz = |kulcs| beallitas_tar::ertek(&gyorstar, kulcs).as_deref() == Some("true");
        eszkoz.store(igaz(KULCS_ESZKOZ_NE_KERDEZZEN), Ordering::Relaxed);
        aa.store(igaz(KULCS_AA_NE_KERDEZZEN), Ordering::Relaxed);
        betoltve.store(true, Ordering::Release);
    });
}

/// A próbák ezzel várják meg a tárolt jelölők beolvasását.
#[cfg(test)]
pub(crate) fn jelolok_betoltve() -> bool {
    ALLAS.with(|allas| allas.borrow().betoltve.load(Ordering::Acquire))
}

/// Az A/A nézet képváltás és bezárás előtt kérdezhet; `true`, ha a hívó várjon.
pub(super) fn kerdez(app: &AppWindow, id: Option<usize>) -> bool {
    let id = id.and_then(|id| i32::try_from(id).ok()).unwrap_or(-1);
    app.global::<KetkepAllapot>().invoke_kerdez(id)
}

/// A néző bezárása után: az elrendezés megmarad (mint a PicasaPy-ban), a képpár nem.
pub(super) fn nezo_bezarva(app: &AppWindow) {
    ALLAS.with(|allas| {
        let mut allas = allas.borrow_mut();
        allas.elso = None;
        allas.masik = None;
        allas.aa = None;
        allas.folytatas = None;
        allas.rajz.felejt();
    });
    let global = app.global::<KetkepAllapot>();
    global.set_jobb_fokusz(false);
    global.set_kerdes(0);
    global.set_masik_kep(slint::Image::default());
}

fn mod_most(app: &AppWindow) -> Mod {
    Mod::sorszambol(app.global::<KetkepAllapot>().get_nezet())
}

/// A kép mappán belüli következő (a végén előző) szomszédja, ami a második fél kezdő képe.
fn szomszed_kep(allapot: &Allapot, id: usize) -> usize {
    let szomszed = |eltolas: isize| {
        allapot
            .foto_helye(id)
            .and_then(|hely| hely.checked_add_signed(eltolas))
            .and_then(|hely| allapot.foto_a_helyen(hely))
            .filter(|&cel| super::filmszalag::azonos_mappaban(allapot, id, cel))
    };
    kezdo_masik(id, szomszed(1), szomszed(-1))
}

fn id_ut(allapot: &Allapot, ut: Option<&Path>) -> Option<usize> {
    ut.and_then(|ut| allapot.foto_id_ut(ut))
}

/// A bal (felső) és a jobb (alsó) kép az A/B nézetben.
fn ab_par(app: &AppWindow, allapot: &Allapot) -> Option<(usize, usize)> {
    let nezett = allapot.nezett?;
    ALLAS.with(|allas| {
        let allas = allas.borrow();
        if app.global::<KetkepAllapot>().get_jobb_fokusz() {
            let bal = id_ut(allapot, allas.elso.as_deref()).unwrap_or(nezett);
            Some((bal, nezett))
        } else {
            let jobb = id_ut(allapot, allas.masik.as_deref())
                .unwrap_or_else(|| szomszed_kep(allapot, nezett));
            Some((nezett, jobb))
        }
    })
}

/// A filmszalag kétképes A/B nézetben a bal kép köré áll, a jobbét külön jelöli.
pub(super) fn filmszalag_par(app: &AppWindow, allapot: &Allapot) -> Option<(usize, usize)> {
    (mod_most(app) == Mod::Ab)
        .then(|| ab_par(app, allapot))
        .flatten()
}

/// A jobb képet megjegyzi, ha már nem a bal szomszédja: onnantól nem követi a bal lapozását.
fn jobb_megjegyzese(allapot: &Allapot, bal: usize, jobb: usize) {
    let ut = allapot.fotok.get(jobb).map(|foto| foto.ut.clone());
    ALLAS.with(|allas| {
        let mut allas = allas.borrow_mut();
        if allas.masik.is_some() || jobb != szomszed_kep(allapot, bal) {
            allas.masik = ut;
        }
    });
}

fn mod_keres(k: &Kornyezet, app: &AppWindow, uj: i32) {
    let global = app.global::<KetkepAllapot>();
    if uj == global.get_nezet() || global.get_kerdes() != 0 || k.allapot.borrow().nezett.is_none() {
        return;
    }
    if aa_kapu(k, app, Folytatas::Mod(uj)) {
        mod_tovabb(k, app, uj);
    }
}

/// Az A/A kapu utáni rész: kétképes nézetbe lépve a félbehagyott eszköz kérdése jön.
fn mod_tovabb(k: &Kornyezet, app: &AppWindow, uj: i32) {
    if uj == 0 || eszkoz_kapu(k, app, Folytatas::Mod(uj), false) {
        mod_alkalmaz(k, app, uj);
    }
}

fn mod_alkalmaz(k: &Kornyezet, app: &AppWindow, uj: i32) {
    let global = app.global::<KetkepAllapot>();
    let (nezett, cel) = {
        let allapot = k.allapot.borrow();
        let Some(nezett) = allapot.nezett else { return };
        let bal = match ab_par(app, &allapot).filter(|_| mod_most(app) == Mod::Ab) {
            Some((bal, jobb)) => {
                jobb_megjegyzese(&allapot, bal, jobb);
                bal
            }
            None => nezett,
        };
        let cel = if uj == 1 && global.get_jobb_fokusz() {
            let jobb = ALLAS.with(|allas| {
                let mut allas = allas.borrow_mut();
                allas.elso = allapot.fotok.get(bal).map(|foto| foto.ut.clone());
                id_ut(&allapot, allas.masik.as_deref())
            });
            jobb.unwrap_or_else(|| szomszed_kep(&allapot, bal))
        } else {
            bal
        };
        (nezett, cel)
    };
    // az elhagyott nézet másik képe nem villanhat fel az újban
    global.set_masik_kep(slint::Image::default());
    ALLAS.with(|allas| allas.borrow_mut().rajz.felejt());
    global.set_nezet(uj);
    if cel == nezett {
        super::filmszalag_frissites(app, &k.allapot);
    } else {
        kepet_megnyit(k, app, cel);
    }
}

fn kepet_megnyit(k: &Kornyezet, app: &AppWindow, id: usize) {
    crate::nezo_eszkuz::eszkoz_lapozas_elott(app);
    super::megnyitas_frissitessel(app, &k.allapot, id, &k.ki, &k.prioritas, &k.szerkeszto);
}

fn elrendezes_valtas(app: &AppWindow) {
    let global = app.global::<KetkepAllapot>();
    if global.get_nezet() != 0 && global.get_kerdes() == 0 {
        global.set_fuggoleges(!global.get_fuggoleges());
    }
}

fn fokusz_keres(k: &Kornyezet, app: &AppWindow) {
    let global = app.global::<KetkepAllapot>();
    if global.get_nezet() == 0 || global.get_kerdes() != 0 {
        return;
    }
    if eszkoz_kapu(k, app, Folytatas::Fokusz, true) {
        fokusz_csere(k, app);
    }
}

fn fokusz_csere(k: &Kornyezet, app: &AppWindow) {
    let global = app.global::<KetkepAllapot>();
    let jobb_volt = global.get_jobb_fokusz();
    let eddigi = app.get_nezo_kijelzo();
    match mod_most(app) {
        Mod::Ab => {
            let cel = {
                let allapot = k.allapot.borrow();
                let Some((bal, jobb)) = ab_par(app, &allapot) else {
                    return;
                };
                jobb_megjegyzese(&allapot, bal, jobb);
                let elso = allapot.fotok.get(bal).map(|foto| foto.ut.clone());
                ALLAS.with(|allas| {
                    allas.borrow_mut().elso = elso.filter(|_| !jobb_volt);
                });
                if jobb_volt {
                    bal
                } else {
                    jobb
                }
            };
            kep_at_a_masik_felre(app, eddigi);
            global.set_jobb_fokusz(!jobb_volt);
            if k.allapot.borrow().nezett == Some(cel) {
                super::filmszalag_frissites(app, &k.allapot);
            } else {
                kepet_megnyit(k, app, cel);
            }
        }
        Mod::Aa => {
            kep_at_a_masik_felre(app, eddigi);
            global.set_jobb_fokusz(!jobb_volt);
            aa_csere(k, app);
        }
        Mod::Egy => {}
    }
}

/// Az eddig kijelölt kép azonnal a másik félre kerül; a háttérrajz majd felülírja.
fn kep_at_a_masik_felre(app: &AppWindow, kep: slint::Image) {
    app.global::<KetkepAllapot>().set_masik_kep(kep);
    ALLAS.with(|allas| allas.borrow_mut().rajz.felejt());
}

/// Az A/A fókuszváltás a két láncot cseréli: a kijelölt kerül az ini-be és a panelre.
fn aa_csere(k: &Kornyezet, app: &AppWindow) {
    let eddigi = Lanc::a_szerkesztobol(&k.szerkeszto.borrow());
    let uj = ALLAS.with(|allas| {
        let mut allas = allas.borrow_mut();
        let menet = allas.aa.as_mut()?;
        (menet.masik != eddigi).then(|| std::mem::replace(&mut menet.masik, eddigi))
    });
    if let Some(uj) = uj {
        lancot_beir(k, app, uj);
    }
}

/// A kijelölt kép láncát cseréli: ment, újratölti a szerkesztőt és újrarajzol.
fn lancot_beir(k: &Kornyezet, app: &AppWindow, uj: Lanc) {
    let Some(munkas) = k.munkas.as_ref() else {
        return;
    };
    let (Some(id), Some(foto)) = ({
        let allapot = k.allapot.borrow();
        let id = allapot.nezett;
        (id, id.and_then(|id| allapot.fotok.get(id).cloned()))
    }) else {
        return;
    };
    let (verzio, eredeti) = {
        let mut sz = k.szerkeszto.borrow_mut();
        let Some(eredeti) = sz.elonezet() else { return };
        sz.kep_betoltve_vagassal(
            id,
            uj.lanc.clone(),
            uj.crop.clone(),
            Some(foto.ut.clone()),
            eredeti.clone(),
        );
        super::nezo_vagas_felulet::vagas_allapot_szinkron(app, &mut sz, Some(munkas));
        super::frissit_effekt_param_panel(app, &sz);
        app.set_szerkeszto_allapot(sz.feluleti_allapot());
        (sz.verzio(), eredeti)
    };
    let sorszam = k.allapot.borrow_mut().szerkesztes_mentese_kerve(
        &foto.ut,
        uj.lanc.clone(),
        uj.crop.clone(),
    );
    munkas.render(id, verzio, eredeti, uj.lanc.clone(), uj.crop.clone());
    munkas.mentes(id, &foto, sorszam, uj.lanc, uj.crop);
}

/// `true`, ha a hívó most folytathat; különben az ütközés ablaka nyílt meg, és a
/// folytatás a válaszra vár.
fn aa_kapu(k: &Kornyezet, app: &AppWindow, folytatas: Folytatas) -> bool {
    if mod_most(app) != Mod::Aa {
        return true;
    }
    let global = app.global::<KetkepAllapot>();
    if global.get_kerdes() != 0 {
        return false;
    }
    let Some(menet) = ALLAS.with(|allas| allas.borrow().aa.clone()) else {
        return true;
    };
    let szerkeszto = Lanc::a_szerkesztobol(&k.szerkeszto.borrow());
    let (aktiv, elso, masodik) = if global.get_jobb_fokusz() {
        (Fel::Masodik, &menet.masik, &szerkeszto)
    } else {
        (Fel::Elso, &szerkeszto, &menet.masik)
    };
    let ne = ALLAS.with(|allas| allas.borrow().ne_kerdezzen_aa.load(Ordering::Relaxed));
    let dontes = aa_dontes(
        &menet.kiindulas.kulcs(),
        &elso.kulcs(),
        &masodik.kulcs(),
        aktiv,
        ne,
    );
    match dontes {
        AaDontes::Nincs => {
            ALLAS.with(|allas| allas.borrow_mut().aa = None);
            true
        }
        AaDontes::Megtart(fel) => {
            aa_megtart(k, app, fel);
            true
        }
        AaDontes::Kerdes => {
            ALLAS.with(|allas| allas.borrow_mut().folytatas = Some(folytatas));
            kerdest_nyit(app, 3);
            false
        }
    }
}

/// A kijelölt fél lánca már az ini-ben áll; a memóriás felet ki kell írni.
fn aa_megtart(k: &Kornyezet, app: &AppWindow, fel: Fel) {
    let aktiv = if app.global::<KetkepAllapot>().get_jobb_fokusz() {
        Fel::Masodik
    } else {
        Fel::Elso
    };
    let menet = ALLAS.with(|allas| allas.borrow_mut().aa.take());
    if let Some(menet) = menet.filter(|_| fel != aktiv) {
        lancot_beir(k, app, menet.masik);
    }
}

fn kerdest_nyit(app: &AppWindow, kerdes: i32) {
    let global = app.global::<KetkepAllapot>();
    global.set_ne_kerdezzen(false);
    global.set_fokusz(-1);
    global.set_kerdes(kerdes);
}

/// Nyitott és módosult-e a modális eszköz (PicasaPy `_nyitottEszkozModosult`).
fn eszkoz_modosult(app: &AppWindow, szerkeszto: &Szerkeszto) -> bool {
    match szerkeszto.aktiv_eszkoz() {
        "crop" => vagas_modosult(app, szerkeszto),
        "retouch" => {
            szerkeszto.retouch_alkalmazhato() || app.get_szerkeszto_allapot().retouch_cel_van
        }
        "text" => app.global::<SzovegAllapot>().get_van_hely(),
        "redeye" => slint::Model::row_count(&app.global::<VorosszemAllapot>().get_regiok()) > 0,
        _ => false,
    }
}

/// A vágás akkor módosult, ha a kijelölés eltér a megnyitáskoritól (a mentett vágástól).
fn vagas_modosult(app: &AppWindow, szerkeszto: &Szerkeszto) -> bool {
    let vagas = app.global::<VagasAllapot>();
    let most = vagas.get_sel_van().then(|| {
        [
            vagas.get_sel_bal(),
            vagas.get_sel_felso(),
            vagas.get_sel_szel(),
            vagas.get_sel_mag(),
        ]
    });
    let nyito = szerkeszto.hatalyos_keret().map(|keret| {
        [
            keret.bal as f32,
            keret.felso as f32,
            keret.szelesseg() as f32,
            keret.magassag() as f32,
        ]
    });
    match (most, nyito) {
        (None, None) => false,
        (Some(most), Some(nyito)) => most
            .iter()
            .zip(nyito)
            .any(|(egy, masik)| (egy - masik).abs() > 0.001),
        _ => true,
    }
}

/// `true`, ha a hívó most folytathat. Módosítatlan eszköz csendben, elvetéssel zárul.
fn eszkoz_kapu(k: &Kornyezet, app: &AppWindow, folytatas: Folytatas, megsevel: bool) -> bool {
    let modosult = eszkoz_modosult(app, &k.szerkeszto.borrow());
    if !modosult {
        eszkoz_lezar(k, app, false);
        return true;
    }
    if ALLAS.with(|allas| allas.borrow().ne_kerdezzen_eszkoz.load(Ordering::Relaxed)) {
        eszkoz_lezar(k, app, true);
        return true;
    }
    ALLAS.with(|allas| allas.borrow_mut().folytatas = Some(folytatas));
    kerdest_nyit(app, if megsevel { 2 } else { 1 });
    false
}

/// A nyitott eszközt a saját Alkalmaz vagy Mégse útján zárja le.
fn eszkoz_lezar(k: &Kornyezet, app: &AppWindow, alkalmaz: bool) {
    let eszkoz = k.szerkeszto.borrow().aktiv_eszkoz().to_owned();
    let vagas = app.global::<VagasAllapot>();
    match eszkoz.as_str() {
        "crop" if alkalmaz && vagas.get_sel_van() => vagas.invoke_elfogad(
            vagas.get_sel_bal(),
            vagas.get_sel_felso(),
            vagas.get_sel_bal() + vagas.get_sel_szel(),
            vagas.get_sel_felso() + vagas.get_sel_mag(),
            false,
        ),
        "crop" | "tilt" => {
            app.invoke_szerkeszto_esemeny(format!("{eszkoz}-cancel").into(), 0.0);
        }
        "retouch" | "text" | "redeye" => {
            let muvelet = if alkalmaz { "apply" } else { "cancel" };
            app.invoke_szerkeszto_esemeny(format!("{eszkoz}-{muvelet}").into(), 0.0);
        }
        _ => {}
    }
}

/// A kérdésablak gombja: 1-2 ablakon alkalmaz/elvet/mégse, a 3-ason bal/jobb/mégse.
fn valaszt(k: &Kornyezet, app: &AppWindow, gomb: i32) {
    let global = app.global::<KetkepAllapot>();
    let kerdes = global.get_kerdes();
    if kerdes == 0 {
        return;
    }
    let ne_kerdezzen = global.get_ne_kerdezzen();
    global.set_kerdes(0);
    let folytatas = ALLAS.with(|allas| allas.borrow_mut().folytatas.take());
    if gomb == 2 {
        return;
    }
    if ne_kerdezzen {
        jelolot_ment(k, kerdes);
    }
    if kerdes == 3 {
        let fel = if gomb == 0 { Fel::Elso } else { Fel::Masodik };
        aa_megtart(k, app, fel);
    } else {
        eszkoz_lezar(k, app, gomb == 0);
    }
    match folytatas {
        Some(Folytatas::Mod(uj)) if kerdes == 3 => mod_tovabb(k, app, uj),
        Some(Folytatas::Mod(uj)) => mod_alkalmaz(k, app, uj),
        Some(Folytatas::Fokusz) => fokusz_csere(k, app),
        Some(Folytatas::Lapozas(id)) => kepet_megnyit(k, app, id),
        Some(Folytatas::Bezaras) => app.invoke_vissza(),
        None => {}
    }
}

fn jelolot_ment(k: &Kornyezet, kerdes: i32) {
    let (kulcs, jelolo) = ALLAS.with(|allas| {
        let allas = allas.borrow();
        if kerdes == 3 {
            (KULCS_AA_NE_KERDEZZEN, Arc::clone(&allas.ne_kerdezzen_aa))
        } else {
            (
                KULCS_ESZKOZ_NE_KERDEZZEN,
                Arc::clone(&allas.ne_kerdezzen_eszkoz),
            )
        }
    });
    jelolo.store(true, Ordering::Relaxed);
    if let Some(iro) = k.iro.as_deref() {
        iro.ment(vec![(kulcs, TaroltErtek::Logikai(true))]);
    }
}

/// A felület ütemében: az A/A munkamenet indítása és a nem kijelölt fél képe.
pub(super) fn utem(app: &AppWindow, allapot: &RefCell<Allapot>, szerkeszto: &RefCell<Szerkeszto>) {
    let kesz = ALLAS.with(|allas| allas.borrow_mut().rajz.kesz());
    if let Some(kep) = kesz {
        app.global::<KetkepAllapot>().set_masik_kep(kep);
    }
    if !app.get_nezo_nyitva() || mod_most(app) == Mod::Egy {
        ALLAS.with(|allas| allas.borrow_mut().rajz.felejt());
        return;
    }
    if mod_most(app) == Mod::Aa {
        aa_inditas(&allapot.borrow(), &szerkeszto.borrow());
    }
    if let Some((ut, lanc)) = masik_tartalma(app, &allapot.borrow()) {
        let meret = masik_fel::Keret::a_felulettol(app);
        ALLAS.with(|allas| allas.borrow_mut().rajz.kerd(ut, lanc, meret));
    }
}

/// Az A/A munkamenet a betöltött kép láncával indul; mindkét fél ebből.
fn aa_inditas(allapot: &Allapot, szerkeszto: &Szerkeszto) {
    let Some(foto) = allapot.nezett.and_then(|id| allapot.fotok.get(id)) else {
        return;
    };
    if szerkeszto.kep_id() != allapot.nezett
        || szerkeszto.foto_ut() != Some(foto.ut.as_path())
        || szerkeszto.elonezet().is_none()
    {
        return;
    }
    ALLAS.with(|allas| {
        let mut allas = allas.borrow_mut();
        if allas.aa.as_ref().is_some_and(|menet| menet.ut == foto.ut) {
            return;
        }
        let lanc = Lanc::a_szerkesztobol(szerkeszto);
        allas.aa = Some(AaMenet {
            ut: foto.ut.clone(),
            kiindulas: lanc.clone(),
            masik: lanc,
        });
    });
}

/// A nem kijelölt fél képe és lánca; `None` láncnál a háttérszál az ini-ből olvassa.
fn masik_tartalma(app: &AppWindow, allapot: &Allapot) -> Option<(PathBuf, masik_fel::Valtozat)> {
    let id = match mod_most(app) {
        Mod::Ab => {
            let (bal, jobb) = ab_par(app, allapot)?;
            if app.global::<KetkepAllapot>().get_jobb_fokusz() {
                bal
            } else {
                jobb
            }
        }
        Mod::Aa => allapot.nezett?,
        Mod::Egy => return None,
    };
    let ut = allapot.fotok.get(id)?.ut.clone();
    let memoria = (mod_most(app) == Mod::Aa)
        .then(|| ALLAS.with(|allas| allas.borrow().aa.clone()))
        .flatten()
        .map(|menet| (menet.masik.lanc, menet.masik.crop));
    let lanc = memoria.or_else(|| allapot.fuggoben_levo_szerkesztes(&ut));
    Some((ut, lanc))
}
