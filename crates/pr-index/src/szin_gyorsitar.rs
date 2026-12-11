//! A képek Picasa-színtokenjeinek gyorsítótára.

use std::collections::HashSet;

use rusqlite::{params, params_from_iter, Connection, TransactionBehavior};

use crate::{keresesi_szoveg, lekerdezesi_hiba, ut_bajtok, ut_betoltes, Hiba, Index, KepSor};

/// Igaz, ha a keresésben nem kizárt színtoken van; indexet nem olvas.
pub fn szintokenes_kereses(kereses: &str) -> bool {
    keresesi_szoveg::szin_token_van(kereses)
}

impl Index {
    /// `(kész, összes)`: a besorolható (fénykép és nyers) képek közül hánynak van érvényes sora.
    /// A feltétel ugyanaz, mint a jelöltlistáé, így a haladás nem állhat meg a vége előtt.
    pub fn szinindex_haladas(&mut self) -> Result<(u64, u64), Hiba> {
        haladas(&self.kapcsolat)
    }

    /// A még be nem sorolt képek, útvonal szerint.
    pub fn szinindex_jeloltek(&mut self) -> Result<Vec<KepSor>, Hiba> {
        feldolgozatlan(&self.kapcsolat)
    }

    /// Színkeresésnél `(kész, összes)`, ha a gyorsítótár még hiányos. Színtoken nélküli keresésnél
    /// nem olvas indexet.
    pub fn szinindex_hiany(&mut self, kereses: &str) -> Result<Option<(u64, u64)>, Hiba> {
        if !szintokenes_kereses(kereses) {
            return Ok(None);
        }
        let (kesz, osszes) = haladas(&self.kapcsolat)?;
        Ok((kesz < osszes).then_some((kesz, osszes)))
    }

    /// A színkereséshez hiányzó, feldolgozható képek. Színtoken nélküli keresésnél nem olvas indexet.
    pub fn szinre_varo_kepek(&mut self, kereses: &str) -> Result<Vec<KepSor>, Hiba> {
        if !szintokenes_kereses(kereses) {
            return Ok(Vec::new());
        }
        feldolgozatlan(&self.kapcsolat)
    }

    /// A dekódolt képek Picasa-színtokenjeit tárolja, ha a fájl azonossága az indexfrissítés óta
    /// nem változott. A nem besorolható képet üres tokenlista jelöli.
    pub fn szintokeneket_tarol(&mut self, tokenek: &[(KepSor, Vec<String>)]) -> Result<(), Hiba> {
        tarol(&mut self.kapcsolat, tokenek)
    }
}

const AKROMATIKUS: [&str; 3] = ["black", "white", "gray"];
const SZINES: [&str; 7] = ["red", "orange", "yellow", "green", "blue", "purple", "pink"];

fn tabla_biztositasa(kapcsolat: &Connection) -> Result<(), Hiba> {
    kapcsolat
        .execute_batch(
            "CREATE TABLE IF NOT EXISTS kepek_szin_tokenek (
                ut BLOB PRIMARY KEY NOT NULL,
                meret INTEGER NOT NULL,
                mtime_ns INTEGER NOT NULL,
                tokenek TEXT NOT NULL
             );
             CREATE INDEX IF NOT EXISTS kepek_szin_tokenek_tokenek
             ON kepek_szin_tokenek(tokenek);",
        )
        .map_err(lekerdezesi_hiba)
}

fn haladas(kapcsolat: &Connection) -> Result<(u64, u64), Hiba> {
    tabla_biztositasa(kapcsolat)?;
    let (kesz, osszes) = kapcsolat
        .query_row(
            "SELECT COUNT(s.ut), COUNT(*)
             FROM kepek AS k
             LEFT JOIN kepek_szin_tokenek AS s
               ON s.ut = k.ut AND s.meret = k.meret AND s.mtime_ns = k.mtime_ns
             WHERE k.kind IN ('photo', 'raw')",
            [],
            |sor| Ok((sor.get::<_, i64>(0)?, sor.get::<_, i64>(1)?)),
        )
        .map_err(lekerdezesi_hiba)?;
    let szam = |ertek| u64::try_from(ertek).map_err(|_| Hiba::Schema("negatív darabszám".into()));
    Ok((szam(kesz)?, szam(osszes)?))
}

pub(super) fn feldolgozatlan(kapcsolat: &Connection) -> Result<Vec<KepSor>, Hiba> {
    tabla_biztositasa(kapcsolat)?;
    let mut statement = kapcsolat
        .prepare(
            "SELECT k.ut, k.mappa, k.meret, k.mtime_ns
             FROM kepek AS k
             LEFT JOIN kepek_szin_tokenek AS s
               ON s.ut = k.ut AND s.meret = k.meret AND s.mtime_ns = k.mtime_ns
             WHERE k.kind IN ('photo', 'raw') AND s.ut IS NULL
             ORDER BY k.ut",
        )
        .map_err(lekerdezesi_hiba)?;
    let sorok = statement
        .query_map([], |sor| {
            Ok((
                sor.get::<_, Vec<u8>>(0)?,
                sor.get::<_, Vec<u8>>(1)?,
                sor.get::<_, i64>(2)?,
                sor.get::<_, i64>(3)?,
            ))
        })
        .map_err(lekerdezesi_hiba)?;
    sorok
        .map(|sor| {
            let (ut, mappa, meret, mtime_ns) = sor.map_err(lekerdezesi_hiba)?;
            let meret = u64::try_from(meret).map_err(|hiba| Hiba::Schema(hiba.to_string()))?;
            Ok(KepSor {
                ut: ut_betoltes(&ut)?,
                mappa: ut_betoltes(&mappa)?,
                meret,
                mtime_ns: i128::from(mtime_ns),
            })
        })
        .collect()
}

pub(super) fn tarol(
    kapcsolat: &mut Connection,
    tokenek: &[(KepSor, Vec<String>)],
) -> Result<(), Hiba> {
    if tokenek.is_empty() {
        return Ok(());
    }
    tabla_biztositasa(kapcsolat)?;
    let tx = kapcsolat
        .transaction_with_behavior(TransactionBehavior::Immediate)
        .map_err(lekerdezesi_hiba)?;
    let mut statement = tx
        .prepare(
            "INSERT INTO kepek_szin_tokenek(ut, meret, mtime_ns, tokenek)
             SELECT ?1, ?2, ?3, ?4
             WHERE EXISTS (
                SELECT 1 FROM kepek
                WHERE ut = ?1 AND meret = ?2 AND mtime_ns = ?3
                  AND kind IN ('photo', 'raw')
             )
             ON CONFLICT(ut) DO UPDATE SET
                meret = excluded.meret,
                mtime_ns = excluded.mtime_ns,
                tokenek = excluded.tokenek",
        )
        .map_err(lekerdezesi_hiba)?;
    for (kep, szinek) in tokenek {
        let meret = i64::try_from(kep.meret).map_err(|hiba| Hiba::Schema(hiba.to_string()))?;
        let mtime_ns =
            i64::try_from(kep.mtime_ns).map_err(|hiba| Hiba::Schema(hiba.to_string()))?;
        statement
            .execute(params![
                ut_bajtok(&kep.ut),
                meret,
                mtime_ns,
                tarolt_tokenlista(szinek),
            ])
            .map_err(lekerdezesi_hiba)?;
    }
    drop(statement);
    tx.commit().map_err(lekerdezesi_hiba)
}

fn tarolt_tokenlista(tokenek: &[String]) -> String {
    if tokenek.len() == 1 && SZINES.contains(&tokenek[0].as_str()) {
        return tokenek[0].clone();
    }
    let mut akromatikus = tokenek.iter().map(String::as_str).collect::<Vec<_>>();
    akromatikus.sort_unstable();
    if akromatikus == ["black", "gray", "white"] {
        AKROMATIKUS.join(" ")
    } else {
        String::new()
    }
}

pub(super) fn talalatok(kapcsolat: &Connection, tokenek: &[String]) -> Result<Vec<KepSor>, Hiba> {
    if tokenek.is_empty() {
        return Ok(Vec::new());
    }
    tabla_biztositasa(kapcsolat)?;
    let ertekek = tokenek
        .iter()
        .filter_map(|token| match token.as_str() {
            "black" | "white" | "gray" => Some(AKROMATIKUS.join(" ")),
            szin if SZINES.contains(&szin) => Some(szin.to_string()),
            _ => None,
        })
        .collect::<HashSet<_>>();
    if ertekek.is_empty() {
        return Ok(Vec::new());
    }
    let ertekek = ertekek.into_iter().collect::<Vec<_>>();
    let helyek = std::iter::repeat_n("?", ertekek.len())
        .collect::<Vec<_>>()
        .join(", ");
    let sql = format!(
        "SELECT k.ut, k.mappa, k.meret, k.mtime_ns
         FROM kepek AS k
         JOIN kepek_szin_tokenek AS s
           ON s.ut = k.ut AND s.meret = k.meret AND s.mtime_ns = k.mtime_ns
         WHERE s.tokenek IN ({helyek})"
    );
    let mut statement = kapcsolat.prepare(&sql).map_err(lekerdezesi_hiba)?;
    let sorok = statement
        .query_map(params_from_iter(ertekek.iter()), |sor| {
            Ok((
                sor.get::<_, Vec<u8>>(0)?,
                sor.get::<_, Vec<u8>>(1)?,
                sor.get::<_, i64>(2)?,
                sor.get::<_, i64>(3)?,
            ))
        })
        .map_err(lekerdezesi_hiba)?;
    sorok
        .map(|sor| {
            let (ut, mappa, meret, mtime_ns) = sor.map_err(lekerdezesi_hiba)?;
            let meret = u64::try_from(meret).map_err(|hiba| Hiba::Schema(hiba.to_string()))?;
            Ok(KepSor {
                ut: ut_betoltes(&ut)?,
                mappa: ut_betoltes(&mappa)?,
                meret,
                mtime_ns: i128::from(mtime_ns),
            })
        })
        .collect()
}
