//! A #955 albumparancsának célja a fókuszban álló A/B fél.

use super::*;
use crate::felulet_generalt::KetkepAllapot;

#[test]
fn a_ketkepes_nezet_albumhoz_adasa_a_jobb_fokuszu_felvet_valasztja_955() -> Result<(), String> {
    let mut k = Kornyezet::uj(None)?;
    k.ini_ir(&["a.jpg"])?;
    k.proba.app.invoke_kep_megnyitva(7);
    lep(&mut k.proba);
    assert!(
        k.proba.app.get_nezo_nyitva(),
        "a néző megnyílt a b.jpg képpel"
    );

    k.proba.kattint(850.0, 52.0, &[]);
    assert_eq!(k.proba.app.global::<KetkepAllapot>().get_nezet(), 1);
    k.proba.kattint(815.0, 317.0, &[]);
    assert!(k.proba.app.global::<KetkepAllapot>().get_jobb_fokusz());
    jobb(&mut k.proba, NEZO_KOZEP);

    albumtetelre(
        &mut k.proba,
        "viewerMenu",
        &format!("AddToAlbumItem_{TOKEN}"),
    )?;
    // a tagságot háttérszál írja ki
    let sor = format!("albums={TOKEN}");
    let mappa = k.fajlok[0].clone();
    var(&mut k.proba, "a jobb fél képe az albumban", |_| {
        szakasz(&ini(&mappa), "c.jpg").contains(&sor)
    })?;
    let szoveg = k.ini();
    assert!(!szakasz(&szoveg, "b.jpg").contains(&sor));
    assert!(szakasz(&szoveg, "a.jpg").contains(&sor));
    Ok(())
}
