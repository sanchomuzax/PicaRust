//! A késve érkező bélyegképek, a filmszalag összehangolása és a sérült képek figyelése.

use std::collections::{BTreeSet, HashSet};
use std::path::PathBuf;
use std::sync::mpsc::Sender;
use std::time::{Duration, Instant};

use pr_thumbs::belyegkep::Pixelek;
use slint::{ComponentHandle, ModelRc, VecModel};

use super::{nezo_felulet, oldalsav_felulet, rejtett_kepek_felulet, Kezelo};
use crate::munkasok::{Eredmeny, Foto};
use crate::{AppWindow, FigyelmeztetoAllapot, HibasavAllapot};

/// A PicasaPy `brokenPhotoBatchTimer` gyűjtőablaka.
const GYUJTO_ABLAK: Duration = Duration::from_millis(400);

/// A betölthetetlen képek gyűjtése és elrejtésének felajánlása (PicasaPy `brokenPhotoDialog`).
#[derive(Default)]
pub(super) struct SerultFigyelo {
    jelzett: HashSet<PathBuf>,
    varakozok: Vec<(PathBuf, String)>,
    hatarido: Option<Instant>,
    aktiv_utak: Vec<PathBuf>,
}

impl SerultFigyelo {
    pub(super) fn utem(&mut self, app: &AppWindow) {
        if !self.hatarido.is_some_and(|t| Instant::now() >= t) {
            return;
        }
        let ablak = app.global::<FigyelmeztetoAllapot>();
        if ablak.get_ablak() != 0 {
            return;
        }
        self.hatarido = None;
        if self.varakozok.is_empty() {
            return;
        }
        let mut uzenet = String::from("A PicaRust problémába ütközött a fájl(ok) betöltése során");
        let mut utak = Vec::with_capacity(self.varakozok.len());
        for (ut, nev) in std::mem::take(&mut self.varakozok) {
            utak.push(ut);
            uzenet.push('\n');
            uzenet.push_str(&nev);
        }
        uzenet.push_str("\nEl szeretné rejteni a lemezen található fájlokat?");
        let nevek: Vec<slint::SharedString> = uzenet
            .lines()
            .flat_map(|sor| pr_render::szoveg_tordeles::sorokra(sor, 12.0, 310.0))
            .map(Into::into)
            .collect();
        self.aktiv_utak = utak;
        ablak.set_serult_nevek(ModelRc::new(VecModel::from(nevek)));
        ablak.set_nyitas(ablak.get_nyitas().wrapping_add(1));
        ablak.set_ablak(5);
    }

    fn bejelol(&mut self, ut: &std::path::Path) {
        if self.jelzett.insert(ut.to_path_buf()) {
            let nev = ut
                .file_name()
                .map(|n| n.to_string_lossy().into_owned())
                .unwrap_or_default();
            self.varakozok.push((ut.to_path_buf(), nev));
            self.hatarido = Some(Instant::now() + GYUJTO_ABLAK);
        }
    }

    pub(super) fn elrejt(&mut self, app: &AppWindow, eredmeny_ki: &Sender<Eredmeny>) {
        app.global::<FigyelmeztetoAllapot>().set_ablak(0);
        let utak = std::mem::take(&mut self.aktiv_utak);
        if utak.is_empty() {
            return;
        }
        let ki = eredmeny_ki.clone();
        std::thread::Builder::new()
            .name("serult-elrejtes".into())
            .spawn(move || {
                let (elrejtett, hiba) =
                    crate::felulet::csoportos_szerkesztes_felulet::jelek::kepek_elrejtese(&utak);
                let _ = ki.send(Eredmeny::SerultElrejtve(elrejtett, hiba));
            })
            .ok();
    }

    pub(super) fn elvet(&mut self, app: &AppWindow) {
        app.global::<FigyelmeztetoAllapot>().set_ablak(0);
        self.aktiv_utak.clear();
    }
}

pub(super) fn serult_elrejtve(
    kezelo: &mut Kezelo,
    app: &AppWindow,
    utak: Vec<PathBuf>,
    hiba: Option<String>,
) {
    if !utak.is_empty() {
        let valtozott = kezelo.allapot.borrow_mut().sajat_rejtett_hozzaad(&utak);
        if valtozott {
            kezelo.modell.ujraepit();
            kezelo.kijeloles_frissites(app);
            nezo_felulet::filmszalag_frissites(app, &kezelo.allapot);
        }
        rejtett_kepek_felulet::rejtett_mappakat_ujraolvas(kezelo);
    }
    if let Some(hiba) = hiba {
        app.global::<HibasavAllapot>().set_szoveg(hiba.into());
    }
}

pub(super) fn diavetites_modositva(
    kezelo: &mut Kezelo,
    app: &AppWindow,
    ut: &std::path::Path,
    forgatas: Option<i32>,
    csillag: Option<bool>,
    erintett: &mut BTreeSet<usize>,
) {
    if let Some(lepes) = forgatas {
        if let Some(sor) = kezelo.allapot.borrow_mut().belyeg_ujrakerese(ut) {
            erintett.insert(sor);
        }
        if app.get_nezo_nyitva()
            && kezelo.allapot.borrow().nezo_celkep_ut().as_ref() == Some(&ut.to_path_buf())
        {
            app.set_nezo_forgatas(lepes);
        }
    }
    if let Some(csillagos) = csillag {
        let terkep = std::collections::HashMap::from([(ut.to_path_buf(), csillagos)]);
        let sorok = crate::felulet::csoportos_szerkesztes_felulet::jelek::csillagok_atvezetese(
            &mut kezelo.allapot.borrow_mut(),
            &terkep,
        );
        erintett.extend(sorok);
        let _ = kezelo
            .felulet_ki
            .send(super::racs_felulet::FeluletiEsemeny::CsillagValtozott(
                terkep,
            ));
        if app.get_nezo_nyitva()
            && kezelo.allapot.borrow().nezo_celkep_ut().as_ref() == Some(&ut.to_path_buf())
        {
            app.global::<crate::GyorsNezoAllapot>()
                .set_csillagos(csillagos);
        }
    }
}

pub(super) fn feldolgoz(
    kezelo: &mut Kezelo,
    app: &AppWindow,
    id: usize,
    foto: Foto,
    kep: Option<Pixelek>,
    szerkesztett: bool,
    erintett: &mut BTreeSet<usize>,
) -> bool {
    let aktualis_id =
        crate::nezo_eszkuz::aktualis_foto_id(&kezelo.allapot.borrow().fotok, id, &foto);
    if kep.is_none() && aktualis_id.is_some() {
        kezelo.serult.bejelol(&foto.ut);
    }
    let filmszalagban = app.get_nezo_nyitva()
        && aktualis_id
            .is_some_and(|aktualis_id| nezo_felulet::filmszalag_tartalmazza(app, aktualis_id));
    let jelvaltas = kezelo
        .allapot
        .borrow_mut()
        .szerkesztett_erkezett(id, &foto, szerkesztett);
    if jelvaltas.is_some() {
        // a szerkesztettség változott: a Mentés engedélyét újra kell vizsgálni (#872)
        let mentes = app.global::<crate::MentesAllapot>();
        mentes.set_tartalom(mentes.get_tartalom().wrapping_add(1));
    }
    erintett.extend(jelvaltas);
    let (sor, borito) = oldalsav_felulet::belyegkep_erkezett(
        &kezelo.allapot,
        &kezelo.oldalsav_kezelo,
        id,
        &foto,
        kep,
    );
    erintett.extend(sor);
    if let Some(aktualis_id) = aktualis_id {
        crate::keptalca::felulet::belyegkep_erkezett(aktualis_id, &foto.ut);
    }
    if filmszalagban {
        nezo_felulet::filmszalag_frissites(app, &kezelo.allapot);
    }
    borito
}
