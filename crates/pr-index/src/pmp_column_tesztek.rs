use std::fs;
use std::path::PathBuf;
use std::sync::atomic::{AtomicU64, Ordering};

static KOVETKEZO: AtomicU64 = AtomicU64::new(0);

struct TesztFajl(PathBuf);

impl Drop for TesztFajl {
    fn drop(&mut self) {
        let _ = fs::remove_file(&self.0);
    }
}

fn fajlnev() -> Result<TesztFajl, String> {
    let mappa = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .ancestors()
        .nth(2)
        .ok_or_else(|| "nem talalhato a munkafa gyokere".to_string())?
        .join(".tmp");
    fs::create_dir_all(&mappa).map_err(|hiba| hiba.to_string())?;
    let sorszam = KOVETKEZO.fetch_add(1, Ordering::Relaxed);
    Ok(TesztFajl(mappa.join(format!(
        "pmp-column-{}-{sorszam}.pmp",
        std::process::id()
    ))))
}

fn fejlec(tipus: u16, darab: u32) -> Vec<u8> {
    let mut adat = Vec::new();
    adat.extend_from_slice(&0x3fcccccd_u32.to_le_bytes());
    adat.extend_from_slice(&tipus.to_le_bytes());
    adat.extend_from_slice(&0x1332_u16.to_le_bytes());
    adat.extend_from_slice(&2_u32.to_le_bytes());
    adat.extend_from_slice(&tipus.to_le_bytes());
    adat.extend_from_slice(&0x1332_u16.to_le_bytes());
    adat.extend_from_slice(&darab.to_le_bytes());
    adat
}

#[test]
fn a_picasapy_altal_olvasott_utf8_oszlop_sorrendben_jon_vissza() -> Result<(), String> {
    let fajl = fajlnev()?;
    let mut adat = fejlec(0x06, 3);
    adat.extend_from_slice("első kép".as_bytes());
    adat.push(0);
    adat.extend_from_slice(b"masodik");
    adat.push(0);
    adat.push(0);
    fs::write(&fajl.0, adat).map_err(|hiba| hiba.to_string())?;

    let oszlop = crate::pmp_column::read_pmp_column(&fajl.0, Some("tags"))
        .map_err(|hiba| hiba.to_string())?;

    assert_eq!(oszlop.field_type, 0x06);
    assert_eq!(
        oszlop.values,
        [
            crate::pmp_column::PmpValue::Szoveg("első kép".to_string()),
            crate::pmp_column::PmpValue::Szoveg("masodik".to_string()),
            crate::pmp_column::PmpValue::Szoveg(String::new()),
        ]
    );
    Ok(())
}

#[test]
fn a_picasapy_altal_mert_elojeles_es_double_tipusok_egyeznek() -> Result<(), String> {
    let fajl = fajlnev()?;
    let mut adat = fejlec(0x07, 2);
    adat.extend_from_slice(&(-86_i32).to_le_bytes());
    adat.extend_from_slice(&19_i32.to_le_bytes());
    fs::write(&fajl.0, adat).map_err(|hiba| hiba.to_string())?;

    let elojeles =
        crate::pmp_column::read_pmp_column(&fajl.0, None).map_err(|hiba| hiba.to_string())?;
    assert_eq!(
        elojeles.values,
        [
            crate::pmp_column::PmpValue::I32(-86),
            crate::pmp_column::PmpValue::I32(19),
        ]
    );

    let mut adat = fejlec(0x02, 2);
    adat.extend_from_slice(&47.4979_f64.to_le_bytes());
    adat.extend_from_slice(&19.0402_f64.to_le_bytes());
    fs::write(&fajl.0, adat).map_err(|hiba| hiba.to_string())?;
    let double = crate::pmp_column::read_pmp_column(&fajl.0, Some("lat"))
        .map_err(|hiba| hiba.to_string())?;
    assert_eq!(
        double.values,
        [
            crate::pmp_column::PmpValue::Double(47.4979),
            crate::pmp_column::PmpValue::Double(19.0402),
        ]
    );
    Ok(())
}

#[test]
fn a_serult_header_es_csonka_adat_hiba() -> Result<(), String> {
    let fajl = fajlnev()?;
    fs::write(&fajl.0, [0_u8; 10]).map_err(|hiba| hiba.to_string())?;
    assert!(crate::pmp_column::read_pmp_column(&fajl.0, None).is_err());

    let mut adat = fejlec(0x06, 1);
    adat.extend_from_slice(b"lezaratlan");
    fs::write(&fajl.0, adat).map_err(|hiba| hiba.to_string())?;
    assert!(crate::pmp_column::read_pmp_column(&fajl.0, None).is_err());
    Ok(())
}

/// A PicasaPy `test_pmp_oszlop_tipus_2521.py` esetei: a mért oszloptípus
/// eltérése hiba, a `star` és az ismeretlen oszlop elvárás nélkül megy át.
#[test]
fn a_rossz_tipusu_lat_oszlop_hibat_ad_2521() -> Result<(), String> {
    let fajl = fajlnev()?;
    let mut adat = fejlec(0x01, 1);
    adat.extend_from_slice(&7_u32.to_le_bytes());
    fs::write(&fajl.0, adat).map_err(|hiba| hiba.to_string())?;

    let hiba = crate::pmp_column::read_pmp_column(&fajl.0, Some("lat"))
        .err()
        .ok_or_else(|| "a rossz típusú lat oszlop nem adott hibát".to_string())?
        .to_string();
    assert!(hiba.contains("lat"), "{hiba}");
    assert!(hiba.contains("0x02"), "{hiba}");
    assert!(hiba.contains("0x01"), "{hiba}");

    // Név nélkül a régi út megy: az érték némán beolvasódik.
    let regi =
        crate::pmp_column::read_pmp_column(&fajl.0, None).map_err(|hiba| hiba.to_string())?;
    assert_eq!(regi.values, [crate::pmp_column::PmpValue::U32(7)]);
    Ok(())
}

#[test]
fn a_helyes_tipus_a_star_es_az_ismeretlen_oszlop_atmegy_2521() -> Result<(), String> {
    let fajl = fajlnev()?;
    let mut adat = fejlec(0x02, 1);
    adat.extend_from_slice(&1.5_f64.to_le_bytes());
    fs::write(&fajl.0, adat).map_err(|hiba| hiba.to_string())?;
    let lat = crate::pmp_column::read_pmp_column(&fajl.0, Some("lat"))
        .map_err(|hiba| hiba.to_string())?;
    assert_eq!(lat.values, [crate::pmp_column::PmpValue::Double(1.5)]);

    // A star örökölt oszlop, típus-elvárás nélkül, bármilyen típussal átmegy.
    let mut adat = fejlec(0x03, 1);
    adat.push(1);
    fs::write(&fajl.0, adat).map_err(|hiba| hiba.to_string())?;
    let star = crate::pmp_column::read_pmp_column(&fajl.0, Some("star"))
        .map_err(|hiba| hiba.to_string())?;
    assert_eq!(star.values, [crate::pmp_column::PmpValue::I8(1)]);

    // A táblán kívüli névre nincs elvárás.
    let mut adat = fejlec(0x01, 1);
    adat.extend_from_slice(&3_u32.to_le_bytes());
    fs::write(&fajl.0, adat).map_err(|hiba| hiba.to_string())?;
    let ismeretlen = crate::pmp_column::read_pmp_column(&fajl.0, Some("nincs_ilyen"))
        .map_err(|hiba| hiba.to_string())?;
    assert_eq!(ismeretlen.values, [crate::pmp_column::PmpValue::U32(3)]);
    Ok(())
}

/// A megadott típusú, egyrekordos oszlop a fajtájához illő törzzsel.
fn egyrekordos_oszlop(tipus: u16) -> Vec<u8> {
    let mut adat = fejlec(tipus, 1);
    match tipus {
        0x00 | 0x06 => adat.extend_from_slice(b"x\0"),
        0x02 | 0x04 => adat.extend_from_slice(&7_u64.to_le_bytes()),
        _ => adat.extend_from_slice(&7_u32.to_le_bytes()),
    }
    adat
}

/// A PicasaPy `test_a_MERT_tipusok` megfelelője: a típustábla minden sora
/// átengedi a mért típust, a mástól eltérő típust pedig hibának veszi. A
/// `long` és a `tags` is itt van.
#[test]
fn a_tipustabla_minden_oszlopa_a_mert_tipust_varja_2521() -> Result<(), String> {
    for (oszlop, elvart) in [
        ("caption", 0x00_u16),
        ("rotate", 0x00),
        ("filters", 0x00),
        ("deferredface", 0x00),
        ("deferredregion", 0x00),
        ("geoview", 0x00),
        ("tags", 0x06),
        ("crop64", 0x04),
        ("lat", 0x02),
        ("long", 0x02),
    ] {
        let fajl = fajlnev()?;
        fs::write(&fajl.0, egyrekordos_oszlop(elvart)).map_err(|hiba| hiba.to_string())?;
        let jo = crate::pmp_column::read_pmp_column(&fajl.0, Some(oszlop))
            .map_err(|hiba| format!("{oszlop}: {hiba}"))?;
        assert_eq!(jo.field_type, elvart, "{oszlop}");

        fs::write(&fajl.0, egyrekordos_oszlop(0x01)).map_err(|hiba| hiba.to_string())?;
        let hiba = crate::pmp_column::read_pmp_column(&fajl.0, Some(oszlop))
            .err()
            .ok_or_else(|| format!("{oszlop}: a rossz típus nem adott hibát"))?
            .to_string();
        assert!(hiba.contains(oszlop), "{hiba}");
        assert!(hiba.contains(&format!("{elvart:#04x}")), "{hiba}");
        assert!(hiba.contains("0x01"), "{hiba}");
    }
    Ok(())
}

/// A hibaüzenet a fájlt is megnevezi, ahogy a PicasaPy: a típuseltérés és a
/// fejléc hibái egyaránt.
#[test]
fn a_hibauzenet_megnevezi_a_fajlt() -> Result<(), String> {
    let fajl = fajlnev()?;
    let nev = fajl.0.display().to_string();
    let mut hibas_magic = egyrekordos_oszlop(0x02);
    hibas_magic[0] = 0;
    let mut eltero_mezotipus = egyrekordos_oszlop(0x02);
    eltero_mezotipus[12] = 0x07;
    let mut hibas_konstans = egyrekordos_oszlop(0x02);
    hibas_konstans[8] = 3;
    let ismeretlen_tipus = egyrekordos_oszlop(0x09);
    for (eset, oszlop, adat) in [
        ("rossz oszloptípus", Some("long"), egyrekordos_oszlop(0x01)),
        ("magic", None, hibas_magic),
        ("mezőtípus", None, eltero_mezotipus),
        ("konstans", None, hibas_konstans),
        ("ismeretlen típuskód", None, ismeretlen_tipus),
    ] {
        fs::write(&fajl.0, adat).map_err(|hiba| hiba.to_string())?;
        let hiba = crate::pmp_column::read_pmp_column(&fajl.0, oszlop)
            .err()
            .ok_or_else(|| format!("{eset}: nem adott hibát"))?
            .to_string();
        assert!(hiba.contains(&nev), "{eset}: {hiba}");
    }
    Ok(())
}
