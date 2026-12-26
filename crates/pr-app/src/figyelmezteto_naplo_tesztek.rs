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
    kuld(Keres::Vizsgalat(HashSet::from([elso])))?;
    kuld(Keres::Vizsgalat(HashSet::from([masodik])))?;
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
