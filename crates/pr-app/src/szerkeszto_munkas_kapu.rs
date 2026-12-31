//! A mentő szál kapuja a mappa áthelyezése és átnevezése alatt (#1135). A mozgató szál a
//! tényleges lemezművelet idejére lezárja a régi gyökeret, a mentő szál írás előtt megvárja, és
//! a lezárult mozgatás szerint az új útra ír. A kaput az őrző eldobása nyitja, ezért hiba, pánik
//! és kilépés után sem ragad be. A felület szálára sem a zárás, sem a nyitás nem vár.

use std::path::{Path, PathBuf};
#[cfg(test)]
use std::sync::mpsc::{Receiver, Sender};
use std::sync::{Arc, Condvar, Mutex, MutexGuard, PoisonError};

use crate::athelyezes::mappa::atirt_ut;

#[derive(Default)]
struct Allas {
    /// A futó mozgatások régi gyökerei.
    zart: Vec<PathBuf>,
    /// A sikeres mozgatások (régi, új) párjai időrendben.
    mozgatasok: Vec<(PathBuf, PathBuf)>,
    /// Ennyit vett át a felület: az azóta kért mentés útja már az új.
    atvett: usize,
    /// A mentő szál most ide ír.
    irt: Option<PathBuf>,
    /// A mentő szál a kapun áll.
    var: bool,
}

#[derive(Default)]
struct Belso {
    allas: Mutex<Allas>,
    valtozas: Condvar,
    /// Próbához: a zárás után a mozgató szál itt megáll.
    #[cfg(test)]
    zaras_utan: Mutex<Option<(Receiver<()>, Sender<()>)>>,
}

/// A mentő szál és a mozgató szálak közös kapuja.
#[derive(Clone, Default)]
pub(crate) struct MentesKapu(Arc<Belso>);

/// A lezárt gyökér őrzője: eldobva nyit.
pub(crate) struct KapuOrzo {
    kapu: MentesKapu,
    regi: PathBuf,
    uj: Option<PathBuf>,
}

/// A mentő szál írásjoga: amíg él, a kép feletti mappa mozgatása nem indul el.
pub(super) struct IrasJog {
    kapu: MentesKapu,
    ut: PathBuf,
}

impl MentesKapu {
    fn allas(&self) -> MutexGuard<'_, Allas> {
        self.0.allas.lock().unwrap_or_else(PoisonError::into_inner)
    }

    fn varj<'a>(&self, allas: MutexGuard<'a, Allas>) -> MutexGuard<'a, Allas> {
        self.0
            .valtozas
            .wait(allas)
            .unwrap_or_else(PoisonError::into_inner)
    }

    /// A mozgatás kezdete: a gyökér alatti futó írást megvárja, az újak az őrző eldobásáig várnak.
    #[must_use]
    pub(crate) fn zar(&self, regi: &Path) -> KapuOrzo {
        let orzo = KapuOrzo {
            kapu: self.clone(),
            regi: regi.to_path_buf(),
            uj: None,
        };
        let mut allas = self.allas();
        allas.zart.push(regi.to_path_buf());
        while allas.irt.as_ref().is_some_and(|ut| ut.starts_with(regi)) {
            allas = self.varj(allas);
        }
        drop(allas);
        #[cfg(test)]
        self.teszt_megallas();
        orzo
    }

    /// A felület átvette a lezárt mozgatásokat: az ezután kért mentés útja nem íródik át.
    pub(crate) fn atveve(&self) {
        let mut allas = self.allas();
        allas.atvett = allas.mozgatasok.len();
    }

    /// A most kért mentés útja ennyi mozgatás utáni.
    pub(super) fn atvett(&self) -> usize {
        self.allas().atvett
    }

    /// A mentő szál írás előtt: megvárja a kép útját fedő mozgatást, és a kérés (`ettol`) óta
    /// lezárultak szerinti útra ad írásjogot. Meghiúsult mozgatás után ez a régi út.
    #[must_use]
    pub(super) fn iras_kezd(&self, ut: &Path, ettol: usize) -> IrasJog {
        let mut allas = self.allas();
        loop {
            let mai = mai_ut(&allas.mozgatasok, ut, ettol);
            if !allas.zart.iter().any(|gyoker| mai.starts_with(gyoker)) {
                allas.var = false;
                allas.irt = Some(mai.clone());
                self.0.valtozas.notify_all();
                return IrasJog {
                    kapu: self.clone(),
                    ut: mai,
                };
            }
            allas.var = true;
            allas = self.varj(allas);
        }
    }

    /// Ha a mentő szál a kapun áll, megvárja, amíg továbbléphet. Igaz, ha várni kellett.
    pub(super) fn varj_amig_var(&self) -> bool {
        let mut allas = self.allas();
        let varni_kellett = allas.var;
        while allas.var {
            allas = self.varj(allas);
        }
        varni_kellett
    }

    #[cfg(test)]
    fn teszt_megallas(&self) {
        let kapu = self
            .0
            .zaras_utan
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .take();
        if let Some((feloldas, elert)) = kapu {
            let _ = elert.send(());
            let _ = feloldas.recv();
        }
    }

    #[cfg(test)]
    pub(crate) fn teszt_zaras_utan_megall(&self, feloldas: Receiver<()>, elert: Sender<()>) {
        *self
            .0
            .zaras_utan
            .lock()
            .unwrap_or_else(PoisonError::into_inner) = Some((feloldas, elert));
    }
}

/// A kérés óta lezárult mozgatások sorban, mindegyik egyszer: oda és vissza mozgatás sem körözhet.
fn mai_ut(mozgatasok: &[(PathBuf, PathBuf)], ut: &Path, ettol: usize) -> PathBuf {
    mozgatasok
        .iter()
        .skip(ettol)
        .fold(ut.to_path_buf(), |ut, (regi, uj)| {
            atirt_ut(&ut, regi, uj).unwrap_or(ut)
        })
}

impl KapuOrzo {
    /// A mozgatás sikerült: a nyitás után a várakozó mentés az új útra ír.
    pub(crate) fn sikerult(&mut self, uj: &Path) {
        self.uj = Some(uj.to_path_buf());
    }
}

impl Drop for KapuOrzo {
    fn drop(&mut self) {
        let mut allas = self.kapu.allas();
        if let Some(hely) = allas.zart.iter().position(|ut| *ut == self.regi) {
            allas.zart.remove(hely);
        }
        if let Some(uj) = self.uj.take() {
            allas.mozgatasok.push((self.regi.clone(), uj));
        }
        self.kapu.0.valtozas.notify_all();
    }
}

impl IrasJog {
    /// Az út, ahová most írni kell.
    pub(super) fn ut(&self) -> &Path {
        &self.ut
    }
}

impl Drop for IrasJog {
    fn drop(&mut self) {
        self.kapu.allas().irt = None;
        self.kapu.0.valtozas.notify_all();
    }
}

#[cfg(test)]
#[path = "szerkeszto_munkas_kapu_tesztek.rs"]
mod tesztek;
