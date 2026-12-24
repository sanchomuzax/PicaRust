//! A duplikátum-kereső két gyorsítótára (`photo_hashes`: dHash és gyorskulcs) és a hatókör
//! fotó-lekérdezései (`index/hashes.py`, `index/queries.py`).

use std::collections::HashMap;
use std::path::{Path, PathBuf};

use rusqlite::{params, params_from_iter, Connection, Transaction, TransactionBehavior};

use crate::{kep_lista, lekerdezesi_hiba, ut_bajtok, ut_betoltes, Hiba, Index, KepSor};

/// SQLite paraméter-határ alatti kötegméret a táblalekérdezéshez.
const KOTEGMERET: usize = 300;
/// A tárolt dHash algoritmusának változata: emelni kell, ha ugyanabból a fájlból más érték
/// számolódik (2: nyers fájlnál a beágyazott előnézet, #681). A régebbi sor nem találat.
const DHASH_VALTOZAT: u8 = 2;

/// A fájl azonossága a gyorsítótárban: `(útvonal, mtime_ns, méret)`.
pub type HashKulcs = (PathBuf, i128, u64);

#[derive(Clone, Copy)]
enum HashOszlop {
    Dhash,
    Gyorskulcs,
}

impl HashOszlop {
    const fn oszlopnev(self) -> &'static str {
        match self {
            Self::Dhash => "dhash",
            Self::Gyorskulcs => "originfast",
        }
    }

    const fn par_oszlop(self) -> &'static str {
        match self {
            Self::Dhash => "originfast",
            Self::Gyorskulcs => "dhash",
        }
    }

    /// Az algoritmus változata; a gyorskulcs a fájl bájtjaiból jön, annak nincs.
    const fn valtozat(self) -> Option<u8> {
        match self {
            Self::Dhash => Some(DHASH_VALTOZAT),
            Self::Gyorskulcs => None,
        }
    }
}

impl Index {
    /// A tárolt dHash ujjlenyomatok betöltése a megadott fájl-azonosságokhoz.
    pub fn dhashek_betoltese(&self, kulcsok: &[HashKulcs]) -> Result<HashMap<PathBuf, u64>, Hiba> {
        betolt(&self.kapcsolat, HashOszlop::Dhash, kulcsok)
    }

    /// Frissen kiszámolt dHash értékek mentése; eltérő fájlazonosságnál törli a pár-oszlopot.
    pub fn dhashek_mentese(&mut self, elemek: &[(HashKulcs, u64)]) -> Result<(), Hiba> {
        ment(&mut self.kapcsolat, HashOszlop::Dhash, elemek)
    }

    /// A tárolt Picasa-gyorskulcsok betöltése a megadott fájl-azonosságokhoz.
    pub fn gyorskulcsok_betoltese(
        &self,
        kulcsok: &[HashKulcs],
    ) -> Result<HashMap<PathBuf, u64>, Hiba> {
        betolt(&self.kapcsolat, HashOszlop::Gyorskulcs, kulcsok)
    }

    /// Frissen kiszámolt gyorskulcsok mentése; eltérő fájlazonosságnál törli a pár-oszlopot.
    pub fn gyorskulcsok_mentese(&mut self, elemek: &[(HashKulcs, u64)]) -> Result<(), Hiba> {
        ment(&mut self.kapcsolat, HashOszlop::Gyorskulcs, elemek)
    }

    /// A teljes könyvtár indexelt fotói útvonal szerint rendezve.
    pub fn osszes_kep(&self, rejtettekkel: bool) -> Result<Vec<KepSor>, Hiba> {
        kepek_szurve(&self.kapcsolat, None, rejtettekkel)
    }

    /// Egy mappa és minden almappája indexelt fotói útvonal szerint rendezve.
    pub fn kepek_mappa_alatt(&self, mappa: &Path, rejtettekkel: bool) -> Result<Vec<KepSor>, Hiba> {
        kepek_szurve(&self.kapcsolat, Some(mappa), rejtettekkel)
    }
}

fn tabla_biztositasa(kapcsolat: &Connection) -> Result<(), Hiba> {
    kapcsolat
        .execute_batch(
            "CREATE TABLE IF NOT EXISTS photo_hashes (
                path BLOB PRIMARY KEY NOT NULL,
                mtime_ns INTEGER NOT NULL,
                size INTEGER NOT NULL,
                dhash INTEGER,
                originfast INTEGER,
                dhash_valtozat INTEGER
             );",
        )
        .map_err(lekerdezesi_hiba)?;
    valtozat_oszlop_potlasa(kapcsolat)
}

/// A 0.85.0 táblájában még nincs változat-oszlop; a pótlás után a régi sorokban `NULL` áll.
fn valtozat_oszlop_potlasa(kapcsolat: &Connection) -> Result<(), Hiba> {
    if van_valtozat_oszlop(kapcsolat)? {
        return Ok(());
    }
    let tx = Transaction::new_unchecked(kapcsolat, TransactionBehavior::Immediate)
        .map_err(lekerdezesi_hiba)?;
    // az írózár alatt újra: közben egy másik kapcsolat is pótolhatta
    if !van_valtozat_oszlop(&tx)? {
        tx.execute_batch("ALTER TABLE photo_hashes ADD COLUMN dhash_valtozat INTEGER;")
            .map_err(lekerdezesi_hiba)?;
    }
    tx.commit().map_err(lekerdezesi_hiba)
}

fn van_valtozat_oszlop(kapcsolat: &Connection) -> Result<bool, Hiba> {
    kapcsolat
        .query_row(
            "SELECT COUNT(*) FROM pragma_table_info('photo_hashes') WHERE name = 'dhash_valtozat'",
            [],
            |sor| sor.get::<_, i64>(0),
        )
        .map(|darab| darab > 0)
        .map_err(lekerdezesi_hiba)
}

fn mtime_sql(mtime_ns: i128) -> Result<i64, Hiba> {
    i64::try_from(mtime_ns)
        .map_err(|hiba| Hiba::Schema(format!("az mtime_ns nem fér el 64 biten: {hiba}")))
}

fn meret_sql(meret: u64) -> Result<i64, Hiba> {
    i64::try_from(meret)
        .map_err(|hiba| Hiba::Schema(format!("a fájlméret nem fér el 64 biten: {hiba}")))
}

fn betolt(
    kapcsolat: &Connection,
    oszlop: HashOszlop,
    kulcsok: &[HashKulcs],
) -> Result<HashMap<PathBuf, u64>, Hiba> {
    if kulcsok.is_empty() {
        return Ok(HashMap::new());
    }
    tabla_biztositasa(kapcsolat)?;
    let mut eredmeny = HashMap::new();
    let nev = oszlop.oszlopnev();
    let ervenyes = oszlop
        .valtozat()
        .map(|valtozat| format!(" AND dhash_valtozat = {valtozat}"))
        .unwrap_or_default();
    for koteg in kulcsok.chunks(KOTEGMERET) {
        let mut elvart: HashMap<&Path, (i64, i64)> = HashMap::with_capacity(koteg.len());
        let mut ut_parameterek: Vec<Vec<u8>> = Vec::with_capacity(koteg.len());
        for (ut, mtime_ns, meret) in koteg {
            elvart.insert(ut.as_path(), (mtime_sql(*mtime_ns)?, meret_sql(*meret)?));
            ut_parameterek.push(ut_bajtok(ut));
        }
        let kerdojelek = vec!["?"; ut_parameterek.len()].join(", ");
        let sql = format!(
            "SELECT path, mtime_ns, size, {nev}
             FROM photo_hashes
             WHERE path IN ({kerdojelek}) AND {nev} IS NOT NULL{ervenyes}"
        );
        let mut allitas = kapcsolat.prepare(&sql).map_err(lekerdezesi_hiba)?;
        let sorok = allitas
            .query_map(params_from_iter(ut_parameterek.iter()), |sor| {
                Ok((
                    sor.get::<_, Vec<u8>>(0)?,
                    sor.get::<_, i64>(1)?,
                    sor.get::<_, i64>(2)?,
                    sor.get::<_, i64>(3)?,
                ))
            })
            .map_err(lekerdezesi_hiba)?;
        for sor in sorok {
            let (ut_bajt, mtime_ns, meret, ertek) = sor.map_err(lekerdezesi_hiba)?;
            let ut = ut_betoltes(&ut_bajt)?;
            if elvart.get(ut.as_path()) == Some(&(mtime_ns, meret)) {
                eredmeny.insert(ut, u64::from_ne_bytes(ertek.to_ne_bytes()));
            }
        }
    }
    Ok(eredmeny)
}

fn ment(
    kapcsolat: &mut Connection,
    oszlop: HashOszlop,
    elemek: &[(HashKulcs, u64)],
) -> Result<(), Hiba> {
    if elemek.is_empty() {
        return Ok(());
    }
    tabla_biztositasa(kapcsolat)?;
    let tx = kapcsolat
        .transaction_with_behavior(TransactionBehavior::Immediate)
        .map_err(lekerdezesi_hiba)?;
    let cel = oszlop.oszlopnev();
    let masik = oszlop.par_oszlop();
    let (valtozat_oszlop, valtozat_ertek, valtozat_frissites) = match oszlop.valtozat() {
        Some(valtozat) => (
            ", dhash_valtozat",
            format!(", {valtozat}"),
            "dhash_valtozat = excluded.dhash_valtozat,",
        ),
        None => ("", String::new(), ""),
    };
    let sql = format!(
        "INSERT INTO photo_hashes (path, mtime_ns, size, {cel}, {masik}{valtozat_oszlop})
         VALUES (?1, ?2, ?3, ?4, NULL{valtozat_ertek})
         ON CONFLICT(path) DO UPDATE SET
             {cel} = excluded.{cel},
             {valtozat_frissites}
             {masik} = CASE
                 WHEN photo_hashes.mtime_ns = excluded.mtime_ns
                  AND photo_hashes.size = excluded.size
                 THEN photo_hashes.{masik}
                 ELSE NULL
             END,
             mtime_ns = excluded.mtime_ns,
             size = excluded.size"
    );
    {
        let mut allitas = tx.prepare(&sql).map_err(lekerdezesi_hiba)?;
        for ((ut, mtime_ns, meret), ertek) in elemek {
            allitas
                .execute(params![
                    ut_bajtok(ut),
                    mtime_sql(*mtime_ns)?,
                    meret_sql(*meret)?,
                    i64::from_ne_bytes(ertek.to_ne_bytes()),
                ])
                .map_err(lekerdezesi_hiba)?;
        }
    }
    tx.commit().map_err(lekerdezesi_hiba)
}

fn kepek_szurve(
    kapcsolat: &Connection,
    mappa: Option<&Path>,
    rejtettekkel: bool,
) -> Result<Vec<KepSor>, Hiba> {
    // a PicasaPy `_SELECT_SABLON`-ja: sem fajtára, sem a kép saját rejtettségére nem szűr
    let rejtett_feltetel = if rejtettekkel {
        ""
    } else {
        " WHERE COALESCE(m.hidden, 0) = 0"
    };
    let sql = format!(
        "SELECT k.ut, k.mappa, k.meret, k.mtime_ns
         FROM kepek AS k
         LEFT JOIN mappak AS m ON m.ut = k.mappa{rejtett_feltetel}"
    );
    let mut kepek = kep_lista(kapcsolat, &sql, [])?;
    if let Some(gyoker) = mappa {
        kepek.retain(|kep| kep.mappa.starts_with(gyoker));
    }
    Ok(kepek)
}

#[cfg(test)]
#[path = "duplikatum_gyorsitar_tesztek.rs"]
mod tesztek;
