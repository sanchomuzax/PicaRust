//! Az importálás háttérszálának próbái az ellenőri lelet hiányzó ágaira (#629): a dátum szerinti
//! és a mai almappa, a kijelölt fájlok beolvasása és a 0 bájtos fájl másodpéldánya.

use std::collections::HashMap;
use std::fs;
use std::path::{Path, PathBuf};

use super::tesztek::{datumos_jpeg, futtat, idot_allit, ir, kerelem, nevek, Eredmeny, Mappa};
use super::*;

fn datumos_tetel(ut: &Path, datum_mappa: &str) -> ImportMasolando {
    ImportMasolando {
        forras: ut.to_path_buf(),
        datum_mappa: datum_mappa.to_owned(),
        forgatas: 0,
        csillagos: false,
    }
}

/// A "Készítés dátuma" elnevezésnél minden kép a saját dátumának mappájába kerül, a kézi
/// mappanév nem jön létre (PicasaPy `_destination_for`).
#[test]
fn datum_szerinti_elnevezesnel_minden_kep_a_sajat_datumanak_mappajaba_kerul() -> Eredmeny {
    let m = Mappa::uj("datum-almappa")?;
    let forras = m.0.join("forras");
    for nev in ["a.jpg", "b.jpg", "c.jpg"] {
        ir(&forras.join(nev), nev.as_bytes())?;
    }
    let mut keres = kerelem(
        &m.0,
        MasolasUtan::Marad,
        vec![
            datumos_tetel(&forras.join("a.jpg"), "2020-01-02"),
            datumos_tetel(&forras.join("b.jpg"), "2021-05-06"),
            datumos_tetel(&forras.join("c.jpg"), "2020-01-02"),
        ],
        Vec::new(),
    );
    keres.elnevezes = Elnevezes::Datum;

    let (masolt, hibas, reszletek) = futtat(&keres)?;

    assert_eq!((masolt, hibas), (3, 0), "{reszletek:?}");
    let cel = m.0.join("cel");
    assert_eq!(nevek(&cel), ["2020-01-02", "2021-05-06"]);
    assert_eq!(nevek(&cel.join("2020-01-02")), ["a.jpg", "c.jpg"]);
    assert_eq!(nevek(&cel.join("2021-05-06")), ["b.jpg"]);
    Ok(())
}

/// A mai dátum elnevezésnél minden kép a mai dátum mappájába kerül, a saját dátumától függetlenül.
#[test]
fn a_mai_datum_elnevezesnel_minden_kep_a_mai_datum_mappajaba_kerul() -> Eredmeny {
    let m = Mappa::uj("mai-almappa")?;
    let forras = m.0.join("forras");
    ir(&forras.join("a.jpg"), b"a")?;
    ir(&forras.join("b.jpg"), b"b")?;
    let mut keres = kerelem(
        &m.0,
        MasolasUtan::Marad,
        vec![
            datumos_tetel(&forras.join("a.jpg"), "2020-01-02"),
            datumos_tetel(&forras.join("b.jpg"), "2021-05-06"),
        ],
        Vec::new(),
    );
    keres.elnevezes = Elnevezes::Ma;

    let (masolt, hibas, reszletek) = futtat(&keres)?;

    assert_eq!((masolt, hibas), (2, 0), "{reszletek:?}");
    let cel = m.0.join("cel");
    assert_eq!(nevek(&cel), [keres.mai_datum.clone()]);
    assert_eq!(nevek(&cel.join(&keres.mai_datum)), ["a.jpg", "b.jpg"]);
    Ok(())
}

/// A beolvasás a kép készítési idejéből, annak híján a módosítási idejéből ad dátummappát, és a
/// dátum szerinti importálás ezekbe a mappákba másol.
#[test]
fn a_beolvasott_datum_szerint_keszulnek_az_almappak() -> Eredmeny {
    let m = Mappa::uj("datum-vegig")?;
    let forras = m.0.join("forras");
    ir(&forras.join("exifes.jpg"), &datumos_jpeg()?)?;
    ir(&forras.join("sima.jpg"), b"nincs benne adat")?;
    // 2020-05-06 12:00:00 UTC
    idot_allit(&forras.join("exifes.jpg"), 1_588_766_400)?;
    idot_allit(&forras.join("sima.jpg"), 1_588_766_400)?;

    let beolvasott = beolvas_forrast(
        &Forras::Mappa(forras.to_string_lossy().into_owned()),
        MediaSzuro::KepekEsFilmek,
        0,
        &HashMap::new(),
    )?;
    let tetelek = beolvasott
        .tetelek
        .iter()
        .map(|tetel| datumos_tetel(&tetel.utvonal, &tetel.datum_mappa))
        .collect();
    let mut keres = kerelem(&m.0, MasolasUtan::Marad, tetelek, Vec::new());
    keres.elnevezes = Elnevezes::Datum;

    let (masolt, hibas, reszletek) = futtat(&keres)?;

    assert_eq!((masolt, hibas), (2, 0), "{reszletek:?}");
    let cel = m.0.join("cel");
    assert_eq!(nevek(&cel), ["2001-02-03", "2020-05-06"]);
    assert_eq!(nevek(&cel.join("2001-02-03")), ["exifes.jpg"]);
    assert_eq!(nevek(&cel.join("2020-05-06")), ["sima.jpg"]);
    Ok(())
}

fn fajlokat_beolvas(utak: &[PathBuf], szuro: MediaSzuro) -> Result<Vec<PathBuf>, String> {
    let lista = utak
        .iter()
        .map(|ut| ut.to_string_lossy().into_owned())
        .collect();
    let eredmeny = beolvas_forrast(&Forras::Fajlok(lista), szuro, 0, &HashMap::new())?;
    assert_eq!(eredmeny.idegen, 0);
    let tetelek: Vec<PathBuf> = eredmeny
        .tetelek
        .iter()
        .map(|tetel| tetel.utvonal.clone())
        .collect();
    // a "minden törlése" kijelölt fájloknál is csak a beolvasott jelölteket viheti el
    assert_eq!(eredmeny.torlendo_fajlok, tetelek);
    Ok(tetelek)
}

/// A kijelölt fájlokból csak a létező médiafájl lesz jelölt, mindegyik egyszer, név szerinti
/// sorrendben; a mappa többi fájlja nem kerül be (PicasaPy `useSelectedFiles`).
#[test]
fn a_kijelolt_fajlokbol_csak_a_letezo_mediafajl_lesz_jelolt_egyszer() -> Eredmeny {
    let m = Mappa::uj("fajlvalasztas")?;
    let forras = m.0.join("forras");
    for nev in ["b.jpg", "a.jpg", "film.mp4", "jegyzet.txt", "kimaradt.jpg"] {
        ir(&forras.join(nev), nev.as_bytes())?;
    }
    fs::create_dir_all(forras.join("mappa.jpg")).map_err(|e| e.to_string())?;
    let kijelolt: Vec<PathBuf> = [
        "b.jpg",
        "film.mp4",
        "a.jpg",
        "b.jpg",
        "jegyzet.txt",
        "nincs-ilyen.jpg",
        "mappa.jpg",
    ]
    .iter()
    .map(|nev| forras.join(nev))
    .collect();

    let mind = fajlokat_beolvas(&kijelolt, MediaSzuro::KepekEsFilmek)?;
    assert_eq!(
        mind,
        [
            forras.join("a.jpg"),
            forras.join("b.jpg"),
            forras.join("film.mp4")
        ]
    );

    // a "Képfájlok" szűrő a kijelölt filmet is kihagyja
    let kepek = fajlokat_beolvas(&kijelolt, MediaSzuro::Kepek)?;
    assert_eq!(kepek, [forras.join("a.jpg"), forras.join("b.jpg")]);
    Ok(())
}

fn masodpeldanyok(forras: &Path, konyvtar: &[PathBuf]) -> Result<HashMap<String, bool>, String> {
    let konyvtar_meretek = konyvtar_fajlok_meretbol(konyvtar, None);
    let eredmeny = beolvas_forrast(
        &Forras::Mappa(forras.to_string_lossy().into_owned()),
        MediaSzuro::KepekEsFilmek,
        0,
        &konyvtar_meretek,
    )?;
    Ok(eredmeny
        .tetelek
        .iter()
        .filter_map(|tetel| {
            let nev = tetel.utvonal.file_name()?.to_string_lossy().into_owned();
            Some((nev, tetel.masodpeldany))
        })
        .collect())
}

/// A 0 bájtos fájlnak nincs gyorskulcsa: a másodpéldányáról a teljes tartalom dönt, ahogy a
/// PicasaPy `duplicate_paths` teszi (a lelet 1.6 pontja). Üres könyvtárbeli társ nélkül az üres
/// fájl nem másodpéldány, és a nem üres fájl megítélése nem változik.
#[test]
fn a_0_bajtos_fajl_masodpeldanya_is_felismerheto() -> Eredmeny {
    let m = Mappa::uj("ures-masodpeldany")?;
    let konyvtar = m.0.join("konyvtar");
    let forras = m.0.join("forras");
    ir(&konyvtar.join("ures.jpg"), b"")?;
    ir(&konyvtar.join("kep.jpg"), b"ugyanaz a tartalom")?;
    ir(&forras.join("ures-uj.jpg"), b"")?;
    ir(&forras.join("kep-uj.jpg"), b"ugyanaz a tartalom")?;
    ir(&forras.join("mas.jpg"), b"masfele a tartalom")?;

    let eredmeny = masodpeldanyok(
        &forras,
        &[konyvtar.join("ures.jpg"), konyvtar.join("kep.jpg")],
    )?;
    assert_eq!(eredmeny.get("ures-uj.jpg"), Some(&true), "{eredmeny:?}");
    assert_eq!(eredmeny.get("kep-uj.jpg"), Some(&true), "{eredmeny:?}");
    assert_eq!(eredmeny.get("mas.jpg"), Some(&false), "{eredmeny:?}");

    // üres könyvtárbeli fájl nélkül az üres forrásfájl nem másodpéldány
    let eredmeny = masodpeldanyok(&forras, &[konyvtar.join("kep.jpg")])?;
    assert_eq!(eredmeny.get("ures-uj.jpg"), Some(&false), "{eredmeny:?}");
    assert_eq!(eredmeny.get("kep-uj.jpg"), Some(&true), "{eredmeny:?}");
    Ok(())
}

/// Albumnézetben a betöltött lista csak az album képeit adja: a könyvtár többi képének
/// másodpéldányát az index alapján kell felismerni.
#[test]
fn az_albumon_kivuli_kep_masodpeldanya_is_felismerheto() -> Eredmeny {
    let m = Mappa::uj("album-masodpeldany")?;
    let konyvtar = m.0.join("konyvtar");
    let gyorstar = m.0.join("gyorstar");
    fs::create_dir_all(&gyorstar).map_err(|e| e.to_string())?;
    ir(&konyvtar.join("a").join("albumban.jpg"), b"az album kepe")?;
    ir(
        &konyvtar.join("b").join("kivul.jpg"),
        b"az albumon kivuli kep",
    )?;
    pr_index::Index::megnyit(&gyorstar.join("index.sqlite"))
        .and_then(|mut index| index.frissit(&pr_scan::fa_beolvas(&konyvtar)))
        .map_err(|hiba| hiba.to_string())?;
    let forras = m.0.join("forras");
    ir(&forras.join("uj-nev.jpg"), b"az albumon kivuli kep")?;

    let meretek =
        konyvtar_fajlok_meretbol(&[konyvtar.join("a").join("albumban.jpg")], Some(&gyorstar));
    let eredmeny = beolvas_forrast(
        &Forras::Mappa(forras.to_string_lossy().into_owned()),
        MediaSzuro::KepekEsFilmek,
        0,
        &meretek,
    )?;

    let jelek: Vec<bool> = eredmeny.tetelek.iter().map(|t| t.masodpeldany).collect();
    assert_eq!(jelek, [true]);
    Ok(())
}
