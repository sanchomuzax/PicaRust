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

/// 2025-01-15 23:30 UTC: +01:00 mellett már január 16.
const TELI_MP: u64 = 1_736_983_800;
/// 2025-07-15 22:30 UTC: +02:00 mellett már július 16.
const NYARI_MP: u64 = 1_752_618_600;

fn ket_evszak_datum_mappai(
    forras: &Path,
    zona: impl Fn(i64) -> Option<i32>,
    kulso: impl FnOnce(&[i64]) -> Vec<Option<i32>>,
) -> Result<Vec<String>, String> {
    // EXIF nélküli fájlok: a dátumot a módosítási idő adja
    for (nev, mp) in [
        ("a-teli.jpg", TELI_MP),
        ("b-nyari.jpg", NYARI_MP),
        ("c-nyari.jpg", NYARI_MP),
    ] {
        ir(&forras.join(nev), nev.as_bytes())?;
        idot_allit(&forras.join(nev), mp)?;
    }
    let eredmeny = beolvas_forrast_zonaval(
        &Forras::Mappa(forras.to_string_lossy().into_owned()),
        MediaSzuro::KepekEsFilmek,
        0,
        &HashMap::new(),
        zona,
        kulso,
    )?;
    Ok(eredmeny
        .tetelek
        .into_iter()
        .map(|t| t.datum_mappa)
        .collect())
}

fn evszak_eltolas(mp: i64) -> i32 {
    if mp == TELI_MP as i64 {
        3_600
    } else {
        7_200
    }
}

/// Windowson a zónafájl nem felel: a fájlok saját dátumához tartozó eltolást egyetlen külső kérdés
/// adja az egész importra.
#[test]
fn zonafajl_nelkul_egyetlen_kulso_kerdes_adja_a_nyari_es_teli_eltolast_lelet685() -> Eredmeny {
    let m = Mappa::uj("windows-eltolas")?;
    let kerdesek = std::cell::RefCell::new(Vec::<Vec<i64>>::new());
    let mappak = ket_evszak_datum_mappai(
        &m.0.join("forras"),
        |_| None,
        |idok| {
            kerdesek.borrow_mut().push(idok.to_vec());
            idok.iter().map(|&mp| Some(evszak_eltolas(mp))).collect()
        },
    )?;
    assert_eq!(mappak, ["2025-01-16", "2025-07-16", "2025-07-16"]);
    assert_eq!(
        *kerdesek.borrow(),
        [vec![TELI_MP as i64, NYARI_MP as i64]],
        "egy kérdés, minden időpont egyszer"
    );
    Ok(())
}

/// Ahol a zónafájl felel (Linux), nem indul külső folyamat.
#[test]
fn a_zonafajl_valasza_mellett_nincs_kulso_kerdes_lelet685() -> Eredmeny {
    let m = Mappa::uj("zonafajl-eltolas")?;
    let kerdesek = std::cell::Cell::new(0);
    let mappak = ket_evszak_datum_mappai(
        &m.0.join("forras"),
        |mp| Some(evszak_eltolas(mp)),
        |idok| {
            kerdesek.set(kerdesek.get() + 1);
            vec![None; idok.len()]
        },
    )?;
    assert_eq!(mappak, ["2025-01-16", "2025-07-16", "2025-07-16"]);
    assert_eq!(kerdesek.get(), 0);
    Ok(())
}

/// A dátummappák képzése rögzített időzónával: az EXIF dátum független az eltolástól, a fájlidő
/// viszont az időzóna szerint vált dátumot (PicasaPy `importsource` paritás, #777).
#[test]
fn a_datummappa_rogzitett_idozonaval_megegyezik_a_picasapyvel_777() -> Eredmeny {
    // 2025-01-15 23:30:00 UTC -> +01:00 = 2025-01-16, 00:00 = 2025-01-15, -05:00 = 2025-01-15
    const ESTI_UTC_MP: u64 = 1_736_983_800;
    let m = Mappa::uj("rogzitett-idozona")?;
    let forras = m.0.join("forras");
    ir(&forras.join("a-exif.jpg"), &datumos_jpeg()?)?;
    ir(&forras.join("b-mtime.jpg"), b"nincs exif")?;
    idot_allit(&forras.join("a-exif.jpg"), ESTI_UTC_MP)?;
    idot_allit(&forras.join("b-mtime.jpg"), ESTI_UTC_MP)?;

    let futtat_zonaval = |eltolas: i32| -> Result<Vec<String>, String> {
        let eredmeny = beolvas_forrast_zonaval(
            &Forras::Mappa(forras.to_string_lossy().into_owned()),
            MediaSzuro::KepekEsFilmek,
            0,
            &HashMap::new(),
            |_| Some(eltolas),
            |idok| vec![Some(eltolas); idok.len()],
        )?;
        Ok(eredmeny
            .tetelek
            .into_iter()
            .map(|t| t.datum_mappa)
            .collect())
    };

    assert_eq!(futtat_zonaval(3_600)?, ["2001-02-03", "2025-01-16"]);
    assert_eq!(futtat_zonaval(0)?, ["2001-02-03", "2025-01-15"]);
    assert_eq!(futtat_zonaval(-18_000)?, ["2001-02-03", "2025-01-15"]);
    Ok(())
}

/// "Kilépés most" után a forrás egyik törléses módban sem törölhető (#777).
#[test]
fn megszakitott_import_nem_torol_forrast_777() -> Eredmeny {
    let m = Mappa::uj("megszakitott-torles")?;
    let a = m.0.join("a.jpg");
    let masolt = [a.clone()];
    for mod_ in [MasolasUtan::MasoltTorlese, MasolasUtan::MindTorlese] {
        let k = kerelem(&m.0, mod_, vec![], vec![a.clone()]);
        assert!(torlendo_forrasok(&k, true, &masolt).is_empty());
        assert_eq!(torlendo_forrasok(&k, false, &masolt), &masolt);
    }
    Ok(())
}

/// `false`, ha a gépen nincs `ffmpeg` (a GitHub futtatóin nincs): ilyenkor a videó helye egy
/// tetszőleges tartalmú fájlé.
fn proba_video(kocka: &Path, video: &Path) -> Result<bool, String> {
    match std::process::Command::new("ffmpeg")
        .args(["-v", "error", "-y", "-loop", "1", "-i"])
        .arg(kocka)
        .args(["-t", "0.2", "-pix_fmt", "yuv420p"])
        .arg(video)
        .status()
    {
        Ok(statusz) if statusz.success() => Ok(true),
        Ok(statusz) => Err(format!("a próbavideó nem készült el: {statusz}")),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => {
            fs::write(video, b"nincs dekoder").map_err(|e| e.to_string())?;
            Ok(false)
        }
        Err(e) => Err(e.to_string()),
    }
}

/// A videó `ffmpeg` nélkül a helykitöltőt kapja, vele a képkockát.
#[test]
fn a_valodi_video_es_beagyazott_elonezetes_raw_belyegkepet_kap_777() -> Eredmeny {
    let m = Mappa::uj("video-raw-valodi")?;
    let forras = m.0.join("forras");
    fs::create_dir_all(&forras).map_err(|e| e.to_string())?;

    let kocka = m.0.join("kocka.png");
    image::RgbImage::from_pixel(240, 180, image::Rgb([220, 40, 35]))
        .save(&kocka)
        .map_err(|e| e.to_string())?;
    let video = forras.join("klip.mp4");
    let van_ffmpeg = proba_video(&kocka, &video)?;

    let mut kek_jpg = Vec::new();
    image::DynamicImage::ImageRgb8(image::RgbImage::from_pixel(
        240,
        180,
        image::Rgb([30, 80, 220]),
    ))
    .write_to(
        &mut std::io::Cursor::new(&mut kek_jpg),
        image::ImageFormat::Jpeg,
    )
    .map_err(|e| e.to_string())?;
    let mut raw_tarolo = b"CR2-RAW-PRELUDE".to_vec();
    raw_tarolo.extend_from_slice(&kek_jpg);
    let raw = forras.join("foto.cr2");
    fs::write(&raw, &raw_tarolo).map_err(|e| e.to_string())?;

    let hibas_video = forras.join("hibas.mp4");
    let ures_raw = forras.join("ures.nef");
    fs::write(&hibas_video, b"nem video").map_err(|e| e.to_string())?;
    fs::write(&ures_raw, b"nincs elonezet").map_err(|e| e.to_string())?;

    let mut helykitoltos = vec![hibas_video, ures_raw];
    if van_ffmpeg {
        let (v_szel, v_mag, v_rgb) =
            dekodol_kep_dobozba(&video, 144, 0).ok_or("a videóból nem készült bélyegkép")?;
        assert_eq!((v_szel, v_mag), (144, 108));
        let v_kozep = &v_rgb[((54 * 144 + 72) * 3)..((54 * 144 + 72) * 3 + 3)];
        assert!(
            v_kozep[0] > 180 && v_kozep[2] < 70,
            "váratlan videókocka: {v_kozep:?}"
        );
    } else {
        helykitoltos.push(video);
    }

    let (r_szel, r_mag, r_rgb) =
        dekodol_kep_dobozba(&raw, 144, 0).ok_or("a RAW-ból nem készült bélyegkép")?;
    assert_eq!((r_szel, r_mag), (144, 108));
    let r_kozep = &r_rgb[((54 * 144 + 72) * 3)..((54 * 144 + 72) * 3 + 3)];
    assert!(
        r_kozep[2] > 180 && r_kozep[0] < 70,
        "váratlan RAW előnézet: {r_kozep:?}"
    );

    for ures in helykitoltos {
        let (szel, mag, rgb) = dekodol_kep_dobozba(&ures, 144, 0).ok_or("hiányzó helykitöltő")?;
        assert_eq!((szel, mag), (144, 144));
        assert!(rgb.as_chunks::<3>().0.iter().all(|&p| p == [232, 232, 232]));
    }
    Ok(())
}

/// A kijelölt fájlok importálása végig (#4596): csak a kijelöltek kerülnek a saját
/// dátumuk mappájába. Kijelölt fájloknál a forrás nem törölhető, így minden törlése
/// kérésére is marad minden forrásfájl, ahogy a PicasaPy felülete sem kínál törlést.
#[test]
fn csak_a_kijelolt_fajlok_masolodnak_a_forras_marad_4596() -> Eredmeny {
    let m = Mappa::uj("kijelolt-vegig")?;
    let forras = m.0.join("forras");
    for nev in ["a.jpg", "b.jpg"] {
        ir(&forras.join(nev), &datumos_jpeg()?)?;
    }
    for nev in ["c.jpg", "jegyzet.txt"] {
        ir(&forras.join(nev), nev.as_bytes())?;
    }
    let kijelolt = [forras.join("a.jpg"), forras.join("b.jpg")];
    let lista: Vec<String> = kijelolt
        .iter()
        .map(|ut| ut.to_string_lossy().into_owned())
        .collect();
    let beolvasott = beolvas_forrast(
        &Forras::Fajlok(lista),
        MediaSzuro::KepekEsFilmek,
        0,
        &HashMap::new(),
    )?;
    let tetelek = beolvasott
        .tetelek
        .iter()
        .map(|tetel| datumos_tetel(&tetel.utvonal, &tetel.datum_mappa))
        .collect();
    let mut keres = kerelem(
        &m.0,
        MasolasUtan::MindTorlese,
        tetelek,
        beolvasott.torlendo_fajlok.clone(),
    );
    keres.elnevezes = Elnevezes::Datum;
    // kijelölt fájloknál a program sosem ad törölhető forrást
    keres.forras_torolheto = false;

    let (masolt, hibas, reszletek) = futtat(&keres)?;

    assert_eq!((masolt, hibas), (2, 0), "{reszletek:?}");
    // a dátummappa a fájlok saját dátumából jön (2001-02-03)
    assert_eq!(
        nevek(&m.0.join("cel").join("2001-02-03")),
        ["a.jpg", "b.jpg"]
    );
    assert!(kijelolt[0].is_file() && kijelolt[1].is_file());
    assert!(forras.join("c.jpg").is_file());
    assert!(forras.join("jegyzet.txt").is_file());

    // a vezérlő szintjén a minden törlése is csak a kijelölteket viszi, ahogy a PicasaPy
    // próbája várja: a ki nem jelölt kép és a jegyzet marad (#4596)
    keres.forras_torolheto = true;
    let (masolt, hibas, reszletek) = futtat(&keres)?;
    assert_eq!((masolt, hibas), (2, 0), "{reszletek:?}");
    assert!(!kijelolt[0].exists() && !kijelolt[1].exists());
    assert!(forras.join("c.jpg").is_file());
    assert!(forras.join("jegyzet.txt").is_file());
    Ok(())
}

/// Üres kijelölés üzenettel hibázik (#4596), nem üres eredménnyel tér vissza. Az üres
/// szövegű bejegyzés is üres kijelölés, ahogy a PicasaPy kiszűri.
#[test]
fn az_ures_kijeloles_uzenettel_hibazik_4596() -> Eredmeny {
    for lista in [Vec::new(), vec![String::new()], vec!["  ".to_owned()]] {
        let hiba = beolvas_forrast(
            &Forras::Fajlok(lista),
            MediaSzuro::KepekEsFilmek,
            0,
            &HashMap::new(),
        )
        .err()
        .ok_or("az üres kijelölés nem hibázott")?;
        assert_eq!(hiba, "Előbb válassz forrásmappát.");
    }
    Ok(())
}

/// A kézi mappanév ellenőrzése akkor is él, ha a forrás kijelölt fájl (#4596): valódi
/// fájlokkal a `../` alakú név nem indítható és a célmappa üres marad, a rendes név igen.
#[test]
fn a_kezi_mappanev_ellenorzese_fajlforrasra_is_el_4596() -> Eredmeny {
    use crate::importalas::ImportPanel;

    let m = Mappa::uj("kezi-nev-fajlforras")?;
    let forras = m.0.join("forras").join("a.jpg");
    ir(&forras, b"kep")?;
    let cel = m.0.join("cel");
    fs::create_dir_all(&cel).map_err(|hiba| hiba.to_string())?;
    let forras_szoveg = forras.to_string_lossy().into_owned();
    let panel = ImportPanel::uj(false)
        .with_forras(Forras::Fajlok(vec![forras_szoveg.clone()]))
        .with_beolvasas(&[Jelolt::uj(&forras_szoveg, false)], 0)
        .with_cel(&cel.to_string_lossy())
        .with_elnevezes(Elnevezes::Kezi);
    assert!(!panel.with_mappanev("../kiszokes").gombok().import_all);
    assert!(panel.with_mappanev("Nyaralás").gombok().import_all);

    // az indítás útja is elutasítja a hibás nevet, nem csak a gomb állapota: a munkás
    // hibával tér vissza, és sem a célba, sem a cél mellé nem kerül fájl
    let mut keres = kerelem(
        &m.0,
        MasolasUtan::Marad,
        vec![datumos_tetel(&forras, "2001-02-03")],
        Vec::new(),
    );
    keres.kezi_mappanev = "../kiszokes".to_owned();
    let (masolt, hibas, reszletek) = futtat(&keres)?;
    assert_eq!((masolt, hibas), (0, 1), "{reszletek:?}");
    assert_eq!(nevek(&cel), Vec::<String>::new());
    assert!(!m.0.join("kiszokes").exists());
    Ok(())
}
