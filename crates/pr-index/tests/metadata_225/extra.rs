use super::*;

#[test]
fn jpeg_szegmensek_kozti_nullat_atlepi_a_picasapy_szerint() -> Result<(), String> {
    let gy = TesztMappa::uj("jpeg-szemet")?;
    let root = gy.join("library");
    let album = root.join("album");
    fs::create_dir_all(&album).map_err(|hiba| hiba.to_string())?;
    fs::copy(
        generalt_mintak(&root)?.join("jpeg-garbage.jpg"),
        album.join("jpeg-garbage.jpg"),
    )
    .map_err(|hiba| hiba.to_string())?;
    let mut index = Index::megnyit(&gy.join("index.sqlite")).map_err(|hiba| hiba.to_string())?;
    index
        .frissit(&fa_beolvas(&root))
        .map_err(|hiba| hiba.to_string())?;

    let kep = index
        .kepek_bongeszeshez(&album)
        .map_err(|hiba| hiba.to_string())?
        .into_iter()
        .next()
        .ok_or_else(|| "a JPEG mintakép hiányzik az indexből".to_string())?;

    assert_eq!(kep.taken_at.as_deref(), Some("2024-05-06T07:08:09"));
    assert_eq!(kep.orientation, 6);
    assert_eq!((kep.width, kep.height), (Some(3), Some(2)));
    assert_eq!(kep.exif_lat, Some(-41.4));
    assert_eq!(kep.exif_lon, Some(-72.5));
    Ok(())
}

#[cfg(unix)]
#[test]
fn frissites_a_fajlolvasas_kozben_nem_tartja_az_irasizarat() -> Result<(), String> {
    let gy = TesztMappa::uj("olvasas-tranzakcion-kivul")?;
    let album = gy.join("album");
    fs::create_dir_all(&album).map_err(|hiba| hiba.to_string())?;
    let foto = album.join("lassu.jpg");
    let mkfifo = Command::new("mkfifo")
        .arg(&foto)
        .status()
        .map_err(|hiba| format!("az mkfifo nem indítható: {hiba}"))?;
    if !mkfifo.success() {
        return Err("az mkfifo nem tudta létrehozni a tesztcsövet".to_string());
    }
    let metadata = fs::metadata(&foto).map_err(|hiba| hiba.to_string())?;
    let mtime_ns = metadata
        .modified()
        .ok()
        .and_then(|ido| ido.duration_since(UNIX_EPOCH).ok())
        .map(|ido| ido.as_nanos())
        .unwrap_or_default();
    let adatbazis = gy.join("index.sqlite");
    let index = Index::megnyit(&adatbazis).map_err(|hiba| hiba.to_string())?;
    let mappa = Mappa {
        ut: album,
        nev: "album".to_string(),
        fotok: vec![Foto {
            ut: foto.clone(),
            meret: metadata.len(),
            mtime_ns,
        }],
    };
    let munkas = std::thread::spawn(move || {
        let mut index = index;
        index.frissit(&[mappa]).map_err(|hiba| hiba.to_string())
    });
    let mut iro = OpenOptions::new()
        .write(true)
        .open(&foto)
        .map_err(|hiba| hiba.to_string())?;
    let zar_sikerult = {
        let zar = rusqlite::Connection::open(&adatbazis).map_err(|hiba| hiba.to_string())?;
        zar.busy_timeout(Duration::from_millis(100))
            .map_err(|hiba| hiba.to_string())?;
        let eredmeny = zar.execute_batch("BEGIN IMMEDIATE");
        if eredmeny.is_ok() {
            zar.execute_batch("ROLLBACK")
                .map_err(|hiba| hiba.to_string())?;
        }
        eredmeny.is_ok()
    };
    iro.write_all(b"\xff\xd8\xff\xc0\x00\x0b\x08\x00\x02\x00\x03\x01\x01\x11\x00\xff\xda\x00\x08\x01\x01\x00\x00\x3f\x00")
        .map_err(|hiba| hiba.to_string())?;
    drop(iro);
    let eredmeny = munkas
        .join()
        .map_err(|_| "az indexelő munkaszál összeomlott".to_string())?;

    assert!(
        zar_sikerult,
        "a kép olvasása alatt az adatbázis írási zár alatt állt"
    );
    assert!(eredmeny.is_ok());
    Ok(())
}

#[test]
fn kiegeszito_mezok_picasapy_meresevel_egyeznek_es_frissulnek() -> Result<(), String> {
    let gy = TesztMappa::uj("kiegeszito-oracle")?;
    let root = gy.join("library");
    fs::create_dir_all(&root).map_err(|hiba| hiba.to_string())?;
    kiegeszito_minta(&root)?;
    let mut index = Index::megnyit(&gy.join("index.sqlite")).map_err(|hiba| hiba.to_string())?;
    index
        .frissit(&fa_beolvas(&root))
        .map_err(|hiba| hiba.to_string())?;
    let mappak = [
        "album-both",
        "album-dot-directory",
        "album-extra",
        "album-legacy",
    ];
    oracle_osszevet(
        &oracle_sorok_mappak(&index, &root, &mappak)?,
        PICASAPY_225_KIEGESZITO_ORACLE,
    )?;

    let foto = root.join("album-extra/changed.jpg");
    let mut bajtok = fs::read(&foto).map_err(|hiba| hiba.to_string())?;
    let regi_datum = b"2024:05:06 07:08:09";
    let hely = bajtok
        .windows(regi_datum.len())
        .position(|ablak| ablak == regi_datum)
        .ok_or_else(|| "a megváltoztatandó EXIF-dátum nem található".to_string())?;
    bajtok[hely..hely + regi_datum.len()].copy_from_slice(b"2025:05:06 07:08:09");
    fs::write(&foto, bajtok).map_err(|hiba| hiba.to_string())?;
    ido_beallit(&foto, 1_700_000_018_000_000_000)?;
    index
        .frissit(&fa_beolvas(&root))
        .map_err(|hiba| hiba.to_string())?;
    let kep = index
        .kepek_bongeszeshez(&root.join("album-extra"))
        .map_err(|hiba| hiba.to_string())?
        .into_iter()
        .find(|kep| kep.ut.file_name().is_some_and(|nev| nev == "changed.jpg"))
        .ok_or_else(|| "a megváltoztatott kép nem található az indexben".to_string())?;
    let fejlec = PICASAPY_225_KIEGESZITO_ORACLE
        .lines()
        .next()
        .ok_or_else(|| "hiányzik a kiegészítő orákulum fejléce".to_string())?;
    let tenyleges = format!("{fejlec}\n{}", oracle_kep_sor(&root, &kep)?);
    let vart = format!("{fejlec}\n{PICASAPY_225_INCREMENTAL_ORACLE}");
    oracle_osszevet(&tenyleges, &vart)?;
    Ok(())
}
