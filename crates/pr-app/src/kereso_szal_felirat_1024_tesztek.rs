//! A mentett felirat a mappafigyelő közreműködése nélkül is azonnal kereshető (#1024).

use super::*;

/// Itt csak a keresőszál fut: a friss találat nem jöhet a mappafigyelőtől.
#[test]
fn a_mentett_felirat_a_mappafigyelo_nelkul_is_keresheto() -> Result<(), String> {
    let mut p = Proba::uj()?;
    let kereses = SzuroAllapot::default().kereses("naplemente");
    assert_eq!(p.keres(kereses.clone())?, Some(BTreeSet::new()));

    let foto = p.keptar.join("a").join("hegy.jpg");
    crate::kepalairas_mentes::felirat_mentese(&foto, "Naplemente").map_err(|h| h.to_string())?;
    assert_eq!(p.keres(kereses.clone())?, Some(BTreeSet::new()));
    p.kuldo
        .send(KeresoKeres::KepSzovege(foto))
        .map_err(|h| h.to_string())?;
    let talalat = p.keres(kereses)?;
    assert_eq!(talalat, Some(BTreeSet::from(["a/hegy.jpg".to_string()])));
    Ok(())
}
