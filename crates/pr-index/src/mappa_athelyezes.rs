//! Az áthelyezett mappa útvonalainak átírása (#937). A sorok ugyanazok maradnak, ezért az arcok,
//! az olvasatlan és a rejtett jelző, az első látás ideje és a kézi dátum nem vész el.

use std::path::{Path, PathBuf};

use rusqlite::{params, Connection, Transaction, TransactionBehavior};

use crate::{lekerdezesi_hiba, ut_bajtok, ut_betoltes, Hiba, Index};

/// Az útvonal az új helyen; `None`, ha nem a `regi` mappa vagy annak része.
fn atirt(ut: &Path, regi: &Path, uj: &Path) -> Option<PathBuf> {
    let relativ = ut.strip_prefix(regi).ok()?;
    // üres maradéknál a `join` elválasztót fűzne a végére, és más bájtsor lenne
    Some(if relativ.as_os_str().is_empty() {
        uj.to_path_buf()
    } else {
        uj.join(relativ)
    })
}

fn van_tabla(kapcsolat: &Connection, nev: &str) -> Result<bool, Hiba> {
    kapcsolat
        .query_row(
            "SELECT COUNT(*) FROM sqlite_master WHERE type = 'table' AND name = ?1",
            [nev],
            |sor| sor.get::<_, i64>(0),
        )
        .map(|darab| darab > 0)
        .map_err(lekerdezesi_hiba)
}

/// A tábla útvonaloszlopának értékei.
fn utak(tx: &Transaction, lekerdezes: &str) -> Result<Vec<PathBuf>, Hiba> {
    let mut utasitas = tx.prepare(lekerdezes).map_err(lekerdezesi_hiba)?;
    let sorok = utasitas
        .query_map([], |sor| sor.get::<_, Vec<u8>>(0))
        .map_err(lekerdezesi_hiba)?
        .collect::<Result<Vec<_>, _>>()
        .map_err(lekerdezesi_hiba)?;
    sorok.iter().map(|bajtok| ut_betoltes(bajtok)).collect()
}

/// Egy útvonalat kulcsként tároló, külön igény szerint létrejövő tábla átírása.
fn kulcstabla_atirasa(
    tx: &Transaction,
    tabla: &str,
    oszlop: &str,
    regi: &Path,
    uj: &Path,
) -> Result<(), Hiba> {
    if !van_tabla(tx, tabla)? {
        return Ok(());
    }
    let minden = utak(tx, &format!("SELECT {oszlop} FROM {tabla}"))?;
    // az új helyen maradt, elavult sor foglalná a kulcsot
    for elavult in minden.iter().filter(|ut| ut.starts_with(uj)) {
        tx.execute(
            &format!("DELETE FROM {tabla} WHERE {oszlop} = ?1"),
            [ut_bajtok(elavult)],
        )
        .map_err(lekerdezesi_hiba)?;
    }
    for ut in &minden {
        if let Some(cel) = atirt(ut, regi, uj) {
            tx.execute(
                &format!("UPDATE {tabla} SET {oszlop} = ?1 WHERE {oszlop} = ?2"),
                params![ut_bajtok(&cel), ut_bajtok(ut)],
            )
            .map_err(lekerdezesi_hiba)?;
        }
    }
    Ok(())
}

fn ures_albumok_atirasa(tx: &Transaction, regi: &Path, uj: &Path) -> Result<(), Hiba> {
    let sorok = {
        let mut utasitas = tx
            .prepare("SELECT token, folder_path FROM local_empty_albums")
            .map_err(lekerdezesi_hiba)?;
        let sorok = utasitas
            .query_map([], |sor| {
                Ok((sor.get::<_, String>(0)?, sor.get::<_, String>(1)?))
            })
            .map_err(lekerdezesi_hiba)?
            .collect::<Result<Vec<_>, _>>()
            .map_err(lekerdezesi_hiba)?;
        sorok
    };
    for (token, mappa) in sorok {
        if let Some(cel) = atirt(Path::new(&mappa), regi, uj) {
            tx.execute(
                "UPDATE local_empty_albums SET folder_path = ?1 WHERE token = ?2",
                params![cel.to_string_lossy(), token],
            )
            .map_err(lekerdezesi_hiba)?;
        }
    }
    Ok(())
}

impl Index {
    /// A `regi` mappa és a részfája minden útvonalát az `uj` alá írja, egy tranzakcióban. A
    /// visszaadott szám az átírt képsorok száma.
    pub fn mappat_athelyez(&mut self, regi: &Path, uj: &Path) -> Result<u64, Hiba> {
        if regi == uj {
            return Ok(0);
        }
        let tx = self
            .kapcsolat
            .transaction_with_behavior(TransactionBehavior::Immediate)
            .map_err(lekerdezesi_hiba)?;
        // a mappa kulcsa és a képek hivatkozása csak a tranzakció végén egyezik újra
        tx.pragma_update(None, "defer_foreign_keys", true)
            .map_err(lekerdezesi_hiba)?;
        let mappak = utak(&tx, "SELECT ut FROM mappak")?;
        for elavult in mappak.iter().filter(|ut| ut.starts_with(uj)) {
            tx.execute("DELETE FROM mappak WHERE ut = ?1", [ut_bajtok(elavult)])
                .map_err(lekerdezesi_hiba)?;
        }
        let mut kepek = 0_u64;
        for mappa in &mappak {
            let Some(cel) = atirt(mappa, regi, uj) else {
                continue;
            };
            let (regi_kulcs, uj_kulcs) = (ut_bajtok(mappa), ut_bajtok(&cel));
            let kepsorok = {
                let mut utasitas = tx
                    .prepare("SELECT ut FROM kepek WHERE mappa = ?1")
                    .map_err(lekerdezesi_hiba)?;
                let sorok = utasitas
                    .query_map([&regi_kulcs], |sor| sor.get::<_, Vec<u8>>(0))
                    .map_err(lekerdezesi_hiba)?
                    .collect::<Result<Vec<_>, _>>()
                    .map_err(lekerdezesi_hiba)?;
                sorok
            };
            tx.execute(
                "UPDATE mappak SET ut = ?1 WHERE ut = ?2",
                params![uj_kulcs, regi_kulcs],
            )
            .map_err(lekerdezesi_hiba)?;
            for kep in kepsorok {
                let Some(uj_kep) = atirt(&ut_betoltes(&kep)?, regi, uj) else {
                    continue;
                };
                let darab = tx
                    .execute(
                        "UPDATE kepek SET ut = ?1, mappa = ?2 WHERE ut = ?3",
                        params![ut_bajtok(&uj_kep), uj_kulcs, kep],
                    )
                    .map_err(lekerdezesi_hiba)?;
                kepek += darab as u64;
            }
        }
        kulcstabla_atirasa(&tx, "photo_hashes", "path", regi, uj)?;
        kulcstabla_atirasa(&tx, "kepek_szin_tokenek", "ut", regi, uj)?;
        // az albumtagság útvonala is kövesse a képet, különben az album keresése elvész
        kulcstabla_atirasa(&tx, "kep_albumok", "ut", regi, uj)?;
        kulcstabla_atirasa(&tx, "mappa_fejlecek", "ut", regi, uj)?;
        kulcstabla_atirasa(&tx, "kep_albumsorrend", "ut", regi, uj)?;
        ures_albumok_atirasa(&tx, regi, uj)?;
        tx.commit().map_err(lekerdezesi_hiba)?;
        Ok(kepek)
    }
}

#[cfg(test)]
#[path = "mappa_athelyezes_tesztek.rs"]
mod tesztek;
