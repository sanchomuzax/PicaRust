//! A képaláírás és a kulcsszó a célmappa `.picasa.ini` fájljában (#738, PicasaPy
//! `export_metadata.py`), és a videó első képkockája vízjellel, minőségfokozattal.

use std::fs;
use std::path::{Path, PathBuf};

use image::RgbImage;
use pr_ini::iras::betolt_vagy_ures;

use super::{exportal, Beallitasok, Elem, Jelentes, MinosegFokozat};

fn mappa(nev: &str) -> PathBuf {
    let ut = std::env::temp_dir().join(format!("pr-export-738-ini-{nev}-{}", std::process::id()));
    let _ = fs::remove_dir_all(&ut);
    assert!(fs::create_dir_all(ut.join("forras")).is_ok());
    ut
}

fn jpeg(ut: &Path) {
    let kep = RgbImage::from_pixel(32, 24, image::Rgb([10, 120, 200]));
    assert!(kep.save(ut).is_ok());
}

/// Az IPTC (APP13) feliratot és kulcsszót a JPEG elejére teszi.
fn iptc_jpeg(ut: &Path, felirat: &str, kulcsszavak: &[&str]) {
    jpeg(ut);
    let mut iim = Vec::new();
    let mezok = std::iter::once((120u8, felirat)).chain(kulcsszavak.iter().map(|k| (25u8, *k)));
    for (szam, ertek) in mezok {
        iim.extend([0x1c, 2, szam]);
        iim.extend((ertek.len() as u16).to_be_bytes());
        iim.extend(ertek.as_bytes());
    }
    let mut adat = b"Photoshop 3.0\08BIM\x04\x04\0\0".to_vec();
    adat.extend((iim.len() as u32).to_be_bytes());
    adat.extend(&iim);
    if iim.len() % 2 == 1 {
        adat.push(0);
    }
    let eredeti = fs::read(ut).unwrap_or_default();
    let mut uj = vec![0xff, 0xd8, 0xff, 0xed];
    uj.extend((adat.len() as u16 + 2).to_be_bytes());
    uj.extend(adat);
    uj.extend(eredeti.get(2..).unwrap_or_default());
    assert!(fs::write(ut, uj).is_ok());
}

fn elemek(utak: &[PathBuf]) -> Vec<Elem> {
    utak.iter()
        .map(|forras| Elem {
            forras: forras.clone(),
            taken_at_override: None,
        })
        .collect()
}

fn mezo(cel: &Path, szakasz: &str, kulcs: &str) -> Option<String> {
    let ini = betolt_vagy_ures(&cel.join(".picasa.ini")).ok()?;
    ini.section(szakasz)?.get(kulcs).map(str::to_owned)
}

#[test]
fn a_kepalairas_es_a_kulcsszo_a_celmappa_ini_jebe_kerul() {
    let gyoker = mappa("atvitel");
    let (forras, cel) = (gyoker.join("forras"), gyoker.join("cel"));
    jpeg(&forras.join("a.jpg"));
    iptc_jpeg(&forras.join("b.jpg"), "Fájlbeli felirat", &["tó", "nyár"]);
    jpeg(&forras.join("c.jpg"));
    assert!(fs::write(forras.join("d.mp4"), b"nem film").is_ok());
    let ini = "[a.jpg]\ncaption=Árvíz a parton\nkeywords=folyó,víz\n\
               [b.jpg]\ncaption=Ini felirat\nkeywords=ini\n\
               [d.mp4]\ncaption=Mozgókép\n";
    assert!(fs::write(forras.join(".picasa.ini"), ini).is_ok());
    let utak = ["a.jpg", "b.jpg", "c.jpg", "d.mp4"].map(|n| forras.join(n));
    let b = Beallitasok {
        sorszamozas: true,
        film_teljes: true,
        ..Default::default()
    };
    let j: Jelentes = exportal(&elemek(&utak), &cel, &b);
    assert!(j.hibas.is_empty(), "{:?}", j.okok);
    let vart = [
        ("1-a.jpg", Some("Árvíz a parton"), Some("folyó,víz")),
        // a fájl saját (IPTC) adata előbbre való, mint az ini-é
        ("2-b.jpg", Some("Fájlbeli felirat"), Some("tó,nyár")),
        ("3-c.jpg", None, None),
        ("4-d.mp4", Some("Mozgókép"), None),
    ];
    for (szakasz, felirat, kulcsszo) in vart {
        assert_eq!(
            mezo(&cel, szakasz, "caption").as_deref(),
            felirat,
            "{szakasz}"
        );
        assert_eq!(
            mezo(&cel, szakasz, "keywords").as_deref(),
            kulcsszo,
            "{szakasz}"
        );
    }
    let _ = fs::remove_dir_all(&gyoker);
}

#[test]
fn adat_nelkul_nem_keszul_ini_es_az_ini_hibaja_nem_buktatja_az_exportot() {
    let gyoker = mappa("nincs-adat");
    let (forras, cel) = (gyoker.join("forras"), gyoker.join("cel"));
    jpeg(&forras.join("a.jpg"));
    let utak = [forras.join("a.jpg")];
    let j = exportal(&elemek(&utak), &cel, &Beallitasok::default());
    assert!(j.hibas.is_empty());
    assert!(!cel.join(".picasa.ini").exists());

    let zart = gyoker.join("zart");
    assert!(fs::create_dir_all(zart.join(".picasa.ini")).is_ok());
    assert!(fs::write(forras.join(".picasa.ini"), "[a.jpg]\ncaption=x\n").is_ok());
    let j = exportal(&elemek(&utak), &zart, &Beallitasok::default());
    assert!(j.hibas.is_empty(), "{:?}", j.okok);
    assert_eq!(j.kesz, [zart.join("a.jpg")]);
    let _ = fs::remove_dir_all(&gyoker);
}

/// `ffmpeg` nélkül nincs képkocka, ekkor a fájl másolata a kimenet (mint a filmes próbákban).
#[test]
fn a_video_elso_kepkockaja_vizjelet_es_a_valasztott_minoseget_kapja() {
    let gyoker = mappa("video-vizjel");
    let (forras, cel) = (gyoker.join("forras").join("klip.mp4"), gyoker.join("cel"));
    let statusz = std::process::Command::new("ffmpeg")
        .args(["-y", "-loglevel", "error", "-f", "lavfi", "-i"])
        .arg("color=c=red:s=640x480:d=1")
        .args(["-pix_fmt", "yuv420p"])
        .arg(&forras)
        .status();
    if !statusz.is_ok_and(|s| s.success()) {
        return;
    }
    for (fokozat, elso_kvantum) in [
        (MinosegFokozat::Minimalis, 11),
        (MinosegFokozat::Egyeni(40), 20),
        (MinosegFokozat::Maximalis, 2),
    ] {
        let b = Beallitasok {
            fokozat,
            vizjel: Some("PicaRust próba".into()),
            ..Default::default()
        };
        let j = exportal(&elemek(std::slice::from_ref(&forras)), &cel, &b);
        assert!(j.hibas.is_empty(), "{:?}", j.okok);
        let ut = &j.kesz[0];
        let bajtok = fs::read(ut).unwrap_or_default();
        let dqt = bajtok.windows(2).position(|w| w == [0xff, 0xdb]);
        assert_eq!(
            dqt.map(|h| bajtok[h + 5]),
            Some(elso_kvantum),
            "{fokozat:?}"
        );
        // a meg nem nyitható kimenet üres képet ad, így a vízjel próbája bukik el rajta
        let kep = image::open(ut).map(|k| k.to_rgb8()).unwrap_or_default();
        let feherek: Vec<(u32, u32)> = kep
            .enumerate_pixels()
            .filter(|(_, _, px)| px.0[1] > 120)
            .map(|(x, y, _)| (x, y))
            .collect();
        assert!(!feherek.is_empty(), "nincs vízjel a kimeneten");
        assert!(
            feherek.iter().all(|&(x, y)| x > 213 && y > 360),
            "a vízjel nem a jobb alsó sarokban van"
        );
    }
    let _ = fs::remove_dir_all(&gyoker);
}
