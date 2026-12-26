//! A szerkesztés-napló háttérszálának próbái (#931).

use super::*;

/// Egy mappa egyetlen képpel, amelynek naplózott lánca a mappa ini-jéből már hiányzik.
fn felulirt_kep(mappa: &Path, naplo_ut: &Path) -> Result<PathBuf, String> {
    let hiba = |h: std::io::Error| h.to_string();
    std::fs::create_dir_all(mappa).map_err(hiba)?;
    let (foto, ini) = (mappa.join("a.jpg"), mappa.join(".picasa.ini"));
    std::fs::write(&foto, b"kep").map_err(hiba)?;
    std::fs::write(&ini, "[a.jpg]\r\nfilters=bw=1;\r\n").map_err(hiba)?;
    naplo_tar::rogzit(naplo_ut, &foto, "2026-12-26T10:00:00+00:00").map_err(hiba)?;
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
    let szal = NaploSzal {
        ut: naplo_ut,
        ki: valasz_ki,
        jelzett: HashSet::new(),
    };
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
