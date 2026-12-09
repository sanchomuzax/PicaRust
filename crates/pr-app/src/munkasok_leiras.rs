//! A mappafejlécek leírása (#414): olvasás a háttérszálon, a szerkesztett leírás sorosított
//! mentése. A `.picasa.ini`-t csak a `pr-ini` írja, a felület szála nem végez lemezműveletet.

use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::mpsc::{self, Sender};
use std::sync::Arc;
use std::time::Duration;

use super::{Eredmeny, Mappa};
use crate::{naplo, prioritas};

/// Kilépéskor ennyit vár a még függő mentések lezárására.
const LEZARASI_VARAKOZAS: Duration = Duration::from_millis(500);

/// A nem üres mappaleírások, mappaútvonal szerint. A hívó háttérszál, mert minden mappa
/// `.picasa.ini` fájlját megnyitja.
pub(super) fn mappa_leirasok_olvas(mappak: &[Mappa]) -> HashMap<PathBuf, String> {
    let mut leirasok = HashMap::new();
    for mappa in mappak {
        if leirasok.contains_key(&mappa.ut) {
            continue;
        }
        let szoveg = pr_ini::iras::mappa_leiras_olvas(&mappa.ut);
        if !szoveg.is_empty() {
            leirasok.insert(mappa.ut.clone(), szoveg);
        }
    }
    leirasok
}

enum LeirasUzenet {
    Ment(PathBuf, String),
    /// Nyugtát küld, ha az addig sorba állított mentések mind lefutottak.
    Szinkron(Sender<()>),
}

/// Sorosított háttérszálon író mappaleírás-mentő; az eredményt `MappaLeirasMentve` üzenet hozza.
pub(crate) struct LeirasIro {
    ki: Sender<LeirasUzenet>,
    fuggoben: Arc<AtomicUsize>,
}

impl LeirasIro {
    pub(crate) fn indit(eredmeny_ki: Sender<Eredmeny>) -> Self {
        let (ki, be) = mpsc::channel::<LeirasUzenet>();
        std::thread::spawn(move || {
            prioritas::sajat_szal(prioritas::HATTER);
            for uzenet in be {
                match uzenet {
                    LeirasUzenet::Ment(mappa, szoveg) => {
                        let eredmeny = pr_ini::iras::mappa_leiras_ir(&mappa, &szoveg)
                            .map_err(|hiba| hiba.to_string());
                        let _ = eredmeny_ki.send(Eredmeny::MappaLeirasMentve { mappa, eredmeny });
                    }
                    LeirasUzenet::Szinkron(nyugta) => {
                        let _ = nyugta.send(());
                    }
                }
            }
        });
        Self {
            ki,
            fuggoben: Arc::new(AtomicUsize::new(0)),
        }
    }

    /// Sorba állítja a leírás mentését; a lemezt a háttérszál írja.
    pub(crate) fn ment(&self, mappa: PathBuf, szoveg: String) {
        self.fuggoben.fetch_add(1, Ordering::SeqCst);
        if self.ki.send(LeirasUzenet::Ment(mappa, szoveg)).is_err() {
            self.fuggoben.fetch_sub(1, Ordering::SeqCst);
            naplo("a mappaleiras-mento szal leallt");
        }
    }

    /// A felület szála jelzi, hogy egy mentés eredményét feldolgozta.
    pub(crate) fn befejezve(&self) {
        let _ = self
            .fuggoben
            .try_update(Ordering::SeqCst, Ordering::SeqCst, |ertek| {
                Some(ertek.saturating_sub(1))
            });
    }

    #[cfg(test)]
    pub(crate) fn var_e(&self) -> bool {
        self.fuggoben.load(Ordering::SeqCst) > 0
    }
}

impl Drop for LeirasIro {
    /// Kilépéskor a függő mentéseket még kiírja, hogy a gyors Enter és bezárás ne vesszen el.
    fn drop(&mut self) {
        if self.fuggoben.load(Ordering::SeqCst) == 0 {
            return;
        }
        let (nyugta_ki, nyugta_be) = mpsc::channel();
        if self.ki.send(LeirasUzenet::Szinkron(nyugta_ki)).is_ok() {
            let _ = nyugta_be.recv_timeout(LEZARASI_VARAKOZAS);
        }
    }
}
