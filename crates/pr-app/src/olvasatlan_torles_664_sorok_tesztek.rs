//! A #664 ellenőri leletének próbái: a függő mappasor csak a feldolgozott részét veszti el.

use super::*;

/// Index a megadott mappákkal és lemezen is meglévő képeikkel; minden mappa olvasatlan.
fn olvasatlan_index(index_ut: &Path, mappak: &[(&Path, &[&Path])]) -> Result<(), String> {
    use crate::munkasok::{Foto, Mappa};

    let mut adatok = Vec::new();
    for (mappa, kepek) in mappak {
        std::fs::create_dir_all(mappa).map_err(|hiba| hiba.to_string())?;
        for kep in *kepek {
            std::fs::write(kep, b"tesztkep").map_err(|hiba| hiba.to_string())?;
        }
        adatok.push(Mappa {
            ut: mappa.to_path_buf(),
            nev: "mappa".to_owned(),
            fotok: kepek
                .iter()
                .map(|kep| Foto {
                    ut: kep.to_path_buf(),
                    meret: 8,
                    mtime_ns: 1,
                })
                .collect(),
        });
    }
    let mut index = Index::megnyit(index_ut).map_err(|hiba| hiba.to_string())?;
    index.frissit(&adatok).map_err(|hiba| hiba.to_string())?;
    for (mappa, _) in mappak {
        index
            .olvasatlanra_allit(mappa)
            .map_err(|hiba| hiba.to_string())?;
    }
    Ok(())
}

fn olvasatlanok(index_ut: &Path) -> Result<HashSet<PathBuf>, String> {
    Index::megnyit(index_ut)
        .and_then(|index| index.olvasatlan_mappak())
        .map_err(|hiba| hiba.to_string())
}

/// A függő fájl mappák szerint rendezve: a kilépő szál a mappákat tetszőleges sorrendben írja.
fn rendezett_sorok(index_ut: &Path) -> Vec<FuggobenOlvasott> {
    let mut sorok = fuggoben_olvasott_beolvas(index_ut);
    sorok.sort_by(|bal, jobb| bal.mappa.cmp(&jobb.mappa));
    sorok
}

fn sor(mappa: &Path, kepek: &[&Path]) -> FuggobenOlvasott {
    FuggobenOlvasott {
        mappa: mappa.to_path_buf(),
        kepek: kepek.iter().map(|kep| kep.to_path_buf()).collect(),
        ujabb_kep: false,
    }
}

/// Lelet 1.1: a korábbi kör nem indexelt képe nem veszhet el a mostani, üres képlistás körrel.
#[test]
fn olvasatlan_kilepeskor_a_korabbi_meg_nem_indexelt_kep_sora_megmarad_664() -> Result<(), String> {
    let konyvtar = TesztKonyvtar::uj()?;
    let index_ut = konyvtar.0.join("index.sqlite");
    let mappa = konyvtar.0.join("mappa");
    let indexelt = mappa.join("a.jpg");
    let nem_indexelt = mappa.join("b.jpg");
    olvasatlan_index(&index_ut, &[(&mappa, &[&indexelt])])?;
    fuggoben_olvasott_ir(
        &index_ut,
        &[(mappa.clone(), vec![indexelt, nem_indexelt.clone()])],
    )
    .map_err(|hiba| hiba.to_string())?;

    // a mostani kör üres képlistával nyitja meg a mappát, és foglalt indexsornál lép ki
    let (ki, _be) = std::sync::mpsc::channel();
    let mut torlo = OlvasatlanTorlo::uj(index_ut.clone(), ki);
    let indexsor = index_sor::sorra_var(&index_ut);
    torlo.torol(mappa.clone());
    let varakozas = torlo.varakozas();
    assert_eq!(varakozas.varj_kilepeskor(Duration::ZERO), Some(false));
    drop(indexsor);
    varakozas.kivar();

    assert!(!olvasatlanok(&index_ut)?.contains(&mappa));
    assert_eq!(
        fuggoben_olvasott_beolvas(&index_ut),
        vec![sor(&mappa, &[&nem_indexelt])],
        "az indexelt kép kikerül, a még nem indexelt kép sora megmarad"
    );
    Ok(())
}

/// Lelet 1.2: a feldolgozás közben hozzáírt kép és kép nélküli megnyitás a kilépő szálnál.
#[test]
fn olvasatlan_kilepeskor_a_feldolgozas_kozben_hozzairt_kep_es_megnyitas_megmarad_664(
) -> Result<(), String> {
    let konyvtar = TesztKonyvtar::uj()?;
    let index_ut = konyvtar.0.join("index.sqlite");
    let kepes = konyvtar.0.join("a-kepes");
    let nyitott = konyvtar.0.join("b-nyitott");
    let elso = kepes.join("a.jpg");
    let kesoi = kepes.join("b.jpg");
    let masik = nyitott.join("a.jpg");
    olvasatlan_index(
        &index_ut,
        &[(&kepes, &[&elso, &kesoi]), (&nyitott, &[&masik])],
    )?;

    let varakozas = OlvasatlanTorlesVarakozas::uj(index_ut.clone());
    varakozas
        .ujratorlendo
        .lock()
        .unwrap_or_else(PoisonError::into_inner)
        .extend([
            ("kepes".to_owned(), (kepes.clone(), vec![elso])),
            ("nyitott".to_owned(), (nyitott.clone(), vec![masik])),
        ]);
    varakozas.varando.store(true, Ordering::Release);
    super::super::tesztek::teszt_kilepo_kozbeni_iras(&index_ut, &kepes, vec![kesoi.clone()]);
    super::super::tesztek::teszt_kilepo_kozbeni_iras(&index_ut, &nyitott, Vec::new());
    assert_eq!(
        varakozas.varj_kilepeskor(Duration::from_secs(10)),
        Some(true)
    );
    varakozas.kivar();

    assert_eq!(
        rendezett_sorok(&index_ut),
        vec![sor(&kepes, &[&kesoi]), sor(&nyitott, &[])],
        "a pillanatfelvétel után hozzáírt kép és megnyitás a függő fájlban marad"
    );
    Ok(())
}

/// #719: a közös határidő lejárta után a záró kör saját kerettel vár a mentő szálra, nem
/// nulla ideig. A várakozás a tartalék mérve áll, nem rögzített tartalék.
#[test]
fn olvasatlan_zaro_kor_sajat_kerettel_var_a_mentoszalra_719() -> Result<(), String> {
    let konyvtar = TesztKonyvtar::uj()?;
    let index_ut = konyvtar.0.join("index.sqlite");
    let mappa = konyvtar.0.join("mappa");
    let kep = mappa.join("a.jpg");
    olvasatlan_index(&index_ut, &[(&mappa, &[&kep])])?;
    let (ki, _be) = std::sync::mpsc::channel();
    let mut torlo = OlvasatlanTorlo::uj(index_ut.clone(), ki);
    let indexsor = index_sor::sorra_var(&index_ut);
    torlo.torol(mappa.clone());
    let varakozas = torlo.varakozas();
    varakozas.kilepo_munkat_indit();

    let kezdet = Instant::now();
    let eredmeny = varakozas.kilepo_munkat_varakozas_hatarig(Instant::now(), false);
    let eltelt = kezdet.elapsed();
    drop(indexsor);
    varakozas.kivar();

    assert_eq!(
        eredmeny,
        Some(false),
        "a foglalt indexsor miatt nem készült el"
    );
    // a várakozás órája a rendszeren néhány ezredmásodperccel hamarabb is lejárhat
    assert!(
        eltelt + std::time::Duration::from_millis(20) >= MASODIK_KILEPESI_KOR_TARTALEK,
        "a záró kör a tartalék ideje alatt vár: {eltelt:?}"
    );
    assert!(
        eltelt < MASODIK_KILEPESI_KOR_TARTALEK * 4,
        "a záró kör kerete a tartalék mérve áll: {eltelt:?}"
    );
    Ok(())
}

/// #719: a jelzés régebbi megnyitás kilépési mentése nem törli az újabb kép jelzőjét.
#[test]
fn olvasatlan_regi_megnyitas_nem_torli_az_ujabb_kep_jelzojet_719() -> Result<(), String> {
    let konyvtar = TesztKonyvtar::uj()?;
    let index_ut = konyvtar.0.join("index.sqlite");
    let mappa = konyvtar.0.join("mappa");
    let kep = mappa.join("a.jpg");
    olvasatlan_index(&index_ut, &[(&mappa, &[&kep])])?;
    fuggoben_olvasott_ir(&index_ut, &[(mappa.clone(), vec![kep.clone()])])
        .map_err(|hiba| hiba.to_string())?;

    let (ki, _be) = std::sync::mpsc::channel();
    let mut torlo = OlvasatlanTorlo::uj(index_ut.clone(), ki);
    // az indexsor már a megnyitáskor foglalt, különben a törlő szál a kilépés előtt végezhet
    let indexsor = index_sor::sorra_var(&index_ut);
    // a megnyitás a jelzés előtt történt, a kilépési mentés mégis utána fut
    torlo.torol(mappa.clone());
    fuggoben_olvasott_ujabb_kep_jelol(
        &index_ut,
        &[FuggobenOlvasott {
            mappa: mappa.clone(),
            kepek: vec![kep.clone()],
            ujabb_kep: true,
        }],
    )
    .map_err(|hiba| hiba.to_string())?;
    let varakozas = torlo.varakozas();
    assert_eq!(varakozas.varj_kilepeskor(Duration::ZERO), Some(false));
    drop(indexsor);
    varakozas.kivar();

    assert_eq!(
        fuggoben_olvasott_beolvas(&index_ut),
        vec![FuggobenOlvasott {
            mappa,
            kepek: vec![kep],
            ujabb_kep: true,
        }],
        "a régi megnyitás után érkezett kép jelzője megmarad"
    );
    Ok(())
}
