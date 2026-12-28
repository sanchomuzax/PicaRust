//! A rögzített albumdátum a PicasaPy mérési táblája szerint (#404).

use std::fs;
use std::path::Path;

use pr_index::{Hiba, Index};
use pr_scan::fa_beolvas;
use rusqlite::Connection;

#[path = "mappa_segedek/idozona.rs"]
mod idozona;
mod mappa_segedek;

use idozona::rogzitett_idozonaban;
use mappa_segedek::{ido_beallit, TesztMappa};

const MERES: &str = include_str!("../../pr-app/tests/idorend_albumdatum_meres.tsv");
const MIGRACIO_MERES: &str = include_str!("picasapy_404_migracio_meres.tsv");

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

fn migracios_meres(nev: &str) -> Vec<Vec<&'static str>> {
    MIGRACIO_MERES
        .lines()
        .filter(|sor| !sor.starts_with('#'))
        .filter_map(|sor| sor.split_once('\t'))
        .filter(|(elso, _)| *elso == nev)
        .map(|(_, tobbi)| tobbi.split('\t').collect())
        .collect()
}

#[test]
fn a_rogzitett_datumok_lepesenkent_a_picasapye() -> Result<(), String> {
    rogzitett_idozonaban(
        "a_rogzitett_datumok_lepesenkent_a_picasapye",
        "UTC0",
        rogzitett_datumok_lepesenkent_proba,
    )
}

fn rogzitett_datumok_lepesenkent_proba() -> Result<(), String> {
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
    rogzitett_idozonaban(
        "a_regi_index_elso_frissitese_visszatolti_az_albumdatumokat",
        "UTC0",
        regi_index_migracio_proba,
    )
}

fn regi_index_migracio_proba() -> Result<(), String> {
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
    assert_eq!(regi_verzio, pr_index::SHEMA_VERZIO);
    kapcsolat
        .execute_batch(
            "DROP TABLE IF EXISTS album_timeline_dates;
             ALTER TABLE kepek DROP COLUMN caption_iptc;
             ALTER TABLE kepek DROP COLUMN keywords_iptc;
             ALTER TABLE kepek DROP COLUMN artist_file;
             ALTER TABLE kepek DROP COLUMN copyright_file;
             ALTER TABLE kepek DROP COLUMN exif_words_pending;
             UPDATE kepek SET first_seen_mtime_ns = 946728000000000000 WHERE nev_keres = 'uj.jpg';",
        )
        .map_err(|hiba| hiba.to_string())?;
    kapcsolat
        .pragma_update(None, "user_version", 4)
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
    assert_eq!(uj_verzio, pr_index::SHEMA_VERZIO);
    Ok(())
}

#[test]
fn hibas_regi_shema_migracioja_hibaval_megallitja_a_megnyitast() -> Result<(), String> {
    rogzitett_idozonaban(
        "hibas_regi_shema_migracioja_hibaval_megallitja_a_megnyitast",
        "UTC0",
        hibas_migracio_proba,
    )
}

fn hibas_migracio_proba() -> Result<(), String> {
    let gy = TesztMappa::uj("hibas-albumdatum-migracio")?;
    let fajl = gy.join("index.sqlite");
    drop(Index::megnyit(&fajl).map_err(|hiba| hiba.to_string())?);
    let kapcsolat = Connection::open(&fajl).map_err(|hiba| hiba.to_string())?;
    kapcsolat
        .execute_batch(
            "DROP TABLE album_timeline_dates;
             ALTER TABLE kepek RENAME COLUMN first_seen_mtime_ns TO elrontott_oszlop;",
        )
        .map_err(|hiba| hiba.to_string())?;
    kapcsolat
        .pragma_update(None, "user_version", 4)
        .map_err(|hiba| hiba.to_string())?;
    drop(kapcsolat);

    let eredmeny = Index::megnyit(&fajl);
    assert!(matches!(eredmeny, Err(Hiba::Megnyitas(_))));

    let kapcsolat = Connection::open(&fajl).map_err(|hiba| hiba.to_string())?;
    let verzio = kapcsolat
        .query_row("PRAGMA user_version", [], |sor| sor.get::<_, i64>(0))
        .map_err(|hiba| hiba.to_string())?;
    assert_eq!(verzio, 4);
    let hibas_oszlopok = kapcsolat
        .prepare("SELECT name FROM pragma_table_info('kepek') ORDER BY cid")
        .map_err(|hiba| hiba.to_string())?
        .query_map([], |sor| sor.get::<_, String>(0))
        .map_err(|hiba| hiba.to_string())?
        .collect::<Result<Vec<_>, _>>()
        .map_err(|hiba| hiba.to_string())?;
    assert!(hibas_oszlopok.contains(&"elrontott_oszlop".to_string()));
    assert!(!fajl.with_extension("sqlite.regi").exists());

    let hibas_tabla = gy.join("hibas-celtabla.sqlite");
    drop(Index::megnyit(&hibas_tabla).map_err(|hiba| hiba.to_string())?);
    let kapcsolat = Connection::open(&hibas_tabla).map_err(|hiba| hiba.to_string())?;
    kapcsolat
        .execute_batch(
            "DROP TABLE album_timeline_dates;
             CREATE TABLE album_timeline_dates (token TEXT PRIMARY KEY NOT NULL);",
        )
        .map_err(|hiba| hiba.to_string())?;
    kapcsolat
        .pragma_update(None, "user_version", 4)
        .map_err(|hiba| hiba.to_string())?;
    drop(kapcsolat);
    assert!(matches!(
        Index::megnyit(&hibas_tabla),
        Err(Hiba::Megnyitas(_))
    ));
    let kapcsolat = Connection::open(&hibas_tabla).map_err(|hiba| hiba.to_string())?;
    let verzio = kapcsolat
        .query_row("PRAGMA user_version", [], |sor| sor.get::<_, i64>(0))
        .map_err(|hiba| hiba.to_string())?;
    assert_eq!(verzio, 4);
    let oszlopok = kapcsolat
        .prepare("SELECT name FROM pragma_table_info('album_timeline_dates')")
        .map_err(|hiba| hiba.to_string())?
        .query_map([], |sor| sor.get::<_, String>(0))
        .map_err(|hiba| hiba.to_string())?
        .collect::<Result<Vec<_>, _>>()
        .map_err(|hiba| hiba.to_string())?;
    assert_eq!(oszlopok, ["token"]);
    assert_eq!(migracios_meres("hiba")[0], ["RuntimeError", "27", "token"]);
    Ok(())
}

#[test]
fn sikeres_migracio_atveszi_az_arva_tagsagot_es_a_szinkron_torli() -> Result<(), String> {
    rogzitett_idozonaban(
        "sikeres_migracio_atveszi_az_arva_tagsagot_es_a_szinkron_torli",
        "UTC0",
        sikeres_migracio_proba,
    )
}

fn sikeres_migracio_proba() -> Result<(), String> {
    let gy = TesztMappa::uj("arva-albumdatum-migracio")?;
    let gyoker = gy.join("keptar");
    let mappa = gyoker.join("mappa");
    fs::create_dir_all(&mappa).map_err(|hiba| hiba.to_string())?;
    let kep = mappa.join("kep.jpg");
    fs::write(&kep, b"kep").map_err(|hiba| hiba.to_string())?;
    fs::write(mappa.join(".picasa.ini"), "[Picasa]\n").map_err(|hiba| hiba.to_string())?;
    let fajl = gy.join("index.sqlite");
    let mut index = Index::megnyit(&fajl).map_err(|hiba| hiba.to_string())?;
    index
        .frissit(&fa_beolvas(&gyoker))
        .map_err(|hiba| hiba.to_string())?;
    drop(index);

    let kapcsolat = Connection::open(&fajl).map_err(|hiba| hiba.to_string())?;
    kapcsolat
        .execute_batch(
            "DROP TABLE album_timeline_dates;
             ALTER TABLE kepek DROP COLUMN caption_iptc;
             ALTER TABLE kepek DROP COLUMN keywords_iptc;
             ALTER TABLE kepek DROP COLUMN artist_file;
             ALTER TABLE kepek DROP COLUMN copyright_file;
             ALTER TABLE kepek DROP COLUMN exif_words_pending;
             CREATE TABLE photo_albums (photo_id INTEGER NOT NULL, token TEXT NOT NULL);
             INSERT INTO photo_albums SELECT id, 'orphan' FROM kepek;
             UPDATE kepek SET taken_at = '2001-02-03T04:05:06.789';",
        )
        .map_err(|hiba| hiba.to_string())?;
    kapcsolat
        .pragma_update(None, "user_version", 4)
        .map_err(|hiba| hiba.to_string())?;
    let regi_sor: (i64, String, String) = kapcsolat
        .query_row("SELECT id, taken_at, nev_keres FROM kepek", [], |sor| {
            Ok((sor.get(0)?, sor.get(1)?, sor.get(2)?))
        })
        .map_err(|hiba| hiba.to_string())?;
    drop(kapcsolat);

    let index = Index::megnyit(&fajl).map_err(|hiba| hiba.to_string())?;
    let vart = migracios_meres("siker")[0].clone();
    assert_eq!(
        rogzitett(&fajl)?,
        vec![(vart[1].to_string(), vart[2].to_string())]
    );
    let kapcsolat = Connection::open(&fajl).map_err(|hiba| hiba.to_string())?;
    let uj_sor: (i64, String, String) = kapcsolat
        .query_row("SELECT id, taken_at, nev_keres FROM kepek", [], |sor| {
            Ok((sor.get(0)?, sor.get(1)?, sor.get(2)?))
        })
        .map_err(|hiba| hiba.to_string())?;
    assert_eq!(uj_sor, regi_sor, "a migráció megőrzi a régi képsort");
    drop(kapcsolat);
    drop(index);

    let mut index = Index::megnyit(&fajl).map_err(|hiba| hiba.to_string())?;
    assert_eq!(
        rogzitett(&fajl)?,
        vec![(vart[1].to_string(), vart[2].to_string())]
    );
    frissit(&mut index, &gyoker)?;
    assert_eq!(rogzitett(&fajl)?, Vec::<(String, String)>::new());
    assert_eq!(migracios_meres("szinkron")[0], ["0"]);
    Ok(())
}
