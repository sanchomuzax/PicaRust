use std::fs;
use std::ops::Deref;
use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

use pr_scan::{Foto, Mappa};

use crate::Index;

struct TesztMappa(PathBuf);

impl TesztMappa {
    fn uj(nev: &str) -> Result<Self, String> {
        let munkafa = Path::new(env!("CARGO_MANIFEST_DIR"))
            .ancestors()
            .nth(2)
            .ok_or("nem található a munkafa gyökere")?;
        let ido = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map_err(|h| h.to_string())?
            .as_nanos();
        let ut = munkafa
            .join(".tmp")
            .join(format!("pr-index-{nev}-{}-{ido}", std::process::id()));
        fs::create_dir_all(&ut).map_err(|h| h.to_string())?;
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

#[test]
fn a_dhash_es_gyorskulcs_gyorstar_tarol_es_ertekvaltaskor_nullaz() -> Result<(), String> {
    let gy = TesztMappa::uj("dedup-cache")?;
    let mut index = Index::megnyit(&gy.join("index.sqlite")).map_err(|h| h.to_string())?;

    let k1 = (gy.join("a.jpg"), 1000_i128, 42_u64);
    let k2 = (gy.join("b.jpg"), 2000_i128, 99_u64);
    let nagy_dhash = u64::MAX - 7;
    let gyors = 0xdead_beef_cafe_babe_u64;

    index
        .dhashek_mentese(&[(k1.clone(), nagy_dhash), (k2.clone(), 123)])
        .map_err(|h| h.to_string())?;
    index
        .gyorskulcsok_mentese(&[(k1.clone(), gyors)])
        .map_err(|h| h.to_string())?;

    let dhashek = index
        .dhashek_betoltese(&[k1.clone(), k2.clone()])
        .map_err(|h| h.to_string())?;
    assert_eq!(dhashek.get(&k1.0), Some(&nagy_dhash));
    assert_eq!(dhashek.get(&k2.0), Some(&123));

    let kulcsok = index
        .gyorskulcsok_betoltese(&[k1.clone(), k2.clone()])
        .map_err(|h| h.to_string())?;
    assert_eq!(kulcsok.get(&k1.0), Some(&gyors));
    assert_eq!(kulcsok.get(&k2.0), None);

    // Eltérő mtime_ns esetén az új gyorskulcs törli a régi dHasht, így elavult érték nem marad.
    let k1_uj = (k1.0.clone(), 1001_i128, 42_u64);
    index
        .gyorskulcsok_mentese(&[(k1_uj.clone(), 555)])
        .map_err(|h| h.to_string())?;
    let regi_dhash = index
        .dhashek_betoltese(&[k1.clone(), k1_uj.clone()])
        .map_err(|h| h.to_string())?;
    assert!(regi_dhash.is_empty());

    // 300 fölötti köteg is hibátlanul betöltődik.
    let mut sok = Vec::new();
    for i in 0..350_u64 {
        sok.push(((gy.join(format!("sok_{i}.jpg")), 10, 20), i + 1));
    }
    index.dhashek_mentese(&sok).map_err(|h| h.to_string())?;
    let kulcs_lista: Vec<_> = sok.iter().map(|(k, _)| k.clone()).collect();
    let betoltve = index
        .dhashek_betoltese(&kulcs_lista)
        .map_err(|h| h.to_string())?;
    assert_eq!(betoltve.len(), 350);
    Ok(())
}

/// A 0.85.0 `photo_hashes` táblájában nincs változat-oszlop, a benne tárolt RAW-lenyomat
/// pedig más forrásból készült (#681): a mostani kód számoltassa újra.
#[test]
fn a_regi_taban_tarolt_dhash_nem_talalat_es_az_uj_ertek_jon_vissza() -> Result<(), String> {
    let gy = TesztMappa::uj("dedup-regi-sor")?;
    let db = gy.join("index.sqlite");
    let mut index = Index::megnyit(&db).map_err(|h| h.to_string())?;
    let kulcs = (gy.join("a.dng"), 1000_i128, 42_u64);
    let regi = rusqlite::Connection::open(&db).map_err(|h| h.to_string())?;
    regi.execute_batch(
        "CREATE TABLE photo_hashes (
            path BLOB PRIMARY KEY NOT NULL,
            mtime_ns INTEGER NOT NULL,
            size INTEGER NOT NULL,
            dhash INTEGER,
            originfast INTEGER
         );",
    )
    .map_err(|h| h.to_string())?;
    regi.execute(
        "INSERT INTO photo_hashes (path, mtime_ns, size, dhash, originfast)
         VALUES (?1, 1000, 42, 111, 222)",
        rusqlite::params![crate::ut_bajtok(&kulcs.0)],
    )
    .map_err(|h| h.to_string())?;
    drop(regi);
    let dhash = |index: &Index| {
        index
            .dhashek_betoltese(std::slice::from_ref(&kulcs))
            .map(|talalat| talalat.get(&kulcs.0).copied())
            .map_err(|h| h.to_string())
    };
    let gyorskulcs = |index: &Index| {
        index
            .gyorskulcsok_betoltese(std::slice::from_ref(&kulcs))
            .map(|talalat| talalat.get(&kulcs.0).copied())
            .map_err(|h| h.to_string())
    };

    assert_eq!(dhash(&index)?, None, "a régi lenyomat találatnak számított");
    // a gyorskulcs a fájl bájtjaiból készül, annak a régi értéke érvényes marad
    assert_eq!(gyorskulcs(&index)?, Some(222));

    // a gyorskulcs mentése megőrzi a régi dHasht, de nem teszi érvényessé
    index
        .gyorskulcsok_mentese(&[(kulcs.clone(), 223)])
        .map_err(|h| h.to_string())?;
    assert_eq!(dhash(&index)?, None);

    index
        .dhashek_mentese(&[(kulcs.clone(), 333)])
        .map_err(|h| h.to_string())?;
    assert_eq!(dhash(&index)?, Some(333));
    assert_eq!(gyorskulcs(&index)?, Some(223));
    Ok(())
}

#[test]
fn a_hatokor_lekerdezese_csak_a_mappat_es_almappait_adja_a_szomszed_nelkul() -> Result<(), String> {
    let gy = TesztMappa::uj("dedup-scope")?;
    let a = gy.join("a");
    let a_al = a.join("al");
    let alma = gy.join("alma");
    let rejtett = a.join("rejtett");
    for mappa in [&a, &a_al, &alma, &rejtett] {
        fs::create_dir_all(mappa).map_err(|h| h.to_string())?;
    }
    fs::write(
        rejtett.join(".picasa.ini"),
        "[Picasa]\nP2category=Hidden Folders\n",
    )
    .map_err(|h| h.to_string())?;

    let mappak = vec![
        Mappa {
            ut: a.clone(),
            nev: "a".to_string(),
            fotok: vec![Foto {
                ut: a.join("1.jpg"),
                meret: 10,
                mtime_ns: 1,
            }],
        },
        Mappa {
            ut: a_al.clone(),
            nev: "al".to_string(),
            fotok: vec![Foto {
                ut: a_al.join("2.jpg"),
                meret: 10,
                mtime_ns: 1,
            }],
        },
        Mappa {
            ut: alma.clone(),
            nev: "alma".to_string(),
            fotok: vec![Foto {
                ut: alma.join("3.jpg"),
                meret: 10,
                mtime_ns: 1,
            }],
        },
        Mappa {
            ut: rejtett.clone(),
            nev: "rejtett".to_string(),
            fotok: vec![Foto {
                ut: rejtett.join("4.jpg"),
                meret: 10,
                mtime_ns: 1,
            }],
        },
    ];
    let mut index = Index::megnyit(&gy.join("index.sqlite")).map_err(|h| h.to_string())?;
    index.frissit(&mappak).map_err(|h| h.to_string())?;

    let csak_a: Vec<_> = index
        .kepek_mappa_alatt(&a, false)
        .map_err(|h| h.to_string())?
        .into_iter()
        .map(|k| k.ut)
        .collect();
    assert_eq!(csak_a, vec![a.join("1.jpg"), a_al.join("2.jpg")]);

    let rejtettel: Vec<_> = index
        .kepek_mappa_alatt(&a, true)
        .map_err(|h| h.to_string())?
        .into_iter()
        .map(|k| k.ut)
        .collect();
    assert_eq!(
        rejtettel,
        vec![a.join("1.jpg"), a_al.join("2.jpg"), rejtett.join("4.jpg")]
    );

    let osszes: Vec<_> = index
        .osszes_kep(false)
        .map_err(|h| h.to_string())?
        .into_iter()
        .map(|k| k.ut)
        .collect();
    assert_eq!(
        osszes,
        vec![a.join("1.jpg"), a_al.join("2.jpg"), alma.join("3.jpg")]
    );
    Ok(())
}

#[test]
fn a_hatokor_a_videot_es_az_egyenkent_rejtett_kepet_is_adja_mint_a_picasapy() -> Result<(), String>
{
    let gy = TesztMappa::uj("dedup-fajta")?;
    let a = gy.join("a");
    fs::create_dir_all(&a).map_err(|h| h.to_string())?;
    let nevek = ["1.jpg", "h.jpg", "v.mp4"];
    for nev in nevek {
        fs::write(a.join(nev), b"tartalom").map_err(|h| h.to_string())?;
    }
    fs::write(a.join(".picasa.ini"), "[h.jpg]\r\nhidden=yes\r\n").map_err(|h| h.to_string())?;
    let mappak = vec![Mappa {
        ut: a.clone(),
        nev: "a".to_string(),
        fotok: nevek
            .iter()
            .map(|nev| Foto {
                ut: a.join(nev),
                meret: 8,
                mtime_ns: 1,
            })
            .collect(),
    }];
    let mut index = Index::megnyit(&gy.join("index.sqlite")).map_err(|h| h.to_string())?;
    index.frissit(&mappak).map_err(|h| h.to_string())?;

    // a PicasaPy `_SELECT_SABLON` sem fajtára, sem a kép saját rejtettségére nem szűr
    let vart: Vec<_> = nevek.iter().map(|nev| a.join(nev)).collect();
    for lista in [
        index.osszes_kep(false).map_err(|h| h.to_string())?,
        index
            .kepek_mappa_alatt(&a, false)
            .map_err(|h| h.to_string())?,
    ] {
        let utak: Vec<_> = lista.into_iter().map(|k| k.ut).collect();
        assert_eq!(utak, vart);
    }
    Ok(())
}
