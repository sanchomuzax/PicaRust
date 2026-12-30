/// A `maradek.txt` `index <nev>` sorának naplószövege: a PicasaPy `str(error)`-ja.
fn mert_index_hiba(nev: &str) -> Result<String, String> {
    let meres = String::from_utf8(minta("maradek.txt")?).map_err(|h| h.to_string())?;
    let kezdet = format!("index {nev} ");
    meres
        .lines()
        .find(|sor| sor.starts_with(&kezdet))
        .and_then(|sor| sor.split_once("naplo='"))
        .and_then(|(_, tobbi)| tobbi.split_once('\''))
        .map(|(szoveg, _)| szoveg.to_owned())
        .ok_or_else(|| format!("nincs mérés: {kezdet}"))
}
/// Nem nyitható indexnél, mint a PicasaPy-nál, egy kép sem íródik, és felületi üzenet sem
/// jön, csak napló (#1018).
#[test]
fn a_jegy_912_nem_nyithato_indexnel_egy_uzenet_jon_es_egy_kep_sem_irodik() -> Result<(), String> {
    let gyoker = ideiglenes_mappa("hibas-index")?;
    let eredeti = minta("bemenet_1.jpg")?;
    let cel = idopont(2024, 1, 2, 3, 4, 5)?;
    let koteg: Vec<_> = ["a.jpg", "b.jpg", "c.jpg"].iter().map(|nev| (gyoker.join(nev), cel)).collect();
    for (ut, _) in &koteg {
        fs::write(ut, &eredeti).map_err(|h| h.to_string())?;
    }
    let gyorstar = gyoker.join("gyorstar");
    fs::create_dir_all(gyorstar.join(crate::munkasok::INDEX_FAJL)).map_err(|h| h.to_string())?;
    TESZT_NAPLO.with(|naplo| naplo.borrow_mut().clear());
    let eredmeny = koteg_iras(&koteg, Some(&gyorstar), |_, _| true);
    let naplok = TESZT_NAPLO.with(|naplo| naplo.borrow().clone());
    assert_eq!(naplok.len(), 1, "{naplok:?}");
    assert!(naplok[0].contains(&mert_index_hiba("mappa")?), "{}", naplok[0]);
    assert!(eredmeny.hibak.is_empty(), "felületi üzenet jött: {:?}", eredmeny.hibak);
    assert!(eredmeny.frissitesek.is_empty());
    for (ut, _) in &koteg {
        assert_eq!(fs::read(ut).map_err(|h| h.to_string())?, eredeti);
    }
    let _ = fs::remove_dir_all(&gyoker);
    Ok(())
}
/// A köteg közben elromló index megállítja a köteget: a hátralévő képek érintetlenek.
#[test]
fn a_jegy_912_a_koteg_kozben_elromlo_index_megallitja_a_koteget() -> Result<(), String> {
    let eredeti = minta("bemenet_1.jpg")?;
    let cel = idopont(2024, 1, 2, 3, 4, 5)?;
    // az első kép írása után romlik el: egyszer az index írása, egyszer a következő megnyitása
    for (mappa_neve, kepenkent) in [("romlik-iraskor", false), ("romlik-megnyitaskor", true)] {
        let fajlok = [("a.jpg", eredeti.as_slice()), ("b.jpg", eredeti.as_slice()), ("c.jpg", eredeti.as_slice())];
        let (gyoker, kepek, gyorstar, index_ut) = gyujtemeny(mappa_neve, &fajlok)?;
        bejarva(&index_ut, &kepek)?;
        let romlo = index_ut.clone();
        if !kepenkent {
            teszt_indexiras_elott(move || {
                fs::write(&romlo, b"ez nem adatbazis ".repeat(400)).is_ok()
            });
        }
        let koteg: Vec<_> = ["a.jpg", "b.jpg", "c.jpg"].iter().map(|nev| (kepek.join(nev), cel)).collect();
        TESZT_NAPLO.with(|naplo| naplo.borrow_mut().clear());
        let eredmeny = koteg_iras(&koteg, Some(&gyorstar), |sorszam, _| {
            if kepenkent && sorszam == 2 {
                let _ = fs::remove_file(&index_ut);
                let _ = fs::create_dir(&index_ut);
            }
            true
        });
        assert!(eredmeny.hibak.is_empty(), "{mappa_neve}: felületi üzenet");
        let naplok = TESZT_NAPLO.with(|naplo| naplo.borrow().clone());
        assert_eq!(naplok.len(), 1, "{mappa_neve}: {naplok:?}");
        let mert = mert_index_hiba(if kepenkent { "mappa" } else { "szemet" })?;
        assert!(naplok[0].contains(&mert), "{mappa_neve}: {}", naplok[0]);
        assert_eq!(eredmeny.frissitesek.len(), 1, "{mappa_neve}");
        assert_ne!(fs::read(&koteg[0].0).map_err(|h| h.to_string())?, eredeti);
        for (ut, _) in &koteg[1..] {
            assert_eq!(fs::read(ut).map_err(|h| h.to_string())?, eredeti, "{mappa_neve}");
        }
        let _ = fs::remove_dir_all(&gyoker);
    }
    Ok(())
}
/// Hiányzó képfájl esetén a köteg megáll (#1018): az előtte írt kép tartalma és indexben
/// álló dátuma az új idő, a fájlideje az eredeti marad. Ez eltérés a PicasaPy-tól, ahol a
/// megszakadt mappa indexe nem frissül. A hátralévő kép érintetlen, és egyetlen, a
/// PicasaPy alakját követő üzenet jön, index nélkül is.
#[test]
fn a_hianyzo_kep_megallitja_a_koteget_es_egy_uzenet_jon() -> Result<(), String> {
    // az útvonal alakja aposztróf, fordított perjel és vezérlő jel esetén is a Python alakja
    assert_eq!(python_ut_repr(Path::new("a'b.jpg")), "\"a'b.jpg\"");
    assert_eq!(python_ut_repr(Path::new("a\\b\u{1}.jpg")), "'a\\\\b\\x01.jpg'");
    // a nem nyomtatható jelek a Python kilépő alakját kapják, nem nyersen állnak
    assert_eq!(python_ut_repr(Path::new("a\u{200b}b.jpg")), "'a\\u200bb.jpg'");
    assert_eq!(python_ut_repr(Path::new("a\u{85}b.jpg")), "'a\\x85b.jpg'");
    assert_eq!(python_ut_repr(Path::new("a\u{2003}b.jpg")), "'a\\u2003b.jpg'");
    assert_eq!(python_ut_repr(Path::new("a\u{2028}b.jpg")), "'a\\u2028b.jpg'");
    assert_eq!(python_ut_repr(Path::new("a\u{3000}b.jpg")), "'a\\u3000b.jpg'");
    assert_eq!(python_ut_repr(Path::new("a\u{feff}b.jpg")), "'a\\ufeffb.jpg'");
    #[cfg(unix)]
    {
        use std::os::unix::ffi::OsStrExt;
        let nev = std::ffi::OsStr::from_bytes(b"a\xffb.jpg");
        assert_eq!(python_ut_repr(Path::new(nev)), "'a\\udcffb.jpg'");
    }
    let eredeti = minta("bemenet_1.jpg")?;
    let cel = idopont(2024, 1, 2, 3, 4, 5)?;
    let esetek = [
        ("hianyzo-elso", ["nincs.jpg", "a.jpg", "b.jpg"], 0usize),
        ("hianyzo-kozep", ["a.jpg", "nincs.jpg", "b.jpg"], 1usize),
    ];
    for (nev, sorrend, irtak) in esetek {
        let fajlok = [("a.jpg", eredeti.as_slice()), ("b.jpg", eredeti.as_slice())];
        let (gyoker, kepek, gyorstar, index_ut) = gyujtemeny(nev, &fajlok)?;
        bejarva(&index_ut, &kepek)?;
        let koteg: Vec<_> = sorrend.iter().map(|n| (kepek.join(n), cel)).collect();
        let a_eredeti_ideje = fs::metadata(kepek.join("a.jpg")).map_err(|h| h.to_string())?.modified().map_err(|h| h.to_string())?;
        let eredmeny = koteg_iras(&koteg, Some(&gyorstar), |_, _| true);
        assert_eq!(eredmeny.frissitesek.len(), irtak, "{nev}");
        assert_eq!(eredmeny.hibak.len(), 1, "{nev}: {:?}", eredmeny.hibak);
        let jel = if cfg!(windows) { "WinError" } else { "Errno" };
        let vart_ut = python_ut_repr(&kepek.join("nincs.jpg"));
        assert!(eredmeny.hibak[0].starts_with(&format!("[{jel} 2] ")), "{nev}: {}", eredmeny.hibak[0]);
        assert!(eredmeny.hibak[0].ends_with(&vart_ut), "{nev}: {}", eredmeny.hibak[0]);
        #[cfg(not(windows))]
        assert!(eredmeny.hibak[0].contains("No such file or directory"), "{nev}: {}", eredmeny.hibak[0]);
        assert!(!eredmeny.hibak[0].contains("(os error"), "{nev}: {}", eredmeny.hibak[0]);
        let a_tartalma = fs::read(kepek.join("a.jpg")).map_err(|h| h.to_string())?;
        assert_eq!(a_tartalma == eredeti, irtak == 0, "{nev}: az a.jpg tartalma");
        let a_ideje = if irtak == 1 { "2024-01-02T03:04:05" } else { "2022-05-10T14:30:00" };
        assert_eq!(index_ideje(&index_ut, "a.jpg")?.as_deref(), Some(a_ideje), "{nev}");
        assert_eq!(fs::read(kepek.join("b.jpg")).map_err(|h| h.to_string())?, eredeti, "{nev}");
        assert_eq!(index_ideje(&index_ut, "b.jpg")?.as_deref(), Some("2022-05-10T14:30:00"), "{nev}");
        if irtak == 1 {
            let a_ideje_most = fs::metadata(kepek.join("a.jpg")).map_err(|h| h.to_string())?.modified().map_err(|h| h.to_string())?;
            assert_eq!(a_ideje_most, a_eredeti_ideje, "{nev}: a fájlidő megmarad");
        }
        let _ = fs::remove_dir_all(&gyoker);
    }
    // index nélkül is megáll a köteg a hiányzó képnél, a hátralévő érintetlen
    let fajlok = [("a.jpg", eredeti.as_slice()), ("b.jpg", eredeti.as_slice())];
    let (gyoker, kepek, _gyorstar, _index_ut) = gyujtemeny("hianyzo-index-nelkul", &fajlok)?;
    let koteg: Vec<_> = ["a.jpg", "nincs.jpg", "b.jpg"].iter().map(|n| (kepek.join(n), cel)).collect();
    let eredmeny = koteg_iras(&koteg, None, |_, _| true);
    assert_eq!(eredmeny.frissitesek.len(), 1);
    assert_eq!(eredmeny.hibak.len(), 1, "{:?}", eredmeny.hibak);
    assert_eq!(fs::read(kepek.join("b.jpg")).map_err(|h| h.to_string())?, eredeti);
    let _ = fs::remove_dir_all(&gyoker);
    Ok(())
}
/// A köteg elején álló sérült kép nem állítja meg a többi írását (#1018, visszaállított próba).
#[test]
fn a_koteg_elejen_allo_hibas_kep_nem_allitja_meg_a_tobbit() -> Result<(), String> {
    let eredeti = minta("bemenet_1.jpg")?;
    let fajlok = [("serult.jpg", b"\xff\xd8\xff\xe1\x00".as_slice()), ("a.jpg", eredeti.as_slice())];
    let (gyoker, kepek, gyorstar, index_ut) = gyujtemeny("hibas-elso", &fajlok)?;
    let cel = idopont(2024, 1, 2, 3, 4, 5)?;
    let koteg: Vec<_> = ["serult.jpg", "a.jpg"].iter().map(|nev| (kepek.join(nev), cel)).collect();
    let eredmeny = koteg_iras(&koteg, Some(&gyorstar), |_, _| true);
    let irtak: Vec<_> = eredmeny.frissitesek.iter().map(|f| (f.ut.clone(), f.exif_frissult)).collect();
    assert_eq!(irtak, [(kepek.join("serult.jpg"), false), (kepek.join("a.jpg"), true)]);
    for nev in ["serult.jpg", "a.jpg"] {
        assert_eq!(index_ideje(&index_ut, nev)?.as_deref(), Some("2024-01-02T03:04:05"), "{nev}");
    }
    let _ = fs::remove_dir_all(&gyoker);
    Ok(())
}
/// A kézzel beállított dátumok az indexből, útvonal szerint.
fn kezi_datumok(index_ut: &Path) -> Result<Vec<(PathBuf, String)>, String> {
    pr_index::Index::megnyit(index_ut)
        .and_then(|index| index.kezi_datumok())
        .map_err(|h| h.to_string())
}
/// A PicasaPy videós próbái (`test_timestamp_video_4885.py`): a videó dátuma az index
/// kézi dátumába kerül, a fájl érintetlen, újra bejárás után is megmarad; ugyanabban a
/// kötegben a JPEG dátuma a fájlba íródik, kézi dátum nélkül.
#[test]
fn a_video_datuma_az_indexben_marad_ujrabejaras_utan_is() -> Result<(), String> {
    let film: &[u8] = b"\x00\x00\x00\x18ftypmp42videotartalom";
    let kep = minta("bemenet_1.jpg")?;
    let fajlok = [("film.mp4", film), ("kep.jpg", kep.as_slice())];
    let (gyoker, kepek, gyorstar, index_ut) = gyujtemeny("video-index", &fajlok)?;
    bejarva(&index_ut, &kepek)?;
    let cel = idopont(2021, 5, 6, 7, 8, 9)?;
    let koteg = [(kepek.join("film.mp4"), cel), (kepek.join("kep.jpg"), cel)];
    let eredmeny = koteg_iras(&koteg, Some(&gyorstar), |_, _| true);
    assert_eq!(eredmeny.hibak, Vec::<String>::new());
    let irtak: Vec<_> = eredmeny
        .frissitesek
        .iter()
        .map(|f| (f.ut.clone(), f.exif_frissult))
        .collect();
    assert_eq!(
        irtak,
        [(kepek.join("film.mp4"), false), (kepek.join("kep.jpg"), true)]
    );
    assert_eq!(fs::read(kepek.join("film.mp4")).map_err(|h| h.to_string())?, film);
    assert_eq!(
        kezi_datumok(&index_ut)?,
        [(kepek.join("film.mp4"), "2021-05-06T07:08:09".to_owned())]
    );
    for nev in ["film.mp4", "kep.jpg"] {
        assert_eq!(index_ideje(&index_ut, nev)?.as_deref(), Some("2021-05-06T07:08:09"), "{nev}");
    }
    // a fájl nem változott, a mappa újrapásztázása sem viszi el a kézi dátumot
    bejarva(&index_ut, &kepek)?;
    assert_eq!(
        kezi_datumok(&index_ut)?,
        [(kepek.join("film.mp4"), "2021-05-06T07:08:09".to_owned())]
    );
    assert_eq!(index_ideje(&index_ut, "film.mp4")?.as_deref(), Some("2021-05-06T07:08:09"));
    let _ = fs::remove_dir_all(&gyoker);
    Ok(())
}
/// Csak videót tartalmazó mappa dátuma is az új időt kapja.
#[test]
fn csak_videot_tartalmazo_mappa_datuma_az_uj_ido() -> Result<(), String> {
    let film: &[u8] = b"\x00\x00\x00\x18ftypmp42videotartalom";
    let (gyoker, kepek, gyorstar, index_ut) = gyujtemeny("csak-video", &[("film.mp4", film)])?;
    bejarva(&index_ut, &kepek)?;
    let cel = idopont(2021, 5, 6, 7, 8, 9)?;
    let eredmeny = koteg_iras(&[(kepek.join("film.mp4"), cel)], Some(&gyorstar), |_, _| true);
    assert_eq!(eredmeny.hibak, Vec::<String>::new());
    let sorok = pr_index::Index::megnyit(&index_ut)
        .and_then(|index| index.mappa_rendezesi_sorok(false))
        .map_err(|h| h.to_string())?;
    let mappa = sorok
        .iter()
        .find(|sor| Path::new(&sor.ut) == kepek)
        .ok_or("nincs a mappa az indexben")?;
    assert_eq!(mappa.datum.as_deref(), Some("2021-05-06T07:08:09"));
    let _ = fs::remove_dir_all(&gyoker);
    Ok(())
}
/// A videó kétszer egy nappal lép, a fájl végig érintetlen.
#[test]
fn a_video_datuma_ketszer_egy_nappal_lep() -> Result<(), String> {
    let film: &[u8] = b"\x00\x00\x00\x18ftypmp42videotartalom";
    let (gyoker, kepek, gyorstar, index_ut) = gyujtemeny("video-eltolas", &[("film.mp4", film)])?;
    bejarva(&index_ut, &kepek)?;
    for (nap, vart) in [(5, "2020-03-05T10:00:00"), (6, "2020-03-06T10:00:00")] {
        let cel = idopont(2020, 3, nap, 10, 0, 0)?;
        let eredmeny = koteg_iras(&[(kepek.join("film.mp4"), cel)], Some(&gyorstar), |_, _| true);
        assert_eq!(eredmeny.hibak, Vec::<String>::new());
        assert_eq!(index_ideje(&index_ut, "film.mp4")?.as_deref(), Some(vart));
        assert_eq!(
            kezi_datumok(&index_ut)?,
            [(kepek.join("film.mp4"), vart.to_owned())]
        );
    }
    assert_eq!(fs::read(kepek.join("film.mp4")).map_err(|h| h.to_string())?, film);
    let _ = fs::remove_dir_all(&gyoker);
    Ok(())
}
/// Régi kézi dátum sikeres JPEG-írás után törlődik az indexből.
#[test]
fn regi_kezi_datum_sikeres_jpeg_iras_utan_torlodik() -> Result<(), String> {
    let fajlok = [("kep.jpg", b"nem jpeg".as_slice())];
    let (gyoker, kepek, gyorstar, index_ut) = gyujtemeny("regi-kezi", &fajlok)?;
    bejarva(&index_ut, &kepek)?;
    let regi = idopont(1999, 1, 1, 0, 0, 0)?;
    koteg_iras(&[(kepek.join("kep.jpg"), regi)], Some(&gyorstar), |_, _| true);
    assert_eq!(
        kezi_datumok(&index_ut)?,
        [(kepek.join("kep.jpg"), "1999-01-01T00:00:00".to_owned())]
    );
    fs::write(kepek.join("kep.jpg"), minta("bemenet_1.jpg")?).map_err(|h| h.to_string())?;
    let cel = idopont(2021, 5, 6, 7, 8, 9)?;
    let eredmeny = koteg_iras(&[(kepek.join("kep.jpg"), cel)], Some(&gyorstar), |_, _| true);
    assert_eq!(eredmeny.hibak, Vec::<String>::new());
    assert_eq!(eredmeny.frissitesek.len(), 1);
    assert!(eredmeny.frissitesek[0].exif_frissult);
    assert_eq!(kezi_datumok(&index_ut)?, Vec::<(PathBuf, String)>::new());
    assert_eq!(index_ideje(&index_ut, "kep.jpg")?.as_deref(), Some("2021-05-06T07:08:09"));
    let _ = fs::remove_dir_all(&gyoker);
    Ok(())
}
/// Írásvédett mappában a JPEG nem cserélhető: a fájl érintetlen, a dátum kézi dátum lesz.
#[cfg(unix)]
#[test]
fn irasvedett_mappaban_a_jpeg_kezi_datumot_kap() -> Result<(), String> {
    use std::os::unix::fs::PermissionsExt;
    let kep = minta("bemenet_1.jpg")?;
    let fajlok = [("kep.jpg", kep.as_slice())];
    let (gyoker, kepek, gyorstar, index_ut) = gyujtemeny("vedett-mappa", &fajlok)?;
    bejarva(&index_ut, &kepek)?;
    fs::set_permissions(&kepek, fs::Permissions::from_mode(0o555)).map_err(|h| h.to_string())?;
    // rendszergazdaként a jogosultság nem akadály: ott a .tmp helyén álló mappa állítja meg a cserét
    if fs::File::create(kepek.join("proba")).is_ok() {
        fs::create_dir(kepek.join("kep.jpg.tmp")).map_err(|h| h.to_string())?;
    }
    let cel = idopont(2021, 5, 6, 7, 8, 9)?;
    let eredmeny = koteg_iras(&[(kepek.join("kep.jpg"), cel)], Some(&gyorstar), |_, _| true);
    fs::set_permissions(&kepek, fs::Permissions::from_mode(0o755)).map_err(|h| h.to_string())?;
    assert_eq!(eredmeny.hibak, Vec::<String>::new());
    assert_eq!(eredmeny.frissitesek.len(), 1);
    assert!(!eredmeny.frissitesek[0].exif_frissult);
    assert_eq!(fs::read(kepek.join("kep.jpg")).map_err(|h| h.to_string())?, kep);
    assert_eq!(
        kezi_datumok(&index_ut)?,
        [(kepek.join("kep.jpg"), "2021-05-06T07:08:09".to_owned())]
    );
    let _ = fs::remove_dir_all(&gyoker);
    Ok(())
}
/// Régi hozzáférési és módosítási idő a fájlra, a PicasaPy próbáinak idejével.
fn regi_fajlidok(ut: &Path) -> Result<(std::time::SystemTime, std::time::SystemTime), String> {
    let hozzaferes = UNIX_EPOCH + Duration::from_secs(1_514_862_245);
    let modositas = UNIX_EPOCH + Duration::from_secs(1_517_630_706);
    fs::File::options()
        .write(true)
        .open(ut)
        .and_then(|fajl| {
            fajl.set_times(
                fs::FileTimes::new()
                    .set_accessed(hozzaferes)
                    .set_modified(modositas),
            )
        })
        .map_err(|h| h.to_string())?;
    Ok((hozzaferes, modositas))
}
/// A fájl hozzáférési és módosítási ideje.
fn fajlidok(ut: &Path) -> Result<(std::time::SystemTime, std::time::SystemTime), String> {
    let meta = fs::metadata(ut).map_err(|h| h.to_string())?;
    Ok((
        meta.accessed().map_err(|h| h.to_string())?,
        meta.modified().map_err(|h| h.to_string())?,
    ))
}
/// A PicasaPy `test_timestamp_fajlidok_sorrend_4646.py` első esete: a mappa
/// újra bejárása után is megmaradnak a fájlidők. Itt az index képenként frissül,
/// újra bejárás után a változatlan méretű és idejű fájlt nem olvassa újra.
#[test]
fn ujrabejaras_utan_is_megmaradnak_a_fajlidok() -> Result<(), String> {
    let eredeti = minta("bemenet_1.jpg")?;
    let fajlok = [("a.jpg", eredeti.as_slice()), ("b.jpg", eredeti.as_slice())];
    let (gyoker, kepek, gyorstar, index_ut) = gyujtemeny("fajlidok-ujrabejaras", &fajlok)?;
    let regi_idok = || -> Result<Vec<_>, String> {
        ["a.jpg", "b.jpg"]
            .iter()
            .map(|nev| regi_fajlidok(&kepek.join(nev)))
            .collect()
    };
    // az index a régi módosítási időt ismeri; a bejárás olvasása elállíthatja a hozzáférési időt
    regi_idok()?;
    bejarva(&index_ut, &kepek)?;
    let vart = regi_idok()?;
    let cel = idopont(2020, 2, 3, 4, 5, 6)?;
    let koteg: Vec<_> = ["a.jpg", "b.jpg"].iter().map(|nev| (kepek.join(nev), cel)).collect();
    let eredmeny = koteg_iras(&koteg, Some(&gyorstar), |_, _| true);
    assert_eq!(eredmeny.hibak, Vec::<String>::new());
    assert_eq!(eredmeny.frissitesek.len(), 2);
    let ujra = pr_index::Index::megnyit(&index_ut)
        .and_then(|mut index| index.frissit(&pr_scan::fa_beolvas(&kepek)))
        .map_err(|h| h.to_string())?;
    assert_eq!((ujra.uj, ujra.modosult), (0, 0), "a bejárás újraolvasta a képeket");
    for (nev, vart) in ["a.jpg", "b.jpg"].iter().zip(&vart) {
        assert_eq!(index_ideje(&index_ut, nev)?.as_deref(), Some("2020-02-03T04:05:06"), "{nev}");
        assert_eq!(fajlidok(&kepek.join(nev))?, *vart, "{nev}");
    }
    let _ = fs::remove_dir_all(&gyoker);
    Ok(())
}
/// Ugyanannak a fájlnak a második esete: a visszaállítás hibája naplóba kerül,
/// képenként egyszer, és a köteg folytatódik.
#[test]
fn a_fajlidok_visszaallitasanak_hibaja_naplozodik_es_a_koteg_folytatodik() -> Result<(), String> {
    let eredeti = minta("bemenet_1.jpg")?;
    let fajlok = [("a.jpg", eredeti.as_slice()), ("b.jpg", eredeti.as_slice())];
    let (gyoker, kepek, gyorstar, index_ut) = gyujtemeny("fajlidok-hiba", &fajlok)?;
    bejarva(&index_ut, &kepek)?;
    let cel = idopont(2020, 2, 3, 4, 5, 6)?;
    let koteg: Vec<_> = ["a.jpg", "b.jpg"].iter().map(|nev| (kepek.join(nev), cel)).collect();
    TESZT_NAPLO.with(|naplo| naplo.borrow_mut().clear());
    teszt_fajlido_hiba(true);
    let eredmeny = koteg_iras(&koteg, Some(&gyorstar), |_, _| true);
    teszt_fajlido_hiba(false);
    let naplok = TESZT_NAPLO.with(|naplo| naplo.borrow().clone());
    assert_eq!(
        naplok.iter().filter(|sor| sor.contains("fájlidők visszaállítása")).count(),
        2,
        "{naplok:?}"
    );
    assert_eq!(eredmeny.hibak, Vec::<String>::new());
    assert_eq!(eredmeny.frissitesek.len(), 2);
    assert!(eredmeny.frissitesek.iter().all(|f| f.exif_frissult));
    let _ = fs::remove_dir_all(&gyoker);
    Ok(())
}
/// Ugyanannak a fájlnak a harmadik esete: indexhiba után is visszaáll a fájlidő,
/// a hátralévő kép érintetlen marad.
#[test]
fn indexhiba_utan_is_visszaall_a_fajlido() -> Result<(), String> {
    let eredeti = minta("bemenet_1.jpg")?;
    let fajlok = [("a.jpg", eredeti.as_slice()), ("b.jpg", eredeti.as_slice())];
    let (gyoker, kepek, gyorstar, index_ut) = gyujtemeny("fajlidok-indexhiba", &fajlok)?;
    bejarva(&index_ut, &kepek)?;
    let vart = regi_fajlidok(&kepek.join("a.jpg"))?;
    let romlo = index_ut.clone();
    teszt_indexiras_elott(move || fs::write(&romlo, b"ez nem adatbazis ".repeat(400)).is_ok());
    let cel = idopont(2020, 2, 3, 4, 5, 6)?;
    let koteg: Vec<_> = ["a.jpg", "b.jpg"].iter().map(|nev| (kepek.join(nev), cel)).collect();
    TESZT_NAPLO.with(|naplo| naplo.borrow_mut().clear());
    let eredmeny = koteg_iras(&koteg, Some(&gyorstar), |_, _| true);
    assert_eq!(eredmeny.hibak, Vec::<String>::new());
    assert_eq!(eredmeny.frissitesek.len(), 1);
    let naplok = TESZT_NAPLO.with(|naplo| naplo.borrow().clone());
    assert_eq!(naplok.len(), 1, "{naplok:?}");
    assert_eq!(fajlidok(&kepek.join("a.jpg"))?, vart);
    assert_eq!(fs::read(kepek.join("b.jpg")).map_err(|h| h.to_string())?, eredeti);
    let _ = fs::remove_dir_all(&gyoker);
    Ok(())
}
/// A PicasaPy `test_timestamp_controller_4693.py` első esete: hiányzó vagy hibás
/// dátummező mellett is minden fájlidő megmarad, az új dátum bekerül, és
/// ideiglenes fájl nem marad.
#[test]
fn hianyzo_vagy_hibas_datummezo_megorzi_minden_fajlidot() -> Result<(), String> {
    let hibas = {
        let mut bajtok = minta("bemenet_1.jpg")?;
        let regi = b"2022:05:10 14:30:00";
        let hely = bajtok
            .windows(regi.len())
            .position(|resz| resz == regi)
            .ok_or("nincs dátum a mintában")?;
        bajtok[hely..hely + regi.len()].copy_from_slice(b"invalid date       ");
        bajtok
    };
    let esetek = [("hianyzo", minta("exif_nelkul_be.jpg")?), ("hibas", hibas)];
    for (nev, tartalom) in esetek {
        let gyoker = ideiglenes_mappa(&format!("datummezo-{nev}"))?;
        let kep = gyoker.join("kep.jpg");
        fs::write(&kep, &tartalom).map_err(|h| h.to_string())?;
        let vart = regi_fajlidok(&kep)?;
        #[cfg(windows)]
        let letrehozas = fs::metadata(&kep).map_err(|h| h.to_string())?.created().map_err(|h| h.to_string())?;
        let cel = idopont(2020, 2, 3, 4, 5, 6)?;
        let eredmeny = kep_idobelyeg_iras(&kep, cel, nyari(cel)?)?;
        assert!(matches!(eredmeny, IrasEredmeny::ExifFrissitve { .. }), "{nev}");
        assert_eq!(fajlidok(&kep)?, vart, "{nev}");
        #[cfg(windows)]
        assert_eq!(
            fs::metadata(&kep).map_err(|h| h.to_string())?.created().map_err(|h| h.to_string())?,
            letrehozas,
            "{nev}"
        );
        let uj = fs::read(&kep).map_err(|h| h.to_string())?;
        assert_eq!(pr_meta::olvas(&uj).keszitve.as_deref(), Some("2020-02-03T04:05:06"), "{nev}");
        if nev == "hibas" {
            assert!(
                uj.windows(12).any(|resz| resz == b"invalid date"),
                "a hibás mező változatlanul megmarad"
            );
        }
        assert!(!gyoker.join("kep.jpg.tmp").exists(), "{nev}");
        let _ = fs::remove_dir_all(&gyoker);
    }
    Ok(())
}
/// Ugyanannak a fájlnak a harmadik esete: sikertelen EXIF-írásnál a tartalék ág
/// csak a létrehozási időt állítja, a módosítási idő és a tartalom változatlan.
#[test]
fn sikertelen_exif_irasnal_a_tartalek_csak_a_letrehozasi_idot_allitja() -> Result<(), String> {
    let gyoker = ideiglenes_mappa("tartalek")?;
    let film = gyoker.join("film.mp4");
    let tartalom: &[u8] = b"\x00\x00\x00\x18ftypmp42videotartalom";
    fs::write(&film, tartalom).map_err(|h| h.to_string())?;
    let vart = regi_fajlidok(&film)?;
    let cel = idopont(2020, 2, 3, 4, 5, 6)?;
    let eredmeny = kep_idobelyeg_iras(&film, cel, nyari(cel)?)?;
    assert_eq!(
        eredmeny,
        IrasEredmeny::IndexFeluliras {
            ut: film.clone(),
            taken_at: "2020-02-03T04:05:06".to_owned(),
        }
    );
    assert_eq!(fajlidok(&film)?.1, vart.1);
    assert_eq!(fs::read(&film).map_err(|h| h.to_string())?, tartalom);
    let _ = fs::remove_dir_all(&gyoker);
    Ok(())
}
/// Windowson a videó létrehozási ideje a beállított időre áll (#1018).
#[cfg(windows)]
#[test]
fn a_video_letrehozasi_ideje_windowson_a_celra_all() -> Result<(), String> {
    let gyoker = ideiglenes_mappa("video-letrehozas")?;
    let film = gyoker.join("film.mp4");
    fs::write(&film, b"\x00\x00\x00\x18ftypmp42videotartalom").map_err(|h| h.to_string())?;
    let cel = idopont(2020, 2, 3, 4, 5, 6)?;
    let helyi = nyari(cel)?;
    let eredmeny = kep_idobelyeg_iras(&film, cel, helyi)?;
    assert!(matches!(eredmeny, IrasEredmeny::IndexFeluliras { .. }));
    let letrehozas = fs::metadata(&film).map_err(|h| h.to_string())?.created().map_err(|h| h.to_string())?;
    let vart = UNIX_EPOCH + Duration::from_secs(u64::try_from(helyi.unix_mp).map_err(|h| h.to_string())?);
    assert_eq!(letrehozas, vart);
    let _ = fs::remove_dir_all(&gyoker);
    Ok(())
}
