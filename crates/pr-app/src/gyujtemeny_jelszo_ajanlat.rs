//! A rejtett mappák jelszóajánlata a mappa elrejtése után (az eredeti Picasa `Add Password` /
//! `Don't Add Password` kérdése) és a „ne kérdezze újra” beállítás. Minden lépés új értéket ad.
//!
//! A spec (`docs/specs/picasa-mappakezelo.md`, #5700) szerint az ajánlat csak a Mappa elrejtése
//! után jön, a Rejtett mappák üres lenyomatánál, ha a letiltó beállítás nem áll; a felfedés és a
//! rejtett képek nézetkapcsolója nem kérdez.
//!
//! Ahol a spec hallgat, a futtatott PicasaPy dönt (`toggleFolderHidden`, `moveFolderToCollection`,
//! `MainWindowDialogStack.qml`, `ConfirmDialog.qml`; mérve a
//! `tests/gyujtemeny_jelszo_ajanlat_meres.py` mérővel):
//!
//! - elrejtés az is, ha a mappa a Rejtett mappák gyűjteménybe mozog, ha az ini írása elmarad,
//!   vagy ha a mappa éppen nem érhető el;
//! - a jelölő minden ajánlatnál üres;
//! - a beállítás csak a két gomb döntésekor és csak bejelölt jelölőnél íródik;
//! - az Escape semmit nem ír és semmit nem nyit;
//! - az Enter a fókuszban álló gombot nyomja, a jelölőn nem tesz semmit.
//!
//! Nyitott a specben: a jelölő alapállapota az eredeti Picasában, ha a
//! `Preferences\DoNotConfirmHiddenPwd` kulcs hiányzik.
//!
//! A modell a beállítást nem olvassa és nem írja: a tárolt értéket a hívó adja, a beírandót az
//! [`AjanlatLezaras`] mondja meg.

use super::{
    Cel, Felirat, GyujtemenyAllapot, JelszoParbeszed, AJANLAT_CIM, AJANLAT_IGEN, AJANLAT_NEM,
    AJANLAT_NE_KERDEZZE, AJANLAT_UZENET,
};

/// A „ne kérdezze újra” beállítás kulcsa a PicasaPy tárolójában; az eredeti Picasáé
/// `Preferences\DoNotConfirmHiddenPwd`.
pub const AJANLAT_BEALLITAS_KULCS: &str = crate::beallitas_tar::KULCS_JELSZO_AJANLAT;
/// Az ajánlatot elnémító tárolt érték. A hiányzó kulcs és minden más érték mellett a program
/// kérdez.
pub const AJANLAT_NEMITO_ERTEK: &str = "true";

/// A mappa rejtettségét változtató parancs.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MappaParancs {
    /// A mappa rejtetté vált: Mappa elrejtése, vagy mozgatás a Rejtett mappák gyűjteménybe.
    Elrejtes,
    /// A mappa megjelenítése.
    Felfedes,
}

/// Az ajánlat fókuszálható elemei.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AjanlatElem {
    /// Az `Add Password` gomb.
    Igen,
    /// A `Don't Add Password` gomb.
    Nem,
    /// A „ne kérdezze újra” jelölő.
    Jelolo,
}

/// A nyitott jelszóajánlat. Két gombja van, Mégse gombja nincs.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct JelszoAjanlat {
    allapot: GyujtemenyAllapot,
    jelolt: bool,
}

/// A lezárt ajánlat következménye; a hívó hajtja végre.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AjanlatLezaras {
    /// Az [`AJANLAT_BEALLITAS_KULCS`] alá beírandó érték; `None`, ha a tároló nem változik.
    pub beallitas: Option<&'static str>,
    /// Az elfogadott ajánlat után megnyíló jelszópárbeszéd.
    pub parbeszed: Option<JelszoParbeszed>,
}

/// Egy billentyűlépés eredménye.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum AjanlatValasz {
    Nyitva(JelszoAjanlat),
    Lezarva(AjanlatLezaras),
}

impl GyujtemenyAllapot {
    /// A mappaparancs utáni jelszóajánlat. A `tarolt_beallitas` az [`AJANLAT_BEALLITAS_KULCS`]
    /// tárolt értéke, hiányzó kulcsnál `None`. Felhasználói gyűjteménynek nincs ajánlata.
    #[must_use]
    pub fn jelszoajanlat(
        &self,
        parancs: MappaParancs,
        tarolt_beallitas: Option<&str>,
    ) -> Option<JelszoAjanlat> {
        let kerdez = parancs == MappaParancs::Elrejtes
            && self.cel == Cel::RejtettMappak
            && !self.van_jelszo()
            && tarolt_beallitas != Some(AJANLAT_NEMITO_ERTEK);
        kerdez.then(|| JelszoAjanlat {
            allapot: self.clone(),
            jelolt: false,
        })
    }
}

impl JelszoAjanlat {
    /// Nyitáskor az elfogadó gomb áll fókuszban.
    pub const KEZDO_FOKUSZ: AjanlatElem = AjanlatElem::Igen;

    #[must_use]
    pub fn cim(&self) -> Felirat {
        AJANLAT_CIM
    }

    #[must_use]
    pub fn uzenet(&self) -> Felirat {
        AJANLAT_UZENET
    }

    #[must_use]
    pub fn igen_gomb(&self) -> Felirat {
        AJANLAT_IGEN
    }

    #[must_use]
    pub fn nem_gomb(&self) -> Felirat {
        AJANLAT_NEM
    }

    #[must_use]
    pub fn jelolo_felirat(&self) -> Felirat {
        AJANLAT_NE_KERDEZZE
    }

    /// Be van-e jelölve a „ne kérdezze újra”.
    #[must_use]
    pub fn jelolt(&self) -> bool {
        self.jelolt
    }

    #[must_use]
    pub fn with_jelolt(&self, jelolt: bool) -> Self {
        Self {
            jelolt,
            ..self.clone()
        }
    }

    /// Az `Add Password` gomb: a rejtett mappák jelszópárbeszéde nyílik.
    #[must_use]
    pub fn elfogadas(&self) -> AjanlatLezaras {
        AjanlatLezaras {
            parbeszed: Some(JelszoParbeszed::megnyit(self.allapot.clone())),
            ..self.elutasitas()
        }
    }

    /// A `Don't Add Password` gomb: a bejelölt jelölő ezen az ágon is mentődik.
    #[must_use]
    pub fn elutasitas(&self) -> AjanlatLezaras {
        AjanlatLezaras {
            beallitas: self.jelolt.then_some(AJANLAT_NEMITO_ERTEK),
            ..self.bezaras()
        }
    }

    /// Escape: döntés nélkül zár.
    #[must_use]
    pub fn bezaras(&self) -> AjanlatLezaras {
        AjanlatLezaras {
            beallitas: None,
            parbeszed: None,
        }
    }

    /// Enter a fókuszban álló elemen.
    #[must_use]
    pub fn enter(&self, fokusz: AjanlatElem) -> AjanlatValasz {
        match fokusz {
            AjanlatElem::Igen => AjanlatValasz::Lezarva(self.elfogadas()),
            AjanlatElem::Nem => AjanlatValasz::Lezarva(self.elutasitas()),
            AjanlatElem::Jelolo => AjanlatValasz::Nyitva(self.clone()),
        }
    }
}
