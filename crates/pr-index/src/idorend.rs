//! Az Időrend kártyadátumainak és dátumsávjának képidői (#380).
//!
//! A mérce a PicasaPy `photo_date`: a kézi képdátum, ennek híján az EXIF-felvételi idő, annak
//! híján az első látáskor befagyasztott fájlidő helyi időben, törtmásodperccel.

use std::path::PathBuf;

use rusqlite::Connection;

use crate::{lekerdezesi_hiba, ut_betoltes, Hiba};

/// Az indexelt mappák képeinek ideje, a rejtett képekével és a rejtett mappákéval együtt.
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
             FROM kepek AS k",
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

#[cfg(test)]
mod tesztek {
    use crate::Index;
    use pr_scan::{Foto, Mappa};
    use std::fs;
    use std::path::PathBuf;
    use std::sync::atomic::{AtomicU64, Ordering};

    static TESZT_SZAMLALO: AtomicU64 = AtomicU64::new(0);

    struct TesztGyoker(PathBuf);

    impl TesztGyoker {
        fn uj() -> Result<Self, String> {
            let az = TESZT_SZAMLALO.fetch_add(1, Ordering::Relaxed);
            let gyoker = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
                .ancestors()
                .nth(2)
                .ok_or_else(|| "nem található a munkafa gyökere".to_string())?
                .join(".tmp")
                .join(format!("pr-index-idorend-{}-{az}", std::process::id()));
            if gyoker.exists() {
                fs::remove_dir_all(&gyoker).map_err(|h| h.to_string())?;
            }
            fs::create_dir_all(&gyoker).map_err(|h| h.to_string())?;
            Ok(Self(gyoker))
        }
    }

    impl Drop for TesztGyoker {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.0);
        }
    }

    #[test]
    fn az_idorend_idok_a_rejtett_mappa_kepet_is_visszaadja() -> Result<(), String> {
        let gyoker = TesztGyoker::uj()?;
        let lathato = gyoker.0.join("01-Lathato");
        let rejtett = gyoker.0.join("02-Rejtett");
        fs::create_dir_all(&lathato).map_err(|h| h.to_string())?;
        fs::create_dir_all(&rejtett).map_err(|h| h.to_string())?;
        let l1 = lathato.join("l1.jpg");
        let r1 = rejtett.join("r1.jpg");
        fs::write(&l1, b"l1").map_err(|h| h.to_string())?;
        fs::write(&r1, b"r1").map_err(|h| h.to_string())?;
        fs::write(
            rejtett.join(".picasa.ini"),
            "[Picasa]\nP2category=Hidden Folders\n",
        )
        .map_err(|h| h.to_string())?;

        let mappak = vec![
            Mappa {
                ut: lathato,
                nev: "01-Lathato".to_string(),
                fotok: vec![Foto {
                    ut: l1.clone(),
                    meret: 2,
                    mtime_ns: 1_700_000_000_000_000_000,
                }],
            },
            Mappa {
                ut: rejtett,
                nev: "02-Rejtett".to_string(),
                fotok: vec![Foto {
                    ut: r1.clone(),
                    meret: 2,
                    mtime_ns: 1_700_000_000_000_000_000,
                }],
            },
        ];

        let mut index =
            Index::megnyit(&gyoker.0.join("index.sqlite")).map_err(|h| h.to_string())?;
        index.frissit(&mappak).map_err(|h| h.to_string())?;
        let idok = index.idorend_idok().map_err(|h| h.to_string())?;
        assert!(idok.kepek.iter().any(|(ut, _)| ut == &l1));
        assert!(
            idok.kepek.iter().any(|(ut, _)| ut == &r1),
            "a rejtett mappa képének ideje hiányzik az indexből"
        );
        Ok(())
    }
}
