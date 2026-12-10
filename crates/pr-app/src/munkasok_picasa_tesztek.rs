use std::path::{Path, PathBuf};
use std::sync::mpsc;
use std::time::Duration;

use image::{ImageFormat, Rgb, RgbImage};

use super::super::Eredmeny;
use super::indit_mappak_ujratoltes;

struct Minta {
    gyoker: PathBuf,
}

impl Minta {
    fn uj() -> Result<Self, String> {
        let gyoker = Path::new(env!("CARGO_MANIFEST_DIR"))
            .ancestors()
            .nth(2)
            .ok_or_else(|| "nem található a munkafa gyökere".to_string())?
            .join(".tmp")
            .join(format!("pr-333-mappak-{}", std::process::id()));
        if gyoker.exists() {
            std::fs::remove_dir_all(&gyoker).map_err(|hiba| hiba.to_string())?;
        }
        std::fs::create_dir_all(&gyoker).map_err(|hiba| hiba.to_string())?;
        Ok(Self { gyoker })
    }
}

impl Drop for Minta {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.gyoker);
    }
}

#[test]
fn ujratoltes_a_mentett_watchedfolders_gyokereit_olvassa() -> Result<(), String> {
    let minta = Minta::uj()?;
    let gyorstar = minta.gyoker.join("gyorstar");
    let atvett = minta.gyoker.join("atvett-kepek");
    let album = atvett.join("2025");
    std::fs::create_dir_all(&gyorstar).map_err(|hiba| hiba.to_string())?;
    std::fs::create_dir_all(&album).map_err(|hiba| hiba.to_string())?;
    RgbImage::from_pixel(16, 12, Rgb([22, 88, 140]))
        .save_with_format(album.join("atvett.png"), ImageFormat::Png)
        .map_err(|hiba| hiba.to_string())?;
    let gyoker_szoveg = atvett.to_string_lossy().into_owned();
    let gyokerek = vec![gyoker_szoveg.clone()];
    std::fs::write(
        gyorstar.join("watchedfolders.txt"),
        pr_scan::watched::write_watched_folders(&gyokerek),
    )
    .map_err(|hiba| hiba.to_string())?;

    let (ki, be) = mpsc::channel();
    indit_mappak_ujratoltes(minta.gyoker.clone(), gyorstar, ki);
    let indulo = be
        .recv_timeout(Duration::from_secs(3))
        .map_err(|hiba| format!("nem érkezett meg az új gyökérlista: {hiba}"))?;
    match indulo {
        Eredmeny::InduloBeallitas(adat) => {
            assert_eq!(adat.figyelt_gyokerek, vec![gyoker_szoveg]);
        }
        _ => return Err("az első újratöltési eredmény nem a beállítás volt".to_string()),
    }
    let ujratoltes = be
        .recv_timeout(Duration::from_secs(3))
        .map_err(|hiba| format!("nem érkezett meg az újraolvasott képtár: {hiba}"))?;
    let Eredmeny::MappakUjratoltes(mappak) = ujratoltes else {
        return Err("a második újratöltési eredmény nem a mappafa volt".to_string());
    };
    assert_eq!(mappak.len(), 1);
    assert_eq!(mappak[0].ut, album);
    assert_eq!(mappak[0].fotok.len(), 1);
    assert_eq!(mappak[0].fotok[0].ut, album.join("atvett.png"));
    Ok(())
}
