//! Az F5 (a megnyitott mappa újraolvasása) sora (#1001): egyszerre egy olvasás fut, és legfeljebb
//! egy kérés várakozik. Így két olvasás eredménye nem előzheti meg egymást, és a lenyomva tartott
//! billentyű nem indít szálakat halomban.

use std::path::PathBuf;
use std::sync::mpsc::Sender;

use crate::felulet::racs_felulet::FeluletiEsemeny;
use crate::mappa_muveletek::MappaEsemeny;

#[derive(Debug, Default)]
pub(crate) struct F5Sor {
    fut: bool,
    var: Option<PathBuf>,
}

impl F5Sor {
    /// Új kérés. A visszaadott mappa olvasása most indulhat; futó olvasás mellett a kérés vár, és
    /// a korábbi várakozó helyére lép.
    pub(crate) fn kerd(&mut self, ut: PathBuf) -> Option<PathBuf> {
        if self.fut {
            self.var = Some(ut);
            return None;
        }
        self.fut = true;
        Some(ut)
    }

    /// A futó olvasás véget ért. A visszaadott, várakozó mappa olvasása most indulhat.
    pub(crate) fn kesz(&mut self) -> Option<PathBuf> {
        let kovetkezo = self.var.take();
        self.fut = kovetkezo.is_some();
        kovetkezo
    }
}

/// A futó F5-olvasás őre: eldobásakor jelzi a végét, az eredmény elküldése után éppúgy, mint ha a
/// szál pánikolt vagy el sem indult, így a sor nem ragad be.
pub(crate) struct F5Or(pub(crate) Sender<FeluletiEsemeny>);

impl Drop for F5Or {
    fn drop(&mut self) {
        // a fogadó csak a program bezárásakor hiányzik
        drop(
            self.0
                .send(FeluletiEsemeny::Mappa(MappaEsemeny::UjraolvasasVege)),
        );
    }
}

#[cfg(test)]
mod tesztek_1001 {
    use super::*;

    #[test]
    fn futo_olvasas_mellett_csak_a_legutobbi_keres_var() {
        let mut sor = F5Sor::default();
        assert_eq!(sor.kerd("a".into()), Some("a".into()));
        assert_eq!(sor.kerd("b".into()), None);
        assert_eq!(sor.kerd("c".into()), None);
        // a várakozó csak a futó vége után indul, és utána a sor üres
        assert_eq!(sor.kesz(), Some("c".into()));
        assert_eq!(sor.kerd("d".into()), None);
        assert_eq!(sor.kesz(), Some("d".into()));
        assert_eq!(sor.kesz(), None);
        assert_eq!(sor.kerd("e".into()), Some("e".into()));
    }

    #[test]
    fn az_or_eldobasa_jelzi_a_veget() {
        let (ki, be) = std::sync::mpsc::channel();
        drop(F5Or(ki));
        assert!(matches!(
            be.try_recv(),
            Ok(FeluletiEsemeny::Mappa(MappaEsemeny::UjraolvasasVege))
        ));
    }
}
