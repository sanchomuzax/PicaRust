//! A videó dekóder határidejének próbái (#4273, #1116).

use super::*;

/// A lejárt határidejű Shell-dekóder is időtúllépést jelez: a tartalék dekóder az `ffmpeg`
/// ágéval közös határidőt kapja, nem egy újat (#1116).
#[cfg(windows)]
#[test]
fn a_lejart_hatarideju_shell_dekoder_idotullepest_jelez_1116() -> Result<(), String> {
    let gy = std::env::temp_dir().join(format!("pr-thumbs-win-hatar-{}", std::process::id()));
    std::fs::create_dir_all(&gy).map_err(|e| e.to_string())?;
    let hibas = gy.join("hibas.mp4");
    std::fs::write(&hibas, b"nem video").map_err(|e| e.to_string())?;
    let kezdet = std::time::Instant::now();

    let hiba = windows_video_kocka(&hibas, 144, kezdet)
        .err()
        .ok_or("a lejárt határidő után is kép jött")?;

    assert!(video_idotullepes(&hiba), "{hiba}");
    assert!(kezdet.elapsed() < std::time::Duration::from_secs(5));
    let _ = std::fs::remove_dir_all(&gy);
    Ok(())
}

/// A beragadt videó dekódoló az határnál megáll, és nem tartja fel a
/// következő bélyegképet sem.
#[cfg(unix)]
#[test]
fn a_beragadt_video_dekodolo_az_idohatarnal_megall() -> Result<(), String> {
    assert!(VIDEO_IDOHATAR > std::time::Duration::ZERO);
    assert!(VIDEO_IDOHATAR <= std::time::Duration::from_secs(5));

    let mut gyerek = std::process::Command::new("sleep")
        .arg("3")
        .spawn()
        .map_err(|hiba| hiba.to_string())?;
    let kezdete = std::time::Instant::now();
    let eredmeny = varj_folyamat(
        &mut gyerek,
        std::time::Instant::now() + std::time::Duration::from_millis(150),
        Path::new("beragadt.mp4"),
        "ffmpeg",
    );

    let hiba = eredmeny.err().ok_or("a beragadt dekódoló nem állt meg")?;
    assert!(video_idotullepes(&hiba), "{hiba}");
    // más hiba (itt hibás videó) nem időtúllépés, tehát nem jelöl sérültnek
    assert!(!video_idotullepes("beragadt.mp4: nem dekódolható videó"));
    assert!(
        kezdete.elapsed() < std::time::Duration::from_secs(2),
        "a határ után is tovább várt"
    );

    // A következő bélyegkép is elkészül a beragadt dekódoló után: a
    // sor nem ragad be, a következő kép dekódolása végigmegy.
    let gy = std::env::temp_dir().join(format!("pr-thumbs-beragadt-{}", std::process::id()));
    if gy.exists() {
        std::fs::remove_dir_all(&gy).map_err(|hiba| hiba.to_string())?;
    }
    std::fs::create_dir_all(&gy).map_err(|hiba| hiba.to_string())?;
    let kovetkezo = gy.join("kovetkezo.png");
    RgbImage::from_pixel(160, 80, image::Rgb([40, 90, 220]))
        .save(&kovetkezo)
        .map_err(|hiba| hiba.to_string())?;
    // Előbb hibás videó, utána fotó: a videó hibája után is elkészül a következő bélyegkép.
    let sor_kezdete = std::time::Instant::now();
    let hibas = gy.join("hibas.mp4");
    std::fs::write(&hibas, b"nem video").map_err(|e| e.to_string())?;
    assert!(
        dekodol_tajolva(&hibas, 144).is_err(),
        "a hibás videó átment"
    );
    let kapott = dekodol_tajolva(&kovetkezo, 144)?;
    assert_eq!(kapott.dimensions(), (160, 80));
    assert!(
        sor_kezdete.elapsed() < std::time::Duration::from_secs(20),
        "a következő bélyegkép túl sokáig várt"
    );
    let _ = std::fs::remove_dir_all(&gy);
    Ok(())
}
