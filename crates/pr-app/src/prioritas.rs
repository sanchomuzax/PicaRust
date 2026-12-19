//! A háttérszálak alacsonyabb prioritása, ha az operációs rendszer ezt támogatja.

use thread_priority::{ThreadPriority, ThreadPriorityValue};

pub const HATTER: u8 = 20;
pub const ELONEZET: u8 = 40;
pub const LEGALACSONYABB: u8 = 1;
const _: () = assert!(ELONEZET > HATTER);

/// A termék változatlanul alacsonyabb prioritást ad a háttérszálaknak, hogy a felület előnyt élvezzen.
/// A próbafolyamatban ezt nem tesszük meg, mert a párhuzamos Windowsos CI-n a háttérszálak különben nem jutnak futási időhöz.
#[cfg(test)]
pub fn sajat_szal(_szint: u8) {}

#[cfg(not(test))]
pub fn sajat_szal(szint: u8) {
    if let Err(hiba) = sajat_szal_prioritast_beallit(szint) {
        crate::naplo(&hiba);
    }
}

fn sajat_szal_prioritast_beallit(szint: u8) -> Result<(), String> {
    let ertek = ThreadPriorityValue::try_from(szint)
        .map_err(|hiba| format!("szálprioritás nem támogatott: {hiba}"))?;
    let prioritas = ThreadPriority::Crossplatform(ertek);
    if let Err(hiba) = prioritas.set_for_current() {
        return Err(format!("szálprioritás beállítása sikertelen: {hiba}"));
    }
    Ok(())
}

#[cfg(test)]
mod tesztek {
    use super::{HATTER, LEGALACSONYABB};

    #[test]
    fn az_alacsonyabb_szintek_platformfuggetlen_skalan_vannak() {
        assert_eq!(HATTER, 20);
        assert_eq!(LEGALACSONYABB, 1);
    }

    #[test]
    #[cfg(windows)]
    fn a_probafolyamatban_a_hatter_szal_megtartja_a_prioritasat() -> Result<(), String> {
        let (elotte, utana) = std::thread::spawn(|| {
            let elotte =
                thread_priority::get_current_thread_priority().map_err(|hiba| hiba.to_string())?;
            super::sajat_szal(HATTER);
            let utana =
                thread_priority::get_current_thread_priority().map_err(|hiba| hiba.to_string())?;
            Ok::<_, String>((elotte, utana))
        })
        .join()
        .map_err(|_| "A prioritáspróba szála leállt.".to_owned())??;

        assert_eq!(elotte, utana);
        Ok(())
    }

    #[test]
    fn a_termek_prioritasbeallitoja_kozvetlenul_fut_eldobhato_szalon() -> Result<(), String> {
        std::thread::spawn(|| super::sajat_szal_prioritast_beallit(HATTER))
            .join()
            .map_err(|_| "A termékprioritás-próba szála leállt.".to_owned())??;
        Ok(())
    }
}
