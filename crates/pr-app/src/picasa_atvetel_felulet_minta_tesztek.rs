//! A PicasaPy-mérés db3-mintája (`tests/picasa_atvetel_ini_picasapy.py` ugyanezt építi).

use std::path::Path;

const CREATION: u64 = 132_537_600_000_000_000;
const MODIFIED: u64 = 132_537_700_000_000_000;

fn pmp_oszlop(tipus: u16, ertekek: &[Vec<u8>]) -> Result<Vec<u8>, String> {
    let mut adat = Vec::new();
    adat.extend_from_slice(&0x3fcccccd_u32.to_le_bytes());
    adat.extend_from_slice(&tipus.to_le_bytes());
    adat.extend_from_slice(&0x1332_u16.to_le_bytes());
    adat.extend_from_slice(&2_u32.to_le_bytes());
    adat.extend_from_slice(&tipus.to_le_bytes());
    adat.extend_from_slice(&0x1332_u16.to_le_bytes());
    adat.extend_from_slice(
        &u32::try_from(ertekek.len())
            .map_err(|hiba| hiba.to_string())?
            .to_le_bytes(),
    );
    for ertek in ertekek {
        adat.extend_from_slice(ertek);
        if matches!(tipus, 0x00 | 0x06) {
            adat.push(0);
        }
    }
    Ok(adat)
}

fn szovegek(ertekek: &[&str]) -> Vec<Vec<u8>> {
    ertekek
        .iter()
        .map(|ertek| ertek.as_bytes().to_vec())
        .collect()
}

fn thumbindex(windows_gyoker: &str) -> Result<Vec<u8>, String> {
    let bejegyzesek = [
        (windows_gyoker, u32::MAX, 1_u32, 1_u8),
        ("a.jpg", 0, 2, 1),
        ("b.jpg", 0, 2, 1),
        ("D:\\masik\\c.jpg", u32::MAX, 2, 1),
        ("c.mp4", 0, 3, 1),
    ];
    let mut adat = Vec::new();
    adat.extend_from_slice(&0x4046_6666_u32.to_le_bytes());
    adat.extend_from_slice(
        &u32::try_from(bejegyzesek.len())
            .map_err(|hiba| hiba.to_string())?
            .to_le_bytes(),
    );
    for (nev, szulo, fajta, ervenyes) in bejegyzesek {
        adat.extend_from_slice(nev.as_bytes());
        adat.push(0);
        adat.extend_from_slice(&CREATION.to_le_bytes());
        adat.extend_from_slice(&MODIFIED.to_le_bytes());
        adat.extend_from_slice(&0_u32.to_le_bytes());
        adat.extend_from_slice(&fajta.to_le_bytes());
        adat.push(0);
        adat.push(ervenyes);
        adat.extend_from_slice(&szulo.to_le_bytes());
    }
    Ok(adat)
}

/// A minta fájljai (név, bájtok) a megadott helyi fotógyökérrel, a Wine `Z:` meghajtójának alakjában
/// (így mérte a PicasaPy).
pub(super) fn minta_fajlok(fotogyoker: &str) -> Result<Vec<(String, Vec<u8>)>, String> {
    minta_fajlok_tarolt_gyokerrel(&format!(
        "Z:\\{}",
        fotogyoker.trim_start_matches('/').replace('/', "\\")
    ))
}

/// A futtatott importhoz: Windowson a Picasa a valódi helyi utat tárolja, és a motor azt
/// változatlanul veszi át (PicasaPy `remap.py`); Linuxon a Wine `Z:` meghajtója a gyökérre mutat.
fn helyi_minta_fajlok(fotogyoker: &str) -> Result<Vec<(String, Vec<u8>)>, String> {
    if cfg!(windows) {
        minta_fajlok_tarolt_gyokerrel(fotogyoker)
    } else {
        minta_fajlok(fotogyoker)
    }
}

fn minta_fajlok_tarolt_gyokerrel(windows_gyoker: &str) -> Result<Vec<(String, Vec<u8>)>, String> {
    let mut fajlok = vec![("thumbindex.db".to_string(), thumbindex(windows_gyoker)?)];
    for (nev, ertekek, tipus) in [
        ("caption", ["", "Tópart", "", "kívül", ""], 0x00),
        ("tags", ["", "tópart, nyaralás", "", "", ""], 0x06),
        ("geoview", ["", "x", "", "", ""], 0x00),
        (
            "deferredregion",
            ["", "rect64(1234567890abcdef),Kiss Anna;", "", "", ""],
            0x00,
        ),
    ] {
        fajlok.push((
            format!("imagedata_{nev}.pmp"),
            pmp_oszlop(tipus, &szovegek(&ertekek))?,
        ));
    }
    for (nev, ertekek) in [
        ("lat", [0.0_f64, 47.4979, 0.0, 0.0, 0.0]),
        ("long", [0.0_f64, 19.0402, 0.0, 0.0, 0.0]),
    ] {
        let nyers = ertekek
            .iter()
            .map(|ertek| ertek.to_le_bytes().to_vec())
            .collect::<Vec<_>>();
        fajlok.push((format!("imagedata_{nev}.pmp"), pmp_oszlop(0x02, &nyers)?));
    }
    Ok(fajlok)
}

/// A mintát a `db3` mappába írja; a fotók a `fotogyoker` mappában vannak (a=jpg, b=jpg, c=mp4).
pub(super) fn picasapy_meres_minta_ir(db3: &Path, fotogyoker: &Path) -> Result<(), String> {
    for (nev, bajtok) in helyi_minta_fajlok(&fotogyoker.to_string_lossy())? {
        std::fs::write(db3.join(nev), bajtok).map_err(|hiba| hiba.to_string())?;
    }
    Ok(())
}

/// Az a.jpg-n egy ismeretlen (`ffffffffffffffff`) arc a db3 `deferredface` oszlopában (#442).
pub(super) fn nevtelen_arc_oszlop_ir(db3: &Path) -> Result<(), String> {
    let ertekek = ["", "rect64(1000200040008000),ffffffffffffffff;", "", "", ""];
    std::fs::write(
        db3.join("imagedata_deferredface.pmp"),
        pmp_oszlop(0x00, &szovegek(&ertekek))?,
    )
    .map_err(|hiba| hiba.to_string())
}
