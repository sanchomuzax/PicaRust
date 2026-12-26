//! A dátumírás indexfrissítésének próbái (#912): a még nem indexelt kép dátuma sem veszhet el,
//! és a félbemaradt írás után a következő bejárás újraolvassa a fájlt.

use std::fs::{self, File};
use std::ops::Deref;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::{Duration, SystemTime};

use pr_scan::{Foto, Mappa};
use rusqlite::{params, Connection};

use crate::{ut_bajtok, IdobelyegFrissites, Index};

static SORSZAM: AtomicU64 = AtomicU64::new(0);

const REGI_EXIF: &str = "2020:01:02 03:04:05";
const UJ_EXIF: &str = "2021:06:07 08:09:10";
const REGI_ISO: &str = "2020-01-02T03:04:05";
const UJ_ISO: &str = "2021-06-07T08:09:10";
const KEZI_ISO: &str = "2019-12-31T23:59:58";

struct TesztMappa(PathBuf);

impl TesztMappa {
    fn uj() -> Result<Self, String> {
        let munkafa = Path::new(env!("CARGO_MANIFEST_DIR"))
            .ancestors()
            .nth(2)
            .ok_or_else(|| "nem található a munkafa gyökere".to_string())?;
        let sorszam = SORSZAM.fetch_add(1, Ordering::Relaxed);
        let ut = munkafa.join(".tmp").join(format!(
            "pr-index-idobelyeg-{}-{sorszam}",
            std::process::id()
        ));
        fs::create_dir_all(ut.join("kepek")).map_err(szoveg)?;
        Ok(Self(ut))
    }

    fn kepek(&self) -> PathBuf {
        self.0.join("kepek")
    }

    fn index(&self) -> Result<Index, String> {
        Index::megnyit(&self.0.join("index.sqlite")).map_err(szoveg)
    }

    fn kapcsolat(&self) -> Result<Connection, String> {
        Connection::open(self.0.join("index.sqlite")).map_err(szoveg)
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

/// Kis JPEG egyetlen EXIF `DateTimeOriginal` mezővel; a hossza a dátumtól független.
fn jpeg_exif_datummal(datum: &str) -> Vec<u8> {
    let mut tiff = b"II*\0\x08\0\0\0".to_vec();
    tiff.extend_from_slice(&1_u16.to_le_bytes());
    tiff.extend_from_slice(&0x8769_u16.to_le_bytes());
    tiff.extend_from_slice(&4_u16.to_le_bytes());
    tiff.extend_from_slice(&1_u32.to_le_bytes());
    tiff.extend_from_slice(&26_u32.to_le_bytes());
    tiff.extend_from_slice(&0_u32.to_le_bytes());
    tiff.extend_from_slice(&1_u16.to_le_bytes());
    tiff.extend_from_slice(&0x9003_u16.to_le_bytes());
    tiff.extend_from_slice(&2_u16.to_le_bytes());
    tiff.extend_from_slice(&20_u32.to_le_bytes());
    tiff.extend_from_slice(&44_u32.to_le_bytes());
    tiff.extend_from_slice(&0_u32.to_le_bytes());
    tiff.extend_from_slice(datum.as_bytes());
    tiff.push(0);
    let mut exif = b"Exif\0\0".to_vec();
    exif.extend(tiff);
    let app1_hossz = u16::try_from(exif.len() + 2).unwrap_or_default();
    let mut jpeg = vec![0xff, 0xd8, 0xff, 0xe1];
    jpeg.extend_from_slice(&app1_hossz.to_be_bytes());
    jpeg.extend(exif);
    jpeg.extend_from_slice(&[0xff, 0xc0, 0, 11, 8, 0, 2, 0, 3, 1, 1, 0x11, 0]);
    jpeg.extend_from_slice(&[0xff, 0xda, 0, 2]);
    jpeg
}

fn regi_ido() -> SystemTime {
    SystemTime::UNIX_EPOCH + Duration::from_secs(1_500_000_000)
}

/// Kiírja a fájlt, és a módosítási idejét rögzített értékre állítja (mint a dátumíró).
fn kiir(ut: &Path, bajtok: &[u8]) -> Result<(), String> {
    fs::write(ut, bajtok).map_err(szoveg)?;
    File::options()
        .write(true)
        .open(ut)
        .and_then(|fajl| fajl.set_modified(regi_ido()))
        .map_err(szoveg)
}

fn bejaras(mappa: &Path, nevek: &[&str]) -> Result<Vec<Mappa>, String> {
    let fotok = nevek
        .iter()
        .map(|nev| {
            let ut = mappa.join(nev);
            let adat = fs::metadata(&ut).map_err(szoveg)?;
            Ok(Foto {
                meret: adat.len(),
                mtime_ns: pr_scan::modositasi_ido_ns(&adat),
                ut,
            })
        })
        .collect::<Result<Vec<_>, String>>()?;
    Ok(vec![Mappa {
        ut: mappa.to_path_buf(),
        nev: "kepek".to_owned(),
        fotok,
    }])
}

#[derive(Debug, PartialEq, Eq)]
struct Sor {
    felveteli: Option<String>,
    kezi: Option<String>,
    meret: i64,
    mtime_ns: i64,
}

fn sor(kapcsolat: &Connection, ut: &Path) -> Result<Sor, String> {
    kapcsolat
        .query_row(
            "SELECT taken_at, taken_at_override, meret, mtime_ns FROM kepek WHERE ut = ?1",
            params![ut_bajtok(ut)],
            |r| {
                Ok(Sor {
                    felveteli: r.get(0)?,
                    kezi: r.get(1)?,
                    meret: r.get(2)?,
                    mtime_ns: r.get(3)?,
                })
            },
        )
        .map_err(szoveg)
}

fn mappa_datum(kapcsolat: &Connection, mappa: &Path) -> Result<Option<String>, String> {
    kapcsolat
        .query_row(
            "SELECT datum FROM mappak WHERE ut = ?1",
            params![ut_bajtok(mappa)],
            |r| r.get(0),
        )
        .map_err(szoveg)
}

fn frissites(ut: &Path, exif_frissult: bool, ido: &str) -> IdobelyegFrissites {
    IdobelyegFrissites {
        ut: ut.to_path_buf(),
        exif_frissult,
        uj_meret: fs::metadata(ut).ok().map(|adat| adat.len()),
        taken_at: ido.to_owned(),
    }
}

#[test]
fn a_meg_nem_indexelt_kep_datuma_bekerul_az_indexbe() -> Result<(), String> {
    let proba = TesztMappa::uj()?;
    let mappa = proba.kepek();
    let png = mappa.join("uj.png");
    kiir(&png, b"\x89PNG\r\n\x1a\nnem teljes")?;
    let mut index = proba.index()?;

    index
        .idobelyegeket_frissit(&[frissites(&png, false, KEZI_ISO)])
        .map_err(szoveg)?;

    let kapcsolat = proba.kapcsolat()?;
    assert_eq!(sor(&kapcsolat, &png)?.kezi.as_deref(), Some(KEZI_ISO));
    assert_eq!(
        mappa_datum(&kapcsolat, &mappa)?.as_deref(),
        Some(KEZI_ISO),
        "a mappa dátuma a kézi dátumból jön"
    );
    let talalat: i64 = kapcsolat
        .query_row(
            "SELECT COUNT(*) FROM kepek_keresesi_fts WHERE kepek_keresesi_fts MATCH 'uj'",
            [],
            |r| r.get(0),
        )
        .map_err(szoveg)?;
    assert_eq!(talalat, 1, "a keresés is megtalálja");

    // a következő bejárás megtartja a kézi dátumot
    index
        .frissit(&bejaras(&mappa, &["uj.png"])?)
        .map_err(szoveg)?;
    assert_eq!(sor(&kapcsolat, &png)?.kezi.as_deref(), Some(KEZI_ISO));
    Ok(())
}

#[test]
fn a_letezo_sorok_frissitese_es_a_mappa_datuma() -> Result<(), String> {
    let proba = TesztMappa::uj()?;
    let mappa = proba.kepek();
    let jpg = mappa.join("a.jpg");
    let png = mappa.join("b.png");
    kiir(&jpg, &jpeg_exif_datummal(REGI_EXIF))?;
    kiir(&png, b"\x89PNG\r\n\x1a\nnem teljes")?;
    let mut index = proba.index()?;
    index
        .frissit(&bejaras(&mappa, &["a.jpg", "b.png"])?)
        .map_err(szoveg)?;
    index
        .idobelyegeket_frissit(&[frissites(&jpg, false, KEZI_ISO)])
        .map_err(szoveg)?;
    let kapcsolat = proba.kapcsolat()?;
    assert_eq!(sor(&kapcsolat, &jpg)?.kezi.as_deref(), Some(KEZI_ISO));

    kiir(&jpg, &jpeg_exif_datummal(UJ_EXIF))?;
    index
        .idobelyegeket_frissit(&[
            frissites(&jpg, true, UJ_ISO),
            frissites(&png, false, REGI_ISO),
        ])
        .map_err(szoveg)?;

    let elso = sor(&kapcsolat, &jpg)?;
    assert_eq!(elso.felveteli.as_deref(), Some(UJ_ISO));
    assert_eq!(elso.kezi, None, "az EXIF-írás törli a kézi dátumot");
    assert_eq!(sor(&kapcsolat, &png)?.kezi.as_deref(), Some(REGI_ISO));
    assert_eq!(mappa_datum(&kapcsolat, &mappa)?.as_deref(), Some(REGI_ISO));
    Ok(())
}

#[test]
fn az_ini_mappadatuma_megmarad() -> Result<(), String> {
    let proba = TesztMappa::uj()?;
    let mappa = proba.kepek();
    fs::write(
        mappa.join(".picasa.ini"),
        "[Picasa]\r\ndate=40000.000000\r\n",
    )
    .map_err(szoveg)?;
    let jpg = mappa.join("a.jpg");
    kiir(&jpg, &jpeg_exif_datummal(REGI_EXIF))?;
    let mut index = proba.index()?;
    index
        .frissit(&bejaras(&mappa, &["a.jpg"])?)
        .map_err(szoveg)?;
    let kapcsolat = proba.kapcsolat()?;
    let elotte = mappa_datum(&kapcsolat, &mappa)?;
    assert!(elotte.is_some());

    index
        .idobelyegeket_frissit(&[frissites(&jpg, false, KEZI_ISO)])
        .map_err(szoveg)?;

    assert_eq!(mappa_datum(&kapcsolat, &mappa)?, elotte);
    Ok(())
}

#[test]
fn a_nem_indexelheto_kep_hibat_ad_a_tobbi_elmentodik() -> Result<(), String> {
    let proba = TesztMappa::uj()?;
    let mappa = proba.kepek();
    let nincs = mappa.join("nincs.png");
    let jpg = mappa.join("a.jpg");
    kiir(&jpg, &jpeg_exif_datummal(REGI_EXIF))?;
    let mut index = proba.index()?;

    let eredmeny = index.idobelyegeket_frissit(&[
        frissites(&nincs, false, KEZI_ISO),
        frissites(&jpg, false, KEZI_ISO),
    ]);

    let uzenet = match eredmeny {
        Ok(()) => return Err("a hiányzó kép nem veszhet el jelzés nélkül".to_owned()),
        Err(hiba) => hiba.to_string(),
    };
    assert!(uzenet.contains("nincs.png"), "{uzenet}");
    assert_eq!(
        sor(&proba.kapcsolat()?, &jpg)?.kezi.as_deref(),
        Some(KEZI_ISO)
    );
    Ok(())
}

/// Az előre megjelölt kép fájlja kicserélődik (azonos méret és fájlidő), de az index írása elmarad.
#[test]
fn a_felbemaradt_iras_utan_a_bejaras_ujraolvassa_a_fajlt() -> Result<(), String> {
    let proba = TesztMappa::uj()?;
    let mappa = proba.kepek();
    let jpg = mappa.join("a.jpg");
    kiir(&jpg, &jpeg_exif_datummal(REGI_EXIF))?;
    let mut index = proba.index()?;
    index
        .frissit(&bejaras(&mappa, &["a.jpg"])?)
        .map_err(szoveg)?;
    index
        .idobelyegeket_frissit(&[frissites(&jpg, false, KEZI_ISO)])
        .map_err(szoveg)?;
    let kapcsolat = proba.kapcsolat()?;
    let elotte = sor(&kapcsolat, &jpg)?;

    index.idobelyeg_elojelol(&jpg).map_err(szoveg)?;
    kiir(&jpg, &jpeg_exif_datummal(UJ_EXIF))?;
    assert_eq!(
        i64::try_from(fs::metadata(&jpg).map_err(szoveg)?.len()).map_err(szoveg)?,
        elotte.meret,
        "a próba csak azonos méretű fájllal véd"
    );
    index
        .frissit(&bejaras(&mappa, &["a.jpg"])?)
        .map_err(szoveg)?;

    let utana = sor(&kapcsolat, &jpg)?;
    assert_eq!(utana.felveteli.as_deref(), Some(UJ_ISO));
    assert_eq!(utana.kezi, None, "a kicserélt fájl dátuma érvényes");
    assert_eq!(utana.mtime_ns, elotte.mtime_ns);
    Ok(())
}

#[test]
fn a_ki_nem_cserelt_elojelolt_kep_megtartja_a_kezi_datumot() -> Result<(), String> {
    let proba = TesztMappa::uj()?;
    let mappa = proba.kepek();
    let jpg = mappa.join("a.jpg");
    kiir(&jpg, &jpeg_exif_datummal(REGI_EXIF))?;
    let mut index = proba.index()?;
    index
        .frissit(&bejaras(&mappa, &["a.jpg"])?)
        .map_err(szoveg)?;
    index
        .idobelyegeket_frissit(&[frissites(&jpg, false, KEZI_ISO)])
        .map_err(szoveg)?;
    let kapcsolat = proba.kapcsolat()?;
    let elotte = sor(&kapcsolat, &jpg)?;

    index.idobelyeg_elojelol(&jpg).map_err(szoveg)?;
    index
        .frissit(&bejaras(&mappa, &["a.jpg"])?)
        .map_err(szoveg)?;

    assert_eq!(sor(&kapcsolat, &jpg)?, elotte);
    Ok(())
}

#[test]
fn a_sikeres_iras_leveszi_az_elojelolest() -> Result<(), String> {
    let proba = TesztMappa::uj()?;
    let mappa = proba.kepek();
    let jpg = mappa.join("a.jpg");
    kiir(&jpg, &jpeg_exif_datummal(REGI_EXIF))?;
    let mut index = proba.index()?;

    // a még nem indexelt kép is jelölhető
    index.idobelyeg_elojelol(&jpg).map_err(szoveg)?;
    kiir(&jpg, &jpeg_exif_datummal(UJ_EXIF))?;
    index
        .idobelyegeket_frissit(&[frissites(&jpg, true, UJ_ISO)])
        .map_err(szoveg)?;

    let kapcsolat = proba.kapcsolat()?;
    let utana = sor(&kapcsolat, &jpg)?;
    let adat = fs::metadata(&jpg).map_err(szoveg)?;
    assert_eq!(utana.felveteli.as_deref(), Some(UJ_ISO));
    assert_eq!(
        i128::from(utana.mtime_ns),
        pr_scan::modositasi_ido_ns(&adat)
    );
    assert_eq!(utana.meret, i64::try_from(adat.len()).map_err(szoveg)?);
    Ok(())
}
