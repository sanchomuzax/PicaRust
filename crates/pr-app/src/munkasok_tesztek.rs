use super::*;
use crate::feladat::Sorban;
use image::{ImageFormat, Rgb, RgbImage};
use std::path::Path;
use std::sync::atomic::Ordering;
use std::sync::mpsc;
use std::time::Duration;

struct ArcnaploTesztfajl(PathBuf);

impl ArcnaploTesztfajl {
    fn uj(nev: &str) -> Result<Self, String> {
        let munkafa = Path::new(env!("CARGO_MANIFEST_DIR"))
            .ancestors()
            .nth(2)
            .ok_or_else(|| "nem talalhato a munkafa gyokere".to_string())?;
        let ut = munkafa.join(".tmp").join(format!(
            "picarust-arcnaplo-{nev}-{}.tsv",
            std::process::id()
        ));
        std::fs::create_dir_all(ut.parent().unwrap_or(munkafa)).map_err(|hiba| hiba.to_string())?;
        let _ = std::fs::remove_file(&ut);
        Ok(Self(ut))
    }
}

impl std::ops::Deref for ArcnaploTesztfajl {
    type Target = Path;

    fn deref(&self) -> &Self::Target {
        &self.0
    }
}

impl Drop for ArcnaploTesztfajl {
    fn drop(&mut self) {
        let _ = std::fs::remove_file(&self.0);
    }
}

struct TesztMappa(PathBuf);

impl TesztMappa {
    fn uj(nev: &str) -> Result<Self, String> {
        let gyoker = Path::new(env!("CARGO_MANIFEST_DIR"))
            .ancestors()
            .nth(2)
            .ok_or_else(|| "nem talalhato a munkafa gyokere".to_string())?
            .join(".tmp")
            .join(format!("picarust-{nev}-{}", std::process::id()));
        if gyoker.exists() {
            std::fs::remove_dir_all(&gyoker).map_err(|hiba| hiba.to_string())?;
        }
        std::fs::create_dir_all(&gyoker).map_err(|hiba| hiba.to_string())?;
        Ok(Self(gyoker))
    }
}

impl std::ops::Deref for TesztMappa {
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

#[test]
fn indulo_mappafa_es_arcnaplo_eredmenye_uzenetben_erkezik() -> Result<(), String> {
    let gyoker = TesztMappa::uj("indulo")?;
    let album = gyoker.join("album");
    std::fs::create_dir_all(&album).map_err(|hiba| hiba.to_string())?;
    std::fs::write(album.join("foto.jpg"), b"teszt").map_err(|hiba| hiba.to_string())?;
    let arcnaplo_ut = gyoker.join("arcok.tsv");
    std::fs::write(&arcnaplo_ut, "felismert\t0\n").map_err(|hiba| hiba.to_string())?;

    let (ki, be) = mpsc::channel();
    indit_indulo_beolvasas(gyoker.to_path_buf(), arcnaplo_ut, ki);
    let eredmeny = be
        .recv_timeout(Duration::from_secs(3))
        .map_err(|hiba| format!("nem erkezett meg az indulo eredmeny: {hiba}"))?;
    let Eredmeny::Indulo(Ok(InduloAdat {
        mappak,
        arc_kesz_kulcsok,
    })) = eredmeny
    else {
        return Err("nem az indulo mappak es arcnaplo erkezett meg".to_string());
    };

    assert_eq!(mappak.len(), 1);
    assert_eq!(mappak[0].nev, "album");
    assert!(arc_kesz_kulcsok.contains("felismert"));
    Ok(())
}

#[test]
fn indulo_indexbetoltes_csillagot_es_albumot_is_tovabbit() -> Result<(), String> {
    let gyoker = TesztMappa::uj("csillag-album-indulo")?;
    let album_mappa = gyoker.join("album");
    std::fs::create_dir_all(&album_mappa).map_err(|hiba| hiba.to_string())?;
    let foto_ut = album_mappa.join("csillagos.png");
    RgbImage::from_pixel(8, 8, Rgb([120, 80, 40]))
        .save_with_format(&foto_ut, ImageFormat::Png)
        .map_err(|hiba| hiba.to_string())?;
    std::fs::write(
        album_mappa.join(".picasa.ini"),
        "[.album:teszt-album]\nname=Tesztalbum\ntoken=teszt-album\n\
         [csillagos.png]\nstar=yes\nalbums=teszt-album\n",
    )
    .map_err(|hiba| hiba.to_string())?;

    let gyorstar = gyoker.join("gyorstar");
    let (ki, be) = mpsc::channel();
    indit_indulo_beolvasas_nezetre(gyoker.to_path_buf(), gyorstar, gyoker.join("arcok.tsv"), ki);

    let hatarido = Instant::now() + Duration::from_secs(3);
    let mut csillagok = None;
    let mut album_tagok = None;
    while (csillagok.is_none() || album_tagok.is_none()) && Instant::now() < hatarido {
        let maradek = hatarido.saturating_duration_since(Instant::now());
        let eredmeny = be
            .recv_timeout(maradek)
            .map_err(|hiba| format!("az induló indexadat nem érkezett meg: {hiba}"))?;
        match eredmeny {
            Eredmeny::Csillagok { kepek } => csillagok = Some(kepek),
            Eredmeny::AlbumAdat(lista, _) => {
                album_tagok = Some(lista.lathato_tagok("]star"));
            }
            _ => {}
        }
    }

    assert_eq!(
        csillagok,
        Some(HashSet::from([foto_ut.clone()])),
        "a csillagútvonal az indexből jusson el a háttérüzenetbe"
    );
    assert_eq!(
        album_tagok,
        Some(vec![foto_ut]),
        "az albumforrás is maradjon bekötve az induló indexbetöltésbe"
    );
    Ok(())
}

#[test]
fn arcnaplo_beolvas_hianyzo_fajlnal_ures_halmaz() -> Result<(), String> {
    let ut = ArcnaploTesztfajl::uj("hianyzik")?;

    assert!(!ut.exists());
    assert!(arcnaplo_beolvas(&ut).is_empty());
    Ok(())
}

#[test]
fn arcnaplo_beolvas_kihagyja_a_tabulator_nelkuli_sort() -> Result<(), String> {
    let ut = ArcnaploTesztfajl::uj("sorok")?;
    let elso = arcnaplo::kulcs(Path::new("album/elso.jpg"), 12, 34);
    let masodik = arcnaplo::kulcs(Path::new("album/masodik.jpg"), 56, 78);
    std::fs::write(&*ut, format!("hibas sor\n{elso}\t2\n{masodik}\t0\n"))
        .map_err(|hiba| hiba.to_string())?;

    assert_eq!(arcnaplo_beolvas(&ut), HashSet::from([elso, masodik]));
    Ok(())
}

#[test]
fn arcnaplo_hozzafuz_es_beolvas_korforgasa_megorizi_a_kulcsot() -> Result<(), String> {
    let ut = ArcnaploTesztfajl::uj("korforgas")?;
    let kep_ut = Path::new("album/foto.jpg");
    let vart = arcnaplo::kulcs(kep_ut, 123, 456);
    arcnaplo::hozzafuz(&ut, kep_ut, 123, 456, 3).map_err(|hiba| hiba.to_string())?;

    assert_eq!(arcnaplo_beolvas(&ut), HashSet::from([vart]));
    Ok(())
}

#[test]
fn indulo_inditoja_visszater_a_beolvasas_befejezese_elott() -> Result<(), String> {
    let (elindult_ki, elindult_be) = mpsc::channel();
    let (folytatas_ki, folytatas_be) = mpsc::channel();
    let (indito_visszatert_ki, indito_visszatert_be) = mpsc::channel();
    let (eredmeny_ki, eredmeny_be) = mpsc::channel();

    let indito = std::thread::spawn(move || {
        indit_indulo_beolvasassal(eredmeny_ki, move || {
            let _ = elindult_ki.send(());
            let _ = folytatas_be.recv();
            Ok(InduloAdat {
                mappak: Vec::new(),
                arc_kesz_kulcsok: HashSet::new(),
            })
        });
        let _ = indito_visszatert_ki.send(());
    });

    elindult_be
        .recv_timeout(Duration::from_secs(3))
        .map_err(|hiba| format!("a cserelt beolvaso nem indult el: {hiba}"))?;
    let indito_visszatert = indito_visszatert_be
        .recv_timeout(Duration::from_secs(10))
        .is_ok();
    let _ = folytatas_ki.send(());
    indito
        .join()
        .map_err(|_| "az indito szal panikolt".to_string())?;
    assert!(
        indito_visszatert,
        "az indito hivas a beolvasas befejezese elott terjen vissza"
    );
    assert!(matches!(
        eredmeny_be.recv_timeout(Duration::from_secs(3)),
        Ok(Eredmeny::Indulo(Ok(_)))
    ));
    Ok(())
}

#[test]
fn mar_feldolgozott_kep_kimarad_az_arckeresesbol() {
    let foto = Foto {
        ut: PathBuf::from("album/foto.jpg"),
        meret: 123,
        mtime_ns: 456,
    };
    let feldolgozott = HashSet::from([arcnaplo::kulcs(&foto.ut, foto.meret, foto.mtime_ns)]);

    assert!(arckeresesbol_kimarad(&foto, &feldolgozott));
    assert!(!arckeresesbol_kimarad(
        &Foto {
            ut: PathBuf::from("album/uj.jpg"),
            ..foto
        },
        &feldolgozott
    ));
}

#[test]
fn indulo_hibanal_es_panikhataron_is_uzenetet_kuld() -> Result<(), String> {
    let (ki, be) = mpsc::channel();
    indit_indulo_beolvasassal(ki, || Err("teszt beolvasasi hiba".to_string()));
    assert!(matches!(
        be.recv_timeout(Duration::from_secs(3)),
        Ok(Eredmeny::Indulo(Err(hiba))) if hiba == "teszt beolvasasi hiba"
    ));

    let (ki, be) = mpsc::channel();
    indit_indulo_beolvasassal(ki, || -> Result<InduloAdat, String> {
        std::panic::resume_unwind(Box::new("tesztpanik"))
    });
    assert!(matches!(
        be.recv_timeout(Duration::from_secs(3)),
        Ok(Eredmeny::Indulo(Err(_)))
    ));
    Ok(())
}

#[test]
fn hianyzo_modellnel_a_hattermunka_kereses_nelkul_folytatodik() -> Result<(), String> {
    let gyoker = TesztMappa::uj("arckereso")?;
    let kep_ut = gyoker.join("valodi-tesztkep.jpg");
    RgbImage::from_pixel(400, 300, Rgb([20, 40, 60]))
        .save_with_format(&kep_ut, ImageFormat::Jpeg)
        .map_err(|hiba| hiba.to_string())?;
    let foto = Foto {
        meret: std::fs::metadata(&kep_ut)
            .map_err(|hiba| hiba.to_string())?
            .len(),
        ut: kep_ut,
        mtime_ns: 0,
    };
    let gyorstar = gyoker.join("gyorstar");
    let belyeg_ut = belyegkep::gyorstar_ut(&gyorstar, &foto.ut, foto.meret, foto.mtime_ns);
    let azonosito = std::process::id();
    let naploja = gyoker.join(format!("arcok-{azonosito}.tsv"));

    let (belyeg_ki, belyeg_be) = mpsc::channel();
    let sor = Arc::new(Sorban::uj());
    sor.hatter([Munka {
        id: 41,
        foto: foto.clone(),
        mutat: true,
    }]);
    indit_belyegkep_szalak(1, &sor, &belyeg_ki, &gyorstar);

    let szamlalo = Arc::new(ArcSzamlalo::default());
    szamlalo.osszes.store(1, Ordering::SeqCst);
    let kuldo = indit_arckereso(
        gyoker.join(format!("nem-letezo-modell-{azonosito}.onnx")),
        naploja.clone(),
        Arc::clone(&szamlalo),
    );
    let vart_foto = foto.clone();
    kuldo.send(foto).map_err(|hiba| hiba.to_string())?;
    drop(kuldo);

    let belyeg = belyeg_be
        .recv_timeout(Duration::from_secs(3))
        .map_err(|hiba| format!("a belyegkep-munkas nem adott eredmenyt: {hiba}"))?;
    match belyeg {
        Eredmeny::Belyegkep {
            id: 41,
            foto: kapott,
            kep: Some(kep),
            ..
        } if kapott == vart_foto && (kep.szel, kep.mag) == (144, 108) => {}
        Eredmeny::Belyegkep { kep: None, .. } => {
            return Err("a bélyegképmunkás nem készített képet".to_string());
        }
        Eredmeny::Belyegkep { kep: Some(kep), .. } => {
            return Err(format!("varatlan belyegkepmeret: {}x{}", kep.szel, kep.mag));
        }
        _ => return Err("a belyegkep-munkas varatlan eredmenyt adott".to_string()),
    }
    if !belyeg_ut.is_file() {
        return Err("a belyegkep-munkas nem mentette a gyorstarba a kepet".to_string());
    }

    let hatarido = Instant::now() + Duration::from_secs(3);
    while szamlalo.kesz.load(Ordering::SeqCst) == 0 && Instant::now() < hatarido {
        std::thread::sleep(Duration::from_millis(10));
    }
    if szamlalo.kesz.load(Ordering::SeqCst) != 1 {
        return Err("a hianyzo modell melletti munka nem fejezodott be".to_string());
    }
    assert!(
        !naploja.exists(),
        "a hianyzo modell mellett arckeresesi naplo keszult"
    );
    Ok(())
}

/// A PicasaPy `test_video_thumbnail_timeout_4273.py` mintája a valódi soron:
/// egy szállal előbb beragadt videó, utána fotó megy át, és a sor nem áll meg.
/// A dekóder parancs cserélhető: a próba szándékosan beragadt parancsot ad
/// `ffmpeg` helyett, így a próba `ffmpeg` nélkül is zöld, és a videó
/// eredménye az öt másodperces határ körül jön, nem azonnal és nem sokkal
/// később.
#[cfg(unix)]
#[test]
fn a_beragadt_videodekodolo_mellett_a_belyegkepsor_tovabbhalad() -> Result<(), String> {
    use crate::belyeg_szerkesztes::indit_belyegkep_szalak_dekoderrel;
    use std::os::unix::fs::PermissionsExt;

    let gyoker = TesztMappa::uj("beragadt-video-sor")?;
    let video_ut = gyoker.join("beragadt.mp4");
    std::fs::write(&video_ut, b"nem valodi video").map_err(|hiba| hiba.to_string())?;
    let dekoder = gyoker.join("beragado-dekoder.sh");
    std::fs::write(&dekoder, "#!/bin/sh\nexec sleep 30\n").map_err(|hiba| hiba.to_string())?;
    std::fs::set_permissions(&dekoder, std::fs::Permissions::from_mode(0o755))
        .map_err(|hiba| hiba.to_string())?;
    let foto_ut = gyoker.join("foto.png");
    RgbImage::from_pixel(160, 80, Rgb([40, 90, 220]))
        .save_with_format(&foto_ut, ImageFormat::Png)
        .map_err(|hiba| hiba.to_string())?;
    let foto = |ut: &Path| -> Result<Foto, String> {
        let adat = std::fs::metadata(ut).map_err(|hiba| hiba.to_string())?;
        Ok(Foto {
            ut: ut.to_path_buf(),
            meret: adat.len(),
            mtime_ns: pr_scan::modositasi_ido_ns(&adat),
        })
    };

    let sor = Arc::new(Sorban::uj());
    let (ki, be) = mpsc::channel();
    sor.hatter([
        Munka {
            id: 1,
            foto: foto(&video_ut)?,
            mutat: true,
        },
        Munka {
            id: 2,
            foto: foto(&foto_ut)?,
            mutat: true,
        },
    ]);
    let kezdete = Instant::now();
    indit_belyegkep_szalak_dekoderrel(1, &sor, &ki, &gyoker.join("gyorstar"), Some(dekoder));

    // A videó eredménye kép nélkül jön: a sor nem ragadt be rajta.
    let elso = be
        .recv_timeout(Duration::from_secs(8))
        .map_err(|hiba| format!("a videó eredménye nem érkezett meg: {hiba}"))?;
    match elso {
        Eredmeny::Belyegkep {
            id: 1, kep: None, ..
        } => {}
        Eredmeny::Belyegkep { id, kep, .. } => {
            return Err(format!(
                "váratlan eredmény a videóra: id {id}, kép {}",
                kep.is_some()
            ));
        }
        _ => return Err("váratlan eredmény érkezett a videóra".to_string()),
    }
    assert!(
        kezdete.elapsed() >= Duration::from_secs(4),
        "a videó eredménye a határidő előtt jött: {:?}",
        kezdete.elapsed()
    );
    assert!(
        kezdete.elapsed() <= Duration::from_secs(8),
        "a videó eredménye nyolc másodpercnél később jött: {:?}",
        kezdete.elapsed()
    );
    // Az időtúllépő videó a PicasaPy szerint sérült képként is jelentkezik (#1116).
    let jelzes = be
        .recv_timeout(Duration::from_secs(2))
        .map_err(|hiba| format!("a sérült kép jelzése nem érkezett meg: {hiba}"))?;
    match jelzes {
        Eredmeny::Serult(crate::serult_kep::SerultUzenet::Talalat(ut)) if ut == video_ut => {}
        _ => return Err("az időtúllépő videó nem jelzett sérült képet".to_string()),
    }
    // A következő fotó bélyegképe is elkészül ugyanazon az egy szállal.
    let masodik = be
        .recv_timeout(Duration::from_secs(20))
        .map_err(|hiba| format!("a fotó eredménye nem érkezett meg: {hiba}"))?;
    match masodik {
        Eredmeny::Belyegkep {
            id: 2,
            kep: Some(kep),
            ..
        } if kep.szel > 0 && kep.mag > 0 => {}
        _ => return Err("a fotó bélyegképe nem készült el".to_string()),
    }
    assert!(
        kezdete.elapsed() < Duration::from_secs(20),
        "a sor túl sokáig állt a videón"
    );
    Ok(())
}

/// A videó dekódolás alapértéke legfeljebb öt másodperc.
#[test]
fn a_video_idohatar_alaperteke_legfeljebb_ot_masodperc() {
    assert!(pr_thumbs::belyegkep::VIDEO_IDOHATAR <= Duration::from_secs(5));
}
