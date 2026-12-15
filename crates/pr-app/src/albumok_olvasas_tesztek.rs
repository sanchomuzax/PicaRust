//! Az albumforrás változásészlelésének tesztjei (#362).

use std::collections::HashSet;
use std::path::PathBuf;

use super::{index_nelkul, AlbumForras};
use crate::munkasok::{Foto, Mappa};

struct Gyoker(PathBuf);

impl Gyoker {
    fn uj(nev: &str) -> Result<Self, String> {
        let ut = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .ancestors()
            .nth(2)
            .ok_or("nem található a munkafa gyökere")?
            .join(".tmp")
            .join(format!("pr-362-forras-{nev}-{}", std::process::id()));
        if ut.exists() {
            std::fs::remove_dir_all(&ut).map_err(|h| h.to_string())?;
        }
        std::fs::create_dir_all(&ut).map_err(|h| h.to_string())?;
        Ok(Self(ut))
    }

    /// Egy képes mappa, a megadott ini-tartalommal.
    fn mappa(&self, ini: &str) -> Result<Mappa, String> {
        let ut = self.0.join("kepek");
        std::fs::create_dir_all(&ut).map_err(|h| h.to_string())?;
        let kep = ut.join("a.jpg");
        std::fs::write(&kep, b"ures-kep").map_err(|h| h.to_string())?;
        std::fs::write(ut.join(".picasa.ini"), ini).map_err(|h| h.to_string())?;
        Ok(Mappa {
            ut,
            nev: "kepek".to_owned(),
            fotok: vec![Foto {
                ut: kep,
                meret: 8,
                mtime_ns: 1,
            }],
        })
    }
}

impl Drop for Gyoker {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

fn tokenek(lista: &crate::albumlista::AlbumLista) -> Vec<&str> {
    lista.albumok().iter().map(|s| s.token()).collect()
}

#[test]
fn csak_valtozasra_ad_uj_listat() -> Result<(), String> {
    let gyoker = Gyoker::uj("valtozas")?;
    let mappak = [gyoker.mappa("[a.jpg]\n")?];
    let mut forras = AlbumForras::uj(&gyoker.0.join("gyorstar"));
    let (_, lista, csillagos) = forras.olvas(&mappak);
    assert_eq!(tokenek(&lista), ["]star"]);
    assert!(csillagos.is_empty());
    assert!(forras.frissites(&mappak, false).is_none());

    std::fs::write(
        mappak[0].ut.join(".picasa.ini"),
        "[.album:uj]\nname=Uj\ntoken=uj\n[a.jpg]\nalbums=uj\n",
    )
    .map_err(|h| h.to_string())?;
    let lista = forras
        .frissites(&mappak, false)
        .ok_or("az ini változására nem jött lista")?;
    assert_eq!(tokenek(&lista), ["]star", "uj"]);
    assert!(forras.frissites(&mappak, false).is_none());
    assert!(
        forras.frissites(&mappak, true).is_some(),
        "a képek változása is új listát kér"
    );
    Ok(())
}

#[test]
fn az_elso_indexeles_uj_kepeket_ad_at_az_ujrainditas_valtozatlan() -> Result<(), String> {
    let gyoker = Gyoker::uj("indulo-uj-kepek")?;
    let mappak = [gyoker.mappa("[a.jpg]\n")?];
    let gyorstar = gyoker.0.join("gyorstar");
    let kep = mappak[0].ut.join("a.jpg");

    let mut elso = AlbumForras::uj(&gyorstar);
    elso.olvas(&mappak);
    assert_eq!(elso.indulo_uj_kepek(), std::slice::from_ref(&kep));

    let mut masodik = AlbumForras::uj(&gyorstar);
    masodik.olvas(&mappak);
    assert!(masodik.indulo_uj_kepek().is_empty());
    Ok(())
}

#[test]
fn az_index_nelkuli_beolvasas_atveszi_a_csillagokat_az_ini_bol() -> Result<(), String> {
    let gyoker = Gyoker::uj("csillag-index-nelkul")?;
    let mappa = gyoker.mappa("[a.jpg]\nstar=yes\n[b.jpg]\n")?;
    let csillagos_ut = mappa.ut.join("a.jpg");

    let (_, csillagos) = index_nelkul(&[mappa]);

    assert_eq!(csillagos, HashSet::from([csillagos_ut]));
    Ok(())
}

#[test]
fn a_csillagos_kepek_a_frissites_utani_allapotot_adja() -> Result<(), String> {
    let gyoker = Gyoker::uj("csillag-frissites")?;
    let mappak = [gyoker.mappa("[a.jpg]\n")?];
    let csillagos_ut = mappak[0].ut.join("a.jpg");
    let mut forras = AlbumForras::uj(&gyoker.0.join("gyorstar"));

    assert!(forras.csillagos_kepek().is_empty());
    forras.olvas(&mappak);
    std::fs::write(mappak[0].ut.join(".picasa.ini"), "[a.jpg]\nstar=yes\n")
        .map_err(|h| h.to_string())?;
    assert!(forras.frissites(&mappak, false).is_some());

    assert_eq!(forras.csillagos_kepek(), HashSet::from([csillagos_ut]));
    Ok(())
}

#[test]
fn a_levalasztott_mappa_ini_hianya_nem_valtozas() -> Result<(), String> {
    let gyoker = Gyoker::uj("levalasztott")?;
    let mappak = [gyoker.mappa("[.album:uj]\nname=Uj\ntoken=uj\n")?];
    let mut forras = AlbumForras::uj(&gyoker.0.join("gyorstar"));
    forras.olvas(&mappak);

    std::fs::remove_dir_all(&mappak[0].ut).map_err(|h| h.to_string())?;
    assert!(forras.frissites(&mappak, false).is_none());
    Ok(())
}

#[test]
fn a_foglalt_index_utan_ujra_probalja_majd_index_nelkul_adja_a_listat() -> Result<(), String> {
    let gyoker = Gyoker::uj("hibas-index")?;
    let mappak = [gyoker.mappa("[.album:uj]\nname=Uj\ntoken=uj\n")?];
    // az index helyén mappa áll: a megnyitás minden próbánál hibázik
    let gyorstar = gyoker.0.join("gyorstar");
    std::fs::create_dir_all(gyorstar.join(crate::munkasok::INDEX_FAJL).join("x"))
        .map_err(|h| h.to_string())?;
    let mut forras = AlbumForras::uj(&gyorstar);

    assert!(forras.frissites(&mappak, true).is_none());
    assert!(forras.frissites(&mappak, false).is_none());
    let lista = forras
        .frissites(&mappak, false)
        .ok_or("a harmadik próba után sincs lista")?;
    assert_eq!(tokenek(&lista), ["]star", "uj"]);
    Ok(())
}
