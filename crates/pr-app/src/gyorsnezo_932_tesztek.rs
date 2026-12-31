//! A képfájllal indított gyorsnéző parancssori útja (#932).

use super::beallitas::{inditasi_celok, Beallitas};
use crate::kepernyokep::racs_tesztek::TesztMappa;
use crate::munkasok::figyelt_gyokerek::feloldott_utvonal;
use std::path::PathBuf;

/// A PicasaPy kiterjesztéslistáján nem szereplő fájl nem nyit gyorsnézőt.
#[test]
fn a_nyers_kep_es_a_video_nem_nyit_gyorsnezot() -> Result<(), String> {
    let alap = TesztMappa::uj("932-inditas-nem-foto")?;
    for nev in ["a.nef", "b.mp4", "c.txt"] {
        std::fs::write(alap.0.join(nev), b"tesztadat").map_err(|hiba| hiba.to_string())?;
        assert_eq!(
            inditasi_celok(&[PathBuf::from(nev)], &alap.0),
            (None, None),
            "{nev}"
        );
    }
    Ok(())
}

#[cfg(unix)]
#[test]
fn a_nem_utf8_fajlnevvel_inditott_kepet_megnyitja() -> Result<(), String> {
    use std::os::unix::ffi::OsStringExt;

    let alap = TesztMappa::uj("932-nem-utf8-fajlnev")?;
    let nev = std::ffi::OsString::from_vec(vec![
        b'k', b'e', b'p', b'-', 0xff, b'.', b'j', b'p', b'g',
    ]);
    let kep = alap.0.join(nev);
    std::fs::write(&kep, b"tesztkep").map_err(|hiba| hiba.to_string())?;

    let (inditott, mappa) = inditasi_celok(std::slice::from_ref(&kep), &alap.0);

    assert_eq!(inditott, Some(kep));
    assert_eq!(mappa, None);
    Ok(())
}

#[test]
fn a_tobb_fajlinditas_megtartja_a_picasapy_sorrendet() -> Result<(), String> {
    let alap = TesztMappa::uj("932-tobb-inditokep")?;
    let elso = alap.0.join("egy").join("a.jpg");
    let masodik = alap.0.join("ketto").join("b.jpg");
    let harmadik = alap.0.join("egy").join("c.jpg");
    for kep in [&elso, &masodik, &harmadik] {
        std::fs::create_dir_all(kep.parent().ok_or("a képnek nincs mappája")?)
            .map_err(|hiba| hiba.to_string())?;
        std::fs::write(kep, b"tesztkep").map_err(|hiba| hiba.to_string())?;
    }
    let argumentumok = [&elso, &masodik, &harmadik]
        .map(|kep| kep.to_string_lossy().into_owned());

    let beallitas = Beallitas::ertelmez(argumentumok)?;

    assert_eq!(
        beallitas.gyorsnezo_kepek,
        vec![elso.clone(), masodik, harmadik]
    );
    assert_eq!(beallitas.gyorsnezo_kep, Some(elso));
    Ok(())
}

#[cfg(unix)]
#[test]
fn a_symlinkkel_inditott_kep_megtartja_a_link_mappajat() -> Result<(), String> {
    use std::os::unix::fs::symlink;

    let alap = TesztMappa::uj("932-symlink-inditas")?;
    let cel = alap.0.join("cel").join("kep.jpg");
    let link = alap.0.join("link").join("rovid.jpg");
    std::fs::create_dir_all(cel.parent().ok_or("a képnek nincs mappája")?)
        .map_err(|hiba| hiba.to_string())?;
    std::fs::create_dir_all(link.parent().ok_or("a linknek nincs mappája")?)
        .map_err(|hiba| hiba.to_string())?;
    std::fs::write(&cel, b"tesztkep").map_err(|hiba| hiba.to_string())?;
    symlink(&cel, &link).map_err(|hiba| hiba.to_string())?;

    let beallitas = Beallitas::ertelmez([link.to_string_lossy().into_owned()])?;

    assert_eq!(beallitas.gyorsnezo_kep, Some(link));
    Ok(())
}

/// A feloldás Windowson `\\?\` előtagot ad, amellyel a program többi útja nem egyezik.
#[cfg(windows)]
#[test]
fn az_inditasi_utrol_lekerul_a_windows_elotag() -> Result<(), String> {
    let alap = TesztMappa::uj("932-inditas-elotag")?;
    let kep = alap.0.join("a.jpg");
    std::fs::write(&kep, b"tesztkep").map_err(|hiba| hiba.to_string())?;
    let (fajl, _) = inditasi_celok(std::slice::from_ref(&kep), &alap.0);
    let (_, mappa) = inditasi_celok(std::slice::from_ref(&alap.0), &alap.0);
    for ut in [fajl, mappa] {
        let ut = ut.ok_or("az indítási cél elveszett")?;
        assert!(
            !ut.to_string_lossy().starts_with(r"\\?\"),
            "{}",
            ut.display()
        );
    }
    Ok(())
}

#[test]
fn a_fajl_mappa_tobb_es_hianyzo_argumentum_picasapy_szerint_fut() -> Result<(), String> {
    let alap = TesztMappa::uj("932-inditas")?;
    let mappa = alap.0.join("kepek");
    std::fs::create_dir_all(&mappa).map_err(|hiba| hiba.to_string())?;
    for nev in ["a.jpg", "b.png"] {
        std::fs::write(mappa.join(nev), b"tesztkep").map_err(|hiba| hiba.to_string())?;
    }
    // a mintamappa nincs előre feloldva: a várt alakot a program segédje adja
    let mappa = feloldott_utvonal(&mappa);
    let kep = mappa.join("a.jpg");
    let celszamitas = inditasi_celok(&[PathBuf::from("a.jpg")], &mappa);
    assert_eq!(celszamitas.0, Some(kep.clone()), "puszta fájlnév");
    let url = if cfg!(windows) {
        PathBuf::from(format!(
            "file:///{}",
            kep.display().to_string().replace('\\', "/")
        ))
    } else {
        PathBuf::from(format!("file://{}", kep.display()))
    };
    assert_eq!(
        inditasi_celok(&[url], &mappa).0,
        Some(kep.clone()),
        "file URL"
    );

    // a képfájl nem parancssori gyökér: a mappája nem írhatja át a képtárat és az indexet
    let beallitas = Beallitas::ertelmez([kep.to_string_lossy().into_owned()])?;
    assert!(!beallitas.gyoker_megadva);
    assert_ne!(beallitas.gyoker, mappa);
    assert_eq!(beallitas.gyorsnezo_kep, Some(kep.clone()));

    let megadva = Beallitas::ertelmez([
        "--gyoker".to_owned(),
        mappa.to_string_lossy().into_owned(),
        kep.to_string_lossy().into_owned(),
    ])?;
    assert_eq!(megadva.gyoker, mappa);
    assert!(megadva.gyoker_megadva);
    assert_eq!(megadva.gyorsnezo_kep, Some(kep));

    let mappas = Beallitas::ertelmez([mappa.to_string_lossy().into_owned()])?;
    assert_eq!(mappas.gyoker, mappa);
    assert_eq!(mappas.gyorsnezo_kep, None);

    let tobb = Beallitas::ertelmez([
        mappa.join("nincs.jpg").to_string_lossy().into_owned(),
        mappa.join("b.png").to_string_lossy().into_owned(),
        mappa.join("a.jpg").to_string_lossy().into_owned(),
    ])?;
    assert_eq!(tobb.gyorsnezo_kep, Some(mappa.join("b.png")));

    let hianyzo = Beallitas::ertelmez([mappa.join("nincs.jpg").to_string_lossy().into_owned()])?;
    assert_eq!(hianyzo.gyorsnezo_kep, None);
    Ok(())
}
