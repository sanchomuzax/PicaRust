//! A rögzített albumdátum a PicasaPy mérési táblája szerint (#404).

use std::fs;
use std::path::Path;

use pr_index::{Index, SHEMA_VERZIO};
use pr_scan::fa_beolvas;
use rusqlite::Connection;

mod mappa_segedek;

use mappa_segedek::{ido_beallit, TesztMappa};

const MERES: &str = include_str!("../../pr-app/tests/idorend_albumdatum_meres.tsv");

fn mert(nev: &str) -> impl Iterator<Item = Vec<&'static str>> + '_ {
    MERES
        .lines()
        .filter_map(|sor| sor.split_once('\t'))
        .filter(move |(elso, _)| *elso == nev)
        .map(|(_, tobbi)| tobbi.split('\t').collect())
}

fn hexabol(szoveg: &str) -> Result<Vec<u8>, String> {
    (0..szoveg.len() / 2)
        .map(|i| u8::from_str_radix(&szoveg[2 * i..2 * i + 2], 16).map_err(|hiba| hiba.to_string()))
        .collect()
}

fn keptarat_epit(gyoker: &Path) -> Result<(), String> {
    let exif = hexabol(mert("exif").next().ok_or("exif")?[0])?;
    for sor in mert("kep") {
        let [ut, ido] = sor[..] else {
            return Err("hibás képsor".to_string());
        };
        let fajl = gyoker.join(ut);
        fs::create_dir_all(fajl.parent().ok_or("mappa nélküli kép")?)
            .map_err(|hiba| hiba.to_string())?;
        let bajtok: &[u8] = if ut.ends_with("exif.jpg") {
            &exif
        } else {
            b"ures-kep"
        };
        fs::write(&fajl, bajtok).map_err(|hiba| hiba.to_string())?;
        let ido: i128 = ido.parse().map_err(|_| "hibás fájlidő")?;
        ido_beallit(&fajl, ido * 1_000_000_000)?;
    }
    Ok(())
}

fn lepes(gyoker: &Path, lepes: &str) -> Result<(), String> {
    for sor in mert("ini").filter(|sor| sor[0] == lepes) {
        let [_, mappa, tartalom] = sor[..] else {
            return Err("hibás ini-sor".to_string());
        };
        fs::write(gyoker.join(mappa).join(".picasa.ini"), hexabol(tartalom)?)
            .map_err(|hiba| hiba.to_string())?;
    }
    Ok(())
}

fn frissit(index: &mut Index, gyoker: &Path) -> Result<(), String> {
    index
        .frissit(&fa_beolvas(gyoker))
        .map_err(|hiba| hiba.to_string())?;
    Ok(())
}

fn rogzitett(fajl: &Path) -> Result<Vec<(String, String)>, String> {
    let kapcsolat = Connection::open(fajl).map_err(|hiba| hiba.to_string())?;
    let mut statement = kapcsolat
        .prepare("SELECT token, date FROM album_timeline_dates ORDER BY token")
        .map_err(|hiba| hiba.to_string())?;
    let sorok = statement
        .query_map([], |sor| Ok((sor.get(0)?, sor.get(1)?)))
        .map_err(|hiba| hiba.to_string())?;
    sorok
        .collect::<Result<Vec<_>, _>>()
        .map_err(|hiba| hiba.to_string())
}

fn vart(lepes: &str) -> Vec<(String, String)> {
    mert("rogzitett")
        .filter(|sor| sor[0] == lepes)
        .map(|sor| (sor[1].into(), sor[2].into()))
        .collect()
}

#[test]
fn a_rogzitett_datumok_lepesenkent_a_picasapye() -> Result<(), String> {
    let gy = TesztMappa::uj("albumdatum-lepesek")?;
    let gyoker = gy.join("keptar");
    let fajl = gy.join("index.sqlite");
    keptarat_epit(&gyoker)?;
    let mut index = Index::megnyit(&fajl).map_err(|hiba| hiba.to_string())?;
    for szam in ["1", "2", "3"] {
        lepes(&gyoker, szam)?;
        frissit(&mut index, &gyoker)?;
        assert_eq!(rogzitett(&fajl)?, vart(szam), "{szam}. lépés");
    }
    Ok(())
}

#[test]
fn a_regi_index_elso_frissitese_visszatolti_az_albumdatumokat() -> Result<(), String> {
    let gy = TesztMappa::uj("albumdatum-migracio")?;
    let gyoker = gy.join("keptar");
    let fajl = gy.join("index.sqlite");
    keptarat_epit(&gyoker)?;
    lepes(&gyoker, "1")?;
    let mut index = Index::megnyit(&fajl).map_err(|hiba| hiba.to_string())?;
    frissit(&mut index, &gyoker)?;
    drop(index);

    let kapcsolat = Connection::open(&fajl).map_err(|hiba| hiba.to_string())?;
    let regi_verzio = kapcsolat
        .query_row("PRAGMA user_version", [], |sor| sor.get::<_, i64>(0))
        .map_err(|hiba| hiba.to_string())?;
    assert_eq!(regi_verzio, SHEMA_VERZIO);
    kapcsolat
        .execute_batch(
            "DROP TABLE IF EXISTS album_timeline_dates;
             UPDATE kepek SET first_seen_mtime_ns = 946728000000000000 WHERE nev_keres = 'uj.jpg';",
        )
        .map_err(|hiba| hiba.to_string())?;
    kapcsolat
        .pragma_update(None, "user_version", SHEMA_VERZIO - 1)
        .map_err(|hiba| hiba.to_string())?;
    drop(kapcsolat);

    let mut index = Index::megnyit(&fajl).map_err(|hiba| hiba.to_string())?;
    let datumok = rogzitett(&fajl)?;
    assert!(
        datumok.contains(&("bovul".to_string(), "2000-01-01T12:00:00".to_string())),
        "a migráció közvetlenül megnyitás után visszatölti az albumdátumot: {datumok:?}"
    );

    frissit(&mut index, &gyoker)?;
    let datumok = rogzitett(&fajl)?;
    assert!(
        datumok.contains(&("bovul".to_string(), "2000-01-01T12:00:00".to_string())),
        "az első szinkron megőrzi a visszatöltött dátumot: {datumok:?}"
    );
    let kapcsolat = Connection::open(&fajl).map_err(|hiba| hiba.to_string())?;
    let uj_verzio = kapcsolat
        .query_row("PRAGMA user_version", [], |sor| sor.get::<_, i64>(0))
        .map_err(|hiba| hiba.to_string())?;
    assert_eq!(uj_verzio, SHEMA_VERZIO);
    Ok(())
}
