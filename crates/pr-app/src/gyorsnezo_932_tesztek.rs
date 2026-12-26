//! A képfájllal indított gyorsnéző parancssori útja (#932).

use super::beallitas::Beallitas;
use std::path::PathBuf;

#[test]
fn a_kepfajl_argumentum_a_mappat_es_a_kepet_is_kijeloli() -> Result<(), String> {
    let kep = PathBuf::from("fotok").join("nyar").join("a.jpg");
    let beallitas = Beallitas::ertelmez([kep.to_string_lossy().into_owned()])?;

    assert_eq!(beallitas.gyoker, PathBuf::from("fotok").join("nyar"));
    assert!(beallitas.gyoker_megadva);
    assert_eq!(beallitas.gyorsnezo_kep, Some(kep));
    Ok(())
}
