use std::fs;
use std::path::{Path, PathBuf};

use pr_index::{
    mappa_rendezes::{rendezett_mappa_sorok, MappaRendezesiSor},
    Index,
};
use pr_scan::{fa_beolvas, Foto, Mappa};

mod picasapy_minta {
    include!("orak/picasapy_mappa_rendezes_minta.rs");
}

#[path = "mappa_segedek/idozona.rs"]
mod idozona;
mod mappa_segedek;

use idozona::rogzitett_idozonaban;
use mappa_segedek::{ido_beallit, TesztMappa};

type KepMinta<'a> = (&'a str, u64, i128, bool);
type MappaMinta<'a> = (&'a str, Option<&'a str>, &'a [KepMinta<'a>]);

fn regi_ut(fajl: &Path) -> PathBuf {
    let mut regi = fajl.as_os_str().to_os_string();
    regi.push(".regi");
    PathBuf::from(regi)
}

fn letrehozott_mappa(
    gyoker: &Path,
    relativ_ut: &str,
    datum: Option<&str>,
    kepek: &[(&str, u64, i128, bool)],
) -> Result<Mappa, String> {
    let ut = gyoker.join(relativ_ut);
    fs::create_dir_all(&ut).map_err(|hiba| hiba.to_string())?;
    let mut ini = String::from("[Picasa]\n");
    if let Some(datum) = datum {
        ini.push_str(&format!("date={datum}\n"));
    } else {
        ini.push_str("P2category=Folders on Disk\n");
    }
    ini.push('\n');

    let mut fotok = Vec::new();
    for (nev, meret, mtime_ns, rejtett) in kepek {
        let foto_ut = ut.join(nev);
        fs::write(&foto_ut, vec![b'x'; *meret as usize]).map_err(|hiba| hiba.to_string())?;
        ido_beallit(&foto_ut, *mtime_ns)?;
        if *rejtett {
            ini.push_str(&format!("[{nev}]\nhidden=yes\n\n"));
        }
        fotok.push(Foto {
            ut: foto_ut,
            meret: *meret,
            mtime_ns: *mtime_ns,
        });
    }
    fs::write(ut.join(".picasa.ini"), ini).map_err(|hiba| hiba.to_string())?;
    let nev = ut
        .file_name()
        .map(|nev| nev.to_string_lossy().into_owned())
        .unwrap_or_default();
    Ok(Mappa { ut, nev, fotok })
}

fn bemeneti_mintak(gyoker: &Path) -> Result<Vec<Mappa>, String> {
    let mintak: &[MappaMinta<'_>] = &[
        (
            "10-album",
            Some("2024-01-01"),
            &[("kep.jpg", 10, 1_700_000_010_000_000_000, false)],
        ),
        (
            "Beta",
            Some("2022-03-04"),
            &[("kep.jpg", 10, 1_700_000_020_000_000_000, false)],
        ),
        (
            "beta",
            Some("2022-03-04"),
            &[("kep.jpg", 10, 1_700_000_020_000_000_000, false)],
        ),
        (
            "Árvíz",
            Some("2020-05-06"),
            &[("kep.jpg", 6, 1_700_000_030_000_000_000, false)],
        ),
        (
            "árvíz",
            Some("2020-05-06"),
            &[("kep.jpg", 6, 1_700_000_030_000_000_000, false)],
        ),
        (
            "csoport/dupla",
            Some("2021-02-03"),
            &[("kep.jpg", 5, 1_700_000_040_000_000_000, false)],
        ),
        (
            "csoport\\dupla",
            Some("2021-02-03"),
            &[("kep.jpg", 5, 1_700_000_040_000_000_000, false)],
        ),
        ("ures/alpha", None, &[]),
        ("ures\\beta", None, &[]),
        (
            "datum-nelkul",
            None,
            &[("kep.jpg", 8, 1_700_000_100_000_000_000, false)],
        ),
        (
            "szamitott-datum",
            None,
            &[("kep.jpg", 7, 1_704_067_200_000_000_000, false)],
        ),
        (
            "modositott-kep",
            None,
            &[("kep.jpg", 7, 1_704_067_200_000_000_000, false)],
        ),
        (
            "kezi-kepdatum",
            None,
            &[("kep.jpg", 6, 1_704_067_200_000_000_000, false)],
        ),
        (
            "rejtett-kep",
            Some("2023-07-08"),
            &[
                ("lathato.jpg", 4, 1_700_000_050_000_000_000, false),
                ("rejtett.jpg", 9, 1_700_000_060_000_000_000, true),
            ],
        ),
        (
            "csak-rejtett",
            Some("2023-07-08"),
            &[("rejtett.jpg", 13, 1_700_000_070_000_000_000, true)],
        ),
        (
            "rejtett-mappa",
            Some("2024-01-01"),
            &[("kep.jpg", 11, 1_700_000_080_000_000_000, false)],
        ),
        (
            "Straße",
            Some("2021-02-03"),
            &[("kep.jpg", 5, 1_700_000_040_000_000_000, false)],
        ),
        (
            "STRASSE",
            Some("2021-02-03"),
            &[("kep.jpg", 5, 1_700_000_040_000_000_000, false)],
        ),
        (
            "9-kezd",
            Some("2020-05-06"),
            &[("kep.jpg", 6, 1_700_000_030_000_000_000, false)],
        ),
    ];
    mintak
        .iter()
        .map(|(ut, datum, kepek)| letrehozott_mappa(gyoker, ut, *datum, kepek))
        .collect()
}

fn jpeg_exif_datummal() -> Vec<u8> {
    jpeg_exif_adott_datummal("2024:06:07 08:09:10")
}

fn jpeg_exif_adott_datummal(datum: &str) -> Vec<u8> {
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
    jpeg.extend_from_slice(&[0xff, 0xc0, 0, 11, 8, 0, 1, 0, 1, 1, 1, 0x11, 0]);
    jpeg.extend_from_slice(&[0xff, 0xda, 0, 2]);
    jpeg
}

fn ellenoriz_rendezes(sorok: &[MappaRendezesiSor], gyoker: &Path, elvartak: &[(&str, bool, &str)]) {
    for (mod_nev, forditva, elvart) in elvartak {
        let kapott = rendezett_mappa_sorok(sorok, mod_nev, *forditva)
            .iter()
            .map(|sor| {
                Path::new(&sor.ut)
                    .strip_prefix(gyoker)
                    .map(|ut| ut.to_string_lossy().into_owned())
                    .unwrap_or_else(|_| sor.ut.clone())
            })
            .collect::<Vec<_>>()
            .join("|");
        assert_eq!(kapott, *elvart, "mód: {mod_nev}, fordítva: {forditva}");
    }
}

#[test]
fn mappalista_egyezik_a_picasapy_mert_lathato_es_minden_soraival() -> Result<(), String> {
    // a minta TZ=UTC mellett készült
    rogzitett_idozonaban(
        "mappalista_egyezik_a_picasapy_mert_lathato_es_minden_soraival",
        "UTC0",
        picasapy_minta_proba,
    )
}

fn picasapy_minta_proba() -> Result<(), String> {
    let gy = TesztMappa::uj("oracle")?;
    let fajl = gy.join("index.sqlite");
    let konyvtar = gy.join("konyvtar");
    fs::create_dir_all(&konyvtar).map_err(|hiba| hiba.to_string())?;
    let mut mappak = bemeneti_mintak(&konyvtar)?;
    // a PicasaPy `set_folder_hidden` ugyanezt a sort írja a mappa ini-jébe
    fs::write(
        konyvtar.join("rejtett-mappa/.picasa.ini"),
        "[Picasa]\ndate=2024-01-01\nP2category=Hidden Folders\n",
    )
    .map_err(|hiba| hiba.to_string())?;
    let mut index = Index::megnyit(&fajl).map_err(|hiba| hiba.to_string())?;
    index.frissit(&mappak).map_err(|hiba| hiba.to_string())?;

    let modositott_ut = konyvtar.join("modositott-kep/kep.jpg");
    fs::write(&modositott_ut, b"modositva").map_err(|hiba| hiba.to_string())?;
    ido_beallit(&modositott_ut, 1_706_745_600_000_000_000)?;
    let kezi_ut = konyvtar.join("kezi-kepdatum/kep.jpg");
    let kapcsolat = rusqlite::Connection::open(&fajl).map_err(|hiba| hiba.to_string())?;
    let modositott_sorok = kapcsolat
        .execute(
            "UPDATE kepek
             SET taken_at_override = '2025-02-03T04:05:06'
             WHERE mappa = (SELECT ut FROM mappak WHERE nev = 'kezi-kepdatum')
               AND nev_keres = 'kep.jpg'",
            [],
        )
        .map_err(|hiba| hiba.to_string())?;
    assert_eq!(modositott_sorok, 1);
    drop(kapcsolat);
    fs::write(&kezi_ut, b"modositott").map_err(|hiba| hiba.to_string())?;
    ido_beallit(&kezi_ut, 1_709_251_200_000_000_000)?;
    for mappa in &mut mappak {
        if mappa.nev == "modositott-kep" {
            mappa.fotok[0].meret = 9;
            mappa.fotok[0].mtime_ns = 1_706_745_600_000_000_000;
        } else if mappa.nev == "kezi-kepdatum" {
            mappa.fotok[0].meret = 10;
            mappa.fotok[0].mtime_ns = 1_709_251_200_000_000_000;
        }
    }
    index.frissit(&mappak).map_err(|hiba| hiba.to_string())?;

    let kapcsolat = rusqlite::Connection::open(&fajl).map_err(|hiba| hiba.to_string())?;
    kapcsolat
        .execute(
            "UPDATE mappak SET datum = NULL WHERE nev = 'datum-nelkul'",
            [],
        )
        .map_err(|hiba| hiba.to_string())?;
    drop(kapcsolat);

    let lathato = index
        .mappa_rendezesi_sorok(false)
        .map_err(|hiba| hiba.to_string())?;
    let minden = index
        .mappa_rendezesi_sorok(true)
        .map_err(|hiba| hiba.to_string())?;
    let relativer = |sor: &MappaRendezesiSor| {
        Path::new(&sor.ut)
            .strip_prefix(&konyvtar)
            .map(|ut| ut.to_string_lossy().into_owned())
            .unwrap_or_else(|_| sor.ut.clone())
    };
    let vart_lathato = picasapy_minta::lathato_sorok();
    let vart_minden = picasapy_minta::minden_sorok();
    assert!(lathato.windows(2).all(|sorok| sorok[0].ut < sorok[1].ut));
    assert!(minden.windows(2).all(|sorok| sorok[0].ut < sorok[1].ut));
    assert_eq!(lathato.len(), vart_lathato.len());
    assert_eq!(minden.len(), vart_minden.len());
    for (kapott, vart) in lathato.iter().zip(vart_lathato.iter()) {
        assert_eq!(relativer(kapott), vart.ut);
        assert_eq!(kapott.nev, vart.nev);
        assert_eq!(
            (
                kapott.kep_db,
                &kapott.datum,
                kapott.osszmeret,
                kapott.utolso_valtozas
            ),
            (
                vart.kep_db,
                &vart.datum,
                vart.osszmeret,
                vart.utolso_valtozas
            )
        );
    }
    for (kapott, vart) in minden.iter().zip(vart_minden.iter()) {
        assert_eq!(relativer(kapott), vart.ut);
        assert_eq!(kapott.nev, vart.nev);
        assert_eq!(
            (
                kapott.kep_db,
                &kapott.datum,
                kapott.osszmeret,
                kapott.utolso_valtozas
            ),
            (
                vart.kep_db,
                &vart.datum,
                vart.osszmeret,
                vart.utolso_valtozas
            )
        );
    }
    ellenoriz_rendezes(&lathato, &konyvtar, picasapy_minta::LATHATO_KIMENETEK);
    ellenoriz_rendezes(&minden, &konyvtar, picasapy_minta::MINDEN_KIMENETEK);

    index.frissit(&mappak).map_err(|hiba| hiba.to_string())?;
    let frissites_utan = index
        .mappa_rendezesi_sorok(false)
        .map_err(|hiba| hiba.to_string())?;
    assert!(!frissites_utan.iter().any(|sor| sor.nev == "rejtett-mappa"));

    let kapcsolat = rusqlite::Connection::open(&fajl).map_err(|hiba| hiba.to_string())?;
    let tipusok = kapcsolat
        .query_row(
            "SELECT typeof(meret), typeof(mtime_ns) FROM kepek LIMIT 1",
            [],
            |sor| Ok((sor.get::<_, String>(0)?, sor.get::<_, String>(1)?)),
        )
        .map_err(|hiba| hiba.to_string())?;
    assert_eq!(tipusok, ("integer".to_string(), "integer".to_string()));
    Ok(())
}

#[test]
fn mappalista_ures_es_egyetlen_sora_is_egyezik_a_meressel() -> Result<(), String> {
    let gy = TesztMappa::uj("ures-es-egyetlen")?;
    let fajl = gy.join("index.sqlite");
    let konyvtar = gy.join("konyvtar");
    fs::create_dir_all(&konyvtar).map_err(|hiba| hiba.to_string())?;
    let egy = letrehozott_mappa(
        &konyvtar,
        "egy",
        Some("2025-01-02"),
        &[("kep.jpg", 2, 1_700_000_090_000_000_000, false)],
    )?;
    let mut index = Index::megnyit(&fajl).map_err(|hiba| hiba.to_string())?;
    index.frissit(&[egy]).map_err(|hiba| hiba.to_string())?;
    let sorok = index
        .mappa_rendezesi_sorok(false)
        .map_err(|hiba| hiba.to_string())?;
    assert_eq!(sorok.len(), picasapy_minta::egyetlen_sor().len());
    let vart = &picasapy_minta::egyetlen_sor()[0];
    assert_eq!(sorok[0].nev, vart.nev);
    assert_eq!(sorok[0].kep_db, vart.kep_db);
    assert_eq!(sorok[0].datum, vart.datum);
    assert_eq!(sorok[0].osszmeret, vart.osszmeret);
    assert_eq!(sorok[0].utolso_valtozas, vart.utolso_valtozas);
    ellenoriz_rendezes(&sorok, &konyvtar, picasapy_minta::EGYETLEN_KIMENETEK);

    index.frissit(&[]).map_err(|hiba| hiba.to_string())?;
    let ures = index
        .mappa_rendezesi_sorok(false)
        .map_err(|hiba| hiba.to_string())?;
    assert_eq!(ures, picasapy_minta::ures_sorok());
    ellenoriz_rendezes(&ures, &konyvtar, picasapy_minta::URES_KIMENETEK);
    Ok(())
}

#[test]
fn mappalista_exif_datuma_lesz_a_mappa_datuma_ini_datum_nelkul() -> Result<(), String> {
    let gy = TesztMappa::uj("exif-datum")?;
    let fajl = gy.join("index.sqlite");
    let album = gy.join("album");
    fs::create_dir_all(&album).map_err(|hiba| hiba.to_string())?;
    fs::write(
        album.join(".picasa.ini"),
        "[Picasa]\nP2category=Folders on Disk\n",
    )
    .map_err(|hiba| hiba.to_string())?;
    fs::write(album.join("foto.jpg"), jpeg_exif_datummal()).map_err(|hiba| hiba.to_string())?;
    let mut index = Index::megnyit(&fajl).map_err(|hiba| hiba.to_string())?;
    index
        .frissit(&fa_beolvas(&album))
        .map_err(|hiba| hiba.to_string())?;

    let sorok = index
        .mappa_rendezesi_sorok(false)
        .map_err(|hiba| hiba.to_string())?;

    assert_eq!(sorok.len(), 1);
    assert_eq!(sorok[0].datum.as_deref(), Some("2024-06-07T08:09:10"));
    Ok(())
}

#[test]
fn mappalista_ini_nelkuli_datuma_a_legregebbi_kepdatum() -> Result<(), String> {
    let gy = TesztMappa::uj("legregebbi-datum")?;
    let fajl = gy.join("index.sqlite");
    let album = gy.join("album");
    fs::create_dir_all(&album).map_err(|hiba| hiba.to_string())?;
    for (nev, datum) in [
        ("kesobbi.jpg", "2024:06:08 08:09:10"),
        ("korabbi.jpg", "2024:06:07 08:09:10"),
    ] {
        fs::write(album.join(nev), jpeg_exif_adott_datummal(datum))
            .map_err(|hiba| hiba.to_string())?;
    }
    let mut index = Index::megnyit(&fajl).map_err(|hiba| hiba.to_string())?;
    index
        .frissit(&fa_beolvas(&album))
        .map_err(|hiba| hiba.to_string())?;

    let sorok = index
        .mappa_rendezesi_sorok(false)
        .map_err(|hiba| hiba.to_string())?;

    assert_eq!(sorok[0].datum.as_deref(), Some("2024-06-07T08:09:10"));
    Ok(())
}

#[test]
fn mappalista_harmas_schemaverzio_v2_ujraepitest_ellenoriz() -> Result<(), String> {
    let gy = TesztMappa::uj("schema-v3")?;
    let fajl = gy.join("index.sqlite");
    drop(Index::megnyit(&fajl).map_err(|hiba| hiba.to_string())?);
    let kapcsolat = rusqlite::Connection::open(&fajl).map_err(|hiba| hiba.to_string())?;
    let verzio = kapcsolat
        .query_row("PRAGMA user_version", [], |sor| sor.get::<_, i64>(0))
        .map_err(|hiba| hiba.to_string())?;
    let oszlopok = kapcsolat
        .prepare("PRAGMA table_info(mappak)")
        .map_err(|hiba| hiba.to_string())?
        .query_map([], |sor| sor.get::<_, String>(1))
        .map_err(|hiba| hiba.to_string())?
        .collect::<Result<Vec<_>, _>>()
        .map_err(|hiba| hiba.to_string())?;
    assert_eq!(verzio, pr_index::SHEMA_VERZIO);
    assert_eq!(
        oszlopok,
        ["ut", "nev", "datum", "has_ini", "hidden", "unread"].map(str::to_string)
    );
    kapcsolat
        .pragma_update(None, "user_version", 2_i64)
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
fn mappalista_elso_lataskori_fajlidot_tartja_meg_modositaskor() -> Result<(), String> {
    rogzitett_idozonaban(
        "mappalista_elso_lataskori_fajlidot_tartja_meg_modositaskor",
        "UTC0",
        || {
            let gy = TesztMappa::uj("first-seen-mtime")?;
            let fajl = gy.join("index.sqlite");
            let album = gy.join("album");
            fs::create_dir_all(&album).map_err(|hiba| hiba.to_string())?;
            let foto = album.join("kep.jpg");
            fs::write(&foto, b"eredeti").map_err(|hiba| hiba.to_string())?;
            ido_beallit(&foto, 1_704_067_200_000_000_000)?;
            let mut index = Index::megnyit(&fajl).map_err(|hiba| hiba.to_string())?;
            index
                .frissit(&fa_beolvas(&album))
                .map_err(|hiba| hiba.to_string())?;

            fs::write(&foto, b"modositott").map_err(|hiba| hiba.to_string())?;
            ido_beallit(&foto, 1_709_251_200_000_000_000)?;
            index
                .frissit(&fa_beolvas(&album))
                .map_err(|hiba| hiba.to_string())?;

            let sorok = index
                .mappa_rendezesi_sorok(false)
                .map_err(|hiba| hiba.to_string())?;
            assert_eq!(sorok.len(), 1);
            assert_eq!(sorok[0].datum.as_deref(), Some("2024-01-01T00:00:00"));
            assert_eq!(sorok[0].utolso_valtozas, 1_709_251_200_000_000_000);

            let kapcsolat = rusqlite::Connection::open(&fajl).map_err(|hiba| hiba.to_string())?;
            let (mtime_ns, first_seen): (i64, Option<i64>) = kapcsolat
                .query_row(
                    "SELECT mtime_ns, first_seen_mtime_ns FROM kepek LIMIT 1",
                    [],
                    |sor| Ok((sor.get(0)?, sor.get(1)?)),
                )
                .map_err(|hiba| hiba.to_string())?;
            assert_eq!(mtime_ns, 1_709_251_200_000_000_000);
            assert_eq!(first_seen, Some(1_704_067_200_000_000_000));
            Ok(())
        },
    )
}

#[test]
fn mappalista_kezi_kepdatumot_elonyben_reszesiti_es_megorzi() -> Result<(), String> {
    rogzitett_idozonaban(
        "mappalista_kezi_kepdatumot_elonyben_reszesiti_es_megorzi",
        "UTC0",
        || {
            let gy = TesztMappa::uj("taken-at-override")?;
            let fajl = gy.join("index.sqlite");
            let album = gy.join("album");
            fs::create_dir_all(&album).map_err(|hiba| hiba.to_string())?;
            let foto = album.join("foto.jpg");
            fs::write(&foto, jpeg_exif_adott_datummal("2022:03:04 05:06:07"))
                .map_err(|hiba| hiba.to_string())?;
            ido_beallit(&foto, 1_704_067_200_000_000_000)?;
            let mut index = Index::megnyit(&fajl).map_err(|hiba| hiba.to_string())?;
            index
                .frissit(&fa_beolvas(&album))
                .map_err(|hiba| hiba.to_string())?;

            let kapcsolat = rusqlite::Connection::open(&fajl).map_err(|hiba| hiba.to_string())?;
            kapcsolat
                .execute(
                    "UPDATE kepek SET taken_at_override = '2025-05-06T07:08:09'",
                    [],
                )
                .map_err(|hiba| hiba.to_string())?;
            drop(kapcsolat);

            fs::write(&foto, jpeg_exif_adott_datummal("2023:03:04 05:06:07"))
                .map_err(|hiba| hiba.to_string())?;
            ido_beallit(&foto, 1_709_251_200_000_000_000)?;
            index
                .frissit(&fa_beolvas(&album))
                .map_err(|hiba| hiba.to_string())?;

            let sorok = index
                .mappa_rendezesi_sorok(false)
                .map_err(|hiba| hiba.to_string())?;
            assert_eq!(sorok.len(), 1);
            assert_eq!(sorok[0].datum.as_deref(), Some("2025-05-06T07:08:09"));

            let kapcsolat = rusqlite::Connection::open(&fajl).map_err(|hiba| hiba.to_string())?;
            let feluliras: Option<String> = kapcsolat
                .query_row("SELECT taken_at_override FROM kepek LIMIT 1", [], |sor| {
                    sor.get(0)
                })
                .map_err(|hiba| hiba.to_string())?;
            assert_eq!(feluliras.as_deref(), Some("2025-05-06T07:08:09"));
            Ok(())
        },
    )
}
