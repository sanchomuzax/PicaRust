//! A Duplikátum-kereső háttérszálának belső próbái (#630).

use std::collections::{BTreeSet, HashMap, HashSet};
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::atomic::AtomicBool;
use std::sync::mpsc;
use std::sync::Arc;

use pr_index::duplikatum_gyorsitar::HashKulcs;
use pr_index::Index;
use pr_thumbs::dhash::compute_dhash;

use super::hatter::{belyegkepek_keszitese, mappak_ujraolvasasa};
use super::{keres_hatterszalon, mappak_csereje, HatokorCel, HatterUzenet};
use crate::munkasok::INDEX_FAJL;

struct MunkaMappa(PathBuf);

impl MunkaMappa {
    fn uj(nev: &str) -> Result<Self, String> {
        let gyoker = Path::new(env!("CARGO_MANIFEST_DIR"))
            .ancestors()
            .nth(2)
            .ok_or("nem található a munkafa gyökere")?;
        let ut = gyoker
            .join(".tmp")
            .join(format!("pr-dedup-belso-{nev}-{}", std::process::id()));
        if ut.exists() {
            fs::remove_dir_all(&ut).map_err(|h| h.to_string())?;
        }
        fs::create_dir_all(&ut).map_err(|h| h.to_string())?;
        Ok(Self(ut))
    }
}

impl Drop for MunkaMappa {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

fn minta(nev: &str) -> Result<PathBuf, String> {
    let gyoker = Path::new(env!("CARGO_MANIFEST_DIR"))
        .ancestors()
        .nth(2)
        .ok_or("nem található a munkafa gyökere")?;
    Ok(gyoker
        .join("crates/pr-app/referencia/picasapy-dedup/minta")
        .join(nev))
}

#[test]
fn a_gyorstar_kulcsa_a_fajl_mai_allapota_nem_az_index_regi_adata() -> Result<(), String> {
    let munka = MunkaMappa::uj("regi-kulcs")?;
    let mappa = munka.0.join("Mappa");
    let gyorstar = munka.0.join("gyorstar");
    fs::create_dir_all(&mappa).map_err(|h| h.to_string())?;
    fs::create_dir_all(&gyorstar).map_err(|h| h.to_string())?;
    fs::copy(minta("c1.png")?, mappa.join("x.png")).map_err(|h| h.to_string())?;
    fs::copy(minta("c2_mod.jpg")?, mappa.join("y.jpg")).map_err(|h| h.to_string())?;

    // az index és a gyorstár egy korábbi keresés állapotát őrzi
    let mut index = Index::megnyit(&gyorstar.join(INDEX_FAJL)).map_err(|h| h.to_string())?;
    index
        .frissit(&pr_scan::fa_beolvas(&mappa))
        .map_err(|h| h.to_string())?;
    let mut regi: Vec<(HashKulcs, u64)> = Vec::new();
    for kep in index.osszes_kep(true).map_err(|h| h.to_string())? {
        let ertek = compute_dhash(&kep.ut).ok_or("nem számolható dHash")?;
        regi.push(((kep.ut, kep.mtime_ns, kep.meret), ertek));
    }
    index.dhashek_mentese(&regi).map_err(|h| h.to_string())?;
    drop(index);

    // a fájlt azóta lecserélték, az index még a régi méretet és időt tudja
    fs::copy(minta("b1.jpg")?, mappa.join("y.jpg")).map_err(|h| h.to_string())?;

    let (ki, be) = mpsc::channel();
    keres_hatterszalon(
        1,
        HatokorCel::TeljesKonyvtar(Vec::new()),
        true,
        Some(gyorstar),
        Arc::new(AtomicBool::new(false)),
        ki,
    );
    let (pontos, hasonlo) = loop {
        match be.try_recv().map_err(|h| h.to_string())? {
            HatterUzenet::KeresesKesz {
                pontos, hasonlo, ..
            } => break (pontos, hasonlo),
            _ => continue,
        }
    };
    assert!(pontos.is_empty(), "{pontos:?}");
    assert!(hasonlo.is_empty(), "a régi dHash került elő: {hasonlo:?}");
    Ok(())
}

#[test]
fn a_megse_a_belyegkep_keszites_alatt_is_megszakit() -> Result<(), String> {
    let utak = HashSet::from([minta("a1.jpg")?, minta("b1.jpg")?, minta("c1.png")?]);
    let mut hivas = 0;
    let megszakitott = belyegkepek_keszitese(&utak, &HashMap::new(), None, || {
        hivas += 1;
        hivas > 1
    });
    assert!(megszakitott.is_none());
    assert_eq!(hivas, 2, "a megszakítás után is készült bélyegkép");
    let teljes = belyegkepek_keszitese(&utak, &HashMap::new(), None, || false);
    assert_eq!(teljes.map(|b| b.len()), Some(3));
    Ok(())
}

#[test]
fn feloldas_utan_csak_az_erintett_mappa_olvasodik_ujra() -> Result<(), String> {
    let munka = MunkaMappa::uj("erintett")?;
    let egyik = munka.0.join("egyik");
    let masik = munka.0.join("masik");
    for mappa in [&egyik, &masik, &egyik.join("al")] {
        fs::create_dir_all(mappa).map_err(|h| h.to_string())?;
    }
    for ut in [
        egyik.join("marad.jpg"),
        egyik.join("megy.jpg"),
        masik.join("regi.jpg"),
    ] {
        fs::copy(minta("a1.jpg")?, ut).map_err(|h| h.to_string())?;
    }
    fs::copy(minta("a1.jpg")?, egyik.join("al").join("al.jpg")).map_err(|h| h.to_string())?;
    let regiek = pr_scan::fa_beolvas(&munka.0);

    fs::remove_file(egyik.join("megy.jpg")).map_err(|h| h.to_string())?;
    // a nem érintett mappa változását nem a feloldás veszi észre
    fs::remove_file(masik.join("regi.jpg")).map_err(|h| h.to_string())?;
    let frissek = mappak_ujraolvasasa(&BTreeSet::from([egyik.clone()]), &[]);
    assert_eq!(frissek.len(), 1);
    assert_eq!(frissek[0].1.len(), 1, "az almappa nem olvasandó újra");

    let uj = mappak_csereje(&regiek, &frissek);
    let utak: Vec<PathBuf> = uj
        .iter()
        .flat_map(|m| m.fotok.iter().map(|f| f.ut.clone()))
        .collect();
    assert_eq!(
        utak,
        vec![
            egyik.join("marad.jpg"),
            egyik.join("al").join("al.jpg"),
            masik.join("regi.jpg"),
        ]
    );
    Ok(())
}
