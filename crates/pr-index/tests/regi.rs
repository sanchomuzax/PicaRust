use std::fs::{self, OpenOptions};
use std::io::{Seek, SeekFrom, Write};
use std::ops::Deref;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{mpsc, Arc, Barrier};
use std::time::{SystemTime, UNIX_EPOCH};

use pr_index::{Hiba, Index, SHEMA_VERZIO};
use pr_scan::{Foto, Mappa};

static KOVETKEZO: AtomicU64 = AtomicU64::new(0);

struct TesztMappa(PathBuf);

impl TesztMappa {
    fn uj(nev: &str) -> Result<Self, String> {
        let munkafa = Path::new(env!("CARGO_MANIFEST_DIR"))
            .ancestors()
            .nth(2)
            .ok_or_else(|| "nem talalhato a munkafa gyokere".to_string())?;
        let ido = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map_err(|hiba| hiba.to_string())?
            .as_nanos();
        let sorszam = KOVETKEZO.fetch_add(1, Ordering::Relaxed);
        let ut = munkafa.join(".tmp").join(format!(
            "pr-index-regi-{nev}-{}-{ido}-{sorszam}",
            std::process::id()
        ));
        fs::create_dir_all(&ut).map_err(|hiba| hiba.to_string())?;
        Ok(Self(ut))
    }
}

impl Deref for TesztMappa {
    type Target = Path;

    fn deref(&self) -> &Self::Target {
        &self.0
    }
}

impl Drop for TesztMappa {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

fn mappa(ut: &Path, nev: &str, kepek: &[(&str, u64, i128)]) -> Mappa {
    Mappa {
        ut: ut.to_path_buf(),
        nev: nev.to_string(),
        fotok: kepek
            .iter()
            .map(|(nev, meret, mtime_ns)| Foto {
                ut: ut.join(nev),
                meret: *meret,
                mtime_ns: *mtime_ns,
            })
            .collect(),
    }
}

fn regi_ut(fajl: &Path) -> PathBuf {
    let mut regi = fajl.as_os_str().to_os_string();
    regi.push(".regi");
    PathBuf::from(regi)
}

fn ut_suffixel(ut: &Path, kiegeszito: &str) -> PathBuf {
    let mut nev = ut.as_os_str().to_os_string();
    nev.push(kiegeszito);
    PathBuf::from(nev)
}

fn kulso_javitas_zar(fajl: &Path) -> Result<rusqlite::Connection, String> {
    let zar_fajl = ut_suffixel(fajl, ".javitas-zar");
    let zar = rusqlite::Connection::open(zar_fajl).map_err(|hiba| hiba.to_string())?;
    zar.execute_batch("BEGIN IMMEDIATE")
        .map_err(|hiba| hiba.to_string())?;
    Ok(zar)
}

#[test]
fn ujabb_schemaverziot_nem_tesz_felre_es_megoriz() -> Result<(), String> {
    let gy = TesztMappa::uj("ujabb-verzio")?;
    let fajl = gy.join("index.sqlite");
    drop(Index::megnyit(&fajl).map_err(|hiba| hiba.to_string())?);
    let kapcsolat = rusqlite::Connection::open(&fajl).map_err(|hiba| hiba.to_string())?;
    kapcsolat
        .pragma_update(None, "user_version", 99_i64)
        .map_err(|hiba| hiba.to_string())?;
    drop(kapcsolat);

    let eredmeny = Index::megnyit(&fajl);

    assert!(matches!(eredmeny, Err(Hiba::Megnyitas(_))));
    assert!(fajl.is_file());
    assert!(!regi_ut(&fajl).exists());
    let kapcsolat = rusqlite::Connection::open(&fajl).map_err(|hiba| hiba.to_string())?;
    let verzio = kapcsolat
        .query_row("PRAGMA user_version", [], |sor| sor.get::<_, i64>(0))
        .map_err(|hiba| hiba.to_string())?;
    assert_eq!(verzio, 99);
    Ok(())
}

#[test]
fn kotelezo_extra_oszlopu_azonos_verzioju_schemat_felretesz() -> Result<(), String> {
    let gy = TesztMappa::uj("extra-not-null")?;
    let fajl = gy.join("index.sqlite");
    drop(Index::megnyit(&fajl).map_err(|hiba| hiba.to_string())?);
    let kapcsolat = rusqlite::Connection::open(&fajl).map_err(|hiba| hiba.to_string())?;
    kapcsolat
        .execute_batch("ALTER TABLE kepek ADD COLUMN kotelezo TEXT NOT NULL DEFAULT '';")
        .map_err(|hiba| hiba.to_string())?;
    drop(kapcsolat);

    let index = Index::megnyit(&fajl).map_err(|hiba| hiba.to_string())?;

    assert!(regi_ut(&fajl).is_file());
    assert!(index.mappak().map_err(|hiba| hiba.to_string())?.is_empty());
    Ok(())
}

#[test]
fn a_regi_v2_szoveges_meret_es_ido_oszlopu_schemat_ujraepiti() -> Result<(), String> {
    let gy = TesztMappa::uj("regi-v2-szoveges-meret")?;
    let fajl = gy.join("index.sqlite");
    let kapcsolat = rusqlite::Connection::open(&fajl).map_err(|hiba| hiba.to_string())?;
    kapcsolat
        .execute_batch(
            "CREATE TABLE mappak (ut BLOB PRIMARY KEY NOT NULL, nev TEXT NOT NULL);
             CREATE TABLE kepek (
                 id INTEGER PRIMARY KEY NOT NULL,
                 ut BLOB NOT NULL UNIQUE,
                 mappa BLOB NOT NULL REFERENCES mappak(ut) ON DELETE CASCADE,
                 nev_keres TEXT NOT NULL,
                 kind TEXT NOT NULL,
                 meret TEXT NOT NULL,
                 mtime_ns TEXT NOT NULL,
                 star INTEGER NOT NULL DEFAULT 0,
                 hidden INTEGER NOT NULL DEFAULT 0,
                 caption_ini TEXT,
                 keywords_ini TEXT,
                 rotate_steps INTEGER NOT NULL DEFAULT 0,
                 flip_flags INTEGER NOT NULL DEFAULT 0,
                 filters TEXT,
                 taken_at TEXT,
                 orientation INTEGER NOT NULL DEFAULT 1,
                 width INTEGER,
                 height INTEGER,
                 geotag_ini TEXT,
                 exif_lat REAL,
                 exif_lon REAL
             );
             CREATE INDEX kepek_mappa ON kepek(mappa);
             CREATE VIRTUAL TABLE kepek_keresesi_fts USING fts5(nev);
             PRAGMA user_version = 2;",
        )
        .map_err(|hiba| hiba.to_string())?;
    drop(kapcsolat);

    let index = Index::megnyit(&fajl).map_err(|hiba| hiba.to_string())?;

    assert!(regi_ut(&fajl).is_file());
    assert!(index.mappak().map_err(|hiba| hiba.to_string())?.is_empty());
    let kapcsolat = rusqlite::Connection::open(fajl).map_err(|hiba| hiba.to_string())?;
    let mut statement = kapcsolat
        .prepare("PRAGMA table_info(kepek)")
        .map_err(|hiba| hiba.to_string())?;
    let tipusok = statement
        .query_map([], |sor| {
            Ok((sor.get::<_, String>(1)?, sor.get::<_, String>(2)?))
        })
        .map_err(|hiba| hiba.to_string())?
        .collect::<Result<Vec<_>, _>>()
        .map_err(|hiba| hiba.to_string())?;
    assert!(tipusok.contains(&("meret".to_string(), "INTEGER".to_string())));
    assert!(tipusok.contains(&("mtime_ns".to_string(), "INTEGER".to_string())));
    Ok(())
}

fn elozo_schema_sql(meret_tipus: &str, mtime_tipus: &str) -> String {
    let elozo_verzio = SHEMA_VERZIO - 1;
    format!(
        "CREATE TABLE mappak (
             ut BLOB PRIMARY KEY NOT NULL,
             nev TEXT NOT NULL,
             datum TEXT,
             has_ini INTEGER NOT NULL DEFAULT 0,
             hidden INTEGER NOT NULL DEFAULT 0
         );
         CREATE TABLE kepek (
             id INTEGER PRIMARY KEY NOT NULL,
             ut BLOB NOT NULL UNIQUE,
             mappa BLOB NOT NULL REFERENCES mappak(ut) ON DELETE CASCADE,
             nev_keres TEXT NOT NULL,
             kind TEXT NOT NULL,
             meret {meret_tipus} NOT NULL,
             mtime_ns {mtime_tipus} NOT NULL,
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
             first_seen_mtime_ns INTEGER
         );
         CREATE INDEX kepek_mappa ON kepek(mappa);
         CREATE VIRTUAL TABLE kepek_keresesi_fts USING fts5(nev);
         PRAGMA user_version = {elozo_verzio};"
    )
}

#[test]
fn aktualis_verzioju_szoveges_meret_es_ido_oszlopu_schemat_ujraepiti() -> Result<(), String> {
    let gy = TesztMappa::uj("regi-v4-szoveges-meret")?;
    let fajl = gy.join("index.sqlite");
    let kapcsolat = rusqlite::Connection::open(&fajl).map_err(|hiba| hiba.to_string())?;
    kapcsolat
        .execute_batch(&elozo_schema_sql("TEXT", "TEXT"))
        .map_err(|hiba| hiba.to_string())?;
    drop(kapcsolat);

    let index = Index::megnyit(&fajl).map_err(|hiba| hiba.to_string())?;

    assert!(regi_ut(&fajl).is_file());
    assert!(index.mappak().map_err(|hiba| hiba.to_string())?.is_empty());
    let kapcsolat = rusqlite::Connection::open(&fajl).map_err(|hiba| hiba.to_string())?;
    let mut statement = kapcsolat
        .prepare("PRAGMA table_info(kepek)")
        .map_err(|hiba| hiba.to_string())?;
    let tipusok = statement
        .query_map([], |sor| {
            Ok((sor.get::<_, String>(1)?, sor.get::<_, String>(2)?))
        })
        .map_err(|hiba| hiba.to_string())?
        .collect::<Result<Vec<_>, _>>()
        .map_err(|hiba| hiba.to_string())?;
    assert!(tipusok.contains(&("meret".to_string(), "INTEGER".to_string())));
    assert!(tipusok.contains(&("mtime_ns".to_string(), "INTEGER".to_string())));

    // Ugyanez az előző séma INTEGER meret/mtime_ns oszlopokkal nem vált ki újraépítést.
    let ep_fajl = gy.join("ep.sqlite");
    let ep_kapcsolat = rusqlite::Connection::open(&ep_fajl).map_err(|hiba| hiba.to_string())?;
    ep_kapcsolat
        .execute_batch(&elozo_schema_sql("INTEGER", "INTEGER"))
        .map_err(|hiba| hiba.to_string())?;
    drop(ep_kapcsolat);
    drop(Index::megnyit(&ep_fajl).map_err(|hiba| hiba.to_string())?);
    assert!(!regi_ut(&ep_fajl).exists());
    Ok(())
}

#[test]
fn negyedik_felretett_indexnel_csak_a_harom_legujabb_marad() -> Result<(), String> {
    let gy = TesztMappa::uj("regi-megtartas")?;
    let fajl = gy.join("index.sqlite");
    fs::write(regi_ut(&fajl), b"elso").map_err(|hiba| hiba.to_string())?;
    fs::write(ut_suffixel(&regi_ut(&fajl), ".1"), b"masodik").map_err(|hiba| hiba.to_string())?;
    fs::write(ut_suffixel(&regi_ut(&fajl), ".2"), b"harmadik").map_err(|hiba| hiba.to_string())?;
    fs::write(&fajl, b"negyedik").map_err(|hiba| hiba.to_string())?;

    drop(Index::megnyit(&fajl).map_err(|hiba| hiba.to_string())?);

    assert!(!regi_ut(&fajl).exists());
    assert_eq!(
        fs::read(ut_suffixel(&regi_ut(&fajl), ".1")).map_err(|hiba| hiba.to_string())?,
        b"masodik"
    );
    assert_eq!(
        fs::read(ut_suffixel(&regi_ut(&fajl), ".2")).map_err(|hiba| hiba.to_string())?,
        b"harmadik"
    );
    assert_eq!(
        fs::read(ut_suffixel(&regi_ut(&fajl), ".3")).map_err(|hiba| hiba.to_string())?,
        b"negyedik"
    );
    Ok(())
}

#[test]
fn ures_indexnel_hiba_utan_is_torli_a_tobbi_felretettet() -> Result<(), String> {
    let gy = TesztMappa::uj("regi-torlesi-hiba")?;
    let fajl = gy.join("index.sqlite");
    drop(rusqlite::Connection::open(&fajl).map_err(|hiba| hiba.to_string())?);
    fs::create_dir(regi_ut(&fajl)).map_err(|hiba| hiba.to_string())?;
    fs::create_dir(ut_suffixel(&regi_ut(&fajl), "-wal")).map_err(|hiba| hiba.to_string())?;
    fs::write(ut_suffixel(&regi_ut(&fajl), ".1"), b"masodik").map_err(|hiba| hiba.to_string())?;
    fs::write(ut_suffixel(&regi_ut(&fajl), ".2"), b"harmadik").map_err(|hiba| hiba.to_string())?;
    fs::write(ut_suffixel(&regi_ut(&fajl), ".3"), b"negyedik").map_err(|hiba| hiba.to_string())?;
    fs::write(ut_suffixel(&regi_ut(&fajl), ".4"), b"otodik").map_err(|hiba| hiba.to_string())?;

    let index = Index::megnyit(&fajl).map_err(|hiba| hiba.to_string())?;

    assert!(regi_ut(&fajl).is_dir());
    assert!(
        !ut_suffixel(&regi_ut(&fajl), ".1").exists(),
        "a második legrégebbi törlendő változatot el kell távolítani"
    );
    for sorszam in 2..=4 {
        assert!(
            ut_suffixel(&regi_ut(&fajl), &format!(".{sorszam}")).exists(),
            "a három legújabb félretett változatot meg kell tartani"
        );
    }
    assert!(index
        .figyelmeztetesek()
        .iter()
        .any(|szoveg| szoveg.contains("takarítása hibázott")
            && szoveg.contains("index.sqlite.regi-wal")));
    assert!(index.mappak().map_err(|hiba| hiba.to_string())?.is_empty());
    Ok(())
}

#[test]
fn sikertelen_regi_torlesek_mellett_is_megmarad_a_harom_legujabb() -> Result<(), String> {
    let gy = TesztMappa::uj("regi-torlesek-hibaznak")?;
    let fajl = gy.join("index.sqlite");
    drop(rusqlite::Connection::open(&fajl).map_err(|hiba| hiba.to_string())?);
    fs::create_dir(regi_ut(&fajl)).map_err(|hiba| hiba.to_string())?;
    fs::create_dir(ut_suffixel(&regi_ut(&fajl), ".1")).map_err(|hiba| hiba.to_string())?;
    for sorszam in 2..=4 {
        fs::write(
            ut_suffixel(&regi_ut(&fajl), &format!(".{sorszam}")),
            b"megtartando",
        )
        .map_err(|hiba| hiba.to_string())?;
    }

    let index = Index::megnyit(&fajl).map_err(|hiba| hiba.to_string())?;

    for sorszam in 2..=4 {
        assert!(
            ut_suffixel(&regi_ut(&fajl), &format!(".{sorszam}")).exists(),
            "a három legújabb változat egyike sem törlődhet takarítási hiba esetén"
        );
    }
    assert!(index
        .figyelmeztetesek()
        .iter()
        .any(|szoveg| szoveg.contains("takarítása hibázott")));
    Ok(())
}

#[test]
fn ujraepites_figyelmeztetesei_csak_az_uj_takaritasi_hibakat_tartalmazzak() -> Result<(), String> {
    let gy = TesztMappa::uj("ujraepites-figyelmeztetes")?;
    let fajl = gy.join("index.sqlite");
    drop(Index::megnyit(&fajl).map_err(|hiba| hiba.to_string())?);
    fs::create_dir(regi_ut(&fajl)).map_err(|hiba| hiba.to_string())?;
    fs::create_dir(ut_suffixel(&regi_ut(&fajl), "-wal")).map_err(|hiba| hiba.to_string())?;
    for sorszam in 1..=3 {
        fs::write(
            ut_suffixel(&regi_ut(&fajl), &format!(".{sorszam}")),
            b"regi index",
        )
        .map_err(|hiba| hiba.to_string())?;
    }

    let index = Index::megnyit(&fajl).map_err(|hiba| hiba.to_string())?;

    assert!(!index.figyelmeztetesek().is_empty());
    fs::remove_dir_all(regi_ut(&fajl)).map_err(|hiba| hiba.to_string())?;
    fs::remove_dir_all(ut_suffixel(&regi_ut(&fajl), "-wal")).map_err(|hiba| hiba.to_string())?;
    for sorszam in 1..=3 {
        fs::remove_file(ut_suffixel(&regi_ut(&fajl), &format!(".{sorszam}")))
            .map_err(|hiba| hiba.to_string())?;
    }
    fs::write(regi_ut(&fajl), b"regi index").map_err(|hiba| hiba.to_string())?;
    fs::create_dir(ut_suffixel(&regi_ut(&fajl), ".1")).map_err(|hiba| hiba.to_string())?;
    fs::write(ut_suffixel(&regi_ut(&fajl), ".2"), b"regi index")
        .map_err(|hiba| hiba.to_string())?;
    fs::write(ut_suffixel(&regi_ut(&fajl), ".3"), b"regi index")
        .map_err(|hiba| hiba.to_string())?;
    let uj_index = index.ujraepit().map_err(|hiba| hiba.to_string())?;

    assert!(uj_index
        .figyelmeztetesek()
        .iter()
        .any(|szoveg| szoveg.contains("index.sqlite.regi.1")));
    assert!(uj_index
        .figyelmeztetesek()
        .iter()
        .all(|szoveg| !szoveg.contains("index.sqlite.regi-wal")));
    assert!(uj_index
        .mappak()
        .map_err(|hiba| hiba.to_string())?
        .is_empty());
    Ok(())
}

#[test]
fn felretett_harmadik_valtozat_neve_regi_2() -> Result<(), String> {
    let gy = TesztMappa::uj("regi-sorszam")?;
    let fajl = gy.join("index.sqlite");
    fs::write(regi_ut(&fajl), b"elso").map_err(|hiba| hiba.to_string())?;
    fs::write(ut_suffixel(&regi_ut(&fajl), ".1"), b"masodik").map_err(|hiba| hiba.to_string())?;
    fs::write(&fajl, b"harmadik").map_err(|hiba| hiba.to_string())?;

    drop(Index::megnyit(&fajl).map_err(|hiba| hiba.to_string())?);

    assert_eq!(
        fs::read(ut_suffixel(&regi_ut(&fajl), ".2")).map_err(|hiba| hiba.to_string())?,
        b"harmadik"
    );
    Ok(())
}

#[test]
fn parhuzamos_serult_schema_megnyitas_nem_teszi_felre_az_uj_indexet() -> Result<(), String> {
    let gy = TesztMappa::uj("megnyitas-verseny")?;
    let fajl = gy.join("index.sqlite");
    let kapcsolat = rusqlite::Connection::open(&fajl).map_err(|hiba| hiba.to_string())?;
    kapcsolat
        .execute_batch("CREATE TABLE regi_szerkezet (ertek TEXT); PRAGMA user_version = 0;")
        .map_err(|hiba| hiba.to_string())?;
    drop(kapcsolat);

    let zar = kulso_javitas_zar(&fajl)?;
    let indulas = Arc::new(Barrier::new(9));
    let (indult_kuldo, indult_fogado) = mpsc::channel();
    let fajl = Arc::new(fajl);
    let munkasok = (0..8)
        .map(|_| {
            let indulas = Arc::clone(&indulas);
            let fajl = Arc::clone(&fajl);
            let indult_kuldo = indult_kuldo.clone();
            std::thread::spawn(move || -> Result<(), String> {
                indulas.wait();
                let _ = indult_kuldo.send(());
                let index = Index::megnyit(&fajl).map_err(|hiba| hiba.to_string())?;
                if !index.mappak().map_err(|hiba| hiba.to_string())?.is_empty() {
                    return Err("az új index nem üres".to_string());
                }
                Ok(())
            })
        })
        .collect::<Vec<_>>();

    indulas.wait();
    for _ in 0..8 {
        indult_fogado
            .recv()
            .map_err(|hiba| format!("nem indult el minden megnyitó: {hiba}"))?;
    }
    zar.execute_batch("ROLLBACK")
        .map_err(|hiba| hiba.to_string())?;

    for munkas in munkasok {
        munkas
            .join()
            .map_err(|_| "a megnyitó munkaszál összeomlott".to_string())??;
    }

    assert!(regi_ut(&fajl).is_file());
    assert!(!ut_suffixel(&regi_ut(&fajl), ".1").exists());
    let index = Index::megnyit(&fajl).map_err(|hiba| hiba.to_string())?;
    assert!(index.mappak().map_err(|hiba| hiba.to_string())?.is_empty());
    Ok(())
}

#[test]
fn parhuzamos_ujraepites_nem_teszi_felre_a_masik_uj_indexet() -> Result<(), String> {
    let gy = TesztMappa::uj("ujraepites-verseny")?;
    let fajl = gy.join("index.sqlite");
    let album = gy.join("album");
    let mut kezdeti = Index::megnyit(&fajl).map_err(|hiba| hiba.to_string())?;
    kezdeti
        .frissit(&[mappa(&album, "album", &[("foto.jpg", 1, 2)])])
        .map_err(|hiba| hiba.to_string())?;
    drop(kezdeti);
    let kapcsolat = rusqlite::Connection::open(&fajl).map_err(|hiba| hiba.to_string())?;
    let gyokerlap = kapcsolat
        .query_row(
            "SELECT rootpage FROM sqlite_master WHERE type = 'table' AND name = 'kepek'",
            [],
            |sor| sor.get::<_, i64>(0),
        )
        .map_err(|hiba| hiba.to_string())?;
    let lapmeret = kapcsolat
        .query_row("PRAGMA page_size", [], |sor| sor.get::<_, i64>(0))
        .map_err(|hiba| hiba.to_string())?;
    drop(kapcsolat);
    let egyik = Index::megnyit(&fajl).map_err(|hiba| hiba.to_string())?;
    let masik = Index::megnyit(&fajl).map_err(|hiba| hiba.to_string())?;
    let mut adatbazis = OpenOptions::new()
        .write(true)
        .open(&fajl)
        .map_err(|hiba| hiba.to_string())?;
    let eltolodas = u64::try_from(gyokerlap - 1)
        .map_err(|hiba| hiba.to_string())?
        .checked_mul(u64::try_from(lapmeret).map_err(|hiba| hiba.to_string())?)
        .ok_or_else(|| "a lapeltolás túl nagy".to_string())?;
    adatbazis
        .seek(SeekFrom::Start(eltolodas))
        .map_err(|hiba| hiba.to_string())?;
    adatbazis.write_all(&[0]).map_err(|hiba| hiba.to_string())?;
    drop(adatbazis);
    assert!(matches!(egyik.kepek(&album), Err(Hiba::Serult(_))));
    assert!(matches!(masik.kepek(&album), Err(Hiba::Serult(_))));

    let zar = kulso_javitas_zar(&fajl)?;
    let indulas = Arc::new(Barrier::new(3));
    let (indult_kuldo, indult_fogado) = mpsc::channel();
    let egyik_szal = std::thread::spawn({
        let indulas = Arc::clone(&indulas);
        let indult_kuldo = indult_kuldo.clone();
        move || {
            indulas.wait();
            let _ = indult_kuldo.send(());
            egyik.ujraepit().map_err(|hiba| hiba.to_string())
        }
    });
    let masik_szal = std::thread::spawn({
        let indulas = Arc::clone(&indulas);
        let indult_kuldo = indult_kuldo.clone();
        move || {
            indulas.wait();
            let _ = indult_kuldo.send(());
            masik.ujraepit().map_err(|hiba| hiba.to_string())
        }
    });
    indulas.wait();
    for _ in 0..2 {
        indult_fogado
            .recv()
            .map_err(|hiba| format!("nem indult el minden újraépítő: {hiba}"))?;
    }
    // Az átnevezési újrapróba kezeli, ha a Windows a párhuzamos kapcsolat miatt megosztási hibát ad.
    zar.execute_batch("ROLLBACK")
        .map_err(|hiba| hiba.to_string())?;
    let egyik = egyik_szal
        .join()
        .map_err(|_| "az első újraépítő szál összeomlott".to_string())??;
    let masik = masik_szal
        .join()
        .map_err(|_| "a második újraépítő szál összeomlott".to_string())??;

    assert!(regi_ut(&fajl).is_file());
    assert!(!ut_suffixel(&regi_ut(&fajl), ".1").exists());
    assert!(egyik.mappak().map_err(|hiba| hiba.to_string())?.is_empty());
    assert!(masik.mappak().map_err(|hiba| hiba.to_string())?.is_empty());
    Ok(())
}

#[test]
fn meret_i64_max_visszajon() -> Result<(), String> {
    let gy = TesztMappa::uj("meret-max")?;
    let fajl = gy.join("index.sqlite");
    let album = gy.join("album");
    let mut index = Index::megnyit(&fajl).map_err(|hiba| hiba.to_string())?;
    index
        .frissit(&[mappa(&album, "album", &[("foto.jpg", i64::MAX as u64, 1)])])
        .map_err(|hiba| hiba.to_string())?;

    let kepek = index.kepek(&album).map_err(|hiba| hiba.to_string())?;

    assert_eq!(kepek[0].meret, i64::MAX as u64);
    Ok(())
}

#[test]
fn azonos_utvonalnal_az_utolso_adat_ervenyes() -> Result<(), String> {
    let gy = TesztMappa::uj("dupla-utvonal")?;
    let fajl = gy.join("index.sqlite");
    let elso_mappa = gy.join("elso");
    let utolso_mappa = gy.join("utolso");
    let kozos_foto = gy.join("kozos.jpg");
    let bemenet = [
        Mappa {
            ut: elso_mappa.clone(),
            nev: "elso".to_string(),
            fotok: vec![Foto {
                ut: kozos_foto.clone(),
                meret: 3,
                mtime_ns: 4,
            }],
        },
        Mappa {
            ut: utolso_mappa.clone(),
            nev: "utolso".to_string(),
            fotok: vec![Foto {
                ut: kozos_foto.clone(),
                meret: 5,
                mtime_ns: 6,
            }],
        },
    ];
    let mut index = Index::megnyit(&fajl).map_err(|hiba| hiba.to_string())?;

    let eredmeny = index.frissit(&bemenet).map_err(|hiba| hiba.to_string())?;
    let kepek = index
        .kepek(&utolso_mappa)
        .map_err(|hiba| hiba.to_string())?;

    assert_eq!(eredmeny.kepek, 1);
    assert!(index
        .kepek(&elso_mappa)
        .map_err(|hiba| hiba.to_string())?
        .is_empty());
    assert_eq!(kepek.len(), 1);
    assert_eq!(kepek[0].ut, kozos_foto);
    assert_eq!((kepek[0].meret, kepek[0].mtime_ns), (5, 6));
    Ok(())
}

#[cfg(unix)]
#[test]
fn nem_utf8_utvonalat_veszteseg_nelkul_tarol() -> Result<(), String> {
    use std::os::unix::ffi::OsStringExt;

    let gy = TesztMappa::uj("nem-utf8-utvonal")?;
    let fajl = gy.join("index.sqlite");
    let album = gy.join(std::ffi::OsString::from_vec(vec![b'a', 0xff]));
    let foto = album.join(std::ffi::OsString::from_vec(vec![
        b'f', 0xfe, b'.', b'j', b'p', b'g',
    ]));
    let bemenet = [Mappa {
        ut: album.clone(),
        nev: "album".to_string(),
        fotok: vec![Foto {
            ut: foto.clone(),
            meret: 1,
            mtime_ns: 2,
        }],
    }];
    let mut index = Index::megnyit(&fajl).map_err(|hiba| hiba.to_string())?;
    index.frissit(&bemenet).map_err(|hiba| hiba.to_string())?;

    let kepek = index.kepek(&album).map_err(|hiba| hiba.to_string())?;

    assert_eq!(kepek.len(), 1);
    assert_eq!(kepek[0].ut, foto);
    Ok(())
}

#[cfg(windows)]
#[test]
fn parositatlan_helyettesitot_utvonalat_veszteseg_nelkul_tarol() -> Result<(), String> {
    use std::os::windows::ffi::OsStringExt;

    let gy = TesztMappa::uj("parositatlan-helyettesito")?;
    let fajl = gy.join("index.sqlite");
    let album = gy.join("album");
    let foto = album.join(std::ffi::OsString::from_wide(&[
        0xd800,
        b'.' as u16,
        b'j' as u16,
        b'p' as u16,
        b'g' as u16,
    ]));
    let bemenet = [Mappa {
        ut: album.clone(),
        nev: "album".to_string(),
        fotok: vec![Foto {
            ut: foto.clone(),
            meret: 1,
            mtime_ns: 2,
        }],
    }];
    let mut index = Index::megnyit(&fajl).map_err(|hiba| hiba.to_string())?;
    index.frissit(&bemenet).map_err(|hiba| hiba.to_string())?;

    let kepek = index.kepek(&album).map_err(|hiba| hiba.to_string())?;

    assert_eq!(kepek.len(), 1);
    assert_eq!(kepek[0].ut, foto);
    Ok(())
}

#[cfg(windows)]
#[test]
fn paratlan_hosszu_tarolt_utvonal_schema_hibat_ad() -> Result<(), String> {
    let gy = TesztMappa::uj("paratlan-utvonal")?;
    let fajl = gy.join("index.sqlite");
    let album = gy.join("album");
    let mut index = Index::megnyit(&fajl).map_err(|hiba| hiba.to_string())?;
    index
        .frissit(&[mappa(&album, "album", &[("foto.jpg", 1, 2)])])
        .map_err(|hiba| hiba.to_string())?;
    let kapcsolat = rusqlite::Connection::open(&fajl).map_err(|hiba| hiba.to_string())?;
    use std::os::windows::ffi::OsStrExt;
    let mappa_bajtok = album
        .as_os_str()
        .encode_wide()
        .flat_map(u16::to_le_bytes)
        .collect::<Vec<_>>();
    kapcsolat
        .execute(
            "INSERT INTO kepek (ut, mappa, nev_keres, kind, meret, mtime_ns) VALUES (?1, ?2, 'rossz', 'photo', '1', '2')",
            rusqlite::params![vec![0x61_u8], mappa_bajtok],
        )
        .map_err(|hiba| hiba.to_string())?;
    drop(kapcsolat);

    assert!(matches!(index.kepek(&album), Err(Hiba::Schema(_))));
    Ok(())
}
