//! Egy kép `.picasa.ini`-ből származó mezői (#1021).

use pr_ini::{mezok::photo_fields, IniDocument};
use rusqlite::{params, Connection, Transaction};

use crate::{lekerdezesi_hiba, Hiba};

#[derive(Clone, Default, PartialEq)]
pub(super) struct IniMezok {
    pub(super) star: bool,
    pub(super) hidden: bool,
    pub(super) caption_ini: Option<String>,
    pub(super) keywords_ini: Option<String>,
    pub(super) rotate_steps: u32,
    pub(super) flip_flags: u8,
    pub(super) filters: Option<String>,
    pub(super) geotag_ini: Option<String>,
    /// Az `albums=` kulcs tokenjei.
    pub(super) albumok: Vec<String>,
    /// Az `albumorder=` kulcs nyers értéke, a kézi albumsorrend.
    pub(super) albumorder: Option<String>,
}

pub(super) fn ini_mezok(dokumentum: Option<&IniDocument>, nev: &str) -> IniMezok {
    let Some(dokumentum) = dokumentum else {
        return IniMezok::default();
    };
    let mezok = photo_fields(dokumentum, nev);
    let szakasz = dokumentum.section(nev);
    IniMezok {
        star: mezok.star,
        hidden: mezok.hidden,
        caption_ini: mezok.caption.map(str::to_owned),
        keywords_ini: szakasz
            .and_then(|szakasz| szakasz.get("keywords"))
            .map(str::to_owned),
        rotate_steps: mezok.rotate_steps,
        flip_flags: mezok.flip_flags,
        filters: mezok.filters.map(str::to_owned),
        geotag_ini: szakasz
            .and_then(|szakasz| szakasz.get("geotag"))
            .map(str::to_owned),
        albumok: mezok.album_refs.into_iter().map(str::to_owned).collect(),
        albumorder: szakasz
            .and_then(|szakasz| szakasz.get("albumorder"))
            .map(str::to_owned),
    }
}

/// A tárolt kézi albumsorrendek képútvonal szerint, elérhetetlen mappához (#1021). Az olvasási
/// hiba nem nyelődik el, különben a következő frissítés csendben törölné a sorrendet.
pub(super) fn tarolt_albumsorrend(kapcsolat: &Connection) -> Result<Vec<(Vec<u8>, String)>, Hiba> {
    let mut statement = kapcsolat
        .prepare("SELECT ut, albumorder FROM kep_albumsorrend")
        .map_err(lekerdezesi_hiba)?;
    let sorok = statement
        .query_map([], |sor| Ok((sor.get(0)?, sor.get(1)?)))
        .map_err(lekerdezesi_hiba)?;
    sorok.map(|sor| sor.map_err(lekerdezesi_hiba)).collect()
}

/// Egy kép kézi albumsorrendjét írja.
pub(super) fn albumsorrendet_ir(
    tx: &Transaction<'_>,
    ut: &[u8],
    sorrend: &str,
) -> Result<(), Hiba> {
    tx.execute(
        "INSERT OR REPLACE INTO kep_albumsorrend (ut, albumorder) VALUES (?1, ?2)",
        params![ut, sorrend],
    )
    .map_err(lekerdezesi_hiba)?;
    Ok(())
}
