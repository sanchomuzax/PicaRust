//! Az olvasatlan mappajelölés tárolása a `mappak.unread` oszlopban (#502).
//!
//! A PicasaPy `folders.unread` oszlopát követi: a jelölést az állítja, aki új képet talál egy
//! mappában, a mappa megnyitása törli. Az `UPDATE` csak akkor ír, ha a jelző tényleg változik:
//! a mappaváltás gyakori művelet, és a feltétel nélküli írás minden váltásra WAL-bejegyzést
//! szülne. A jelölést a `frissit` is megtartja, az ismeretlen mappa pedig nem hiba.

use std::collections::HashSet;
use std::path::{Path, PathBuf};

use rusqlite::{params, Connection};

use crate::{lekerdezesi_hiba, ut_bajtok, ut_betoltes, Hiba, Index};

impl Index {
    /// Olvasatlanra jelöli a mappát. `true`, ha a jelző megváltozott; az ismeretlen vagy már
    /// jelölt mappa nem hiba, ilyenkor nem ír, és `false` a válasz.
    pub fn olvasatlanra_allit(&mut self, mappa: &Path) -> Result<bool, Hiba> {
        jelzot_allit(&self.kapcsolat, mappa, true)
    }

    /// Törli a mappa olvasatlan jelölését, a mappa megnyitásakor. `true`, ha a jelző megváltozott;
    /// az ismeretlen vagy már olvasott mappa nem hiba, ilyenkor nem ír, és `false` a válasz.
    pub fn olvasottra_allit(&mut self, mappa: &Path) -> Result<bool, Hiba> {
        jelzot_allit(&self.kapcsolat, mappa, false)
    }

    /// Az olvasatlanra jelölt mappák útvonalai.
    pub fn olvasatlan_mappak(&self) -> Result<HashSet<PathBuf>, Hiba> {
        olvasatlan_utak(&self.kapcsolat)?
            .iter()
            .map(|ut| ut_betoltes(ut))
            .collect()
    }
}

fn jelzot_allit(kapcsolat: &Connection, mappa: &Path, olvasatlan: bool) -> Result<bool, Hiba> {
    let valtozott = kapcsolat
        .execute(
            "UPDATE mappak SET unread = ?2 WHERE ut = ?1 AND unread <> ?2",
            params![ut_bajtok(mappa), olvasatlan],
        )
        .map_err(lekerdezesi_hiba)?;
    Ok(valtozott > 0)
}

/// A jelölt mappák tárolt útvonala; a `frissit` ezzel viszi át a jelölést az újraírt táblán.
pub(crate) fn olvasatlan_utak(kapcsolat: &Connection) -> Result<HashSet<Vec<u8>>, Hiba> {
    let mut statement = kapcsolat
        .prepare("SELECT ut FROM mappak WHERE unread")
        .map_err(lekerdezesi_hiba)?;
    let sorok = statement
        .query_map([], |sor| sor.get::<_, Vec<u8>>(0))
        .map_err(lekerdezesi_hiba)?;
    sorok.map(|sor| sor.map_err(lekerdezesi_hiba)).collect()
}
