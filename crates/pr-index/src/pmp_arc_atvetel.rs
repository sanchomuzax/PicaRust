//! A db3 névtelen arcainak átvétele az indexbe (#442), a PicasaPy
//! `nevtelen_db3_arcokat_indexbe_atvesz` és `replace_imported_unnamed_faces` szerint.
//!
//! Csak az ismeretlenként jelölt (`ffffffffffffffff`) arc kerül ide: az nem személy és nem
//! `.picasa.ini`-beli mellőzés, hanem `unnamed` állapotú, `picasa` forrású sor.

use std::collections::HashSet;
use std::path::{Path, PathBuf};

use rusqlite::{params, OptionalExtension, Transaction, TransactionBehavior};

use crate::pmp_importer::{DeferredFace, PhotoRecord, UNASSIGNED_CONTACT_ID};
use crate::{lekerdezesi_hiba, ut_bajtok, Hiba, Index};

/// Ennyi képpontnyi eltérésen belül a detektáló arca és a db3 régiója ugyanaz az arc.
const AZONOSSAGI_TURES: f64 = 1.0;
/// A rect64 koordinátáinak osztója.
const RECT_SKALA: f64 = 65536.0;

fn ismeretlen(arc: &DeferredFace) -> bool {
    arc.contact_id
        .as_deref()
        .is_some_and(|id| id.eq_ignore_ascii_case(UNASSIGNED_CONTACT_ID))
}

/// A rect64 (bal, fent, jobb, lent) a tárolt képméret képpontjaiban; az üres vagy fordított
/// régióra `None`.
fn keppont_rect(rect: &str, szelesseg: f64, magassag: f64) -> Option<[f64; 4]> {
    let reszek = [0, 4, 8, 12].map(|eleje| {
        rect.get(eleje..eleje + 4)
            .and_then(|resz| u16::from_str_radix(resz, 16).ok())
    });
    let [Some(bal), Some(fent), Some(jobb), Some(lent)] = reszek else {
        return None;
    };
    if jobb <= bal || lent <= fent {
        return None;
    }
    let arany = |ertek: u16| f64::from(ertek) / RECT_SKALA;
    Some([
        arany(bal) * szelesseg,
        arany(fent) * magassag,
        arany(jobb) * szelesseg,
        arany(lent) * magassag,
    ])
}

fn tarolt_rectek(
    tx: &Transaction<'_>,
    kep_id: i64,
    forras: &str,
) -> Result<Vec<[f64; 4]>, rusqlite::Error> {
    let mut lekerdezes = tx.prepare(
        "SELECT rect_left, rect_top, rect_right, rect_bottom FROM face
         WHERE photo_id = ?1 AND source = ?2 ORDER BY rowid",
    )?;
    let sorok = lekerdezes.query_map(params![kep_id, forras], |sor| {
        Ok([sor.get(0)?, sor.get(1)?, sor.get(2)?, sor.get(3)?])
    })?;
    sorok.collect()
}

/// Egy kép db3-ból átvett arcainak cseréje; a beszúrt sorok számát adja. A korábbi átvett sorok
/// akkor is törlődnek, ha a rekordon már nincs ismeretlen arc. Méret nélküli képre nem ír.
fn kep_arcait_csereli(
    tx: &Transaction<'_>,
    kep_id: i64,
    meret: (Option<u32>, Option<u32>),
    arcok: &[DeferredFace],
) -> Result<u64, rusqlite::Error> {
    tx.execute(
        "DELETE FROM face WHERE photo_id = ?1 AND source = 'picasa'",
        [kep_id],
    )?;
    let (Some(szelesseg @ 1..), Some(magassag @ 1..)) = meret else {
        return Ok(0);
    };
    let detektalt = tarolt_rectek(tx, kep_id, "detector")?;
    let uj_rectek = arcok
        .iter()
        .filter(|arc| ismeretlen(arc))
        .filter_map(|arc| keppont_rect(&arc.rect, f64::from(szelesseg), f64::from(magassag)))
        .filter(|rect| {
            !detektalt.iter().any(|masik| {
                rect.iter()
                    .zip(masik)
                    .all(|(egyik, masik)| (egyik - masik).abs() <= AZONOSSAGI_TURES)
            })
        });
    let mut beszurt = 0;
    for [bal, fent, jobb, lent] in uj_rectek {
        // a db3 régiójának csak a kerete ismert: nincs megbízhatósága és nincsenek arcpontjai
        tx.execute(
            "INSERT INTO face (
                photo_id, rect_left, rect_top, rect_right, rect_bottom, det_conf,
                right_eye_x, right_eye_y, left_eye_x, left_eye_y, nose_x, nose_y,
                mouth_right_x, mouth_right_y, mouth_left_x, mouth_left_y, source
             ) VALUES (?1, ?2, ?3, ?4, ?5, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 'picasa')",
            params![kep_id, bal, fent, jobb, lent],
        )?;
        beszurt += 1;
    }
    Ok(beszurt)
}

/// A db3 ismeretlen arcai az index `face` táblájába; a beszúrt sorok számát adja. Ha egyik rekordon
/// sincs ilyen arc, az indexet meg sem nyitja. Az indexben nem szereplő kép kimarad.
pub fn nevtelen_arcok_atvetele(rekordok: &[PhotoRecord], index_fajl: &Path) -> Result<u64, Hiba> {
    nevtelen_arcok_atvetele_kepekkel(rekordok, index_fajl, &mut HashSet::new())
}

/// Mint a [`nevtelen_arcok_atvetele`], és az `irt_kepek` halmazba teszi azoknak a képeknek az
/// útját, amelyek új arcot kaptak; a változatlanul újra beírt arc nem számít (#1206).
pub fn nevtelen_arcok_atvetele_kepekkel(
    rekordok: &[PhotoRecord],
    index_fajl: &Path,
    irt_kepek: &mut HashSet<PathBuf>,
) -> Result<u64, Hiba> {
    if !rekordok
        .iter()
        .any(|rekord| rekord.faces.iter().any(ismeretlen))
    {
        return Ok(0);
    }
    let mut index = Index::megnyit(index_fajl)?;
    let tx = index
        .kapcsolat
        .transaction_with_behavior(TransactionBehavior::Immediate)
        .map_err(lekerdezesi_hiba)?;
    let mut beszurt = 0;
    let mut irtak = Vec::new();
    for rekord in rekordok {
        let kep = tx
            .query_row(
                "SELECT id, width, height FROM kepek WHERE ut = ?1",
                [ut_bajtok(Path::new(&rekord.local_path))],
                |sor| Ok((sor.get(0)?, (sor.get(1)?, sor.get(2)?))),
            )
            .optional()
            .map_err(lekerdezesi_hiba)?;
        let Some((kep_id, meret)) = kep else {
            continue;
        };
        let elotte = tarolt_rectek(&tx, kep_id, "picasa").map_err(lekerdezesi_hiba)?;
        let db = kep_arcait_csereli(&tx, kep_id, meret, &rekord.faces).map_err(lekerdezesi_hiba)?;
        beszurt += db;
        if db > 0 && tarolt_rectek(&tx, kep_id, "picasa").map_err(lekerdezesi_hiba)? != elotte {
            irtak.push(PathBuf::from(&rekord.local_path));
        }
    }
    tx.commit().map_err(lekerdezesi_hiba)?;
    irt_kepek.extend(irtak);
    Ok(beszurt)
}

impl Index {
    /// A db3-ból átvett (`picasa` forrású) arcok száma.
    pub fn picasa_arcok_szama(&self) -> Result<u64, Hiba> {
        let db = self
            .kapcsolat
            .query_row(
                "SELECT COUNT(*) FROM face WHERE source = 'picasa'",
                [],
                |sor| sor.get::<_, i64>(0),
            )
            .map_err(lekerdezesi_hiba)?;
        u64::try_from(db).map_err(|hiba| Hiba::Schema(hiba.to_string()))
    }
}
