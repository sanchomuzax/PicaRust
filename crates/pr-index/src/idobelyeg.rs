//! Képek felvételi idejének célzott frissítése az indexben (#912).

use std::collections::{BTreeMap, BTreeSet, HashMap};
use std::fs;
use std::path::{Path, PathBuf};

use rusqlite::{params, Connection, Transaction, TransactionBehavior};

use crate::{kepek, lekerdezesi_hiba, mappa_lista, ut_bajtok, Hiba, Index};

/// A dátumírás idejére a sor fájlideje: ha a jelölés megmarad (hiba, leállás), a következő
/// bejárás a fájlt biztosan újraolvassa, akkor is, ha a mérete és a fájlideje nem változott.
pub(crate) const ELAVULT_MTIME_NS: i64 = i64::MIN;

/// Egy kép új felvételi ideje az index frissítéséhez (#912).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct IdobelyegFrissites {
    pub ut: PathBuf,
    /// Igaz, ha a fájl EXIF adatai sikeresen frissültek a lemezen; hamisnál `taken_at_override`-ba kerül.
    pub exif_frissult: bool,
    pub uj_meret: Option<u64>,
    pub taken_at: String,
}

/// A fájl mostani mérete és fájlideje az index egész mezőiben.
fn fajl_meret_ido(ut: &Path) -> Option<(i64, i64)> {
    let adat = fs::metadata(ut).ok().filter(fs::Metadata::is_file)?;
    Some((
        i64::try_from(adat.len()).ok()?,
        i64::try_from(pr_scan::modositasi_ido_ns(&adat)).ok()?,
    ))
}

/// Egyetlen kép bejárási adata a mappájával együtt, az index sorának előállításához.
fn egy_kep_mappaja(ut: &Path) -> Option<pr_scan::Mappa> {
    let (meret, mtime_ns) = fajl_meret_ido(ut)?;
    let mappa = ut.parent()?;
    Some(pr_scan::Mappa {
        ut: mappa.to_path_buf(),
        nev: mappa
            .file_name()
            .map(|nev| nev.to_string_lossy().into_owned())
            .unwrap_or_default(),
        fotok: vec![pr_scan::Foto {
            ut: ut.to_path_buf(),
            meret: u64::try_from(meret).ok()?,
            mtime_ns: i128::from(mtime_ns),
        }],
    })
}

fn letezik(kapcsolat: &Connection, sql: &str, ut: &[u8]) -> Result<bool, Hiba> {
    kapcsolat
        .query_row(sql, params![ut], |sor| sor.get(0))
        .map_err(lekerdezesi_hiba)
}

fn kep_indexelt(kapcsolat: &Connection, ut: &Path) -> Result<bool, Hiba> {
    letezik(
        kapcsolat,
        "SELECT EXISTS(SELECT 1 FROM kepek WHERE ut = ?1)",
        &ut_bajtok(ut),
    )
}

/// A még nem indexelt képek adatai; a fájlokat a tranzakción kívül olvassa be.
fn hianyzo_adatok<'a>(
    kapcsolat: &Connection,
    utak: impl Iterator<Item = &'a Path>,
) -> Result<Vec<kepek::CelAdatok>, Hiba> {
    let mut hianyzok = Vec::new();
    for ut in utak {
        if kep_indexelt(kapcsolat, ut)? {
            continue;
        }
        if let Some(mappa) = egy_kep_mappaja(ut) {
            hianyzok.push(kepek::cel_adatok(&[mappa], &HashMap::new())?);
        }
    }
    Ok(hianyzok)
}

/// A hiányzó képsorok beszúrása a mappájukkal; a meglévő sorokhoz nem nyúl, és mappát nem
/// jelöl olvasatlannak (a kép nem most került a gyűjteménybe).
fn hianyzok_beszurasa(tx: &Transaction<'_>, adatok: Vec<kepek::CelAdatok>) -> Result<(), Hiba> {
    for adat in adatok {
        let albumok = adat.albumok;
        let mut uj_mappak = BTreeMap::new();
        for (ut, mappa) in adat.cel_mappak {
            if !letezik(tx, "SELECT EXISTS(SELECT 1 FROM mappak WHERE ut = ?1)", &ut)? {
                uj_mappak.insert(ut, mappa);
            }
        }
        let korabban = mappa_lista::korabbi_jelzok(tx, &HashMap::new(), &BTreeMap::new())?;
        mappa_lista::mappak_beszur(tx, &uj_mappak, &korabban)?;

        let mut uj_kepek = BTreeMap::new();
        for (ut, kep) in adat.cel_kepek {
            if !letezik(tx, "SELECT EXISTS(SELECT 1 FROM kepek WHERE ut = ?1)", &ut)? {
                uj_kepek.insert(ut, kep);
            }
        }
        kepek::kepek_beszur(tx, &uj_kepek)?;
        for ut in uj_kepek.keys() {
            tx.execute(
                "INSERT INTO kepek_keresesi_fts \
                 (rowid, nev, caption_ini, keywords_ini, caption_iptc, keywords_iptc, artist_file, copyright_file) \
                 SELECT id, nev_keres, caption_ini, keywords_ini, \
                        caption_iptc, keywords_iptc, artist_file, copyright_file \
                        FROM kepek WHERE ut = ?1",
                params![ut],
            )
            .map_err(lekerdezesi_hiba)?;
        }
        // a dátum miatt most beszúrt kép albumtagsága is kerüljön az indexbe
        crate::albumdatum::tagsagot_rogzit(tx, &albumok, &uj_kepek)?;
    }
    Ok(())
}

impl Index {
    /// A fájl cseréje előtt hívandó: a képet indexbe veszi (ha még nincs benne), és elavultnak
    /// jelöli. A jelölést az [`Index::idobelyegeket_frissit`] veszi le; ha az elmarad, a
    /// következő bejárás a fájlt újraolvassa. A fájlidő a kép első látott idejeként megmarad.
    pub fn idobelyeg_elojelol(&mut self, ut: &Path) -> Result<(), Hiba> {
        let hianyzok = hianyzo_adatok(&self.kapcsolat, std::iter::once(ut))?;
        let tx = self
            .kapcsolat
            .transaction_with_behavior(TransactionBehavior::Immediate)
            .map_err(lekerdezesi_hiba)?;
        hianyzok_beszurasa(&tx, hianyzok)?;
        mappa_lista::szamitott_datumok_kitoltese(&tx)?;
        // csak a fájllal egyező sor kap jelölést: az elmaradt bejárás adatait nem fedi el
        if let Some((meret, mtime_ns)) = fajl_meret_ido(ut) {
            tx.execute(
                "UPDATE kepek SET first_seen_mtime_ns = COALESCE(first_seen_mtime_ns, mtime_ns), \
                 mtime_ns = ?1 WHERE ut = ?2 AND meret = ?3 AND mtime_ns = ?4",
                params![ELAVULT_MTIME_NS, ut_bajtok(ut), meret, mtime_ns],
            )
            .map_err(lekerdezesi_hiba)?;
        }
        tx.commit().map_err(lekerdezesi_hiba)
    }

    /// Frissíti a módosított képek `taken_at` / `taken_at_override` értékét és az érintett
    /// mappák kiszámított dátumát (ha a `.picasa.ini` nem írja felül). A még nem indexelt kép
    /// most kerül be; amelyik nem vehető fel, arról hibát ad (a többi elmentődik).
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
        let hianyzok = hianyzo_adatok(
            &self.kapcsolat,
            modositottak.iter().map(|elem| elem.ut.as_path()),
        )?;

        let tx = self
            .kapcsolat
            .transaction_with_behavior(TransactionBehavior::Immediate)
            .map_err(lekerdezesi_hiba)?;
        hianyzok_beszurasa(&tx, hianyzok)?;
        let mut kimaradt = None;
        for elem in modositottak {
            if !sor_frissites(&tx, elem)? {
                kimaradt.get_or_insert_with(|| elem.ut.clone());
            }
        }
        for (mappa, van_kezi) in ini_feluliras {
            if !van_kezi {
                tx.execute(
                    "UPDATE mappak SET datum = NULL WHERE ut = ?1",
                    params![ut_bajtok(&mappa)],
                )
                .map_err(lekerdezesi_hiba)?;
            }
        }
        mappa_lista::szamitott_datumok_kitoltese(&tx)?;
        tx.commit().map_err(lekerdezesi_hiba)?;
        match kimaradt {
            Some(ut) => Err(Hiba::Lekerdezes(format!(
                "a kép nem vehető fel az indexbe: {}",
                ut.display()
            ))),
            None => Ok(()),
        }
    }
}

/// Egy kép sorának frissítése és az elavult-jelölés levétele; hamis, ha nincs ilyen sor.
fn sor_frissites(tx: &Transaction<'_>, elem: &IdobelyegFrissites) -> Result<bool, Hiba> {
    let ut = ut_bajtok(&elem.ut);
    let sql = if elem.exif_frissult {
        "UPDATE kepek SET taken_at = ?1, taken_at_override = NULL WHERE ut = ?2"
    } else {
        "UPDATE kepek SET taken_at_override = ?1 WHERE ut = ?2"
    };
    let erintett = tx
        .execute(sql, params![elem.taken_at, ut])
        .map_err(lekerdezesi_hiba)?;
    // ha a fájl nem olvasható, a jelölés marad: a következő bejárás rendezi
    if let Some((meret, mtime_ns)) = fajl_meret_ido(&elem.ut) {
        tx.execute(
            "UPDATE kepek SET meret = ?1, mtime_ns = ?2 WHERE ut = ?3 AND mtime_ns = ?4",
            params![meret, mtime_ns, ut, ELAVULT_MTIME_NS],
        )
        .map_err(lekerdezesi_hiba)?;
    }
    Ok(erintett > 0)
}

#[cfg(test)]
#[path = "idobelyeg_tesztek.rs"]
mod tesztek;
