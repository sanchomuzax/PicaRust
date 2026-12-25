//! Az export szerkesztési láncának, közös szemcsefolyamának és Picasa.ini
//! olvasásának PicasaPy-összevető próbái (#788).

use super::MinosegFokozat::Normal;
use super::*;
use crate::kepernyokep::{kepek_osszevetese, picasapy_referencia_fajl, KepElteres};
use image::RgbImage;
use std::fs;
use std::sync::atomic::{AtomicUsize, Ordering};

struct Tar(PathBuf);

impl Tar {
    fn uj(nev: &str) -> Result<Self, String> {
        static N: AtomicUsize = AtomicUsize::new(0);
        let n = N.fetch_add(1, Ordering::Relaxed);
        let gyoker =
            std::env::temp_dir().join(format!("pr-exp-lanc-{nev}-{}-{n}", std::process::id()));
        let _ = fs::remove_dir_all(&gyoker);
        fs::create_dir_all(gyoker.join("forras")).map_err(|e| e.to_string())?;
        Ok(Self(gyoker))
    }

    fn f(&self, nev: &str) -> PathBuf {
        self.0.join("forras").join(nev)
    }

    fn cel(&self) -> PathBuf {
        self.0.join("cel")
    }
}

impl Drop for Tar {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

fn fut(tar: &Tar, nevek: &[&str], cel: &Path, b: &Beallitasok) -> Jelentes {
    let elemek: Vec<Elem> = nevek
        .iter()
        .map(|nev| Elem {
            forras: tar.f(nev),
            taken_at_override: None,
        })
        .collect();
    exportal(&elemek, cel, b)
}

fn ref_kep(fajl: &str) -> Result<RgbImage, String> {
    let ut = picasapy_referencia_fajl(&format!("picasapy-export-lanc/{fajl}"))?;
    image::open(ut)
        .map_err(|e| e.to_string())
        .map(|kep| kep.into_rgb8())
}

fn szemcse_egyezik(cimke: &str, kapott: &RgbImage, vart: &RgbImage) -> Result<KepElteres, String> {
    // Mért JPEG-kódolási eltérés a PicasaPy-hoz képest: legfeljebb 10 árnyalat,
    // 8-as küszöbön <= 0.08% képpont (szemben a hibás mag ~39%-ával).
    let elteres = kepek_osszevetese(kapott, vart, 8)?;
    assert!(
        elteres.max_csatorna_kulonbseg <= 12 && elteres.eltero_arany() <= 0.002,
        "{cimke} eltérés: {elteres:?}"
    );
    Ok(elteres)
}

fn szerkesztett_egyezik(cimke: &str, kapott: &RgbImage, vart: &RgbImage) -> Result<(), String> {
    // Mért JPEG-kódolási eltérés a PicasaPy-hoz képest: legfeljebb 6 árnyalat,
    // 8-as küszöbön 0 eltérő képpont.
    let elteres = kepek_osszevetese(kapott, vart, 8)?;
    assert!(
        elteres.eltero_pixel == 0 && elteres.max_csatorna_kulonbseg <= 8,
        "{cimke} eltérés: {elteres:?}"
    );
    Ok(())
}

#[test]
fn a_szemcse_folyama_kozos_a_kepek_kozott_az_exportban() -> Result<(), String> {
    let tar = Tar::uj("szemcse-folyam")?;
    let forras_ref = picasapy_referencia_fajl("picasapy-export-lanc/forras_szemcse.png")?;
    let py1_ref = picasapy_referencia_fajl("picasapy-export-lanc/szemcse_1.jpg")?;
    let py2_ref = picasapy_referencia_fajl("picasapy-export-lanc/szemcse_2.jpg")?;
    fs::copy(&forras_ref, tar.f("szemcse_1.png")).map_err(|e| e.to_string())?;
    fs::copy(&forras_ref, tar.f("szemcse_2.png")).map_err(|e| e.to_string())?;
    fs::write(
        tar.f(".picasa.ini"),
        "[szemcse_1.png]\nfilters=grain=1;\n[szemcse_2.png]\nfilters=grain=1;\n",
    )
    .map_err(|e| e.to_string())?;

    let b = Beallitasok {
        fokozat: Normal,
        ..Default::default()
    };
    let j = fut(&tar, &["szemcse_1.png", "szemcse_2.png"], &tar.cel(), &b);
    assert!(j.hibas.is_empty(), "{:?}", j.okok);

    let rust1 = image::open(tar.cel().join("szemcse_1.jpg"))
        .map_err(|e| e.to_string())?
        .into_rgb8();
    let rust2 = image::open(tar.cel().join("szemcse_2.jpg"))
        .map_err(|e| e.to_string())?
        .into_rgb8();
    let egymashoz = kepek_osszevetese(&rust1, &rust2, 16)?;
    assert!(
        egymashoz.eltero_pixel > 0,
        "a két azonos bemenetű szemcsés kép azonos mintát kapott: {egymashoz:?}"
    );

    let py1 = image::open(py1_ref).map_err(|e| e.to_string())?.into_rgb8();
    let py2 = image::open(py2_ref).map_err(|e| e.to_string())?.into_rgb8();
    szemcse_egyezik("szemcse_1", &rust1, &py1)?;
    let e2 = szemcse_egyezik("szemcse_2", &rust2, &py2)?;

    // kontroll: a második kép az első kép PicasaPy-mintájától jóval nagyobb arányban tér el
    let kontroll = kepek_osszevetese(&rust2, &py1, 8)?;
    assert!(
        kontroll.eltero_arany() > e2.eltero_arany() + 0.10,
        "kontroll nem válik el: e2={e2:?}, kontroll={kontroll:?}"
    );
    Ok(())
}

#[test]
fn a_picasapy_exportjaval_egyezik_a_szerkesztett_atmeretezett_es_erintetlen_export(
) -> Result<(), String> {
    let tar = Tar::uj("picasapy-export-lanc")?;
    let ini_szoveg = fs::read_to_string(picasapy_referencia_fajl("picasapy-export-lanc/ini.txt")?)
        .map_err(|e| e.to_string())?;
    for nev in [
        "forras_negyedes.png",
        "forras_fuggoleges.png",
        "forras_atmeretezett.png",
        "forras_erintetlen.jpg",
    ] {
        let ref_ut = picasapy_referencia_fajl(&format!("picasapy-export-lanc/{nev}"))?;
        fs::copy(&ref_ut, tar.f(nev)).map_err(|e| e.to_string())?;
    }
    fs::write(tar.f(".picasa.ini"), &ini_szoveg).map_err(|e| e.to_string())?;

    // érintetlen kép Automatikus fokozatban bájthűen egyezik a PicasaPy exportjával
    let cel_erintetlen = tar.0.join("cel-erintetlen");
    let j_er = fut(
        &tar,
        &["forras_erintetlen.jpg"],
        &cel_erintetlen,
        &Beallitasok::default(),
    );
    assert!(j_er.hibas.is_empty(), "{:?}", j_er.okok);
    let py_erintetlen = picasapy_referencia_fajl("picasapy-export-lanc/erintetlen.jpg")?;
    assert_eq!(
        fs::read(cel_erintetlen.join("forras_erintetlen.jpg")).map_err(|e| e.to_string())?,
        fs::read(py_erintetlen).map_err(|e| e.to_string())?
    );

    // szerkesztett (vágás + szépia + forgatás + vízszintes tükrözés) és függőleges tükrözés
    let b = Beallitasok {
        fokozat: Normal,
        ..Default::default()
    };
    let cel_szerk = tar.0.join("cel-szerk");
    let j_sz = fut(
        &tar,
        &["forras_negyedes.png", "forras_fuggoleges.png"],
        &cel_szerk,
        &b,
    );
    assert!(j_sz.hibas.is_empty(), "{:?}", j_sz.okok);

    let rust_szerk = image::open(cel_szerk.join("forras_negyedes.jpg"))
        .map_err(|e| e.to_string())?
        .into_rgb8();
    let py_szerk = image::open(picasapy_referencia_fajl(
        "picasapy-export-lanc/szerkesztett.jpg",
    )?)
    .map_err(|e| e.to_string())?
    .into_rgb8();
    assert_eq!(rust_szerk.dimensions(), (48, 32));
    szerkesztett_egyezik("szerkesztett", &rust_szerk, &py_szerk)?;

    let rust_fugg = image::open(cel_szerk.join("forras_fuggoleges.jpg"))
        .map_err(|e| e.to_string())?
        .into_rgb8();
    let py_fugg = image::open(picasapy_referencia_fajl(
        "picasapy-export-lanc/fuggoleges.jpg",
    )?)
    .map_err(|e| e.to_string())?
    .into_rgb8();
    szerkesztett_egyezik("függőleges tükrözés", &rust_fugg, &py_fugg)?;
    // felül az eredeti alsó kék sáv, alul az eredeti felső narancssárga sáv
    let felso = rust_fugg.get_pixel(32, 4).0;
    let also = rust_fugg.get_pixel(32, 43).0;
    assert!(felso[2] > 180 && felso[0] < 40, "felül nem kék: {felso:?}");
    assert!(also[0] > 200 && also[2] < 50, "alul nem narancs: {also:?}");

    // átméretezés szerkesztéssel együtt
    let b_meret = Beallitasok {
        max_meret: Some(100),
        fokozat: Normal,
        ..Default::default()
    };
    let cel_meret = tar.0.join("cel-meret");
    let j_m = fut(&tar, &["forras_atmeretezett.png"], &cel_meret, &b_meret);
    assert!(j_m.hibas.is_empty(), "{:?}", j_m.okok);
    let rust_meret = image::open(cel_meret.join("forras_atmeretezett.jpg"))
        .map_err(|e| e.to_string())?
        .into_rgb8();
    let py_meret = image::open(picasapy_referencia_fajl(
        "picasapy-export-lanc/atmeretezett.jpg",
    )?)
    .map_err(|e| e.to_string())?
    .into_rgb8();
    assert_eq!(rust_meret.dimensions(), (100, 67));
    szerkesztett_egyezik("átméretezett-szerkesztett", &rust_meret, &py_meret)?;

    // Picasa.ini alapú szerkesztés (.picasa.ini nélkül)
    let tar_regi = Tar::uj("picasa-ini")?;
    for nev in ["forras_negyedes.png", "forras_fuggoleges.png"] {
        fs::copy(tar.f(nev), tar_regi.f(nev)).map_err(|e| e.to_string())?;
    }
    fs::write(tar_regi.f("Picasa.ini"), &ini_szoveg).map_err(|e| e.to_string())?;
    let j_regi = fut(
        &tar_regi,
        &["forras_negyedes.png", "forras_fuggoleges.png"],
        &tar_regi.cel(),
        &b,
    );
    assert!(j_regi.hibas.is_empty(), "{:?}", j_regi.okok);
    assert_eq!(
        fs::read(tar_regi.cel().join("forras_negyedes.jpg")).map_err(|e| e.to_string())?,
        fs::read(cel_szerk.join("forras_negyedes.jpg")).map_err(|e| e.to_string())?
    );
    assert_eq!(
        fs::read(tar_regi.cel().join("forras_fuggoleges.jpg")).map_err(|e| e.to_string())?,
        fs::read(cel_szerk.join("forras_fuggoleges.jpg")).map_err(|e| e.to_string())?
    );
    Ok(())
}

#[test]
fn hibas_vagy_erintetlen_kep_kozben_a_kesobbi_szemcse_a_picasapy_szerint_folytatodik(
) -> Result<(), String> {
    let forras_szemcse = picasapy_referencia_fajl("picasapy-export-lanc/forras_szemcse.png")?;
    let forras_erintetlen = picasapy_referencia_fajl("picasapy-export-lanc/forras_erintetlen.jpg")?;
    let py1 = ref_kep("szemcse_1.jpg")?;
    let py2 = ref_kep("szemcse_2.jpg")?;
    let py3 = ref_kep("szemcse_3.jpg")?;

    let b = Beallitasok {
        fokozat: Normal,
        ..Default::default()
    };

    // 1) Érintetlenül másolt kép két szemcsés kép között: nem lép a CRT-folyam, a második
    // szemcsés kép a második PicasaPy-magot kapja.
    let tar_erintetlen = Tar::uj("szemcse-erintetlen-kozben")?;
    fs::copy(&forras_szemcse, tar_erintetlen.f("szemcse_1.png")).map_err(|e| e.to_string())?;
    fs::copy(&forras_erintetlen, tar_erintetlen.f("erintetlen.jpg")).map_err(|e| e.to_string())?;
    fs::copy(&forras_szemcse, tar_erintetlen.f("szemcse_2.png")).map_err(|e| e.to_string())?;
    fs::write(
        tar_erintetlen.f(".picasa.ini"),
        "[szemcse_1.png]\nfilters=grain=1;\n[erintetlen.jpg]\nstar=yes\n[szemcse_2.png]\nfilters=grain=1;\n",
    )
    .map_err(|e| e.to_string())?;

    let j_er = fut(
        &tar_erintetlen,
        &["szemcse_1.png", "erintetlen.jpg", "szemcse_2.png"],
        &tar_erintetlen.cel(),
        &b,
    );
    assert!(j_er.hibas.is_empty(), "{:?}", j_er.okok);
    assert_eq!(
        fs::read(tar_erintetlen.cel().join("erintetlen.jpg")).map_err(|e| e.to_string())?,
        fs::read(&forras_erintetlen).map_err(|e| e.to_string())?,
        "a középső kép nem érintetlenül másolódott"
    );
    let rust_er1 = image::open(tar_erintetlen.cel().join("szemcse_1.jpg"))
        .map_err(|e| e.to_string())?
        .into_rgb8();
    let rust_er2 = image::open(tar_erintetlen.cel().join("szemcse_2.jpg"))
        .map_err(|e| e.to_string())?
        .into_rgb8();
    szemcse_egyezik("érintetlen kép közben 1", &rust_er1, &py1)?;
    let e_er2 = szemcse_egyezik("érintetlen kép közben 2", &rust_er2, &py2)?;
    assert!(
        kepek_osszevetese(&rust_er2, &py1, 8)?.eltero_arany() > e_er2.eltero_arany() + 0.10,
        "az érintetlen közbeni kép nem válik el az első lépéstől"
    );
    assert!(
        kepek_osszevetese(&rust_er2, &py3, 8)?.eltero_arany() > e_er2.eltero_arany() + 0.10,
        "az érintetlen közbeni kép nem válik el a harmadik lépéstől"
    );

    // 2) Hibás kép két szemcsés kép között (még akkor is, ha az ini-jében grain=1 van):
    // a dekódolási hiba miatt nem fogyaszt szemcsét, a későbbi kép a második magot kapja.
    let tar_hibas = Tar::uj("szemcse-hibas-kozben")?;
    fs::copy(&forras_szemcse, tar_hibas.f("szemcse_1.png")).map_err(|e| e.to_string())?;
    fs::write(tar_hibas.f("hibas.jpg"), b"nem dekodolhato kep").map_err(|e| e.to_string())?;
    fs::copy(&forras_szemcse, tar_hibas.f("szemcse_2.png")).map_err(|e| e.to_string())?;
    fs::write(
        tar_hibas.f(".picasa.ini"),
        "[szemcse_1.png]\nfilters=grain=1;\n[hibas.jpg]\nfilters=grain=1;\n[szemcse_2.png]\nfilters=grain=1;\n",
    )
    .map_err(|e| e.to_string())?;

    let j_hib = fut(
        &tar_hibas,
        &["szemcse_1.png", "hibas.jpg", "szemcse_2.png"],
        &tar_hibas.cel(),
        &b,
    );
    assert_eq!(j_hib.hibas, vec![tar_hibas.f("hibas.jpg")]);
    assert_eq!(j_hib.kesz.len(), 2);
    let rust_h2 = image::open(tar_hibas.cel().join("szemcse_2.jpg"))
        .map_err(|e| e.to_string())?
        .into_rgb8();
    assert_eq!(rust_h2, rust_er2);
    szemcse_egyezik("hibás kép közben 2", &rust_h2, &py2)?;
    Ok(())
}

#[test]
fn ket_szemcse_lepes_utan_a_masodik_kep_a_harmadikkal_folytatja() -> Result<(), String> {
    let forras_szemcse = picasapy_referencia_fajl("picasapy-export-lanc/forras_szemcse.png")?;
    let py1 = ref_kep("szemcse_1.jpg")?;
    let py2 = ref_kep("szemcse_2.jpg")?;
    let py3 = ref_kep("szemcse_3.jpg")?;
    let b = Beallitasok {
        fokozat: Normal,
        ..Default::default()
    };

    // Első kép két szemcselépéssel (grain + grain2), a második egy szemcsével folytatja.
    let tar_ketto = Tar::uj("ket-szemcse-elso")?;
    fs::copy(&forras_szemcse, tar_ketto.f("elso.png")).map_err(|e| e.to_string())?;
    fs::copy(&forras_szemcse, tar_ketto.f("masodik.png")).map_err(|e| e.to_string())?;
    fs::write(
        tar_ketto.f(".picasa.ini"),
        "[elso.png]\nfilters=grain=1;grain2=1;\n[masodik.png]\nfilters=grain=1;\n",
    )
    .map_err(|e| e.to_string())?;
    let j_ketto = fut(
        &tar_ketto,
        &["elso.png", "masodik.png"],
        &tar_ketto.cel(),
        &b,
    );
    assert!(j_ketto.hibas.is_empty(), "{:?}", j_ketto.okok);

    // Kontrollként három külön kép egy-egy szemcsével: a 3. kép pontosan ugyanazt a
    // szemcsemagot kapja, mint a kétlépéses első kép utáni 2. kép.
    let tar_harom = Tar::uj("harom-egyszemcses")?;
    for nev in ["k1.png", "k2.png", "k3.png"] {
        fs::copy(&forras_szemcse, tar_harom.f(nev)).map_err(|e| e.to_string())?;
    }
    fs::write(
        tar_harom.f(".picasa.ini"),
        "[k1.png]\nfilters=grain=1;\n[k2.png]\nfilters=grain=1;\n[k3.png]\nfilters=grain=1;\n",
    )
    .map_err(|e| e.to_string())?;
    let j_harom = fut(
        &tar_harom,
        &["k1.png", "k2.png", "k3.png"],
        &tar_harom.cel(),
        &b,
    );
    assert!(j_harom.hibas.is_empty(), "{:?}", j_harom.okok);

    let rust_masodik = image::open(tar_ketto.cel().join("masodik.jpg"))
        .map_err(|e| e.to_string())?
        .into_rgb8();
    let rust_harmadik = image::open(tar_harom.cel().join("k3.jpg"))
        .map_err(|e| e.to_string())?
        .into_rgb8();
    assert_eq!(
        rust_masodik, rust_harmadik,
        "a két szemcselépés utáni második kép nem a harmadik szemcsefolyammal futott"
    );

    let e3 = szemcse_egyezik("szemcse_3", &rust_masodik, &py3)?;
    assert!(
        kepek_osszevetese(&rust_masodik, &py1, 8)?.eltero_arany() > e3.eltero_arany() + 0.10,
        "kontroll py1 nem válik el: {e3:?}"
    );
    assert!(
        kepek_osszevetese(&rust_masodik, &py2, 8)?.eltero_arany() > e3.eltero_arany() + 0.10,
        "kontroll py2 nem válik el: {e3:?}"
    );
    Ok(())
}
