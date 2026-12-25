//! A videó exportja (#738): a teljes film másolat, az első képkocka JPEG.

use std::fs;
use std::path::PathBuf;

use super::super::{exportal_indexbol_haladassal, Beallitasok, Jelentes};

fn mappa(nev: &str) -> PathBuf {
    let ut = std::env::temp_dir().join(format!("pr-export-738-{nev}-{}", std::process::id()));
    let _ = fs::remove_dir_all(&ut);
    assert!(fs::create_dir_all(&ut).is_ok());
    ut
}

fn exportal(forras: PathBuf, cel: &std::path::Path, b: &Beallitasok) -> Jelentes {
    exportal_indexbol_haladassal(vec![forras], None, cel, b, false, &mut |_, _| {}, |_| {})
}

#[test]
fn a_teljes_film_bajthu_masolat_a_forras_kiterjesztesevel() {
    let gyoker = mappa("teljes-film");
    let (forras, cel) = (gyoker.join("Nyar.MP4"), gyoker.join("cel"));
    let tartalom = b"ez nem film, csak ennek a fajlnak a tartalma".to_vec();
    assert!(fs::write(&forras, &tartalom).is_ok());
    let b = Beallitasok {
        film_teljes: true,
        max_meret: Some(100),
        vizjel: Some("jel".into()),
        ..Default::default()
    };
    let j = exportal(forras, &cel, &b);
    assert!(j.hibas.is_empty(), "{:?}", j.okok);
    assert_eq!(fs::read(cel.join("Nyar.MP4")).ok(), Some(tartalom));
    let _ = fs::remove_dir_all(&gyoker);
}

/// `ffmpeg` nélkül (a GitHub futtatóin nincs) nincs képkocka, ekkor a fájl másolata a kimenet.
#[test]
fn az_elso_kepkocka_jpeg_ffmpeg_nelkul_pedig_a_film_masolata() {
    let gyoker = mappa("kepkocka");
    let (forras, cel) = (gyoker.join("klip.mp4"), gyoker.join("cel"));
    let statusz = std::process::Command::new("ffmpeg")
        .args(["-y", "-loglevel", "error", "-f", "lavfi", "-i"])
        .arg("color=c=red:s=320x240:d=1")
        .args(["-pix_fmt", "yuv420p"])
        .arg(&forras)
        .status();
    let van_ffmpeg = match statusz {
        Ok(statusz) => {
            assert!(statusz.success(), "az ffmpeg tesztvideó készítése elbukott");
            true
        }
        Err(hiba) => {
            assert_eq!(hiba.kind(), std::io::ErrorKind::NotFound, "{hiba}");
            assert!(fs::write(&forras, b"video").is_ok());
            false
        }
    };
    let b = Beallitasok {
        max_meret: Some(160),
        ..Default::default()
    };
    let j = exportal(forras.clone(), &cel, &b);
    assert!(j.hibas.is_empty(), "{:?}", j.okok);
    if van_ffmpeg {
        let kep = image::open(cel.join("klip.jpg")).map(|k| k.to_rgb8());
        assert_eq!(kep.as_ref().map(|k| k.dimensions()).ok(), Some((160, 120)));
        assert!(kep.is_ok_and(|k| k.get_pixel(80, 60).0[0] > 180));
        assert!(!cel.join("klip.mp4").exists(), "a film nem kerülhet mellé");
    } else {
        assert_eq!(fs::read(cel.join("klip.mp4")).ok(), fs::read(&forras).ok());
    }
    let _ = fs::remove_dir_all(&gyoker);
}
