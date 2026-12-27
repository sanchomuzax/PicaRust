//! A rács sorrendje nézetenként (#935). A várt sorrendek a futtatott PicasaPy mért sorai
//! (`tests/mappa_rendezes_picasapy_935.py`): a mappanézet a `priority=` helyek, utána a
//! kisbetűfüggetlen névsor, a keresés és a szűrőgomb pedig a fájlnév bájtsorrendje.

use std::collections::HashSet;

use pr_scan::Valtozasok;

use super::*;
use crate::felulet::racs_felulet::FeluletiEsemeny;
use crate::felulet::racs_tesztek::Proba;

const BETUS: [&str; 5] = ["a_uj.jpg", "B_uj.jpg", "c_uj.jpg", "Z_uj.jpg", "á_uj.jpg"];
const HELYES_INI: &str =
    "[a_uj.jpg]\npriority=1.0\n[c_uj.jpg]\npriority=2.0\n[B_uj.jpg]\npriority=3.0\n";

/// Valódi mappa a rácsban: a képeket a bejárás adja, ahogy induláskor.
pub(super) fn valodi_racs(
    nev: &str,
    kepek: &[&str],
    ini: Option<&str>,
) -> Result<(Proba, PathBuf), String> {
    let mappa = ideiglenes_mappa(nev)?;
    for kep in kepek {
        std::fs::write(mappa.join(kep), b"x").map_err(|h| h.to_string())?;
    }
    if let Some(ini) = ini {
        std::fs::write(mappa.join(".picasa.ini"), ini).map_err(|h| h.to_string())?;
    }
    let mut proba = Proba::uj(680)?;
    proba.kezelo.konyvtarat_cserel(
        &proba.app,
        &Valtozasok::default(),
        pr_scan::fa_beolvas(&mappa),
        None,
    );
    Ok((proba, mappa))
}

/// A parancs útja a felületen: ini-írás a mappa képeiből, majd a kész esemény.
pub(super) fn rendezz(proba: &mut Proba, mappa: &Path, mod_ertek: &str) -> Result<(), String> {
    let sorok: Vec<IndexeltAdat> = proba
        .kezelo
        .allapot
        .borrow()
        .fotok
        .iter()
        .map(|foto| IndexeltAdat {
            ut: foto.ut.clone(),
            felveteli_datum: None,
            befagyasztott_ido_ns: foto.mtime_ns,
            atlagos_szin: None,
            meret: foto.meret,
            mtime_ns: foto.mtime_ns,
        })
        .collect();
    assert!(rendezes_es_iras(mappa, mod_ertek, &sorok)?);
    rendezes_kesz(&mut proba.kezelo, &proba.app, ini_sorrendben(mappa, &sorok));
    Ok(())
}

/// Keresés, amely a mappa minden képét megtalálja.
fn keress_mindent(proba: &mut Proba) {
    let utak: HashSet<PathBuf> = proba
        .kezelo
        .allapot
        .borrow()
        .fotok
        .iter()
        .map(|foto| foto.ut.clone())
        .collect();
    proba.kezelo.keresesi_valasz(&proba.app, 0, Ok(Some(utak)));
}

fn kereses_vege(proba: &mut Proba) {
    proba.kezelo.keresesi_valasz(&proba.app, 0, Ok(None));
}

fn id_neve(proba: &Proba, id: usize) -> String {
    let allapot = proba.kezelo.allapot.borrow();
    let nev = allapot.fotok.get(id).and_then(|foto| foto.ut.file_name());
    nev.map(|nev| nev.to_string_lossy().into_owned())
        .unwrap_or_default()
}

fn kijelolt_nevek(proba: &Proba) -> Vec<String> {
    let kijelolt = proba.kezelo.kijeloles.kijelolt();
    kijelolt.iter().map(|&id| id_neve(proba, id)).collect()
}

fn id(proba: &Proba, mappa: &Path, nev: &str) -> Result<usize, String> {
    let allapot = proba.kezelo.allapot.borrow();
    allapot
        .foto_id_ut(&mappa.join(nev))
        .ok_or_else(|| format!("nincs a rácsban: {nev}"))
}

fn kattint(proba: &mut Proba, id: usize, shift: bool) -> Result<(), String> {
    e(proba
        .kezelo
        .felulet_ki
        .send(FeluletiEsemeny::KepKattintas(id, false, shift)))?;
    proba.kezelo.feluleti_esemenyek(&proba.app);
    Ok(())
}

#[test]
fn a_kereses_a_fajlnev_bajtsorrendjet_mutatja_rendezes_utan_is() -> Result<(), String> {
    let (mut proba, mappa) = valodi_racs("kereses", &BETUS, Some(HELYES_INI))?;
    let mappanezet = ["a_uj.jpg", "c_uj.jpg", "B_uj.jpg", "Z_uj.jpg", "á_uj.jpg"];
    assert_eq!(racs_nevek(&proba), mappanezet);
    let talalati = ["B_uj.jpg", "Z_uj.jpg", "a_uj.jpg", "c_uj.jpg", "á_uj.jpg"];
    keress_mindent(&mut proba);
    assert_eq!(racs_nevek(&proba), talalati, "a priority= nem számít");
    rendezz(&mut proba, &mappa, "reverse")?;
    assert_eq!(racs_nevek(&proba), talalati, "a rendezés nem rendezi át");
    kereses_vege(&mut proba);
    assert_eq!(
        racs_nevek(&proba),
        ["á_uj.jpg", "Z_uj.jpg", "B_uj.jpg", "c_uj.jpg", "a_uj.jpg"]
    );
    Ok(())
}

#[test]
fn keresesben_a_kijeloles_a_latott_sorrendet_koveti() -> Result<(), String> {
    let kepek = ["a_uj.jpg", "B_uj.jpg", "c_uj.jpg"];
    let (mut proba, mappa) = valodi_racs("kijeloles", &kepek, Some(HELYES_INI))?;
    keress_mindent(&mut proba);
    assert_eq!(racs_nevek(&proba), ["B_uj.jpg", "a_uj.jpg", "c_uj.jpg"]);
    let (b, a) = (
        id(&proba, &mappa, "B_uj.jpg")?,
        id(&proba, &mappa, "a_uj.jpg")?,
    );
    kattint(&mut proba, b, false)?;
    kattint(&mut proba, a, true)?;
    assert_eq!(kijelolt_nevek(&proba), ["B_uj.jpg", "a_uj.jpg"]);
    let huzott: Vec<PathBuf> = proba.kezelo.huzott_utak(a);
    assert_eq!(huzott, [mappa.join("B_uj.jpg"), mappa.join("a_uj.jpg")]);
    proba.app.invoke_minden_kijeloles();
    proba.kezelo.feluleti_esemenyek(&proba.app);
    assert_eq!(kijelolt_nevek(&proba), ["B_uj.jpg", "a_uj.jpg", "c_uj.jpg"]);
    let kurzor = proba.kezelo.kijeloles.kurzor().ok_or("nincs kurzor")?;
    assert_eq!(id_neve(&proba, kurzor), "B_uj.jpg");
    Ok(())
}

#[test]
fn keresesben_torles_utan_a_latott_sorrend_kovetkezo_kepe_jon() -> Result<(), String> {
    let kepek = ["a_uj.jpg", "B_uj.jpg", "c_uj.jpg"];
    let (mut proba, mappa) = valodi_racs("torles", &kepek, Some(HELYES_INI))?;
    keress_mindent(&mut proba);
    let b = id(&proba, &mappa, "B_uj.jpg")?;
    kattint(&mut proba, b, false)?;
    proba
        .kezelo
        .torles_kesz(&proba.app, &[mappa.join("B_uj.jpg")]);
    assert_eq!(racs_nevek(&proba), ["a_uj.jpg", "c_uj.jpg"]);
    assert_eq!(kijelolt_nevek(&proba), ["a_uj.jpg"]);
    Ok(())
}
