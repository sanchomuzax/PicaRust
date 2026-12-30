//! A mappa elrejtése utáni jelszóajánlat valódi felületi és billentyűs próbái (#989).

use super::*;
use crate::felulet_generalt::RejtettJelszoAllapot;

fn billentyu(proba: &mut Proba, billentyu: Key) {
    let text: slint::SharedString = billentyu.into();
    let ablak = proba.app.window();
    ablak.dispatch_event(WindowEvent::KeyPressed { text: text.clone() });
    ablak.dispatch_event(WindowEvent::KeyReleased { text });
    proba.kezelo.utem(&proba.app);
    proba.rajzol();
}

fn ajanlatra_var(proba: &mut Proba) -> Eredmeny942 {
    proba.var("a mappa elrejtése utáni jelszóajánlat", |proba| {
        proba
            .app
            .global::<RejtettJelszoAllapot>()
            .get_ajanlat_nyitva()
    })
}

#[test]
fn mappa_elrejtes_utan_igen_megnyitja_a_jelszoablakot() -> Eredmeny942 {
    let gyoker = keptar("989-jelszo-igen", &["titkos"])?;
    let gyorstar = TesztGyorstar::uj("989-jelszo-igen-adat")?;
    let kuka = TesztGyorstar::uj("989-jelszo-igen-kuka")?;
    let mut proba = Proba::indit(&gyoker.0, &gyorstar.0, &kuka.0, 1)?;
    proba.valaszd_a_mappat("titkos")?;
    proba.fomenubol("menuFolderHide")?;
    ajanlatra_var(&mut proba)?;
    billentyu(&mut proba, Key::Return);
    assert!(proba
        .app
        .global::<RejtettJelszoAllapot>()
        .get_nyitva());
    assert!(!proba
        .app
        .global::<RejtettJelszoAllapot>()
        .get_ajanlat_nyitva());
    Ok(())
}

#[test]
fn mappa_elrejtes_utan_a_jelolo_es_a_nem_gomb_elmenti_a_kerdes_elhagyasat() -> Eredmeny942 {
    let gyoker = keptar("989-jelszo-nem", &["titkos"])?;
    let gyorstar = TesztGyorstar::uj("989-jelszo-nem-adat")?;
    let kuka = TesztGyorstar::uj("989-jelszo-nem-kuka")?;
    let mut proba = Proba::indit(&gyoker.0, &gyorstar.0, &kuka.0, 1)?;
    proba.valaszd_a_mappat("titkos")?;
    proba.fomenubol("menuFolderHide")?;
    ajanlatra_var(&mut proba)?;

    billentyu(&mut proba, Key::Backtab);
    assert_eq!(
        proba
            .app
            .global::<RejtettJelszoAllapot>()
            .get_ajanlat_fokusz(),
        1,
        "a Shift+Tab az ajánlat jelölőjére lép"
    );
    billentyu(&mut proba, Key::Space);
    assert!(proba
        .app
        .global::<RejtettJelszoAllapot>()
        .get_ajanlat_jelolt());
    billentyu(&mut proba, Key::Tab);
    billentyu(&mut proba, Key::Tab);
    billentyu(&mut proba, Key::Return);

    assert!(!proba
        .app
        .global::<RejtettJelszoAllapot>()
        .get_ajanlat_nyitva());
    assert!(!proba
        .app
        .global::<RejtettJelszoAllapot>()
        .get_nyitva());
    assert_eq!(proba.kezelo.jelszoajanlat_beallitas.as_deref(), Some("true"));
    Ok(())
}
