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
    let kezdet = Instant::now();
    let eredmeny = varakozas.varj_kilepeskor(Duration::ZERO);
    let eltelt = kezdet.elapsed();
    assert_eq!(eredmeny, Some(false));
    assert!(
        eltelt < Duration::from_secs(2),
        "a kilépés elakadt: {eltelt:?}"
    );

    let fajl = fuggoben_olvasott_ut(&index_ut);
    let hatar = Instant::now() + Duration::from_secs(2);
    while !fajl.exists() && Instant::now() < hatar {
        std::thread::sleep(Duration::from_millis(5));
    }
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
