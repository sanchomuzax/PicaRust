//! A képnéző képaláírás-sávjának bekötése (#610): a begépelt szöveg mentése a háttérszálon, a
//! törlés, a sáv ki-be kapcsolása és a mező frissítése. Lemezt a felület szála nem érint.

use std::cell::{Cell, RefCell};
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::rc::Rc;
use std::sync::mpsc::Sender;

use slint::ComponentHandle;

use crate::beallitas_tar::{BeallitasIro, KULCS_BAL_FIOK, KULCS_KEPALAIRAS_SAV};
use crate::kepalairas_mentes::{egy_sorban, FeliratIro, Keres, Mentve};
use crate::mappalista_nezet::TaroltErtek;
use crate::munkasok::Eredmeny;
use crate::racsmodell::Allapot;
use crate::szerkeszto_munkas::MentesKapu;
use crate::felulet_generalt::BalFiokAllapot;
use crate::{naplo, AppWindow, HibasavAllapot, KepalairasAllapot};

struct Vezerlo {
    allapot: Rc<RefCell<Allapot>>,
    iro: Rc<FeliratIro>,
    /// A begépelés kezdetekor nézett kép és az addigi átnevezések száma: ide megy a mentés,
    /// akkor is, ha közben lapoztak vagy a fájlt átnevezték.
    cel: RefCell<Option<(PathBuf, usize)>>,
    /// Elküldött, még vissza nem igazolt mentések: (sorszám, szöveg).
    fuggoben: RefCell<HashMap<PathBuf, (i32, String)>>,
    sorszam: Cell<i32>,
}

impl Vezerlo {
    /// A mező képe: a filmszalag közepén álló kép. Rejtett nézett képnél ez nem a nagy kép, mint a
    /// PicasaPy-ban, ahol a mező a `currentIndex` sorát olvassa és írja (futó programban mérve, #718).
    fn cel_ut(&self) -> Option<PathBuf> {
        self.allapot.borrow().nezo_celkep_ut()
    }

    /// A kép érvényes felirata: a függőben lévő mentésé, annak híján az indexé.
    fn mentett(&self, ut: &Path) -> String {
        match self.fuggoben.borrow().get(ut) {
            Some((_, szoveg)) => szoveg.clone(),
            None => self.allapot.borrow().felirat_utja(ut),
        }
    }

    fn mezo_frissit(&self, app: &AppWindow) {
        let szoveg = self
            .cel_ut()
            .map(|ut| self.mentett(&ut))
            .unwrap_or_default();
        app.global::<KepalairasAllapot>().set_szoveg(szoveg.into());
    }

    fn ment(&self, app: &AppWindow, ut: PathBuf, szoveg: String) {
        if szoveg == self.mentett(&ut) {
            return;
        }
        let sorszam = self.sorszam.get() + 1;
        self.sorszam.set(sorszam);
        let keres = Keres {
            sorszam,
            ut: ut.clone(),
            ettol: self.allapot.borrow().atnevezesek_szama(),
            szoveg: szoveg.clone(),
        };
        if self.iro.ment(keres) {
            self.fuggoben.borrow_mut().insert(ut, (sorszam, szoveg));
        } else {
            app.global::<HibasavAllapot>()
                .set_szoveg("A képaláírás nem menthető: a háttérszál nem fut".into());
        }
    }

    /// A begépelt szöveg lezárása; módosítás nélkül nem ír.
    fn lezaras(&self, app: &AppWindow) {
        let sav = app.global::<KepalairasAllapot>();
        if !sav.get_modositva() {
            return;
        }
        sav.set_modositva(false);
        if let Some((cel, ettol)) = self.cel.take() {
            let cel = self.allapot.borrow().mai_ut(cel, ettol);
            let szoveg = egy_sorban(&sav.get_szoveg());
            self.ment(app, cel, szoveg);
        }
        self.mezo_frissit(app);
    }

    fn elvetes(&self, app: &AppWindow) {
        app.global::<KepalairasAllapot>().set_modositva(false);
        self.cel.take();
        self.mezo_frissit(app);
    }

    fn torles(&self, app: &AppWindow) {
        app.global::<KepalairasAllapot>().set_modositva(false);
        self.cel.take();
        if let Some(ut) = self.cel_ut() {
            self.ment(app, ut, String::new());
        }
        self.mezo_frissit(app);
    }

    fn frissites(&self, app: &AppWindow, befejezett: i32) {
        self.fuggoben
            .borrow_mut()
            .retain(|_, (sorszam, _)| *sorszam != befejezett);
        if !app.global::<KepalairasAllapot>().get_modositva() {
            self.mezo_frissit(app);
        }
    }
}

fn kapcsolas(app: &AppWindow, iro: Option<&BeallitasIro>) {
    let sav = app.global::<KepalairasAllapot>();
    let latszik = !sav.get_sav_latszik();
    sav.set_sav_latszik(latszik);
    if let Some(iro) = iro {
        iro.ment(vec![(KULCS_KEPALAIRAS_SAV, TaroltErtek::Logikai(latszik))]);
    }
}

/// A sáv visszahívásainak bekötése.
pub(super) fn bekot(
    app: &AppWindow,
    allapot: &Rc<RefCell<Allapot>>,
    ki: &Sender<Eredmeny>,
    beallitas_iro: Option<Rc<BeallitasIro>>,
    kapu: Option<MentesKapu>,
) {
    // a saját átnevezés utáni feliratátvitel ugyanennek az írónak a sorában fut (#922)
    let iro = Rc::new(FeliratIro::indit_kapuval(
        ki.clone(),
        kapu.unwrap_or_default(),
    ));
    allapot
        .borrow_mut()
        .felirat_iro_beallit(Rc::downgrade(&iro));
    let vezerlo = Rc::new(Vezerlo {
        allapot: Rc::clone(allapot),
        iro,
        cel: RefCell::default(),
        fuggoben: RefCell::default(),
        sorszam: Cell::new(0),
    });
    let sav = app.global::<KepalairasAllapot>();
    sav.on_zaro_szokozok(|szoveg| {
        i32::try_from(szoveg.len() - szoveg.trim_end_matches(' ').len()).unwrap_or(0)
    });
    let v = Rc::clone(&vezerlo);
    sav.on_szerkesztes_kezdve(move || {
        let ettol = v.allapot.borrow().atnevezesek_szama();
        v.cel.replace(v.cel_ut().map(|ut| (ut, ettol)));
    });
    let (gyenge, v) = (app.as_weak(), Rc::clone(&vezerlo));
    sav.on_lezaras(move || {
        if let Some(app) = gyenge.upgrade() {
            v.lezaras(&app);
        }
    });
    let (gyenge, v) = (app.as_weak(), Rc::clone(&vezerlo));
    sav.on_elvetes(move || {
        if let Some(app) = gyenge.upgrade() {
            v.elvetes(&app);
        }
    });
    let (gyenge, v) = (app.as_weak(), Rc::clone(&vezerlo));
    sav.on_torles(move || {
        if let Some(app) = gyenge.upgrade() {
            v.torles(&app);
        }
    });
    let (gyenge, v) = (app.as_weak(), Rc::clone(&vezerlo));
    sav.on_kep_valtott(move || {
        if let Some(app) = gyenge.upgrade() {
            // előbb az előző kép félbehagyott szövege megy lemezre
            v.lezaras(&app);
            v.mezo_frissit(&app);
        }
    });
    let gyenge = app.as_weak();
    sav.on_frissites(move |befejezett| {
        if let Some(app) = gyenge.upgrade() {
            vezerlo.frissites(&app, befejezett);
        }
    });
    let iro_fiok = beallitas_iro.clone();
    app.global::<BalFiokAllapot>()
        .on_kapcsolva(move |nyitva| {
            if let Some(iro) = iro_fiok.as_deref() {
                iro.ment(vec![(KULCS_BAL_FIOK, TaroltErtek::Logikai(nyitva))]);
            }
        });
    let gyenge = app.as_weak();
    sav.on_kapcsolas(move || {
        if let Some(app) = gyenge.upgrade() {
            kapcsolas(&app, beallitas_iro.as_deref());
        }
    });
}

/// A háttérmentés eredménye: siker esetén az index feliratadata is frissül. A visszaadott
/// rácssorok cellafelirata változott.
pub(crate) fn mentes_kesz(
    app: &AppWindow,
    allapot: &RefCell<Allapot>,
    mentve: Mentve,
) -> Vec<usize> {
    let Mentve {
        keres,
        eredmeny,
        eltunt,
    } = mentve;
    let valtozott = match eredmeny {
        Ok(()) => {
            let mut allapot = allapot.borrow_mut();
            // a program saját átnevezése a régi néven kikötött feliratot is viszi (#922)
            allapot.felirat_kiirva(&keres, eltunt);
            // a közben átnevezett kép felirata az új néven él tovább
            let ut = allapot.mai_ut(keres.ut, keres.ettol);
            let mut adatok = allapot.felirat_adatok().clone();
            adatok.entry(ut.into_os_string()).or_default().felirat =
                (!keres.szoveg.is_empty()).then_some(keres.szoveg);
            allapot.felirat_adatok_beallit(adatok)
        }
        Err(hiba) => {
            naplo(&format!("képaláírás mentési hiba: {hiba}"));
            app.global::<HibasavAllapot>()
                .set_szoveg(format!("A képaláírás nem menthető: {hiba}").into());
            Vec::new()
        }
    };
    app.global::<KepalairasAllapot>()
        .invoke_frissites(keres.sorszam);
    valtozott
}
