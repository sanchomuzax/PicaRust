//! Az olvasatlan mappajelölés tárolásának próbái (#502): séma, jelölés, törlés, megmaradás.
//!
//! A PicasaPy `folders.unread` oszlopát követik: a jelölés mappánként egy kapcsoló, a mappa
//! megnyitása törli, a többi mappát nem érinti, ismeretlen mappára nem hiba.

use std::collections::HashSet;
use std::fs;
use std::ops::Deref;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::{SystemTime, UNIX_EPOCH};

use pr_scan::{Foto, Mappa};
use rusqlite::Connection;

use crate::{Index, SHEMA_VERZIO};

static SORSZAM: AtomicU64 = AtomicU64::new(0);

struct TesztMappa(PathBuf);

impl TesztMappa {
    fn uj() -> Result<Self, String> {
        let munkafa = Path::new(env!("CARGO_MANIFEST_DIR"))
            .ancestors()
            .nth(2)
            .ok_or_else(|| "nem található a munkafa gyökere".to_string())?;
        let ido = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map_err(szoveg)?
            .as_nanos();
        let sorszam = SORSZAM.fetch_add(1, Ordering::Relaxed);
        let ut = munkafa.join(".tmp").join(format!(
            "pr-index-olvasatlan-{}-{ido}-{sorszam}",
            std::process::id()
        ));
        fs::create_dir_all(&ut).map_err(szoveg)?;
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

fn szoveg(hiba: impl ToString) -> String {
    hiba.to_string()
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

/// A három próbamappa: `a`, az `a` gyermeke (`a/b`) és a különálló `c`.
struct Mappak {
    a: PathBuf,
    b: PathBuf,
    c: PathBuf,
}

impl Mappak {
    fn uj(gyoker: &Path) -> Self {
        let a = gyoker.join("a");
        Self {
            b: a.join("b"),
            c: gyoker.join("c"),
            a,
        }
    }

    fn mind(&self, foto_nev: &str) -> Vec<Mappa> {
        vec![
            mappa(&self.a, foto_nev),
            mappa(&self.b, foto_nev),
            mappa(&self.c, foto_nev),
        ]
    }
}

fn index_harom_mappaval(gyoker: &Path) -> Result<(Index, Mappak, PathBuf), String> {
    let fajl = gyoker.join("index.sqlite");
    let mappak = Mappak::uj(gyoker);
    let mut index = Index::megnyit(&fajl).map_err(szoveg)?;
    index.frissit(&mappak.mind("kep.jpg")).map_err(szoveg)?;
    Ok((index, mappak, fajl))
}

fn olvasatlan_utak(index: &Index) -> Result<Vec<PathBuf>, String> {
    Ok(index
        .mappak()
        .map_err(szoveg)?
        .into_iter()
        .filter(|sor| sor.olvasatlan)
        .map(|sor| sor.ut)
        .collect())
}

fn halmaz(utak: &[&PathBuf]) -> HashSet<PathBuf> {
    utak.iter().map(|ut| (*ut).clone()).collect()
}

fn regi_ut(fajl: &Path) -> PathBuf {
    let mut regi = fajl.as_os_str().to_os_string();
    regi.push(".regi");
    PathBuf::from(regi)
}

fn tarolt_verzio(fajl: &Path) -> Result<i64, String> {
    Connection::open(fajl)
        .map_err(szoveg)?
        .query_row("PRAGMA user_version", [], |sor| sor.get(0))
        .map_err(szoveg)
}

/// A hetes sémájú indexet úgy állítja elő, hogy a friss indexből kiveszi az `unread` oszlopot.
fn hetes_verziora_visszaallit(fajl: &Path, oszlop_marad: bool) -> Result<(), String> {
    let kapcsolat = Connection::open(fajl).map_err(szoveg)?;
    let van_oszlop = kapcsolat
        .query_row(
            "SELECT COUNT(*) FROM pragma_table_info('mappak') WHERE name = 'unread'",
            [],
            |sor| sor.get::<_, i64>(0),
        )
        .map_err(szoveg)?
        > 0;
    if van_oszlop && !oszlop_marad {
        kapcsolat
            .execute_batch("ALTER TABLE mappak DROP COLUMN unread;")
            .map_err(szoveg)?;
    }
    kapcsolat
        .pragma_update(None, "user_version", 7)
        .map_err(szoveg)
}

#[test]
fn a_frissitett_mappak_uj_kepekkel_olvasatlanok() -> Result<(), String> {
    let gy = TesztMappa::uj()?;
    let (index, mappak, fajl) = index_harom_mappaval(&gy)?;

    assert_eq!(
        index.olvasatlan_mappak().map_err(szoveg)?,
        halmaz(&[&mappak.a, &mappak.b, &mappak.c]),
        "az első indexeléskor mindhárom mappába új kép került"
    );
    drop(index);
    let ujranyitott = Index::megnyit(&fajl).map_err(szoveg)?;
    assert_eq!(
        ujranyitott.olvasatlan_mappak().map_err(szoveg)?,
        halmaz(&[&mappak.a, &mappak.b, &mappak.c]),
        "az új képek miatt kapott jelölés index-újranyitás után is megmarad"
    );
    Ok(())
}

#[test]
fn a_jeloles_beallitja_a_mappat_es_a_lekerdezes_visszaadja() -> Result<(), String> {
    let gy = TesztMappa::uj()?;
    let (mut index, mappak, _) = index_harom_mappaval(&gy)?;
    for ut in [&mappak.a, &mappak.b, &mappak.c] {
        index.olvasottra_allit(ut).map_err(szoveg)?;
    }

    let valtozott = index.olvasatlanra_allit(&mappak.a).map_err(szoveg)?;

    assert!(valtozott, "az első jelölés írt, ezt jeleznie kell");
    assert_eq!(olvasatlan_utak(&index)?, vec![mappak.a.clone()]);
    assert_eq!(
        index.olvasatlan_mappak().map_err(szoveg)?,
        halmaz(&[&mappak.a])
    );
    Ok(())
}

#[test]
fn a_mar_jelolt_mappa_ujrajelolese_nem_ir() -> Result<(), String> {
    let gy = TesztMappa::uj()?;
    let (mut index, mappak, _) = index_harom_mappaval(&gy)?;
    for ut in [&mappak.b, &mappak.c] {
        index.olvasottra_allit(ut).map_err(szoveg)?;
    }
    index.olvasatlanra_allit(&mappak.a).map_err(szoveg)?;

    let valtozott = index.olvasatlanra_allit(&mappak.a).map_err(szoveg)?;

    assert!(!valtozott, "a már jelölt mappa nem ír újra");
    assert_eq!(olvasatlan_utak(&index)?, vec![mappak.a.clone()]);
    Ok(())
}

#[test]
fn a_torles_csak_a_megnyitott_mappat_olvassa_es_a_tobbi_erintetlen() -> Result<(), String> {
    let gy = TesztMappa::uj()?;
    let (mut index, mappak, _) = index_harom_mappaval(&gy)?;
    for ut in [&mappak.a, &mappak.b, &mappak.c] {
        index.olvasatlanra_allit(ut).map_err(szoveg)?;
    }

    let valtozott = index.olvasottra_allit(&mappak.b).map_err(szoveg)?;

    assert!(valtozott, "a jelölt mappa törlése írt, ezt jeleznie kell");
    assert_eq!(
        index.olvasatlan_mappak().map_err(szoveg)?,
        halmaz(&[&mappak.a, &mappak.c]),
        "a szülő és a különálló mappa jelölése érintetlen marad"
    );
    let ujra = index.olvasottra_allit(&mappak.b).map_err(szoveg)?;
    assert!(!ujra, "az olvasott mappa törlése nem ír");
    Ok(())
}

#[test]
fn a_jeloles_az_index_ujranyitasa_utan_is_megmarad() -> Result<(), String> {
    let gy = TesztMappa::uj()?;
    let (mut index, mappak, fajl) = index_harom_mappaval(&gy)?;
    for ut in [&mappak.a, &mappak.b, &mappak.c] {
        index.olvasottra_allit(ut).map_err(szoveg)?;
    }
    index.olvasatlanra_allit(&mappak.a).map_err(szoveg)?;
    index.olvasatlanra_allit(&mappak.c).map_err(szoveg)?;
    index.olvasottra_allit(&mappak.c).map_err(szoveg)?;
    drop(index);

    let ujranyitott = Index::megnyit(&fajl).map_err(szoveg)?;

    assert!(
        !regi_ut(&fajl).exists(),
        "az érvényes indexet nem teszi félre"
    );
    assert_eq!(olvasatlan_utak(&ujranyitott)?, vec![mappak.a.clone()]);
    Ok(())
}

#[test]
fn a_jeloles_a_kovetkezo_frissites_utan_is_megmarad() -> Result<(), String> {
    let gy = TesztMappa::uj()?;
    let (mut index, mappak, _) = index_harom_mappaval(&gy)?;
    for ut in [&mappak.a, &mappak.b, &mappak.c] {
        index.olvasottra_allit(ut).map_err(szoveg)?;
    }
    index.olvasatlanra_allit(&mappak.a).map_err(szoveg)?;
    let uj_mappa = gy.join("d");
    let mut frissites = mappak.mind("kep.jpg");
    frissites[1].fotok[0].meret += 1;
    frissites[1].fotok[0].mtime_ns += 1;
    frissites[2].fotok.clear();
    frissites.push(mappa(&uj_mappa, "kep.jpg"));

    let osszesites = index.frissit(&frissites).map_err(szoveg)?;

    assert_eq!(osszesites.uj, 1);
    assert_eq!(osszesites.modosult, 1);
    assert_eq!(osszesites.torolt, 1);
    assert_eq!(
        index.olvasatlan_mappak().map_err(szoveg)?,
        halmaz(&[&mappak.a, &uj_mappa]),
        "a frissítés megtartja a korábbi jelölést, az új képet jelöli, a módosítottat és a töröltet nem"
    );
    Ok(())
}

#[test]
fn a_keppel_visszatero_mappa_olvasatlan_akkor_is_ha_eltunes_elott_olvasott_volt(
) -> Result<(), String> {
    let gy = TesztMappa::uj()?;
    let (mut index, mappak, _) = index_harom_mappaval(&gy)?;
    for ut in [&mappak.a, &mappak.b, &mappak.c] {
        index.olvasottra_allit(ut).map_err(szoveg)?;
    }
    index
        .frissit(&[mappa(&mappak.a, "kep.jpg"), mappa(&mappak.b, "kep.jpg")])
        .map_err(szoveg)?;
    assert!(olvasatlan_utak(&index)?.is_empty());

    index.frissit(&mappak.mind("kep.jpg")).map_err(szoveg)?;

    assert_eq!(
        olvasatlan_utak(&index)?,
        vec![mappak.c.clone()],
        "a visszatérő mappában talált kép újnak számít, ezért olvasatlanná teszi a mappát"
    );
    Ok(())
}

#[test]
fn a_kep_nelkul_csak_ini_vel_visszatero_mappa_olvasott_az_eltunes_elotti_jelolest_sem_orzi(
) -> Result<(), String> {
    let gy = TesztMappa::uj()?;
    let (mut index, mappak, _) = index_harom_mappaval(&gy)?;
    for ut in [&mappak.a, &mappak.b, &mappak.c] {
        index.olvasottra_allit(ut).map_err(szoveg)?;
    }
    index.olvasatlanra_allit(&mappak.c).map_err(szoveg)?;
    index
        .frissit(&[mappa(&mappak.a, "kep.jpg"), mappa(&mappak.b, "kep.jpg")])
        .map_err(szoveg)?;
    // a mappa képek nélkül, csak a `.picasa.ini`-jével tér vissza
    fs::create_dir_all(&mappak.c).map_err(szoveg)?;
    fs::write(mappak.c.join(".picasa.ini"), "[Picasa]\nname=C\n").map_err(szoveg)?;
    let kep_nelkul = Mappa {
        fotok: Vec::new(),
        ..mappa(&mappak.c, "kep.jpg")
    };

    index
        .frissit(&[
            mappa(&mappak.a, "kep.jpg"),
            mappa(&mappak.b, "kep.jpg"),
            kep_nelkul,
        ])
        .map_err(szoveg)?;

    let c_sor = index
        .mappak()
        .map_err(szoveg)?
        .into_iter()
        .find(|sor| sor.ut == mappak.c)
        .ok_or("a visszatért mappa nincs az indexben, a próba nem mér semmit")?;
    assert!(
        !c_sor.olvasatlan,
        "kép nélkül visszatérő mappa az eltűnés előtti jelölést sem örökölheti"
    );
    assert!(olvasatlan_utak(&index)?.is_empty());
    Ok(())
}

#[test]
fn az_ismeretlen_mappa_jelolese_es_torlese_nem_hiba_es_nem_hoz_letre_sort() -> Result<(), String> {
    let gy = TesztMappa::uj()?;
    let (mut index, mappak, _) = index_harom_mappaval(&gy)?;
    for ut in [&mappak.a, &mappak.b, &mappak.c] {
        index.olvasottra_allit(ut).map_err(szoveg)?;
    }
    let ismeretlen = gy.join("nincs-ilyen");

    for ut in [ismeretlen.as_path(), Path::new("")] {
        assert!(!index.olvasatlanra_allit(ut).map_err(szoveg)?);
        assert!(!index.olvasottra_allit(ut).map_err(szoveg)?);
    }

    assert_eq!(index.mappak().map_err(szoveg)?.len(), 3);
    assert!(olvasatlan_utak(&index)?.is_empty());
    Ok(())
}

#[test]
fn a_hetes_index_helyben_kap_olvasatlan_oszlopot_adatvesztes_nelkul() -> Result<(), String> {
    let gy = TesztMappa::uj()?;
    let (index, mappak, fajl) = index_harom_mappaval(&gy)?;
    drop(index);
    hetes_verziora_visszaallit(&fajl, false)?;
    assert_eq!(tarolt_verzio(&fajl)?, 7);

    let mut migralt = Index::megnyit(&fajl).map_err(szoveg)?;

    assert_ne!(
        tarolt_verzio(&fajl)?,
        7,
        "a jelölésnek saját sémalépése van"
    );
    assert_eq!(tarolt_verzio(&fajl)?, SHEMA_VERZIO);
    assert!(
        !regi_ut(&fajl).exists(),
        "a migráció helyben fut, nem tesz félre"
    );
    assert_eq!(migralt.mappak().map_err(szoveg)?.len(), 3);
    assert_eq!(migralt.kepek(&mappak.a).map_err(szoveg)?.len(), 1);
    assert_eq!(migralt.kepek(&mappak.b).map_err(szoveg)?.len(), 1);
    assert_eq!(migralt.kepek(&mappak.c).map_err(szoveg)?.len(), 1);
    assert!(
        olvasatlan_utak(&migralt)?.is_empty(),
        "a régi mappák olvasottak"
    );
    assert!(migralt.olvasatlanra_allit(&mappak.b).map_err(szoveg)?);
    drop(migralt);
    let ujra = Index::megnyit(&fajl).map_err(szoveg)?;
    assert_eq!(olvasatlan_utak(&ujra)?, vec![mappak.b.clone()]);
    Ok(())
}

#[test]
fn a_mar_meglevo_oszlopu_hetes_index_is_hibatlanul_migralodik() -> Result<(), String> {
    let gy = TesztMappa::uj()?;
    let (mut index, mappak, fajl) = index_harom_mappaval(&gy)?;
    for ut in [&mappak.b, &mappak.c] {
        index.olvasottra_allit(ut).map_err(szoveg)?;
    }
    index.olvasatlanra_allit(&mappak.a).map_err(szoveg)?;
    drop(index);
    hetes_verziora_visszaallit(&fajl, true)?;

    let migralt = Index::megnyit(&fajl).map_err(szoveg)?;

    assert_ne!(
        tarolt_verzio(&fajl)?,
        7,
        "a jelölésnek saját sémalépése van"
    );
    assert_eq!(tarolt_verzio(&fajl)?, SHEMA_VERZIO);
    assert!(
        !regi_ut(&fajl).exists(),
        "a migráció helyben fut, nem tesz félre"
    );
    assert_eq!(olvasatlan_utak(&migralt)?, vec![mappak.a.clone()]);
    Ok(())
}
