//! Kilépés dátumírás közben (#912): az író szál bevárása.

use std::cell::RefCell;
use std::rc::Rc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use std::thread::JoinHandle;
use std::time::{Duration, Instant};

/// A PicasaPy `wait_for_all_background_workers` határideje.
const HATARIDO: Duration = Duration::from_secs(30);

/// A futó író szál.
pub(super) struct IroSzal {
    pub(super) szal: JoinHandle<()>,
    pub(super) leallas: Arc<AtomicBool>,
}

/// Az író szál helye, a vezérlő és a kilépési őr közösen látja.
pub(super) type IroHely = Rc<RefCell<Option<IroSzal>>>;

/// Eldobásakor (kilépéskor) megvárja a dátumíró szálat: a köteg végéig, mint a PicasaPy; a
/// határidő után új képet már nem kezdet, de az éppen írtat megvárja.
pub(crate) struct IdobelyegLezaro(pub(super) IroHely);

fn var(szal: &JoinHandle<()>, hatarido: Duration) -> bool {
    let veg = Instant::now() + hatarido;
    while !szal.is_finished() {
        if Instant::now() >= veg {
            return false;
        }
        std::thread::sleep(Duration::from_millis(5));
    }
    true
}

impl IdobelyegLezaro {
    pub(super) fn zar(&self, hatarido: Duration) {
        let Some(iro) = self.0.try_borrow_mut().ok().and_then(|mut i| i.take()) else {
            return;
        };
        if !var(&iro.szal, hatarido) {
            iro.leallas.store(true, Ordering::SeqCst);
            // beakadt lemeznél nem tartjuk vissza örökké a kilépést, a csere egyetlen átnevezés
            if !var(&iro.szal, HATARIDO) {
                crate::naplo("a dátumíró szál kilépéskor nem fejeződött be");
                return;
            }
        }
        if iro.szal.join().is_err() {
            crate::naplo("a dátumíró szál váratlanul leállt");
        }
    }
}

impl Drop for IdobelyegLezaro {
    fn drop(&mut self) {
        self.zar(HATARIDO);
    }
}
