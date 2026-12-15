//! A db3 névtelen arcainak átvétele az indexbe (#442). Az elvárt sorokat és az arctábla szerkezetét
//! a futtatott PicasaPy mérte (`pmp_442_picasapy_meres.py`).

use std::fs;
use std::path::{Path, PathBuf};

use pr_index::pmp_arc_atvetel::nevtelen_arcok_atvetele;
use pr_index::pmp_importer::{DeferredFace, PhotoRecord};
use pr_index::Index;
use pr_scan::fa_beolvas;
use rusqlite::Connection;

mod mappa_segedek;
#[path = "data/pmp_442_picasapy_meres.rs"]
mod meres;

use mappa_segedek::{ido_beallit, TesztMappa};

const ISMERETLEN: &str = "ffffffffffffffff";
const NEVESITETT: &str = "0000000000000abc";

type Arcok = &'static [(&'static str, Option<&'static str>)];

// A régiók ugyanazok, mint a mérőszkriptben: (rect64, azonosító; `None` = csak pillanatkép).
const A_ARCOK: Arcok = &[
    ("1000200040008000", Some(ISMERETLEN)),
    ("8000800090009000", Some(ISMERETLEN)),
    ("0001333355559999", Some(ISMERETLEN)),
    ("2000200030003000", Some(NEVESITETT)),
    ("4000400050005000", None),
];
const B_ARCOK: Arcok = &[("4000200080006000", Some(ISMERETLEN))];
const C_ARCOK: Arcok = &[
    ("8000100040002000", Some(ISMERETLEN)),
    ("1000800020008000", Some(ISMERETLEN)),
    ("1111222233334444", Some(ISMERETLEN)),
    ("1111222233334444", Some(ISMERETLEN)),
];
const V_ARCOK: Arcok = &[("1000100020002000", Some(ISMERETLEN))];
const HIANYZO_ARCOK: Arcok = &[("1000100020002000", Some(ISMERETLEN))];
const A_NEVESITETT: Arcok = &[("1000200040008000", Some(NEVESITETT))];

/// Fejlécében a megadott méretű (és EXIF-tájolású) minimális JPEG.
fn jpeg(szelesseg: u16, magassag: u16, tajolas: u8) -> Vec<u8> {
    let mut adat = vec![0xff, 0xd8, 0xff, 0xe1, 0x00, 0x22];
    adat.extend_from_slice(b"Exif\0\0MM\0*\0\0\0\x08\0\x01\x01\x12\0\x03\0\0\0\x01\0");
    adat.push(tajolas);
    adat.extend_from_slice(&[0, 0, 0, 0, 0, 0, 0xff, 0xc0, 0x00, 0x0b, 0x08]);
    adat.extend_from_slice(&magassag.to_be_bytes());
    adat.extend_from_slice(&szelesseg.to_be_bytes());
    adat.extend_from_slice(&[
        0x01, 0x01, 0x11, 0x00, 0xff, 0xda, 0x00, 0x08, 0x01, 0x01, 0x00, 0x00, 0x3f, 0x00, 0x00,
        0xff, 0xd9,
    ]);
    adat
}

struct Minta {
    _gy: TesztMappa,
    mappa: PathBuf,
    index_fajl: PathBuf,
}

fn frissit(index_fajl: &Path, mappa: &Path) -> Result<(), String> {
    Index::megnyit(index_fajl)
        .map_err(|hiba| hiba.to_string())?
        .frissit(&fa_beolvas(mappa))
        .map(|_| ())
        .map_err(|hiba| hiba.to_string())
}

fn sql(index_fajl: &Path, utasitasok: &str) -> Result<(), String> {
    Connection::open(index_fajl)
        .and_then(|kapcsolat| kapcsolat.execute_batch(utasitasok))
        .map_err(|hiba| hiba.to_string())
}

/// A mérőszkript mintája: négy kép, egy videó, indexelve, a.jpg-n két detektált arccal.
fn minta(nev: &str) -> Result<Minta, String> {
    let gy = TesztMappa::uj(nev)?;
    let mappa = gy.join("kepek");
    fs::create_dir_all(&mappa).map_err(|hiba| hiba.to_string())?;
    for (fajl, adat) in [
        ("a.jpg", jpeg(400, 300, 1)),
        ("b.jpg", jpeg(300, 200, 6)),
        ("c.jpg", jpeg(200, 100, 1)),
        ("d.jpg", jpeg(64, 64, 1)),
        ("v.mp4", b"nem igazi video".to_vec()),
    ] {
        fs::write(mappa.join(fajl), adat).map_err(|hiba| hiba.to_string())?;
    }
    let index_fajl = gy.join("index.sqlite");
    frissit(&index_fajl, &mappa)?;
    for (bal, fent, jobb, lent) in [(25.9, 37.5, 100.0, 150.0), (201.5, 150.0, 225.0, 168.75)] {
        sql(
            &index_fajl,
            &format!(
                "INSERT INTO face (photo_id, rect_left, rect_top, rect_right, rect_bottom, det_conf,
                    right_eye_x, right_eye_y, left_eye_x, left_eye_y, nose_x, nose_y,
                    mouth_right_x, mouth_right_y, mouth_left_x, mouth_left_y)
                 SELECT id, {bal}, {fent}, {jobb}, {lent}, 0.9, 1,2,3,4,5,6,7,8,9,10
                 FROM kepek WHERE nev_keres = 'a.jpg';"
            ),
        )?;
    }
    Ok(Minta {
        _gy: gy,
        mappa,
        index_fajl,
    })
}

fn rekord(mappa: &Path, nev: &str, arcok: Arcok) -> PhotoRecord {
    PhotoRecord {
        local_path: mappa.join(nev).to_string_lossy().into_owned(),
        windows_path: format!("C:\\kepek\\{nev}"),
        row: 0,
        caption: None,
        rotate: None,
        star: false,
        filters: None,
        crop64: None,
        tags: Vec::new(),
        latitude: None,
        longitude: None,
        faces: arcok
            .iter()
            .map(|(rect, azonosito)| DeferredFace {
                rect: (*rect).to_string(),
                name: String::new(),
                contact_id: azonosito.map(str::to_string),
            })
            .collect(),
        entry_kind: 2,
        creation_filetime: 0,
        modified_filetime: 0,
        manual_priority: None,
        manual_album_places: Vec::new(),
    }
}

fn minden_rekord(mappa: &Path) -> Vec<PhotoRecord> {
    vec![
        rekord(mappa, "a.jpg", A_ARCOK),
        rekord(mappa, "b.jpg", B_ARCOK),
        rekord(mappa, "c.jpg", C_ARCOK),
        rekord(mappa, "d.jpg", &[]),
        rekord(mappa, "v.mp4", V_ARCOK),
        rekord(mappa, "hianyzik.jpg", HIANYZO_ARCOK),
    ]
}

fn atvesz(minta: &Minta, rekordok: &[PhotoRecord]) -> Result<usize, String> {
    let db = nevtelen_arcok_atvetele(rekordok, &minta.index_fajl).map_err(|h| h.to_string())?;
    usize::try_from(db).map_err(|hiba| hiba.to_string())
}

fn mezo<T: std::fmt::Debug>(ertek: Option<T>) -> String {
    ertek.map_or_else(|| "-".to_string(), |ertek| format!("{ertek:?}"))
}

/// Az arctábla sorai a mérőszkript `_sorok` alakjában.
fn sorok(index_fajl: &Path) -> Result<Vec<String>, String> {
    let kapcsolat = Connection::open(index_fajl).map_err(|hiba| hiba.to_string())?;
    let mut lekerdezes = kapcsolat
        .prepare(
            "SELECT k.nev_keres, f.rect_left, f.rect_top, f.rect_right, f.rect_bottom, f.det_conf,
                f.right_eye_x + f.right_eye_y + f.left_eye_x + f.left_eye_y + f.nose_x + f.nose_y
                + f.mouth_right_x + f.mouth_right_y + f.mouth_left_x + f.mouth_left_y,
                f.state, f.source, f.person_name, f.suggested_name, f.group_id, f.embedding
             FROM face f JOIN kepek k ON k.id = f.photo_id
             ORDER BY k.nev_keres, f.source, f.rect_left, f.rect_top, f.id",
        )
        .map_err(|hiba| hiba.to_string())?;
    let sorok = lekerdezes
        .query_map([], |sor| {
            let mut mezok = vec![sor.get::<_, String>(0)?];
            for oszlop in 1..7 {
                mezok.push(format!("{:?}", sor.get::<_, f64>(oszlop)?));
            }
            mezok.push(sor.get(7)?);
            mezok.push(sor.get(8)?);
            for oszlop in [9, 10] {
                mezok.push(
                    sor.get::<_, Option<String>>(oszlop)?
                        .unwrap_or_else(|| "-".into()),
                );
            }
            mezok.push(mezo(sor.get::<_, Option<i64>>(11)?));
            mezok.push(mezo(sor.get::<_, Option<Vec<u8>>>(12)?));
            Ok(mezok.join("|"))
        })
        .map_err(|hiba| hiba.to_string())?
        .collect::<Result<Vec<_>, _>>()
        .map_err(|hiba| hiba.to_string())?;
    Ok(sorok)
}

fn szovegsorok(kapcsolat: &Connection, lekerdezes: &str) -> Result<Vec<String>, rusqlite::Error> {
    let mut lekerdezes = kapcsolat.prepare(lekerdezes)?;
    let sorok = lekerdezes.query_map([], |sor| sor.get::<_, String>(0))?;
    sorok.collect()
}

/// Az arctáblák oszlopai, idegen kulcsai és saját indexei a mérőszkript `_sema` alakjában.
fn sema(index_fajl: &Path) -> Result<Vec<String>, String> {
    let kapcsolat = Connection::open(index_fajl).map_err(|hiba| hiba.to_string())?;
    let mut eredmeny = Vec::new();
    for tabla in ["face", "face_group"] {
        for lekerdezes in [
            format!(
                "SELECT '{tabla}|' || name || '|' || type || '|' || \"notnull\" || '|'
                    || COALESCE(dflt_value, '-') || '|' || pk
                 FROM pragma_table_info('{tabla}') ORDER BY cid"
            ),
            format!(
                "SELECT '{tabla}|fk|' || \"from\" || '|' || \"table\" || '|' || \"to\" || '|'
                    || on_delete
                 FROM pragma_foreign_key_list('{tabla}') ORDER BY id"
            ),
            format!(
                "SELECT '{tabla}|index|' || l.name || '|'
                    || (SELECT group_concat(name, ',') FROM
                        (SELECT name FROM pragma_index_info(l.name) ORDER BY seqno))
                 FROM pragma_index_list('{tabla}') AS l WHERE l.origin = 'c' ORDER BY l.name"
            ),
        ] {
            eredmeny.extend(szovegsorok(&kapcsolat, &lekerdezes).map_err(|hiba| hiba.to_string())?);
        }
    }
    Ok(eredmeny)
}

#[test]
fn a_db3_nevtelen_arcai_a_picasapy_szerint_kerulnek_az_indexbe() -> Result<(), String> {
    let minta = minta("arc-atvetel")?;
    let rekordok = minden_rekord(&minta.mappa);

    assert_eq!(atvesz(&minta, &rekordok)?, meres::PICASAPY_ELSO_DB);
    assert_eq!(sorok(&minta.index_fajl)?, meres::PICASAPY_ELSO_SOROK);

    assert_eq!(atvesz(&minta, &rekordok)?, meres::PICASAPY_ISMETELT_DB);
    assert_eq!(sorok(&minta.index_fajl)?, meres::PICASAPY_ISMETELT_SOROK);

    let nevesitett = [rekord(&minta.mappa, "a.jpg", A_NEVESITETT)];
    assert_eq!(atvesz(&minta, &nevesitett)?, meres::PICASAPY_NEVESITETT_DB);
    assert_eq!(sorok(&minta.index_fajl)?, meres::PICASAPY_NEVESITETT_SOROK);

    let atnevezett = [
        rekord(&minta.mappa, "a.jpg", A_NEVESITETT),
        rekord(&minta.mappa, "b.jpg", B_ARCOK),
    ];
    assert_eq!(atvesz(&minta, &atnevezett)?, meres::PICASAPY_ATNEVEZETT_DB);
    assert_eq!(sorok(&minta.index_fajl)?, meres::PICASAPY_ATNEVEZETT_SOROK);

    let ketszer = [
        rekord(&minta.mappa, "b.jpg", B_ARCOK),
        rekord(&minta.mappa, "b.jpg", A_ARCOK),
    ];
    assert_eq!(atvesz(&minta, &ketszer)?, meres::PICASAPY_KETSZER_DB);
    assert_eq!(sorok(&minta.index_fajl)?, meres::PICASAPY_KETSZER_SOROK);
    Ok(())
}

#[test]
fn az_arcok_ujraolvasas_utan_megmaradnak_a_torolt_kepei_eltunnek() -> Result<(), String> {
    let minta = minta("arc-ujraolvasas")?;
    atvesz(&minta, &minden_rekord(&minta.mappa))?;

    frissit(&minta.index_fajl, &minta.mappa)?;
    assert_eq!(sorok(&minta.index_fajl)?, meres::PICASAPY_UJRAOLVASAS_SOROK);

    fs::write(minta.mappa.join("a.jpg"), jpeg(500, 100, 1)).map_err(|hiba| hiba.to_string())?;
    ido_beallit(&minta.mappa.join("a.jpg"), 1_000_000_000)?;
    fs::remove_file(minta.mappa.join("c.jpg")).map_err(|hiba| hiba.to_string())?;
    frissit(&minta.index_fajl, &minta.mappa)?;
    assert_eq!(sorok(&minta.index_fajl)?, meres::PICASAPY_MODOSULT_SOROK);
    Ok(())
}

#[test]
fn ismeretlen_arc_nelkul_az_indexet_meg_sem_nyitja() -> Result<(), String> {
    let gy = TesztMappa::uj("arc-nelkul")?;
    let index_fajl = gy.join("index.sqlite");
    let rekordok = [rekord(&gy, "a.jpg", A_NEVESITETT)];

    let db = nevtelen_arcok_atvetele(&rekordok, &index_fajl).map_err(|hiba| hiba.to_string())?;

    assert_eq!(db, 0);
    assert!(!index_fajl.exists());
    Ok(())
}

#[test]
fn az_uj_index_arctablai_a_picasapy_szerkezetet_kovetik() -> Result<(), String> {
    let gy = TesztMappa::uj("arc-sema")?;
    let index_fajl = gy.join("index.sqlite");
    drop(Index::megnyit(&index_fajl).map_err(|hiba| hiba.to_string())?);

    assert_eq!(sema(&index_fajl)?, meres::PICASAPY_ARC_SEMA);
    Ok(())
}

#[test]
fn a_hatos_index_adatvesztes_nelkul_kapja_meg_az_arctablakat() -> Result<(), String> {
    let minta = minta("arc-migracio")?;
    sql(
        &minta.index_fajl,
        "UPDATE kepek SET taken_at_override = '2020-01-02T03:04:05' WHERE nev_keres = 'a.jpg';
         INSERT INTO album_timeline_dates (token, date) VALUES ('nyar', '2020-01-02T03:04:05');
         DROP TABLE face;
         DROP TABLE face_group;
         PRAGMA user_version = 6;",
    )?;

    let index = Index::megnyit(&minta.index_fajl).map_err(|hiba| hiba.to_string())?;

    let kapcsolat = Connection::open(&minta.index_fajl).map_err(|hiba| hiba.to_string())?;
    let verzio = kapcsolat
        .query_row("PRAGMA user_version", [], |sor| sor.get::<_, i64>(0))
        .map_err(|hiba| hiba.to_string())?;
    assert_eq!(verzio, pr_index::SHEMA_VERZIO);
    let megmaradt = szovegsorok(
        &kapcsolat,
        "SELECT nev_keres || '|' || COALESCE(taken_at_override, '-') FROM kepek ORDER BY 1",
    )
    .map_err(|hiba| hiba.to_string())?;
    assert_eq!(
        megmaradt,
        [
            "a.jpg|2020-01-02T03:04:05",
            "b.jpg|-",
            "c.jpg|-",
            "d.jpg|-",
            "v.mp4|-"
        ]
    );
    assert_eq!(
        index
            .idorend_albumdatumok()
            .map_err(|hiba| hiba.to_string())?,
        vec![("nyar".to_string(), "2020-01-02T03:04:05".to_string())]
    );
    assert_eq!(sema(&minta.index_fajl)?, meres::PICASAPY_ARC_SEMA);
    let mut regi = minta.index_fajl.as_os_str().to_os_string();
    regi.push(".regi");
    assert!(!PathBuf::from(regi).exists(), "az index félre lett téve");
    Ok(())
}

#[test]
fn a_hianyos_arctablaju_indexet_felreteszi() -> Result<(), String> {
    let gy = TesztMappa::uj("arc-hianyos")?;
    let index_fajl = gy.join("index.sqlite");
    drop(Index::megnyit(&index_fajl).map_err(|hiba| hiba.to_string())?);
    sql(&index_fajl, "ALTER TABLE face DROP COLUMN suggested_name;")?;

    drop(Index::megnyit(&index_fajl).map_err(|hiba| hiba.to_string())?);

    let mut regi = index_fajl.as_os_str().to_os_string();
    regi.push(".regi");
    assert!(PathBuf::from(regi).exists());
    assert_eq!(sema(&index_fajl)?, meres::PICASAPY_ARC_SEMA);
    Ok(())
}
