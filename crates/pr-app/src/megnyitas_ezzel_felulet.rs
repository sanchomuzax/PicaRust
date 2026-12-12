//! A Társítás (Megnyitás ezzel) bekötése a főablakba (#332): a kép helyi menüjének listája, a
//! választó (`ui/tarsitas.slint`) és a sikertelen megnyitás ablaka. A döntések a
//! `megnyitas_ezzel` modellé; a lemez és a programindítás a háttérszálon van
//! (`megnyitas_ezzel_munkas.rs`), a felület szála csak üzen neki.
//!
//! A mérce a PicasaPy `PhotoContextMenu.qml`, `OpenWithDialog.qml` és
//! `fileops_controller_open_mixin.py`. Két eltérés van. A #332 jegy kérésére a választóban
//! elfogadott programot a PicaRust típusonként megjegyzi, és legközelebb azt jelöli ki; az
//! almenü sorrendje a rendszeré marad, és az onnan indítás nem számít választásnak. A #395
//! jegy szerint Windowson a spec 6.3 szerint a héj tölti fel az almenüt (a regisztrációs
//! adatbázis programjaival, `megnyitas_ezzel_regiszter_lekerdezes.rs`), a PicasaPy egyetlen
//! natív tétele helyett; az almenü végén a héj párbeszédét nyitó pont áll.

use std::cell::{Cell, RefCell};
use std::path::{Path, PathBuf};
use std::rc::Rc;
use std::sync::mpsc::{self, Sender};
use std::time::Duration;

use slint::{ComponentHandle, ModelRc, SharedString, Timer, TimerMode, VecModel};

use crate::megnyitas_ezzel::{
    Rendszer, Valaszto, HIBAABLAK_CIM, MEGNYITAS_GOMB, MEGSE_GOMB, URES_LISTA, VALASZTO_CIM,
};
use crate::{AppWindow, MenuAllapot, TarsitasAllapot};

#[path = "megnyitas_ezzel_emlek.rs"]
mod emlek;
#[path = "megnyitas_ezzel_inditas.rs"]
mod inditas;
#[path = "megnyitas_ezzel_kepernyokep.rs"]
mod kepernyokep;
#[path = "megnyitas_ezzel_regiszter_lekerdezes.rs"]
mod lekerdezes;
#[path = "megnyitas_ezzel_lemez.rs"]
mod lemez;
#[path = "megnyitas_ezzel_munkas.rs"]
mod munkas;
#[cfg(test)]
#[path = "megnyitas_ezzel_probamappa_tesztek.rs"]
pub(crate) mod probamappa;
#[cfg(test)]
#[path = "megnyitas_ezzel_windows_tesztek.rs"]
mod windows_tesztek;

pub use kepernyokep::{bekot_kepernyokephez, mintanyitas};
pub use munkas::{Forras, Indito, Szolgaltatasok, Tarsitasok};
use munkas::{Keres, Valasz};

/// A válaszok átvételének üteme.
const UTEM: Duration = Duration::from_millis(30);
/// Ennyit vár a kilépés a sorban álló kérésekre (a megjegyzett választás kiírására).
const BEVARAS: Duration = Duration::from_secs(2);

/// Amíg él, a háttérszál válaszai eljutnak a felületre; eldobásakor bevárja a sorban álló
/// kéréseket.
pub struct Orzo {
    keresek: Sender<Keres>,
    _idozito: Timer,
}

impl Orzo {
    /// Megvárja, hogy a háttérszál minden eddigi kérést elvégezzen; hamis, ha nem sikerült.
    pub fn szinkron(&self) -> bool {
        let (ki, be) = mpsc::channel();
        self.keresek.send(Keres::Szinkron(ki)).is_ok() && be.recv_timeout(BEVARAS).is_ok()
    }
}

impl Drop for Orzo {
    fn drop(&mut self) {
        if !self.szinkron() {
            crate::naplo("a Társítás háttérszála nem végzett időben");
        }
    }
}

/// A felület szálának állapota.
struct Felulet {
    rendszer: Rendszer,
    keresek: Sender<Keres>,
    /// A rács sorszámú képének útvonala.
    kep_utja: Box<dyn Fn(i32) -> Option<PathBuf>>,
    /// A legutóbb megnyitott helyi menü képe.
    menu_kep: RefCell<Option<PathBuf>>,
    /// Az utolsó menü- és választókérés száma: a korábbiak válasza elavult.
    menu_sorszam: Cell<u64>,
    valaszto_sorszam: Cell<u64>,
    /// A nyitott választó.
    valaszto: RefCell<Option<Valaszto>>,
}

impl Felulet {
    fn kuld(&self, keres: Keres) {
        if self.keresek.send(keres).is_err() {
            crate::naplo("a Társítás háttérszála nem fut");
        }
    }

    fn menu_nyilt(&self, id: i32) {
        self.menu_sorszam.set(self.menu_sorszam.get() + 1);
        // az új menü a még meg nem érkezett választót is elveti
        self.valaszto_sorszam.set(self.valaszto_sorszam.get() + 1);
        let kep = (self.kep_utja)(id);
        self.menu_kep.replace(kep.clone());
        if let Some(kep) = kep {
            self.kuld(Keres::Menu {
                sorszam: self.menu_sorszam.get(),
                kep,
            });
        }
    }

    fn program_kerve(&self, azonosito: &str) {
        let Some(kep) = self.menu_kep.borrow().clone() else {
            return;
        };
        self.kuld(Keres::Inditas {
            kep,
            azonosito: azonosito.to_owned(),
            jegyezd: false,
        });
    }

    fn valaszto_kerve(&self) {
        let Some(kep) = self.menu_kep.borrow().clone() else {
            return;
        };
        match self.rendszer {
            Rendszer::Windows => self.kuld(Keres::Hej { kep }),
            Rendszer::Egyeb => {
                self.valaszto_sorszam.set(self.valaszto_sorszam.get() + 1);
                self.kuld(Keres::Valaszto {
                    sorszam: self.valaszto_sorszam.get(),
                    kep,
                });
            }
        }
    }

    fn sor_kerve(&self, app: &AppWindow, sor: i32) {
        let mut valaszto = self.valaszto.borrow_mut();
        let uj = valaszto
            .as_ref()
            .zip(usize::try_from(sor).ok())
            .map(|(eddigi, sor)| eddigi.with_kijeloles(sor));
        if let Some(uj) = uj {
            app.global::<TarsitasAllapot>()
                .set_kijelolt(sorszam(uj.kijelolt()));
            *valaszto = Some(uj);
        }
    }

    fn megnyitas(&self, app: &AppWindow) {
        let keres = self.valaszto.borrow().as_ref().and_then(|valaszto| {
            Some(Keres::Inditas {
                kep: valaszto.ut().to_owned(),
                azonosito: valaszto.kijelolt_program()?.azonosito.clone(),
                jegyezd: true,
            })
        });
        // kijelölés nélkül a gomb nem él
        if let Some(keres) = keres {
            self.kuld(keres);
            self.zard_a_valasztot(app);
        }
    }

    fn zard_a_valasztot(&self, app: &AppWindow) {
        self.valaszto.replace(None);
        app.global::<TarsitasAllapot>().set_nyitva(false);
    }

    fn mutasd_a_valasztot(&self, app: &AppWindow, valaszto: Valaszto) {
        let nevek: Vec<SharedString> = valaszto
            .programok()
            .iter()
            .map(|program| program.nev.as_str().into())
            .collect();
        app.global::<MenuAllapot>().invoke_zarj();
        let allapot = app.global::<TarsitasAllapot>();
        allapot.set_programok(ModelRc::new(VecModel::from(nevek)));
        allapot.set_kijelolt(sorszam(valaszto.kijelolt()));
        allapot.set_nyitva(true);
        self.valaszto.replace(Some(valaszto));
    }

    fn atvesz(&self, app: &AppWindow, valasz: Valasz) {
        match valasz {
            Valasz::Menu { sorszam, programok } if sorszam == self.menu_sorszam.get() => {
                crate::helyimenu_felulet::tarsitas_programok(app, &programok);
            }
            Valasz::Valaszto { sorszam, valaszto } if sorszam == self.valaszto_sorszam.get() => {
                self.mutasd_a_valasztot(app, valaszto);
            }
            Valasz::Hiba(uzenet) => app.global::<TarsitasAllapot>().set_hiba(uzenet.into()),
            Valasz::Menu { .. } | Valasz::Valaszto { .. } => {}
        }
    }
}

/// A kijelölt sor a felület számolásában: -1, ha nincs.
fn sorszam(sor: Option<usize>) -> i32 {
    sor.and_then(|sor| i32::try_from(sor).ok()).unwrap_or(-1)
}

/// A bekötés a valódi lemezzel és programindítással; a megjegyzett választás a program
/// adatmappájába kerül.
pub fn bekot(
    app: &AppWindow,
    allapot: &Rc<RefCell<crate::racsmodell::Allapot>>,
    adatmappa: &Path,
) -> Orzo {
    bekot_adatokkal(app, allapot, adatmappa, Box::new(inditas::ValodiIndito))
}

/// A valódi lemez és adatmappa, a megadott indítóval.
fn bekot_adatokkal(
    app: &AppWindow,
    allapot: &Rc<RefCell<crate::racsmodell::Allapot>>,
    adatmappa: &Path,
    indito: Box<dyn Indito>,
) -> Orzo {
    let allapot = Rc::clone(allapot);
    bekot_szolgaltatasokkal(
        app,
        move |id| {
            let allapot = allapot.try_borrow().ok()?;
            let foto = allapot.fotok.get(usize::try_from(id).ok()?)?;
            Some(foto.ut.clone())
        },
        Szolgaltatasok {
            rendszer: Rendszer::futo(),
            forras: Box::new(lemez::LemezForras::valodi()),
            indito,
            emlek: adatmappa.join("tarsitasok.ini"),
        },
    )
}

/// A bekötés a megadott olvasóval és indítóval.
pub fn bekot_szolgaltatasokkal(
    app: &AppWindow,
    kep_utja: impl Fn(i32) -> Option<PathBuf> + 'static,
    szolgaltatasok: Szolgaltatasok,
) -> Orzo {
    let rendszer = szolgaltatasok.rendszer;
    let (keresek, valaszok) = munkas::indit(szolgaltatasok);
    let felulet = Rc::new(Felulet {
        rendszer,
        keresek: keresek.clone(),
        kep_utja: Box::new(kep_utja),
        menu_kep: RefCell::new(None),
        menu_sorszam: Cell::new(0),
        valaszto_sorszam: Cell::new(0),
        valaszto: RefCell::new(None),
    });
    feliratok(app, rendszer);
    visszahivasok(app, &felulet);
    let idozito = Timer::default();
    let gyenge = app.as_weak();
    idozito.start(TimerMode::Repeated, UTEM, move || {
        let Some(app) = gyenge.upgrade() else { return };
        for valasz in valaszok.try_iter() {
            felulet.atvesz(&app, valasz);
        }
    });
    Orzo {
        keresek,
        _idozito: idozito,
    }
}

fn feliratok(app: &AppWindow, rendszer: Rendszer) {
    let allapot = app.global::<TarsitasAllapot>();
    allapot.set_nativ(rendszer == Rendszer::Windows);
    allapot.set_cim(VALASZTO_CIM.magyar.into());
    allapot.set_ures_felirat(URES_LISTA.magyar.into());
    allapot.set_megnyitas_felirat(MEGNYITAS_GOMB.magyar.into());
    allapot.set_megse_felirat(MEGSE_GOMB.magyar.into());
    allapot.set_hiba_cim(HIBAABLAK_CIM.magyar.into());
}

fn visszahivasok(app: &AppWindow, felulet: &Rc<Felulet>) {
    let allapot = app.global::<TarsitasAllapot>();

    let f = Rc::clone(felulet);
    allapot.on_menu_nyilt(move |id| f.menu_nyilt(id));
    let f = Rc::clone(felulet);
    allapot.on_program_kerve(move |azonosito| f.program_kerve(&azonosito));
    let f = Rc::clone(felulet);
    allapot.on_valaszto_kerve(move || f.valaszto_kerve());

    let (f, gyenge) = (Rc::clone(felulet), app.as_weak());
    allapot.on_sor_kerve(move |sor| {
        if let Some(app) = gyenge.upgrade() {
            f.sor_kerve(&app, sor);
        }
    });
    let (f, gyenge) = (Rc::clone(felulet), app.as_weak());
    allapot.on_megnyitas(move || {
        if let Some(app) = gyenge.upgrade() {
            f.megnyitas(&app);
        }
    });
    let (f, gyenge) = (Rc::clone(felulet), app.as_weak());
    allapot.on_megse(move || {
        if let Some(app) = gyenge.upgrade() {
            f.zard_a_valasztot(&app);
        }
    });
    let gyenge = app.as_weak();
    allapot.on_hiba_bezar(move || {
        if let Some(app) = gyenge.upgrade() {
            app.global::<TarsitasAllapot>()
                .set_hiba(SharedString::default());
        }
    });
}
