//! A mappasorok ini-ből eredő szabályai. Az elvárt értékek a PicasaPy (f344ecf32) valódi
//! `sync_tree` és `sorted_folder_rows` kimenetéből származnak.

use std::fs;
use std::path::Path;

use pr_index::{mappa_rendezes::MappaRendezesiSor, Index};
use pr_scan::{fa_beolvas, fa_beolvas_kikapcsolt_csoportokkal, fajltipusok::Csoport};

mod mappa_segedek;

use mappa_segedek::{ido_beallit, TesztMappa};

type SorAdat<'a> = (&'a str, u64, Option<&'a str>, u64, i128);

fn fajl(mappa: &Path, nev: &str, bajtok: &[u8], mtime_ns: i128) -> Result<(), String> {
    fs::create_dir_all(mappa).map_err(|hiba| hiba.to_string())?;
    let ut = mappa.join(nev);
    fs::write(&ut, bajtok).map_err(|hiba| hiba.to_string())?;
    ido_beallit(&ut, mtime_ns)
}

fn ini(mappa: &Path, nev: &str, tartalom: &str) -> Result<(), String> {
    fs::create_dir_all(mappa).map_err(|hiba| hiba.to_string())?;
    fs::write(mappa.join(nev), tartalom).map_err(|hiba| hiba.to_string())
}

fn sorok(index: &Index, rejtettekkel: bool) -> Result<Vec<MappaRendezesiSor>, String> {
    index
        .mappa_rendezesi_sorok(rejtettekkel)
        .map_err(|hiba| hiba.to_string())
}

fn nevek(index: &Index, rejtettekkel: bool) -> Result<Vec<String>, String> {
    Ok(sorok(index, rejtettekkel)?
        .into_iter()
        .map(|sor| sor.nev)
        .collect())
}

fn sor_adatok(sorok: &[MappaRendezesiSor]) -> Vec<SorAdat<'_>> {
    sorok
        .iter()
        .map(|sor| {
            (
                sor.nev.as_str(),
                sor.kep_db,
                sor.datum.as_deref(),
                sor.osszmeret,
                sor.utolso_valtozas,
            )
        })
        .collect()
}

#[test]
fn mappa_rejtettsege_az_ini_besorolasabol_jon() -> Result<(), String> {
    let gy = TesztMappa::uj("rejtett-ini")?;
    let konyvtar = gy.join("konyvtar");
    let esetek = [
        (
            "a-sima",
            ".picasa.ini",
            "[Picasa]\nP2category=Hidden Folders\n",
        ),
        (
            "b-kisbetu",
            ".picasa.ini",
            "[picasa]\np2category=hidden folders\n",
        ),
        (
            "c-szokoz",
            ".picasa.ini",
            "[Picasa]\nP2category=   HIDDEN FOLDERS   \n",
        ),
        (
            "d-regi-kulcs",
            ".picasa.ini",
            "[Picasa]\ncategory=Hidden Folders\n",
        ),
        (
            "e-p2-elsobbseg",
            ".picasa.ini",
            "[Picasa]\nP2category=Folders on Disk\ncategory=Hidden Folders\n",
        ),
        (
            "f-ures-p2",
            ".picasa.ini",
            "[Picasa]\nP2category=\ncategory=Hidden Folders\n",
        ),
        (
            "g-regi-fajl",
            "Picasa.ini",
            "[Picasa]\nP2category=Hidden Folders\n",
        ),
        (
            "h-egyesszam",
            ".picasa.ini",
            "[Picasa]\nP2category=Hidden Folder\n",
        ),
        (
            "i-hosszu-s",
            ".picasa.ini",
            "[Picasa]\nP2category=Hidden Folder\u{17f}\n",
        ),
        (
            "j-mas-szakasz",
            ".picasa.ini",
            "[kep.jpg]\nP2category=Hidden Folders\n",
        ),
        (
            "k-mindketto",
            ".picasa.ini",
            "[Picasa]\nP2category=Folders on Disk\n",
        ),
        (
            "k-mindketto",
            "Picasa.ini",
            "[Picasa]\nP2category=Hidden Folders\n",
        ),
    ];
    for (mappa, ininev, tartalom) in esetek {
        let mappa = konyvtar.join(mappa);
        fajl(&mappa, "kep.jpg", b"kep", 1_700_000_000_000_000_000)?;
        ini(&mappa, ininev, tartalom)?;
    }
    let mut index = Index::megnyit(&gy.join("index.sqlite")).map_err(|hiba| hiba.to_string())?;
    index
        .frissit(&fa_beolvas(&konyvtar))
        .map_err(|hiba| hiba.to_string())?;

    assert_eq!(
        nevek(&index, false)?,
        [
            "e-p2-elsobbseg",
            "h-egyesszam",
            "j-mas-szakasz",
            "k-mindketto"
        ]
    );
    assert_eq!(nevek(&index, true)?.len(), 11);

    // jelölés visszavonása, törölt ini, kategória nélküli ini
    ini(
        &konyvtar.join("a-sima"),
        ".picasa.ini",
        "[Picasa]\nP2category=Folders on Disk\n",
    )?;
    fs::remove_file(konyvtar.join("b-kisbetu/.picasa.ini")).map_err(|hiba| hiba.to_string())?;
    ini(&konyvtar.join("d-regi-kulcs"), ".picasa.ini", "[Picasa]\n")?;
    index
        .frissit(&fa_beolvas(&konyvtar))
        .map_err(|hiba| hiba.to_string())?;

    // a törölt ini mappája rejtett marad: olvasható ini nélkül a korábbi állapot él
    assert_eq!(
        nevek(&index, false)?,
        [
            "a-sima",
            "d-regi-kulcs",
            "e-p2-elsobbseg",
            "h-egyesszam",
            "j-mas-szakasz",
            "k-mindketto"
        ]
    );

    // az újraépített index az ini-kből dolgozik
    let mut uj_index = index.ujraepit().map_err(|hiba| hiba.to_string())?;
    uj_index
        .frissit(&fa_beolvas(&konyvtar))
        .map_err(|hiba| hiba.to_string())?;
    assert_eq!(
        nevek(&uj_index, false)?,
        [
            "a-sima",
            "b-kisbetu",
            "d-regi-kulcs",
            "e-p2-elsobbseg",
            "h-egyesszam",
            "j-mas-szakasz",
            "k-mindketto"
        ]
    );
    Ok(())
}

#[test]
fn a_rendezesi_sor_indulaskor_atveszi_a_p2category_es_a_regi_category_erteket(
) -> Result<(), String> {
    let gy = TesztMappa::uj("gyujtemeny-besorolas")?;
    let konyvtar = gy.join("konyvtar");
    let modern = konyvtar.join("modern");
    let regi = konyvtar.join("regi");
    fajl(&modern, "kep.jpg", b"kep", 1_700_000_000_000_000_000)?;
    fajl(&regi, "kep.jpg", b"kep", 1_700_000_000_000_000_001)?;
    ini(&modern, ".picasa.ini", "[Picasa]\nP2category=Nyári képek\n")?;
    ini(&regi, ".picasa.ini", "[Picasa]\ncategory=Régi gyűjtemény\n")?;

    let mut index = Index::megnyit(&gy.join("index.sqlite")).map_err(|hiba| hiba.to_string())?;
    index
        .frissit(&fa_beolvas(&konyvtar))
        .map_err(|hiba| hiba.to_string())?;
    let sorok = sorok(&index, false)?;

    assert_eq!(sorok[0].kategoria.as_deref(), Some("Nyári képek"));
    assert_eq!(sorok[1].kategoria.as_deref(), Some("Régi gyűjtemény"));
    Ok(())
}

#[test]
fn ini_nelkuli_nulla_kepes_mappa_latszik_az_inis_kimarad() -> Result<(), String> {
    let gy = TesztMappa::uj("nulla-kep")?;
    let konyvtar = gy.join("konyvtar");
    fajl(
        &konyvtar.join("csak-video"),
        "film.mp4",
        b"x",
        1_700_000_001_000_000_000,
    )?;
    for (mappa, ininev) in [
        ("csak-video-ini", ".picasa.ini"),
        ("csak-video-regi-ini", "Picasa.ini"),
    ] {
        let mappa = konyvtar.join(mappa);
        fajl(&mappa, "film.mp4", b"x", 1_700_000_002_000_000_000)?;
        ini(&mappa, ininev, "[Picasa]\n")?;
    }
    let regi = konyvtar.join("regi-ini");
    fajl(&regi, "lathato.jpg", b"xx", 1_700_000_004_000_000_000)?;
    fajl(&regi, "rejtett.jpg", b"xxx", 1_700_000_005_000_000_000)?;
    ini(
        &regi,
        "Picasa.ini",
        "[Picasa]\ndate=2019-05-05\n\n[rejtett.jpg]\nhidden=yes\n",
    )?;
    let bejaras = fa_beolvas_kikapcsolt_csoportokkal(&konyvtar, &[Csoport::Filmek]);
    assert_eq!(
        bejaras
            .iter()
            .map(|mappa| (mappa.nev.as_str(), mappa.fotok.len()))
            .collect::<Vec<_>>(),
        [
            ("csak-video", 0),
            ("csak-video-ini", 0),
            ("csak-video-regi-ini", 0),
            ("regi-ini", 2)
        ]
    );
    let mut index = Index::megnyit(&gy.join("index.sqlite")).map_err(|hiba| hiba.to_string())?;
    index.frissit(&bejaras).map_err(|hiba| hiba.to_string())?;

    assert_eq!(
        sor_adatok(&sorok(&index, false)?),
        [
            ("csak-video", 0, None, 0, 0),
            (
                "regi-ini",
                1,
                Some("2019-05-05"),
                5,
                1_700_000_005_000_000_000
            ),
        ]
    );
    assert_eq!(
        sor_adatok(&sorok(&index, true)?),
        [
            ("csak-video", 0, None, 0, 0),
            (
                "regi-ini",
                2,
                Some("2019-05-05"),
                5,
                1_700_000_005_000_000_000
            ),
        ]
    );
    Ok(())
}

#[test]
fn ekezetes_nevek_sorrendje_a_szoveges_utvonal_sorrend() -> Result<(), String> {
    let gy = TesztMappa::uj("ekezetes-sorrend")?;
    let konyvtar = gy.join("konyvtar");
    for nev in ["Za", "Őszi", "Pa"] {
        fajl(
            &konyvtar.join(nev),
            "kep.jpg",
            b"kep",
            1_700_000_000_000_000_000,
        )?;
    }
    let mut index = Index::megnyit(&gy.join("index.sqlite")).map_err(|hiba| hiba.to_string())?;
    index
        .frissit(&fa_beolvas(&konyvtar))
        .map_err(|hiba| hiba.to_string())?;

    assert_eq!(nevek(&index, false)?, ["Pa", "Za", "Őszi"]);
    Ok(())
}
