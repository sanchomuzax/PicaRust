//! Képek felvételi idejének célzott frissítése az indexben (#912).

use std::collections::BTreeSet;
use std::path::{Path, PathBuf};

use rusqlite::{params, TransactionBehavior};

use crate::{lekerdezesi_hiba, mappa_lista, ut_bajtok, Hiba, Index};

/// Egy kép új felvételi ideje az index frissítéséhez (#912).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct IdobelyegFrissites {
    pub ut: PathBuf,
    /// Igaz, ha a fájl EXIF adatai sikeresen frissültek a lemezen; hamisnál `taken_at_override`-ba kerül.
    pub exif_frissult: bool,
    pub uj_meret: Option<u64>,
    pub taken_at: String,
}

impl Index {
    /// Frissíti a módosított képek `taken_at` / `taken_at_override` értékét és az érintett
    /// mappák kiszámított dátumát (ha a `.picasa.ini` nem írja felül).
    pub fn idobelyegeket_frissit(
        &mut self,
        modositottak: &[IdobelyegFrissites],
    ) -> Result<(), Hiba> {
        if modositottak.is_empty() {
            return Ok(());
        }
        let mut mappak = BTreeSet::new();
        for elem in modositottak {
            if let Some(szulo) = elem.ut.parent() {
                mappak.insert(szulo.to_path_buf());
            }
        }
        let ini_feluliras: Vec<(PathBuf, bool)> = mappak
            .into_iter()
            .map(|mappa| {
                let ini = mappa_lista::ini_beolvas(&mappa);
                let van_kezi = ini
                    .dokumentum
                    .as_ref()
                    .and_then(mappa_lista::datum_feluliras)
                    .is_some();
                (mappa, van_kezi)
            })
            .collect();

        let tx = self
            .kapcsolat
            .transaction_with_behavior(TransactionBehavior::Immediate)
            .map_err(lekerdezesi_hiba)?;
        for elem in modositottak {
            let ut_b = ut_bajtok(&elem.ut);
            if elem.exif_frissult {
                if let Some(meret) = elem.uj_meret.and_then(|m| i64::try_from(m).ok()) {
                    tx.execute(
                        "UPDATE kepek SET taken_at = ?1, taken_at_override = NULL, meret = ?2 WHERE ut = ?3",
                        params![elem.taken_at, meret, ut_b],
                    )
                    .map_err(lekerdezesi_hiba)?;
                } else {
                    tx.execute(
                        "UPDATE kepek SET taken_at = ?1, taken_at_override = NULL WHERE ut = ?2",
                        params![elem.taken_at, ut_b],
                    )
                    .map_err(lekerdezesi_hiba)?;
                }
            } else {
                tx.execute(
                    "UPDATE kepek SET taken_at_override = ?1 WHERE ut = ?2",
                    params![elem.taken_at, ut_b],
                )
                .map_err(lekerdezesi_hiba)?;
            }
        }
        for (mappa, van_kezi) in ini_feluliras {
            if !van_kezi {
                tx.execute(
                    "UPDATE mappak SET datum = NULL WHERE ut = ?1",
                    params![ut_bajtok(Path::new(&mappa))],
                )
                .map_err(lekerdezesi_hiba)?;
            }
        }
        mappa_lista::szamitott_datumok_kitoltese(&tx)?;
        tx.commit().map_err(lekerdezesi_hiba)?;
        Ok(())
    }
}
