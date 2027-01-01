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

/// A tulajdonságok írása (PicasaPy #3173): az üres mező törli a kulcsot, az
/// üres név a meglévőt hagyja, a zene jelölője és fájlja oda-vissza jár, a
/// tagság nem változik, nem létező album nem keletkezik.
#[test]
fn az_album_mezok_971_a_picasapy_szerint_irodnak() -> Result<(), String> {
    let hiba = |hiba: IniError| hiba.to_string();
    let dok = IniDocument::parse(
        "[.album:tok]\nname=Régi név\ntoken=tok\ndate=2026-01-01\nlocation=Balaton\ndescription=Régi leírás\n[kep.jpg]\nalbums=tok\ncaption=maradjon\n".as_bytes(),
    )
    .map_err(hiba)?;
    let mut def = AlbumDef {
        nev: "   ".to_owned(),
        datum: "2026-07-14".to_owned(),
        hely: String::new(),
        leiras: "A nagy nyári kör".to_owned(),
        zene: Some((true, "/zenek/tavasz.mp3".to_owned())),
    };
    let mentett = album_mezok(&dok, "tok", &def).map_err(hiba)?;
    let szoveg =
        String::from_utf8(mentett.serialize().map_err(hiba)?).map_err(|hiba| hiba.to_string())?;
    for resz in [
        "name=Régi név",
        "date=2026-07-14",
        "description=A nagy nyári kör",
        "usemusic=1",
        "music=/zenek/tavasz.mp3",
        "albums=tok",
        "caption=maradjon",
    ] {
        assert!(szoveg.contains(resz), "{resz}: {szoveg}");
    }
    assert!(!szoveg.contains("location="), "{szoveg}");
    let album = albums(&mentett)
        .find(|album| album.token == "tok")
        .ok_or("nincs album")?;
    assert!(album.use_music);
    assert_eq!(album.music_file, "/zenek/tavasz.mp3");
    assert_eq!(album.location, None);

    def.zene = Some((false, String::new()));
    let zene_nelkul = album_mezok(&mentett, "tok", &def).map_err(hiba)?;
    let szoveg = String::from_utf8(zene_nelkul.serialize().map_err(hiba)?)
        .map_err(|hiba| hiba.to_string())?;
    assert!(!szoveg.contains("usemusic="), "{szoveg}");
    assert!(!szoveg.contains("music="), "{szoveg}");

    let ures = IniDocument::parse(b"").map_err(hiba)?;
    let valtozatlan = album_mezok(&ures, "nincs-ilyen", &def).map_err(hiba)?;
    assert_eq!(albums(&valtozatlan).count(), 0);
    assert!(valtozatlan.section(".album:nincs-ilyen").is_none());
    Ok(())
}

/// A csak az indexben élő üres album törlése (PicasaPy #6281): a rekord
/// eltűnik és újraolvasás után sem jön vissza, ini nem keletkezik.
#[test]
fn a_csak_indexben_elo_ures_album_torlese_971() -> Result<(), String> {
    let tar = Probamappa::uj("971-ures-torles")?;
    let mappa = mappa_inivel(tar.ut(), "varos", "")?;
    let index_ut = tar.ut().join("index.db");
    let hiba = |hiba: pr_index::Hiba| hiba.to_string();
    let mut index = pr_index::Index::megnyit(&index_ut).map_err(hiba)?;
    index
        .frissit(&[pr_scan::Mappa {
            ut: mappa.clone(),
            nev: "varos".to_owned(),
            fotok: Vec::new(),
        }])
        .map_err(hiba)?;
    let mentett = index
        .ures_albumot_ment(&pr_index::IndexUresAlbum {
            token: "ures1".to_owned(),
            mappa: mappa.clone(),
            nev: Some("Budapest".to_owned()),
            datum: "2026-10-25".to_owned(),
            hely: "Balaton".to_owned(),
            leiras: "Üres album".to_owned(),
            zene_be: false,
            zene: String::new(),
        })
        .map_err(hiba)?;
    assert!(mentett, "az üres album nem került az indexbe");
    drop(index);

    let atirt = albumot_torol("ures1", &[], Some(&index_ut))?;
    assert!(atirt.is_empty(), "{atirt:?}");
    assert!(!mappa.join(".picasa.ini").exists());
    let maradt = pr_index::Index::megnyit(&index_ut)
        .map_err(hiba)?
        .ures_albumok()
        .map_err(hiba)?;
    assert!(maradt.is_empty(), "{maradt:?}");
    Ok(())
}
