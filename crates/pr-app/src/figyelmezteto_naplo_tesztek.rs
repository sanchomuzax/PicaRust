//! A szerkesztés-napló háttérszálának próbái (#931).

use super::*;

/// Egy mappa egyetlen képpel, amelynek naplózott lánca a mappa ini-jéből hiányzik.
fn felulirt_kep(mappa: &Path, naplo_ut: &Path) -> Result<PathBuf, String> {
    let hiba = |h: std::io::Error| h.to_string();
    std::fs::create_dir_all(mappa).map_err(hiba)?;
    let (foto, ini) = (mappa.join("a.jpg"), mappa.join(".picasa.ini"));
    std::fs::write(&foto, b"kep").map_err(hiba)?;
    naplo_tar::rogzit(naplo_ut, &foto, "bw=1;", &most()).map_err(hiba)?;
    std::fs::write(&ini, "[a.jpg]\r\nstar=yes\r\n").map_err(hiba)?;
    // régóta mozdulatlan fájl: a nézetváltás azonnal vizsgálja
    let regen = SystemTime::now() - Duration::from_secs(5);
    let fajl = std::fs::File::options().write(true).open(&ini);
    fajl.and_then(|f| f.set_modified(regen)).map_err(hiba)?;
    Ok(foto)
}

#[test]
fn a_folyamatosan_irt_ini_30_masodperc_utan_vizsgalatra_kerul_931() -> Result<(), String> {
    let hiba = |h: std::io::Error| h.to_string();
    let hely = std::env::temp_dir().join(format!("pr-figyelmezteto-surun-{}", std::process::id()));
    let naplo_ut = hely.join(NAPLO_FAJL);
    let mappa = hely.join("mappa");
    std::fs::create_dir_all(&mappa).map_err(hiba)?;
    naplo_tar::rogzit(&naplo_ut, &mappa.join("a.jpg"), "bw=1;", &most()).map_err(hiba)?;
    let (valasz_ki, _valasz) = mpsc::channel();
    let mut szal = NaploSzal::uj(naplo_ut, valasz_ki);
    szal.nezet = HashSet::from([mappa.clone()]);
    let kezdes = Instant::now();
    let mut jelzesek = Vec::new();
    // fél másodpercenként új tartalom: a fájl sosem mozdulatlan
    for lepes in 0..=122_u64 {
        let tartalom = "x".repeat(usize::try_from(lepes).unwrap_or_default() + 1);
        std::fs::write(mappa.join(".picasa.ini"), tartalom).map_err(hiba)?;
        let ido = lepes * 500;
        if !szal
            .valtozott_mappak(kezdes + Duration::from_millis(ido))
            .is_empty()
        {
            jelzesek.push(ido);
        }
    }
    let _ = std::fs::remove_dir_all(&hely);
    assert_eq!(jelzesek, [30_000, 60_500]);
    Ok(())
}

#[test]
fn mappavaltaskor_a_felkesz_iras_nem_nyit_ablakot_931() -> Result<(), String> {
    let hiba = |h: std::io::Error| h.to_string();
    let hely =
        std::env::temp_dir().join(format!("pr-figyelmezteto-felkesz-{}", std::process::id()));
    let naplo_ut = hely.join(NAPLO_FAJL);
    let mappa = hely.join("mappa");
    std::fs::create_dir_all(&mappa).map_err(hiba)?;
    let (foto, ini) = (mappa.join("a.jpg"), mappa.join(".picasa.ini"));
    std::fs::write(&foto, b"kep").map_err(hiba)?;
    naplo_tar::rogzit(&naplo_ut, &foto, "bw=1;", &most()).map_err(hiba)?;
    // a másik program még írja: a `filters=` sor hiányzik
    std::fs::write(&ini, "[a.jpg]\r\n").map_err(hiba)?;
    let irva = std::fs::metadata(&ini)
        .and_then(|adat| adat.modified())
        .map_err(hiba)?;
    let (valasz_ki, valasz) = mpsc::channel();
    let mut szal = NaploSzal::uj(naplo_ut, valasz_ki);
    let kepek = HashSet::from([foto]);

    szal.uj_nezet(kepek.clone(), irva + Duration::from_millis(200));
    let azonnal = valasz.try_iter().count();
    std::fs::write(&ini, "[a.jpg]\r\nfilters=bw=1;\r\n").map_err(hiba)?;
    let kezdes = Instant::now();
    let _ = szal.valtozott_mappak(kezdes);
    let keszen = szal.valtozott_mappak(kezdes + MOZDULATLAN);
    szal.vizsgal(&keszen);
    let a_vegen = valasz.try_iter().count();

    // a régóta mozdulatlan, valóban felülírt ini a mappaváltáskor azonnal szól
    std::fs::write(&ini, "[a.jpg]\r\nstar=yes\r\n").map_err(hiba)?;
    szal.uj_nezet(kepek, SystemTime::now() + Duration::from_secs(5));
    let regi = valasz.try_iter().count();
    let _ = std::fs::remove_dir_all(&hely);
    assert_eq!((azonnal, a_vegen, regi), (0, 0, 1));
    assert_eq!(
        keszen,
        HashSet::from([mappa]),
        "a halasztott mappa sorra kerül"
    );
    Ok(())
}

#[test]
fn a_surun_erkezo_nezetvaltasok_mellett_is_jelez_a_figyelo_931() -> Result<(), String> {
    let hely = std::env::temp_dir().join(format!("pr-figyelmezteto-surgos-{}", std::process::id()));
    let naplo_ut = hely.join(NAPLO_FAJL);
    let foto = felulirt_kep(&hely.join("mappa"), &naplo_ut)?;
    // a jövőbe állított ini sosem mozdulatlan: a nézetváltás nem vizsgálja, csak a figyelés
    std::fs::File::options()
        .write(true)
        .open(foto.with_file_name(".picasa.ini"))
        .and_then(|fajl| fajl.set_modified(SystemTime::now() + Duration::from_secs(3600)))
        .map_err(|h| h.to_string())?;
    let (valasz_ki, valasz) = mpsc::channel();
    let (keres, be) = mpsc::channel();
    let szal = NaploSzal::uj(naplo_ut, valasz_ki);
    let futo = std::thread::spawn(move || szal.fut(be));
    // 20 ezredmásodpercenként új kérés: két kérés között sosincs csend a figyelés üteméig
    let vege = Instant::now() + Duration::from_secs(20);
    let mut jelzett = false;
    while !jelzett && Instant::now() < vege {
        keres
            .send(Keres::Vizsgalat(HashSet::from([foto.clone()])))
            .map_err(|h| h.to_string())?;
        std::thread::sleep(Duration::from_millis(20));
        jelzett = valasz.try_iter().next().is_some();
    }
    drop(keres);
    futo.join().map_err(|_| "a szál pánikolt".to_owned())?;
    let _ = std::fs::remove_dir_all(&hely);
    assert!(jelzett, "a felülírás jelzése elmaradt");
    Ok(())
}

#[test]
fn a_rendszerhiba_a_picasapy_alakjaban_latszik_931() {
    let cimke = if cfg!(windows) { "WinError" } else { "Errno" };
    let teljes = std::io::Error::from_raw_os_error(21).to_string();
    let ok = teljes.trim_end_matches(" (os error 21)");
    let ut = Path::new("kepek").join(".picasa.ini");
    assert_eq!(
        rendszerhiba_alakja(&teljes, &ut),
        format!("[{cimke} 21] {ok}: '{}'", ut.display())
    );
    let sajat = "a .picasa.ini fájl megváltozott (os error nincs)";
    assert_eq!(rendszerhiba_alakja(sajat, &ut), sajat);
}

#[test]
fn a_vizsgalat_kozben_erkezo_keres_nem_vesz_el_931() -> Result<(), String> {
    let hely = std::env::temp_dir().join(format!("pr-figyelmezteto-naplo-{}", std::process::id()));
    let naplo_ut = hely.join(NAPLO_FAJL);
    let (elso, masodik) = (hely.join("elso"), hely.join("masodik"));
    let foto_1 = felulirt_kep(&elso, &naplo_ut)?;
    let foto_2 = felulirt_kep(&masodik, &naplo_ut)?;

    // az első vizsgálat alatt már mindhárom további kérés a sorban áll
    let (keres, keres_be) = mpsc::channel();
    let (valasz_ki, valasz) = mpsc::channel();
    let kuld = |k: Keres| keres.send(k).map_err(|h| h.to_string());
    kuld(Keres::Vizsgalat(HashSet::from([foto_1.clone()])))?;
    kuld(Keres::Vizsgalat(HashSet::from([foto_2.clone()])))?;
    kuld(Keres::Visszaallitas(vec![Bejegyzes {
        foto: foto_1.clone(),
        lanc: "bw=1;".to_owned(),
    }]))?;
    drop(keres);
    let szal = NaploSzal::uj(naplo_ut, valasz_ki);
    std::thread::spawn(move || szal.fut(keres_be))
        .join()
        .map_err(|_| "a naplószál pánikolt".to_owned())?;

    let valaszok: Vec<(&str, Vec<PathBuf>)> = valasz
        .iter()
        .map(|v| match v {
            Valasz::Elveszett(lista) => ("elveszett", lista.into_iter().map(|b| b.foto).collect()),
            Valasz::Visszaallitva(kepek) => ("visszaállítva", kepek),
        })
        .collect();
    let ini = std::fs::read_to_string(hely.join("elso").join(".picasa.ini"));
    let _ = std::fs::remove_dir_all(&hely);
    assert_eq!(
        valaszok,
        [
            ("elveszett", vec![foto_1.clone()]),
            ("elveszett", vec![foto_2]),
            ("visszaállítva", vec![foto_1]),
        ]
    );
    assert!(ini.map_err(|h| h.to_string())?.contains("filters=bw=1;"));
    Ok(())
}

#[test]
fn a_meg_naplozas_alatt_allo_sajat_mentes_nem_veszteseg_931() -> Result<(), String> {
    let hely = std::env::temp_dir().join(format!("pr-figyelmezteto-sajat-{}", std::process::id()));
    let naplo_ut = hely.join(NAPLO_FAJL);
    let foto = felulirt_kep(&hely.join("mappa"), &naplo_ut)?;
    let (valasz_ki, valasz) = mpsc::channel();
    let mut szal = NaploSzal::uj(naplo_ut, valasz_ki);
    szal.kepek = HashSet::from([foto.clone()]);

    // a felhasználó maga vonta vissza a láncot: az ini már kész, a napló jóval később követi
    let (gyorstar, kep) = (hely.clone(), foto);
    let iras = crate::sajat_iras::SajatIras::kezd(&kep);
    let mento = std::thread::spawn(move || {
        std::thread::sleep(Duration::from_millis(900));
        naplozas(&gyorstar, &kep, Some(""));
        drop(iras);
    });
    let mappak = HashSet::from([hely.join("mappa")]);
    szal.vizsgal(&mappak);
    assert_eq!(szal.fuggoben, mappak, "írás közben a vizsgálat elhalasztva");
    mento
        .join()
        .map_err(|_| "a mentőszál pánikolt".to_owned())?;
    // a mentés és a naplózás után az elhalasztott vizsgálat sem talál veszteséget
    szal.vizsgal(&mappak);
    assert_eq!(szal.fuggoben, HashSet::new());
    drop(szal);
    let _ = std::fs::remove_dir_all(&hely);
    assert_eq!(
        valasz.iter().count(),
        0,
        "a saját mentés veszteségnek látszott"
    );
    Ok(())
}

#[test]
fn a_regi_picasa_ini_valtozasa_is_feltunik_931() -> Result<(), String> {
    let hiba = |h: std::io::Error| h.to_string();
    let hely = std::env::temp_dir().join(format!("pr-figyelmezteto-regi-{}", std::process::id()));
    let naplo_ut = hely.join(NAPLO_FAJL);
    let mappa = hely.join("mappa");
    std::fs::create_dir_all(&mappa).map_err(hiba)?;
    naplo_tar::rogzit(&naplo_ut, &mappa.join("a.jpg"), "bw=1;", &most()).map_err(hiba)?;
    let ini = mappa.join("Picasa.ini");
    std::fs::write(&ini, "[a.jpg]\r\nfilters=bw=1;\r\n").map_err(hiba)?;
    let (valasz_ki, _valasz) = mpsc::channel();
    let mut szal = NaploSzal::uj(naplo_ut, valasz_ki);
    szal.nezet = HashSet::from([mappa.clone()]);
    let kezdes = Instant::now();
    let mut nez = |ms: u64| szal.valtozott_mappak(kezdes + Duration::from_millis(ms));
    let _ = nez(0);
    let _ = nez(1000);

    // a másik program két részletben ír: a szünetben látott félkész fájl még nem számít
    std::fs::write(&ini, "[a.jpg]\r\n").map_err(hiba)?;
    let felkesz = [nez(1200), nez(1400), nez(2100)];
    std::fs::write(&ini, "[a.jpg]\r\nstar=yes\r\n").map_err(hiba)?;
    let kesz = [nez(2300), nez(3200), nez(3300), nez(3500)];
    let _ = std::fs::remove_dir_all(&hely);
    let semmi = HashSet::new;
    assert_eq!(felkesz, [semmi(), semmi(), semmi()], "félkész írás");
    let jelzes = HashSet::from([mappa]);
    assert_eq!(kesz, [semmi(), semmi(), jelzes, semmi()], "egy jelzés");
    Ok(())
}

#[test]
fn a_visszaallitas_a_naplo_friss_lancat_irja_931() -> Result<(), String> {
    let hiba = |h: std::io::Error| h.to_string();
    let hely = std::env::temp_dir().join(format!("pr-figyelmezteto-friss-{}", std::process::id()));
    let naplo_ut = hely.join(NAPLO_FAJL);
    let mappa = hely.join("mappa");
    let foto = felulirt_kep(&mappa, &naplo_ut)?;
    let ini = mappa.join(".picasa.ini");
    let (valasz_ki, _valasz) = mpsc::channel();
    let mut szal = NaploSzal::uj(naplo_ut.clone(), valasz_ki);
    let regi = || {
        vec![Bejegyzes {
            foto: foto.clone(),
            lanc: "bw=1;".to_owned(),
        }]
    };

    // az észlelés óta egy saját mentés másik láncot naplózott
    naplo_tar::rogzit(&naplo_ut, &foto, "sepia=1;", &most()).map_err(hiba)?;
    szal.visszaallit(regi());
    let friss = std::fs::read_to_string(&ini).map_err(hiba)?;
    // a felhasználó azóta maga vonta vissza: nincs mit visszaírni
    std::fs::write(&ini, "[a.jpg]\r\nstar=yes\r\n").map_err(hiba)?;
    naplo_tar::rogzit(&naplo_ut, &foto, "", &most()).map_err(hiba)?;
    szal.visszaallit(regi());
    let visszavont = std::fs::read_to_string(&ini).map_err(hiba)?;

    let _ = std::fs::remove_dir_all(&hely);
    assert!(friss.contains("filters=sepia=1;"), "{friss}");
    assert!(!visszavont.contains("filters="), "{visszavont}");
    Ok(())
}

#[test]
fn a_nezes_kozben_erkezo_kulso_feluliras_jelzest_ad_931() -> Result<(), String> {
    let hiba = |h: std::io::Error| h.to_string();
    let hely = std::env::temp_dir().join(format!("pr-figyelmezteto-kulso-{}", std::process::id()));
    let naplo_ut = hely.join(NAPLO_FAJL);
    let album = hely.join("album");
    std::fs::create_dir_all(&album).map_err(hiba)?;
    let foto = album.join("a.jpg");
    std::fs::write(&foto, b"kep").map_err(hiba)?;
    let ini = album.join(".picasa.ini");
    std::fs::write(&ini, "[a.jpg]\r\nfilters=bw=1;\r\n").map_err(hiba)?;
    naplo_tar::rogzit(&naplo_ut, &foto, "bw=1;", &most()).map_err(hiba)?;
    let (keres, keres_be) = mpsc::channel();
    let (valasz_ki, valasz) = mpsc::channel();
    let szal = NaploSzal::uj(naplo_ut, valasz_ki);
    let futas = std::thread::spawn(move || szal.fut(keres_be));
    keres
        .send(Keres::Vizsgalat(HashSet::from([foto.clone()])))
        .map_err(|h| h.to_string())?;
    // ép láncnál a mozdulatlanság letelte után sincs jelzés
    let ep = valasz.recv_timeout(MOZDULATLAN * 2).is_err();
    std::fs::write(&ini, "[a.jpg]\r\nstar=yes\r\n").map_err(hiba)?;
    let erkezett = valasz.recv_timeout(Duration::from_secs(30));
    drop(keres);
    let _ = futas.join();
    let _ = std::fs::remove_dir_all(&hely);
    assert!(ep, "ép láncra érkezett jelzés");
    match erkezett {
        Ok(Valasz::Elveszett(lista)) => {
            assert_eq!(lista.len(), 1, "egy veszteség jelzése");
            assert_eq!(lista[0].foto, foto);
            Ok(())
        }
        _ => Err("a felülírás jelzése nem érkezett meg".to_owned()),
    }
}

#[test]
fn a_figyeles_lassu_meghajton_ritkul_de_van_felso_hatara_931() {
    let ms = Duration::from_millis;
    assert_eq!(figyeles_uteme(ms(1)), FIGYELES);
    assert_eq!(figyeles_uteme(ms(50)), ms(1000));
    assert_eq!(figyeles_uteme(ms(5000)), FIGYELES_LASSU);
    // a várakozások összege a lemez ideje nélkül két másodperc alatt marad
    let osszesen = MOZDULATLAN + FIGYELES + NYUGALOM + NYUGALMI_KORLAT + FELULETI_UTEM;
    assert!(osszesen < ms(2000), "{osszesen:?}");
}

#[test]
fn a_sajat_iras_alatt_eszlelt_valodi_veszteseg_utolag_jelzest_ad_931() -> Result<(), String> {
    let hely = std::env::temp_dir().join(format!("pr-figyelmezteto-fuggo-{}", std::process::id()));
    let naplo_ut = hely.join(NAPLO_FAJL);
    let mappa = hely.join("mappa");
    let foto = felulirt_kep(&mappa, &naplo_ut)?;
    let (keres, keres_be) = mpsc::channel();
    let (valasz_ki, valasz) = mpsc::channel();
    let szal = NaploSzal::uj(naplo_ut, valasz_ki);
    // egy másik kép saját írása fut ugyanabban a mappában
    let iras = crate::sajat_iras::SajatIras::kezd(&mappa.join("masik.jpg"));
    let futas = std::thread::spawn(move || szal.fut(keres_be));
    keres
        .send(Keres::Vizsgalat(HashSet::from([foto.clone()])))
        .map_err(|h| h.to_string())?;
    // jóval a mozdulatlanság letelte után is tart az írás: csak az elhalasztás őrzi meg
    let kozben = valasz.recv_timeout(MOZDULATLAN * 4).is_err();
    drop(iras);
    let utana = valasz.recv_timeout(Duration::from_secs(30));
    drop(keres);
    let _ = futas.join();
    let _ = std::fs::remove_dir_all(&hely);
    assert!(kozben, "írás közben érkezett jelzés");
    match utana {
        Ok(Valasz::Elveszett(lista)) => {
            assert_eq!(lista.len(), 1);
            assert_eq!(lista[0].foto, foto);
            Ok(())
        }
        _ => Err("az elhalasztott veszteség jelzése elveszett".to_owned()),
    }
}

#[test]
fn a_sajat_irasra_varasnak_felso_korlatja_van_931() {
    // futó saját írás mellett sem vár korlátlanul a vizsgálat (#931)
    let mappa = std::env::temp_dir().join(format!("pr-nyugalmi-korlat-{}", std::process::id()));
    let foto = mappa.join("a.jpg");
    let _iras = crate::sajat_iras::SajatIras::kezd(&foto);
    let kezdes = std::time::Instant::now();
    let ertek =
        crate::sajat_iras::nyugalomban(&HashSet::from([mappa]), Duration::from_millis(120), || 7);
    assert_eq!(ertek, None, "írás közben olvasott érték");
    assert!(
        kezdes.elapsed() < Duration::from_secs(30),
        "a várakozás ideje {:?}",
        kezdes.elapsed()
    );
}

#[test]
fn a_korlaton_belul_befejezodo_iras_utan_van_eredmeny_931() -> Result<(), String> {
    let mappa = std::env::temp_dir().join(format!("pr-nyugalmi-vege-{}", std::process::id()));
    let iras = crate::sajat_iras::SajatIras::kezd(&mappa.join("a.jpg"));
    let befejezo = std::thread::spawn(move || {
        std::thread::sleep(Duration::from_millis(200));
        drop(iras);
    });
    let mappak = HashSet::from([mappa]);
    let ertek = crate::sajat_iras::nyugalomban(&mappak, Duration::from_secs(30), || 7);
    befejezo.join().map_err(|_| "a szál pánikolt".to_owned())?;
    assert_eq!(ertek, Some(7));
    Ok(())
}

#[test]
fn az_olvasas_kozben_indult_iras_utan_ujraolvas_931() {
    let mappa = std::env::temp_dir().join(format!("pr-nyugalmi-kozben-{}", std::process::id()));
    let kep = mappa.join("a.jpg");
    let mappak = HashSet::from([mappa]);
    let olvasas = std::cell::Cell::new(0);
    let ertek = crate::sajat_iras::nyugalomban(&mappak, Duration::from_secs(30), || {
        olvasas.set(olvasas.get() + 1);
        if olvasas.get() == 1 {
            // az első olvasás alatt egy saját írás indul és be is fejeződik
            drop(crate::sajat_iras::SajatIras::kezd(&kep));
        }
        olvasas.get()
    });
    assert_eq!(ertek, Some(2), "az írás közben olvasott érték nem számít");
}
