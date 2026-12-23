//! A PicasaPy-féle üres albumok tartós index-táblája (#602).

use std::path::PathBuf;

use pr_index::{Index, IndexUresAlbum, SHEMA_VERZIO};
use pr_scan::Mappa;
use rusqlite::Connection;

struct ProbaMappa(PathBuf);

impl ProbaMappa {
    fn uj(nev: &str) -> Result<Self, String> {
        let gyoker = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .ancestors()
            .nth(2)
            .ok_or("nem található a munkafa gyökere")?
            .join(".tmp")
            .join(format!("pr-602-{nev}-{}", std::process::id()));
        if gyoker.exists() {
            std::fs::remove_dir_all(&gyoker).map_err(|hiba| hiba.to_string())?;
        }
        std::fs::create_dir_all(&gyoker).map_err(|hiba| hiba.to_string())?;
        Ok(Self(gyoker))
    }
}

impl Drop for ProbaMappa {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

type OszlopAdat = (String, String, i64, Option<String>, i64);

fn oszlopok(kapcsolat: &Connection) -> Result<Vec<OszlopAdat>, String> {
    let mut statement = kapcsolat
        .prepare(
            "SELECT name, type, \"notnull\", dflt_value, pk\n\
             FROM pragma_table_info('local_empty_albums') ORDER BY cid",
        )
        .map_err(|hiba| hiba.to_string())?;
    let rows = statement
        .query_map([], |sor| {
            Ok((
                sor.get(0)?,
                sor.get(1)?,
                sor.get(2)?,
                sor.get(3)?,
                sor.get(4)?,
            ))
        })
        .map_err(|hiba| hiba.to_string())?
        .collect::<Result<Vec<_>, _>>()
        .map_err(|hiba| hiba.to_string());
    rows
}

#[test]
fn local_empty_album_602_tabla_minden_friss_indexben_megvan() -> Result<(), String> {
    let gyoker = ProbaMappa::uj("tabla")?;
    let fajl = gyoker.0.join("index.sqlite");
    drop(Index::megnyit(&fajl).map_err(|hiba| hiba.to_string())?);

    let kapcsolat = Connection::open(fajl).map_err(|hiba| hiba.to_string())?;
    assert_eq!(
        oszlopok(&kapcsolat)?,
        [
            ("token".to_owned(), "TEXT".to_owned(), 0, None, 1),
            ("folder_path".to_owned(), "TEXT".to_owned(), 1, None, 0),
            ("name".to_owned(), "TEXT".to_owned(), 0, None, 0),
            ("date".to_owned(), "TEXT".to_owned(), 0, None, 0),
            ("location".to_owned(), "TEXT".to_owned(), 0, None, 0),
            ("description".to_owned(), "TEXT".to_owned(), 0, None, 0),
            (
                "use_music".to_owned(),
                "INTEGER".to_owned(),
                1,
                Some("0".to_owned()),
                0,
            ),
            (
                "music_file".to_owned(),
                "TEXT".to_owned(),
                1,
                Some("''".to_owned()),
                0,
            ),
        ]
    );
    Ok(())
}

#[test]
fn local_empty_album_602_nyolcas_index_migracioja_letrehozza_a_tablat() -> Result<(), String> {
    let gyoker = ProbaMappa::uj("migracio")?;
    let fajl = gyoker.0.join("index.sqlite");
    drop(Index::megnyit(&fajl).map_err(|hiba| hiba.to_string())?);
    let kapcsolat = Connection::open(&fajl).map_err(|hiba| hiba.to_string())?;
    kapcsolat
        .execute_batch(
            "DROP TABLE local_empty_albums;
             PRAGMA user_version = 8;",
        )
        .map_err(|hiba| hiba.to_string())?;
    drop(kapcsolat);

    drop(Index::megnyit(&fajl).map_err(|hiba| hiba.to_string())?);
    let kapcsolat = Connection::open(fajl).map_err(|hiba| hiba.to_string())?;
    let verzio = kapcsolat
        .query_row("PRAGMA user_version", [], |sor| sor.get::<_, i64>(0))
        .map_err(|hiba| hiba.to_string())?;
    assert_eq!(verzio, SHEMA_VERZIO);
    assert!(!oszlopok(&kapcsolat)?.is_empty());
    Ok(())
}

#[test]
fn local_empty_album_602_nyolcas_index_migracioja_meglevo_tabla_mellett_is_sikerul(
) -> Result<(), String> {
    let gyoker = ProbaMappa::uj("migracio-meglevo")?;
    let fajl = gyoker.0.join("index.sqlite");
    drop(Index::megnyit(&fajl).map_err(|hiba| hiba.to_string())?);
    let kapcsolat = Connection::open(&fajl).map_err(|hiba| hiba.to_string())?;
    kapcsolat
        .execute_batch("PRAGMA user_version = 8;")
        .map_err(|hiba| hiba.to_string())?;
    drop(kapcsolat);

    drop(Index::megnyit(&fajl).map_err(|hiba| hiba.to_string())?);
    let kapcsolat = Connection::open(fajl).map_err(|hiba| hiba.to_string())?;
    let verzio = kapcsolat
        .query_row("PRAGMA user_version", [], |sor| sor.get::<_, i64>(0))
        .map_err(|hiba| hiba.to_string())?;
    assert_eq!(verzio, SHEMA_VERZIO);
    Ok(())
}

#[test]
fn local_empty_album_602_az_indexben_marad_es_a_regi_ini_album_is_latszik() -> Result<(), String> {
    let gyoker = ProbaMappa::uj("tarolas")?;
    let folder = gyoker.0.join("keptar").join("album");
    std::fs::create_dir_all(&folder).map_err(|hiba| hiba.to_string())?;
    let ini_ut = folder.join(".picasa.ini");
    let ini = b"[.album:regi]\r\nname=Regi album\r\ntoken=regi\r\n[foto.jpg]\r\nstar=yes\r\n";
    std::fs::write(&ini_ut, ini).map_err(|hiba| hiba.to_string())?;
    let mappa = Mappa {
        ut: folder.clone(),
        nev: "album".to_owned(),
        fotok: Vec::new(),
    };
    let fajl = gyoker.0.join("index.sqlite");
    let mut index = Index::megnyit(&fajl).map_err(|hiba| hiba.to_string())?;
    index
        .frissit(std::slice::from_ref(&mappa))
        .map_err(|hiba| hiba.to_string())?;
    let mentett = IndexUresAlbum {
        token: "uj-token".to_owned(),
        mappa: folder.clone(),
        nev: Some("Uj album".to_owned()),
        datum: "2026-12-22".to_owned(),
        hely: "Budapest".to_owned(),
        leiras: "Leiras".to_owned(),
        zene_be: true,
        zene: "zene.mp3".to_owned(),
    };
    assert!(index
        .ures_albumot_ment(&mentett)
        .map_err(|hiba| hiba.to_string())?);
    // nem indexelt mappába nem ment, és sort sem ír
    let idegen = IndexUresAlbum {
        token: "idegen-token".to_owned(),
        mappa: gyoker.0.join("nincs-az-indexben"),
        ..mentett.clone()
    };
    assert!(!index
        .ures_albumot_ment(&idegen)
        .map_err(|hiba| hiba.to_string())?);
    drop(index);

    assert_eq!(
        std::fs::read(&ini_ut).map_err(|hiba| hiba.to_string())?,
        ini
    );
    let index = Index::megnyit(&fajl).map_err(|hiba| hiba.to_string())?;
    // az újranyitott index a mentett album minden mezőjét visszaadja, az elutasítottat nem
    assert_eq!(
        index.ures_albumok().map_err(|hiba| hiba.to_string())?,
        [mentett]
    );
    let adatok = index
        .album_mappa_adatok(&[mappa])
        .map_err(|hiba| hiba.to_string())?;
    assert_eq!(
        adatok[0]
            .albumok
            .iter()
            .map(|album| (album.token.as_str(), album.nev.as_deref()))
            .collect::<Vec<_>>(),
        [("regi", Some("Regi album")), ("uj-token", Some("Uj album"))]
    );

    let kapcsolat = Connection::open(fajl).map_err(|hiba| hiba.to_string())?;
    let mappa_szal = kapcsolat
        .query_row(
            "SELECT folder_path FROM local_empty_albums WHERE token = 'uj-token'",
            [],
            |sor| sor.get::<_, String>(0),
        )
        .map_err(|hiba| hiba.to_string())?;
    assert_eq!(mappa_szal, folder.to_string_lossy());
    let mezok = kapcsolat
        .query_row(
            "SELECT date, location, description, use_music, music_file
             FROM local_empty_albums WHERE token = 'uj-token'",
            [],
            |sor| {
                Ok((
                    sor.get::<_, String>(0)?,
                    sor.get::<_, String>(1)?,
                    sor.get::<_, String>(2)?,
                    sor.get::<_, bool>(3)?,
                    sor.get::<_, String>(4)?,
                ))
            },
        )
        .map_err(|hiba| hiba.to_string())?;
    assert_eq!(
        mezok,
        (
            "2026-12-22".to_owned(),
            "Budapest".to_owned(),
            "Leiras".to_owned(),
            true,
            "zene.mp3".to_owned()
        )
    );
    Ok(())
}
