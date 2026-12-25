//! A figyelt gyökér mint a takarítás bizonyítéka (#719): az üres vagy hiányzó gyökér alatt a
//! függő olvasott sorok megmaradnak, ahogy a PicasaPy `_gyoker_baja` szabálya előírja.

use super::tesztek_664::{fuggo_sorok, fuggoben_ir, Gyoker};
use super::AlbumForras;
use crate::munkasok::INDEX_FAJL;
use std::path::{Path, PathBuf};

fn figyelt_lista(gyorstar: &Path, utak: &[&Path]) -> Result<(), String> {
    std::fs::create_dir_all(gyorstar).map_err(|hiba| hiba.to_string())?;
    let lista: Vec<String> = utak
        .iter()
        .map(|ut| ut.to_string_lossy().into_owned())
        .collect();
    std::fs::write(
        gyorstar.join("watchedfolders.txt"),
        pr_scan::watched::write_watched_folders(&lista),
    )
    .map_err(|hiba| hiba.to_string())
}

fn tetelek(mappak: &[PathBuf]) -> Vec<(PathBuf, Vec<PathBuf>)> {
    mappak
        .iter()
        .map(|mappa| (mappa.clone(), vec![mappa.join("k.jpg")]))
        .collect()
}

/// A lecsatolt hálózati meghajtó helyén üres mappa marad: a gyökér, a közvetlen gyereke és a
/// mélyebb mappa sora sem veszhet el; ha a gyökérben újra van tartalom, a takarítás folytatódik.
#[test]
fn ures_figyelt_gyoker_alatt_a_fuggo_sorok_maradnak_719() -> Result<(), String> {
    let gyoker = Gyoker::uj()?;
    let megmarado = gyoker.mappa("keptar/megmarado")?;
    let (keptar, nas) = (gyoker.0.join("keptar"), gyoker.0.join("nas"));
    std::fs::create_dir_all(&nas).map_err(|hiba| hiba.to_string())?;
    let gyorstar = gyoker.0.join("gyorstar");
    figyelt_lista(&gyorstar, &[&keptar, &nas])?;
    let index_ut = gyorstar.join(INDEX_FAJL);
    AlbumForras::uj_gyokerrel(&gyorstar, &keptar, false).olvas(std::slice::from_ref(&megmarado));

    let mappak = [nas.clone(), nas.join("2025"), nas.join("2025/nyar")];
    fuggoben_ir(&index_ut, &tetelek(&mappak))?;
    AlbumForras::uj_gyokerrel(&gyorstar, &keptar, false).olvas(std::slice::from_ref(&megmarado));
    let maradt: Vec<PathBuf> = fuggo_sorok(&index_ut).into_iter().map(|s| s.0).collect();
    assert_eq!(maradt, mappak, "az üres gyökér alatt sor veszett el");

    std::fs::create_dir_all(nas.join("2026")).map_err(|hiba| hiba.to_string())?;
    AlbumForras::uj_gyokerrel(&gyorstar, &keptar, false).olvas(&[megmarado]);
    assert_eq!(
        fuggo_sorok(&index_ut),
        Vec::new(),
        "a takarítás nem folytatódott"
    );
    Ok(())
}

/// A külön figyelt, éppen hiányzó mappa akkor sem kizárt, ha a képtár felől nézve egy
/// névszűrőn fennakadó `temp` mappa alatt ül.
#[test]
fn a_temp_alatti_kulon_figyelt_gyoker_sora_marad_719() -> Result<(), String> {
    let gyoker = Gyoker::uj()?;
    let megmarado = gyoker.mappa("keptar/megmarado")?;
    let keptar = gyoker.0.join("keptar");
    let meghajto = keptar.join("temp/usb");
    let gyorstar = gyoker.0.join("gyorstar");
    figyelt_lista(&gyorstar, &[&keptar, &meghajto])?;
    let index_ut = gyorstar.join(INDEX_FAJL);
    AlbumForras::uj_gyokerrel(&gyorstar, &keptar, false).olvas(std::slice::from_ref(&megmarado));

    let (marad, kizart) = (meghajto.join("2025"), keptar.join("temp/masik"));
    fuggoben_ir(&index_ut, &tetelek(&[marad.clone(), kizart]))?;
    AlbumForras::uj_gyokerrel(&gyorstar, &keptar, false).olvas(&[megmarado]);
    let maradt: Vec<PathBuf> = fuggo_sorok(&index_ut).into_iter().map(|s| s.0).collect();
    assert_eq!(maradt, [marad]);
    Ok(())
}

/// A lecsatoláskor eltűnő csatolási pont maga is figyelt gyökér: a saját sora is marad.
#[test]
fn a_hianyzo_figyelt_gyoker_sajat_sora_is_marad_719() -> Result<(), String> {
    let gyoker = Gyoker::uj()?;
    let megmarado = gyoker.mappa("keptar/megmarado")?;
    let (keptar, usb) = (gyoker.0.join("keptar"), gyoker.0.join("usb"));
    let gyorstar = gyoker.0.join("gyorstar");
    figyelt_lista(&gyorstar, &[&keptar, &usb])?;
    let index_ut = gyorstar.join(INDEX_FAJL);
    AlbumForras::uj_gyokerrel(&gyorstar, &keptar, false).olvas(std::slice::from_ref(&megmarado));

    fuggoben_ir(&index_ut, &tetelek(&[usb.clone(), keptar.join("torolt")]))?;
    AlbumForras::uj_gyokerrel(&gyorstar, &keptar, false).olvas(&[megmarado]);
    let maradt: Vec<PathBuf> = fuggo_sorok(&index_ut).into_iter().map(|s| s.0).collect();
    assert_eq!(maradt, [usb]);
    Ok(())
}

/// Parancssori gyökérrel indítva a többi figyelt gyökér üres csatolási pontja is védett.
#[test]
fn parancssori_gyokerrel_a_tobbi_figyelt_gyoker_sora_marad_719() -> Result<(), String> {
    let gyoker = Gyoker::uj()?;
    let megmarado = gyoker.mappa("keptar/megmarado")?;
    let (keptar, nas) = (gyoker.0.join("keptar"), gyoker.0.join("nas"));
    std::fs::create_dir_all(&nas).map_err(|hiba| hiba.to_string())?;
    let gyorstar = gyoker.0.join("gyorstar");
    figyelt_lista(&gyorstar, &[&keptar, &nas])?;
    let index_ut = gyorstar.join(INDEX_FAJL);
    AlbumForras::uj_gyokerrel(&gyorstar, &keptar, true).olvas(std::slice::from_ref(&megmarado));

    let mappak = [nas.clone(), nas.join("2025")];
    fuggoben_ir(&index_ut, &tetelek(&mappak))?;
    AlbumForras::uj_gyokerrel(&gyorstar, &keptar, true).olvas(&[megmarado]);
    let maradt: Vec<PathBuf> = fuggo_sorok(&index_ut).into_iter().map(|s| s.0).collect();
    assert_eq!(maradt, mappak);
    Ok(())
}
