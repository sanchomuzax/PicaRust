//! A kétképes néző (A/B és A/A, #955) bekötése: módváltás, fókusz, lapozás és a kérdések.
//! A nézett kép (`nezett`) mindig a kijelölt fél, ezért a szerkesztő és a mentés útja
//! változatlan: csak a kijelölt kép szakasza íródik.

use std::cell::RefCell;
use std::path::{Path, PathBuf};
use std::rc::Rc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::Sender;
use std::sync::Arc;

use slint::{ComponentHandle, Weak};

use super::super::allapotsor::StatusPrioritas;
use super::super::importalas_felulet::bezarast_visszatart;
use crate::beallitas_tar::{self, BeallitasIro};
use crate::felulet_generalt::{ImportalasAllapot, KetkepAllapot, NezoNagyitasAllapot};
use crate::mappalista_nezet::TaroltErtek;
use crate::munkasok::Eredmeny;
use crate::racsmodell::Allapot;
use crate::szerkeszto::Szerkeszto;
use crate::szerkeszto_munkas::SzerkesztoMunkas;
use crate::{naplo, AppWindow, GyorsNezoAllapot};

#[path = "ketkep_aa.rs"]
mod aa;
#[path = "ketkep_eszkoz.rs"]
mod eszkoz;
#[path = "ketkep.rs"]
mod logika;
#[path = "ketkep_masik_fel.rs"]
mod masik_fel;

use logika::{kezdo_masik, Fel, Mod};

const KULCS_ESZKOZ_NE_KERDEZZEN: &str = "confirm/DoNotAskOnEndEditModality/remember";
const KULCS_AA_NE_KERDEZZEN: &str = "confirm/DoNotAskOnEnd2Up/remember";

/// A `kerdez` visszahívás kódjai a képváltáson (a kép sorszáma) és a néző bezárásán (-1) kívül.
pub(crate) const ABLAKZARAS: i32 = -2;
pub(crate) const KILEPES: i32 = -3;

/// Ami a kérdésre adott válasz után történik.
enum Folytatas {
    Mod(i32),
    Fokusz,
    /// A kért kép útvonala és az addig észlelt átnevezések száma: a sorszáma közben változhat.
    Lapozas(PathBuf, usize),
    Bezaras,
    Ablakzaras,
    Kilepes,
}

/// A kétképes nézet állása a felület szálán: csak egyszerű adat.
#[derive(Default)]
struct Allas {
    /// A bal (felső) kép, amíg a jobb fél a kijelölt; bal fókusznál a nézett kép az.
    elso: Option<PathBuf>,
    /// A jobb (alsó) kép, ha már elvált a bal szomszédjától (PicasaPy `masodikIndex`).
    masik: Option<PathBuf>,
    aa: Option<aa::Menet>,
    folytatas: Option<Folytatas>,
    fokusz_var: Option<bool>,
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

impl Kornyezet {
    fn eszkozok<'a>(&'a self, app: &'a AppWindow) -> aa::Eszkozok<'a> {
        aa::Eszkozok {
            app,
            allapot: &self.allapot,
            szerkeszto: &self.szerkeszto,
            munkas: self.munkas.as_ref(),
        }
    }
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
    let kiirt = Rc::clone(&k);
    global.on_mentes_kesz(move |sikeres| {
        let Some(app) = kiirt.app.upgrade() else {
            return;
        };
        if aa::mentes_eredmenye(&kiirt, &app, sikeres) {
            let folytatas = ALLAS.with(|allas| allas.borrow_mut().folytatas.take());
            folytat(&kiirt, &app, folytatas, true);
        }
    });
    global.on_kerdez(move |kod| {
        k.app
            .upgrade()
            .is_some_and(|app| kerdez_kerelem(&k, &app, kod))
    });
}

/// Egy szerkesztés mentésének eredménye: ha a megtartott memóriás félé, a kapu folytatódik.
pub(super) fn mentes_erkezett(app: &AppWindow, sorszam: u64, sikeres: bool) {
    if aa::ra_var(sorszam) {
        app.global::<KetkepAllapot>().invoke_mentes_kesz(sikeres);
    }
}

/// `true`, ha az A/A kapu feltartja a hívót; a folytatás a válasszal vagy a kiírással jön.
fn kerdez_kerelem(k: &Kornyezet, app: &AppWindow, kod: i32) -> bool {
    let kep = usize::try_from(kod).ok();
    let folytatas = match (kep, kod) {
        (Some(id), _) => {
            let allapot = k.allapot.borrow();
            let Some(foto) = allapot.fotok.get(id) else {
                return false;
            };
            Folytatas::Lapozas(foto.ut.clone(), allapot.atnevezesek_szama())
        }
        (None, ABLAKZARAS) => Folytatas::Ablakzaras,
        (None, KILEPES) => Folytatas::Kilepes,
        _ => Folytatas::Bezaras,
    };
    if !aa::kapu(k, app, folytatas) {
        return true;
    }
    if let Some(id) = kep {
        jobb_rogzitese(app, &k.allapot.borrow(), id);
    }
    false
}

/// A/B-ben a jobb oldali lapozás a jobb képet rögzíti (PicasaPy `masodikIndex`).
fn jobb_rogzitese(app: &AppWindow, allapot: &Allapot, id: usize) {
    if mod_most(app) == Mod::Ab && app.global::<KetkepAllapot>().get_jobb_fokusz() {
        let ut = allapot.fotok.get(id).map(|foto| foto.ut.clone());
        ALLAS.with(|allas| allas.borrow_mut().masik = ut);
    }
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

/// A néző bezárása után: mint a PicasaPy-ban, az elrendezés, a kijelölt oldal és a rögzített
/// jobb kép megmarad.
pub(super) fn nezo_bezarva(
    app: &AppWindow,
    allapot: &RefCell<Allapot>,
    szerkeszto: &RefCell<Szerkeszto>,
    munkas: Option<&SzerkesztoMunkas>,
) {
    aa::lezaras_kerdes_nelkul(aa::Eszkozok {
        app,
        allapot,
        szerkeszto,
        munkas,
    });
    ALLAS.with(|allas| {
        let mut allas = allas.borrow_mut();
        allas.elso = None;
        allas.folytatas = None;
        allas.rajz.felejt();
    });
    let global = app.global::<KetkepAllapot>();
    global.set_kerdes(0);
    global.set_masik_kep(slint::Image::default());
}

/// A bezáráskor a rácsban kijelölendő kép: A/B-ben mindig a bal (PicasaPy `onClosed`).
pub(super) fn bezarasi_kep(app: &AppWindow, allapot: &Allapot) -> Option<usize> {
    let bal = (mod_most(app) == Mod::Ab)
        .then(|| ab_par(app, allapot))
        .flatten()
        .map(|(bal, _)| bal);
    bal.or_else(|| allapot.nezo_horgony())
}

/// Zárt nézőből nyitva, jobb fókusznál a megnyitott kép a bal félre kerül, és a rögzített
/// (ennek híján a szomszéd) jobb kép lesz a kijelölt (PicasaPy: az `aktivOldal` megmarad).
pub(super) fn megnyitas_celja(app: &AppWindow, allapot: &RefCell<Allapot>, id: usize) -> usize {
    let jobbra = app.global::<KetkepAllapot>().get_jobb_fokusz();
    if app.get_nezo_nyitva()
        || mod_most(app) != Mod::Ab
        || !jobbra
        || app.global::<GyorsNezoAllapot>().get_aktiv()
    {
        return id;
    }
    let allapot = allapot.borrow();
    let Some(foto) = allapot.fotok.get(id) else {
        return id;
    };
    ALLAS
        .with(|allas| {
            let mut allas = allas.borrow_mut();
            allas.elso = Some(foto.ut.clone());
            id_ut(&allapot, allas.masik.as_deref())
        })
        .unwrap_or_else(|| szomszed_kep(&allapot, id))
}

/// A külső képnyitás ugyanazon az A/A kapun megy át, mint a lapozás.
pub(super) fn kep_megnyitva(
    app: &AppWindow,
    allapot: &RefCell<Allapot>,
    id: usize,
    ki: &Sender<Eredmeny>,
    prioritas: &StatusPrioritas,
    szerkeszto: &Rc<RefCell<Szerkeszto>>,
) {
    let cel = megnyitas_celja(app, allapot, id);
    if kerdez(app, Some(cel)) {
        return;
    }
    super::megnyitas_frissitessel(app, allapot, cel, ki, prioritas, szerkeszto);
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
    // a félbehagyott eszköz kérdése megelőzi a memóriás fél kiírását, mert az újratölti a képet
    let eszkoz_elobb =
        eszkoz::modosult(app, &k.szerkeszto.borrow()) && aa::memorias_felet_irhat(k, app);
    if eszkoz_elobb && !eszkoz::kapu(k, app, Folytatas::Mod(uj), false) {
        return;
    }
    if aa::kapu(k, app, Folytatas::Mod(uj)) {
        mod_tovabb(k, app, uj);
    }
}

/// Az A/A kapu utáni rész: kétképes nézetbe lépve a félbehagyott eszköz kérdése jön.
fn mod_tovabb(k: &Kornyezet, app: &AppWindow, uj: i32) {
    if uj == 0 || eszkoz::kapu(k, app, Folytatas::Mod(uj), false) {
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
    if uj != 2 {
        aa::fokusz_varakozast_torol();
    }
    // a kérdés alatt indult A/A munkamenet nem élheti túl a módot
    let ujranyitas = uj != 2 && aa::lezaras_kerdes_nelkul(k.eszkozok(app));
    // az elhagyott nézet másik képe nem villanhat fel az újban
    global.set_masik_kep(slint::Image::default());
    ALLAS.with(|allas| allas.borrow_mut().rajz.felejt());
    global.set_nezet(uj);
    if cel == nezett && !ujranyitas {
        super::filmszalag_frissites(app, &k.allapot);
    } else {
        fel_megnyitasa(k, app, cel);
    }
}

/// Lapozás a kérdés után: a nyitott eszközt a lapozás szerint kezeli.
fn kepet_megnyit(k: &Kornyezet, app: &AppWindow, id: usize) {
    crate::nezo_eszkuz::eszkoz_lapozas_elott(app);
    super::megnyitas_frissitessel(app, &k.allapot, id, &k.ki, &k.prioritas, &k.szerkeszto);
}

/// Fókuszváltáskor a PicasaPy a nagyítást és az eltolást is megtartja (futtatva mérve).
fn fokusz_megnyitasa(k: &Kornyezet, app: &AppWindow, id: usize) {
    let nagyitas = app.global::<NezoNagyitasAllapot>();
    let (ertek, x, y) = (
        nagyitas.get_ertek(),
        nagyitas.get_pan_x(),
        nagyitas.get_pan_y(),
    );
    let bezarva = nagyitas.get_navigator_bezarva();
    fel_megnyitasa(k, app, id);
    nagyitas.set_ertek(ertek);
    nagyitas.set_navigator_bezarva(bezarva && ertek > 0.0);
    nagyitas.set_pan_x(x);
    nagyitas.set_pan_y(y);
    eltolas_vagasa(app);
}

/// Fókuszváltáskor a nagyítás és az eltolás is marad, az eltolás csak az új kijelölt kép
/// határáig (PicasaPy `clampPan`, mérve: `viselkedes-1037-nagy.txt`).
fn eltolas_vagasa(app: &AppWindow) {
    let nagyitas = app.global::<NezoNagyitasAllapot>();
    nagyitas.set_vagas_keres(nagyitas.get_vagas_keres().wrapping_add(1));
}

/// Mód- és fókuszváltáskor (és újratöltéskor) a Kiegyenesítés nyitva marad (PicasaPy-mérés).
fn fel_megnyitasa(k: &Kornyezet, app: &AppWindow, id: usize) {
    crate::nezo_eszkuz::eszkoz_hattervaltas_elott(app);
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
    if eszkoz::kapu(k, app, Folytatas::Fokusz, true) {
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
                fokusz_megnyitasa(k, app, cel);
            }
        }
        Mod::Aa => {
            if !aa::cserelheto(k.eszkozok(app)) {
                aa::fokuszt_varakoztat(jobb_volt);
                return;
            }
            aa::fokusz_varakozast_torol();
            aa_fokusz_csere(app, k.eszkozok(app));
        }
        Mod::Egy => {}
    }
}

fn aa_fokusz_csere(app: &AppWindow, eszkozok: aa::Eszkozok<'_>) {
    if eszkozok.szerkeszto.borrow().aktiv_eszkoz() == "tilt" {
        app.invoke_szerkeszto_esemeny("tilt-cancel".into(), 0.0);
    }
    let eddigi = app.get_nezo_kijelzo();
    kep_at_a_masik_felre(app, eddigi);
    let global = app.global::<KetkepAllapot>();
    global.set_jobb_fokusz(!global.get_jobb_fokusz());
    aa::csere(eszkozok);
    eltolas_vagasa(app);
}

/// Az eddig kijelölt kép azonnal a másik félre kerül; a háttérrajz majd felülírja.
fn kep_at_a_masik_felre(app: &AppWindow, kep: slint::Image) {
    app.global::<KetkepAllapot>().set_masik_kep(kep);
    ALLAS.with(|allas| allas.borrow_mut().rajz.felejt());
}

fn kerdest_nyit(app: &AppWindow, kerdes: i32) {
    let global = app.global::<KetkepAllapot>();
    global.set_ne_kerdezzen(false);
    global.set_fokusz(-1);
    global.set_kerdes(kerdes);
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
    let folytatas = if kerdes == 3 {
        let fel = if gomb == 0 { Fel::Elso } else { Fel::Masodik };
        // a memóriás fél kiírása a folytatást az eredményig elteszi
        folytatas.and_then(|folytatas| aa::megtart(k, app, fel, folytatas))
    } else {
        eszkoz::lezar(k, app, gomb == 0);
        folytatas
    };
    folytat(k, app, folytatas, kerdes == 3);
}

/// A kérdés, illetve a megtartott fél kiírása után a félbehagyott lépés.
fn folytat(k: &Kornyezet, app: &AppWindow, folytatas: Option<Folytatas>, aa_utan: bool) {
    match folytatas {
        Some(Folytatas::Mod(uj)) if aa_utan => mod_tovabb(k, app, uj),
        // az eszköz kérdése után az A/A memóriás feléről még dönteni kell
        Some(Folytatas::Mod(uj)) => {
            if aa::kapu(k, app, Folytatas::Mod(uj)) {
                mod_alkalmaz(k, app, uj);
            }
        }
        Some(Folytatas::Fokusz) => fokusz_csere(k, app),
        Some(Folytatas::Lapozas(ut, atnevezesek)) => {
            let id = {
                let allapot = k.allapot.borrow();
                allapot.foto_id_ut(&allapot.mai_ut(ut, atnevezesek))
            };
            // ha a kért kép közben eltűnt, a nézett marad
            if let Some(id) = id {
                kepet_megnyit(k, app, id);
            }
        }
        Some(Folytatas::Bezaras) => app.invoke_vissza(),
        Some(Folytatas::Ablakzaras) => ablakot_zar(app),
        // futó import alatt a kilépés előbb annak a kérdését teszi fel
        Some(Folytatas::Kilepes) if !bezarast_visszatart(&k.app) => {
            app.global::<ImportalasAllapot>().invoke_foablak_kilepes();
        }
        Some(Folytatas::Kilepes) | None => {}
    }
}

/// A feltartott ablakbezárás megismétlése: ugyanaz az út, mint az ablak X gombja.
fn ablakot_zar(app: &AppWindow) {
    let esemeny = slint::platform::WindowEvent::CloseRequested;
    if let Err(hiba) = app.window().try_dispatch_event(esemeny) {
        naplo(&format!(
            "kétképes nézet: a bezárás nem folytatható: {hiba}"
        ));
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

/// A felület ütemében: az A/A munkamenet indítása vagy lezárása és a nem kijelölt fél képe.
pub(super) fn utem(
    app: &AppWindow,
    allapot: &RefCell<Allapot>,
    szerkeszto: &RefCell<Szerkeszto>,
    munkas: Option<&SzerkesztoMunkas>,
) {
    let kesz = ALLAS.with(|allas| allas.borrow_mut().rajz.kesz());
    if let Some(kep) = kesz {
        app.global::<KetkepAllapot>().set_masik_kep(kep);
    }
    let eszkozok = aa::Eszkozok {
        app,
        allapot,
        szerkeszto,
        munkas,
    };
    if !app.get_nezo_nyitva() || mod_most(app) != Mod::Aa {
        aa::fokusz_varakozast_torol();
        aa::lezaras_kerdes_nelkul(eszkozok);
    } else if app.global::<KetkepAllapot>().get_kerdes() == 0 {
        aa::inditas(eszkozok);
        if let Some(cel) = aa::fokusz_varakozik() {
            let most = app.global::<KetkepAllapot>().get_jobb_fokusz();
            if cel == most {
                aa::fokusz_varakozast_torol();
            } else if aa::cserelheto(eszkozok) {
                aa::fokusz_varakozast_torol();
                aa_fokusz_csere(app, eszkozok);
            }
        }
    }
    if !app.get_nezo_nyitva() || mod_most(app) == Mod::Egy {
        ALLAS.with(|allas| allas.borrow_mut().rajz.felejt());
        return;
    }
    if let Some((ut, lanc)) = masik_tartalma(app, &allapot.borrow()) {
        let meret = masik_fel::Keret::a_felulettol(app);
        ALLAS.with(|allas| allas.borrow_mut().rajz.kerd(ut, lanc, meret));
    }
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
        .then(|| ALLAS.with(|allas| allas.borrow().aa.as_ref().map(aa::Menet::masik_lanca)))
        .flatten();
    let lanc = memoria.or_else(|| allapot.fuggoben_levo_szerkesztes(&ut));
    Some((ut, lanc))
}
