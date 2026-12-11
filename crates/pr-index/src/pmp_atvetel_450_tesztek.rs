use std::cell::Cell;
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::Duration;

use rusqlite::{params, Connection};

use super::videodatumokat_beir_kulccsal;
use crate::pmp_utvonal_kulcs::path_key;
#[cfg(unix)]
use crate::pmp_utvonal_kulcs::{halozati_mountok, path_key_with, Halozat};

static KOVETKEZO: AtomicU64 = AtomicU64::new(0);

struct TesztMappa(PathBuf);

impl Drop for TesztMappa {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

fn mappa() -> Result<TesztMappa, String> {
    let gyoker = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .ancestors()
        .nth(2)
        .ok_or_else(|| "nem talalhato a munkafa gyokere".to_string())?
        .join(".tmp");
    fs::create_dir_all(&gyoker).map_err(|hiba| hiba.to_string())?;
    let sorszam = KOVETKEZO.fetch_add(1, Ordering::Relaxed);
    let cel = gyoker.join(format!("pmp-450-video-{}-{sorszam}", std::process::id()));
    fs::create_dir(&cel).map_err(|hiba| hiba.to_string())?;
    Ok(TesztMappa(cel))
}

/// Egy mappa egy videóval az indexben; a visszaadott kapcsolat a séma gazdájáé.
fn index_egy_videoval(index_fajl: &Path, tarolt_mappa: &Path) -> Result<crate::Index, String> {
    let index = crate::Index::megnyit(index_fajl).map_err(|hiba| hiba.to_string())?;
    index
        .kapcsolat
        .execute(
            "INSERT INTO mappak (ut, nev) VALUES (?1, 'm')",
            [crate::ut_bajtok(tarolt_mappa)],
        )
        .map_err(|hiba| hiba.to_string())?;
    index
        .kapcsolat
        .execute(
            "INSERT INTO kepek (ut, mappa, nev_keres, kind, meret, mtime_ns) \
             VALUES (?1, ?2, 'v.mp4', 'video', 1, 1)",
            params![
                crate::ut_bajtok(&tarolt_mappa.join("v.mp4")),
                crate::ut_bajtok(tarolt_mappa)
            ],
        )
        .map_err(|hiba| hiba.to_string())?;
    Ok(index)
}

#[test]
fn pmp_450_a_mappakulcsok_szamitasa_alatt_nincs_adatbazis_zar() -> Result<(), String> {
    let mappa = mappa()?;
    let index_fajl = mappa.0.join("index.sqlite");
    let tarolt = mappa.0.join("kepek");
    fs::create_dir(&tarolt).map_err(|hiba| hiba.to_string())?;
    let mut index = index_egy_videoval(&index_fajl, &tarolt)?;
    // a más betűzésű út miatt a pontos egyezés nem talál, a kulcstábla felépül
    let alias = tarolt.join("..").join("kepek").join("v.mp4");
    let tetelek = [(alias, "2020-01-02T03:04:05".to_string())];
    let masik = Connection::open(&index_fajl).map_err(|hiba| hiba.to_string())?;
    masik
        .busy_timeout(Duration::ZERO)
        .map_err(|hiba| hiba.to_string())?;
    let hivasok = Cell::new(0_u32);
    let zarolt = Cell::new(false);

    let beirt = videodatumokat_beir_kulccsal(&mut index.kapcsolat, &tetelek, |ut| {
        hivasok.set(hivasok.get() + 1);
        if masik.execute_batch("BEGIN EXCLUSIVE; ROLLBACK").is_err() {
            zarolt.set(true);
        }
        path_key(ut)
    })
    .map_err(|hiba| hiba.to_string())?;

    assert_eq!(beirt, 1);
    assert!(hivasok.get() > 0);
    assert!(!zarolt.get(), "a kulcsképzés adatbázis-zár alatt futott");
    Ok(())
}

/// A hálózati felismerés a valódi hívási úton: mount-tábla, `halozati_ut_e`, kulcsképzés, majd
/// az index írása. A hálózati mappa kulcsa szövegesen, feloldás nélkül egyezik.
#[cfg(unix)]
#[test]
fn pmp_450_a_halozati_mappa_datuma_feloldas_nelkul_kerul_az_indexbe() -> Result<(), String> {
    let mappa = mappa()?;
    let index_fajl = mappa.0.join("index.sqlite");
    let tarolt = PathBuf::from("/mnt/pmp450/kepek");
    let mut index = index_egy_videoval(&index_fajl, &tarolt)?;
    let alias = PathBuf::from("/mnt/pmp450/masik/../kepek/v.mp4");
    let tetelek = [(alias, "2020-01-02T03:04:05".to_string())];
    let mountok = halozati_mountok("szerver:/export /mnt/pmp450 nfs4 rw 0 0\n");
    let halozat = Halozat {
        mountok: &mountok,
        tavoli_meghajtok: None,
    };
    let feloldasok = Cell::new(0_u32);

    let beirt = videodatumokat_beir_kulccsal(&mut index.kapcsolat, &tetelek, |ut| {
        path_key_with(ut, false, &halozat, |bemenet| {
            feloldasok.set(feloldasok.get() + 1);
            Path::canonicalize(bemenet)
        })
    })
    .map_err(|hiba| hiba.to_string())?;

    assert_eq!(beirt, 1);
    assert_eq!(feloldasok.get(), 0);
    Ok(())
}

/// Két nem UTF-8 nevű mappa közül a videódátum a ténylegesen hivatkozottba kerül.
#[cfg(unix)]
#[test]
fn pmp_450_a_datum_a_helyes_nem_utf8_mappaba_kerul() -> Result<(), String> {
    use std::ffi::OsStr;
    use std::os::unix::ffi::OsStrExt;

    let mappa = mappa()?;
    let index_fajl = mappa.0.join("index.sqlite");
    let elso = mappa.0.join(OsStr::from_bytes(b"kep-\xfe"));
    let masodik = mappa.0.join(OsStr::from_bytes(b"kep-\xff"));
    for ut in [&elso, &masodik] {
        fs::create_dir(ut).map_err(|hiba| hiba.to_string())?;
    }
    let mut index = index_egy_videoval(&index_fajl, &elso)?;
    index
        .kapcsolat
        .execute(
            "INSERT INTO mappak (ut, nev) VALUES (?1, 'm')",
            [crate::ut_bajtok(&masodik)],
        )
        .map_err(|hiba| hiba.to_string())?;
    index
        .kapcsolat
        .execute(
            "INSERT INTO kepek (ut, mappa, nev_keres, kind, meret, mtime_ns) \
             VALUES (?1, ?2, 'v.mp4', 'video', 1, 1)",
            params![
                crate::ut_bajtok(&masodik.join("v.mp4")),
                crate::ut_bajtok(&masodik)
            ],
        )
        .map_err(|hiba| hiba.to_string())?;
    let alias_mappa = mappa.0.join("alias");
    std::os::unix::fs::symlink(&masodik, &alias_mappa).map_err(|hiba| hiba.to_string())?;
    let tetelek = [(alias_mappa.join("v.mp4"), "2020-01-02T03:04:05".to_string())];

    let beirt = videodatumokat_beir_kulccsal(&mut index.kapcsolat, &tetelek, path_key)
        .map_err(|hiba| hiba.to_string())?;

    assert_eq!(beirt, 1);
    let datum: Option<String> = index
        .kapcsolat
        .query_row(
            "SELECT taken_at_override FROM kepek WHERE ut = ?1",
            [crate::ut_bajtok(&masodik.join("v.mp4"))],
            |sor| sor.get(0),
        )
        .map_err(|hiba| hiba.to_string())?;
    assert_eq!(datum.as_deref(), Some("2020-01-02T03:04:05"));
    Ok(())
}
