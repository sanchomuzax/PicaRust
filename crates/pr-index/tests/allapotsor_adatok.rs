//! Az alsó állapotsor képenkénti adatai (#377): méret, felvételi idő, a befagyasztott fájlidő
//! helyi időben, felbontás és a `.picasa.ini` kulcsszavai. A szabály a PicasaPy `photo_dates`,
//! `photo_date` és `_info_datum` függvényéé: a kézi képdátum az EXIF előtt, a fájlidő az első
//! látáskori.

use std::fs;
use std::path::{Path, PathBuf};

use pr_index::{AllapotAdat, Index};
use pr_scan::fa_beolvas;
use rusqlite::Connection;

#[path = "mappa_segedek/idozona.rs"]
mod idozona;
mod mappa_segedek;

use idozona::rogzitett_idozonaban;
use mappa_segedek::{ido_beallit, TesztMappa};

/// 2025-03-15 20:00 UTC: UTC+5:45-ben már március 16.
const ESTI_IDO_NS: i128 = 1_742_068_800_000_000_000;
/// 2026-07-01 12:00 UTC.
const KESOBBI_IDO_NS: i128 = 1_782_907_200_000_000_000;

/// Egy minimális JPEG, amelynek csak a `DateTimeOriginal` EXIF-mezője van.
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
    // 3 képpont széles és 2 magas, hogy a két oldal felcserélése kiderüljön
    jpeg.extend_from_slice(&[0xff, 0xc0, 0, 11, 8, 0, 2, 0, 3, 1, 1, 0x11, 0]);
    jpeg.extend_from_slice(&[0xff, 0xda, 0, 2]);
    jpeg
}

fn ir(fajl: &Path, tartalom: &[u8]) -> Result<(), String> {
    fs::write(fajl, tartalom).map_err(|hiba| hiba.to_string())
}

fn frissit(index: &mut Index, konyvtar: &Path) -> Result<(), String> {
    index
        .frissit(&fa_beolvas(konyvtar))
        .map(|_| ())
        .map_err(|hiba| hiba.to_string())
}

/// Az adatok fájlnév szerint rendezve.
fn adatok(index: &Index) -> Result<Vec<(String, AllapotAdat)>, String> {
    let mut sorok: Vec<(String, AllapotAdat)> = index
        .allapot_adatok()
        .map_err(|hiba| hiba.to_string())?
        .into_iter()
        .map(|(ut, adat): (PathBuf, AllapotAdat)| {
            let nev = ut
                .file_name()
                .map(|nev| nev.to_string_lossy().into_owned())
                .unwrap_or_default();
            (nev, adat)
        })
        .collect();
    sorok.sort_by(|bal, jobb| bal.0.cmp(&jobb.0));
    Ok(sorok)
}

#[test]
fn a_felveteli_ido_a_kezi_datumot_tartja_elonyben_es_a_kulcsszo_az_inibol_jon() -> Result<(), String>
{
    let gy = TesztMappa::uj("allapot-felvetel")?;
    let konyvtar = gy.join("konyvtar");
    let album = konyvtar.join("album");
    fs::create_dir_all(&album).map_err(|hiba| hiba.to_string())?;
    let exif = jpeg_exif_datummal("2024:06:07 08:09:10");
    ir(&album.join("exif.jpg"), &exif)?;
    ir(&album.join("kezi.jpg"), &exif)?;
    ir(&album.join("sima.jpg"), b"nincs exif")?;
    ir(
        &album.join(".picasa.ini"),
        "[sima.jpg]\r\nkeywords=tó,nyár\r\n".as_bytes(),
    )?;
    let fajl = gy.join("index.sqlite");
    let mut index = Index::megnyit(&fajl).map_err(|hiba| hiba.to_string())?;
    frissit(&mut index, &konyvtar)?;
    Connection::open(&fajl)
        .and_then(|kapcsolat| {
            kapcsolat.execute(
                "UPDATE kepek SET taken_at_override = '2001-02-03T04:05:06' \
                 WHERE nev_keres = 'kezi.jpg'",
                [],
            )
        })
        .map_err(|hiba| hiba.to_string())?;

    let kapott = adatok(&index)?;

    let reszek: Vec<_> = kapott
        .iter()
        .map(|(nev, adat)| {
            (
                nev.as_str(),
                adat.meret,
                adat.felveteli_ido.as_deref(),
                (adat.szelesseg, adat.magassag),
                adat.kulcsszavak.as_deref(),
            )
        })
        .collect();
    let exif_meret = exif.len() as u64;
    assert_eq!(
        reszek,
        vec![
            (
                "exif.jpg",
                exif_meret,
                Some("2024-06-07T08:09:10"),
                (Some(3), Some(2)),
                None
            ),
            (
                "kezi.jpg",
                exif_meret,
                Some("2001-02-03T04:05:06"),
                (Some(3), Some(2)),
                None
            ),
            ("sima.jpg", 10, None, (None, None), Some("tó,nyár")),
        ]
    );
    Ok(())
}

#[test]
fn a_fajlido_az_elso_latasbol_helyi_idoben_jon() -> Result<(), String> {
    // UTC+5:45, nyári időszámítás nélkül
    rogzitett_idozonaban(
        "a_fajlido_az_elso_latasbol_helyi_idoben_jon",
        "TST-05:45",
        || {
            let gy = TesztMappa::uj("allapot-fajlnap")?;
            let konyvtar = gy.join("konyvtar");
            let album = konyvtar.join("album");
            fs::create_dir_all(&album).map_err(|hiba| hiba.to_string())?;
            let kep = album.join("kep.jpg");
            ir(&kep, b"kep")?;
            ido_beallit(&kep, ESTI_IDO_NS)?;
            let mut index =
                Index::megnyit(&gy.join("index.sqlite")).map_err(|hiba| hiba.to_string())?;
            frissit(&mut index, &konyvtar)?;
            // a későbbi módosítás nem írja át a befagyasztott időt
            ido_beallit(&kep, KESOBBI_IDO_NS)?;
            frissit(&mut index, &konyvtar)?;

            let kapott = adatok(&index)?;

            assert_eq!(
                kapott
                    .iter()
                    .map(|(_, adat)| (adat.fajl_ido.as_deref(), adat.fajl_ido_pozitiv))
                    .collect::<Vec<_>>(),
                vec![(Some("2025-03-16T01:45:00"), true)]
            );
            Ok(())
        },
    )
}

#[test]
fn a_korszak_kezdetere_allitott_fajlido_nem_pozitiv() -> Result<(), String> {
    let gy = TesztMappa::uj("allapot-nulla")?;
    let konyvtar = gy.join("konyvtar");
    let album = konyvtar.join("album");
    fs::create_dir_all(&album).map_err(|hiba| hiba.to_string())?;
    let kep = album.join("kep.jpg");
    ir(&kep, b"kep")?;
    ido_beallit(&kep, 0)?;
    let mut index = Index::megnyit(&gy.join("index.sqlite")).map_err(|hiba| hiba.to_string())?;
    frissit(&mut index, &konyvtar)?;

    let kapott = adatok(&index)?;

    // az összesítő ettől még ír napot (PicasaPy `photo_date`), az egyképes sor nem
    assert_eq!(
        kapott
            .iter()
            .map(|(_, adat)| (adat.fajl_ido.is_some(), adat.fajl_ido_pozitiv))
            .collect::<Vec<_>>(),
        vec![(true, false)]
    );
    Ok(())
}
