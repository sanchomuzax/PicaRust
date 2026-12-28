//! A fájlmódosítás után érvénytelen színindex újraszámolásának próbája (#935).

use super::*;
use std::fs::{File, FileTimes};
use std::time::{Duration, SystemTime};

#[test]
fn a_szinrendezes_fajlmodositas_utan_a_friss_adatra_var() -> Result<(), String> {
    let mappa = ideiglenes_mappa("szin-modosult")?;
    let gyorstar = ideiglenes_mappa("szin-modosult-gyorstar")?;
    let reg = SystemTime::UNIX_EPOCH + Duration::from_secs(1_000_000_000);
    let uj = SystemTime::UNIX_EPOCH + Duration::from_secs(2_000_000_000);
    for (nev, szin) in [
        ("piros.png", [255, 0, 0]),
        ("zold.png", [0, 255, 0]),
        ("kek.png", [0, 0, 255]),
    ] {
        image::RgbImage::from_pixel(8, 8, image::Rgb(szin))
            .save(mappa.join(nev))
            .map_err(|h| h.to_string())?;
        File::options()
            .write(true)
            .open(mappa.join(nev))
            .and_then(|fajl| fajl.set_times(FileTimes::new().set_modified(reg)))
            .map_err(|h| h.to_string())?;
    }
    let regi_ini = "[zold.png]\npriority=1.0\n[piros.png]\npriority=2.0\n[kek.png]\npriority=3.0\n";
    std::fs::write(mappa.join(".picasa.ini"), regi_ini).map_err(|h| h.to_string())?;

    let index_ut = gyorstar.join(crate::munkasok::INDEX_FAJL);
    let mut index = e(pr_index::Index::megnyit(&index_ut))?;
    e(index.frissit(&[pr_scan::mappa_beolvas(&mappa)]))?;
    let tokenek: Vec<_> = e(index.szinindex_jeloltek())?
        .into_iter()
        .map(|kep| (kep, vec!["red".to_owned()]))
        .collect();
    e(index.szintokeneket_tarol(&tokenek))?;
    let atlagok: Vec<_> = e(index.atlagos_szin_jeloltek())?
        .into_iter()
        .filter_map(|kep| {
            crate::munkasok::szinindex::atlagos_szin_a_fajlbol(&kep.ut).map(|szin| (kep, szin))
        })
        .collect();
    e(index.atlagos_szineket_tarol(&atlagok))?;

    let zold = mappa.join("zold.png");
    image::RgbImage::from_pixel(8, 8, image::Rgb([255, 0, 255]))
        .save(&zold)
        .map_err(|h| h.to_string())?;
    File::options()
        .write(true)
        .open(&zold)
        .and_then(|fajl| fajl.set_times(FileTimes::new().set_modified(uj)))
        .map_err(|h| h.to_string())?;
    e(index.frissit(&[pr_scan::mappa_beolvas(&mappa)]))?;
    drop(index);

    let elavult_sorok = index_sorok(&gyorstar, &mappa)?;
    assert!(elavult_sorok
        .iter()
        .any(|sor| sor.ut.ends_with("zold.png") && sor.atlagos_szin.is_none()));
    assert!(!rendezes_es_iras_erintessel(
        &mappa,
        "color",
        &elavult_sorok,
        false
    )?);
    assert_eq!(
        std::fs::read_to_string(mappa.join(".picasa.ini")).map_err(|h| h.to_string())?,
        regi_ini,
        "a hiányos színadat nem írhatja át a kézi sorrendet"
    );

    let mut index = e(pr_index::Index::megnyit(&index_ut))?;
    let zold_sor = e(index.szinindex_jeloltek())?
        .into_iter()
        .find(|kep| kep.ut.ends_with("zold.png"))
        .ok_or("a megváltozott képfájl nincs újra sorolásra váróként az indexben")?;
    let zold_szin = crate::munkasok::szinindex::atlagos_szin_a_fajlbol(&zold_sor.ut)
        .ok_or("a friss kép színe nem olvasható")?;
    e(index.szintokeneket_tarol(&[(zold_sor.clone(), vec!["red".to_owned()])]))?;
    e(index.atlagos_szineket_tarol(&[(zold_sor, zold_szin)]))?;
    drop(index);

    let friss_sorok = index_sorok(&gyorstar, &mappa)?;
    assert!(rendezes_es_iras_erintessel(
        &mappa,
        "color",
        &friss_sorok,
        false
    )?);
    assert_eq!(ini_sorrend(&mappa), ["piros.png", "kek.png", "zold.png"]);
    Ok(())
}
