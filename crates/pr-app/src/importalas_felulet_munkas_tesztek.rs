//! Az importálás háttérszálának próbái (#629): a forrás megóvása és a másolat hűsége.

use std::fs;
use std::path::{Path, PathBuf};
use std::sync::mpsc;
use std::time::{Duration, SystemTime};

use super::*;

type Eredmeny = Result<(), String>;

struct Mappa(PathBuf);

impl Mappa {
    fn uj(nev: &str) -> Result<Self, String> {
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

fn ir(ut: &Path, tartalom: &[u8]) -> Eredmeny {
    if let Some(szulo) = ut.parent() {
        fs::create_dir_all(szulo).map_err(|e| e.to_string())?;
    }
    fs::write(ut, tartalom).map_err(|e| e.to_string())
}

fn tetel(ut: &Path) -> ImportMasolando {
    ImportMasolando {
        forras: ut.to_path_buf(),
        datum_mappa: "2020-01-02".to_owned(),
        forgatas: 0,
        csillagos: false,
    }
}

fn kerelem(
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
fn nevek(mappa: &Path) -> Vec<String> {
    let mut nevek: Vec<String> = fs::read_dir(mappa)
        .into_iter()
        .flatten()
        .filter_map(Result::ok)
        .map(|bejegyzes| bejegyzes.file_name().to_string_lossy().into_owned())
        .collect();
    nevek.sort();
    nevek
}

fn futtat(kerelem: &ImportVegrehajtasiKerelem) -> Result<(usize, usize, Vec<String>), String> {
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

    assert_eq!(torlendo, ["jegyzet.txt", "kep.jpg"]);
    assert_eq!(eredmeny.idegen, 1);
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
