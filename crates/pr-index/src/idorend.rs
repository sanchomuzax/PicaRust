//! Az Időrend kártyadátumainak és dátumsávjának képidői (#380).
//!
//! A mérce a PicasaPy `photo_date`: a kézi képdátum, ennek híján az EXIF-felvételi idő, annak
//! híján az első látáskor befagyasztott fájlidő helyi időben, törtmásodperccel.

use std::path::PathBuf;

use rusqlite::Connection;

use crate::{lekerdezesi_hiba, ut_betoltes, Hiba};

/// A látható mappák képeinek ideje, a rejtett képekével együtt.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct IndexIdorendIdok {
    /// A kép útja és ideje `ÉÉÉÉ-HH-NNTÓÓ:PP:MM[.ffffff]` alakban.
    pub kepek: Vec<(PathBuf, String)>,
    /// A helyi idő eltérése az UTC-től másodpercben, a lekérdezés pillanatában.
    pub helyi_eltolas_mp: i64,
}

pub(crate) fn idok(kapcsolat: &Connection) -> Result<IndexIdorendIdok, Hiba> {
    let helyi_eltolas_mp = kapcsolat
        .query_row(
            "SELECT CAST(strftime('%s', 'now', 'localtime') AS INTEGER)
                    - CAST(strftime('%s', 'now') AS INTEGER)",
            [],
            |sor| sor.get(0),
        )
        .map_err(lekerdezesi_hiba)?;
    let mut statement = kapcsolat
        .prepare(
            "SELECT k.ut, COALESCE(
                    NULLIF(COALESCE(k.taken_at_override, k.taken_at), ''),
                    strftime('%Y-%m-%dT%H:%M:%S',
                             COALESCE(k.first_seen_mtime_ns, k.mtime_ns) / 1000000000,
                             'unixepoch', 'localtime')
                    || printf('.%06d',
                              COALESCE(k.first_seen_mtime_ns, k.mtime_ns) % 1000000000 / 1000))
             FROM kepek AS k
             JOIN mappak AS m ON m.ut = k.mappa
             WHERE m.hidden = 0",
        )
        .map_err(lekerdezesi_hiba)?;
    let sorok = statement
        .query_map([], |sor| {
            Ok((sor.get::<_, Vec<u8>>(0)?, sor.get::<_, Option<String>>(1)?))
        })
        .map_err(lekerdezesi_hiba)?;
    let mut kepek = Vec::new();
    for sor in sorok {
        let (ut, ido) = sor.map_err(lekerdezesi_hiba)?;
        if let Some(ido) = ido {
            kepek.push((ut_betoltes(&ut)?, ido));
        }
    }
    Ok(IndexIdorendIdok {
        kepek,
        helyi_eltolas_mp,
    })
}
