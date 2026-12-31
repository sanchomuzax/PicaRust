//! A sérült borítójelöltek tartalékkérései az állapotsor felől (#1115): a kérések véget érnek, a
//! háttérsor kiürül, és rejtett indexképeknél a program nem is kér tartalékot.

use std::path::{Path, PathBuf};
use std::time::Instant;

use super::*;
use crate::munkasok::Munka;

/// Ami a munkaszálak elé kerülne: előbb a sürgős, aztán a háttér.
fn kovetkezo_munka(proba: &Proba) -> Option<Munka> {
    let munkak = &proba.kezelo.munkak;
    munkak
        .kivesz_surgos()
        .or_else(|| munkak.van_hatterben().then(|| munkak.kivesz()))
}

/// Úgy válaszol, mint a munkaszál a sérült fájlra: kép nélkül.
fn serultnek_jelent(proba: &mut Proba, foto: Foto) -> Result<(), String> {
    proba
        .kezelo
        .eredmeny_ki
        .send(Eredmeny::Belyegkep {
            id: 0,
            foto,
            kep: None,
            szerkesztett: false,
        })
        .map_err(|hiba| hiba.to_string())?;
    proba.kezelo.utem(&proba.app);
    Ok(())
}

fn indexkepeket_bekapcsol(proba: &mut Proba) {
    proba
        .app
        .invoke_nezet_menu_valasztva("menuViewAlbumThumbnails".into());
    proba.kezelo.utem(&proba.app);
}

/// Két mappa (6 és 2 kép) az index adataival, megérkezett bélyegkép nélkül.
fn kepek_nelkul() -> Result<Proba, String> {
    let mut proba = Proba::ket_mappas()?;
    proba
        .kezelo
        .eredmeny_ki
        .send(Eredmeny::AllapotAdatok {
            adatok: Some(indexadatok()?),
            kerelmek: 0,
        })
        .map_err(|hiba| hiba.to_string())?;
    proba.kezelo.utem(&proba.app);
    Ok(proba)
}

fn kepek(mappa: &str, sorszamok: std::ops::Range<usize>) -> impl Iterator<Item = PathBuf> + '_ {
    sorszamok.map(move |sorszam| Path::new(mappa).join(format!("{sorszam}.jpg")))
}

#[test]
fn negy_serult_jelolt_utan_a_keresek_veget_ernek_es_a_sav_visszaall() -> Result<(), String> {
    let mut proba = kepek_nelkul()?;
    indexkepeket_bekapcsol(&mut proba);
    let t = Instant::now();
    utem_ekkor(&mut proba, t);
    utem_ekkor(&mut proba, mp(t, 1));
    assert_eq!(sav(&proba), "Bélyegképek készítése");

    let mut kertek = Vec::new();
    while let Some(munka) = kovetkezo_munka(&proba) {
        kertek.push(munka.foto.ut.clone());
        assert!(
            kertek.len() <= 6,
            "a borítókérések nem érnek véget: {kertek:?}"
        );
        serultnek_jelent(&mut proba, munka.foto)?;
    }

    // mappánként legfeljebb négy jelölt: a hat képes mappa 5. és 6. képét nem kéri
    kertek.sort();
    let vart: Vec<PathBuf> = kepek("album", 0..4).chain(kepek("masodik", 0..2)).collect();
    assert_eq!(kertek, vart);
    utem_ekkor(&mut proba, mp(Instant::now(), 5));
    assert_eq!(sav(&proba), mert("felulet_keptar")?);

    // a következő borítókör sem kezdi elölről az elbukott jelölteket
    proba.kezelo.kuldd_borito_munkakat();
    assert!(kovetkezo_munka(&proba).is_none());
    Ok(())
}

#[test]
fn rejtett_indexkepeknel_a_serult_kep_nem_ad_tartalek_boritokerest() -> Result<(), String> {
    let mut proba = kepek_nelkul()?;
    for ut in kepek("album", 0..1).chain(kepek("masodik", 0..1)) {
        let foto = Foto {
            ut,
            meret: 1,
            mtime_ns: 0,
        };
        serultnek_jelent(&mut proba, foto)?;
    }

    // alapállásban nincs indexkép a mappalistában: nincs mihez borítót kérni
    let kert = kovetkezo_munka(&proba).map(|munka| munka.foto.ut);
    assert_eq!(kert, None);

    // bekapcsoláskor a már elbukott első kép helyett a következőt kéri
    indexkepeket_bekapcsol(&mut proba);
    let mut kertek: Vec<PathBuf> = std::iter::from_fn(|| kovetkezo_munka(&proba))
        .map(|munka| munka.foto.ut)
        .collect();
    kertek.sort();
    let vart: Vec<PathBuf> = kepek("album", 1..2).chain(kepek("masodik", 1..2)).collect();
    assert_eq!(kertek, vart);
    Ok(())
}
