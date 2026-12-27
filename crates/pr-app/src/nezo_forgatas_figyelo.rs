//! A nyitott néző képének állása: az ini `rotate=` sorának követése háttérszálon (#683).
//!
//! A felület szála csak a nézett kép útvonalát küldi el, az ini-t a háttérszál olvassa, és a
//! negyedfordulatot csak változáskor küldi vissza.

use std::path::PathBuf;
use std::sync::mpsc::{self, Receiver, RecvTimeoutError, Sender};
use std::time::Duration;

use slint::ComponentHandle;

use crate::belyeg_szerkesztes::Szerkesztesek;
use crate::AppWindow;

/// Ilyen sűrűn nézi a háttérszál a nézett kép ini-jét.
const FIGYELES: Duration = Duration::from_millis(500);

/// A háttérszál két csatornája: a figyelendő útvonal oda, az állás vissza.
struct Csatorna {
    keres: Sender<Option<PathBuf>>,
    valasz: Receiver<(PathBuf, u8)>,
}

/// A nézett kép állásának követése; a háttérszál az első figyelt képnél indul.
#[derive(Default)]
pub(super) struct ForgatasFigyelo {
    csatorna: Option<Csatorna>,
    kert: Option<PathBuf>,
    ismert: Option<(PathBuf, u8)>,
}

impl ForgatasFigyelo {
    /// A `betoltott` a nagy képpel már megérkezett, nézett kép útvonala; `None`, ha nincs ilyen.
    pub(super) fn kovet(&mut self, app: &AppWindow, betoltott: Option<PathBuf>) {
        if self.kert != betoltott {
            self.kert.clone_from(&betoltott);
            self.ismert = None;
            if self.csatorna.is_none() && betoltott.is_some() {
                self.csatorna = Some(indit());
            }
            if let Some(csatorna) = &self.csatorna {
                // a háttérszál csak a program bezárásakor áll le
                let _ = csatorna.keres.send(betoltott.clone());
            }
        }
        if let Some(csatorna) = &self.csatorna {
            while let Ok(valasz) = csatorna.valasz.try_recv() {
                self.ismert = Some(valasz);
            }
        }
        if app.global::<crate::GyorsNezoAllapot>().get_aktiv()
            && app.global::<crate::GyorsNezoAllapot>().get_forgatas_helyi()
        {
            return;
        }
        let Some((ut, forgatas)) = &self.ismert else {
            return;
        };
        if Some(ut) == betoltott.as_ref() && app.get_nezo_forgatas() != i32::from(*forgatas) {
            app.set_nezo_forgatas((*forgatas).into());
        }
    }
}

fn indit() -> Csatorna {
    let (keres, keresek) = mpsc::channel::<Option<PathBuf>>();
    let (ki, valasz) = mpsc::channel();
    std::thread::spawn(move || {
        let szerkesztesek = Szerkesztesek::uj();
        let mut figyelt = None;
        let mut elkuldott = None;
        loop {
            match keresek.recv_timeout(FIGYELES) {
                Ok(uj) => {
                    figyelt = uj;
                    elkuldott = None;
                }
                Err(RecvTimeoutError::Timeout) => {}
                Err(RecvTimeoutError::Disconnected) => break,
            }
            let Some(ut) = &figyelt else {
                continue;
            };
            let allas: (PathBuf, u8) = (ut.clone(), szerkesztesek.olvas(ut).forgatas());
            if elkuldott.as_ref() != Some(&allas) {
                if ki.send(allas.clone()).is_err() {
                    break;
                }
                elkuldott = Some(allas);
            }
        }
    });
    Csatorna { keres, valasz }
}
