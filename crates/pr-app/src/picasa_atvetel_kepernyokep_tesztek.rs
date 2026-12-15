use std::io::Write;
use std::path::{Path, PathBuf};


struct MeresiMappa(PathBuf);

/// Az ablak egy vízszintes sávja külön küszöbbel (ezrelékben, 64-es csatornaküszöbön).
struct MeresiRegio {
    nev: &'static str,
    y: u32,
    magassag: u32,
    kuszob_ezrelek: usize,
}

impl Drop for MeresiMappa {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

fn merj_regiot(
    nev: &str,
    regio: &MeresiRegio,
    alap: &image::RgbImage,
    rust: &image::RgbImage,
    gyoker: &Path,
) -> Result<String, String> {
    let szelesseg = alap.width();
    let alap_regio =
        image::imageops::crop_imm(alap, 0, regio.y, szelesseg, regio.magassag).to_image();
    let rust_regio =
        image::imageops::crop_imm(rust, 0, regio.y, szelesseg, regio.magassag).to_image();
    let alap_ut = gyoker.join(format!("{nev}-{}-picasapy.png", regio.nev));
    let rust_ut = gyoker.join(format!("{nev}-{}-picarust.png", regio.nev));
    alap_regio.save(&alap_ut).map_err(|hiba| hiba.to_string())?;
    rust_regio.save(&rust_ut).map_err(|hiba| hiba.to_string())?;
    let elteres = crate::kepernyokep::png_osszevetese(&alap_ut, &rust_ut, 64)?;
    assert!(
        elteres.eltero_pixel * 1000 <= elteres.osszes_pixel * regio.kuszob_ezrelek,
        "a {nev} {} régió eltérése meghaladja a {}‰-et 64-es küszöbön: {}/{}",
        regio.nev,
        regio.kuszob_ezrelek,
        elteres.eltero_pixel,
        elteres.osszes_pixel
    );
    Ok(format!(
        "FELULETHUSEG: {nev}-{} kuszob=64 eltero={}/{}\n",
        regio.nev, elteres.eltero_pixel, elteres.osszes_pixel
    ))
}

#[test]
fn picasa_kepernyokep_osszevetese_colab() -> Result<(), String> {
    let munkafa = Path::new(env!("CARGO_MANIFEST_DIR"))
        .ancestors()
        .nth(2)
        .ok_or_else(|| "hiányzik a munkafa gyökere".to_string())?;
    let ideiglenes = munkafa.join(".tmp").join("picasa-kepernyokep-osszevetes");
    let _meresi_mappa = MeresiMappa(ideiglenes.clone());
    let _ = std::fs::remove_dir_all(&ideiglenes);
    let referencia_mappa = crate::kepernyokep::picasapy_referencia_mappa(
        "picasapy-atvetel",
        "picasa_atvetel_kep_picasapy.py",
        None,
    )?;
    let forrasok = [
        ("offer", "picasa-offer", "picasapy-offer.png"),
        ("data", "picasa-data", "picasapy-data.png"),
    ];
    for (nev, menu, referencia_nev) in forrasok {
        let referencia_ut = crate::kepernyokep::picasapy_referencia_fajl(
            &referencia_mappa,
            "picasapy-atvetel",
            referencia_nev,
            "picasa_atvetel_kep_picasapy.py",
        )?;
        let gyoker = ideiglenes.join(nev).join("keptar");
        let gyorstar = ideiglenes.join(nev).join("gyorstar");
        let kepernyokep = ideiglenes.join(nev).join("picarust.png");
        std::fs::create_dir_all(&gyoker).map_err(|e| e.to_string())?;
        let beallitas = crate::beallitas::Beallitas::ertelmez([
            "--gyoker".to_string(),
            gyoker.display().to_string(),
            "--gyorstar".to_string(),
            gyorstar.display().to_string(),
            "--kepernyokep".to_string(),
            kepernyokep.display().to_string(),
            "--menu".to_string(),
            menu.to_string(),
        ])?;
        let cel = beallitas
            .kepernyokep
            .as_ref()
            .ok_or_else(|| "hiányzik a képernyőkép cél".to_string())?;
        crate::kepernyokep::futtat(&beallitas, cel)?;
        let teljes = image::open(&kepernyokep)
            .map_err(|e| e.to_string())?
            .to_rgb8();
        let (x, y, w, h) = if nev == "offer" {
            (260, 130, 480, 420)
        } else {
            (190, 135, 620, 410)
        };
        let crop = image::imageops::crop_imm(&teljes, x, y, w, h).to_image();
        let rust_crop = ideiglenes.join(format!("{nev}-picarust.png"));
        crop.save(&rust_crop).map_err(|e| e.to_string())?;
        let referencia = image::open(&referencia_ut)
            .map_err(|e| format!("{} nem olvasható: {e}", referencia_ut.display()))?
            .to_rgb8();
        let ref_crop = if nev == "offer" {
            // A PicasaPy-párbeszéd 480x420-as kerete a referenciaképen a (260,112) pontnál
            // kezdődik (a keret 1 képpontos #cdcdcd vonala x=260 és y=112 mentén fut).
            image::imageops::crop_imm(&referencia, 260, 112, 480, 420).to_image()
        } else {
            referencia
        };
        let ref_path = ideiglenes.join(format!("{nev}-picasapy.png"));
        ref_crop.save(&ref_path).map_err(|e| e.to_string())?;
        let mut out = std::io::stdout();
        for threshold in [2, 16, 64] {
            let d = crate::kepernyokep::png_osszevetese(&ref_path, &rust_crop, threshold)?;
            if threshold == 64 {
                assert!(
                    d.eltero_pixel * 100 <= d.osszes_pixel * 5,
                    "a {nev} párbeszéd eltérése meghaladja az 5%-ot 64-es küszöbön: {}/{}",
                    d.eltero_pixel,
                    d.osszes_pixel
                );
                let line = format!(
                    "FELULETHUSEG: {nev} kuszob=64 eltero={}/{}\n",
                    d.eltero_pixel, d.osszes_pixel
                );
                out.write_all(line.as_bytes()).map_err(|e| e.to_string())?;
            }
            let line = format!(
                "PICARUST_MERES {nev} kuszob={threshold} meret={}x{} eltero={} osszes={} max={} atlag={:.3}\n",
                d.szelesseg,
                d.magassag,
                d.eltero_pixel,
                d.osszes_pixel,
                d.max_csatorna_kulonbseg,
                d.atlagos_elteres()
            );
            out.write_all(line.as_bytes()).map_err(|e| e.to_string())?;
        }
        // Küszöb = mért érték + kis tartalék (ezrelék). Mért értékek, 2026-12-09:
        // ajánlat címsor 34,8, lista 2,5, gombsor 25,8; adatablak címsor 45,0, lista 5,1, gombsor 8,8.
        let regiok: &[MeresiRegio] = if nev == "offer" {
            &[
                MeresiRegio {
                    nev: "cimsor",
                    y: 0,
                    magassag: 70,
                    kuszob_ezrelek: 40,
                },
                MeresiRegio {
                    nev: "lista",
                    y: 70,
                    magassag: 308,
                    kuszob_ezrelek: 10,
                },
                MeresiRegio {
                    nev: "gombsor",
                    y: 378,
                    magassag: 42,
                    kuszob_ezrelek: 35,
                },
            ]
        } else {
            &[
                MeresiRegio {
                    nev: "cimsor",
                    y: 0,
                    magassag: 60,
                    kuszob_ezrelek: 50,
                },
                MeresiRegio {
                    nev: "lista",
                    y: 60,
                    magassag: 294,
                    kuszob_ezrelek: 10,
                },
                MeresiRegio {
                    nev: "gombsor",
                    y: 366,
                    magassag: 44,
                    kuszob_ezrelek: 20,
                },
            ]
        };
        for regio in regiok {
            let line = merj_regiot(nev, regio, &ref_crop, &crop, &ideiglenes)?;
            out.write_all(line.as_bytes()).map_err(|e| e.to_string())?;
        }
    }
    Ok(())
}
