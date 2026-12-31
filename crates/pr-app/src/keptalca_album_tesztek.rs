//! Az „Albumhoz adás”, az új album és a csillag ini-írása (#967) a PicasaPy kulcssorrendjével.

use std::path::{Path, PathBuf};

use super::*;
use crate::megnyitas_ezzel_felulet::probamappa::Probamappa;

fn mappa_inivel(gyoker: &Path, nev: &str, ini: &str) -> Result<PathBuf, String> {
    let mappa = gyoker.join(nev);
    std::fs::create_dir_all(&mappa).map_err(|hiba| hiba.to_string())?;
    if !ini.is_empty() {
        std::fs::write(mappa.join(".picasa.ini"), ini).map_err(|hiba| hiba.to_string())?;
    }
    Ok(mappa)
}

fn ini(mappa: &Path) -> String {
    std::fs::read_to_string(mappa.join(".picasa.ini"))
        .unwrap_or_default()
        .replace("\r\n", "\n")
}

fn def(nev: &str) -> AlbumDef {
    AlbumDef {
        nev: nev.to_owned(),
        datum: "2026-01-02".to_owned(),
        hely: String::new(),
        leiras: "leírás".to_owned(),
        zene: None,
    }
}

#[test]
fn az_uj_album_definicioja_es_a_tagsag_a_meglevo_tartalom_megtartasaval_irodik(
) -> Result<(), String> {
    let tar = Probamappa::uj("967-album")?;
    let mappa = mappa_inivel(
        tar.ut(),
        "a",
        "[1.jpg]\nalbums=regi\nalbumorder=uj:2,regi:1\nstar=yes\n",
    )?;
    let utak = [mappa.join("1.jpg"), mappa.join("2.jpg")];
    tagokat_ir(&utak, "uj", &Definicio::Uj(def("Nyár")))?;
    let elso = ini(&mappa);
    assert!(
        elso.contains("[.album:uj]\nname=Nyár\ntoken=uj\ndescription=leírás\ndate=2026-01-02\n"),
        "{elso}"
    );
    assert!(elso.contains("albums=regi,uj"), "{elso}");
    assert!(elso.contains("albumorder=regi:1"), "{elso}");
    assert!(elso.contains("star=yes"), "{elso}");
    assert!(elso.contains("[2.jpg]\nalbums=uj"), "{elso}");
    tagokat_ir(&utak, "uj", &Definicio::Uj(def("Nyár")))?;
    assert_eq!(ini(&mappa), elso, "a második hozzáadás módosított");
    Ok(())
}

/// A többsoros leírás nem nyithat új szakaszt az ini-ben: visszaolvasva a leírás és a mögé írt
/// zene is az albumé marad, új és meglévő albumnál is (#1038).
#[test]
fn az_album_1038_tobbsoros_leirasa_nem_rontja_el_az_ini_t() -> Result<(), String> {
    let tar = Probamappa::uj("1038-tobbsoros")?;
    let mappa = mappa_inivel(tar.ut(), "kepek", "")?;
    let mut definicio = def("Nyár");
    definicio.leiras = "Első sor\r\n[rossz]\nharmadik".to_owned();
    tagokat_ir(
        &[mappa.join("egy.jpg")],
        "tok",
        &Definicio::Uj(definicio.clone()),
    )?;
    let uj = IniDocument::parse(ini(&mappa).as_bytes()).map_err(|hiba| hiba.to_string())?;
    let szakasz = uj.section(".album:tok").ok_or("nincs album")?;
    assert_eq!(
        szakasz.get("description"),
        Some("Első sor [rossz] harmadik")
    );
    assert!(uj.section("rossz").is_none(), "hamis szakasz keletkezett");

    definicio.zene = Some((true, "/zene/uj.mp3".to_owned()));
    let mentett = album_mezok(&uj, "tok", &definicio)
        .and_then(|dok| dok.serialize())
        .map_err(|hiba| hiba.to_string())?;
    let mentett = IniDocument::parse(&mentett).map_err(|hiba| hiba.to_string())?;
    let szakasz = mentett.section(".album:tok").ok_or("nincs album")?;
    assert_eq!(
        szakasz.get("description"),
        Some("Első sor [rossz] harmadik")
    );
    assert_eq!(szakasz.get("music"), Some("/zene/uj.mp3"));
    assert_eq!(szakasz.get("usemusic"), Some("1"));
    assert!(mentett.section("rossz").is_none());
    Ok(())
}

#[test]
fn a_masik_mappaban_ismert_mezok_potoljak_a_hianyzo_definiciot() -> Result<(), String> {
    let tar = Probamappa::uj("967-ismert")?;
    let regi = mappa_inivel(tar.ut(), "regi", "[.album:t]\nname=Régi\ntoken=t\n")?;
    let uj = mappa_inivel(tar.ut(), "uj", "")?;
    let nevezett = mappa_inivel(tar.ut(), "nevezett", "[.album:t]\nname=Más\ntoken=t\n")?;
    let utak = [uj.join("1.jpg"), nevezett.join("2.jpg")];
    albumhoz_ad(&utak, "t", None, std::slice::from_ref(&regi))?;
    assert!(
        ini(&uj).contains("[.album:t]\nname=Régi\ntoken=t\n"),
        "{}",
        ini(&uj)
    );
    assert!(ini(&nevezett).contains("name=Más"), "{}", ini(&nevezett));
    assert!(!ini(&nevezett).contains("name=Régi"));
    Ok(())
}

#[test]
fn a_fuggo_ures_album_definiciot_kap_es_az_indexbol_torlodik() -> Result<(), String> {
    let tar = Probamappa::uj("967-fuggo")?;
    let mappa = mappa_inivel(tar.ut(), "a", "")?;
    let index_ut = tar.ut().join("index.db");
    let hiba = |hiba: pr_index::Hiba| hiba.to_string();
    let mut index = pr_index::Index::megnyit(&index_ut).map_err(hiba)?;
    let indexelt = pr_scan::Mappa {
        ut: mappa.clone(),
        nev: "a".to_owned(),
        fotok: Vec::new(),
    };
    index
        .frissit(std::slice::from_ref(&indexelt))
        .map_err(hiba)?;
    let mentett = index
        .ures_albumot_ment(&pr_index::IndexUresAlbum {
            token: "f".to_owned(),
            mappa: mappa.clone(),
            nev: Some("Üres".to_owned()),
            datum: "2026-03-04".to_owned(),
            hely: "Itt".to_owned(),
            leiras: String::new(),
            zene_be: false,
            zene: String::new(),
        })
        .map_err(hiba)?;
    assert!(mentett, "a próba albuma nem került az indexbe");
    drop(index);
    albumhoz_ad(&[mappa.join("1.jpg")], "f", Some(&index_ut), &[])?;
    let szoveg = ini(&mappa);
    for resz in [
        "[.album:f]",
        "name=Üres",
        "location=Itt",
        "date=2026-03-04",
        "albums=f",
    ] {
        assert!(szoveg.contains(resz), "{resz}: {szoveg}");
    }
    let maradt = pr_index::Index::megnyit(&index_ut)
        .map_err(hiba)?
        .ures_albumok()
        .map_err(hiba)?;
    assert!(maradt.is_empty(), "{maradt:?}");
    Ok(())
}

#[test]
fn a_csillag_beirodik_es_levetelkor_a_kulcs_tunik_el() -> Result<(), String> {
    let tar = Probamappa::uj("967-csillag")?;
    let mappa = mappa_inivel(tar.ut(), "a", "[1.jpg]\nalbums=x\n")?;
    let ut = mappa.join("1.jpg");
    csillagot_ir(&[(ut.clone(), true)])?;
    assert!(ini(&mappa).contains("star=yes"), "{}", ini(&mappa));
    csillagot_ir(&[(ut, false)])?;
    let szoveg = ini(&mappa);
    assert!(!szoveg.contains("star"), "{szoveg}");
    assert!(szoveg.contains("albums=x"), "{szoveg}");
    Ok(())
}
