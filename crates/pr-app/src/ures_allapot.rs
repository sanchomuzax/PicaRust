//! A rács üres állapota: mikor látszik a „nem talált fotókat” üzenet.
//!
//! A mérce a PicasaPy `gridEmptyText` eleme (`docs/specs/racs-ures-allapot.md`): üres rácson
//! látszik, de csak befejezett betöltés után, mert addig a mondat hazudna. Betöltés az induló
//! beolvasás, a rácsba még fel nem vett mappák sora és a mappafigyelő hosszabb olvasása.

use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Mutex, MutexGuard, PoisonError};
use std::time::{Duration, Instant};

/// A mappafigyelő olvasása ennyi idő után számít betöltésnek (PicasaPy: `SHOW_DELAY_MS`).
/// A figyelő másodpercenként bejár, küszöb nélkül az üzenet üres képtáron villogna.
pub const OLVASAS_KUSZOB: Duration = Duration::from_millis(300);
pub const URES_RACS_FELIRAT: &str = "A program nem talált fotókat";

#[derive(Clone, Copy, Default)]
enum Olvasas {
    #[default]
    Nincs,
    Tart {
        kezdet: Instant,
        latta: bool,
    },
    /// A felület által is látott olvasás véget ért; az eredménye még a csatornában lehet.
    Atadas,
}

/// A mappafigyelő szálának jelzése a felület felé arról, hogy hosszabb olvasás tart.
#[derive(Default)]
pub struct OlvasasJelzo {
    allapot: Mutex<Olvasas>,
    figyelo_leallt: AtomicBool,
    /// Igaz, amíg a figyelőszálnak lépnie kell; hamisra állítva a következő ütemben kilép.
    figyelo_lephet: AtomicBool,
    aktiv_mappa: Mutex<Option<PathBuf>>,
    /// A programból törölt mappák: a figyelő ezek eltűnt tartalmát nem tartja meg (#942).
    torolt: Mutex<Vec<PathBuf>>,
    /// A program által írt mappák, amelyeket a figyelő a következő körben újraolvas (#929).
    ujraolvasando: Mutex<Vec<PathBuf>>,
    /// A mappaáthelyezések (#937): amíg a zár él, a figyelő nem lép; a benne álló (régi, új)
    /// párokat a figyelő a következő lépése előtt átvezeti.
    athelyezesek: Mutex<Vec<(PathBuf, PathBuf)>>,
}

/// Amíg él, a jelző olvasást mutat; pánikoló olvasás után sem ragad be.
pub struct OlvasasOr<'a>(&'a OlvasasJelzo);

impl OlvasasJelzo {
    /// Olvasás kezdődik; a visszaadott őr eldobásáig tart.
    pub fn indul(&self, most: Instant) -> OlvasasOr<'_> {
        *self.zar() = Olvasas::Tart {
            kezdet: most,
            latta: false,
        };
        OlvasasOr(self)
    }

    /// Igaz, ha a futó olvasás elérte a küszöböt. A vége után még egyszer igaz: a felület
    /// így előbb dolgozza fel az eredményt, és csak utána mondhatja ki, hogy nincs kép.
    pub fn olvas(&self, most: Instant) -> bool {
        let mut allapot = self.zar();
        let (kovetkezo, olvas) = match *allapot {
            Olvasas::Nincs => (Olvasas::Nincs, false),
            Olvasas::Tart { kezdet, latta } => {
                let latta = latta || most.saturating_duration_since(kezdet) >= OLVASAS_KUSZOB;
                (Olvasas::Tart { kezdet, latta }, latta)
            }
            Olvasas::Atadas => (Olvasas::Nincs, true),
        };
        *allapot = kovetkezo;
        olvas
    }

    pub(crate) fn athelyezes_zar(&self) -> MutexGuard<'_, Vec<(PathBuf, PathBuf)>> {
        // a zár alatt a lista csak bővül vagy ürül, a mérgezett zár tartalma is érvényes
        self.athelyezesek
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
    }

    fn zar(&self) -> MutexGuard<'_, Olvasas> {
        // a zár alatt csak értékadás történik, a mérgezett zár tartalma is érvényes
        self.allapot.lock().unwrap_or_else(PoisonError::into_inner)
    }

    pub(crate) fn aktiv_mappa_beallit(&self, ut: Option<PathBuf>) {
        let mut aktiv = self
            .aktiv_mappa
            .lock()
            .unwrap_or_else(PoisonError::into_inner);
        if *aktiv != ut {
            *aktiv = ut;
        }
    }

    pub(crate) fn aktiv_mappa(&self) -> Option<PathBuf> {
        self.aktiv_mappa
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .clone()
    }

    /// A felület a lomtárba helyezés után jelzi a törölt mappát.
    pub(crate) fn torolt_mappat_jegyez(&self, ut: PathBuf) {
        let mut torolt = self.torolt.lock().unwrap_or_else(PoisonError::into_inner);
        if !torolt.contains(&ut) {
            torolt.push(ut);
        }
    }

    /// A jegyzék lemezművelet nélkül, a felület szálának; a visszaállított mappát a figyelő
    /// következő köre veszi ki belőle.
    pub(crate) fn torolt_jegyzek(&self) -> Vec<PathBuf> {
        self.torolt
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .clone()
    }

    pub(crate) fn torolt_mappak(&self) -> Vec<PathBuf> {
        let mut torolt = self.torolt.lock().unwrap_or_else(PoisonError::into_inner);
        torolt.retain(|ut| std::fs::symlink_metadata(ut).is_err());
        torolt.clone()
    }

    /// A figyelő a következő körben a mappát akkor is bejárja, ha csak egyszer olvasta be.
    pub(crate) fn ujraolvasast_ker(&self, mappa: PathBuf) {
        self.kertek().push(mappa);
    }

    /// Az eddig kért mappák, a kérések sora kiürül.
    pub(crate) fn ujraolvasando_elvesz(&self) -> Vec<PathBuf> {
        std::mem::take(&mut self.kertek())
    }

    fn kertek(&self) -> MutexGuard<'_, Vec<PathBuf>> {
        self.ujraolvasando
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
    }

    /// A figyelőszál indul.
    pub(crate) fn figyelo_indul(&self) {
        self.figyelo_lephet.store(true, Ordering::Release);
    }

    pub(crate) fn figyelo_lephet(&self) -> bool {
        self.figyelo_lephet.load(Ordering::Acquire)
    }

    /// A figyelőszál kilépett.
    pub(crate) fn figyelo_vege(&self) {
        self.figyelo_leallt.store(true, Ordering::Release);
    }

    /// Leállítja a figyelőszálat, és megvárja, hogy a futó lépése is véget érjen. Ahol nem indult
    /// szál, ott azonnal visszatér.
    #[cfg(test)]
    pub(crate) fn figyelo_leallit(&self) {
        if !self.figyelo_lephet.swap(false, Ordering::AcqRel) {
            return;
        }
        let hatarido = Instant::now() + Duration::from_secs(20);
        while !self.figyelo_leallt() && Instant::now() < hatarido {
            std::thread::sleep(Duration::from_millis(10));
        }
        assert!(self.figyelo_leallt(), "a mappafigyelő nem állt le");
    }

    #[cfg(test)]
    pub(crate) fn figyelo_leallt(&self) -> bool {
        self.figyelo_leallt.load(Ordering::Acquire)
    }
}

impl Drop for OlvasasOr<'_> {
    fn drop(&mut self) {
        let mut allapot = self.0.zar();
        *allapot = match *allapot {
            Olvasas::Tart { latta: true, .. } => Olvasas::Atadas,
            _ => Olvasas::Nincs,
        };
    }
}

/// Igaz, ha a rács közepén látszania kell az üzenetnek: üres a rács, és nem fut betöltés.
pub fn uzenet_latszik(
    indulo_beolvasas_kesz: bool,
    varakozo_mappa_db: usize,
    figyelo_olvas: bool,
    elemszam: usize,
) -> bool {
    indulo_beolvasas_kesz && varakozo_mappa_db == 0 && !figyelo_olvas && elemszam == 0
}

#[cfg(test)]
#[path = "ures_allapot_tesztek.rs"]
pub(crate) mod tesztek;
