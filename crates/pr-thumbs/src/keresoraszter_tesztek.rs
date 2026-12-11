//! A besorolási raszter tesztjei (#444). Az elvárt értékek a PicasaPy (`compute_photo_color`
//! útja, `cv2`) futtatásából valók.

use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicUsize, Ordering};

use image::codecs::jpeg::JpegEncoder;
use image::{Rgb, RgbImage};

use super::*;

struct TesztMappa(PathBuf);

impl TesztMappa {
    fn uj() -> Result<Self, String> {
        static SORSZAM: AtomicUsize = AtomicUsize::new(0);
        let ut = Path::new(env!("CARGO_MANIFEST_DIR"))
            .ancestors()
            .nth(2)
            .ok_or_else(|| "nem található a munkafa gyökere".to_string())?
            .join(".tmp")
            .join(format!(
                "pr-444-raszter-{}-{}",
                std::process::id(),
                SORSZAM.fetch_add(1, Ordering::SeqCst)
            ));
        std::fs::create_dir_all(&ut).map_err(|h| h.to_string())?;
        Ok(Self(ut))
    }
}

impl Drop for TesztMappa {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

#[test]
fn a_kicsinyites_a_cv2_pontos_bilinearis_eredmenyet_adja() {
    let kep = RgbImage::from_fn(13, 7, |x, y| {
        let csatorna = |ertek: u32| (ertek % 256) as u8;
        Rgb([
            csatorna(x * 37 + y * 11),
            csatorna(x * 91 + y * 53),
            csatorna(x * x * 7 + y * 29),
        ])
    });
    // `cv2.resize(kep, (5, 3), interpolation=cv2.INTER_LINEAR_EXACT)`
    let elvart: [u8; 45] = [
        37, 108, 25, 133, 89, 102, 229, 69, 100, 70, 84, 129, 166, 99, 96, 63, 232, 93, 159, 110,
        170, 255, 193, 83, 95, 174, 95, 191, 154, 147, 88, 99, 160, 184, 80, 135, 25, 61, 151, 121,
        109, 162, 217, 159, 215,
    ];
    assert_eq!(bilinearis_kicsinyites(&kep, 5, 3).into_raw(), elvart);
}

#[test]
fn a_raszter_merete_a_picasapy_osztojat_koveti() -> Result<(), String> {
    let mappa = TesztMappa::uj()?;
    // a forrás mérete és a `reduced_color_flag(128)` melletti `cv2.imdecode` kimenete: a JPEG
    // a DCT-léptékezés miatt felfelé, a többi formátum lefelé kerekít
    for (kiterjesztes, forras, vart) in [
        ("png", (511, 9), (511, 9)),
        ("png", (512, 9), (256, 4)),
        ("png", (1023, 9), (511, 4)),
        ("png", (1024, 9), (256, 2)),
        ("png", (2047, 9), (511, 2)),
        ("png", (2048, 9), (256, 1)),
        ("png", (9, 1024), (2, 256)),
        ("jpg", (511, 9), (511, 9)),
        ("jpg", (512, 9), (256, 5)),
        ("jpg", (1023, 9), (512, 5)),
        ("jpg", (1024, 9), (256, 3)),
        ("jpg", (2047, 9), (512, 3)),
        ("jpg", (2048, 9), (256, 2)),
        ("jpg", (1024, 2), (256, 1)),
        ("jpg", (9, 1024), (3, 256)),
    ] {
        let ut = mappa
            .0
            .join(format!("{}x{}.{kiterjesztes}", forras.0, forras.1));
        RgbImage::from_pixel(forras.0, forras.1, Rgb([10, 200, 30]))
            .save(&ut)
            .map_err(|h| h.to_string())?;
        let kep = kep_rasztere(&ut).map_err(|h| format!("{h:?}"))?;
        assert_eq!(kep.dimensions(), vart, "{kiterjesztes} {forras:?}");
    }
    Ok(())
}

#[test]
fn a_jpeg_kicsinyitese_a_libjpeg_szerint_a_blokkok_atlaga() -> Result<(), String> {
    let mappa = TesztMappa::uj()?;
    // egy képpont széles piros és zöld oszlopok: a `cv2` redukált dekódolása 2, 4 és 8-ad
    // méretnél is egyenletes [127, 128, 0..1] képpontokat ad
    for szeles in [512, 1024, 2048] {
        let oszlopok = RgbImage::from_fn(szeles, 8, |x, _| {
            Rgb(if x % 2 == 0 { [255, 0, 0] } else { [0, 255, 0] })
        });
        let mut jpeg = Vec::new();
        JpegEncoder::new_with_quality(&mut jpeg, 95)
            .encode_image(&oszlopok)
            .map_err(|h| h.to_string())?;
        let ut = mappa.0.join(format!("{szeles}.jpg"));
        std::fs::write(&ut, jpeg).map_err(|h| h.to_string())?;
        let kep = kep_rasztere(&ut).map_err(|h| format!("{h:?}"))?;
        let eltero = kep.pixels().find(|keppont| {
            let [piros, zold, kek] = keppont.0;
            piros.abs_diff(127) > 3 || zold.abs_diff(128) > 3 || kek > 3
        });
        assert_eq!(eltero, None, "{szeles}");
    }
    Ok(())
}

#[test]
fn a_nem_olvashato_fajl_olvasasi_a_nem_kep_tartalmi_hiba() -> Result<(), String> {
    let mappa = TesztMappa::uj()?;
    let nincs = mappa.0.join("nincs.png");
    for eredmeny in [kep_rasztere(&nincs), nyers_rasztere(&nincs)] {
        assert!(matches!(eredmeny, Err(RaszterHiba::Olvasas(_))));
    }
    for (nev, tartalom) in [
        ("nem_kep.png", b"nem kep".as_slice()),
        ("ures.jpg", b"".as_slice()),
        ("csonk.jpg", [0xff, 0xd8, 0xff].as_slice()),
    ] {
        let ut = mappa.0.join(nev);
        std::fs::write(&ut, tartalom).map_err(|h| h.to_string())?;
        for eredmeny in [kep_rasztere(&ut), nyers_rasztere(&ut)] {
            assert!(
                matches!(eredmeny, Err(RaszterHiba::Tartalom(_))),
                "{nev}: {eredmeny:?}"
            );
        }
    }
    Ok(())
}
