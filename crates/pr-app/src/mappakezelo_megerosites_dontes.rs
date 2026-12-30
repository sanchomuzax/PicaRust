//! Mikor utasítja el a vezérlő a Mappakezelő választását (#335): a figyelésre vétel és az egyszeri
//! keresés döntése a PicasaPy `addWatchedFolder`, `scanFolderOnce` és hálózati ellenőrzése szerint.
//! Az eredeti Picasának ilyen üzenete nincs. A mappa tényeit a hívó méri meg.

use super::szovegek::{
    Felirat, Uzenet, ELUTASITAS_MAR_FIGYELT, ELUTASITAS_NEM_MAPPA, ELUTASITAS_NEM_VEHETO,
};

/// A vezérlőtől kért művelet.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Kerelem {
    Figyeles,
    EgyszeriKereses,
}

/// Amit a hívó a mappáról tud.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct MappaTeny {
    pub mar_figyelt: bool,
    pub halozati: bool,
    /// Létező mappa. Hálózati útvonalnál a döntés nem használja, azt a háttérszál méri meg.
    pub mappa: bool,
}

/// Az elutasítás megnevezett oka.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ElutasitasOk {
    MarFigyelt,
    NemMappa,
    /// Üres útvonal vagy ismeretlen ok.
    NemVeheto,
}

impl ElutasitasOk {
    /// A vezérlő jelzésének azonosítója.
    #[must_use]
    pub const fn azonosito(self) -> &'static str {
        match self {
            Self::MarFigyelt => "mar-figyelt",
            Self::NemMappa => "nem-mappa",
            Self::NemVeheto => "ures-utvonal",
        }
    }

    /// A jelzés okából; minden ismeretlen ok az általános elutasítás.
    #[must_use]
    pub fn azonositobol(azonosito: &str) -> Self {
        match azonosito {
            "mar-figyelt" => Self::MarFigyelt,
            "nem-mappa" => Self::NemMappa,
            _ => Self::NemVeheto,
        }
    }

    const fn minta(self) -> Felirat {
        match self {
            Self::MarFigyelt => ELUTASITAS_MAR_FIGYELT,
            Self::NemMappa => ELUTASITAS_NEM_MAPPA,
            Self::NemVeheto => ELUTASITAS_NEM_VEHETO,
        }
    }
}

/// Egy elutasított választás, amelyet az elutasító ablak mutat.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Elutasitas {
    pub utvonal: String,
    pub ok: ElutasitasOk,
}

impl Elutasitas {
    #[must_use]
    pub fn uj(utvonal: &str, ok: ElutasitasOk) -> Self {
        Self {
            utvonal: utvonal.to_owned(),
            ok,
        }
    }

    /// Az ablak szövege az útvonallal.
    #[must_use]
    pub fn uzenet(&self) -> Uzenet {
        self.ok.minta().behelyettesitve(&self.utvonal)
    }
}

/// A vezérlő döntése egy kérésről.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Dontes {
    Elfogad,
    Elutasit(Elutasitas),
    /// Nincs teendő, üzenet sincs.
    Kihagy,
    /// A hálózati mappát előbb háttérszálon kell ellenőrizni, utána [`hatter_dontes`].
    HatterEllenorzes,
}

fn elutasit(utvonal: &str, ok: ElutasitasOk) -> Dontes {
    Dontes::Elutasit(Elutasitas::uj(utvonal, ok))
}

/// A már figyelt mappa: figyelésre vételnél elutasítás, egyszeri keresésnél néma kihagyás.
fn mar_figyelt(kerelem: Kerelem, utvonal: &str) -> Dontes {
    match kerelem {
        Kerelem::Figyeles => elutasit(utvonal, ElutasitasOk::MarFigyelt),
        Kerelem::EgyszeriKereses => Dontes::Kihagy,
    }
}

/// A kérés beadásakor hozott döntés.
#[must_use]
pub fn beadas_dontes(kerelem: Kerelem, utvonal: &str, teny: MappaTeny) -> Dontes {
    if utvonal.trim().is_empty() {
        elutasit(utvonal, ElutasitasOk::NemVeheto)
    } else if teny.mar_figyelt {
        mar_figyelt(kerelem, utvonal)
    } else if teny.halozati {
        Dontes::HatterEllenorzes
    } else if teny.mappa {
        Dontes::Elfogad
    } else {
        elutasit(utvonal, ElutasitasOk::NemMappa)
    }
}

/// A hálózati ellenőrzés eredménye utáni döntés.
#[must_use]
pub fn hatter_dontes(kerelem: Kerelem, utvonal: &str, teny: MappaTeny) -> Dontes {
    if !teny.mappa {
        elutasit(utvonal, ElutasitasOk::NemMappa)
    } else if teny.mar_figyelt {
        mar_figyelt(kerelem, utvonal)
    } else {
        Dontes::Elfogad
    }
}

#[cfg(test)]
mod tesztek {
    use super::*;

    /// Az egyszeri keresés nem utasít el némán: üres és nem mappa jelzést kap, a már
    /// figyelt gyökér néma kihagyás, a létező mappa elfogadva.
    #[test]
    fn az_egyszeri_kereses_dontesei_1213() {
        let teny = |mar_figyelt, mappa| MappaTeny {
            mar_figyelt,
            mappa,
            ..MappaTeny::default()
        };
        let dont = |ut, t| beadas_dontes(Kerelem::EgyszeriKereses, ut, t);
        assert_eq!(
            dont("", teny(false, false)),
            Dontes::Elutasit(Elutasitas::uj("", ElutasitasOk::NemVeheto))
        );
        assert_eq!(
            dont("/nincs", teny(false, false)),
            Dontes::Elutasit(Elutasitas::uj("/nincs", ElutasitasOk::NemMappa))
        );
        assert_eq!(dont("/kepek", teny(true, true)), Dontes::Kihagy);
        assert_eq!(dont("/kulso", teny(false, true)), Dontes::Elfogad);
    }
}
