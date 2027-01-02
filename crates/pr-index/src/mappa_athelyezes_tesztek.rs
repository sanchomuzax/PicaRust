//! A mappa útvonal-átírásának próbái az indexben (#937).

use std::fs;
use std::path::{Path, PathBuf};

use pr_scan::{Foto, Mappa};
use rusqlite::Connection;

use crate::{Index, IndexUresAlbum};

type Eredmeny = Result<(), Box<dyn std::error::Error>>;

/// A próba saját mappája a munkafa `.tmp/` alatt; a végén törlődik.
struct TesztMappa(PathBuf);

impl TesztMappa {
    fn uj(nev: &str) -> Result<Self, std::io::Error> {
        let ut = Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("..")
            .join("..")
            .join(".tmp")
            .join(format!("pr-index-athelyezes-{nev}-{}", std::process::id()));
        fs::create_dir_all(&ut)?;
        Ok(Self(ut))
    }
}

impl Drop for TesztMappa {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

fn mappa(ut: &Path, foto_nev: &str) -> Mappa {
    Mappa {
        ut: ut.to_path_buf(),
        nev: ut
            .file_name()
            .map(|nev| nev.to_string_lossy().into_owned())
            .unwrap_or_default(),
        fotok: vec![Foto {
            ut: ut.join(foto_nev),
            meret: 12,
            mtime_ns: 34,
        }],
    }
}

fn kepek(index: &Index, mappa: &Path) -> Result<Vec<PathBuf>, Box<dyn std::error::Error>> {
    Ok(index.kepek(mappa)?.into_iter().map(|sor| sor.ut).collect())
}

#[test]
fn az_athelyezett_reszfa_utjai_az_uj_helyre_irodnak_a_jelzok_megmaradnak() -> Eredmeny {
    let ideiglenes = TesztMappa::uj("reszfa")?;
    let gyoker = ideiglenes.0.as_path();
    let regi = gyoker.join("Nyári képek");
    let testver = gyoker.join("Nyári képek 2");
    let uj = gyoker.join("Cél").join("Nyári képek");
    let fajl = gyoker.join("index.sqlite");
    let mut index = Index::megnyit(&fajl)?;
    index.frissit(&[
        mappa(&regi, "a.jpg"),
        mappa(&regi.join("Al"), "b.jpg"),
        mappa(&testver, "c.jpg"),
    ])?;
    index.olvasatlanra_allit(&regi)?;
    // üres albumot csak a lemezen is meglévő mappába ment az index
    fs::create_dir_all(&regi)?;
    let mentve = index.ures_albumot_ment(&IndexUresAlbum {
        token: "album-1".into(),
        mappa: regi.clone(),
        nev: Some("Üres".into()),
        datum: String::new(),
        hely: String::new(),
        leiras: String::new(),
        zene_be: false,
        zene: String::new(),
    })?;
    assert!(mentve);
    let kapcsolat = Connection::open(&fajl)?;
    let azonosito = |ut: &Path| -> Result<i64, rusqlite::Error> {
        kapcsolat.query_row(
            "SELECT id FROM kepek WHERE ut = ?1",
            [crate::ut_bajtok(ut)],
            |sor| sor.get(0),
        )
    };
    let elotte = azonosito(&regi.join("a.jpg"))?;

    assert_eq!(index.mappat_athelyez(&regi, &uj)?, 2);

    assert_eq!(kepek(&index, &uj)?, [uj.join("a.jpg")]);
    assert_eq!(
        kepek(&index, &uj.join("Al"))?,
        [uj.join("Al").join("b.jpg")]
    );
    assert_eq!(kepek(&index, &testver)?, [testver.join("c.jpg")]);
    assert_eq!(kepek(&index, &regi)?, Vec::<PathBuf>::new());
    assert_eq!(azonosito(&uj.join("a.jpg"))?, elotte, "ugyanaz a sor");
    assert!(index.olvasatlan_mappak()?.contains(&uj));
    let albumok = index.ures_albumok()?;
    assert_eq!(albumok.first().map(|album| album.mappa.clone()), Some(uj));
    Ok(())
}

#[test]
fn az_uj_helyen_maradt_elavult_sor_nem_akadaly() -> Eredmeny {
    let ideiglenes = TesztMappa::uj("elavult")?;
    let gyoker = ideiglenes.0.as_path();
    let regi = gyoker.join("forrás");
    let uj = gyoker.join("cél").join("forrás");
    let mut index = Index::megnyit(&gyoker.join("index.sqlite"))?;
    index.frissit(&[mappa(&regi, "a.jpg"), mappa(&uj, "a.jpg")])?;

    assert_eq!(index.mappat_athelyez(&regi, &uj)?, 1);

    assert_eq!(kepek(&index, &uj)?, [uj.join("a.jpg")]);
    assert_eq!(index.mappak()?.len(), 1);
    Ok(())
}

/// PicasaPy `test_folder_rename_4482.py` (#1083): a nagybetűs mappa átnevezésekor a mellette álló
/// kisbetűs mappa fájljai és indexsorai érintetlenek, a kis- és nagybetű nem ugyanaz.
#[cfg(unix)]
#[test]
fn a_nagybetus_mappa_atnevezesekor_a_kisbetus_erintetlen_1083() -> Eredmeny {
    let ideiglenes = TesztMappa::uj("alma-alma")?;
    let gyoker = ideiglenes.0.as_path();
    let nagy = gyoker.join("Alma");
    let kicsi = gyoker.join("alma");
    let uj = gyoker.join("Korte");
    fs::create_dir_all(&nagy)?;
    fs::create_dir_all(&kicsi)?;
    fs::write(nagy.join("a.jpg"), b"nagy")?;
    fs::write(kicsi.join("b.jpg"), b"kicsi")?;
    let mut index = Index::megnyit(&gyoker.join("index.sqlite"))?;
    index.frissit(&[mappa(&nagy, "a.jpg"), mappa(&kicsi, "b.jpg")])?;

    fs::rename(&nagy, &uj)?;
    assert_eq!(index.mappat_athelyez(&nagy, &uj)?, 1);

    assert_eq!(fs::read(kicsi.join("b.jpg"))?, b"kicsi");
    assert_eq!(fs::read(uj.join("a.jpg"))?, b"nagy");
    assert_eq!(kepek(&index, &kicsi)?, [kicsi.join("b.jpg")]);
    assert_eq!(kepek(&index, &uj)?, [uj.join("a.jpg")]);
    let mappak: Vec<PathBuf> = index.mappak()?.into_iter().map(|sor| sor.ut).collect();
    assert!(
        mappak.contains(&kicsi),
        "a kisbetűs mappa sora megmarad: {mappak:?}"
    );
    assert!(mappak.contains(&uj), "az új mappa sora megvan: {mappak:?}");
    assert!(
        !mappak.contains(&nagy),
        "a régi mappa sora átíródott: {mappak:?}"
    );
    Ok(())
}
