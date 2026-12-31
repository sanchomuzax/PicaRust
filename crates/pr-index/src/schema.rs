use crate::arc::ARC_TABLAK;
use crate::Hiba;
use rusqlite::Connection;
use std::io::Read;
use std::path::Path;
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::{SystemTime, UNIX_EPOCH};

pub const SHEMA_VERZIO: i64 = 13;
const ALBUMDATUM_TABLA: &str = "CREATE TABLE album_timeline_dates (
    token TEXT PRIMARY KEY NOT NULL,
    date TEXT NOT NULL
);";
const HELYI_URES_ALBUMOK_TABLA: &str = "CREATE TABLE IF NOT EXISTS local_empty_albums (
    token TEXT PRIMARY KEY,
    folder_path TEXT NOT NULL,
    name TEXT,
    date TEXT,
    location TEXT,
    description TEXT,
    use_music INTEGER NOT NULL DEFAULT 0,
    music_file TEXT NOT NULL DEFAULT ''
);";
const SZIN_TABLA: &str = "CREATE TABLE IF NOT EXISTS kepek_szin_tokenek (
    ut BLOB PRIMARY KEY NOT NULL, meret INTEGER NOT NULL,
    mtime_ns INTEGER NOT NULL, tokenek TEXT NOT NULL, avgcolor INTEGER);
CREATE INDEX IF NOT EXISTS kepek_szin_tokenek_tokenek ON kepek_szin_tokenek(tokenek);";
const ALBUMKERESO_TABLAK: &str = "CREATE TABLE IF NOT EXISTS albumok_kereses (
    token TEXT PRIMARY KEY NOT NULL, nev TEXT);
CREATE TABLE IF NOT EXISTS kep_albumok (
    ut BLOB NOT NULL, token TEXT NOT NULL, PRIMARY KEY (ut, token));";
/// A lecsatolt mappa leírása, besorolása és albumsorrendje az indexből él tovább (#1021). Külön
/// táblák, így a `mappak` és a `kepek` oszloplistája nem változik.
const MEGORZO_TABLAK: &str = "CREATE TABLE IF NOT EXISTS mappa_fejlecek (
    ut BLOB PRIMARY KEY NOT NULL, leiras TEXT, kategoria TEXT);
CREATE TABLE IF NOT EXISTS kep_albumsorrend (
    ut BLOB PRIMARY KEY NOT NULL, albumorder TEXT NOT NULL);";
static KOVETKEZO_AZONOSITO: AtomicU64 = AtomicU64::new(0);

#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum SchemaAllapot {
    Ures,
    Ervenyes,
    Ismeretlen,
    Jovobeli(i64),
    AdatbazisSerult,
}

fn tarolt_verzio(kapcsolat: &Connection) -> Result<i64, rusqlite::Error> {
    kapcsolat.query_row("PRAGMA user_version", [], |sor| sor.get(0))
}

/// A v4, v5, v6 és v7 indexet helyben, lépcsőzetesen frissíti a 8-as verzióra.
pub(super) fn schema_migral(kapcsolat: &mut Connection) -> Result<(), rusqlite::Error> {
    if tarolt_verzio(kapcsolat)? == 4 {
        let albumdatumok = crate::albumdatum::migracios_visszatoltes(kapcsolat)?;
        let tx = kapcsolat.transaction_with_behavior(rusqlite::TransactionBehavior::Immediate)?;
        if tarolt_verzio(&tx)? == 4 {
            tx.execute_batch(ALBUMDATUM_TABLA)?;
            crate::albumdatum::migracios_rogzites(&tx, &albumdatumok)?;
            tx.pragma_update(None, "user_version", 5)?;
        }
        tx.commit()?;
    }
    if tarolt_verzio(kapcsolat)? == 5 {
        let tx = kapcsolat.transaction_with_behavior(rusqlite::TransactionBehavior::Immediate)?;
        if tarolt_verzio(&tx)? == 5 {
            tx.execute_batch(
                "ALTER TABLE kepek ADD COLUMN caption_iptc TEXT;
                 ALTER TABLE kepek ADD COLUMN keywords_iptc TEXT;",
            )?;
            tx.pragma_update(None, "user_version", 6)?;
        }
        tx.commit()?;
    }
    if tarolt_verzio(kapcsolat)? == 6 {
        let tx = kapcsolat.transaction_with_behavior(rusqlite::TransactionBehavior::Immediate)?;
        if tarolt_verzio(&tx)? == 6 {
            tx.execute_batch(ARC_TABLAK)?;
            tx.pragma_update(None, "user_version", 7)?;
        }
        tx.commit()?;
    }
    if tarolt_verzio(kapcsolat)? == 7 {
        let tx = kapcsolat.transaction_with_behavior(rusqlite::TransactionBehavior::Immediate)?;
        if tarolt_verzio(&tx)? == 7 {
            // Az oszlop meglétét is nézi: a régi verziót a friss indexből gyártó próbák
            // az új oszlopot megtartják.
            if !tabla_oszlopok(&tx, "mappak")?
                .iter()
                .any(|oszlop| oszlop.0 == "unread")
            {
                tx.execute_batch(
                    "ALTER TABLE mappak ADD COLUMN unread INTEGER NOT NULL DEFAULT 0;",
                )?;
            }
            tx.pragma_update(None, "user_version", 8)?;
        }
        tx.commit()?;
    }
    if tarolt_verzio(kapcsolat)? == 8 {
        let tx = kapcsolat.transaction_with_behavior(rusqlite::TransactionBehavior::Immediate)?;
        if tarolt_verzio(&tx)? == 8 {
            tx.execute_batch(HELYI_URES_ALBUMOK_TABLA)?;
            tx.pragma_update(None, "user_version", 9)?;
        }
        tx.commit()?;
    }
    if tarolt_verzio(kapcsolat)? == 9 {
        // a szín tábla és az átlagos szín oszlop itt, zár alatt bővül (#935)
        let tx = kapcsolat.transaction_with_behavior(rusqlite::TransactionBehavior::Immediate)?;
        if tarolt_verzio(&tx)? == 9 {
            tx.execute_batch(SZIN_TABLA)?;
            let oszlopok = tabla_oszlopok(&tx, "kepek_szin_tokenek")?;
            if !oszlopok.iter().any(|oszlop| oszlop.0 == "avgcolor") {
                tx.execute_batch("ALTER TABLE kepek_szin_tokenek ADD COLUMN avgcolor INTEGER;")?;
            }
            tx.pragma_update(None, "user_version", 10)?;
        }
        tx.commit()?;
    }
    if tarolt_verzio(kapcsolat)? == 10 {
        // a kereső feliratot és címkét is talál (#1024): szélesebb FTS és album táblák,
        // az album kereső táblái kitöltve az ini-fájlokból, hogy ne maradjon üres
        let (album_nevek, album_tagok) = crate::albumdatum::migracios_kereso_adatok(kapcsolat)?;
        let tx = kapcsolat.transaction_with_behavior(rusqlite::TransactionBehavior::Immediate)?;
        if tarolt_verzio(&tx)? == 10 {
            tx.execute_batch(
                "DROP TABLE IF EXISTS kepek_keresesi_fts;
                 CREATE VIRTUAL TABLE kepek_keresesi_fts USING fts5(
                     nev, caption_ini, keywords_ini, caption_iptc, keywords_iptc);
                 INSERT INTO kepek_keresesi_fts
                     (rowid, nev, caption_ini, keywords_ini, caption_iptc, keywords_iptc)
                     SELECT id, nev_keres, caption_ini, keywords_ini,
                            caption_iptc, keywords_iptc FROM kepek;",
            )?;
            tx.execute_batch(ALBUMKERESO_TABLAK)?;
            crate::albumdatum::migracios_kereso_rogzites(&tx, &album_nevek, &album_tagok)?;
            tx.pragma_update(None, "user_version", 11)?;
        }
        tx.commit()?;
    }
    if tarolt_verzio(kapcsolat)? == 11 {
        // a kereső a szerzőt és a szerzői jogot is találja (#1061): új oszlopok,
        // szélesebb FTS, a régi képsorok jelölve, hogy a következő bejárás pótolja
        let tx = kapcsolat.transaction_with_behavior(rusqlite::TransactionBehavior::Immediate)?;
        if tarolt_verzio(&tx)? == 11 {
            // az oszlopok meglétét is nézi, ahogy a 7-ről 8-ra lépés: a régi
            // verziót a friss indexből gyártó próbák az új oszlopokat megtartják
            let oszlopok = tabla_oszlopok(&tx, "kepek")?;
            for (nev, sql) in [
                (
                    "artist_file",
                    "ALTER TABLE kepek ADD COLUMN artist_file TEXT;",
                ),
                (
                    "copyright_file",
                    "ALTER TABLE kepek ADD COLUMN copyright_file TEXT;",
                ),
                (
                    "exif_words_pending",
                    "ALTER TABLE kepek ADD COLUMN exif_words_pending \
                     INTEGER NOT NULL DEFAULT 0;",
                ),
            ] {
                if !oszlopok.iter().any(|oszlop| oszlop.0 == nev) {
                    tx.execute_batch(sql)?;
                }
            }
            tx.execute_batch(
                "UPDATE kepek SET exif_words_pending = 1 WHERE kind = 'photo';
                 DROP TABLE IF EXISTS kepek_keresesi_fts;
                 CREATE VIRTUAL TABLE kepek_keresesi_fts USING fts5(
                     nev, caption_ini, keywords_ini, caption_iptc, keywords_iptc,
                     artist_file, copyright_file);
                 INSERT INTO kepek_keresesi_fts
                     (rowid, nev, caption_ini, keywords_ini, caption_iptc, keywords_iptc,
                      artist_file, copyright_file)
                     SELECT id, nev_keres, caption_ini, keywords_ini,
                            caption_iptc, keywords_iptc, artist_file, copyright_file
                     FROM kepek;",
            )?;
            tx.pragma_update(None, "user_version", 12)?;
        }
        tx.commit()?;
    }
    if tarolt_verzio(kapcsolat)? == 12 {
        let tx = kapcsolat.transaction_with_behavior(rusqlite::TransactionBehavior::Immediate)?;
        if tarolt_verzio(&tx)? == 12 {
            tx.execute_batch(MEGORZO_TABLAK)?;
            tx.pragma_update(None, "user_version", 13)?;
        }
        tx.commit()?;
    }
    Ok(())
}

pub(super) fn schema_allapot(kapcsolat: &Connection) -> Result<SchemaAllapot, rusqlite::Error> {
    let verzio = tarolt_verzio(kapcsolat)?;
    if verzio > SHEMA_VERZIO {
        return Ok(SchemaAllapot::Jovobeli(verzio));
    }
    if verzio == 0 {
        let tablakszam = kapcsolat.query_row(
            "SELECT COUNT(*) FROM sqlite_master \
             WHERE type = 'table' AND name NOT LIKE 'sqlite_%'",
            [],
            |sor| sor.get::<_, i64>(0),
        )?;
        return Ok(if tablakszam == 0 {
            SchemaAllapot::Ures
        } else {
            SchemaAllapot::Ismeretlen
        });
    }
    if verzio != SHEMA_VERZIO {
        return Ok(SchemaAllapot::Ismeretlen);
    }

    let albumdatum_ervenyes = tabla_oszlopok(kapcsolat, "album_timeline_dates")?
        == vec![
            ("token".to_string(), "TEXT".to_string(), true, 1),
            ("date".to_string(), "TEXT".to_string(), true, 0),
        ];
    if !albumdatum_ervenyes {
        return Ok(SchemaAllapot::Ismeretlen);
    }
    Ok(if szerkezet_ervenyes(kapcsolat)? {
        SchemaAllapot::Ervenyes
    } else {
        SchemaAllapot::Ismeretlen
    })
}

/// A v9 index tábláinak, kulcsainak és indexeinek ellenőrzése.
fn szerkezet_ervenyes(kapcsolat: &Connection) -> Result<bool, rusqlite::Error> {
    let mappak = tabla_oszlopok(kapcsolat, "mappak")?;
    let kepek = tabla_oszlopok(kapcsolat, "kepek")?;
    let mappak_ervenyes = mappak
        == vec![
            ("ut".to_string(), "BLOB".to_string(), true, 1),
            ("nev".to_string(), "TEXT".to_string(), true, 0),
            ("datum".to_string(), "TEXT".to_string(), false, 0),
            ("has_ini".to_string(), "INTEGER".to_string(), true, 0),
            ("hidden".to_string(), "INTEGER".to_string(), true, 0),
            ("unread".to_string(), "INTEGER".to_string(), true, 0),
        ];
    let kepek_ervenyes = kepek
        == vec![
            ("id".to_string(), "INTEGER".to_string(), true, 1),
            ("ut".to_string(), "BLOB".to_string(), true, 0),
            ("mappa".to_string(), "BLOB".to_string(), true, 0),
            ("nev_keres".to_string(), "TEXT".to_string(), true, 0),
            ("kind".to_string(), "TEXT".to_string(), true, 0),
            ("meret".to_string(), "INTEGER".to_string(), true, 0),
            ("mtime_ns".to_string(), "INTEGER".to_string(), true, 0),
            ("star".to_string(), "INTEGER".to_string(), true, 0),
            ("hidden".to_string(), "INTEGER".to_string(), true, 0),
            ("caption_ini".to_string(), "TEXT".to_string(), false, 0),
            ("keywords_ini".to_string(), "TEXT".to_string(), false, 0),
            ("rotate_steps".to_string(), "INTEGER".to_string(), true, 0),
            ("flip_flags".to_string(), "INTEGER".to_string(), true, 0),
            ("filters".to_string(), "TEXT".to_string(), false, 0),
            ("taken_at".to_string(), "TEXT".to_string(), false, 0),
            (
                "taken_at_override".to_string(),
                "TEXT".to_string(),
                false,
                0,
            ),
            ("orientation".to_string(), "INTEGER".to_string(), true, 0),
            ("width".to_string(), "INTEGER".to_string(), false, 0),
            ("height".to_string(), "INTEGER".to_string(), false, 0),
            ("geotag_ini".to_string(), "TEXT".to_string(), false, 0),
            ("exif_lat".to_string(), "REAL".to_string(), false, 0),
            ("exif_lon".to_string(), "REAL".to_string(), false, 0),
            (
                "first_seen_mtime_ns".to_string(),
                "INTEGER".to_string(),
                false,
                0,
            ),
            ("caption_iptc".to_string(), "TEXT".to_string(), false, 0),
            ("keywords_iptc".to_string(), "TEXT".to_string(), false, 0),
            ("artist_file".to_string(), "TEXT".to_string(), false, 0),
            ("copyright_file".to_string(), "TEXT".to_string(), false, 0),
            (
                "exif_words_pending".to_string(),
                "INTEGER".to_string(),
                true,
                0,
            ),
        ];
    let helyi_ures_albumok_ervenyes = tabla_oszlopok(kapcsolat, "local_empty_albums")?
        == vec![
            ("token".to_string(), "TEXT".to_string(), false, 1),
            ("folder_path".to_string(), "TEXT".to_string(), true, 0),
            ("name".to_string(), "TEXT".to_string(), false, 0),
            ("date".to_string(), "TEXT".to_string(), false, 0),
            ("location".to_string(), "TEXT".to_string(), false, 0),
            ("description".to_string(), "TEXT".to_string(), false, 0),
            ("use_music".to_string(), "INTEGER".to_string(), true, 0),
            ("music_file".to_string(), "TEXT".to_string(), true, 0),
        ];
    let megorzo_tablak_ervenyesek = tabla_oszlopok(kapcsolat, "mappa_fejlecek")?
        == vec![
            ("ut".to_string(), "BLOB".to_string(), true, 1),
            ("leiras".to_string(), "TEXT".to_string(), false, 0),
            ("kategoria".to_string(), "TEXT".to_string(), false, 0),
        ]
        && tabla_oszlopok(kapcsolat, "kep_albumsorrend")?
            == vec![
                ("ut".to_string(), "BLOB".to_string(), true, 1),
                ("albumorder".to_string(), "TEXT".to_string(), true, 0),
            ];
    let idegen_kulcs_ervenyes = idegen_kulcs_ervenyes(kapcsolat)?;
    let mappa_index_ervenyes = mappa_index_ervenyes(kapcsolat)?;
    let keresesi_fts_ervenyes = kapcsolat
        .query_row(
            "SELECT lower(sql) LIKE '%using fts5%' FROM sqlite_master \
             WHERE type = 'table' AND name = ?1",
            ["kepek_keresesi_fts"],
            |sor| sor.get::<_, bool>(0),
        )
        .unwrap_or(false)
        && kapcsolat
            .prepare(
                "SELECT rowid, nev, caption_ini, keywords_ini, caption_iptc, \
                 keywords_iptc, artist_file, copyright_file \
                 FROM kepek_keresesi_fts LIMIT 0",
            )
            .is_ok()
        && kapcsolat
            .prepare("SELECT token, nev FROM albumok_kereses LIMIT 0")
            .is_ok()
        && kapcsolat
            .prepare("SELECT ut, token FROM kep_albumok LIMIT 0")
            .is_ok();
    Ok(mappak_ervenyes
        && kepek_ervenyes
        && helyi_ures_albumok_ervenyes
        && megorzo_tablak_ervenyesek
        && idegen_kulcs_ervenyes
        && mappa_index_ervenyes
        && keresesi_fts_ervenyes
        && crate::arc::sema_ervenyes(kapcsolat)?)
}

pub(super) fn sqlite_szerint_serult(hiba: &rusqlite::Error) -> bool {
    matches!(
        hiba,
        rusqlite::Error::SqliteFailure(sqlite, _)
            if matches!(
                sqlite.code,
                rusqlite::ErrorCode::DatabaseCorrupt | rusqlite::ErrorCode::NotADatabase
            )
    )
}

fn tabla_oszlopok(
    kapcsolat: &Connection,
    tabla: &str,
) -> Result<Vec<(String, String, bool, i64)>, rusqlite::Error> {
    let mut statement = kapcsolat.prepare(&format!("PRAGMA table_info({tabla})"))?;
    let oszlopok = statement
        .query_map([], |sor| {
            Ok((
                sor.get::<_, String>(1)?,
                sor.get::<_, String>(2)?,
                sor.get::<_, i64>(3)? != 0,
                sor.get::<_, i64>(5)?,
            ))
        })?
        .collect();
    oszlopok
}

fn idegen_kulcs_ervenyes(kapcsolat: &Connection) -> Result<bool, rusqlite::Error> {
    let mut statement = kapcsolat.prepare("PRAGMA foreign_key_list(kepek)")?;
    let kulcsok = statement
        .query_map([], |sor| {
            Ok((
                sor.get::<_, i64>(0)?,
                sor.get::<_, i64>(1)?,
                sor.get::<_, String>(2)?,
                sor.get::<_, String>(3)?,
                sor.get::<_, String>(4)?,
                sor.get::<_, String>(5)?,
                sor.get::<_, String>(6)?,
                sor.get::<_, String>(7)?,
            ))
        })?
        .collect::<Result<Vec<_>, _>>()?;
    Ok(kulcsok
        == vec![(
            0,
            0,
            "mappak".to_string(),
            "mappa".to_string(),
            "ut".to_string(),
            "NO ACTION".to_string(),
            "CASCADE".to_string(),
            "NONE".to_string(),
        )])
}

fn mappa_index_ervenyes(kapcsolat: &Connection) -> Result<bool, rusqlite::Error> {
    let mut lista = kapcsolat.prepare("PRAGMA index_list(kepek)")?;
    let indexek = lista
        .query_map([], |sor| {
            Ok((
                sor.get::<_, String>(1)?,
                sor.get::<_, i64>(2)?,
                sor.get::<_, String>(3)?,
                sor.get::<_, i64>(4)?,
            ))
        })?
        .collect::<Result<Vec<_>, _>>()?;
    if !indexek.iter().any(|(nev, egyedi, eredet, reszleges)| {
        nev == "kepek_mappa" && *egyedi == 0 && eredet == "c" && *reszleges == 0
    }) {
        return Ok(false);
    }

    let mut adatok = kapcsolat.prepare("PRAGMA index_info(kepek_mappa)")?;
    let oszlopok = adatok
        .query_map([], |sor| {
            Ok((
                sor.get::<_, i64>(0)?,
                sor.get::<_, i64>(1)?,
                sor.get::<_, String>(2)?,
            ))
        })?
        .collect::<Result<Vec<_>, _>>()?;
    Ok(oszlopok == vec![(0, 2, "mappa".to_string())])
}

pub(super) fn schema_letrehoz(kapcsolat: &mut Connection) -> Result<(), crate::Hiba> {
    let elozo = kapcsolat
        .query_row("PRAGMA application_id", [], |sor| sor.get::<_, i64>(0))
        .map_err(schema_letrehozasi_hiba)?;
    schema_letrehoz_belso(
        kapcsolat,
        &format!(
            "{ALBUMDATUM_TABLA}
         CREATE TABLE mappak (
            ut BLOB PRIMARY KEY NOT NULL,
            nev TEXT NOT NULL,
            datum TEXT,
            has_ini INTEGER NOT NULL DEFAULT 0,
            hidden INTEGER NOT NULL DEFAULT 0,
            unread INTEGER NOT NULL DEFAULT 0
         );
         CREATE TABLE kepek (
            id INTEGER PRIMARY KEY NOT NULL,
            ut BLOB NOT NULL UNIQUE,
            mappa BLOB NOT NULL REFERENCES mappak(ut) ON DELETE CASCADE,
            nev_keres TEXT NOT NULL,
            kind TEXT NOT NULL,
            meret INTEGER NOT NULL,
            mtime_ns INTEGER NOT NULL,
            star INTEGER NOT NULL DEFAULT 0,
            hidden INTEGER NOT NULL DEFAULT 0,
            caption_ini TEXT,
            keywords_ini TEXT,
            rotate_steps INTEGER NOT NULL DEFAULT 0,
            flip_flags INTEGER NOT NULL DEFAULT 0,
            filters TEXT,
            taken_at TEXT,
            taken_at_override TEXT,
            orientation INTEGER NOT NULL DEFAULT 1,
            width INTEGER,
            height INTEGER,
            geotag_ini TEXT,
            exif_lat REAL,
            exif_lon REAL,
            first_seen_mtime_ns INTEGER,
            caption_iptc TEXT,
            keywords_iptc TEXT,
            artist_file TEXT,
            copyright_file TEXT,
            exif_words_pending INTEGER NOT NULL DEFAULT 0
         );
         {HELYI_URES_ALBUMOK_TABLA}
         {MEGORZO_TABLAK}
         {SZIN_TABLA}
         CREATE INDEX kepek_mappa ON kepek(mappa);
         CREATE VIRTUAL TABLE kepek_keresesi_fts USING fts5(
            nev, caption_ini, keywords_ini, caption_iptc, keywords_iptc,
            artist_file, copyright_file);
         {ALBUMKERESO_TABLAK}
         {ARC_TABLAK}
         PRAGMA user_version = {SHEMA_VERZIO};"
        ),
        uj_alkalmazas_azonosito(elozo),
    )
}

fn schema_letrehoz_belso(
    kapcsolat: &mut Connection,
    sql: &str,
    alkalmazas_azonosito: i64,
) -> Result<(), crate::Hiba> {
    let tx = kapcsolat
        .transaction_with_behavior(rusqlite::TransactionBehavior::Immediate)
        .map_err(schema_letrehozasi_hiba)?;
    tx.execute_batch(sql).map_err(schema_letrehozasi_hiba)?;
    tx.pragma_update(None, "application_id", alkalmazas_azonosito)
        .map_err(schema_letrehozasi_hiba)?;
    tx.commit().map_err(schema_letrehozasi_hiba)
}

fn uj_alkalmazas_azonosito(elozo: i64) -> i64 {
    loop {
        let ido = match SystemTime::now().duration_since(UNIX_EPOCH) {
            Ok(ido) => ido.as_nanos() as u64,
            Err(_) => 0,
        };
        let sorszam = KOVETKEZO_AZONOSITO.fetch_add(1, Ordering::Relaxed);
        let azonosito = (ido ^ ((std::process::id() as u64) << 16) ^ sorszam) & 0x7fff_ffff;
        if azonosito != 0 && azonosito as i64 != elozo {
            return azonosito as i64;
        }
    }
}

fn schema_letrehozasi_hiba(hiba: rusqlite::Error) -> crate::Hiba {
    crate::Hiba::Megnyitas(format!("az új index sémája nem hozható létre: {hiba}"))
}

/// Üres vagy hiányzó fájl érvényes; különben az SQLite fejlécének kell állnia az elején. A
/// könyvtárnak nincs fejléce: a hibát a megnyitás adja, az SQLite saját szövegével.
pub(super) fn sqlite_fejlece_ervenyes(fajl: &Path) -> Result<bool, Hiba> {
    let meta = match std::fs::metadata(fajl) {
        Ok(meta) => meta,
        Err(hiba) if hiba.kind() == std::io::ErrorKind::NotFound => return Ok(true),
        Err(hiba) => return Err(Hiba::Megnyitas(hiba.to_string())),
    };
    if meta.len() == 0 || meta.is_dir() {
        return Ok(true);
    }
    let mut fajl = std::fs::File::open(fajl).map_err(|hiba| Hiba::Megnyitas(hiba.to_string()))?;
    let mut fejlec = [0_u8; 16];
    match fajl.read_exact(&mut fejlec) {
        Ok(()) => Ok(&fejlec == b"SQLite format 3\0"),
        Err(hiba) if hiba.kind() == std::io::ErrorKind::UnexpectedEof => Ok(false),
        Err(hiba) => Err(Hiba::Megnyitas(hiba.to_string())),
    }
}

#[cfg(test)]
mod tesztek {
    use super::{
        schema_allapot, schema_letrehoz, schema_letrehoz_belso, schema_migral, SchemaAllapot,
    };

    /// A friss és a 12-esről migrált index is érvényes marad: ha a szerkezetellenőrző nem a
    /// tényleges 13-as sémát várja (#1021), minden újranyitás félreteszi az indexet.
    #[test]
    fn a_tizenharmas_index_ujranyitaskor_ervenyes() -> Result<(), String> {
        let ervenyes = |kapcsolat: &rusqlite::Connection| -> Result<bool, String> {
            let allapot = schema_allapot(kapcsolat).map_err(|hiba| hiba.to_string())?;
            Ok(matches!(allapot, SchemaAllapot::Ervenyes))
        };
        let mut kapcsolat =
            rusqlite::Connection::open_in_memory().map_err(|hiba| hiba.to_string())?;
        schema_letrehoz(&mut kapcsolat).map_err(|hiba| hiba.to_string())?;
        assert!(ervenyes(&kapcsolat)?, "a friss index nem érvényes");

        kapcsolat
            .execute_batch(
                "DROP TABLE mappa_fejlecek;
                 DROP TABLE kep_albumsorrend;
                 PRAGMA user_version = 12;",
            )
            .map_err(|hiba| hiba.to_string())?;
        schema_migral(&mut kapcsolat).map_err(|hiba| hiba.to_string())?;
        assert!(
            ervenyes(&kapcsolat)?,
            "a 12-esről migrált index nem érvényes"
        );
        Ok(())
    }

    #[test]
    fn az_uj_schema_hibauzenete_tartalmazza_az_sqlite_okat() -> Result<(), String> {
        let mut kapcsolat =
            rusqlite::Connection::open_in_memory().map_err(|hiba| hiba.to_string())?;
        let hiba = match schema_letrehoz_belso(&mut kapcsolat, "HIBÁS SQL", 1) {
            Ok(()) => return Err("a szándékosan hibás SQL lefutott".to_string()),
            Err(hiba) => hiba,
        };
        let szoveg = hiba.to_string();

        assert!(szoveg.contains("az új index sémája nem hozható létre"));
        assert!(szoveg.contains("syntax error"));
        Ok(())
    }

    #[test]
    fn a_tizes_index_migracioja_feltolti_az_albumkeresest() -> Result<(), String> {
        let mappa =
            std::env::temp_dir().join(format!("picarust-1024-migracio-{}", std::process::id()));
        // az albumot a később olvasott mappa definiálja, a "nincs" albumot egyik sem
        let (elso, masodik) = (mappa.join("1"), mappa.join("2"));
        for (hova, szoveg) in [
            (&elso, "[a.jpg]\ncaption=Parti séta\nalbums=nyar,nincs\n"),
            (&masodik, "[.album:nyar]\nname=Nyári emlék\ntoken=nyar\n"),
        ] {
            std::fs::create_dir_all(hova).map_err(|hiba| hiba.to_string())?;
            std::fs::write(hova.join(".picasa.ini"), szoveg).map_err(|hiba| hiba.to_string())?;
        }
        let mut kapcsolat =
            rusqlite::Connection::open_in_memory().map_err(|hiba| hiba.to_string())?;
        kapcsolat
            .execute_batch(
                "CREATE TABLE kepek (id INTEGER PRIMARY KEY, ut BLOB, mappa BLOB,
                     nev_keres TEXT, caption_ini TEXT, keywords_ini TEXT,
                     caption_iptc TEXT, keywords_iptc TEXT, kind TEXT);
                 CREATE VIRTUAL TABLE kepek_keresesi_fts USING fts5(nev);
                 PRAGMA user_version = 10;",
            )
            .map_err(|hiba| hiba.to_string())?;
        for (id, hova, nev, felirat) in [
            (1, &elso, "a.jpg", Some("Parti séta")),
            (2, &masodik, "b.jpg", None),
        ] {
            kapcsolat
                .execute(
                    "INSERT INTO kepek VALUES (?1, ?2, ?3, ?4, ?5, NULL, NULL, NULL, 'photo')",
                    rusqlite::params![
                        id,
                        crate::ut_bajtok(&hova.join(nev)),
                        crate::ut_bajtok(hova),
                        nev,
                        felirat
                    ],
                )
                .map_err(|hiba| hiba.to_string())?;
        }

        schema_migral(&mut kapcsolat).map_err(|hiba| hiba.to_string())?;

        let verzio: i64 = kapcsolat
            .query_row("PRAGMA user_version", [], |sor| sor.get(0))
            .map_err(|hiba| hiba.to_string())?;
        assert_eq!(verzio, 13);
        let nev: String = kapcsolat
            .query_row(
                "SELECT nev FROM albumok_kereses WHERE token = 'nyar'",
                [],
                |sor| sor.get(0),
            )
            .map_err(|hiba| hiba.to_string())?;
        assert_eq!(nev, "Nyári emlék");
        let tagok: i64 = kapcsolat
            .query_row("SELECT COUNT(*) FROM kep_albumok", [], |sor| sor.get(0))
            .map_err(|hiba| hiba.to_string())?;
        assert_eq!(tagok, 1);
        // a felirat is kereshető az első teljes frissítés előtt
        let talalat: i64 = kapcsolat
            .query_row(
                "SELECT rowid FROM kepek_keresesi_fts WHERE kepek_keresesi_fts MATCH 'caption_ini:parti'",
                [],
                |sor| sor.get(0),
            )
            .map_err(|hiba| hiba.to_string())?;
        assert_eq!(talalat, 1);
        let _ = std::fs::remove_dir_all(&mappa);
        Ok(())
    }
}
