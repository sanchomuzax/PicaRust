//! A párbeszéd képösszevetése a futó PicasaPy offscreen képével (#410).
//!
//! A referenciát a `tests/elso_inditas_kep_picasapy.py` veszi fel a munkafa
//! `.meres/picasapy-elso-inditas/` mappájába (a gitből kizárt), vagy a
//! `PICARUST_PICASAPY_ELSO_INDITAS_DIR` környezeti változó mutat rá. A felület a program
//! beágyazott Open Sans betűjével rajzol (#419), ugyanazzal, mint a PicasaPy. A 64-es küszöbön
//! mért eltérés nem lehet a határ fölött. Referencia nélkül (például a CI-n, mert a `.meres`
//! gitből kizárt) a teszt kimarad, és kiírja, hogy a felülethűség nincs mérve.

use std::io::Write as _;

use image::RgbImage;

use super::*;
use crate::kepernyokep::kepek_osszevetese;

const KUSZOBOK: [u8; 3] = [0, 16, 64];
/// Ezen a küszöbön a projekt felülethűségi határa érvényes.
const HATAR_KUSZOB: u8 = 64;
const HATAR_SZAZALEK: usize = 5;
const GENERATOR: &str = "elso_inditas_kep_picasapy.py";

/// A PicasaPy-kép felvételekor rögzített hatókörök.
const SZUK_HATOKOR: &str = "/proba/Documents\n/proba/Pictures\n/proba/Desktop";
const SZELES_HATOKOR: &str = "/proba";

/// Az állapot neve és a PicasaPyn mért párbeszéd-téglalap (x, y, szélesség, magasság).
const ALLAPOTOK: [(&str, [u32; 4]); 3] = [
    ("tiszta", [194, 153, 612, 335]),
    ("szeles", [194, 168, 612, 305]),
    ("migracio", [194, 155, 612, 331]),
];

/// A PicasaPy-referenciaképek verziózott mappája, környezeti felülírással.
fn referencia_mappa() -> Result<PathBuf, String> {
    crate::kepernyokep::picasapy_referencia_mappa(
        "picasapy-elso-inditas",
        GENERATOR,
        Some("PICARUST_PICASAPY_ELSO_INDITAS_DIR"),
    )
}

fn kirajzolt(allapot: &str) -> Result<(RgbImage, Elem), String> {
    let gep = Gep::uj(&format!("kep-{allapot}"))?;
    if allapot == "migracio" {
        gep.hely
            .mappa("home/.wine/drive_c/users/a/AppData/Local/Google/Picasa2")?;
    }
    let mut pad = Pad::indit(&gep)?;
    pad.megnyilasig()?;
    match allapot {
        "tiszta" => pad.parbeszed().set_hatokor(SZUK_HATOKOR.into()),
        "szeles" => {
            pad.elemre_kattint("masodik")?;
            pad.parbeszed().set_hatokor(SZELES_HATOKOR.into());
        }
        _ => {}
    }
    // az egér elkerül a vezérlőkről, a feliratokból számolt helyek pedig beállnak
    pad.kattint(5.0, 675.0);
    for _ in 0..5 {
        pad.rajz();
    }
    let nyers: Vec<u8> = pad.rajz().iter().flat_map(|p| [p.r, p.g, p.b]).collect();
    let kep = RgbImage::from_raw(SZELES as u32, MAGAS as u32, nyers)
        .ok_or("a kirajzolt puffer mérete nem egyezik")?;
    Ok((kep, pad.elem("ablak")?))
}

fn kivag(kep: &RgbImage, [x, y, szelesseg, magassag]: [u32; 4]) -> RgbImage {
    image::imageops::crop_imm(kep, x, y, szelesseg, magassag).to_image()
}

#[test]
fn a_parbeszed_harom_allapota_kirajzolodik_es_osszevetheto() -> Eredmeny {
    let py_mappa = referencia_mappa()?;
    // közvetlen írás: ezt a tesztfuttató a sikeres tesztnél sem nyeli el
    let mut kimenet = std::io::stdout();
    let mut tul_nagy = Vec::new();
    for (allapot, teglalap) in ALLAPOTOK {
        // a Slint próbaplatform szálanként egyszer állítható be
        let (kep, ablak) = std::thread::spawn(move || kirajzolt(allapot))
            .join()
            .map_err(|_| format!("{allapot}: a rajzoló szál pánikolt"))??;
        // a párbeszéd a mért helyen és szélességben áll; a magasság a betűtől függ
        assert_eq!((ablak.x, ablak.szelesseg), (194.0, 612.0), "{allapot}");
        let pr = kivag(&kep, teglalap);
        assert!(
            pr.pixels().any(|p| p.0 == [0xea, 0xea, 0xea]),
            "{allapot}: nincs kirajzolva a párbeszéd háttere"
        );
        let py_ut = crate::kepernyokep::picasapy_referencia_fajl(
            &py_mappa,
            "picasapy-elso-inditas",
            &format!("picasapy-{allapot}.png"),
            GENERATOR,
        )?;
        let py = image::open(&py_ut)
            .map_err(|h| format!("{} nem olvasható: {h}", py_ut.display()))?
            .into_rgb8();
        let py = kivag(&py, teglalap);
        writeln!(
            kimenet,
            "PARBESZEDHELY: {allapot} x={} y={} szelesseg={} magassag={}",
            ablak.x, ablak.y, ablak.szelesseg, ablak.magassag
        )
        .map_err(|h| h.to_string())?;
        for kuszob in KUSZOBOK {
            let e = kepek_osszevetese(&pr, &py, kuszob)?;
            writeln!(
                kimenet,
                "FELULETHUSEG: elso-inditas-{allapot} kuszob={kuszob} eltero={}/{}",
                e.eltero_pixel, e.osszes_pixel
            )
            .map_err(|h| h.to_string())?;
            if kuszob == HATAR_KUSZOB && e.eltero_pixel * 100 > e.osszes_pixel * HATAR_SZAZALEK {
                tul_nagy.push(format!("{allapot}: {}/{}", e.eltero_pixel, e.osszes_pixel));
            }
        }
    }
    assert!(
        tul_nagy.is_empty(),
        "{HATAR_SZAZALEK}% fölötti eltérés a PicasaPy képétől: {tul_nagy:?}"
    );
    Ok(())
}
