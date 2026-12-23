use std::collections::HashSet;
use std::path::PathBuf;
use std::sync::atomic::{AtomicU64, Ordering};

use pr_index::Index;

use super::AlbumForras;
use crate::munkasok::{Foto, Mappa, INDEX_FAJL};

struct Gyoker(PathBuf);

static GYOKER_SORSZAM: AtomicU64 = AtomicU64::new(0);

impl Gyoker {
    fn uj() -> Result<Self, String> {
        let sorszam = GYOKER_SORSZAM.fetch_add(1, Ordering::Relaxed);
        let ut = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .ancestors()
            .nth(2)
            .ok_or("nem található a munkafa gyökere")?
            .join(".tmp")
            .join(format!("pr-664-albumok-{}-{sorszam}", std::process::id()));
        std::fs::create_dir_all(&ut).map_err(|hiba| hiba.to_string())?;
        Ok(Self(ut))
    }

    fn mappa(&self, nev: &str) -> Result<Mappa, String> {
        let ut = self.0.join(nev);
        std::fs::create_dir_all(&ut).map_err(|hiba| hiba.to_string())?;
        let kep = ut.join("a.jpg");
        std::fs::write(&kep, b"tesztkep").map_err(|hiba| hiba.to_string())?;
        Ok(Mappa {
            ut,
            nev: nev.to_owned(),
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

#[test]
fn az_olvasottra_hiba_utan_a_tobbi_fuggo_mappa_feldolgozodik_664() -> Result<(), String> {
    let gyoker = Gyoker::uj()?;
    let mappak = [gyoker.mappa("a-hibas")?, gyoker.mappa("b-sikeres")?];
    let gyorstar = gyoker.0.join("gyorstar");
    let index_ut = gyorstar.join(INDEX_FAJL);
    let mut albumok = AlbumForras::uj(&gyorstar);
    albumok.olvas(&mappak);

    let mut index = Index::megnyit(&index_ut).map_err(|hiba| hiba.to_string())?;
    for mappa in &mappak {
        index
            .olvasatlanra_allit(&mappa.ut)
            .map_err(|hiba| hiba.to_string())?;
    }
    drop(index);
    crate::olvasatlan_torles::tesztek::teszt_fuggoben_olvasott_ir(
        &index_ut,
        &mappak
            .iter()
            .map(|mappa| {
                (
                    mappa.ut.clone(),
                    mappa.fotok.iter().map(|foto| foto.ut.clone()).collect(),
                )
            })
            .collect::<Vec<_>>(),
    )
    .map_err(|hiba| hiba.to_string())?;

    crate::albumok_olvasas::teszt_olvasottra_hiba_egyszer();
    albumok.olvas(&mappak);
    assert!(
        !albumok.utolso_index_frissult(),
        "az induló indexolvasás hibás, ezért az albumlista tartalékból jött"
    );

    let index = Index::megnyit(&index_ut).map_err(|hiba| hiba.to_string())?;
    assert_eq!(
        index.olvasatlan_mappak().map_err(|hiba| hiba.to_string())?,
        HashSet::from([mappak[0].ut.clone()]),
        "az első hiba mellett a második mappa olvasottra állítása is lefut"
    );
    assert_eq!(
        crate::olvasatlan_torles::fuggoben_olvasott_beolvas(&index_ut)
            .into_iter()
            .map(|tetel| tetel.mappa)
            .collect::<HashSet<_>>(),
        HashSet::from([mappak[0].ut.clone()]),
        "a sikeres mappa TSV-bejegyzése törlődik, a hibásé megmarad"
    );
    assert!(
        albumok.frissites(&mappak, true).is_some(),
        "az indexelés újrapróbálása friss listát ad"
    );
    assert!(albumok.utolso_index_frissult());
    assert!(albumok.indulo_olvasatlan().is_empty());
    assert!(
        crate::olvasatlan_torles::fuggoben_olvasott_beolvas(&index_ut).is_empty(),
        "az újrapróbálás törli az első menetben hibásan maradt sort"
    );
    Ok(())
}

#[test]
fn ures_feldolgozott_kotegnel_az_albumindexeles_nem_irja_ujra_a_tsvt_664() -> Result<(), String> {
    let gyoker = Gyoker::uj()?;
    let mappa = gyoker.mappa("csak-hibas")?;
    let mappak = [mappa.clone()];
    let gyorstar = gyoker.0.join("gyorstar");
    let index_ut = gyorstar.join(INDEX_FAJL);
    let mut albumok = AlbumForras::uj(&gyorstar);
    albumok.olvas(&mappak);

    let mut index = Index::megnyit(&index_ut).map_err(|hiba| hiba.to_string())?;
    index
        .olvasatlanra_allit(&mappa.ut)
        .map_err(|hiba| hiba.to_string())?;
    drop(index);
    crate::olvasatlan_torles::tesztek::teszt_fuggoben_olvasott_ir(
        &index_ut,
        &[(
            mappa.ut.clone(),
            mappa.fotok.iter().map(|foto| foto.ut.clone()).collect(),
        )],
    )
    .map_err(|hiba| hiba.to_string())?;
    let tsv = index_ut.with_file_name("fuggoben_olvasott.tsv");
    let mut tartalom = std::fs::read(&tsv).map_err(|hiba| hiba.to_string())?;
    tartalom.extend_from_slice(b"csonka-sor\n");
    std::fs::write(&tsv, &tartalom).map_err(|hiba| hiba.to_string())?;

    crate::albumok_olvasas::teszt_olvasottra_hiba_egyszer();
    albumok.olvas(&mappak);

    assert_eq!(
        std::fs::read(&tsv).map_err(|hiba| hiba.to_string())?,
        tartalom,
        "ha egy mappa sem állt sikeresen olvasottra, az albumindexelés ne írja át a TSV-t"
    );
    Ok(())
}
