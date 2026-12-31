//! Az A/A nézet munkamenete (#955): a két fél lánca, az ütközés kapuja és a memóriában álló
//! fél kiírása. A kijelölt fél a szerkesztőben és az ini-ben áll, a másik csak itt, ezért a
//! kapun a munkamenet csak a kiírás sikeres eredménye után szűnik meg.

use std::cell::RefCell;
use std::path::{Path, PathBuf};
use std::sync::atomic::Ordering;

use slint::ComponentHandle;

use super::logika::{aa_dontes, AaDontes, Fel, Mod};
use super::{fel_megnyitasa, kerdest_nyit, mod_most, Folytatas, Kornyezet, ALLAS};
use crate::felulet_generalt::KetkepAllapot;
use crate::racsmodell::Allapot;
use crate::szerkeszto::Szerkeszto;
use crate::szerkeszto_munkas::SzerkesztoMunkas;
use crate::tipusok::Foto;
use crate::AppWindow;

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

/// A memóriás fél kiírása fut: a munkamenet az eredményig megmarad.
#[derive(Clone)]
struct Varakozas {
    sorszam: u64,
    /// A kijelölt fél lánca az írás kérésekor.
    kijelolt: Lanc,
}

/// A futó A/A munkamenet.
#[derive(Clone)]
pub(super) struct Menet {
    ut: PathBuf,
    /// Az `ut` ennyi átnevezés után volt érvényes.
    atnevezesek: usize,
    /// A belépéskori lánc.
    kiindulas: Lanc,
    /// A kijelölt fél utoljára látott lánca: akkor számít, ha a szerkesztő épp újratölt.
    aktiv: Lanc,
    /// A nem kijelölt, csak memóriában álló fél.
    masik: Lanc,
    varakozas: Option<Varakozas>,
}

impl Menet {
    pub(super) fn masik_lanca(&self) -> (String, Option<String>) {
        (self.masik.lanc.clone(), self.masik.crop.clone())
    }

    fn mai_ut(&self, allapot: &Allapot) -> PathBuf {
        allapot.mai_ut(self.ut.clone(), self.atnevezesek)
    }
}

/// A munkamenet eszközei; a háttérből záró utak (ütem, bezárás) ezzel is dolgozhatnak.
#[derive(Clone, Copy)]
pub(super) struct Eszkozok<'a> {
    pub(super) app: &'a AppWindow,
    pub(super) allapot: &'a RefCell<Allapot>,
    pub(super) szerkeszto: &'a RefCell<Szerkeszto>,
    pub(super) munkas: Option<&'a SzerkesztoMunkas>,
}

fn nezett_ut(allapot: &Allapot) -> Option<PathBuf> {
    allapot
        .nezett
        .and_then(|id| allapot.fotok.get(id))
        .map(|foto| foto.ut.clone())
}

/// A szerkesztő a megadott, most nézett képet tartja betöltve.
fn betoltve(e: Eszkozok, ut: &Path) -> bool {
    let allapot = e.allapot.borrow();
    let szerkeszto = e.szerkeszto.borrow();
    nezett_ut(&allapot).is_some_and(|nezett| nezett == ut)
        && szerkeszto.kep_id() == allapot.nezett
        && szerkeszto.foto_ut() == Some(ut)
        && szerkeszto.elonezet().is_some()
}

fn jobb_fokusz(app: &AppWindow) -> bool {
    app.global::<KetkepAllapot>().get_jobb_fokusz()
}

fn kijelolt_fel(app: &AppWindow) -> Fel {
    if jobb_fokusz(app) {
        Fel::Masodik
    } else {
        Fel::Elso
    }
}

fn kiveszi() -> Option<Menet> {
    ALLAS.with(|allas| allas.borrow_mut().aa.take())
}

/// A betöltött kép munkamenetét elindítja vagy frissíti; másik kép régi munkamenetét előbb
/// lezárja.
pub(super) fn inditas(e: Eszkozok) {
    let Some(ut) = nezett_ut(&e.allapot.borrow()) else {
        return;
    };
    if !betoltve(e, &ut) {
        return;
    }
    let lanc = Lanc::a_szerkesztobol(&e.szerkeszto.borrow());
    let atnevezesek = e.allapot.borrow().atnevezesek_szama();
    let elavult = ALLAS.with(|allas| {
        let mut allas = allas.borrow_mut();
        let Some(menet) = allas.aa.as_mut() else {
            return false;
        };
        if menet.mai_ut(&e.allapot.borrow()) != ut {
            return true;
        }
        menet.ut.clone_from(&ut);
        menet.atnevezesek = atnevezesek;
        menet.aktiv = lanc.clone();
        false
    });
    if elavult {
        lezaras_kerdes_nelkul(e);
        // az új kép mindig sajátot kap, akkor is, ha a régi még az eredményre várt
        kiveszi();
    }
    ALLAS.with(|allas| {
        allas.borrow_mut().aa.get_or_insert_with(|| Menet {
            ut,
            atnevezesek,
            kiindulas: lanc.clone(),
            aktiv: lanc.clone(),
            masik: lanc,
            varakozas: None,
        });
    });
}

/// A kijelölt fél lánca: a betöltött szerkesztőé, különben a legutóbb látott.
fn aktiv_lanc(e: Eszkozok, menet: &Menet) -> Lanc {
    let ut = menet.mai_ut(&e.allapot.borrow());
    if betoltve(e, &ut) {
        Lanc::a_szerkesztobol(&e.szerkeszto.borrow())
    } else {
        menet.aktiv.clone()
    }
}

fn dontes(e: Eszkozok, menet: &Menet, ne_kerdezzen: bool) -> AaDontes {
    let aktiv = aktiv_lanc(e, menet);
    let (oldal, elso, masodik) = if jobb_fokusz(e.app) {
        (Fel::Masodik, &menet.masik, &aktiv)
    } else {
        (Fel::Elso, &aktiv, &menet.masik)
    };
    aa_dontes(
        &menet.kiindulas.kulcs(),
        &elso.kulcs(),
        &masodik.kulcs(),
        oldal,
        ne_kerdezzen,
    )
}

/// A PicasaPy `_aaLapozasKapu` csak másik fotónál lép: a saját kép újratöltése
/// (visszavonás, visszaállítás, mentés utáni frissítés) nem lapozás.
fn sajat_kepet_nyitja(allapot: &Allapot, menet: &Menet, folytatas: &Folytatas) -> bool {
    matches!(folytatas, Folytatas::Lapozas(ut, atnevezesek)
        if allapot.mai_ut(ut.clone(), *atnevezesek) == menet.mai_ut(allapot))
}

/// `true`, ha a hívó most folytathat; különben az ütközés ablaka nyílt meg, vagy a memóriás
/// fél írása fut, és a folytatás a válaszra, illetve az eredményre vár.
pub(super) fn kapu(k: &Kornyezet, app: &AppWindow, folytatas: Folytatas) -> bool {
    if mod_most(app) != Mod::Aa {
        return true;
    }
    let Some(menet) = ALLAS.with(|allas| allas.borrow().aa.clone()) else {
        return app.global::<KetkepAllapot>().get_kerdes() == 0;
    };
    if sajat_kepet_nyitja(&k.allapot.borrow(), &menet, &folytatas) {
        return true;
    }
    if app.global::<KetkepAllapot>().get_kerdes() != 0 || menet.varakozas.is_some() {
        return false;
    }
    let ne = ALLAS.with(|allas| allas.borrow().ne_kerdezzen_aa.load(Ordering::Relaxed));
    match dontes(k.eszkozok(app), &menet, ne) {
        AaDontes::Nincs => {
            kiveszi();
            true
        }
        AaDontes::Megtart(fel) => megtart(k, app, fel, folytatas).is_some(),
        AaDontes::Kerdes => {
            ALLAS.with(|allas| allas.borrow_mut().folytatas = Some(folytatas));
            kerdest_nyit(app, 3);
            false
        }
    }
}

/// A kilépés kiírhatja-e a memóriás felet. Olyankor a szerkesztő a kiírt felet tölti be, és a
/// nyitott eszköz még nem alkalmazott módosítása elveszne.
pub(super) fn memorias_felet_irhat(k: &Kornyezet, app: &AppWindow) -> bool {
    if mod_most(app) != Mod::Aa {
        return false;
    }
    let (menet, ne) = ALLAS.with(|allas| {
        let allas = allas.borrow();
        let ne = allas.ne_kerdezzen_aa.load(Ordering::Relaxed);
        (allas.aa.clone(), ne)
    });
    menet.is_some_and(|menet| match dontes(k.eszkozok(app), &menet, ne) {
        AaDontes::Nincs => false,
        AaDontes::Megtart(fel) => fel != kijelolt_fel(app),
        AaDontes::Kerdes => true,
    })
}

/// A választott felet tartja meg. A folytatást visszaadja, ha nincs mit kiírni. Különben a
/// memóriás fél írása fut, és a folytatás az eredményre vár; ha el sem indul, minden marad.
pub(super) fn megtart(
    k: &Kornyezet,
    app: &AppWindow,
    fel: Fel,
    folytatas: Folytatas,
) -> Option<Folytatas> {
    let Some(menet) = ALLAS.with(|allas| allas.borrow().aa.clone()) else {
        return Some(folytatas);
    };
    if fel == kijelolt_fel(app) {
        kiveszi();
        return Some(folytatas);
    }
    let e = k.eszkozok(app);
    let kijelolt = aktiv_lanc(e, &menet);
    let ut = menet.mai_ut(&e.allapot.borrow());
    let sorszam = felet_kiir(e, &ut, &menet.masik, &menet.kiindulas.lanc)?;
    ALLAS.with(|allas| {
        let mut allas = allas.borrow_mut();
        if let Some(menet) = allas.aa.as_mut() {
            menet.varakozas = Some(Varakozas { sorszam, kijelolt });
        }
        allas.folytatas = Some(folytatas);
    });
    None
}

/// A megtartott memóriás fél ennek a mentésnek az eredményére vár.
pub(super) fn ra_var(sorszam: u64) -> bool {
    ALLAS.with(|allas| {
        let allas = allas.borrow();
        let varakozas = allas.aa.as_ref().and_then(|menet| menet.varakozas.as_ref());
        varakozas.is_some_and(|varakozas| varakozas.sorszam == sorszam)
    })
}

/// A memóriás fél írásának eredménye. Siker: a munkamenet lezárul, a szerkesztő a kiírt
/// felet mutatja, és `true`: a hívó folytathat. Hiba: mindkét fél megmarad.
pub(super) fn mentes_eredmenye(k: &Kornyezet, app: &AppWindow, sikeres: bool) -> bool {
    let Some(menet) = ALLAS.with(|allas| allas.borrow().aa.clone()) else {
        return false;
    };
    let Some(varakozas) = menet.varakozas.as_ref() else {
        return false;
    };
    if !sikeres {
        // a ki nem írt fél nem marad függőben: a kijelölt kép a lemez állását mutatja
        k.allapot
            .borrow_mut()
            .szerkesztes_mentese_befejezodott(varakozas.sorszam, true);
        ALLAS.with(|allas| {
            let mut allas = allas.borrow_mut();
            if let Some(menet) = allas.aa.as_mut() {
                menet.varakozas = None;
            }
            allas.folytatas = None;
        });
        return false;
    }
    kiveszi();
    let e = k.eszkozok(app);
    let ut = menet.mai_ut(&e.allapot.borrow());
    if app.get_nezo_nyitva() && nezett_ut(&e.allapot.borrow()).as_ref() == Some(&ut) {
        if !betoltve(e, &ut) {
            // a töltés alatt álló kép még a régi láncot hozná
            let id = k.allapot.borrow().nezett;
            if let Some(id) = id {
                fel_megnyitasa(k, app, id);
            }
        } else if Lanc::a_szerkesztobol(&e.szerkeszto.borrow()) == varakozas.kijelolt {
            // a várakozás alatt kézzel tovább szerkesztett képet nem írja felül
            lancot_mutat(e, &menet.masik);
        }
    }
    true
}

/// A PicasaPy `_aaLezaras`: kérdés nélkül zár, ütközésnél a kijelölt fél marad. Egyszer próbál
/// írni, mert az ütem hívja: a ki nem írt lánc a függő szerkesztések közt marad.
pub(super) fn lezaras_kerdes_nelkul(e: Eszkozok) -> bool {
    let menet = ALLAS.with(|allas| allas.borrow().aa.clone());
    let Some(menet) = menet else {
        return false;
    };
    if menet.varakozas.is_some() {
        return false;
    }
    kiveszi();
    match dontes(e, &menet, true) {
        AaDontes::Megtart(fel) => felet_beir(e, &menet, fel).unwrap_or(false),
        AaDontes::Nincs | AaDontes::Kerdes => false,
    }
}

/// Ha a megtartandó fél a memóriában áll, kiírja: a betöltött képnél a szerkesztőn át,
/// különben közvetlenül. `true`, ha a nézett kép épp töltődik, ezért újra kell nyitni.
fn felet_beir(e: Eszkozok, menet: &Menet, fel: Fel) -> Option<bool> {
    if fel == kijelolt_fel(e.app) {
        return Some(false);
    }
    let ut = menet.mai_ut(&e.allapot.borrow());
    if betoltve(e, &ut) {
        return lancot_beir(e, &menet.masik, &menet.kiindulas.lanc).then_some(false);
    }
    felet_kiir(e, &ut, &menet.masik, &menet.kiindulas.lanc)?;
    Some(nezett_ut(&e.allapot.borrow()) == Some(ut))
}

/// A láncot a szerkesztő megkerülésével menti a megadott kép szakaszába; a mentés sorszámát
/// adja, ha elindult.
fn felet_kiir(e: Eszkozok, ut: &Path, uj: &Lanc, alap: &str) -> Option<u64> {
    let Some(munkas) = e.munkas else {
        mentesi_hiba(e.app, ut);
        return None;
    };
    let talalat = {
        let allapot = e.allapot.borrow();
        allapot
            .foto_id_ut(ut)
            .and_then(|id| allapot.fotok.get(id).map(|foto| (id, foto.clone())))
    };
    let Some((id, foto)) = talalat else {
        mentesi_hiba(e.app, ut);
        return None;
    };
    let sorszam = e.allapot.borrow_mut().szerkesztes_mentese_kerve(
        &foto.ut,
        uj.lanc.clone(),
        uj.crop.clone(),
    );
    if !munkas.mentes_alappal(
        id,
        &foto,
        sorszam,
        uj.lanc.clone(),
        uj.crop.clone(),
        alap.to_owned(),
    ) {
        mentesi_hiba(e.app, ut);
        return None;
    }
    Some(sorszam)
}

fn mentesi_hiba(app: &AppWindow, ut: &Path) {
    crate::figyelmezteto_felulet::mentesi_hiba(
        app,
        crate::mentesi_ellenorzes::MentesHibaFaja::Egyeb,
        ut,
        "a kétképes szerkesztés mentése nem indítható el",
    );
}

/// Csak betöltött szerkesztővel cserélhető: töltés közben az üres lánc kerülne a memóriába.
/// Futó kiírás alatt sem, mert az eredmény a mostani felekre vonatkozik.
pub(super) fn cserelheto(e: Eszkozok) -> bool {
    let varakozik = ALLAS.with(|allas| {
        let allas = allas.borrow();
        allas
            .aa
            .as_ref()
            .is_some_and(|menet| menet.varakozas.is_some())
    });
    let cserelheto =
        !varakozik && nezett_ut(&e.allapot.borrow()).is_some_and(|ut| betoltve(e, &ut));
    if cserelheto {
        inditas(e);
    }
    cserelheto
}

/// Az A/A fókuszváltás a két láncot cseréli: a kijelölt kerül az ini-be és a panelre.
pub(super) fn csere(e: Eszkozok) {
    let eddigi = Lanc::a_szerkesztobol(&e.szerkeszto.borrow());
    let uj = ALLAS.with(|allas| {
        let mut allas = allas.borrow_mut();
        let menet = allas.aa.as_mut()?;
        let uj = std::mem::replace(&mut menet.masik, eddigi.clone());
        menet.aktiv = uj.clone();
        (uj != eddigi).then_some((uj, menet.kiindulas.lanc.clone()))
    });
    if let Some((uj, alap)) = uj {
        lancot_beir(e, &uj, &alap);
    }
}

/// A kijelölt kép láncát cseréli: ment, újratölti a szerkesztőt és újrarajzol.
fn lancot_beir(e: Eszkozok, uj: &Lanc, alap: &str) -> bool {
    let Some(munkas) = e.munkas else {
        if let Some(ut) = nezett_ut(&e.allapot.borrow()) {
            mentesi_hiba(e.app, &ut);
        }
        return false;
    };
    let Some((id, foto)) = lancot_mutat(e, uj) else {
        return false;
    };
    let sorszam = e.allapot.borrow_mut().szerkesztes_mentese_kerve(
        &foto.ut,
        uj.lanc.clone(),
        uj.crop.clone(),
    );
    if !munkas.mentes_alappal(
        id,
        &foto,
        sorszam,
        uj.lanc.clone(),
        uj.crop.clone(),
        alap.to_owned(),
    ) {
        mentesi_hiba(e.app, &foto.ut);
        return false;
    }
    true
}

/// A szerkesztőt a megadott láncra állítja és újrarajzol, mentés nélkül.
fn lancot_mutat(e: Eszkozok, uj: &Lanc) -> Option<(usize, Foto)> {
    let talalat = {
        let allapot = e.allapot.borrow();
        allapot
            .nezett
            .and_then(|id| allapot.fotok.get(id).map(|foto| (id, foto.clone())))
    };
    let Some((id, foto)) = talalat else {
        if let Some(ut) = nezett_ut(&e.allapot.borrow()) {
            mentesi_hiba(e.app, &ut);
        }
        return None;
    };
    let (verzio, eredeti) = {
        let mut sz = e.szerkeszto.borrow_mut();
        let Some(eredeti) = sz.elonezet() else {
            mentesi_hiba(e.app, &foto.ut);
            return None;
        };
        sz.kep_betoltve_vagassal(
            id,
            uj.lanc.clone(),
            uj.crop.clone(),
            Some(foto.ut.clone()),
            eredeti.clone(),
        );
        super::super::nezo_vagas_felulet::vagas_allapot_szinkron(e.app, &mut sz, e.munkas);
        super::super::frissit_effekt_param_panel(e.app, &sz);
        e.app.set_szerkeszto_allapot(sz.feluleti_allapot());
        (sz.verzio(), eredeti)
    };
    if let Some(munkas) = e.munkas {
        munkas.render(id, verzio, eredeti, uj.lanc.clone(), uj.crop.clone());
    }
    Some((id, foto))
}

pub(super) fn fokusz_varakozik() -> Option<bool> {
    ALLAS.with(|allas| allas.borrow().fokusz_var)
}

pub(super) fn fokuszt_varakoztat(aktualis: bool) {
    ALLAS.with(|allas| {
        let mut allas = allas.borrow_mut();
        let alap = allas.fokusz_var.unwrap_or(aktualis);
        allas.fokusz_var = Some(!alap);
    });
}

pub(super) fn fokusz_varakozast_torol() {
    ALLAS.with(|allas| allas.borrow_mut().fokusz_var = None);
}
