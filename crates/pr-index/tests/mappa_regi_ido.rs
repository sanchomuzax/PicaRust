//! 1970 előtti módosítási idő a bejárástól az index mindhárom olvasójáig. Az elvárt értékek a
//! PicasaPy (f344ecf32) valódi `sync_tree` és `sorted_folder_rows` kimenetéből származnak.

use std::fs;
use std::path::{Path, PathBuf};

use pr_index::{
    mappa_rendezes::{rendezett_mappa_sorok, MappaRendezesiSor},
    Index,
};
use pr_scan::fa_beolvas;

#[path = "mappa_segedek/idozona.rs"]
mod idozona;
mod mappa_segedek;

use idozona::rogzitett_idozonaban;
use mappa_segedek::{ido_beallit, TesztMappa};

const KEPEK: [(&str, &str, &[u8], i128); 6] = [
    ("egesz", "regi.jpg", b"kep", -2_000_000_000),
    ("tort", "tort.jpg", b"kep", -1_500_000_000),
    ("ket-regi", "a.jpg", b"x", -10_000_000_000),
    ("ket-regi", "b.jpg", b"xx", -9_000_000_000),
    ("vegyes", "a.jpg", b"x", -315_619_200_000_000_000),
    ("vegyes", "b.jpg", b"xx", 1_700_000_000_000_000_000),
];

fn indexelt_konyvtar(gy: &Path) -> Result<(Index, PathBuf), String> {
    let konyvtar = gy.join("konyvtar");
    for (mappa, nev, bajtok, mtime_ns) in KEPEK {
        let mappa = konyvtar.join(mappa);
        fs::create_dir_all(&mappa).map_err(|hiba| hiba.to_string())?;
        fs::write(mappa.join(nev), bajtok).map_err(|hiba| hiba.to_string())?;
        ido_beallit(&mappa.join(nev), mtime_ns)?;
    }
    let mut index = Index::megnyit(&gy.join("index.sqlite")).map_err(|hiba| hiba.to_string())?;
    index
        .frissit(&fa_beolvas(&konyvtar))
        .map_err(|hiba| hiba.to_string())?;
    Ok((index, konyvtar))
}

fn sorok(index: &Index) -> Result<Vec<MappaRendezesiSor>, String> {
    index
        .mappa_rendezesi_sorok(false)
        .map_err(|hiba| hiba.to_string())
}

fn datumok(index: &Index) -> Result<Vec<(String, Option<String>)>, String> {
    Ok(sorok(index)?
        .into_iter()
        .map(|sor| (sor.nev, sor.datum))
        .collect())
}

fn vart_datumok(datumok: [&str; 4]) -> Vec<(String, Option<String>)> {
    ["egesz", "ket-regi", "tort", "vegyes"]
        .into_iter()
        .zip(datumok)
        .map(|(nev, datum)| (nev.to_string(), Some(datum.to_string())))
        .collect()
}

#[test]
fn ugyanaz_az_1970_elotti_kep_mindharom_olvasoban_elojeles() -> Result<(), String> {
    let gy = TesztMappa::uj("regi-olvasok")?;
    let (index, konyvtar) = indexelt_konyvtar(&gy)?;
    let album = konyvtar.join("egesz");
    assert!(index.figyelmeztetesek().is_empty());

    let kepek = index.kepek(&album).map_err(|hiba| hiba.to_string())?;
    let bongeszes = index
        .kepek_bongeszeshez(&album)
        .map_err(|hiba| hiba.to_string())?;
    let mappasorok = sorok(&index)?;
    let talalatok = index.keres("regi.jpg").map_err(|hiba| hiba.to_string())?;

    assert_eq!(
        kepek.iter().map(|kep| kep.mtime_ns).collect::<Vec<_>>(),
        [-2_000_000_000]
    );
    assert_eq!(
        bongeszes.iter().map(|kep| kep.mtime_ns).collect::<Vec<_>>(),
        [-2_000_000_000]
    );
    assert_eq!(
        mappasorok
            .iter()
            .map(|sor| (
                sor.nev.as_str(),
                sor.kep_db,
                sor.osszmeret,
                sor.utolso_valtozas
            ))
            .collect::<Vec<_>>(),
        [
            ("egesz", 1, 3, -2_000_000_000),
            ("ket-regi", 2, 3, -9_000_000_000),
            ("tort", 1, 3, -1_500_000_000),
            ("vegyes", 2, 3, 1_700_000_000_000_000_000),
        ]
    );
    assert!(talalatok
        .iter()
        .any(|kep| kep.ut == album.join("regi.jpg") && kep.mtime_ns == -2_000_000_000));
    assert_eq!(
        rendezett_mappa_sorok(&mappasorok, "changed", false)
            .into_iter()
            .map(|sor| sor.nev)
            .collect::<Vec<_>>(),
        ["vegyes", "tort", "egesz", "ket-regi"]
    );
    Ok(())
}

#[test]
fn az_1970_elotti_kep_csak_valodi_idovaltozasra_modosul() -> Result<(), String> {
    let gy = TesztMappa::uj("regi-frissites")?;
    let (mut index, konyvtar) = indexelt_konyvtar(&gy)?;
    let foto = konyvtar.join("egesz/regi.jpg");

    let valtozatlan = index
        .frissit(&fa_beolvas(&konyvtar))
        .map_err(|hiba| hiba.to_string())?;
    ido_beallit(&foto, -3_000_000_000)?;
    let modositott = index
        .frissit(&fa_beolvas(&konyvtar))
        .map_err(|hiba| hiba.to_string())?;

    assert_eq!(
        (valtozatlan.uj, valtozatlan.modosult, valtozatlan.torolt),
        (0, 0, 0)
    );
    assert_eq!(
        (modositott.uj, modositott.modosult, modositott.torolt),
        (0, 1, 0)
    );
    let kepek = index
        .kepek(&konyvtar.join("egesz"))
        .map_err(|hiba| hiba.to_string())?;
    assert_eq!(kepek[0].mtime_ns, -3_000_000_000);
    Ok(())
}

#[test]
fn a_szamitott_datum_utc_idozonaban_a_meres_szerinti() -> Result<(), String> {
    rogzitett_idozonaban(
        "a_szamitott_datum_utc_idozonaban_a_meres_szerinti",
        "UTC0",
        || {
            let gy = TesztMappa::uj("regi-datum-utc")?;
            let (index, _) = indexelt_konyvtar(&gy)?;
            assert_eq!(
                datumok(&index)?,
                vart_datumok([
                    "1969-12-31T23:59:58",
                    "1969-12-31T23:59:50",
                    "1969-12-31T23:59:59",
                    "1960-01-01T00:00:00",
                ])
            );
            Ok(())
        },
    )
}

#[test]
fn a_szamitott_datum_helyi_ido_nem_utc_idozonaban_is() -> Result<(), String> {
    // UTC+5:45, nyári időszámítás nélkül
    rogzitett_idozonaban(
        "a_szamitott_datum_helyi_ido_nem_utc_idozonaban_is",
        "TST-05:45",
        || {
            let gy = TesztMappa::uj("regi-datum-helyi")?;
            let (index, _) = indexelt_konyvtar(&gy)?;
            assert_eq!(
                datumok(&index)?,
                vart_datumok([
                    "1970-01-01T05:44:58",
                    "1970-01-01T05:44:50",
                    "1970-01-01T05:44:59",
                    "1960-01-01T05:45:00",
                ])
            );
            Ok(())
        },
    )
}
