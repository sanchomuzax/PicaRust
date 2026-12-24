//! Az importálás háttérszálának próbái (#629): a forrás megóvása és a másolat hűsége.

use std::fs;
use std::path::{Path, PathBuf};
use std::sync::mpsc;
use std::time::{Duration, SystemTime};

use super::*;

pub(super) type Eredmeny = Result<(), String>;

pub(super) struct Mappa(pub(super) PathBuf);

impl Mappa {
    pub(super) fn uj(nev: &str) -> Result<Self, String> {
        let egyedi = SystemTime::now()
            .duration_since(SystemTime::UNIX_EPOCH)
            .map_err(|e| e.to_string())?
            .as_nanos();
        let gyoker = std::env::temp_dir().join(format!("picarust-munkas-{nev}-{egyedi}"));
        fs::create_dir_all(&gyoker).map_err(|e| e.to_string())?;
        Ok(Self(gyoker))
    }
}

impl Drop for Mappa {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

pub(super) fn ir(ut: &Path, tartalom: &[u8]) -> Eredmeny {
    if let Some(szulo) = ut.parent() {
        fs::create_dir_all(szulo).map_err(|e| e.to_string())?;
    }
    fs::write(ut, tartalom).map_err(|e| e.to_string())
}

pub(super) fn tetel(ut: &Path) -> ImportMasolando {
    ImportMasolando {
        forras: ut.to_path_buf(),
        datum_mappa: "2020-01-02".to_owned(),
        forgatas: 0,
        csillagos: false,
    }
}

pub(super) fn kerelem(
    gyoker: &Path,
    masolas_utan: MasolasUtan,
    tetelek: Vec<ImportMasolando>,
    torlendo_fajlok: Vec<PathBuf>,
) -> ImportVegrehajtasiKerelem {
    ImportVegrehajtasiKerelem {
        generacio: 1,
        fo_gyoker: gyoker.to_path_buf(),
        gyorstar: None,
        cel_gyoker: gyoker.join("cel"),
        elnevezes: Elnevezes::Kezi,
        kezi_mappanev: "uj".to_owned(),
        mai_datum: "2026-12-22".to_owned(),
        atmeretezes_hatar: 0,
        masolas_utan,
        forras_torolheto: true,
        tetelek,
        torlendo_fajlok,
        szabad_hely: |_| None,
    }
}

/// A célmappa bejegyzései név szerint; hiányzó mappa üres lista.
pub(super) fn nevek(mappa: &Path) -> Vec<String> {
    let mut nevek: Vec<String> = fs::read_dir(mappa)
        .into_iter()
        .flatten()
        .filter_map(Result::ok)
        .map(|bejegyzes| bejegyzes.file_name().to_string_lossy().into_owned())
        .collect();
    nevek.sort();
    nevek
}

/// A videó és az előnézet nélküli RAW a PicasaPy helykitöltőjét kapja (#e8e8e8), a sérült fotó
/// nem kap bélyegképet.
#[test]
fn a_video_es_az_elonezet_nelkuli_raw_a_picasapy_helykitoltojet_kapja_685() -> Eredmeny {
    let tar = Mappa::uj("helykitolto")?;
    for nev in ["film.mp4", "nyers.nef", "serult.jpg"] {
        ir(&tar.0.join(nev), b"nem kep")?;
    }
    for nev in ["film.mp4", "nyers.nef"] {
        let (szel, mag, adat) = dekodol_kep_dobozba(&tar.0.join(nev), 144, 1)
            .ok_or_else(|| format!("{nev}: nincs bélyegkép"))?;
        assert_eq!((szel, mag), (144, 144), "{nev}");
        assert!(adat.iter().all(|b| *b == 0xe8), "{nev}: nem egyszínű");
    }
    assert!(dekodol_kep_dobozba(&tar.0.join("serult.jpg"), 144, 0).is_none());
    Ok(())
}

pub(super) fn futtat(
    kerelem: &ImportVegrehajtasiKerelem,
) -> Result<(usize, usize, Vec<String>), String> {
    let (ki, be) = mpsc::channel();
    vegrehajt_importot(kerelem, &ki);
    drop(ki);
    be.iter()
        .find_map(|esemeny| match esemeny {
            ImportMunkaEsemeny::ImportKesz {
                masolt,
                hibas,
                hiba_reszletek,
                ..
            } => Some((masolt, hibas, hiba_reszletek)),
            _ => None,
        })
        .ok_or_else(|| "nem jött ImportKesz esemény".to_owned())
}

#[test]
fn sikertelen_masolas_utan_a_forras_egyetlen_fajlja_sem_torlodik() -> Eredmeny {
    for mod_ in [MasolasUtan::MasoltTorlese, MasolasUtan::MindTorlese] {
        let m = Mappa::uj("hiba")?;
        let jo = m.0.join("forras/jo.jpg");
        ir(&jo, b"kep")?;
        let idegen = m.0.join("forras/jegyzet.txt");
        ir(&idegen, b"x")?;
        let hianyzik = m.0.join("forras/eltunt.jpg");
        let k = kerelem(
            &m.0,
            mod_,
            vec![tetel(&jo), tetel(&hianyzik)],
            vec![jo.clone(), idegen.clone()],
        );

        let (masolt, hibas, reszletek) = futtat(&k)?;

        assert_eq!((masolt, hibas), (1, 1), "{mod_:?}");
        assert!(
            jo.is_file() && idegen.is_file(),
            "{mod_:?}: a forrás törlődött sikertelen másolás után"
        );
        assert_eq!(
            reszletek.first().map(String::as_str),
            Some("Mivel legalább egy kép másolása nem sikerült, a forrásfájlok érintetlenek maradtak."),
            "{mod_:?}"
        );
    }
    Ok(())
}

#[test]
fn a_szuro_altal_kihagyott_film_nem_kerul_a_torlendok_koze() -> Eredmeny {
    let m = Mappa::uj("szuro")?;
    let forras = m.0.join("forras");
    ir(&forras.join("kep.jpg"), b"kep")?;
    ir(&forras.join("film.mp4"), b"film")?;
    ir(&forras.join("jegyzet.txt"), b"x")?;

    let eredmeny = beolvas_forrast(
        &Forras::Mappa(forras.to_string_lossy().into_owned()),
        MediaSzuro::Kepek,
        0,
        &HashMap::new(),
    )?;
    let mut torlendo: Vec<String> = eredmeny
        .torlendo_fajlok
        .iter()
        .filter_map(|ut| ut.file_name().map(|n| n.to_string_lossy().into_owned()))
        .collect();
    torlendo.sort();

    // a törlendők csak a beolvasott médiajelöltek; az idegen fájl és a kihagyott film csak a
    // figyelmeztetésben számít (PicasaPy `SourceScan.unrecognized`)
    assert_eq!(torlendo, ["kep.jpg"]);
    assert_eq!(eredmeny.idegen, 2);
    Ok(())
}

/// A beolvasástól a törlésig: a „Mindent töröl a kártyáról” az idegen fájlt és a szűrő által
/// kihagyott filmet a forráson hagyja (PicasaPy `all_candidates`).
#[test]
fn a_mindent_torol_az_idegen_fajlt_es_a_kihagyott_filmet_a_forrason_hagyja() -> Eredmeny {
    let m = Mappa::uj("idegen")?;
    let forras = m.0.join("forras");
    ir(&forras.join("kep.jpg"), b"kep")?;
    ir(&forras.join("film.mp4"), b"film")?;
    ir(&forras.join("jegyzet.txt"), b"x")?;
    let beolvasott = beolvas_forrast(
        &Forras::Mappa(forras.to_string_lossy().into_owned()),
        MediaSzuro::Kepek,
        0,
        &HashMap::new(),
    )?;
    // a figyelmeztetés a kihagyott filmet is beszámítja
    assert_eq!(beolvasott.idegen, 2);
    let tetelek = beolvasott
        .tetelek
        .iter()
        .map(|t| tetel(&t.utvonal))
        .collect();
    let k = kerelem(
        &m.0,
        MasolasUtan::MindTorlese,
        tetelek,
        beolvasott.torlendo_fajlok,
    );

    let (masolt, hibas, reszletek) = futtat(&k)?;

    assert_eq!((masolt, hibas), (1, 0), "{reszletek:?}");
    assert!(m.0.join("cel/uj/kep.jpg").is_file());
    assert_eq!(nevek(&forras), ["film.mp4", "jegyzet.txt"]);
    Ok(())
}

/// A nem törölhető forrás hibás tételnek számít, a másolat ettől kész (PicasaPy `failed_count`).
/// A törlendők közé tett mappa minden rendszeren és rendszergazdaként is törlési hibát ad.
#[test]
fn a_forras_torlesi_hibaja_a_hibasak_kozott_latszik() -> Eredmeny {
    let m = Mappa::uj("torlesi-hiba")?;
    let forras = m.0.join("forras");
    ir(&forras.join("kep.jpg"), b"kep")?;
    ir(&forras.join("mappa.jpg/belul.txt"), b"x")?;
    let k = kerelem(
        &m.0,
        MasolasUtan::MindTorlese,
        vec![tetel(&forras.join("kep.jpg"))],
        vec![forras.join("kep.jpg"), forras.join("mappa.jpg")],
    );

    let (masolt, hibas, reszletek) = futtat(&k)?;

    assert_eq!((masolt, hibas), (1, 1), "{reszletek:?}");
    assert!(reszletek.iter().any(|sor| sor.contains("mappa.jpg")));
    assert_eq!(nevek(&forras), ["mappa.jpg"]);
    Ok(())
}

/// A forrás: `a.jpg` és `b.jpg` ini-szakasszal, az `a.jpg` megőrzött eredetijével és annak szakaszával.
fn kiseros_forras(gyoker: &Path) -> Result<PathBuf, String> {
    let forras = gyoker.join("forras");
    ir(&forras.join("a.jpg"), b"szerkesztett")?;
    ir(&forras.join("b.jpg"), b"masik")?;
    ir(
        &forras.join(".picasa.ini"),
        b"[a.jpg]\r\nstar=yes\r\ncaption=Hello\r\n[b.jpg]\r\nstar=yes\r\n",
    )?;
    ir(&forras.join(".picasaoriginals/a.jpg"), b"eredeti")?;
    ir(
        &forras.join(".picasaoriginals/.picasa.ini"),
        b"[a.jpg]\r\nfilters=crop64=1,5000;\r\n",
    )?;
    Ok(forras)
}

fn szoveg(ut: &Path) -> Result<String, String> {
    fs::read_to_string(ut).map_err(|e| format!("{}: {e}", ut.display()))
}

/// A másolat viszi a kép ini-szakaszát, a megőrzött eredetit és annak szakaszát; ha a célban a név
/// foglalt, mind a pótnevet kapja. A forrás érintetlen marad.
#[test]
fn a_masolattal_megy_az_ini_szakasz_es_a_megorzott_eredeti() -> Eredmeny {
    let m = Mappa::uj("kisero-masol")?;
    let forras = kiseros_forras(&m.0)?;
    let cel = m.0.join("cel/uj");
    ir(&cel.join("a.jpg"), b"regi")?;
    let forras_ini = szoveg(&forras.join(".picasa.ini"))?;
    let k = kerelem(
        &m.0,
        MasolasUtan::Marad,
        vec![tetel(&forras.join("a.jpg"))],
        Vec::new(),
    );

    let (masolt, hibas, reszletek) = futtat(&k)?;

    assert_eq!((masolt, hibas), (1, 0), "{reszletek:?}");
    assert_eq!(
        fs::read(cel.join("a-1.jpg")).map_err(|e| e.to_string())?,
        b"szerkesztett"
    );
    let cel_ini = szoveg(&cel.join(".picasa.ini"))?;
    assert!(
        cel_ini.contains("[a-1.jpg]") && cel_ini.contains("caption=Hello"),
        "{cel_ini}"
    );
    assert!(!cel_ini.contains("[b.jpg]"), "{cel_ini}");
    assert_eq!(
        fs::read(cel.join(".picasaoriginals/a-1.jpg")).map_err(|e| e.to_string())?,
        b"eredeti"
    );
    let eredeti_ini = szoveg(&cel.join(".picasaoriginals/.picasa.ini"))?;
    assert!(
        eredeti_ini.contains("[a-1.jpg]") && eredeti_ini.contains("filters=crop64=1,5000;"),
        "{eredeti_ini}"
    );
    // a forrás érintetlen
    assert_eq!(szoveg(&forras.join(".picasa.ini"))?, forras_ini);
    assert!(forras.join("a.jpg").is_file() && forras.join(".picasaoriginals/a.jpg").is_file());
    Ok(())
}

/// A forrás törlésekor a kísérőfájl is törlődik, és a kép szakasza kikerül a forrás ini-jéből; a
/// másik kép szakasza marad. A célban minden megvan.
#[test]
fn a_forras_torlese_a_kiserofajlt_es_az_ini_szakaszt_is_elviszi() -> Eredmeny {
    let m = Mappa::uj("kisero-torol")?;
    let forras = kiseros_forras(&m.0)?;
    let cel = m.0.join("cel/uj");
    let k = kerelem(
        &m.0,
        MasolasUtan::MasoltTorlese,
        vec![tetel(&forras.join("a.jpg"))],
        Vec::new(),
    );

    let (masolt, hibas, reszletek) = futtat(&k)?;

    assert_eq!((masolt, hibas), (1, 0), "{reszletek:?}");
    assert!(!forras.join("a.jpg").exists(), "a forráskép megmaradt");
    assert!(
        !forras.join(".picasaoriginals/a.jpg").exists(),
        "a megőrzött eredeti a forrásban maradt"
    );
    let forras_ini = szoveg(&forras.join(".picasa.ini"))?;
    assert!(
        !forras_ini.contains("[a.jpg]") && forras_ini.contains("[b.jpg]"),
        "{forras_ini}"
    );
    let eredeti_ini = szoveg(&forras.join(".picasaoriginals/.picasa.ini"))?;
    assert!(!eredeti_ini.contains("[a.jpg]"), "{eredeti_ini}");
    assert!(forras.join("b.jpg").is_file());
    // a célban a kép, a szakasza és az eredetije is megvan
    assert!(szoveg(&cel.join(".picasa.ini"))?.contains("caption=Hello"));
    assert_eq!(
        fs::read(cel.join(".picasaoriginals/a.jpg")).map_err(|e| e.to_string())?,
        b"eredeti"
    );
    Ok(())
}

/// Átméretezésnél a nem dekódolható fájl (film, sérült kép) bájtra azonos másolatként megy át, a
/// másolás nem áll le; a PNG kicsinyítve PNG marad.
#[test]
fn a_nem_atmeretezheto_fajl_erintetlen_masolat_es_a_masolas_folytatodik() -> Eredmeny {
    let m = Mappa::uj("nem-meretezheto")?;
    let film = m.0.join("forras/film.mp4");
    ir(&film, b"nem kep, hanem film")?;
    let serult = m.0.join("forras/serult.jpg");
    ir(&serult, b"nem jpeg")?;
    let png = m.0.join("forras/nagy.png");
    ir(&png, b"")?;
    image::RgbImage::from_pixel(1000, 600, image::Rgb([90, 120, 150]))
        .save(&png)
        .map_err(|e| e.to_string())?;
    let k = ImportVegrehajtasiKerelem {
        atmeretezes_hatar: 800,
        ..kerelem(
            &m.0,
            MasolasUtan::Marad,
            vec![tetel(&film), tetel(&serult), tetel(&png)],
            Vec::new(),
        )
    };

    let (masolt, hibas, reszletek) = futtat(&k)?;

    assert_eq!((masolt, hibas), (3, 0), "{reszletek:?}");
    let cel = m.0.join("cel/uj");
    assert_eq!(
        fs::read(cel.join("film.mp4")).map_err(|e| e.to_string())?,
        b"nem kep, hanem film"
    );
    assert_eq!(
        fs::read(cel.join("serult.jpg")).map_err(|e| e.to_string())?,
        b"nem jpeg"
    );
    let kicsi = image::ImageReader::open(cel.join("nagy.png"))
        .map_err(|e| e.to_string())?
        .with_guessed_format()
        .map_err(|e| e.to_string())?;
    assert_eq!(kicsi.format(), Some(image::ImageFormat::Png));
    let kicsi = kicsi.decode().map_err(|e| e.to_string())?;
    assert_eq!((kicsi.width(), kicsi.height()), (800, 480));
    Ok(())
}

#[test]
fn a_masolat_megtartja_a_forras_modositasi_idejet() -> Eredmeny {
    let m = Mappa::uj("ido")?;
    let forras = m.0.join("forras/regi.jpg");
    ir(&forras, b"kep")?;
    let regi = SystemTime::UNIX_EPOCH + Duration::from_secs(1_262_304_000);
    fs::File::options()
        .write(true)
        .open(&forras)
        .and_then(|fajl| fajl.set_modified(regi))
        .map_err(|e| e.to_string())?;
    let k = kerelem(&m.0, MasolasUtan::Marad, vec![tetel(&forras)], Vec::new());

    let (masolt, hibas, _) = futtat(&k)?;

    assert_eq!((masolt, hibas), (1, 0));
    let ido = fs::metadata(m.0.join("cel/uj/regi.jpg"))
        .and_then(|adat| adat.modified())
        .map_err(|e| e.to_string())?;
    assert_eq!(ido, regi);
    Ok(())
}

// A `/proc/self/mem` rendes fájlnak látszik, de az olvasása hibázik: a célfájl már létrejött,
// amikor a másolás elbukik.
#[cfg(target_os = "linux")]
#[test]
fn sikertelen_masolas_nem_hagy_csonka_fajlt_a_celmappaban() -> Eredmeny {
    let m = Mappa::uj("csonka")?;
    let jo = m.0.join("forras/jo.jpg");
    ir(&jo, b"kep")?;
    let rossz = m.0.join("forras/rossz.jpg");
    std::os::unix::fs::symlink("/proc/self/mem", &rossz).map_err(|e| e.to_string())?;
    let k = kerelem(
        &m.0,
        MasolasUtan::MasoltTorlese,
        vec![tetel(&jo), tetel(&rossz)],
        Vec::new(),
    );

    let (masolt, hibas, _) = futtat(&k)?;

    assert_eq!((masolt, hibas), (1, 1));
    assert_eq!(nevek(&m.0.join("cel/uj")), ["jo.jpg"]);
    assert!(jo.is_file() && fs::symlink_metadata(&rossz).is_ok());
    Ok(())
}

#[cfg(unix)]
#[test]
fn a_masolat_sem_fajlt_sem_torott_hivatkozast_nem_ir_felul() -> Eredmeny {
    let m = Mappa::uj("felulir")?;
    let forras = m.0.join("forras/kep.jpg");
    ir(&forras, b"uj")?;
    let cel = m.0.join("cel/uj");
    ir(&cel.join("kep.jpg"), b"regi")?;
    let maskol = m.0.join("cel/maskol.jpg");
    std::os::unix::fs::symlink(&maskol, cel.join("kep-1.jpg")).map_err(|e| e.to_string())?;
    let k = kerelem(&m.0, MasolasUtan::Marad, vec![tetel(&forras)], Vec::new());

    let (masolt, hibas, _) = futtat(&k)?;

    assert_eq!((masolt, hibas), (1, 0));
    assert!(!maskol.exists(), "a törött hivatkozáson át írt");
    assert_eq!(nevek(&cel), ["kep-1.jpg", "kep-2.jpg", "kep.jpg"]);
    assert_eq!(
        fs::read(cel.join("kep.jpg")).map_err(|e| e.to_string())?,
        b"regi"
    );
    assert_eq!(
        fs::read(cel.join("kep-2.jpg")).map_err(|e| e.to_string())?,
        b"uj"
    );
    Ok(())
}

#[test]
fn keves_hely_eseten_semmi_nem_masolodik_es_a_forras_marad() -> Eredmeny {
    let m = Mappa::uj("hely")?;
    let elso = m.0.join("forras/a.jpg");
    ir(&elso, b"kepkep")?;
    let masodik = m.0.join("forras/b.jpg");
    ir(&masodik, b"kepkep")?;
    let k = ImportVegrehajtasiKerelem {
        szabad_hely: |_| Some(11),
        ..kerelem(
            &m.0,
            MasolasUtan::MindTorlese,
            vec![tetel(&elso), tetel(&masodik)],
            vec![elso.clone(), masodik.clone()],
        )
    };

    let (masolt, hibas, reszletek) = futtat(&k)?;

    assert_eq!((masolt, hibas), (0, 2));
    assert_eq!(
        reszletek,
        ["Sajnáljuk, nincs elég szabad lemezhely a képek biztonságos letöltéséhez."]
    );
    assert!(!m.0.join("cel").exists(), "a célban nem jöhet létre semmi");
    assert!(elso.is_file() && masodik.is_file());

    // Pontosan elég hely: másol.
    let eleg = ImportVegrehajtasiKerelem {
        szabad_hely: |_| Some(12),
        ..k
    };
    let (masolt, hibas, _) = futtat(&eleg)?;
    assert_eq!((masolt, hibas), (2, 0));
    Ok(())
}

#[test]
fn a_kicsinyitett_masolat_megtartja_a_keszites_adatait_es_idejet() -> Eredmeny {
    let m = Mappa::uj("kicsinyit")?;
    let forras = m.0.join("forras/nagy.jpg");
    let mut kodolt = Vec::new();
    image::RgbImage::from_pixel(1000, 600, image::Rgb([90, 120, 150]))
        .write_with_encoder(image::codecs::jpeg::JpegEncoder::new(&mut kodolt))
        .map_err(|e| e.to_string())?;
    // APP1: kis endián TIFF-fej, az IFD0-ban egyetlen Make mező („Abc”)
    let exif: &[u8] = b"Exif\0\0II\x2a\0\x08\0\0\0\x01\0\x0f\x01\x02\0\x04\0\0\0Abc\0\0\0\0\0";
    let hossz = u16::try_from(exif.len() + 2).map_err(|e| e.to_string())?;
    let szegmens = [&[0xFF, 0xE1][..], &hossz.to_be_bytes(), exif].concat();
    ir(&forras, &[&kodolt[..2], &szegmens, &kodolt[2..]].concat())?;
    let regi = SystemTime::UNIX_EPOCH + Duration::from_secs(1_262_304_000);
    fs::File::options()
        .write(true)
        .open(&forras)
        .and_then(|fajl| fajl.set_modified(regi))
        .map_err(|e| e.to_string())?;
    let k = ImportVegrehajtasiKerelem {
        atmeretezes_hatar: 800,
        ..kerelem(&m.0, MasolasUtan::Marad, vec![tetel(&forras)], Vec::new())
    };

    let (masolt, hibas, reszletek) = futtat(&k)?;

    assert_eq!((masolt, hibas), (1, 0), "{reszletek:?}");
    let cel = m.0.join("cel/uj/nagy.jpg");
    let bajtok = fs::read(&cel).map_err(|e| e.to_string())?;
    let meret = image::load_from_memory(&bajtok).map_err(|e| e.to_string())?;
    assert_eq!((meret.width(), meret.height()), (800, 480));
    assert!(
        bajtok.windows(exif.len()).any(|ablak| ablak == exif),
        "a fényképezőgép adatai elvesztek"
    );
    let ido = fs::metadata(&cel)
        .and_then(|adat| adat.modified())
        .map_err(|e| e.to_string())?;
    assert_eq!(ido, regi);
    Ok(())
}

#[test]
fn a_forgatas_backuphash_sorral_a_csillag_anelkul_kerul_az_inibe() -> Eredmeny {
    let m = Mappa::uj("ini")?;
    let forgatott = m.0.join("forras/a.jpg");
    ir(&forgatott, b"kep")?;
    let csillagos = m.0.join("forras/b.jpg");
    ir(&csillagos, b"kepkep")?;
    let tetelek = vec![
        ImportMasolando {
            forgatas: 1,
            ..tetel(&forgatott)
        },
        ImportMasolando {
            csillagos: true,
            ..tetel(&csillagos)
        },
    ];

    let (masolt, hibas, _) = futtat(&kerelem(&m.0, MasolasUtan::Marad, tetelek, Vec::new()))?;

    assert_eq!((masolt, hibas), (2, 0));
    let ini = fs::read_to_string(m.0.join("cel/uj/.picasa.ini")).map_err(|e| e.to_string())?;
    let szakasz = |nev: &str| {
        ini.split('[')
            .find(|resz| resz.starts_with(nev))
            .unwrap_or_default()
            .to_owned()
    };
    let a = szakasz("a.jpg]");
    assert!(
        a.contains("rotate=rotate(1)") && a.contains("backuphash="),
        "{ini}"
    );
    let b = szakasz("b.jpg]");
    assert!(
        b.contains("star=yes") && !b.contains("backuphash="),
        "{ini}"
    );
    Ok(())
}

fn beolvas(forras: &Path, szuro: MediaSzuro) -> Result<BeolvasasiEredmeny, String> {
    beolvas_forrast(
        &Forras::Mappa(forras.to_string_lossy().into_owned()),
        szuro,
        0,
        &HashMap::new(),
    )
}

/// Az üres és a csak idegen fájlt tartalmazó forrásmappa nem hiba: üres jelöltlista jön, a panel
/// az üres állapot szövegét mutatja (PicasaPy `scan_source_detailed`).
#[test]
fn az_ures_es_a_csak_idegen_fajlos_forrasmappa_ures_talalat_nem_hiba() -> Eredmeny {
    let m = Mappa::uj("ures-forras")?;
    let ures = m.0.join("ures");
    fs::create_dir_all(&ures).map_err(|e| e.to_string())?;
    let idegen = m.0.join("idegen");
    ir(&idegen.join("jegyzet.txt"), b"nem kep")?;

    for mappa in [&ures, &idegen] {
        let eredmeny = beolvas(mappa, MediaSzuro::KepekEsFilmek)
            .map_err(|hiba| format!("{}: {hiba}", mappa.display()))?;
        assert!(eredmeny.tetelek.is_empty(), "{}", mappa.display());
        assert!(eredmeny.torlendo_fajlok.is_empty());
    }
    Ok(())
}

/// A nem létező forrásmappa továbbra is hiba, nem üres állapot.
#[test]
fn a_nem_letezo_forrasmappa_hiba() -> Eredmeny {
    let m = Mappa::uj("nincs-forras")?;
    let eredmeny = beolvas(&m.0.join("nincs-ilyen"), MediaSzuro::KepekEsFilmek);
    assert!(eredmeny.is_err(), "a hiányzó mappa nem lehet üres találat");
    Ok(())
}

/// Kis JPEG, amelynek az EXIF-je 2001-02-03-i készítést mond.
pub(super) fn datumos_jpeg() -> Result<Vec<u8>, String> {
    let mut kodolt = Vec::new();
    image::RgbImage::from_pixel(16, 16, image::Rgb([90, 120, 150]))
        .write_with_encoder(image::codecs::jpeg::JpegEncoder::new(&mut kodolt))
        .map_err(|e| e.to_string())?;
    // APP1: kis endián TIFF-fej, az IFD0-ban egyetlen DateTime (0x0132) mező
    let exif: &[u8] = b"Exif\0\0II\x2a\0\x08\0\0\0\x01\0\x32\x01\x02\0\x14\0\0\0\x1a\0\0\0\0\0\0\0\
                        2001:02:03 04:05:06\0";
    let hossz = u16::try_from(exif.len() + 2).map_err(|e| e.to_string())?;
    let szegmens = [&[0xFF, 0xE1][..], &hossz.to_be_bytes(), exif].concat();
    Ok([&kodolt[..2], &szegmens, &kodolt[2..]].concat())
}

pub(super) fn idot_allit(ut: &Path, masodperc: u64) -> Eredmeny {
    fs::File::options()
        .write(true)
        .open(ut)
        .and_then(|fajl| fajl.set_modified(SystemTime::UNIX_EPOCH + Duration::from_secs(masodperc)))
        .map_err(|e| e.to_string())
}

/// A film dátumához a fájl tartalma nem kell: a módosítási idő adja. A próbafilm tartalma egy
/// 2001-es keltezésű JPEG; ha a beolvasás a teljes fájlt felolvasná, ezt a dátumot adná vissza.
#[test]
fn a_film_datumat_a_modositasi_ido_adja_a_tartalom_beolvasasa_nelkul() -> Eredmeny {
    let m = Mappa::uj("film-datum")?;
    let forras = m.0.join("forras");
    let tartalom = datumos_jpeg()?;
    ir(&forras.join("film.mp4"), &tartalom)?;
    ir(&forras.join("kep.jpg"), &tartalom)?;
    // 2020-05-06 12:00:00 UTC
    idot_allit(&forras.join("film.mp4"), 1_588_766_400)?;
    idot_allit(&forras.join("kep.jpg"), 1_588_766_400)?;

    let eredmeny = beolvas(&forras, MediaSzuro::KepekEsFilmek)?;

    let datum = |nev: &str| {
        eredmeny
            .tetelek
            .iter()
            .find(|tetel| tetel.utvonal.ends_with(nev))
            .map(|tetel| tetel.datum_mappa.clone())
    };
    assert_eq!(datum("kep.jpg").as_deref(), Some("2001-02-03"));
    assert_eq!(datum("film.mp4").as_deref(), Some("2020-05-06"));
    Ok(())
}

/// Ha a csillag vagy a forgatás nem írható be a célmappa ini-fájljába, az érintett képek hibásnak
/// számítanak, nem másoltnak: a két szám együtt sosem több az összesnél.
#[test]
fn az_ini_mentes_hibaja_utan_a_masolt_es_a_hibas_egyutt_nem_tobb_az_osszesnel() -> Eredmeny {
    let m = Mappa::uj("ini-hiba")?;
    let a = m.0.join("forras/a.jpg");
    ir(&a, b"kep")?;
    let b = m.0.join("forras/b.jpg");
    ir(&b, b"kepkep")?;
    let c = m.0.join("forras/c.jpg");
    ir(&c, b"kepkepkep")?;
    // az ini helyén mappa áll, így a beállítások mentése elbukik
    fs::create_dir_all(m.0.join("cel/uj/.picasa.ini")).map_err(|e| e.to_string())?;
    let tetelek = vec![
        ImportMasolando {
            csillagos: true,
            ..tetel(&a)
        },
        ImportMasolando {
            csillagos: true,
            ..tetel(&b)
        },
        tetel(&c),
    ];
    let k = kerelem(
        &m.0,
        MasolasUtan::MasoltTorlese,
        tetelek,
        vec![a.clone(), b.clone(), c.clone()],
    );

    let (masolt, hibas, reszletek) = futtat(&k)?;

    assert_eq!((masolt, hibas), (1, 2), "{reszletek:?}");
    // a hiba a forrás törlését is letiltja
    assert!(a.is_file() && b.is_file() && c.is_file());
    Ok(())
}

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
    let statusz = std::process::Command::new("ffmpeg")
        .args(["-v", "error", "-y", "-loop", "1", "-i"])
        .arg(&kocka)
        .args(["-t", "0.2", "-pix_fmt", "yuv420p"])
        .arg(&video)
        .status()
        .map_err(|e| e.to_string())?;
    assert!(statusz.success());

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

    let (v_szel, v_mag, v_rgb) =
        dekodol_kep_dobozba(&video, 144, 0).ok_or("a videóból nem készült bélyegkép")?;
    assert_eq!((v_szel, v_mag), (144, 108));
    let v_kozep = &v_rgb[((54 * 144 + 72) * 3)..((54 * 144 + 72) * 3 + 3)];
    assert!(
        v_kozep[0] > 180 && v_kozep[2] < 70,
        "váratlan videókocka: {v_kozep:?}"
    );

    let (r_szel, r_mag, r_rgb) =
        dekodol_kep_dobozba(&raw, 144, 0).ok_or("a RAW-ból nem készült bélyegkép")?;
    assert_eq!((r_szel, r_mag), (144, 108));
    let r_kozep = &r_rgb[((54 * 144 + 72) * 3)..((54 * 144 + 72) * 3 + 3)];
    assert!(
        r_kozep[2] > 180 && r_kozep[0] < 70,
        "váratlan RAW előnézet: {r_kozep:?}"
    );

    for ures in [hibas_video, ures_raw] {
        let (szel, mag, rgb) = dekodol_kep_dobozba(&ures, 144, 0).ok_or("hiányzó helykitöltő")?;
        assert_eq!((szel, mag), (144, 144));
        assert!(rgb.as_chunks::<3>().0.iter().all(|&p| p == [232, 232, 232]));
    }
    Ok(())
}
