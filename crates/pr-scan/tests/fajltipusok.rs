use std::ops::Deref;
use std::path::{Path, PathBuf};

use pr_scan::fajltipusok::{
    kikapcsolt_kiterjesztesek, media_fajta, media_fajta_engedelyezessel, Csoport, Fajta, CSOPORTOK,
};
use pr_scan::{fa_beolvas, fa_beolvas_kikapcsolt_csoportokkal};

include!("adatok/picasapy_fajltipusok_meres.rs");

struct TesztMappa(PathBuf);

impl TesztMappa {
    fn uj(nev: &str) -> Result<Self, String> {
        let munkafa = Path::new(env!("CARGO_MANIFEST_DIR"))
            .ancestors()
            .nth(2)
            .ok_or_else(|| "nem található a munkafa gyökere".to_string())?;
        let ut = munkafa
            .join(".tmp")
            .join(format!("picarust-fajltipusok-{nev}-{}", std::process::id()));
        if ut.exists() {
            std::fs::remove_dir_all(&ut).map_err(|e| e.to_string())?;
        }
        std::fs::create_dir_all(&ut).map_err(|e| e.to_string())?;
        Ok(Self(ut))
    }
}

impl Deref for TesztMappa {
    type Target = Path;

    fn deref(&self) -> &Self::Target {
        &self.0
    }
}

impl Drop for TesztMappa {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

fn kod(fajta: Option<Fajta>) -> char {
    match fajta {
        None => '-',
        Some(Fajta::Foto) => 'p',
        Some(Fajta::Nyers) => 'r',
        Some(Fajta::Video) => 'v',
    }
}

#[test]
fn fajltipusok_meresi_tabla_minden_fajlnevet_es_kikapcsolasi_kombinaciot_ellenoriz() {
    assert_eq!(
        CSOPORTOK.map(Csoport::nev),
        PICASAPY_MERES_CSOPORTOK,
        "a csoportnevek vagy sorrendjük eltér a futtatott PicasaPy-tól"
    );
    let kombinaciok = 1 << CSOPORTOK.len();
    let letiltott_meres: Vec<&str> = PICASAPY_MERES_LETILTVA
        .iter()
        .flat_map(|resz| resz.split('\n'))
        .collect();
    assert_eq!(letiltott_meres.len(), kombinaciok);
    let beallitasok: Vec<Vec<Csoport>> = (0..kombinaciok)
        .map(|maszk| {
            CSOPORTOK
                .iter()
                .enumerate()
                .filter_map(|(bit, csoport)| (maszk & (1 << bit) == 0).then_some(*csoport))
                .collect()
        })
        .collect();
    for (maszk, kikapcsolt) in beallitasok.iter().enumerate() {
        assert_eq!(
            kikapcsolt_kiterjesztesek(kikapcsolt).join(","),
            letiltott_meres[maszk],
            "eltérő kikapcsolt kiterjesztések: csoportmaszk={maszk}"
        );
    }
    let mut ellenorzott = 0;
    for (nev, vart_alap, vart_kombinaciok) in PICASAPY_MERES_SOROK {
        assert_eq!(
            vart_kombinaciok.len(),
            kombinaciok,
            "hibás mérési sorszélesség: {nev}"
        );
        assert_eq!(
            kod(media_fajta(Path::new(nev))),
            *vart_alap,
            "eltérő alapfajta: {nev}"
        );
        for (maszk, kikapcsolt) in beallitasok.iter().enumerate() {
            let vart = vart_kombinaciok.as_bytes()[maszk] as char;
            assert_eq!(
                kod(media_fajta_engedelyezessel(Path::new(nev), kikapcsolt)),
                vart,
                "eltérő fajta: {nev}, csoportmaszk={maszk}"
            );
            ellenorzott += 1;
        }
    }
    assert!(ellenorzott > 100_000);
}

#[test]
fn fajltipusok_bejaras_foto_raw_es_video_fajtat_is_felismer() -> Result<(), String> {
    let gy = TesztMappa::uj("media")?;
    for nev in ["foto.webp", "neg.nef", "felvetel.mp4"] {
        std::fs::write(gy.join(nev), b"x").map_err(|e| e.to_string())?;
    }

    let mappak = fa_beolvas(&gy);
    assert_eq!(mappak.len(), 1);
    assert_eq!(
        mappak[0]
            .fotok
            .iter()
            .map(|foto| {
                (
                    foto.ut
                        .file_name()
                        .map(|nev| nev.to_string_lossy().into_owned())
                        .unwrap_or_default(),
                    foto.fajta(),
                )
            })
            .collect::<Vec<_>>(),
        [
            ("felvetel.mp4".to_string(), Some(Fajta::Video)),
            ("foto.webp".to_string(), Some(Fajta::Foto)),
            ("neg.nef".to_string(), Some(Fajta::Nyers)),
        ]
    );
    Ok(())
}

#[test]
fn fajltipusok_bejaras_figyelembe_veszi_a_hivo_altal_kikapcsolt_csoportokat() -> Result<(), String>
{
    let gy = TesztMappa::uj("kikapcsolt")?;
    for nev in ["foto.jpg", "foto.bmp", "neg.nef", "klip.mp4", "klip.mov"] {
        std::fs::write(gy.join(nev), b"x").map_err(|e| e.to_string())?;
    }

    let mappak = fa_beolvas_kikapcsolt_csoportokkal(
        &gy,
        &[
            Csoport::Bmp,
            Csoport::Raw,
            Csoport::Filmek,
            Csoport::Quicktime,
        ],
    );
    assert_eq!(mappak.len(), 1);
    assert_eq!(mappak[0].fotok.len(), 1);
    assert!(mappak[0].fotok[0].ut.ends_with("foto.jpg"));
    Ok(())
}
