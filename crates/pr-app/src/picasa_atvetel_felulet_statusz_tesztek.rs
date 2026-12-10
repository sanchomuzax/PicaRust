use super::megjelenites::adatimport_feluletet_frissit;
use crate::picasa_atvetel::{
    AdatImportAllapot, AdatImportEredmeny, HIBA_KOD_KEZI_FORRAS_KELL, HIBA_KOD_KEZI_LEKEPEZES_KELL,
};
use crate::ures_allapot::tesztek::probaablak;

#[test]
fn az_adatimport_lathato_feliratai_a_picasapy_magyar_forditasai() -> Result<(), String> {
    let (_ablak, app) = probaablak()?;
    app.set_picasa_dialog_mode("adat".into());
    app.set_picasa_dialog_open(true);

    let mut adat = AdatImportAllapot::uj();
    adat.sikeres_befejezes(AdatImportEredmeny {
        mappak: 2,
        kulcsszo: 3,
        hely: 1,
        arc: 4,
        kihagyott: 5,
        videodatum: 1,
        videodatum_hiba: 2,
    });
    adatimport_feluletet_frissit(&app, &adat);

    assert_eq!(app.get_picasa_import_headline().as_str(), "Kész.");
    assert!(app.get_picasa_import_result_visible());
    assert_eq!(
        app.get_picasa_import_result().as_str(),
        "2 mappa frissült: 3 kulcsszó, 1 hely, 4 név."
    );
    assert_eq!(
        app.get_picasa_import_video_dates().as_str(),
        "1 videó dátuma átvéve a Picasából."
    );
    assert_eq!(
        app.get_picasa_import_video_errors().as_str(),
        "2 videó dátumát nem sikerült átvenni; próbáld meg később újra."
    );
    assert_eq!(
        app.get_picasa_import_skipped().as_str(),
        "5 fotóhoz nem nyúltunk hozzá, mert azoknál már volt adat."
    );

    adat.hibaval_leallt(HIBA_KOD_KEZI_FORRAS_KELL);
    adatimport_feluletet_frissit(&app, &adat);
    assert_eq!(
        app.get_picasa_import_headline().as_str(),
        "Az átvétel nem fejeződött be: Először válassza ki a Picasa2-adatmappát."
    );
    assert!(!app.get_picasa_import_result_visible());

    adat.hibaval_leallt(HIBA_KOD_KEZI_LEKEPEZES_KELL);
    adatimport_feluletet_frissit(&app, &adat);
    assert_eq!(
        app.get_picasa_import_headline().as_str(),
        "Az átvétel nem fejeződött be: Adja meg a meghajtó-leképezés mindkét útvonalát."
    );
    Ok(())
}
