//! A lapok neve, mérete és képpontjai a futtatott PicasaPy kimenetéhez (#929).
//! Az eseteket a `crates/pr-app/tests/poszter_kep_picasapy.py` állítja elő.

use std::io::Write;
use std::sync::atomic::AtomicBool;

use super::*;
use crate::kepernyokep::{picasapy_referencia_fajl, png_osszevetese};

const ESETEK: [&str; 5] = [
    "paratlan",
    "negyzet",
    "kicsi_racs",
    "szerkesztett",
    "tajolt",
];

/// Egy eset leírása az `eset.txt` fájlból.
#[derive(Default)]
struct Eset {
    forras: String,
    nagyitas: u32,
    atfedes: bool,
    /// Lapnév, szélesség, magasság a PicasaPy sorrendjében.
    lapok: Vec<(String, u32, u32)>,
}

fn hiba(e: impl std::fmt::Display) -> String {
    e.to_string()
}

fn referencia(eset: &str, fajl: &str) -> Result<PathBuf, String> {
    picasapy_referencia_fajl(&format!("picasapy-poszter/esetek/{eset}/{fajl}"))
}

fn beolvas(nev: &str) -> Result<Eset, String> {
    let leiro = std::fs::read_to_string(referencia(nev, "eset.txt")?).map_err(hiba)?;
    let mut eset = Eset::default();
    for sor in leiro.lines() {
        match sor.split_once('=') {
            Some(("forras", ertek)) => eset.forras = ertek.to_owned(),
            Some(("nagyitas", ertek)) => eset.nagyitas = ertek.parse().map_err(hiba)?,
            Some(("atfedes", ertek)) => eset.atfedes = ertek == "1",
            Some(("lap", ertek)) => {
                let mut reszek = ertek.split(' ');
                let (Some(lap), Some(szel), Some(mag)) =
                    (reszek.next(), reszek.next(), reszek.next())
                else {
                    return Err(format!("hibás lapsor: {sor}"));
                };
                let (szel, mag) = (szel.parse().map_err(hiba)?, mag.parse().map_err(hiba)?);
                eset.lapok.push((lap.to_owned(), szel, mag));
            }
            _ => return Err(format!("ismeretlen sor: {sor}")),
        }
    }
    Ok(eset)
}

#[test]
fn a_lapok_neve_merete_es_kepe_a_futtatott_picasapy_lapjai() -> Result<(), String> {
    for nev in ESETEK {
        let eset = beolvas(nev)?;
        let mappa =
            std::env::temp_dir().join(format!("poszter-929-eset-{nev}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&mappa);
        std::fs::create_dir_all(&mappa).map_err(hiba)?;
        let forras = mappa.join(&eset.forras);
        std::fs::copy(referencia(nev, &eset.forras)?, &forras).map_err(hiba)?;
        if nev == "szerkesztett" {
            std::fs::copy(referencia(nev, "ini.txt")?, mappa.join(".picasa.ini")).map_err(hiba)?;
        }
        let megszakitas = AtomicBool::new(false);
        let utak = poszter_keszit(
            &forras,
            eset.nagyitas,
            eset.atfedes,
            &megszakitas,
            &mut |_, _| {},
        )?;
        let nevek: Vec<String> = utak
            .iter()
            .filter_map(|ut| ut.file_name())
            .map(|n| n.to_string_lossy().into_owned())
            .collect();
        let vart_nevek: Vec<&str> = eset.lapok.iter().map(|(n, ..)| n.as_str()).collect();
        assert_eq!(nevek, vart_nevek, "{nev}");
        let (mut legtobb, mut osszes_legtobb) = (0, 1);
        for (ut, (lap, szel, mag)) in utak.iter().zip(&eset.lapok) {
            let minta = referencia(nev, &format!("lapok/{lap}"))?;
            let elteres = png_osszevetese(ut, &minta, 32)?;
            assert_eq!(
                (elteres.szelesseg, elteres.magassag),
                (*szel, *mag),
                "{nev}"
            );
            if elteres.eltero_pixel * osszes_legtobb >= legtobb * elteres.osszes_pixel {
                (legtobb, osszes_legtobb) = (elteres.eltero_pixel, elteres.osszes_pixel);
            }
            assert!(
                elteres.eltero_pixel * 20 <= elteres.osszes_pixel,
                "{nev}/{lap}: {}/{} képpont eltér",
                elteres.eltero_pixel,
                elteres.osszes_pixel
            );
        }
        writeln!(
            std::io::stdout(),
            "MERES: eset-{nev} lapok={} kuszob=32 legnagyobb_eltero={legtobb}/{osszes_legtobb}",
            utak.len()
        )
        .map_err(hiba)?;
        std::fs::remove_dir_all(&mappa).map_err(hiba)?;
    }
    Ok(())
}
