use std::fs;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};

use crate::folder_category::{
    clear_folder_category, is_custom_collection_category, read_folder_category,
    set_folder_category, with_folder_category, without_folder_category, FOLDERS_ON_DISK_CATEGORY,
};
use crate::IniDocument;

static SZAMLALO: AtomicU64 = AtomicU64::new(0);

struct ProbaMappa(PathBuf);

impl ProbaMappa {
    fn uj() -> Result<Self, String> {
        let szamlalo = SZAMLALO.fetch_add(1, Ordering::Relaxed);
        let gyoker = Path::new(env!("CARGO_MANIFEST_DIR"))
            .ancestors()
            .nth(2)
            .ok_or_else(|| "nem található a munkafa gyökere".to_owned())?
            .join(".tmp")
            .join(format!("pr-ini-904-{}-{szamlalo}", std::process::id()));
        if gyoker.exists() {
            fs::remove_dir_all(&gyoker).map_err(|hiba| hiba.to_string())?;
        }
        fs::create_dir_all(&gyoker).map_err(|hiba| hiba.to_string())?;
        Ok(Self(gyoker))
    }
}

impl Drop for ProbaMappa {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

#[test]
fn gyujtemeny_besorolas_904_az_ini_kulcsbol_olvashato_es_frissitheto() -> Result<(), String> {
    let eredeti = b"; fejl\xc3\xa9c\r\n[Picasa]\r\nname=Ny\xc3\xa1r\r\ncategory=Regi\r\nmasik=ertek\r\n[a.jpg]\r\nstar=yes\r\n";
    let dokumentum = IniDocument::parse(eredeti).map_err(|hiba| hiba.to_string())?;
    assert_eq!(read_folder_category(&dokumentum).as_deref(), Some("Regi"));

    let frissitett = with_folder_category(&dokumentum, "Családi")
        .and_then(|dokumentum| dokumentum.serialize())
        .map_err(|hiba| hiba.to_string())?;
    let frissitett_dokumentum = IniDocument::parse(&frissitett).map_err(|hiba| hiba.to_string())?;
    assert_eq!(
        read_folder_category(&frissitett_dokumentum).as_deref(),
        Some("Családi")
    );
    assert!(frissitett.starts_with(
        b"; fejl\xc3\xa9c\r\n[Picasa]\r\nname=Ny\xc3\xa1r\r\ncategory=Regi\r\nmasik=ertek\r\n"
    ));
    assert!(frissitett.ends_with(b"[a.jpg]\r\nstar=yes\r\n"));

    let torolt = without_folder_category(&frissitett_dokumentum)
        .and_then(|dokumentum| dokumentum.serialize())
        .map_err(|hiba| hiba.to_string())?;
    assert!(!String::from_utf8_lossy(&torolt).contains("P2category="));
    assert!(!String::from_utf8_lossy(&torolt).contains("category="));
    assert!(String::from_utf8_lossy(&torolt).contains("masik=ertek"));
    Ok(())
}

#[test]
fn gyujtemeny_besorolas_904_a_beepitett_kategoriak_nem_sajatak() {
    for kategoria in [
        FOLDERS_ON_DISK_CATEGORY,
        "Projects (internal)",
        "Other Stuff",
        "Exported Pictures",
        "Web Albums",
        "Hidden Folders",
        "Downloaded Albums~user",
    ] {
        assert!(
            !is_custom_collection_category(Some(kategoria)),
            "{kategoria}"
        );
    }
    assert!(is_custom_collection_category(Some("Családi képek")));
    assert!(!is_custom_collection_category(Some("  ")));
}

#[test]
fn gyujtemeny_besorolas_904_a_fajliras_hiba_eseten_hibat_ad() -> Result<(), String> {
    let proba = ProbaMappa::uj()?;
    // a célútvonalon mappa áll: a megírt átmeneti fájlt nem lehet a helyére tenni
    fs::create_dir(proba.0.join(".picasa.ini")).map_err(|hiba| hiba.to_string())?;

    assert!(set_folder_category(&proba.0, "Kedvencek").is_err());

    let maradek: Vec<_> = fs::read_dir(&proba.0)
        .map_err(|hiba| hiba.to_string())?
        .filter_map(Result::ok)
        .map(|bejegyzes| bejegyzes.file_name())
        .collect();
    assert_eq!(maradek, [".picasa.ini"], "átmeneti fájl maradt");
    Ok(())
}

#[test]
fn gyujtemeny_besorolas_904_a_meglevo_ini_tartalma_megmarad() -> Result<(), String> {
    let proba = ProbaMappa::uj()?;
    fs::write(
        proba.0.join(".picasa.ini"),
        b"[Picasa]\r\nname=Ny\xc3\xa1r\r\n",
    )
    .map_err(|hiba| hiba.to_string())?;
    set_folder_category(&proba.0, "Kedvencek").map_err(|hiba| hiba.to_string())?;
    let mentett = fs::read(proba.0.join(".picasa.ini")).map_err(|hiba| hiba.to_string())?;
    assert_eq!(
        mentett,
        b"[Picasa]\r\nname=Ny\xc3\xa1r\r\nP2category=Kedvencek\r\n"
    );
    Ok(())
}

#[test]
fn gyujtemeny_besorolas_904_a_torles_nem_hoz_letre_ures_init() -> Result<(), String> {
    let proba = ProbaMappa::uj()?;

    clear_folder_category(&proba.0).map_err(|hiba| hiba.to_string())?;

    assert!(!proba.0.join(".picasa.ini").exists());
    Ok(())
}

#[test]
fn gyujtemeny_besorolas_904_a_torles_a_regi_ini_besorolasat_is_felulirja() -> Result<(), String> {
    let proba = ProbaMappa::uj()?;
    fs::write(proba.0.join("Picasa.ini"), b"[Picasa]\r\ncategory=Regi\r\n")
        .map_err(|hiba| hiba.to_string())?;

    clear_folder_category(&proba.0).map_err(|hiba| hiba.to_string())?;

    // az új fájl kell, különben a régi fájl besorolása tovább érvényesülne
    let uj = fs::read(proba.0.join(".picasa.ini")).map_err(|hiba| hiba.to_string())?;
    let dokumentum = IniDocument::parse(&uj).map_err(|hiba| hiba.to_string())?;
    assert_eq!(read_folder_category(&dokumentum), None);
    Ok(())
}
