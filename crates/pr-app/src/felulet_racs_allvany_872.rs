//! A próbaállvány mentéshez tartozó bővítése (#872).

use super::Proba;

impl Proba {
    /// Teljes alkalmazás a szerkesztő mentő szálával együtt.
    pub(crate) fn uj_szerkesztovel(
        magassag: u32,
        iro: Option<crate::beallitas_tar::BeallitasIro>,
    ) -> Result<Self, String> {
        Self::felepit(magassag, iro, true)
    }

    /// A program kilépésének mentési része: a mentés őrei megszűnnek.
    pub(crate) fn mentes_elengedese(&mut self) {
        drop(self._mentes.take());
    }
}

#[path = "tulajdonsag_interakcio_tesztek.rs"]
mod tulajdonsag_interakcio;
