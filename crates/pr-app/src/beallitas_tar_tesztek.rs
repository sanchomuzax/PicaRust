use super::*;
use std::time::Instant;

#[test]
fn a_beallitas_tar_fajl_nem_haladja_meg_a_800_sort() {
    assert!(
        include_str!("beallitas_tar.rs").lines().count() <= 800,
        "a beallitas_tar.rs meghaladja a 800 soros határt"
    );
}

#[test]
fn a_nezo_egy_kattintasos_kilepes_beallitasa_tarolhato() {
    assert_eq!(
        ertelmez("view/singleClickExit=true\n")
            .single_click_exit
            .as_deref(),
        Some("true")
    );
    assert_eq!(
        ertelmez("view/singleClickExit=false\n")
            .single_click_exit
            .as_deref(),
        Some("false")
    );
    assert_eq!(ertelmez("").single_click_exit, None);
}

#[test]
fn a_tarolt_cella_meret_hibasnal_144_tartomanyon_kivul_hatar() {
    assert_eq!(tarolt_cella_meret(None), 144);
    assert_eq!(tarolt_cella_meret(Some("nem-szam")), 144);
    assert_eq!(tarolt_cella_meret(Some("")), 144);
    assert_eq!(tarolt_cella_meret(Some("96")), 96);
    assert_eq!(tarolt_cella_meret(Some("10")), 72);
    assert_eq!(tarolt_cella_meret(Some("-5")), 72);
    assert_eq!(tarolt_cella_meret(Some("999")), 256);
    assert_eq!(
        ertelmez("view/thumbScale=96\n").cella_meret.as_deref(),
        Some("96")
    );
}

#[test]
fn a_rendszermappak_a_spec_sorrendjeben_a_letezok_a_sajatmappa_nelkul() -> Result<(), String> {
    let sajat = Path::new(env!("CARGO_MANIFEST_DIR"))
        .ancestors()
        .nth(2)
        .ok_or_else(|| "nem található a munkafa gyökere".to_string())?
        .join(".tmp")
        .join(format!("pr-342-rendszer-{}", std::process::id()));
    for nev in ["Pictures", "Filmek", "Documents", "Desktop"] {
        std::fs::create_dir_all(sajat.join(nev)).map_err(|hiba| hiba.to_string())?;
    }

    let kapott = fa_rendszermappak_ebbol(Some(&sajat), |kulcs| match kulcs {
        // a `$HOME/` érték a user-dirs.dirs szerint kikapcsolt mappa
        "XDG_MUSIC_DIR" => Some(sajat.clone()),
        "XDG_VIDEOS_DIR" => Some(sajat.join("Filmek")),
        _ => None,
    });

    let vart: Vec<String> = ["Pictures", "Filmek", "Documents", "Desktop"]
        .iter()
        .map(|nev| sajat.join(nev).to_string_lossy().into_owned())
        .collect();
    let _ = std::fs::remove_dir_all(&sajat);
    assert_eq!(kapott, vart);
    Ok(())
}

/// Windowson a Képek és az Asztal a rendszer valódi, a OneDrive-ra átirányított mappája, nem
/// a saját mappa alatti `Pictures` és `Desktop` (#662); amit a rendszer nem ad meg, az marad
/// a saját mappa alatt.
#[test]
fn az_atiranyitott_rendszermappa_megelozi_a_sajat_mappa_alattit_662() -> Result<(), String> {
    let sajat = Path::new(env!("CARGO_MANIFEST_DIR"))
        .ancestors()
        .nth(2)
        .ok_or_else(|| "nem található a munkafa gyökere".to_string())?
        .join(".tmp")
        .join(format!("pr-662-atiranyitas-{}", std::process::id()));
    let felho = sajat.join("OneDrive");
    let (kepek, asztal) = (felho.join("Képek"), felho.join("Asztal"));
    let regi = ["Pictures", "Documents", "Desktop"].map(|nev| sajat.join(nev));
    for mappa in regi.iter().chain([&kepek, &asztal]) {
        std::fs::create_dir_all(mappa).map_err(|hiba| hiba.to_string())?;
    }
    let valodi = ValodiMappak {
        kepek: Some(kepek.clone()),
        asztal: Some(asztal.clone()),
        ..ValodiMappak::default()
    };
    let forrasok = || forrasok_sorrendben(|_| None, valodi.clone(), HashMap::new());

    let rendszer = rendszermappak_ebbol(Some(&sajat), forrasok());
    let fa = fa_rendszermappak_ebbol(Some(&sajat), forrasok());
    // a környezeti változó a rendszer mappájánál is erősebb
    let felulirt = rendszermappak_ebbol(
        Some(&sajat),
        forrasok_sorrendben(
            |kulcs| (kulcs == "XDG_PICTURES_DIR").then(|| regi[0].clone()),
            valodi.clone(),
            HashMap::new(),
        ),
    );
    let _ = std::fs::remove_dir_all(&sajat);

    let szoveg = |ut: &Path| ut.to_string_lossy().into_owned();
    assert_eq!(rendszer.mypics, Some(szoveg(&kepek)));
    assert_eq!(rendszer.desktop, Some(szoveg(&asztal)));
    assert_eq!(rendszer.mydocs, Some(szoveg(&regi[1])));
    assert_eq!(fa, [&kepek, &regi[1], &asztal].map(|ut| szoveg(ut)));
    assert_eq!(felulirt.mypics, Some(szoveg(&regi[0])));
    Ok(())
}

/// Ha a Windows által visszaadott, átirányított Képek mappa már nem létezik, az indulás a
/// felhasználói mappa alatti Pictures könyvtárat használja tartalékként.
#[test]
fn a_nem_letezo_atiranyitott_kepek_mappanal_a_sajat_mappa_alatti_a_tartalek_662(
) -> Result<(), String> {
    let sajat = Path::new(env!("CARGO_MANIFEST_DIR"))
        .ancestors()
        .nth(2)
        .ok_or_else(|| "nem található a munkafa gyökere".to_string())?
        .join(".tmp")
        .join(format!("pr-662-hianyzo-atiranyitas-{}", std::process::id()));
    let vart = sajat.join("Pictures");
    let hianyzo = sajat.join("OneDrive").join("Képek");
    std::fs::create_dir_all(&vart).map_err(|hiba| hiba.to_string())?;

    let kapott = rendszermappak_ebbol(Some(&sajat), |kulcs| {
        (kulcs == "XDG_PICTURES_DIR").then(|| hianyzo.clone())
    });
    let _ = std::fs::remove_dir_all(&sajat);

    assert_eq!(kapott.mypics, Some(vart.to_string_lossy().into_owned()));
    Ok(())
}

#[test]
fn az_ures_figyelt_lista_mentett_ures_erteket_jelent() -> Result<(), String> {
    let tarolo = Path::new(env!("CARGO_MANIFEST_DIR"))
        .ancestors()
        .nth(2)
        .ok_or_else(|| "nem található a munkafa gyökere".to_string())?
        .join(".tmp")
        .join(format!("pr-360-ures-figyelt-{}", std::process::id()));
    std::fs::create_dir_all(&tarolo).map_err(|hiba| hiba.to_string())?;
    std::fs::write(tarolo.join("watchedfolders.txt"), []).map_err(|hiba| hiba.to_string())?;
    let kapott = figyelt_gyokerek_beolvas(&tarolo, Path::new("/keptar"));
    let _ = std::fs::remove_dir_all(&tarolo);
    assert!(kapott.is_empty());
    Ok(())
}

#[test]
fn a_hataridos_varakozas_megvarja_a_mentest_es_idokorlattal_visszater() -> Result<(), String> {
    let alap = Path::new(env!("CARGO_MANIFEST_DIR"))
        .ancestors()
        .nth(2)
        .ok_or_else(|| "nem található a munkafa gyökere".to_string())?
        .join(".tmp")
        .join(format!("pr-352-iro-{}", std::process::id()));
    std::fs::create_dir_all(&alap).map_err(|h| h.to_string())?;
    let iro = BeallitasIro::indit(alap.clone());
    iro.kesleltet(Duration::from_millis(200));
    iro.ment(vec![(KULCS_FA_NEZET, TaroltErtek::Logikai(true))]);
    assert!(
        !iro.varj_hataridovel(Duration::from_millis(20)),
        "a rövid határidőnek le kell járnia a lassú írás közben"
    );
    assert!(
        iro.varj_hataridovel(Duration::from_secs(2)),
        "a megfelelő határidőnek meg kell várnia a mentést"
    );
    assert_eq!(beolvas(&alap).fa_nezet.as_deref(), Some("true"));
    drop(iro);
    let _ = std::fs::remove_dir_all(&alap);
    Ok(())
}

#[test]
fn kilepeskor_csak_egyszer_var_az_eldobas_sem_var_ujra() -> Result<(), String> {
    let alap = Path::new(env!("CARGO_MANIFEST_DIR"))
        .ancestors()
        .nth(2)
        .ok_or_else(|| "nem található a munkafa gyökere".to_string())?
        .join(".tmp")
        .join(format!("pr-352-egyszer-{}", std::process::id()));
    std::fs::create_dir_all(&alap).map_err(|h| h.to_string())?;
    let iro = BeallitasIro::indit(alap.clone());
    let rovid = Duration::from_millis(20);
    assert_eq!(
        iro.varj_kilepeskor(rovid),
        None,
        "mentés nélkül nincs várakozás"
    );

    // az elakadt író jóval tovább dolgozik, mint amit az eldobás megvárhatna
    iro.kesleltet(Duration::from_secs(1));
    iro.ment(vec![(KULCS_FA_NEZET, TaroltErtek::Logikai(true))]);
    assert_eq!(iro.varj_kilepeskor(rovid), Some(false), "lejárt határidő");
    assert_eq!(iro.varj_kilepeskor(rovid), None, "másodszor nem vár");
    let kezdet = Instant::now();
    drop(iro);
    let eldobas = kezdet.elapsed();
    assert!(
        eldobas < Duration::from_millis(500),
        "az eldobás újra várt: {eldobas:?}"
    );

    // a háttérszál még befejezi az írást; a mappát csak utána törölhetjük
    let hatar = Instant::now() + Duration::from_secs(5);
    while beolvas(&alap).fa_nezet.is_none() && Instant::now() < hatar {
        std::thread::sleep(Duration::from_millis(20));
    }
    let _ = std::fs::remove_dir_all(&alap);
    Ok(())
}

#[test]
fn a_mentes_torli_a_megjelolt_kulcsot_es_frissiti_a_tobbiet() -> Result<(), String> {
    let alap = Path::new(env!("CARGO_MANIFEST_DIR"))
        .ancestors()
        .nth(2)
        .ok_or_else(|| "nem található a munkafa gyökere".to_string())?
        .join(".tmp")
        .join(format!("pr-461-torol-{}", std::process::id()));
    std::fs::create_dir_all(&alap).map_err(|h| h.to_string())?;
    let iro = BeallitasIro::indit(alap.clone());
    iro.ment(vec![
        (
            KULCS_REJTETT_JELSZO,
            TaroltErtek::Szoveg("titok".to_owned()),
        ),
        (KULCS_REJTETT_KEPEK, TaroltErtek::Logikai(true)),
    ]);
    iro.ment_es_torol(
        vec![(KULCS_REJTETT_KEPEK, TaroltErtek::Logikai(false))],
        vec![KULCS_REJTETT_JELSZO],
    );
    assert!(iro.varj_hataridovel(Duration::from_secs(2)));
    let beolvasott = beolvas(&alap);
    assert_eq!(beolvasott.rejtett_jelszo_lenyomat, None);
    assert_eq!(beolvasott.rejtettek_latszanak.as_deref(), Some("false"));
    drop(iro);
    let _ = std::fs::remove_dir_all(&alap);
    Ok(())
}
