//! A mentő szál kapuja a mappa áthelyezése és átnevezése alatt (#1135). A mozgató szál a
//! tényleges lemezművelet idejére lezárja a régi gyökeret, a mentő szál írás előtt megvárja, és
//! a lezárult mozgatás szerint az új útra ír. A kaput az őrző eldobása nyitja, ezért hiba, pánik
//! és kilépés után sem ragad be. A felület szálára sem a zárás, sem a nyitás nem vár. Több képet
//! író tétel egyszerre kapja meg minden útjára az írásjogot, vagy egyikre sem: részleges joggal
//! senki nem vár, ezért holtpont nem lehet.

use std::path::{Path, PathBuf};
#[cfg(test)]
use std::sync::mpsc::{Receiver, Sender};
use std::sync::{Arc, Condvar, Mutex, MutexGuard, PoisonError};
use std::time::Instant;

use crate::athelyezes::mappa::atirt_ut;

#[derive(Default)]
struct Allas {
    /// A futó mozgatások régi gyökerei.
    zart: Vec<PathBuf>,
    /// A sikeres mozgatások (régi, új) párjai időrendben.
    mozgatasok: Vec<(PathBuf, PathBuf)>,
    /// Ennyit vett át a felület: az azóta kért mentés útja már az új.
    atvett: usize,
    /// Ide írnak most; ugyanaz az út kétszer is szerepelhet (mentő szál és felirat író).
    irt: Vec<PathBuf>,
    /// Ennyi író áll a kapun.
    var: usize,
    /// Az utolsó nyitás, amely mögött író várt: a kilépési határidő innen indul újra.
    utolso_nyitas: Option<Instant>,
    /// Az indult és a véget ért mappamozgatások, a célválasztástól a mozgató szál végéig.
    indult: usize,
    veget_ert: usize,
}

#[derive(Default)]
struct Belso {
    allas: Mutex<Allas>,
    valtozas: Condvar,
    /// Próbához: a zárás után a mozgató szál itt megáll.
    #[cfg(test)]
    zaras_utan: Mutex<Option<(Receiver<()>, Sender<()>)>>,
}

/// Egy futó mappamozgatás jele: amíg él, a mozgatás alatt kért köteg várakozik.
pub(crate) struct MozgatasJel(MentesKapu);

/// A mentő szál és a mozgató szálak közös kapuja.
#[derive(Clone, Default)]
pub(crate) struct MentesKapu(Arc<Belso>);

/// A lezárt gyökér őrzője: eldobva nyit.
pub(crate) struct KapuOrzo {
    kapu: MentesKapu,
    regi: PathBuf,
    uj: Option<PathBuf>,
}

/// Egy író írásjoga: amíg él, a képei feletti mappa mozgatása nem indul el.
pub(crate) struct IrasJog {
    kapu: MentesKapu,
    utak: Vec<PathBuf>,
    mozgatasok: usize,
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

    /// Egy mappamozgatás indulása; a jel eldobásakor ér véget, hiba és pánik után is.
    #[must_use]
    pub(crate) fn mozgatas_indul(&self) -> MozgatasJel {
        self.allas().indult += 1;
        MozgatasJel(self.clone())
    }

    /// Az eddig indult mappamozgatások száma.
    pub(crate) fn indult_mozgatasok(&self) -> usize {
        self.allas().indult
    }

    /// Megvárja az első `n` mappamozgatás végét.
    pub(crate) fn varj_mozgatasra(&self, n: usize) {
        let mut allas = self.allas();
        if allas.veget_ert >= n {
            return;
        }
        allas.var += 1;
        self.0.valtozas.notify_all();
        while allas.veget_ert < n {
            allas = self.varj(allas);
        }
        allas.var -= 1;
        self.0.valtozas.notify_all();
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
        while allas.irt.iter().any(|ut| ut.starts_with(regi)) {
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
    pub(crate) fn atvett(&self) -> usize {
        self.allas().atvett
    }

    /// Az `ettol` mozgatás utáni út mai alakja.
    pub(super) fn mai_ut(&self, ut: &Path, ettol: usize) -> PathBuf {
        mai_ut(&self.allas().mozgatasok, ut, ettol)
    }

    /// Az átvett mozgatások száma már eléri az `n`-et: a felület az új utakat ismeri.
    pub(crate) fn atvette(&self, n: usize) -> bool {
        self.atvett() >= n
    }

    /// Egyetlen kép írása előtt; lásd [`Self::iras_kezd_tobb`].
    #[must_use]
    pub(crate) fn iras_kezd(&self, ut: &Path, ettol: usize) -> IrasJog {
        self.iras_kezd_tobb(std::slice::from_ref(&ut.to_path_buf()), ettol)
    }

    /// Írás előtt: megvárja a képek útját fedő mozgatásokat, és a kérés (`ettol`) óta lezárultak
    /// szerinti utakra ad egyszerre írásjogot. Meghiúsult mozgatás után ez a régi út.
    #[must_use]
    pub(crate) fn iras_kezd_tobb(&self, utak: &[PathBuf], ettol: usize) -> IrasJog {
        let mut allas = self.allas();
        let mut varakozik = false;
        loop {
            let maiak: Vec<PathBuf> = utak
                .iter()
                .map(|ut| mai_ut(&allas.mozgatasok, ut, ettol))
                .collect();
            let zarva = |mai: &PathBuf| allas.zart.iter().any(|gyoker| mai.starts_with(gyoker));
            if !maiak.iter().any(zarva) {
                allas.var -= usize::from(varakozik);
                allas.irt.extend(maiak.iter().cloned());
                let mozgatasok = allas.mozgatasok.len();
                self.0.valtozas.notify_all();
                return IrasJog {
                    kapu: self.clone(),
                    utak: maiak,
                    mozgatasok,
                };
            }
            if !varakozik {
                varakozik = true;
                allas.var += 1;
                self.0.valtozas.notify_all();
            }
            allas = self.varj(allas);
        }
    }

    /// Ha író áll a kapun, megvárja, amíg mind továbbléphet. Igaz, ha várni kellett.
    pub(super) fn varj_amig_var(&self) -> bool {
        let mut allas = self.allas();
        let varni_kellett = allas.var > 0;
        while allas.var > 0 {
            allas = self.varj(allas);
        }
        varni_kellett
    }

    /// Az utolsó nyitás ideje, ha mögötte író várt.
    pub(super) fn utolso_nyitas(&self) -> Option<Instant> {
        self.allas().utolso_nyitas
    }

    /// Próbához: megvárja, hogy legalább `n` író álljon a kapun. Hamis, ha nem lett meg időben.
    #[cfg(test)]
    pub(crate) fn teszt_varakozokra(&self, n: usize, hatarido: std::time::Duration) -> bool {
        let hatar = Instant::now() + hatarido;
        let mut allas = self.allas();
        while allas.var < n {
            let marad = hatar.saturating_duration_since(Instant::now());
            if marad.is_zero() {
                return false;
            }
            allas = self
                .0
                .valtozas
                .wait_timeout(allas, marad)
                .unwrap_or_else(PoisonError::into_inner)
                .0;
        }
        true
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
        if allas.var > 0 {
            allas.utolso_nyitas = Some(Instant::now());
        }
        self.kapu.0.valtozas.notify_all();
    }
}

impl Drop for MozgatasJel {
    fn drop(&mut self) {
        let mut allas = self.0.allas();
        allas.veget_ert += 1;
        if allas.var > 0 {
            allas.utolso_nyitas = Some(Instant::now());
        }
        self.0 .0.valtozas.notify_all();
    }
}

impl IrasJog {
    /// Az út, ahová most írni kell; egyképes jognál az egyetlen.
    pub(crate) fn ut(&self) -> &Path {
        &self.utak[0]
    }

    /// Az utak, ahová most írni kell, a kérés sorrendjében.
    pub(crate) fn utak(&self) -> &[PathBuf] {
        &self.utak
    }

    /// Ennyi mozgatás utániak az utak.
    pub(crate) fn mozgatasok(&self) -> usize {
        self.mozgatasok
    }
}

impl Drop for IrasJog {
    fn drop(&mut self) {
        let mut allas = self.kapu.allas();
        for ut in &self.utak {
            if let Some(hely) = allas.irt.iter().position(|irt| irt == ut) {
                allas.irt.swap_remove(hely);
            }
        }
        self.kapu.0.valtozas.notify_all();
    }
}

#[cfg(test)]
#[path = "szerkeszto_munkas_kapu_tesztek.rs"]
mod tesztek;
