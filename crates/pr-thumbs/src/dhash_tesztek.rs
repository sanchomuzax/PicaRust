use std::collections::HashMap;
use std::path::{Path, PathBuf};

use super::{compute_dhash, hamming_distance};

fn picasapy_minta_mappa() -> Result<PathBuf, String> {
    let gyoker = Path::new(env!("CARGO_MANIFEST_DIR"))
        .ancestors()
        .nth(2)
        .ok_or("nem található a munkafa gyökere")?;
    Ok(gyoker.join("crates/pr-app/referencia/picasapy-dedup"))
}

fn picasapy_dhashek(mappa: &Path) -> Result<HashMap<String, u64>, String> {
    let szoveg = std::fs::read_to_string(mappa.join("meres.txt"))
        .map_err(|hiba| format!("meres.txt olvasási hiba: {hiba}"))?;
    let mut eredmeny = HashMap::new();
    for sor in szoveg.lines() {
        let mezok: Vec<&str> = sor.split('\t').collect();
        if mezok.first() == Some(&"dhash") && mezok.len() >= 4 {
            let ertek: u64 = mezok[3]
                .parse()
                .map_err(|hiba| format!("hibás dhash érték: {hiba}"))?;
            eredmeny.insert(mezok[1].to_string(), ertek);
        }
    }
    Ok(eredmeny)
}

#[test]
fn a_dhash_egyezik_a_picasapy_mert_ujjlenyomataival() -> Result<(), String> {
    let alap = picasapy_minta_mappa()?;
    let elvart = picasapy_dhashek(&alap)?;
    assert!(
        !elvart.is_empty(),
        "hiányoznak a dhash sorok a meres.txt-ből"
    );
    let minta = alap.join("minta");
    for (nev, vart_hash) in &elvart {
        let kapott = compute_dhash(&minta.join(nev))
            .ok_or_else(|| format!("a(z) {nev} dhash számítása None lett"))?;
        assert_eq!(
            kapott, *vart_hash,
            "eltérő dHash {nev}: kapott={kapott:#018x}, várt={vart_hash:#018x}"
        );
    }
    let a1 = elvart["a1.jpg"];
    let c1 = elvart["c1.png"];
    let c2 = elvart["c2_mod.jpg"];
    assert_eq!(hamming_distance(c1, c2), 5);
    assert!(hamming_distance(a1, c1) > 10);
    Ok(())
}

#[test]
fn a_nagy_es_elforgatott_jpeg_dhash_egyezik_a_picasapy_merteivel() -> Result<(), String> {
    let mappa = picasapy_minta_mappa()?.with_file_name("picasapy-dedup-nagy");
    let szoveg = std::fs::read_to_string(mappa.join("meres.txt"))
        .map_err(|hiba| format!("meres.txt olvasási hiba: {hiba}"))?;
    let mut elteresek = Vec::new();
    let mut darab = 0_usize;
    for sor in szoveg.lines() {
        let (nev, ertek) = sor.split_once('\t').ok_or("hibás sor a meres.txt-ben")?;
        let vart: u64 = ertek
            .parse()
            .map_err(|hiba| format!("hibás dhash érték: {hiba}"))?;
        let kapott = compute_dhash(&mappa.join(nev))
            .ok_or_else(|| format!("a(z) {nev} dhash számítása None lett"))?;
        darab += 1;
        if kapott != vart {
            elteresek.push(format!("{nev}: kapott={kapott:#018x}, várt={vart:#018x}"));
        }
    }
    assert_eq!(darab, 4, "a meres.txt négy mintát ír le");
    assert!(elteresek.is_empty(), "eltérő dHash: {elteresek:?}");
    Ok(())
}

/// A PicasaPy `compute_dhash` mért értéke a `c1.png` mintára és annak BMP, GIF, TIFF
/// és WebP alakjára is ugyanaz (mérve a PicasaPy futtatásával, #681).
#[test]
fn a_bmp_gif_tiff_es_webp_dhash_egyezik_a_picasapy_mertevel() -> Result<(), String> {
    let munkafa = Path::new(env!("CARGO_MANIFEST_DIR"))
        .ancestors()
        .nth(2)
        .ok_or("nem található a munkafa gyökere")?;
    let tmp = munkafa
        .join(".tmp")
        .join(format!("dhash-formatumok-{}", std::process::id()));
    if tmp.exists() {
        std::fs::remove_dir_all(&tmp).map_err(|h| h.to_string())?;
    }
    std::fs::create_dir_all(&tmp).map_err(|h| h.to_string())?;
    let forras = picasapy_minta_mappa()?.join("minta/c1.png");
    let kep = image::open(&forras).map_err(|h| h.to_string())?.into_rgb8();
    let vart = 2_264_993_957_462_016_u64;
    let mut eredmenyek = Vec::new();
    for nev in ["c1.bmp", "c1.gif", "c1.tif", "c1.webp"] {
        let ut = tmp.join(nev);
        kep.save(&ut).map_err(|h| h.to_string())?;
        eredmenyek.push((nev, compute_dhash(&ut)));
    }
    std::fs::remove_dir_all(&tmp).map_err(|h| h.to_string())?;
    for (nev, kapott) in eredmenyek {
        assert_eq!(kapott, Some(vart), "eltérő dHash: {nev}");
    }
    Ok(())
}

#[test]
fn a_nem_letezo_vagy_ures_fajl_none_dhasht_ad() -> Result<(), String> {
    let munkafa = Path::new(env!("CARGO_MANIFEST_DIR"))
        .ancestors()
        .nth(2)
        .ok_or("nem található a munkafa gyökere")?;
    let tmp = munkafa
        .join(".tmp")
        .join(format!("dhash-ures-{}", std::process::id()));
    std::fs::create_dir_all(&tmp).map_err(|h| h.to_string())?;
    let ures = tmp.join("ures.jpg");
    std::fs::write(&ures, []).map_err(|h| h.to_string())?;
    assert_eq!(compute_dhash(&ures), None);
    assert_eq!(compute_dhash(&tmp.join("hianyzo.jpg")), None);
    let _ = std::fs::remove_dir_all(&tmp);
    Ok(())
}

#[test]
fn a_beagyazott_jpeg_csak_nyers_fajlbol_ad_dhasht() -> Result<(), String> {
    let munkafa = Path::new(env!("CARGO_MANIFEST_DIR"))
        .ancestors()
        .nth(2)
        .ok_or("nem található a munkafa gyökere")?;
    let tmp = munkafa
        .join(".tmp")
        .join(format!("dhash-beagyazott-{}", std::process::id()));
    if tmp.exists() {
        std::fs::remove_dir_all(&tmp).map_err(|h| h.to_string())?;
    }
    std::fs::create_dir_all(&tmp).map_err(|h| h.to_string())?;
    let jpeg =
        std::fs::read(picasapy_minta_mappa()?.join("minta/a1.jpg")).map_err(|h| h.to_string())?;
    let mut tarolo = b"nem dekodolhato tarolo".to_vec();
    tarolo.extend_from_slice(&jpeg);

    let nyers = tmp.join("nyers.cr2");
    let video = tmp.join("video.mp4");
    let serult = tmp.join("serult.jpg");
    std::fs::write(&nyers, &tarolo).map_err(|h| h.to_string())?;
    std::fs::write(&video, &tarolo).map_err(|h| h.to_string())?;
    std::fs::write(&serult, &tarolo).map_err(|h| h.to_string())?;

    assert!(
        compute_dhash(&nyers).is_some(),
        "RAW bélyegképét nem használta"
    );
    assert_eq!(
        compute_dhash(&video),
        None,
        "a videó beágyazott JPEG-je bekerült"
    );
    assert_eq!(
        compute_dhash(&serult),
        None,
        "a sérült JPEG előnézete bekerült"
    );
    std::fs::remove_dir_all(tmp).map_err(|h| h.to_string())?;
    Ok(())
}

/// Friss, üres próbamappa a munkafa `.tmp` mappájában.
fn ures_probamappa(nev: &str) -> Result<PathBuf, String> {
    let munkafa = Path::new(env!("CARGO_MANIFEST_DIR"))
        .ancestors()
        .nth(2)
        .ok_or("nem található a munkafa gyökere")?;
    let tmp = munkafa
        .join(".tmp")
        .join(format!("{nev}-{}", std::process::id()));
    if tmp.exists() {
        std::fs::remove_dir_all(&tmp).map_err(|h| h.to_string())?;
    }
    std::fs::create_dir_all(&tmp).map_err(|h| h.to_string())?;
    Ok(tmp)
}

/// TIFF-tárolós RAW alapja: a `c1.png` TIFF-ként, ez a RAW IFD0 képének a szerepe.
fn tiff_tarolo(mappa: &Path) -> Result<Vec<u8>, String> {
    let tiff = mappa.join("tarolo.tif");
    image::open(picasapy_minta_mappa()?.join("minta/c1.png"))
        .map_err(|h| h.to_string())?
        .save(&tiff)
        .map_err(|h| h.to_string())?;
    // a tároló magában olvasható kép: a RAW-ként adott `None` nem a hibás fájlból jön
    assert!(
        compute_dhash(&tiff).is_some(),
        "a TIFF tároló nem olvasható"
    );
    std::fs::read(&tiff).map_err(|h| h.to_string())
}

/// A `c1.png` a megadott méretű JPEG-ként.
fn kis_jpeg(ut: &Path, szel: u32, mag: u32) -> Result<Vec<u8>, String> {
    image::open(picasapy_minta_mappa()?.join("minta/c1.png"))
        .map_err(|h| h.to_string())?
        .resize_exact(szel, mag, image::imageops::FilterType::Triangle)
        .into_rgb8()
        .save(ut)
        .map_err(|h| h.to_string())?;
    std::fs::read(ut).map_err(|h| h.to_string())
}

#[test]
fn a_tiff_tarolos_nyers_dhasha_a_legnagyobb_elonezetet_hasznalja() -> Result<(), String> {
    let minta = picasapy_minta_mappa()?;
    let vart = picasapy_dhashek(&minta)?["a1.jpg"];
    let tmp = ures_probamappa("dhash-tiff-raw")?;
    let kicsi_ut = tmp.join("kicsi.jpg");
    let kicsi = kis_jpeg(&kicsi_ut, 80, 60)?;
    assert_ne!(
        compute_dhash(&kicsi_ut),
        Some(vart),
        "a két előnézet lenyomata azonos, a próba nem különböztetné meg őket"
    );
    let nagy = std::fs::read(minta.join("minta/a1.jpg")).map_err(|h| h.to_string())?;

    let nyers = tmp.join("beagyazott.dng");
    std::fs::write(&nyers, [tiff_tarolo(&tmp)?, kicsi, nagy].concat())
        .map_err(|h| h.to_string())?;

    assert_eq!(
        compute_dhash(&nyers),
        Some(vart),
        "a TIFF-tárolós RAW dHash-e a legnagyobb beágyazott előnézetet kövesse"
    );
    std::fs::remove_dir_all(tmp).map_err(|h| h.to_string())?;
    Ok(())
}

#[test]
fn az_elonezet_nelkuli_nyers_fajl_nem_ad_dhasht_a_tarolo_kepebol() -> Result<(), String> {
    let tmp = ures_probamappa("dhash-raw-elonezet-nelkul")?;
    let nyers = tmp.join("elonezet_nelkul.dng");
    std::fs::write(&nyers, tiff_tarolo(&tmp)?).map_err(|h| h.to_string())?;

    assert_eq!(
        compute_dhash(&nyers),
        None,
        "a tároló IFD0 képéből lenyomat készült"
    );
    std::fs::remove_dir_all(tmp).map_err(|h| h.to_string())?;
    Ok(())
}

/// A PicasaPy `rawdecode.py`: a célméretnél (32) kisebb hosszabb oldalú előnézet nem számít.
#[test]
fn a_32_keppontnal_kisebb_beagyazott_kep_nem_elonezet() -> Result<(), String> {
    let tmp = ures_probamappa("dhash-raw-kis-elonezet")?;
    let tarolo = tiff_tarolo(&tmp)?;
    for (szel, mag, szamit) in [(31, 24, false), (32, 24, true), (24, 32, true)] {
        let jpeg_ut = tmp.join(format!("{szel}x{mag}.jpg"));
        let jpeg = kis_jpeg(&jpeg_ut, szel, mag)?;
        let nyers = tmp.join(format!("{szel}x{mag}.dng"));
        std::fs::write(&nyers, [tarolo.as_slice(), &jpeg].concat()).map_err(|h| h.to_string())?;

        let vart = if szamit {
            compute_dhash(&jpeg_ut)
        } else {
            None
        };
        assert_eq!(compute_dhash(&nyers), vart, "{szel}x{mag} előnézet");
    }
    std::fs::remove_dir_all(tmp).map_err(|h| h.to_string())?;
    Ok(())
}
