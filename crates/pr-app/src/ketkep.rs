//! A kétképes néző (A/B és A/A) felülettől független szabályai (#955), a PicasaPy
//! `PhotoViewerState`, `PhotoViewerEditWorkflow` és `PhotoViewerNavigation` párja.

/// A néző elrendezése: egy kép, két különböző kép, vagy ugyanaz kétszer.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) enum Mod {
    #[default]
    Egy,
    Ab,
    Aa,
}

impl Mod {
    /// A felület sorszámából: 1 A/B, 2 A/A, minden más egy kép.
    pub(crate) fn sorszambol(sorszam: i32) -> Self {
        match sorszam {
            1 => Self::Ab,
            2 => Self::Aa,
            _ => Self::Egy,
        }
    }
}

/// Az A/A nézet két fele közül a megtartandó: az első a bal (felső), a második a jobb (alsó).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Fel {
    Elso,
    Masodik,
}

/// Az A/A kilépés döntése a PicasaPy `_aaDontes` táblája szerint.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum AaDontes {
    /// Egyik fél sem módosult: nincs teendő.
    Nincs,
    /// Ez a fél marad meg, kérdés nélkül.
    Megtart(Fel),
    /// Mindkét fél különbözően módosult: az ablak kérdez.
    Kerdes,
}

/// Melyik fél marad meg az A/A nézet elhagyásakor. A "módosult" a belépéskori lánctól
/// való eltérés; azonos végeredménynél vagy "ne kérdezzen újra" esetén az aktív fél.
pub(crate) fn aa_dontes(
    kiindulas: &str,
    elso: &str,
    masodik: &str,
    aktiv: Fel,
    ne_kerdezzen: bool,
) -> AaDontes {
    match (elso != kiindulas, masodik != kiindulas) {
        (false, false) => AaDontes::Nincs,
        (true, false) => AaDontes::Megtart(Fel::Elso),
        (false, true) => AaDontes::Megtart(Fel::Masodik),
        (true, true) if elso == masodik || ne_kerdezzen => AaDontes::Megtart(aktiv),
        (true, true) => AaDontes::Kerdes,
    }
}

/// A második fél kezdő képe: a következő kép a mappában, a mappa végén az előző, egyetlen
/// képnél maga a mostani (PicasaPy `_abMasikSort`).
pub(crate) fn kezdo_masik(mostani: usize, kovetkezo: Option<usize>, elozo: Option<usize>) -> usize {
    kovetkezo.or(elozo).unwrap_or(mostani)
}

#[cfg(test)]
mod tesztek {
    use super::{aa_dontes, kezdo_masik, AaDontes, Fel, Mod};

    #[test]
    fn az_aa_kilepes_a_picasapy_tablajat_koveti() {
        let d = |elso, masodik, aktiv, ne| aa_dontes("a", elso, masodik, aktiv, ne);
        assert_eq!(d("a", "a", Fel::Elso, false), AaDontes::Nincs);
        assert_eq!(
            d("b", "a", Fel::Masodik, false),
            AaDontes::Megtart(Fel::Elso)
        );
        assert_eq!(
            d("a", "b", Fel::Elso, false),
            AaDontes::Megtart(Fel::Masodik)
        );
        // azonos végeredmény: az aktív fél, kérdés nélkül
        assert_eq!(
            d("b", "b", Fel::Masodik, false),
            AaDontes::Megtart(Fel::Masodik)
        );
        assert_eq!(d("b", "c", Fel::Elso, false), AaDontes::Kerdes);
        assert_eq!(
            d("b", "c", Fel::Masodik, true),
            AaDontes::Megtart(Fel::Masodik)
        );
    }

    #[test]
    fn a_masodik_fel_a_kovetkezo_kep_a_mappa_vegen_az_elozo() {
        assert_eq!(kezdo_masik(3, Some(4), Some(2)), 4);
        assert_eq!(kezdo_masik(3, None, Some(2)), 2);
        assert_eq!(kezdo_masik(3, None, None), 3);
        assert_eq!(Mod::sorszambol(0), Mod::Egy);
        assert_eq!(Mod::sorszambol(1), Mod::Ab);
        assert_eq!(Mod::sorszambol(2), Mod::Aa);
    }
}
