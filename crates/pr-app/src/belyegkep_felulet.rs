//! A késve érkező bélyegképek, a filmszalag összehangolása és a sérült képek figyelése.

use std::collections::{BTreeSet, HashMap, HashSet};
use std::path::{Path, PathBuf};
use std::sync::mpsc::Sender;
use std::time::{Duration, Instant};

use pr_thumbs::belyegkep::Pixelek;
use slint::ComponentHandle;

use super::{nezo_felulet, oldalsav_felulet, rejtett_kepek_felulet, Kezelo};
use crate::diavetites_felulet::IrasEredmeny;
use crate::felulet::csoportos_szerkesztes_felulet::jelek;
use crate::figyelmezteto_felulet::feltolt;
use crate::mappa_muveletek::IroSzalak;
use crate::munkasok::{Eredmeny, Foto};
use crate::serult_kep::SerultUzenet;
use crate::{AppWindow, FigyelmeztetoAllapot, HibasavAllapot};

/// A PicasaPy `brokenPhotoBatchTimer` gyűjtőablaka.
const GYUJTO_ABLAK: Duration = Duration::from_millis(400);
/// A `FigyelmeztetoAllapot.ablak` értéke a sérült kép ablakánál.
const SERULT_ABLAK: i32 = 5;

/// A betölthetetlen képek gyűjtése és elrejtésének felajánlása (PicasaPy `brokenPhotoDialog`).
#[derive(Default)]
pub(super) struct SerultFigyelo {
    jelzett: HashSet<PathBuf>,
    /// A PicasaPy `pendingIds`: az elrejtés és a „Ne rejtse el” üríti, a Mégse, az Esc és a
    /// külső kattintás nem, így a következő sérült képnél ezek is újra megjelennek.
    fuggok: Vec<PathBuf>,
    hatarido: Option<Instant>,
}

impl SerultFigyelo {
    pub(super) fn utem(&mut self, app: &AppWindow) {
        if !self.hatarido.is_some_and(|t| Instant::now() >= t) {
            return;
        }
        let ablak = app.global::<FigyelmeztetoAllapot>();
        let nyitva = ablak.get_ablak();
        // más ablak fölé nem nyílik: megvárja, a saját ablakát viszont helyben frissíti
        if nyitva != 0 && nyitva != SERULT_ABLAK {
            return;
        }
        self.hatarido = None;
        if self.fuggok.is_empty() {
            return;
        }
        let mut uzenet = String::from("A PicaRust problémába ütközött a fájl(ok) betöltése során");
        for nev in self.fuggok.iter().filter_map(|ut| ut.file_name()) {
            uzenet.push('\n');
            uzenet.push_str(&nev.to_string_lossy());
        }
        uzenet.push_str("\nEl szeretné rejteni a lemezen található fájlokat?");
        let sorok: Vec<slint::SharedString> = uzenet
            .lines()
            .flat_map(|sor| pr_render::szoveg_tordeles::sorokra(sor, 12.0, 310.0))
            .map(Into::into)
            .collect();
        // nyitott ablaknál a modell marad: a cseréje rajzolás közben pánikol
        if let Some(modell) = feltolt(ablak.get_serult_nevek(), sorok) {
            ablak.set_serult_nevek(modell);
        }
        if nyitva == 0 {
            ablak.set_fokusz(0);
            ablak.set_kihagy(false);
            ablak.set_ablak(SERULT_ABLAK);
        }
    }

    fn bejelol(&mut self, ut: PathBuf) {
        if self.jelzett.insert(ut.clone()) {
            self.fuggok.push(ut);
            self.hatarido = Some(Instant::now() + GYUJTO_ABLAK);
        }
    }

    /// Az írószálat a kilépés a `irok` eldobásakor bevárja.
    pub(super) fn elrejt(
        &mut self,
        app: &AppWindow,
        eredmeny_ki: &Sender<Eredmeny>,
        irok: &mut IroSzalak,
    ) {
        app.global::<FigyelmeztetoAllapot>().set_ablak(0);
        let utak = std::mem::take(&mut self.fuggok);
        if utak.is_empty() {
            return;
        }
        let ki = eredmeny_ki.clone();
        let szal = std::thread::Builder::new()
            .name("serult-elrejtes".into())
            .spawn(move || {
                let (elrejtett, hiba) = jelek::kepek_elrejtese(&utak);
                let _ = ki.send(Eredmeny::Serult(SerultUzenet::Elrejtve(elrejtett, hiba)));
            });
        match szal {
            Ok(szal) => irok.felvesz(szal),
            Err(hiba) => app
                .global::<HibasavAllapot>()
                .set_szoveg(format!("A fájlok elrejtése nem indult el: {hiba}").into()),
        }
    }

    /// „Ne rejtse el”: a várakozó lista ürül, írás nincs.
    pub(super) fn elvet(&mut self, app: &AppWindow) {
        app.global::<FigyelmeztetoAllapot>().set_ablak(0);
        self.fuggok.clear();
    }
}

pub(super) fn serult_uzenet(kezelo: &mut Kezelo, app: &AppWindow, uzenet: SerultUzenet) {
    match uzenet {
        SerultUzenet::Talalat(ut) => {
            if kezelo.allapot.borrow().fotok.iter().any(|f| f.ut == ut) {
                kezelo.serult.bejelol(ut);
            }
        }
        SerultUzenet::Elrejtve(utak, hiba) => serult_elrejtve(kezelo, app, &utak, hiba),
    }
}

fn serult_elrejtve(kezelo: &mut Kezelo, app: &AppWindow, utak: &[PathBuf], hiba: Option<String>) {
    if !utak.is_empty() {
        let valtozott = kezelo.allapot.borrow_mut().sajat_rejtett_hozzaad(utak);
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

fn nezett_kep(kezelo: &Kezelo, app: &AppWindow, ut: &Path) -> bool {
    app.get_nezo_nyitva() && kezelo.allapot.borrow().nezo_celkep_ut().as_deref() == Some(ut)
}

fn nezo_csillaga(kezelo: &Kezelo, app: &AppWindow, ut: &Path, csillagos: bool) {
    if nezett_kep(kezelo, app, ut) {
        app.global::<crate::GyorsNezoAllapot>()
            .set_csillagos(csillagos);
    }
}

/// A diavetítés írásainak átvezetése a rácson és a nézőn.
pub(super) fn diavetites_modositva(
    kezelo: &mut Kezelo,
    app: &AppWindow,
    valasz: &IrasEredmeny,
    erintett: &mut BTreeSet<usize>,
) {
    match valasz {
        IrasEredmeny::RacsCsillag { ut, csillag, sorok } => {
            erintett.extend(sorok);
            nezo_csillaga(kezelo, app, ut, *csillag);
        }
        IrasEredmeny::CsillagKesz {
            ut,
            eredmeny: Ok(csillagos),
        } => {
            // a lemez állapota eltérhet az előre átváltottól
            let terkep = HashMap::from([(ut.clone(), *csillagos)]);
            erintett.extend(jelek::csillagok_atvezetese(
                &mut kezelo.allapot.borrow_mut(),
                &terkep,
            ));
            let _ = kezelo
                .felulet_ki
                .send(super::racs_felulet::FeluletiEsemeny::CsillagValtozott(
                    terkep,
                ));
            nezo_csillaga(kezelo, app, ut, *csillagos);
        }
        IrasEredmeny::ForgatasKesz {
            ut,
            eredmeny: Ok(Some(lepes)),
            ..
        } => {
            if let Some(sor) = kezelo.allapot.borrow_mut().belyeg_ujrakerese(ut) {
                erintett.insert(sor);
            }
            if nezett_kep(kezelo, app, ut) {
                app.set_nezo_forgatas(*lepes);
            }
        }
        _ => {}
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
