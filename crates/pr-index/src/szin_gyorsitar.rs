//! A képek Picasa-színtokenjeinek gyorsítótára.

use std::collections::HashSet;
use std::path::{Path, PathBuf};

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

    /// Igaz, ha színkeresésnél már besorolt fénykép átlagos színe hiányzik (#935). A keresést ez nem
    /// érinti, ezért nem számít a haladásba. Színtoken nélküli keresésnél nem olvas indexet.
    pub fn atlagos_szin_hianyzik(&mut self, kereses: &str) -> Result<bool, Hiba> {
        Ok(szintokenes_kereses(kereses) && !self.atlagos_szin_jeloltek()?.is_empty())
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

    /// A már besorolt, átlagos szín nélküli fényképek (#935).
    pub fn atlagos_szin_jeloltek(&mut self) -> Result<Vec<KepSor>, Hiba> {
        jeloltek(
            &self.kapcsolat,
            "s.ut IS NOT NULL AND s.avgcolor IS NULL",
            "'photo'",
        )
    }

    /// A dekódolt képek indexelt átlagos színe (#935).
    pub fn atlagos_szineket_tarol(&mut self, szinek: &[(KepSor, i64)]) -> Result<(), Hiba> {
        for (kep, szin) in szinek {
            let meret = i64::try_from(kep.meret).map_err(|h| Hiba::Schema(h.to_string()))?;
            let mtime_ns = i64::try_from(kep.mtime_ns).map_err(|h| Hiba::Schema(h.to_string()))?;
            let sql = "UPDATE kepek_szin_tokenek SET avgcolor = ?1 WHERE ut = ?2 AND meret = ?3 AND mtime_ns = ?4";
            self.kapcsolat
                .execute(sql, params![szin, ut_bajtok(&kep.ut), meret, mtime_ns])
                .map_err(lekerdezesi_hiba)?;
        }
        Ok(())
    }

    /// Egy mappa rendezési indexadatai név szerint (#935).
    pub fn mappa_rendezesi_index(&self, mappa: &Path) -> Result<Vec<MappaRendezesiIndexSor>, Hiba> {
        let sql = "SELECT k.ut, COALESCE(k.taken_at_override, k.taken_at), \
            COALESCE(k.first_seen_mtime_ns, k.mtime_ns), s.avgcolor, k.meret, k.mtime_ns \
            FROM kepek AS k LEFT JOIN kepek_szin_tokenek AS s \
            ON s.ut = k.ut AND s.meret = k.meret AND s.mtime_ns = k.mtime_ns \
            WHERE k.mappa = ?1 ORDER BY k.ut";
        let mut statement = self.kapcsolat.prepare(sql).map_err(lekerdezesi_hiba)?;
        let sorok = statement
            .query_map(params![ut_bajtok(mappa)], |sor| {
                Ok((
                    sor.get::<_, Vec<u8>>(0)?,
                    sor.get::<_, Option<String>>(1)?,
                    sor.get::<_, i64>(2)?,
                    sor.get::<_, Option<i64>>(3)?,
                    sor.get::<_, i64>(4)?,
                    sor.get::<_, i64>(5)?,
                ))
            })
            .map_err(lekerdezesi_hiba)?;
        sorok
            .map(|sor| {
                let (ut, felveteli_datum, befagyasztott, atlagos_szin, meret, mtime_ns) =
                    sor.map_err(lekerdezesi_hiba)?;
                Ok(MappaRendezesiIndexSor {
                    ut: ut_betoltes(&ut)?,
                    felveteli_datum: felveteli_datum.filter(|datum| !datum.is_empty()),
                    befagyasztott_ido_ns: i128::from(befagyasztott),
                    atlagos_szin,
                    meret: u64::try_from(meret).map_err(|hiba| Hiba::Schema(hiba.to_string()))?,
                    mtime_ns: i128::from(mtime_ns),
                })
            })
            .collect()
    }
}

/// Egy kép rendezési indexadatai a mappa rendezése pontjaihoz (#935).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MappaRendezesiIndexSor {
    pub ut: PathBuf,
    pub felveteli_datum: Option<String>,
    pub befagyasztott_ido_ns: i128,
    pub atlagos_szin: Option<i64>,
    pub meret: u64,
    pub mtime_ns: i128,
}

const AKROMATIKUS: [&str; 3] = ["black", "white", "gray"];
const SZINES: [&str; 7] = ["red", "orange", "yellow", "green", "blue", "purple", "pink"];

fn haladas(kapcsolat: &Connection) -> Result<(u64, u64), Hiba> {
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
    jeloltek(kapcsolat, "s.ut IS NULL", "'photo', 'raw'")
}

/// Jelöltek feltétel alapján: token nélküli, vagy besorolt átlagos szín nélküli.
fn jeloltek(kapcsolat: &Connection, feltetel: &str, fajtak: &str) -> Result<Vec<KepSor>, Hiba> {
    let sql = format!(
        "SELECT k.ut, k.mappa, k.meret, k.mtime_ns FROM kepek AS k \
        LEFT JOIN kepek_szin_tokenek AS s \
        ON s.ut = k.ut AND s.meret = k.meret AND s.mtime_ns = k.mtime_ns \
        WHERE k.kind IN ({fajtak}) AND {feltetel} ORDER BY k.ut"
    );
    let mut statement = kapcsolat.prepare(&sql).map_err(lekerdezesi_hiba)?;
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
            Ok(KepSor {
                ut: ut_betoltes(&ut)?,
                mappa: ut_betoltes(&mappa)?,
                meret: u64::try_from(meret).map_err(|hiba| Hiba::Schema(hiba.to_string()))?,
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
                avgcolor = CASE
                    WHEN meret = excluded.meret AND mtime_ns = excluded.mtime_ns THEN avgcolor
                END,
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

#[cfg(test)]
mod tesztek {
    use super::*;

    fn e<T>(eredmeny: Result<T, Hiba>) -> Result<T, String> {
        eredmeny.map_err(|h| h.to_string())
    }
    use std::sync::atomic::{AtomicUsize, Ordering};

    #[test]
    fn a_hianyzo_atlagos_szin_indit_es_a_nyers_nem_kap() -> Result<(), String> {
        static SORSZAM: AtomicUsize = AtomicUsize::new(0);
        let gyoker = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("../../.tmp")
            .join(format!(
                "picarust-935-szin-{}-{}",
                std::process::id(),
                SORSZAM.fetch_add(1, Ordering::SeqCst)
            ));
        let keptar = gyoker.join("keptar");
        std::fs::create_dir_all(&keptar).map_err(|h| h.to_string())?;
        for nev in ["piros.jpg", "kek.jpg", "szurke.jpg", "nyers.cr2"] {
            std::fs::write(keptar.join(nev), b"teszt").map_err(|h| h.to_string())?;
        }
        let fajl = gyoker.join("index.sqlite");
        let mut index = Index::megnyit(&fajl).map_err(|h| h.to_string())?;
        e(index.frissit(&pr_scan::fa_beolvas(&keptar)))?;
        let jeloltek = e(index.szinindex_jeloltek())?;
        let tokenek: Vec<_> = jeloltek
            .iter()
            .cloned()
            .map(|k| (k, vec!["red".into()]))
            .collect();
        e(index.szintokeneket_tarol(&tokenek))?;
        // token kész, átlagos szín hiányzik: a hiány indít, a nyers nem jelölt
        assert_eq!(e(index.szinindex_hiany("color:red"))?, None);
        assert!(e(index.atlagos_szin_hianyzik("color:red"))?);
        assert!(!e(index.atlagos_szin_hianyzik("piros"))?);
        let potlando = e(index.atlagos_szin_jeloltek())?;
        assert_eq!(potlando.len(), 3);
        let szinek: Vec<_> = potlando.into_iter().map(|k| (k, 0xff00_0000_i64)).collect();
        e(index.atlagos_szineket_tarol(&szinek))?;
        assert!(!e(index.atlagos_szin_hianyzik("color:red"))?);
        let sorok = e(index.mappa_rendezesi_index(&keptar))?;
        let nev =
            |s: &MappaRendezesiIndexSor| s.ut.file_name().map(|n| n.to_string_lossy().into_owned());
        let nevek: Vec<String> = sorok.iter().filter_map(nev).collect();
        assert_eq!(nevek.join(","), "kek.jpg,nyers.cr2,piros.jpg,szurke.jpg");
        assert!(
            sorok[1].atlagos_szin.is_none(),
            "a nyers nem kap átlagos színt"
        );
        // a megváltozott kép új tokenjei mellett a régi átlagos szín nem maradhat meg (#935)
        std::fs::write(keptar.join("piros.jpg"), b"masik tartalom").map_err(|h| h.to_string())?;
        e(index.frissit(&pr_scan::fa_beolvas(&keptar)))?;
        let valtozott = e(index.szinindex_jeloltek())?;
        assert_eq!(valtozott.len(), 1);
        let tokenek: Vec<_> = valtozott
            .into_iter()
            .map(|k| (k, vec!["blue".into()]))
            .collect();
        e(index.szintokeneket_tarol(&tokenek))?;
        let potlando = e(index.atlagos_szin_jeloltek())?;
        assert_eq!(potlando.len(), 1, "csak a megváltozott kép színe hiányzik");
        assert!(potlando[0].ut.ends_with("piros.jpg"));
        // régi adatbázis, 9-es séma: a séma zár alatt bővül (#935)
        let regi = "ALTER TABLE kepek_szin_tokenek DROP COLUMN avgcolor; PRAGMA user_version = 9;";
        index
            .kapcsolat
            .execute_batch(regi)
            .map_err(|h| h.to_string())?;
        drop(index);
        let mut index = Index::megnyit(&fajl).map_err(|h| h.to_string())?;
        assert_eq!(e(index.atlagos_szin_jeloltek())?.len(), 3);
        assert!(e(index.atlagos_szin_hianyzik("color:red"))?);
        Ok(())
    }
}
