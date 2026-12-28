//! A 4-es, 5-ös és 6-os sémaverziók helyben történő migrációjának próbái (#398).

use std::fs;
use std::path::{Path, PathBuf};

use pr_index::{Hiba, Index};
use pr_scan::fa_beolvas;
use rusqlite::Connection;

mod mappa_segedek;

use mappa_segedek::{ido_beallit, TesztMappa};

fn regi_ut(fajl: &Path) -> PathBuf {
    let mut regi = fajl.as_os_str().to_os_string();
    regi.push(".regi");
    PathBuf::from(regi)
}

fn jpeg_iptc_mintaval() -> Result<Vec<u8>, String> {
    let hex = concat!(
        "ffd8ffed003f50686f746f73686f7020332e30003842494d04040000000000121c02780003436170",
        "1c021900056b756c63733842494d040c0000000013887468756d62ffc0000b080002000301011100",
        "ffda0008010100003f00ffd9"
    );
    if !hex.len().is_multiple_of(2) {
        return Err("a hex adat hossza legyen páros".to_owned());
    }
    let (parok, _) = hex.as_bytes().as_chunks::<2>();
    parok
        .iter()
        .map(|par| {
            let par = std::str::from_utf8(par).map_err(|hiba| hiba.to_string())?;
            u8::from_str_radix(par, 16).map_err(|hiba| hiba.to_string())
        })
        .collect()
}

fn frissit(index: &mut Index, gyoker: &Path) -> Result<(), String> {
    index
        .frissit(&fa_beolvas(gyoker))
        .map(|_| ())
        .map_err(|hiba| hiba.to_string())
}

fn elozo_verziot_keszit(fajl: &Path, verzio: i64, album_tabla_torles: bool) -> Result<(), String> {
    let kapcsolat = Connection::open(fajl).map_err(|hiba| hiba.to_string())?;
    kapcsolat
        .execute_batch(
            "ALTER TABLE kepek DROP COLUMN caption_iptc;
             ALTER TABLE kepek DROP COLUMN keywords_iptc;
             ALTER TABLE kepek DROP COLUMN artist_file;
             ALTER TABLE kepek DROP COLUMN copyright_file;
             ALTER TABLE kepek DROP COLUMN exif_words_pending;",
        )
        .map_err(|hiba| hiba.to_string())?;
    if album_tabla_torles {
        kapcsolat
            .execute_batch("DROP TABLE album_timeline_dates;")
            .map_err(|hiba| hiba.to_string())?;
    }
    kapcsolat
        .pragma_update(None, "user_version", verzio)
        .map_err(|hiba| hiba.to_string())?;
    Ok(())
}

fn oszlopnevek(fajl: &Path) -> Result<Vec<String>, String> {
    let kapcsolat = Connection::open(fajl).map_err(|hiba| hiba.to_string())?;
    let mut stmt = kapcsolat
        .prepare("SELECT name FROM pragma_table_info('kepek') ORDER BY cid")
        .map_err(|hiba| hiba.to_string())?;
    let nevek = stmt
        .query_map([], |sor| sor.get::<_, String>(0))
        .map_err(|hiba| hiba.to_string())?
        .collect::<Result<Vec<_>, _>>()
        .map_err(|hiba| hiba.to_string())?;
    Ok(nevek)
}

type KepMezok = (
    i64,
    String,
    Option<String>,
    Option<i64>,
    Option<String>,
    Option<String>,
);

fn kep_mezok(fajl: &Path) -> Result<KepMezok, String> {
    let kapcsolat = Connection::open(fajl).map_err(|hiba| hiba.to_string())?;
    kapcsolat
        .query_row(
            "SELECT star, nev_keres, taken_at_override, first_seen_mtime_ns,
                    caption_iptc, keywords_iptc
             FROM kepek WHERE nev_keres = 'kep.jpg'",
            [],
            |sor| {
                Ok((
                    sor.get(0)?,
                    sor.get(1)?,
                    sor.get(2)?,
                    sor.get(3)?,
                    sor.get(4)?,
                    sor.get(5)?,
                ))
            },
        )
        .map_err(|hiba| hiba.to_string())
}

#[test]
fn otos_index_hatosra_frissul_adatvesztes_nelkul_es_kovetkezo_beolvasas_kitolti_az_uj_oszlopokat(
) -> Result<(), String> {
    let gy = TesztMappa::uj("migracio-v5-v6")?;
    let gyoker = gy.join("keptar");
    let album = gyoker.join("album");
    fs::create_dir_all(&album).map_err(|hiba| hiba.to_string())?;
    let kep = album.join("kep.jpg");
    fs::write(&kep, jpeg_iptc_mintaval()?).map_err(|hiba| hiba.to_string())?;
    ido_beallit(&kep, 1_700_000_000_000_000_000)?;
    fs::write(album.join(".picasa.ini"), "[kep.jpg]\nstar=yes\n")
        .map_err(|hiba| hiba.to_string())?;

    let fajl = gy.join("index.sqlite");
    let mut index = Index::megnyit(&fajl).map_err(|hiba| hiba.to_string())?;
    frissit(&mut index, &gyoker)?;
    drop(index);

    let kapcsolat = Connection::open(&fajl).map_err(|hiba| hiba.to_string())?;
    kapcsolat
        .execute_batch(
            "UPDATE kepek SET taken_at_override = '2020-01-02T03:04:05',
                              first_seen_mtime_ns = 1234567890
             WHERE nev_keres = 'kep.jpg';
             INSERT INTO album_timeline_dates (token, date) VALUES ('nyar', '2020-01-02T03:04:05');",
        )
        .map_err(|hiba| hiba.to_string())?;
    drop(kapcsolat);
    elozo_verziot_keszit(&fajl, 5, false)?;

    let mut index = Index::megnyit(&fajl).map_err(|hiba| hiba.to_string())?;
    assert!(!regi_ut(&fajl).exists());
    let kapcsolat = Connection::open(&fajl).map_err(|hiba| hiba.to_string())?;
    let verzio = kapcsolat
        .query_row("PRAGMA user_version", [], |sor| sor.get::<_, i64>(0))
        .map_err(|hiba| hiba.to_string())?;
    assert_eq!(verzio, pr_index::SHEMA_VERZIO);
    drop(kapcsolat);

    let oszlopok = oszlopnevek(&fajl)?;
    assert!(oszlopok.contains(&"caption_iptc".to_string()));
    assert!(oszlopok.contains(&"keywords_iptc".to_string()));
    assert_eq!(
        kep_mezok(&fajl)?,
        (
            1,
            "kep.jpg".to_string(),
            Some("2020-01-02T03:04:05".to_string()),
            Some(1_234_567_890),
            None,
            None,
        )
    );
    assert_eq!(
        index
            .idorend_albumdatumok()
            .map_err(|hiba| hiba.to_string())?,
        vec![("nyar".to_string(), "2020-01-02T03:04:05".to_string())]
    );

    // A fájl nem változott a lemezen, a következő beolvasás mégis kitölti az IPTC oszlopokat.
    frissit(&mut index, &gyoker)?;
    assert_eq!(
        kep_mezok(&fajl)?,
        (
            1,
            "kep.jpg".to_string(),
            Some("2020-01-02T03:04:05".to_string()),
            Some(1_234_567_890),
            Some("Cap".to_string()),
            Some("[\"kulcs\"]".to_string()),
        )
    );
    let adatok = index.allapot_adatok().map_err(|hiba| hiba.to_string())?;
    let adat = adatok
        .iter()
        .find(|(ut, _)| ut.ends_with("kep.jpg"))
        .map(|(_, adat)| adat)
        .ok_or("a migrált kép hiányzik az állapotadatokból")?;
    assert_eq!(adat.felirat.as_deref(), Some("Cap"));
    assert_eq!(adat.cimkek, ["kulcs"]);
    Ok(())
}

#[test]
fn negyes_index_lepcsozetesen_hatosra_frissul_albumdatummal_es_adatvesztes_nelkul(
) -> Result<(), String> {
    let gy = TesztMappa::uj("migracio-v4-v5-v6")?;
    let gyoker = gy.join("keptar");
    let album = gyoker.join("album");
    fs::create_dir_all(&album).map_err(|hiba| hiba.to_string())?;
    let kep = album.join("kep.jpg");
    fs::write(&kep, jpeg_iptc_mintaval()?).map_err(|hiba| hiba.to_string())?;
    ido_beallit(&kep, 1_700_000_000_000_000_000)?;
    fs::write(
        album.join(".picasa.ini"),
        "[kep.jpg]\nstar=yes\nalbums=nyar\n",
    )
    .map_err(|hiba| hiba.to_string())?;

    let fajl = gy.join("index.sqlite");
    let mut index = Index::megnyit(&fajl).map_err(|hiba| hiba.to_string())?;
    frissit(&mut index, &gyoker)?;
    drop(index);

    let kapcsolat = Connection::open(&fajl).map_err(|hiba| hiba.to_string())?;
    kapcsolat
        .execute_batch(
            "UPDATE kepek SET taken_at_override = '2021-06-07T08:09:10',
                              first_seen_mtime_ns = 946728000000000000
             WHERE nev_keres = 'kep.jpg';",
        )
        .map_err(|hiba| hiba.to_string())?;
    drop(kapcsolat);
    elozo_verziot_keszit(&fajl, 4, true)?;

    let mut index = Index::megnyit(&fajl).map_err(|hiba| hiba.to_string())?;
    assert!(!regi_ut(&fajl).exists());
    let kapcsolat = Connection::open(&fajl).map_err(|hiba| hiba.to_string())?;
    let verzio = kapcsolat
        .query_row("PRAGMA user_version", [], |sor| sor.get::<_, i64>(0))
        .map_err(|hiba| hiba.to_string())?;
    assert_eq!(verzio, pr_index::SHEMA_VERZIO);
    drop(kapcsolat);

    assert_eq!(
        index
            .idorend_albumdatumok()
            .map_err(|hiba| hiba.to_string())?,
        vec![("nyar".to_string(), "2021-06-07T08:09:10".to_string())]
    );
    assert_eq!(
        kep_mezok(&fajl)?,
        (
            1,
            "kep.jpg".to_string(),
            Some("2021-06-07T08:09:10".to_string()),
            Some(946_728_000_000_000_000),
            None,
            None,
        )
    );

    frissit(&mut index, &gyoker)?;
    assert_eq!(
        kep_mezok(&fajl)?,
        (
            1,
            "kep.jpg".to_string(),
            Some("2021-06-07T08:09:10".to_string()),
            Some(946_728_000_000_000_000),
            Some("Cap".to_string()),
            Some("[\"kulcs\"]".to_string()),
        )
    );
    Ok(())
}

#[test]
fn hibas_otos_index_migracioja_megallitja_a_megnyitast_es_megorzi_a_verziot() -> Result<(), String>
{
    let gy = TesztMappa::uj("hibas-migracio-v5")?;
    let fajl = gy.join("index.sqlite");
    drop(Index::megnyit(&fajl).map_err(|hiba| hiba.to_string())?);

    // Az 5-ös verzióban már létező oszlop miatt az ALTER TABLE elbukik, a tranzakció visszagördül.
    let kapcsolat = Connection::open(&fajl).map_err(|hiba| hiba.to_string())?;
    kapcsolat
        .pragma_update(None, "user_version", 5)
        .map_err(|hiba| hiba.to_string())?;
    drop(kapcsolat);

    let eredmeny = Index::megnyit(&fajl);
    assert!(matches!(eredmeny, Err(Hiba::Megnyitas(_))));
    assert!(!regi_ut(&fajl).exists());

    let kapcsolat = Connection::open(&fajl).map_err(|hiba| hiba.to_string())?;
    let verzio = kapcsolat
        .query_row("PRAGMA user_version", [], |sor| sor.get::<_, i64>(0))
        .map_err(|hiba| hiba.to_string())?;
    assert_eq!(verzio, 5);
    Ok(())
}
