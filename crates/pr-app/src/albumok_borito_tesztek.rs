//! A borítókérés (#352) és az album-nézet (#362) találkozása: a mappa borítója album-nézetben
//! is a teljes képtár első képéből jön.

use std::path::Path;
use std::sync::Arc;

use pr_scan::Valtozasok;
use pr_thumbs::belyegkep::Pixelek;
use slint::Model;

use super::{
    albumtagok, betoltendo_mappak, betoltes_vegeig, egy_album, foto_adat, kitalalt_proba,
    lista_sorrendu_datummal, mappa, Proba,
};
use crate::munkasok::{Eredmeny, Foto};

fn rovid(ut: &Path) -> String {
    let mappa = ut.parent().and_then(Path::file_name).unwrap_or_default();
    let nev = ut.file_name().unwrap_or_default();
    format!("{}/{}", mappa.to_string_lossy(), nev.to_string_lossy())
}

/// A háttérsorban álló megjelenítő kérések, vagyis a borítókérések, név szerint rendezve; a
/// sort kiüríti. A sürgős sor a rács látható celláié.
fn kert_boritok(p: &Proba) -> Vec<String> {
    let munkak = Arc::clone(p.kezelo.allapot.borrow().munkak());
    while munkak.kivesz_surgos().is_some() {}
    let mut kertek: Vec<String> =
        std::iter::from_fn(|| (munkak.hossz() > 0).then(|| munkak.kivesz()))
            .filter(|munka| munka.mutat)
            .map(|munka| rovid(&munka.foto.ut))
            .collect();
    kertek.sort();
    kertek
}

/// Fanézetben az oldalsáv borítói látszanak.
fn fanezetre(p: &mut Proba) {
    p.app.invoke_nezet_menu_valasztva("menuViewTreeView".into());
    p.kezelo.utem(&p.app);
}

fn albumot_valaszt(p: &mut Proba) -> Result<(), String> {
    let (x, y) = p.album_pont("alb-x")?;
    p.kattint(x, y);
    assert_eq!(p.app.get_aktiv_album().as_str(), "alb-x");
    Ok(())
}

fn kuld(p: &mut Proba, uzenet: Eredmeny) -> Result<(), String> {
    p.kezelo
        .eredmeny_kuldo()
        .send(uzenet)
        .map_err(|h| h.to_string())?;
    p.kezelo.utem(&p.app);
    Ok(())
}

/// Két mappa fanézetben, nyitott albummal, amelyben egyik mappa első képe sincs benne.
fn ket_mappa_albummal(nev: &str) -> Result<Proba, String> {
    let mappak = vec![mappa("ma", 3), mappa("mb", 2)];
    let lista = egy_album(vec![
        foto_adat(&mappak[0].fotok[1], &["alb-x"], None),
        foto_adat(&mappak[1].fotok[1], &["alb-x"], None),
    ]);
    let mut p = kitalalt_proba(nev, 680, mappak, lista)?;
    betoltes_vegeig(&mut p, |_| {})?;
    fanezetre(&mut p);
    assert_eq!(kert_boritok(&p), ["ma/p000.png", "mb/p000.png"]);
    albumot_valaszt(&mut p)?;
    Ok(p)
}

#[test]
fn album_nezetben_betoltott_mappak_is_a_sajat_elso_kepuket_kerik() -> Result<(), String> {
    let mappak = betoltendo_mappak();
    let lista = egy_album(albumtagok(&mappak));
    let mut p = kitalalt_proba("borito-betoltes", 680, mappak, lista)?;
    albumot_valaszt(&mut p)?;
    assert!(!p.kezelo.kesz_az_indulas(), "a betöltés még tart");
    fanezetre(&mut p);
    betoltes_vegeig(&mut p, |_| {})?;

    let vart: Vec<String> = (0..41).map(|m| format!("m{m:02}/p000.png")).collect();
    assert_eq!(kert_boritok(&p), vart);
    Ok(())
}

#[test]
fn album_nezetben_az_elo_valtozas_a_mappak_sajat_elso_kepet_keri() -> Result<(), String> {
    let mut p = ket_mappa_albummal("borito-valtozas")?;
    kert_boritok(&p);

    // az `ma` változatlan, az `mb` első képe módosult, az `mc` új mappa
    let uj = vec![mappa("ma", 3), mappa("mb", 2), mappa("mc", 1)];
    let mut mappak = lista_sorrendu_datummal(uj);
    mappak[1].fotok[0].meret = 2;
    let valtozasok = Valtozasok {
        uj_mappak: vec![mappak[2].ut.clone()],
        uj_kepek: vec![mappak[2].fotok[0].ut.clone()],
        modosult_kepek: vec![mappak[1].fotok[0].ut.clone()],
        ..Valtozasok::default()
    };
    kuld(&mut p, Eredmeny::Valtozasok { valtozasok, mappak })?;

    assert_eq!(kert_boritok(&p), ["mb/p000.png", "mc/p000.png"]);
    Ok(())
}

fn belyegkep(foto: &Foto) -> Eredmeny {
    Eredmeny::Belyegkep {
        id: 0,
        foto: foto.clone(),
        kep: Some(Pixelek {
            szel: 2,
            mag: 2,
            rgb: vec![90; 12],
        }),
        szerkesztett: false,
    }
}

fn van_borito(p: &Proba, nev: &str) -> bool {
    let lista = p.kezelo.oldalsav_lista();
    (0..lista.row_count())
        .filter_map(|i| lista.row_data(i))
        .any(|sor| sor.nev == nev && sor.van_borito)
}

#[test]
fn album_nezetben_az_erkezo_belyegkep_csak_a_mappa_elso_kepebol_lesz_borito() -> Result<(), String>
{
    let mut p = ket_mappa_albummal("borito-erkezes")?;
    let ma = lista_sorrendu_datummal(vec![mappa("ma", 3)]).remove(0);

    // az album szakaszának első képe nem a mappa első képe
    kuld(&mut p, belyegkep(&ma.fotok[1]))?;
    assert!(!van_borito(&p, "ma"), "az album képe lett a mappa borítója");

    // a mappa első képe nincs az albumban, mégis ebből lesz a borító
    kuld(&mut p, belyegkep(&ma.fotok[0]))?;
    assert!(van_borito(&p, "ma"), "a mappa első képéből nem lett borító");
    Ok(())
}
