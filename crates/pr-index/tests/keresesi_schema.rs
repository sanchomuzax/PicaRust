use std::fs;
use std::ops::Deref;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::{SystemTime, UNIX_EPOCH};

use pr_index::Index;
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
            "pr-index-{nev}-{}-{ido}-{sorszam}",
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

#[test]
fn hianyzo_keresesi_fts_tablat_azonos_verzioval_felretesz() -> Result<(), String> {
    let gy = TesztMappa::uj("hianyzo-keresesi-fts")?;
    let fajl = gy.join("index.sqlite");
    let album = gy.join("album");
    let mut index = Index::megnyit(&fajl).map_err(|hiba| hiba.to_string())?;
    index
        .frissit(&[mappa(&album, "album", &[("foto.jpg", 1, 1)])])
        .map_err(|hiba| hiba.to_string())?;
    drop(index);

    let kapcsolat = rusqlite::Connection::open(&fajl).map_err(|hiba| hiba.to_string())?;
    let verzio = kapcsolat
        .query_row("PRAGMA user_version", [], |sor| sor.get::<_, i64>(0))
        .map_err(|hiba| hiba.to_string())?;
    assert_eq!(verzio, pr_index::SHEMA_VERZIO);
    kapcsolat
        .execute_batch("DROP TABLE kepek_keresesi_fts")
        .map_err(|hiba| hiba.to_string())?;
    drop(kapcsolat);

    let uj_index = Index::megnyit(&fajl).map_err(|hiba| hiba.to_string())?;

    assert!(regi_ut(&fajl).is_file());
    assert!(uj_index
        .mappak()
        .map_err(|hiba| hiba.to_string())?
        .is_empty());
    Ok(())
}

#[test]
fn hibas_keresesi_fts_tablat_azonos_verzioval_felretesz() -> Result<(), String> {
    let gy = TesztMappa::uj("hibas-keresesi-fts")?;
    let fajl = gy.join("index.sqlite");
    let album = gy.join("album");
    let mut index = Index::megnyit(&fajl).map_err(|hiba| hiba.to_string())?;
    index
        .frissit(&[mappa(&album, "album", &[("foto.jpg", 1, 1)])])
        .map_err(|hiba| hiba.to_string())?;
    drop(index);

    let kapcsolat = rusqlite::Connection::open(&fajl).map_err(|hiba| hiba.to_string())?;
    kapcsolat
        .execute_batch(
            "DROP TABLE kepek_keresesi_fts;
             CREATE TABLE kepek_keresesi_fts (rowid INTEGER, nev TEXT);",
        )
        .map_err(|hiba| hiba.to_string())?;
    kapcsolat
        .pragma_update(None, "user_version", pr_index::SHEMA_VERZIO)
        .map_err(|hiba| hiba.to_string())?;
    drop(kapcsolat);

    let uj_index = Index::megnyit(&fajl).map_err(|hiba| hiba.to_string())?;

    assert!(regi_ut(&fajl).is_file());
    assert!(uj_index
        .mappak()
        .map_err(|hiba| hiba.to_string())?
        .is_empty());
    let kapcsolat = rusqlite::Connection::open(&fajl).map_err(|hiba| hiba.to_string())?;
    let sql = kapcsolat
        .query_row(
            "SELECT sql FROM sqlite_master WHERE name = 'kepek_keresesi_fts'",
            [],
            |sor| sor.get::<_, String>(0),
        )
        .map_err(|hiba| hiba.to_string())?;
    assert!(sql.to_ascii_lowercase().contains("using fts5"));
    Ok(())
}

#[test]
fn masodik_frissites_utan_a_kereses_a_torolt_es_atnevezett_kepet_is_koveti() -> Result<(), String> {
    let gy = TesztMappa::uj("masodik-frissites-kereses")?;
    let fajl = gy.join("index.sqlite");
    let album = gy.join("album");
    let mut index = Index::megnyit(&fajl).map_err(|hiba| hiba.to_string())?;
    index
        .frissit(&[mappa(
            &album,
            "album",
            &[
                ("torlendo-river.jpg", 1, 1),
                ("atnevezes-elott.jpg", 1, 1),
                ("marad-river.jpg", 1, 1),
            ],
        )])
        .map_err(|hiba| hiba.to_string())?;
    index
        .frissit(&[mappa(
            &album,
            "album",
            &[("atnevezett-stream.jpg", 1, 2), ("marad-river.jpg", 1, 1)],
        )])
        .map_err(|hiba| hiba.to_string())?;

    let river = index.keres("river").map_err(|hiba| hiba.to_string())?;
    let stream = index.keres("stream").map_err(|hiba| hiba.to_string())?;
    let old_name = index
        .keres("atnevezes-elott")
        .map_err(|hiba| hiba.to_string())?;

    assert_eq!(river.len(), 1);
    assert!(river[0].ut.ends_with("marad-river.jpg"));
    assert_eq!(stream.len(), 1);
    assert!(stream[0].ut.ends_with("atnevezett-stream.jpg"));
    assert!(old_name.is_empty());
    Ok(())
}

#[test]
fn keres_vacuum_utan_is_a_kepek_azonositojahoz_illeszkedik() -> Result<(), String> {
    let gy = TesztMappa::uj("kereses-vacuum")?;
    let fajl = gy.join("index.sqlite");
    let album = gy.join("album");
    let mut index = Index::megnyit(&fajl).map_err(|hiba| hiba.to_string())?;
    index
        .frissit(&[mappa(
            &album,
            "album",
            &[
                ("alpha.jpg", 1, 1),
                ("vacuum-target.jpg", 1, 1),
                ("zulu.jpg", 1, 1),
            ],
        )])
        .map_err(|hiba| hiba.to_string())?;
    drop(index);

    let kapcsolat = rusqlite::Connection::open(&fajl).map_err(|hiba| hiba.to_string())?;
    let regi_azonosito = kapcsolat
        .query_row(
            "SELECT id FROM kepek WHERE nev_keres = 'vacuum-target.jpg'",
            [],
            |sor| sor.get::<_, i64>(0),
        )
        .map_err(|hiba| hiba.to_string())?;
    kapcsolat
        .execute(
            "UPDATE kepek SET id = ?1 WHERE id = ?2",
            rusqlite::params![10_000_i64, regi_azonosito],
        )
        .map_err(|hiba| hiba.to_string())?;
    kapcsolat
        .execute(
            "UPDATE kepek_keresesi_fts SET rowid = ?1 WHERE rowid = ?2",
            rusqlite::params![10_000_i64, regi_azonosito],
        )
        .map_err(|hiba| hiba.to_string())?;
    kapcsolat
        .execute_batch("VACUUM")
        .map_err(|hiba| hiba.to_string())?;
    drop(kapcsolat);

    let index = Index::megnyit(&fajl).map_err(|hiba| hiba.to_string())?;
    let talalatok = index
        .keres("vacuum target")
        .map_err(|hiba| hiba.to_string())?;

    assert_eq!(talalatok.len(), 1);
    assert!(talalatok[0].ut.ends_with("vacuum-target.jpg"));
    Ok(())
}
