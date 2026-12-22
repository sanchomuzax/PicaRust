use std::collections::HashSet;
use std::path::PathBuf;

use pr_index::Index;

use super::AlbumForras;
use crate::munkasok::{Foto, Mappa, INDEX_FAJL};

struct Gyoker(PathBuf);

impl Gyoker {
    fn uj() -> Result<Self, String> {
        let ut = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .ancestors()
            .nth(2)
            .ok_or("nem található a munkafa gyökere")?
            .join(".tmp")
            .join(format!("pr-664-albumok-{}", std::process::id()));
        if ut.exists() {
            std::fs::remove_dir_all(&ut).map_err(|hiba| hiba.to_string())?;
        }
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
    AlbumForras::uj(&gyorstar).olvas(&mappak);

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
    AlbumForras::uj(&gyorstar).olvas(&mappak);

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
    Ok(())
}
