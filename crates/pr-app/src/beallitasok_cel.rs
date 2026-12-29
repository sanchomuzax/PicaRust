//! Az importálási célmappa háttérbeli feloldása, mentése és hatása (#1100).

use std::path::Path;
use std::sync::mpsc::{self, Receiver, RecvTimeoutError, Sender};
use std::sync::Arc;
use std::time::Duration;

use slint::ComponentHandle;

use super::{
    importcel_figyelese, sortores_jelzese, sortoreses_e, Hatasok, MunkamenetRc, OLVASAS_VARAKOZAS,
};
use crate::beallitas_tar::BeallitasIro;
use crate::felulet_generalt::{AppWindow, BeallitasokAllapot, HibasavAllapot};
use crate::naplo;

/// Kilépéskor legfeljebb ennyit vár a még függő célmappa mentésére.
const KILEPESI_CEL_VARAKOZAS: Duration = Duration::from_secs(5);

/// A választott célmappa mentendő alakja (`Err(true)`: nem UTF-8, `Err(false)`: nincs ilyen
/// mappa); háttérszálon hívott.
pub(crate) type CelFeloldo = Arc<dyn Fn(&Path) -> Result<String, bool> + Send + Sync>;

/// Miért nem menthető a választott célmappa.
enum CelHiba {
    NemLetezo,
    NemUtf8,
    Sortoreses,
}

struct CelKeres {
    /// A választott alak.
    eredeti: String,
    /// A kéréskori mentett érték: csak az első kérésnél mag, utána a szál a saját legutóbb
    /// mentett értékéhez hasonlít.
    regi: String,
}

enum CelUzenet {
    Keres(CelKeres),
    Leall,
}

/// Egy kérés válasza.
pub(super) struct FeloldottCel {
    /// A kérés után érvényes cél: feloldva, sikertelen esetben a régi.
    vegso: String,
    hiba: Option<CelHiba>,
    /// Figyelés csak eltérő feloldott célnál indul (PicasaPy).
    figyelendo: bool,
}

/// A kérő oldal, a Slint visszahívások ezt tartják.
#[derive(Clone)]
pub(super) struct CelKero(Sender<CelUzenet>);

impl CelKero {
    /// Sorba teszi a kérést; a válaszig a cél függőben van.
    pub(super) fn kerj(&self, munkamenet: &MunkamenetRc, eredeti: String, regi: String) {
        munkamenet
            .borrow_mut()
            .fuggo_celok
            .push_back(eredeti.clone());
        let keres = CelUzenet::Keres(CelKeres { eredeti, regi });
        if self.0.send(keres).is_err() {
            naplo("az importálási cél mentő szála leállt");
        }
    }
}

/// Az egyetlen mentő szál; eldobása a kilépés, ami a függő mentést korlátos ideig bevárja.
pub(super) struct CelMento {
    kero: CelKero,
    kesz: Receiver<()>,
}

impl CelMento {
    /// Elindítja a szálat; a válaszok a visszaadott csatornán jönnek.
    pub(super) fn indit(
        iro: Option<BeallitasIro>,
        feloldo: CelFeloldo,
    ) -> (Self, Receiver<FeloldottCel>) {
        let (ki, be) = mpsc::channel();
        let (valasz_ki, valasz_be) = mpsc::channel();
        let (kesz_ki, kesz) = mpsc::channel();
        mento_szal(be, valasz_ki, iro, feloldo, kesz_ki);
        let kero = CelKero(ki);
        (Self { kero, kesz }, valasz_be)
    }

    pub(super) fn kero(&self) -> CelKero {
        self.kero.clone()
    }
}

impl Drop for CelMento {
    fn drop(&mut self) {
        // a sorban álló kérések még lefutnak, de a kilépés nem akadhat el egy néma megosztáson
        drop(self.kero.0.send(CelUzenet::Leall));
        match self.kesz.recv_timeout(KILEPESI_CEL_VARAKOZAS) {
            Ok(()) => {}
            Err(RecvTimeoutError::Timeout) => {
                naplo("az importálási cél mentése kilépéskor túllépte a határidőt");
            }
            Err(RecvTimeoutError::Disconnected) => {
                naplo("az importálási cél mentő szála elszállt");
            }
        }
    }
}

/// A célmappa feloldása és mentése sorban, ahogy a PicasaPy `setDefaultDestination` teszi:
/// előbb a mappa létét ellenőrzi, majd a mutatott mappát menti. Ugyanez a szál hasonlít a
/// legutóbb mentett értékhez, így a második OK nem veszti el az elsőt. Sikertelen feloldáskor
/// semmi nem mentődik.
fn mento_szal(
    be: Receiver<CelUzenet>,
    ki: Sender<FeloldottCel>,
    iro: Option<BeallitasIro>,
    feloldo: CelFeloldo,
    kesz: Sender<()>,
) {
    std::thread::spawn(move || {
        let mut legutobb: Option<String> = None;
        for uzenet in be {
            let CelUzenet::Keres(keres) = uzenet else {
                break;
            };
            let regi = legutobb.take().unwrap_or(keres.regi);
            let (vegso, hiba) = match feloldo(Path::new(&keres.eredeti)) {
                Ok(feloldott) if sortoreses_e(&feloldott) => {
                    (regi.clone(), Some(CelHiba::Sortoreses))
                }
                Ok(feloldott) => (feloldott, None),
                Err(true) => (regi.clone(), Some(CelHiba::NemUtf8)),
                Err(false) => (regi.clone(), Some(CelHiba::NemLetezo)),
            };
            let figyelendo = vegso != regi;
            if let Some(iro) = iro.as_ref().filter(|_| figyelendo) {
                iro.ment(vec![(
                    crate::importalas_felulet_beallitas::KULCS_ALAP_CEL,
                    crate::mappalista_nezet::TaroltErtek::Szoveg(vegso.clone()),
                )]);
                if !iro.varj_hataridovel(OLVASAS_VARAKOZAS) {
                    naplo("az importálási cél mentése nem ért véget időben");
                }
            }
            legutobb = Some(vegso.clone());
            // bezárt programnál nincs, akinek jelenteni
            drop(ki.send(FeloldottCel {
                vegso,
                hiba,
                figyelendo,
            }));
        }
        // a kilépés erre vár
        let _ = kesz.send(());
    });
}

fn nem_utf8_jelzese(app: &AppWindow) {
    app.global::<HibasavAllapot>().set_szoveg(
        "A mappa neve nem menthető szövegként, ezért nem lehet az importált képek mentési helye."
            .into(),
    );
}

/// A válasz hatása: az importáló célja, a párbeszéd mezői és a figyelés. Ha újabb kérés is
/// függőben van, a mezők a legutóbb választott alakot mutatják tovább. Sikertelen feloldáskor
/// az importáló nem változik; a nem létező mappa a PicasaPyban is némán marad ki.
pub(super) fn valasz_alkalmazasa(
    app: &AppWindow,
    munkamenet: &MunkamenetRc,
    hatasok: &Hatasok,
    valasz: FeloldottCel,
) {
    match valasz.hiba {
        None => hatasok.importalas.alap_cel_frissitese(app, &valasz.vegso),
        Some(CelHiba::Sortoreses) => sortores_jelzese(app),
        Some(CelHiba::NemUtf8) => nem_utf8_jelzese(app),
        Some(CelHiba::NemLetezo) => {}
    }
    let (utolso, valasztva) = {
        let mut m = munkamenet.borrow_mut();
        m.fuggo_celok.pop_front();
        let utolso = m.fuggo_celok.is_empty();
        if utolso {
            // a megnyitás még úton lévő, régi olvasása sem írhatja vissza az előzőt
            m.kesoi_cel = Some(valasz.vegso.clone());
            if let Some(alap) = m.alap.as_mut() {
                alap.import_cel.clone_from(&valasz.vegso);
            }
        }
        (utolso, m.cel_valasztva)
    };
    if utolso {
        let b = app.global::<BeallitasokAllapot>();
        b.set_import_cel(valasz.vegso.as_str().into());
        if !valasztva {
            b.set_p_import_cel(valasz.vegso.as_str().into());
        }
    }
    if valasz.figyelendo {
        if let Some(figyeles) = hatasok.figyeles.clone() {
            importcel_figyelese(figyeles, valasz.vegso);
        }
    }
}
