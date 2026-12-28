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
    Ok(foto)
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
    szal.vizsgal(&HashSet::from([hely.join("mappa")]));
    mento
        .join()
        .map_err(|_| "a mentőszál pánikolt".to_owned())?;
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
    // két egyező nézés után számít nyugalomban lévőnek
    let _ = szal.valtozott_mappak();
    let _ = szal.valtozott_mappak();

    std::fs::write(&ini, "[a.jpg]\r\nstar=yes\r\n").map_err(hiba)?;
    let _ = szal.valtozott_mappak();
    let valtozott = szal.valtozott_mappak();
    let _ = std::fs::remove_dir_all(&hely);
    assert_eq!(valtozott, HashSet::from([mappa]));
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
fn a_feluliras_jelzese_egy_masodperc_alatt_erkezik_931() {
    // két egyező nézés, a nyugalom és a felület üteme: a legrosszabb eset is egy
    // másodperc alatt marad, ahogy a PicasaPy figyelője szól
    let legrosszabb = FIGYELES * 2 + NYUGALOM + FELULETI_UTEM;
    assert!(
        legrosszabb < Duration::from_secs(1),
        "a jelzés legrosszabb ideje {legrosszabb:?}"
    );
}
