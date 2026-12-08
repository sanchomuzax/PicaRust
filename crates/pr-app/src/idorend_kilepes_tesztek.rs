//! Kilépés az Időrendből a valódi `Kezelo`-n (#380): az albumkártya az albumot, a mappakártya
//! album-nézetből is a mappát mutatja, az első képét kijelölve.

use slint::platform::Key;
use slint::ComponentHandle;

use super::{album, Proba};
use crate::idorend_felulet::ora;
use crate::munkasok::Eredmeny;
use crate::IdorendAllapot;

fn idorendet_nyit(proba: &mut Proba) -> Result<(), String> {
    proba.ctrl_lenyomva(|p| p.billentyu("5".into()));
    proba.rajzol();
    if !proba.app.global::<IdorendAllapot>().get_nyitva() {
        return Err("a Ctrl+5 nem nyitotta meg az Időrendet".to_string());
    }
    Ok(())
}

/// A nyíllal a megadott nevű kártyára lép, majd Esc-cel kilép.
fn kilep_a_kartyarol(proba: &mut Proba, nev: &str, nyil: Key) -> Result<(), String> {
    idorendet_nyit(proba)?;
    for _ in 0..4 {
        if proba.app.global::<IdorendAllapot>().get_nev() == nev {
            break;
        }
        proba.billentyu(nyil.into());
        // a körhinta mozgásának és átúszásának végére
        for _ in 0..2 {
            ora::leptet(5.0);
            proba.app.global::<IdorendAllapot>().invoke_utem();
        }
    }
    assert_eq!(proba.app.global::<IdorendAllapot>().get_nev(), nev);
    proba.billentyu(Key::Escape.into());
    proba.feldolgoz();
    Ok(())
}

#[test]
fn albumkartyarol_album_nezetbe_mappakartyarol_a_mappaba_lep() -> Result<(), String> {
    let mut proba = Proba::kepekkel("idorend-kilepes", 3)?;
    proba
        .kezelo
        .egy_eredmeny(&proba.app, Eredmeny::AlbumAdat(album(&[1, 2]), None));
    proba.rajzol();

    kilep_a_kartyarol(&mut proba, "Próba", Key::RightArrow)?;
    assert_eq!(proba.app.get_aktiv_album().as_str(), "tok");
    assert_eq!(proba.kijeloltek(), [0], "az album első képe: kep-1.jpg");

    kilep_a_kartyarol(&mut proba, "egy", Key::LeftArrow)?;
    assert_eq!(proba.app.get_aktiv_album().as_str(), "");
    assert_eq!(proba.kijeloltek(), [0], "a mappa első képe: kep-0.jpg");
    Ok(())
}
