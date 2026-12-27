//! A képfájllal indított gyorsnéző parancssori útja (#932).

use super::beallitas::{inditasi_celok, Beallitas};
use crate::kepernyokep::racs_tesztek::TesztMappa;
use std::path::PathBuf;

#[test]
fn a_fajl_mappa_tobb_es_hianyzo_argumentum_picasapy_szerint_fut() -> Result<(), String> {
    let alap = TesztMappa::uj("932-inditas")?;
    let mappa = alap.0.join("kepek");
    std::fs::create_dir_all(&mappa).map_err(|hiba| hiba.to_string())?;
    for nev in ["a.jpg", "b.png"] {
        std::fs::write(mappa.join(nev), b"tesztkep").map_err(|hiba| hiba.to_string())?;
    }
    let mappa = mappa.canonicalize().map_err(|hiba| hiba.to_string())?;
    let kep = mappa.join("a.jpg");
    let celszamitas = inditasi_celok(&[PathBuf::from("a.jpg")], &mappa);
    assert_eq!(celszamitas.0, Some(kep.clone()), "puszta fájlnév");
    let url = if cfg!(windows) {
        PathBuf::from(format!(
            "file:///{}",
            kep.display().to_string().replace('\\', "/")
        ))
    } else {
        PathBuf::from(format!("file://{}", kep.display()))
    };
    assert_eq!(
        inditasi_celok(&[url], &mappa).0,
        Some(kep.clone()),
        "file URL"
    );

    // a képfájl nem parancssori gyökér: a mappája nem írhatja át a képtárat és az indexet
    let beallitas = Beallitas::ertelmez([kep.to_string_lossy().into_owned()])?;
    assert!(!beallitas.gyoker_megadva);
    assert_ne!(beallitas.gyoker, mappa);
    assert_eq!(beallitas.gyorsnezo_kep, Some(kep.clone()));

    let megadva = Beallitas::ertelmez([
        "--gyoker".to_owned(),
        mappa.to_string_lossy().into_owned(),
        kep.to_string_lossy().into_owned(),
    ])?;
    assert_eq!(megadva.gyoker, mappa);
    assert!(megadva.gyoker_megadva);
    assert_eq!(megadva.gyorsnezo_kep, Some(kep));

    let mappas = Beallitas::ertelmez([mappa.to_string_lossy().into_owned()])?;
    assert_eq!(mappas.gyoker, mappa);
    assert_eq!(mappas.gyorsnezo_kep, None);

    let tobb = Beallitas::ertelmez([
        mappa.join("nincs.jpg").to_string_lossy().into_owned(),
        mappa.join("b.png").to_string_lossy().into_owned(),
        mappa.join("a.jpg").to_string_lossy().into_owned(),
    ])?;
    assert_eq!(tobb.gyorsnezo_kep, Some(mappa.join("b.png")));

    let hianyzo = Beallitas::ertelmez([mappa.join("nincs.jpg").to_string_lossy().into_owned()])?;
    assert_eq!(hianyzo.gyorsnezo_kep, None);
    Ok(())
}
