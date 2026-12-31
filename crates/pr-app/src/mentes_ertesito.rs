//! A mentés értesítőjének cellái (PicasaPy `PicasaNotifier.qml`): minden mentés külön cellát
//! kap, a korábbiak alá. Mindegyik a saját órája szerint csúszik ki (`hibasav.slint`), és a
//! kicsúszás végén kéri a törlését a modellből.

use std::cell::Cell;
use std::path::Path;
use std::rc::Rc;

use slint::{ComponentHandle, Model, ModelRc, VecModel};

use crate::{AppWindow, HibasavAllapot, MentesiCella};

/// A cellák modellje és a következő cella azonosítója.
pub(crate) struct Ertesito {
    cellak: Rc<VecModel<MentesiCella>>,
    kovetkezo: Cell<i32>,
}

impl Ertesito {
    /// A modell a felületre kerül, és a kicsúszott cellák törlése be van kötve.
    pub(crate) fn bekot(app: &AppWindow) -> Self {
        let cellak = Rc::new(VecModel::<MentesiCella>::default());
        let ablak = app.global::<HibasavAllapot>();
        ablak.set_mentesi_cellak(ModelRc::from(Rc::clone(&cellak)));
        let torlendo = Rc::clone(&cellak);
        ablak.on_mentes_eltavolitas(move |azonosito| {
            let sor = torlendo.iter().position(|c| c.azonosito == azonosito);
            if let Some(sor) = sor {
                torlendo.remove(sor);
            }
        });
        Self {
            cellak,
            kovetkezo: Cell::new(0),
        }
    }

    /// Új cella a kész másolatról; a kattintás a másolat mappájára visz.
    pub(crate) fn masolat_mentve(&self, cel: &Path) {
        let azonosito = self.kovetkezo.get();
        self.kovetkezo.set(azonosito.wrapping_add(1));
        let mappa = cel.parent().and_then(Path::to_str).unwrap_or_default();
        self.cellak.push(MentesiCella {
            azonosito,
            szoveg: "A másolat mentve".into(),
            utasitas: "a megtekintéshez kattintson ide".into(),
            mappa: mappa.into(),
        });
    }
}
