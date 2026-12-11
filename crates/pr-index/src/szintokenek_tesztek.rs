use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicUsize, Ordering};

use super::{Index, KepSor};

static SORSZAM: AtomicUsize = AtomicUsize::new(0);

struct ProbaMappa(PathBuf);

impl ProbaMappa {
    fn uj() -> Result<Self, String> {
        let gyoker = Path::new(env!("CARGO_MANIFEST_DIR"))
            .ancestors()
            .nth(2)
            .ok_or_else(|| "nem található a munkafa gyökere".to_string())?;
        let ut = gyoker.join(".tmp").join(format!(
            "pr-444-szintoken-{}-{}",
            std::process::id(),
            SORSZAM.fetch_add(1, Ordering::SeqCst)
        ));
        std::fs::create_dir_all(&ut).map_err(|hiba| hiba.to_string())?;
        let keptar = ut.join("keptar");
        std::fs::create_dir_all(&keptar).map_err(|hiba| hiba.to_string())?;
        for nev in ["piros.jpg", "kek.jpg", "szurke.jpg"] {
            std::fs::write(keptar.join(nev), b"teszt").map_err(|hiba| hiba.to_string())?;
        }
        Ok(Self(ut))
    }

    fn keptar(&self) -> PathBuf {
        self.0.join("keptar")
    }

    fn index(&self) -> Result<Index, String> {
        let mut index =
            Index::megnyit(&self.0.join("index.sqlite")).map_err(|hiba| hiba.to_string())?;
        index
            .frissit(&pr_scan::fa_beolvas(&self.keptar()))
            .map_err(|hiba| hiba.to_string())?;
        Ok(index)
    }
}

impl Drop for ProbaMappa {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

fn elvart(kep: KepSor, tokenek: &[&str]) -> (KepSor, Vec<String>) {
    (
        kep,
        tokenek.iter().map(|token| (*token).to_string()).collect(),
    )
}

fn nevek(kepek: &[KepSor]) -> Vec<String> {
    kepek
        .iter()
        .filter_map(|kep| kep.ut.file_name())
        .map(|nev| nev.to_string_lossy().into_owned())
        .collect()
}

#[test]
fn a_szinkereses_a_tarolt_tokeneket_hasznalja_es_az_akromatikus_harmast_elfogadja(
) -> Result<(), String> {
    let proba = ProbaMappa::uj()?;
    let mut index = proba.index()?;
    let mut feldolgozatlan = index
        .szinre_varo_kepek("color:red")
        .map_err(|hiba| hiba.to_string())?;
    feldolgozatlan.sort_by(|bal, jobb| bal.ut.cmp(&jobb.ut));
    assert_eq!(
        nevek(&feldolgozatlan),
        ["kek.jpg", "piros.jpg", "szurke.jpg"]
    );

    let tarolt = feldolgozatlan
        .into_iter()
        .map(|kep| {
            let tokenek = match kep.ut.file_name().and_then(|nev| nev.to_str()) {
                Some("piros.jpg") => &["red"][..],
                Some("kek.jpg") => &["blue"][..],
                _ => &["black", "white", "gray"][..],
            };
            elvart(kep, tokenek)
        })
        .collect::<Vec<_>>();
    index
        .szintokeneket_tarol(&tarolt)
        .map_err(|hiba| hiba.to_string())?;

    assert_eq!(
        nevek(&index.keres("color:red").map_err(|h| h.to_string())?),
        ["piros.jpg"]
    );
    assert_eq!(
        nevek(&index.keres("color:white").map_err(|h| h.to_string())?),
        ["szurke.jpg"]
    );
    assert_eq!(
        nevek(
            &index
                .keres("color:red color:blue")
                .map_err(|h| h.to_string())?
        ),
        ["kek.jpg", "piros.jpg"]
    );
    Ok(())
}

#[test]
fn a_regi_meres_nem_gyorsitotarozza_a_megvaltozott_keppontot() -> Result<(), String> {
    let proba = ProbaMappa::uj()?;
    let mut index = proba.index()?;
    let regi = index
        .szinre_varo_kepek("color:red")
        .map_err(|hiba| hiba.to_string())?
        .into_iter()
        .find(|kep| kep.ut.file_name().is_some_and(|nev| nev == "piros.jpg"))
        .ok_or_else(|| "hiányzik a piros tesztkép".to_string())?;
    index
        .szintokeneket_tarol(&[elvart(regi.clone(), &["red"])])
        .map_err(|hiba| hiba.to_string())?;

    std::fs::write(
        proba.keptar().join("piros.jpg"),
        b"a kep tartalma megvaltozott",
    )
    .map_err(|hiba| hiba.to_string())?;
    index
        .frissit(&pr_scan::fa_beolvas(&proba.keptar()))
        .map_err(|hiba| hiba.to_string())?;
    index
        .szintokeneket_tarol(&[elvart(regi, &["red"])])
        .map_err(|hiba| hiba.to_string())?;

    assert!(index
        .szinre_varo_kepek("color:red")
        .map_err(|hiba| hiba.to_string())?
        .iter()
        .any(|kep| kep.ut.file_name().is_some_and(|nev| nev == "piros.jpg")));
    Ok(())
}

#[test]
fn a_haladas_a_fenykepeket_es_a_nyers_kepeket_szamolja() -> Result<(), String> {
    let proba = ProbaMappa::uj()?;
    for nev in ["nyers.nef", "film.mp4"] {
        std::fs::write(proba.keptar().join(nev), b"teszt").map_err(|h| h.to_string())?;
    }
    let mut index = proba.index()?;

    let haladas = index.szinindex_haladas().map_err(|h| h.to_string())?;
    assert_eq!(haladas, (0, 4), "a videó nem számít");
    let jeloltek = index.szinindex_jeloltek().map_err(|h| h.to_string())?;
    assert_eq!(
        nevek(&jeloltek),
        ["kek.jpg", "nyers.nef", "piros.jpg", "szurke.jpg"]
    );

    let elso: Vec<_> = jeloltek
        .into_iter()
        .take(3)
        .map(|kep| elvart(kep, &[]))
        .collect();
    index
        .szintokeneket_tarol(&elso)
        .map_err(|h| h.to_string())?;
    assert_eq!(
        index.szinindex_haladas().map_err(|h| h.to_string())?,
        (3, 4)
    );
    assert_eq!(
        nevek(&index.szinindex_jeloltek().map_err(|h| h.to_string())?),
        ["szurke.jpg"]
    );
    Ok(())
}

#[test]
fn a_hiany_csak_szinkeresesnel_es_hianyos_gyorstarnal_van() -> Result<(), String> {
    let proba = ProbaMappa::uj()?;
    let mut index = proba.index()?;
    let hiany =
        |index: &mut Index, szoveg: &str| index.szinindex_hiany(szoveg).map_err(|h| h.to_string());

    assert_eq!(hiany(&mut index, "color:red")?, Some((0, 3)));
    assert_eq!(hiany(&mut index, "piros")?, None);
    assert_eq!(hiany(&mut index, "-color:red")?, None);
    assert!(crate::szintokenes_kereses("piros color:red"));
    assert!(!crate::szintokenes_kereses("piros"));

    let mind: Vec<_> = index
        .szinindex_jeloltek()
        .map_err(|h| h.to_string())?
        .into_iter()
        .map(|kep| elvart(kep, &[]))
        .collect();
    index
        .szintokeneket_tarol(&mind)
        .map_err(|h| h.to_string())?;
    assert_eq!(hiany(&mut index, "color:red")?, None);
    Ok(())
}
