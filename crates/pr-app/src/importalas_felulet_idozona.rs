//! A dátum szerinti almappához a fájl saját dátumához tartozó helyi eltolás (#685).
//!
//! Linuxon a zónafájl adja (`pr_index::helyi_eltolas`). Amire az nem felel (Windowson mindenre),
//! azt importonként egyetlen PowerShell-folyamat válaszolja meg.

use std::collections::{BTreeSet, HashMap};

use crate::elso_inditas::meghajtok::powershell_kimenet_bemenettel;
use crate::naplo;

/// Ugyanaz a .NET-hívás, mint az exportnál (`exportalas_metaadat`), soronkénti bemenetre.
const PARANCS: &str = "$input | Where-Object { $_ } | ForEach-Object { \
    [TimeZoneInfo]::Local.GetUtcOffset(\
    [DateTimeOffset]::FromUnixTimeSeconds([long]$_)).TotalSeconds }";

/// Az eltolás (mp) a megadott időpontokra: a zónafájlból, a megválaszolatlanokra egyetlen külső
/// kérésből. Amire egyik sem felel, az kimarad.
pub(super) fn eltolasok(
    idok: &[i64],
    zona: impl Fn(i64) -> Option<i32>,
    kulso: impl FnOnce(&[i64]) -> Vec<Option<i32>>,
) -> HashMap<i64, i32> {
    let mut ismert = HashMap::new();
    let mut hianyzo = BTreeSet::new();
    for &mp in idok {
        match zona(mp) {
            Some(eltolas) => {
                ismert.insert(mp, eltolas);
            }
            None => {
                hianyzo.insert(mp);
            }
        }
    }
    if !hianyzo.is_empty() {
        let kerdes: Vec<i64> = hianyzo.into_iter().collect();
        let valasz = kulso(&kerdes);
        ismert.extend(
            kerdes
                .into_iter()
                .zip(valasz)
                .filter_map(|(mp, eltolas)| Some((mp, eltolas?))),
        );
    }
    ismert
}

/// Egy PowerShell-folyamat az összes időpontra (Windows); másutt a zónafájl az egyetlen forrás.
pub(crate) fn rendszer_eltolasok(idok: &[i64]) -> Vec<Option<i32>> {
    if !cfg!(windows) || idok.is_empty() {
        return vec![None; idok.len()];
    }
    let bemenet = idok
        .iter()
        .map(i64::to_string)
        .collect::<Vec<_>>()
        .join("\n");
    match powershell_kimenet_bemenettel(PARANCS, bemenet) {
        Ok(kimenet) => eltolas_kimenet(&String::from_utf8_lossy(&kimenet), idok.len()),
        Err(hiba) => {
            naplo(&format!(
                "import: az időzóna lekérdezése nem sikerült: {hiba}"
            ));
            vec![None; idok.len()]
        }
    }
}

/// A PowerShell válasza: soronként egy eltolás másodpercben. Eltérő sorszámnál a sorok nem
/// párosíthatók az időpontokkal, ezért egyik sem érvényes.
fn eltolas_kimenet(kimenet: &str, db: usize) -> Vec<Option<i32>> {
    let sorok: Vec<Option<i32>> = kimenet
        .lines()
        .map(str::trim)
        .filter(|sor| !sor.is_empty())
        .map(|sor| sor.parse().ok())
        .collect();
    if sorok.len() == db {
        sorok
    } else {
        vec![None; db]
    }
}

#[cfg(test)]
mod tesztek {
    use super::*;

    #[test]
    fn a_powershell_eltolasai_soronkent_olvashatok_lelet685() {
        assert_eq!(
            eltolas_kimenet("3600\r\n7200\r\n", 2),
            [Some(3_600), Some(7_200)]
        );
        // hiányos vagy többletsoros kimenetnél a sorok nem párosíthatók az időpontokkal
        assert_eq!(eltolas_kimenet("3600\r\n", 2), [None, None]);
        assert_eq!(
            eltolas_kimenet("figyelem\r\n3600\r\n7200\r\n", 2),
            [None, None]
        );
    }

    /// A valódi PowerShell-hívás; csak a Windows CI futtatja.
    #[cfg(windows)]
    #[test]
    fn windowson_a_powershell_mindket_idopontra_felel_lelet685() -> Result<(), String> {
        let kapott = rendszer_eltolasok(&[1_736_983_800, 1_752_618_600]);

        assert_eq!(kapott.len(), 2);
        let (Some(teli), Some(nyari)) = (kapott[0], kapott[1]) else {
            return Err(format!("hiányzó időzóna-eltolás: {kapott:?}"));
        };
        for eltolas in [teli, nyari] {
            assert!(
                (-43_200..=50_400).contains(&eltolas) && eltolas % 900 == 0,
                "érvénytelen UTC eltolás: {eltolas}"
            );
        }
        assert!(
            (nyari - teli).abs() <= 3_600,
            "váratlan évszakos eltérés: {teli} vs {nyari}"
        );
        let masnap = rendszer_eltolasok(&[1_736_983_800 + 86_400]);
        assert_eq!(masnap, vec![Some(teli)]);
        Ok(())
    }
}
