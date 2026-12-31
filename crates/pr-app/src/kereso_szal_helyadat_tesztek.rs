//! A helyadatindex és az állapotsor válaszsorrendjének próbái (#974).

use super::*;

#[test]
fn az_allapotsor_valasza_megelozi_a_helyadatlista_gyujteset_es_az_ini_frissul() -> Result<(), String>
{
    let p = Proba::uj()?;
    let ini = p.keptar.join("a").join(".picasa.ini");
    std::fs::write(&ini, "[hegy.jpg]\r\ngeotag=47.497912,19.040235\r\n")
        .map_err(|hiba| hiba.to_string())?;
    p.kuldo
        .send(KeresoKeres::Mappak(pr_scan::fa_beolvas(&p.keptar)))
        .map_err(|hiba| hiba.to_string())?;
    p.kuldo
        .send(KeresoKeres::AllapotAdatok)
        .map_err(|hiba| hiba.to_string())?;
    p.kuldo
        .send(KeresoKeres::HelyadatAdatok)
        .map_err(|hiba| hiba.to_string())?;

    assert!(matches!(
        p.valaszok.recv_timeout(Duration::from_secs(10)),
        Ok(Eredmeny::AllapotAdatok {
            adatok: Some(_),
            kerelmek: 1
        })
    ));
    let hely = p
        .valaszok
        .recv_timeout(Duration::from_secs(10))
        .map_err(|hiba| hiba.to_string())?;
    assert!(matches!(
        hely,
        Eredmeny::HelyadatosKepek(utak) if utak == [p.keptar.join("a").join("hegy.jpg")].into()
    ));

    std::fs::write(&ini, "[hegy.jpg]\r\ngeotag=hibas\r\n").map_err(|hiba| hiba.to_string())?;
    p.kuldo
        .send(KeresoKeres::Mappak(pr_scan::fa_beolvas(&p.keptar)))
        .map_err(|hiba| hiba.to_string())?;
    p.kuldo
        .send(KeresoKeres::HelyadatAdatok)
        .map_err(|hiba| hiba.to_string())?;
    let hely = p
        .valaszok
        .recv_timeout(Duration::from_secs(10))
        .map_err(|hiba| hiba.to_string())?;
    assert!(matches!(hely, Eredmeny::HelyadatosKepek(utak) if utak.is_empty()));
    Ok(())
}

#[test]
fn az_exif_gps_parbol_is_helyadat_lesz() {
    let sor = pr_index::KepBongeszesiSor {
        ut: PathBuf::from("mappa/hely.jpg"),
        mappa: PathBuf::from("mappa"),
        kind: "photo".to_string(),
        meret: 0,
        mtime_ns: 0,
        csillag: false,
        rejtett: false,
        felirat_ini: None,
        kulcsszavak_ini: None,
        rotate_steps: 0,
        flip_flags: 0,
        filters: None,
        taken_at: None,
        orientation: 0,
        width: None,
        height: None,
        geotag_ini: Some("hibas".to_string()),
        exif_lat: Some(47.497912),
        exif_lon: Some(19.040235),
    };
    assert!(jellemzok(&sor, false, ArcAdat::default()).helyadat);
}
