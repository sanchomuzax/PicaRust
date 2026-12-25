//! Videó exportja (#738), a PicasaPy `export/exporter.py` `_export_one` ága szerint: az
//! „Első képkocka” rádiónál JPEG a kockából, a „Teljes film” rádiónál a fájl bájthű másolata.

use std::io::Write;
use std::path::{Path, PathBuf};

use image::RgbImage;
use pr_scan::fajltipusok::{media_fajta, Fajta};

use super::{atomikusan, egyedi_cel, jpeg, kicsinyitve, masol, vizjel};
use super::{Beallitasok, MinosegFokozat};

pub(super) fn video_e(forras: &Path) -> bool {
    media_fajta(forras) == Some(Fajta::Video)
}

pub(super) fn exportal(
    forras: &Path,
    cel: &Path,
    torzs: &str,
    b: &Beallitasok,
) -> Result<PathBuf, String> {
    if !b.film_teljes {
        // olvashatatlan kockánál (pl. nincs ffmpeg) a PicasaPy is a teljes fájlt másolja
        if let Ok(kocka) = pr_thumbs::belyegkep::dekodol_tajolva(forras, u16::MAX) {
            return kocka_mentese(kocka, cel, torzs, b);
        }
    }
    let kiterj = forras.extension().unwrap_or_default().to_string_lossy();
    let cel_ut = egyedi_cel(cel, torzs, &kiterj);
    masol(forras, &cel_ut)?;
    Ok(cel_ut)
}

fn kocka_mentese(
    kocka: RgbImage,
    cel: &Path,
    torzs: &str,
    b: &Beallitasok,
) -> Result<PathBuf, String> {
    let mut kep = kicsinyitve(kocka, b.max_meret);
    vizjel::alkalmaz(&mut kep, b.vizjel.as_deref());
    // Automatikus fokozatban nincs forrás-JPEG, amelyet követni lehetne: 85 marad
    let minoseg = match b.fokozat {
        MinosegFokozat::Maximalis => jpeg::szabvanyos_parameterek(93, jpeg::Mintavetel::Y444),
        egyeb => jpeg::szabvanyos_parameterek(egyeb.minoseg(), jpeg::Mintavetel::Y420),
    };
    let puffer = jpeg::kodol(&kep, &minoseg)?;
    let cel_ut = egyedi_cel(cel, torzs, "jpg");
    atomikusan(&cel_ut, |fajl| {
        fajl.write_all(&puffer).map_err(|e| e.to_string())
    })?;
    Ok(cel_ut)
}

#[cfg(test)]
#[path = "exportalas_film_tesztek.rs"]
mod tesztek;
