//! A szerkesztő háttérszálainak kérései, és a legutóbb kért előnézet emléke (#676).

use crate::szerkeszto::Elonezet;
use image::RgbImage;
use std::path::PathBuf;
use std::sync::{Arc, Mutex, Weak};

/// A pipetta mintavétele: a látogatás előtti lánc képén a normált pont területátlaga (#551).
pub(crate) struct MintaKeres {
    pub(crate) id: usize,
    pub(crate) foto: PathBuf,
    pub(crate) alap: String,
    /// A szerkesztő mintagenerációja a kéréskor; a válasz csak ezzel együtt érvényes.
    pub(crate) generacio: u64,
    pub(crate) eredeti: Elonezet,
    pub(crate) crop: Option<String>,
    pub(crate) nx: f64,
    pub(crate) ny: f64,
    pub(crate) param_index: Option<usize>,
}

/// A vágási javaslatok háttérkérése: a nyers forráskép és a fotó útvonala; az arcokat a háttérszál
/// olvassa a `.picasa.ini`-ből, hogy a felület szála ne végezzen lemezműveletet.
pub(crate) struct JavaslatKeres {
    pub(crate) id: usize,
    pub(crate) foto: PathBuf,
    /// A szerkesztő javaslat-sorszáma a kéréskor; a válasz csak ezzel együtt érvényes.
    pub(crate) sorszam: u64,
    pub(crate) kep: Arc<RgbImage>,
    /// A kért képarány; 0 vagy kisebb esetén a forráskép aránya.
    pub(crate) arany: f64,
}

/// Egy előnézetkérés tartalma a forrásképen kívül.
#[derive(Clone)]
pub(crate) struct KertElonezet {
    forras: Weak<RgbImage>,
    pub(crate) lanc: String,
    pub(crate) crop: Option<String>,
    /// A képterület méretére kicsinyített forrásból kérték (paraméteres effekt húzása).
    pub(crate) kepernyomeretu: bool,
}

/// A legutóbbi előnézetkérés: ez látszik (vagy érkezik) a nézőben, akár mentett a lánc,
/// akár nem (nyitott Vágás, el nem fogadott piszkozat).
#[derive(Clone, Default)]
pub(crate) struct UtolsoElonezet(Arc<Mutex<Option<KertElonezet>>>);

impl UtolsoElonezet {
    pub(super) fn feljegyez(
        &self,
        eredeti: &Elonezet,
        lanc: &str,
        crop: Option<&str>,
        kepernyomeretu: bool,
    ) {
        if let Ok(mut utolso) = self.0.lock() {
            *utolso = Some(KertElonezet {
                forras: Arc::downgrade(&eredeti.kep),
                lanc: lanc.to_owned(),
                crop: crop.map(str::to_owned),
                kepernyomeretu,
            });
        }
    }

    /// A legutóbbi kérés próbák hibaüzenetéhez.
    #[cfg(test)]
    pub(crate) fn utolso(&self) -> Option<KertElonezet> {
        self.0.lock().ok().and_then(|utolso| utolso.clone())
    }

    /// A legutóbbi kérés, ha ebből a forrásképből készült.
    pub(crate) fn ebbol(&self, forras: &Arc<RgbImage>) -> Option<KertElonezet> {
        let utolso = self.0.lock().ok()?;
        utolso
            .as_ref()
            .filter(|kert| std::ptr::eq(kert.forras.as_ptr(), Arc::as_ptr(forras)))
            .cloned()
    }
}
