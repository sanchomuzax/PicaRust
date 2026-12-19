//! A rögzített albumdátum és az azonos dátumú kártyák névsorrendje a PicasaPy-val összevetve (#404).
//!
//! Az elvárt értékeket a `tests/idorend_albumdatum_meres.py` a valódi PicasaPy futtatásával írta a
//! mellette álló táblába; itt ugyanaz a három lépés fut le a PicaRust teljes beolvasási útján.

use std::path::{Path, PathBuf};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use super::{tartalom, FRISS_TOKEN};
use crate::albumlista::AlbumLista;
use crate::albumok_olvasas::AlbumForras;
use crate::idorend::{IdorendDatum, IdorendModell, Szupercsoportok};

const MERES: &str = include_str!("../tests/idorend_albumdatum_meres.tsv");

/// A mért tábla adott nevű sorai, mezőkre bontva (a név nélkül).
fn mert(nev: &str) -> impl Iterator<Item = Vec<&'static str>> + '_ {
    MERES
        .lines()
        .filter_map(|sor| sor.split_once('\t'))
        .filter(move |(elso, _)| *elso == nev)
        .map(|(_, tobbi)| tobbi.split('\t').collect())
}

fn hexabol(szoveg: &str) -> Result<Vec<u8>, String> {
    (0..szoveg.len() / 2)
        .map(|i| u8::from_str_radix(&szoveg[2 * i..2 * i + 2], 16).map_err(|h| h.to_string()))
        .collect()
}

fn fajlido(fajl: &Path, ido: SystemTime) -> Result<(), String> {
    std::fs::File::options()
        .write(true)
        .open(fajl)
        .and_then(|f| f.set_modified(ido))
        .map_err(|h| h.to_string())
}

/// A mérő mintaképtára; eldobáskor törlődik.
struct Keptar {
    alap: PathBuf,
    gyoker: PathBuf,
}

impl Keptar {
    fn uj(nev: &str) -> Result<Self, String> {
        let alap = Path::new(env!("CARGO_MANIFEST_DIR"))
            .ancestors()
            .nth(2)
            .ok_or("nem található a munkafa gyökere")?
            .join(".tmp")
            .join(format!("pr-404-{nev}-{}", std::process::id()));
        if alap.exists() {
            std::fs::remove_dir_all(&alap).map_err(|h| h.to_string())?;
        }
        let gyoker = alap.join("keptar");
        std::fs::create_dir_all(alap.join("gyorstar")).map_err(|h| h.to_string())?;
        let exif = hexabol(mert("exif").next().ok_or("exif")?[0])?;
        for sor in mert("kep") {
            let [ut, ido] = sor[..] else {
                return Err("hibás képsor".to_string());
            };
            let fajl = gyoker.join(ut);
            std::fs::create_dir_all(fajl.parent().ok_or("mappa nélküli kép")?)
                .map_err(|h| h.to_string())?;
            let bajtok: &[u8] = if ut.ends_with("exif.jpg") {
                &exif
            } else {
                b"ures-kep"
            };
            std::fs::write(&fajl, bajtok).map_err(|h| h.to_string())?;
            let ido = ido.parse().map_err(|_| "hibás fájlidő")?;
            fajlido(&fajl, UNIX_EPOCH + Duration::from_secs(ido))?;
        }
        Ok(Self { alap, gyoker })
    }

    /// A lépés `.picasa.ini` fájljai, lépésenként más módosítási idővel.
    fn lepes(&self, lepes: &str) -> Result<(), String> {
        for sor in mert("ini").filter(|sor| sor[0] == lepes) {
            let [_, mappa, hexa] = sor[..] else {
                return Err("hibás ini-sor".to_string());
            };
            let fajl = self.gyoker.join(mappa).join(".picasa.ini");
            std::fs::write(&fajl, hexabol(hexa)?).map_err(|h| h.to_string())?;
            let sorszam: u64 = lepes.parse().map_err(|_| "hibás lépés")?;
            fajlido(
                &fajl,
                UNIX_EPOCH + Duration::from_secs(1_700_000_000 + sorszam),
            )?;
        }
        Ok(())
    }

    /// A kártyák (azonosító, név, nap) hármasai a modell sorrendjében, a friss album nélkül.
    fn kartyak(
        &self,
        forras: &[pr_index::mappa_rendezes::MappaRendezesiSor],
        albumok: &AlbumLista,
    ) -> Result<Vec<(String, String, String)>, String> {
        let most = IdorendDatum::uj(2026, 12, 8);
        let modell = IdorendModell::uj(
            1,
            tartalom(
                &super::tesztek::oldalsav_sorai(forras, albumok),
                albumok,
                most,
            )
            .forrasok,
            &Szupercsoportok::repository_bol([]),
        )
        .map_err(|hiba| hiba.to_string())?;
        // Windowson a mappaazonosító a rendszer elválasztójával épül
        let gyoker = format!(
            "{}{}",
            self.gyoker.to_string_lossy(),
            std::path::MAIN_SEPARATOR
        );
        Ok(modell
            .kartyak()
            .iter()
            .filter(|k| !k.azonosito().ends_with(FRISS_TOKEN))
            .map(|k| {
                let nap = k.datum().map_or_else(String::new, |d| {
                    format!("{:04}-{:02}-{:02}", d.ev(), d.ho(), d.nap())
                });
                (k.azonosito().replace(&gyoker, ""), k.nev().to_string(), nap)
            })
            .collect())
    }
}

impl Drop for Keptar {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.alap);
    }
}

fn vart(lepes: &str) -> Vec<(String, String, String)> {
    mert("kartya")
        .filter(|sor| sor[0] == lepes)
        .map(|sor| (sor[1].into(), sor[2].into(), sor[3].into()))
        .collect()
}

#[test]
fn a_kartya_datuma_bovites_es_torles_utan_sem_mozdul() -> Result<(), String> {
    let keptar = Keptar::uj("rogzites")?;
    keptar.lepes("1")?;
    let mappak = pr_scan::fa_beolvas(&keptar.gyoker);
    let mut forras = AlbumForras::uj(&keptar.alap.join("gyorstar"));
    let (sorok, albumok, _) = forras.olvas(&mappak);
    assert_eq!(keptar.kartyak(&sorok, &albumok)?, vart("1"), "1. lépés");

    for lepes in ["2", "3"] {
        keptar.lepes(lepes)?;
        let albumok = forras
            .frissites(&mappak, false)
            .ok_or("az ini változására nem jött új albumlista")?;
        assert_eq!(
            keptar.kartyak(&sorok, &albumok)?,
            vart(lepes),
            "{lepes}. lépés"
        );
    }

    // újraindítás után is a tárolt dátum él
    let (sorok, albumok, _) = AlbumForras::uj(&keptar.alap.join("gyorstar")).olvas(&mappak);
    assert_eq!(keptar.kartyak(&sorok, &albumok)?, vart("3"), "újraindítás");
    Ok(())
}
