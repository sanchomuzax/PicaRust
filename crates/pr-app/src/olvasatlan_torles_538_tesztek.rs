use std::path::PathBuf;
use std::time::{Duration, Instant};

use crate::munkasok::{Foto, Mappa};
use pr_index::Index;

use super::*;

struct TesztKonyvtar(PathBuf);

impl TesztKonyvtar {
    fn uj() -> Result<Self, String> {
        static SORSZAM: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);
        let manifest = PathBuf::from(env!("CARGO_MANIFEST_DIR"));
        let Some(gyoker) = manifest.ancestors().nth(2) else {
            return Err("a repó gyökere elérhető".to_owned());
        };
        let gyoker = gyoker.join(".tmp").join(format!(
            "pr-538-fuggoben-538-{}-{}",
            std::process::id(),
            SORSZAM.fetch_add(1, Ordering::Relaxed)
        ));
        std::fs::create_dir_all(&gyoker).map_err(|hiba| hiba.to_string())?;
        Ok(Self(gyoker))
    }
}

impl Drop for TesztKonyvtar {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

#[test]
fn az_indexmunkaba_vitt_mappa_kilepeskor_is_tsvbe_kerul_538() -> Result<(), String> {
    let konyvtar = TesztKonyvtar::uj()?;
    let index_ut = konyvtar.0.join("index.sqlite");
    let mappa = konyvtar.0.join("megnyitott mappa");
    let kep = mappa.join("kep.jpg");
    let (ki, _be) = std::sync::mpsc::channel();
    let mut torlo = OlvasatlanTorlo::uj(index_ut.clone(), ki);
    torlo.ujratorlendo_felvesz("mappa".to_owned(), mappa.clone(), vec![kep.clone()]);

    let sor = crate::index_sor::sorra_var(&index_ut);
    torlo.ujratorlendo_indit();
    let varakozas = torlo.varakozas();
    let kiirva = teszt_kilepo_iras_jelzo(&index_ut);
    let kezdet = Instant::now();
    let eredmeny = varakozas.varj_kilepeskor(Duration::ZERO);
    let eltelt = kezdet.elapsed();
    assert_eq!(eredmeny, Some(false));
    assert!(
        eltelt < Duration::from_secs(2),
        "a kilépés elakadt: {eltelt:?}"
    );

    // a kilépő szál jelzi, hogy a függő fájl lemezen van; az indexsor közben végig foglalt
    kiirva
        .recv_timeout(Duration::from_secs(10))
        .map_err(|hiba| format!("a kilépő szál nem írta ki a függő fájlt: {hiba}"))?;
    let mentett = fuggoben_olvasott_beolvas(&index_ut);
    drop(sor);
    varakozas.kivar();

    assert_eq!(
        mentett,
        vec![FuggobenOlvasott {
            mappa,
            kepek: vec![kep],
            ujabb_kep: false,
        }],
        "a már elindított indexmunka befejezése előtt is meg kell őrizni a törlést"
    );
    Ok(())
}

#[test]
fn indexkieses_alatti_megnyitas_torlesi_hibaja_ujraprobalhato_538() -> Result<(), String> {
    let konyvtar = TesztKonyvtar::uj()?;
    let index_ut = konyvtar.0.join("index.sqlite");
    let mappa_ut = konyvtar.0.join("megnyitott mappa");
    std::fs::create_dir_all(&mappa_ut).map_err(|hiba| hiba.to_string())?;
    let kep_ut = mappa_ut.join("kep.jpg");
    std::fs::write(&kep_ut, b"tesztkep").map_err(|hiba| hiba.to_string())?;
    let mappa = Mappa {
        ut: mappa_ut.clone(),
        nev: "megnyitott mappa".to_owned(),
        fotok: vec![Foto {
            ut: kep_ut,
            meret: 8,
            mtime_ns: 1,
        }],
    };
    let mut index = Index::megnyit(&index_ut).map_err(|hiba| hiba.to_string())?;
    index.frissit(&[mappa]).map_err(|hiba| hiba.to_string())?;
    index
        .olvasatlanra_allit(&mappa_ut)
        .map_err(|hiba| hiba.to_string())?;
    drop(index);

    let mentett_index = konyvtar.0.join("index.sqlite.bak");
    std::fs::rename(&index_ut, &mentett_index).map_err(|hiba| hiba.to_string())?;
    std::fs::create_dir(&index_ut).map_err(|hiba| hiba.to_string())?;
    let (ki, be) = std::sync::mpsc::channel();
    let mut torlo = OlvasatlanTorlo::uj(index_ut.clone(), ki);
    torlo.torol(mappa_ut.clone());

    let elso = match be
        .recv_timeout(Duration::from_secs(2))
        .map_err(|hiba| format!("az indexkiesési törlés nem fejeződött be: {hiba}"))?
    {
        Eredmeny::OlvasottraAllitva(eredmeny) => eredmeny,
        _ => return Err("váratlan törlési eredmény érkezett".to_owned()),
    };
    assert!(elso.is_err(), "az elérhetetlen index törlése hibázzon");
    torlo.kesz(&elso);
    assert!(
        torlo.varakozas().torlesre_varo_mappak().contains(&mappa_ut),
        "a hibázott megnyitást meg kell őrizni az index helyreállásáig"
    );

    std::fs::remove_dir(&index_ut).map_err(|hiba| hiba.to_string())?;
    std::fs::rename(&mentett_index, &index_ut).map_err(|hiba| hiba.to_string())?;
    torlo.ujratorlendo_indit();
    let masodik = match be
        .recv_timeout(Duration::from_secs(2))
        .map_err(|hiba| format!("a helyreállás utáni törlés nem futott le: {hiba}"))?
    {
        Eredmeny::OlvasottraAllitva(eredmeny) => eredmeny,
        _ => return Err("váratlan újrapróbálási eredmény érkezett".to_owned()),
    };
    assert!(masodik.is_ok(), "a helyreállt indexben újra kell próbálni");
    torlo.kesz(&masodik);

    let index = Index::megnyit(&index_ut).map_err(|hiba| hiba.to_string())?;
    assert!(
        !index
            .olvasatlan_mappak()
            .map_err(|hiba| hiba.to_string())?
            .contains(&mappa_ut),
        "a megnyitott mappa az index helyreállása után ne legyen olvasatlan"
    );
    assert!(
        !torlo.varakozas().torlesre_varo_mappak().contains(&mappa_ut),
        "a sikeres újrapróbálás törölje a függő megnyitást"
    );
    Ok(())
}

/// Valódi index egy olvasatlan mappával; a válasz a mappa útja.
fn olvasatlan_mappa_az_indexben(
    konyvtar: &TesztKonyvtar,
    index_ut: &std::path::Path,
) -> Result<PathBuf, String> {
    let mappa_ut = konyvtar.0.join("megnyitott mappa");
    std::fs::create_dir_all(&mappa_ut).map_err(|hiba| hiba.to_string())?;
    let kep_ut = mappa_ut.join("kep.jpg");
    std::fs::write(&kep_ut, b"tesztkep").map_err(|hiba| hiba.to_string())?;
    let mappa = Mappa {
        ut: mappa_ut.clone(),
        nev: "megnyitott mappa".to_owned(),
        fotok: vec![Foto {
            ut: kep_ut,
            meret: 8,
            mtime_ns: 1,
        }],
    };
    let mut index = Index::megnyit(index_ut).map_err(|hiba| hiba.to_string())?;
    index.frissit(&[mappa]).map_err(|hiba| hiba.to_string())?;
    index
        .olvasatlanra_allit(&mappa_ut)
        .map_err(|hiba| hiba.to_string())?;
    Ok(mappa_ut)
}

fn torles_eredmenye(
    be: &std::sync::mpsc::Receiver<Eredmeny>,
) -> Result<Result<bool, String>, String> {
    match be
        .recv_timeout(Duration::from_secs(10))
        .map_err(|hiba| format!("a háttérbeli törlés nem fejeződött be: {hiba}"))?
    {
        Eredmeny::OlvasottraAllitva(eredmeny) => Ok(eredmeny),
        _ => Err("váratlan törlési eredmény érkezett".to_owned()),
    }
}

fn index_olvasatlan_mappai(
    index_ut: &std::path::Path,
) -> Result<std::collections::HashSet<PathBuf>, String> {
    Index::megnyit(index_ut)
        .and_then(|index| index.olvasatlan_mappak())
        .map_err(|hiba| hiba.to_string())
}

/// A lelet 1.4 pontja: a törlés már az indexműveletnél tart, amikor új kép érkezik, majd a
/// törlés hibázik. A hibázó szál nem teheti vissza a visszavont mappát az újrapróbálandók közé.
#[test]
fn a_torles_alatt_erkezett_uj_kep_utan_a_sikertelen_torles_nem_ter_vissza_538() -> Result<(), String>
{
    let konyvtar = TesztKonyvtar::uj()?;
    let index_ut = konyvtar.0.join("index.sqlite");
    let mappa_ut = olvasatlan_mappa_az_indexben(&konyvtar, &index_ut)?;
    let kulcs = crate::oldalsav::osszehasonlito_alak(&mappa_ut.to_string_lossy());

    // az index a törlés idejére elérhetetlen
    let mentett_index = konyvtar.0.join("index.sqlite.bak");
    std::fs::rename(&index_ut, &mentett_index).map_err(|hiba| hiba.to_string())?;
    std::fs::create_dir(&index_ut).map_err(|hiba| hiba.to_string())?;
    let (ki, be) = std::sync::mpsc::channel();
    let mut torlo = OlvasatlanTorlo::uj(index_ut.clone(), ki);

    let (megallt, tovabb) = teszt_torlest_megallit(&index_ut);
    torlo.torol(mappa_ut.clone());
    // a törlőszál érvényesnek találta a kérést, és az indexművelet előtt áll; ekkor érkezik új kép
    megallt
        .recv_timeout(Duration::from_secs(10))
        .map_err(|hiba| format!("a törlőszál nem jutott el az indexműveletig: {hiba}"))?;
    torlo.ujratorlendo_torol(&kulcs);
    let _ = tovabb.send(());
    let eredmeny = torles_eredmenye(&be)?;
    torlo.kesz(&eredmeny);
    assert!(eredmeny.is_err(), "az elérhetetlen index törlése hibázzon");
    assert!(
        !torlo.varakozas().torlesre_varo_mappak().contains(&mappa_ut),
        "az új kép visszavonta a törlést, a hibázó szál nem teheti vissza"
    );

    // az index helyreáll; sem az indexfrissítés utáni újraindítás, sem a kilépés nem törölhet
    std::fs::remove_dir(&index_ut).map_err(|hiba| hiba.to_string())?;
    std::fs::rename(&mentett_index, &index_ut).map_err(|hiba| hiba.to_string())?;
    torlo.ujratorlendo_indit();
    let varakozas = torlo.varakozas();
    let _ = varakozas.varj_kilepeskor(Duration::from_secs(2));
    varakozas.kivar();

    assert!(
        index_olvasatlan_mappai(&index_ut)?.contains(&mappa_ut),
        "az új képet kapott mappa olvasatlan marad"
    );
    assert!(
        fuggoben_olvasott_beolvas(&index_ut).is_empty(),
        "a visszavont törlés kilépéskor sem kerülhet a függő fájlba"
    );
    Ok(())
}

/// Ugyanez a versenyhelyzet sikeres törléssel: a soron várakozó, közben visszavont törlés már
/// nem írhat az indexbe, különben a közben beindexelt új kép jelölését törölné.
#[test]
fn a_torles_alatt_erkezett_uj_kep_utan_a_varakozo_torles_nem_fut_le_538() -> Result<(), String> {
    let konyvtar = TesztKonyvtar::uj()?;
    let index_ut = konyvtar.0.join("index.sqlite");
    let mappa_ut = olvasatlan_mappa_az_indexben(&konyvtar, &index_ut)?;
    let kulcs = crate::oldalsav::osszehasonlito_alak(&mappa_ut.to_string_lossy());
    let (ki, be) = std::sync::mpsc::channel();
    let mut torlo = OlvasatlanTorlo::uj(index_ut.clone(), ki);

    let sor = crate::index_sor::sorra_var(&index_ut);
    torlo.torol(mappa_ut.clone());
    torlo.ujratorlendo_torol(&kulcs);
    drop(sor);
    let eredmeny = torles_eredmenye(&be)?;
    torlo.kesz(&eredmeny);
    torlo.varakozas().kivar();

    assert_eq!(eredmeny, Ok(false), "a visszavont törlés nem ír az indexbe");
    assert!(
        index_olvasatlan_mappai(&index_ut)?.contains(&mappa_ut),
        "az új képet kapott mappa olvasatlan marad"
    );

    // az új kép utáni megnyitás viszont újra érvényes törlés
    torlo.torol(mappa_ut.clone());
    let ujra = torles_eredmenye(&be)?;
    torlo.kesz(&ujra);
    torlo.varakozas().kivar();
    assert_eq!(ujra, Ok(true), "az új megnyitás törlése lefut");
    assert!(!index_olvasatlan_mappai(&index_ut)?.contains(&mappa_ut));
    Ok(())
}
