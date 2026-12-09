use std::ops::Deref;
use std::path::{Path, PathBuf};

use pr_scan::fajltipusok::{Csoport, CSOPORTOK};
use pr_scan::{fa_beolvas_kikapcsolt_csoportokkal, Mappa};

include!("adatok/picasapy_bejaras_meres.rs");

struct TesztFa(PathBuf);

impl TesztFa {
    fn uj() -> Result<Self, String> {
        let munkafa = Path::new(env!("CARGO_MANIFEST_DIR"))
            .ancestors()
            .nth(2)
            .ok_or_else(|| "nem talalhato a munkafa gyokere".to_string())?;
        let ut = munkafa
            .join(".tmp")
            .join(format!("picarust-bejaras-{}", std::process::id()));
        if ut.exists() {
            std::fs::remove_dir_all(&ut).map_err(|e| e.to_string())?;
        }
        std::fs::create_dir_all(&ut).map_err(|e| e.to_string())?;
        Ok(Self(ut))
    }
}

impl Deref for TesztFa {
    type Target = Path;

    fn deref(&self) -> &Self::Target {
        &self.0
    }
}

impl Drop for TesztFa {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

fn fa_epitese(gyoker: &Path) -> Result<(), String> {
    for relativis_ut in [
        "ures",
        "csak_nem_media/melyebb/ures",
        "csak_video/also/ures",
    ] {
        std::fs::create_dir_all(gyoker.join(relativis_ut)).map_err(|e| e.to_string())?;
    }
    for relativis_ut in [
        "kep.jpg",
        "klip.mp4",
        "csak_video/klip.mp4",
        "csak_video/also/csak_mov.mov",
        "csak_raw/nyers.nef",
        "csak_bmp/kep.bmp",
        "vegyes/lathato.jpg",
        "vegyes/kikapcsolt.mp4",
        "vegyes/also/csak_video.mp4",
        "csak_nem_media/olvasd.txt",
        "csak_nem_media/melyebb/egyeb.bin",
    ] {
        let ut = gyoker.join(relativis_ut);
        if let Some(szulo) = ut.parent() {
            std::fs::create_dir_all(szulo).map_err(|e| e.to_string())?;
        }
        std::fs::write(ut, b"x").map_err(|e| e.to_string())?;
    }
    Ok(())
}

fn kimenet(mappak: &[Mappa], gyoker: &Path) -> Result<String, String> {
    let mut sorok = Vec::new();
    for mappa in mappak {
        let relativis_ut = mappa.ut.strip_prefix(gyoker).map_err(|e| e.to_string())?;
        let relativis_ut = if relativis_ut.as_os_str().is_empty() {
            ".".to_string()
        } else {
            relativis_ut.to_string_lossy().replace('\\', "/")
        };
        let fajlok = mappa
            .fotok
            .iter()
            .filter_map(|foto| foto.ut.file_name())
            .map(|nev| nev.to_string_lossy())
            .collect::<Vec<_>>()
            .join(",");
        sorok.push(format!("{relativis_ut}|{fajlok}"));
    }
    sorok.sort();
    Ok(sorok.join("\n"))
}

#[test]
fn bejaras_kikapcsolt_csoportokkal_egyezik_a_futtatott_picasapy_meressel() -> Result<(), String> {
    assert_eq!(
        CSOPORTOK.map(Csoport::nev).as_slice(),
        PICASAPY_BEJARAS_CSOPORTOK,
        "a csoportnevek vagy sorrendjük eltér a futtatott PicasaPy-tól"
    );
    let beallitasok: [(&str, &[Csoport]); 5] = [
        ("alap", &[]),
        ("filmek", &[Csoport::Filmek]),
        ("videok", &[Csoport::Filmek, Csoport::Quicktime]),
        ("raw", &[Csoport::Raw]),
        ("bmp", &[Csoport::Bmp]),
    ];
    assert_eq!(beallitasok.len(), PICASAPY_BEJARAS_MERES.len());

    let gyoker = TesztFa::uj()?;
    fa_epitese(&gyoker)?;
    for (index, (nev, kikapcsolt)) in beallitasok.iter().enumerate() {
        let (vart_nev, vart_kikapcsolt, vart_kimenet) = PICASAPY_BEJARAS_MERES[index];
        assert_eq!(*nev, vart_nev);
        assert_eq!(
            kikapcsolt
                .iter()
                .map(|csoport| csoport.nev())
                .collect::<Vec<_>>(),
            vart_kikapcsolt
        );
        let mappak = fa_beolvas_kikapcsolt_csoportokkal(&gyoker, kikapcsolt);
        assert_eq!(
            kimenet(&mappak, &gyoker)?,
            vart_kimenet,
            "eltérő bejárási eredmény: beállítás={nev}"
        );
    }
    Ok(())
}
