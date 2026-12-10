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

fn fajl() -> Result<TesztFajl, String> {
    let gyoker = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .ancestors()
        .nth(2)
        .ok_or_else(|| "nem talalhato a munkafa gyokere".to_string())?
        .join(".tmp");
    fs::create_dir_all(&gyoker).map_err(|hiba| hiba.to_string())?;
    let sorszam = KOVETKEZO.fetch_add(1, Ordering::Relaxed);
    Ok(TesztFajl(gyoker.join(format!(
        "pmp-thumbindex-{}-{sorszam}.db",
        std::process::id()
    ))))
}

fn meres_minta() -> Vec<u8> {
    let bejegyzesek: [(&str, u32, u32, u8, u64, u64); 4] = [
        ("C:\\kepek\\", u32::MAX, 1, 1, 0, 0),
        (
            "a.jpg",
            0,
            2,
            1,
            132_537_600_000_000_000,
            132_537_700_000_000_000,
        ),
        (
            "D:\\archiv\\B.JPG",
            u32::MAX,
            2,
            1,
            132_537_600_000_000_010,
            132_537_700_000_000_010,
        ),
        ("C:\\kepek-old\\outside.jpg", u32::MAX, 2, 1, 0, 0),
    ];
    let mut adat = Vec::new();
    adat.extend_from_slice(&0x4046_6666_u32.to_le_bytes());
    adat.extend_from_slice(&(bejegyzesek.len() as u32).to_le_bytes());
    for (nev, parent, kind, valid, creation, modified) in bejegyzesek {
        adat.extend_from_slice(nev.as_bytes());
        adat.push(0);
        adat.extend_from_slice(&creation.to_le_bytes());
        adat.extend_from_slice(&modified.to_le_bytes());
        adat.extend_from_slice(&0_u32.to_le_bytes());
        adat.extend_from_slice(&kind.to_le_bytes());
        adat.push(0);
        adat.push(valid);
        adat.extend_from_slice(&parent.to_le_bytes());
    }
    adat
}

#[test]
fn a_thumbindex_utvonal_es_filetime_ertekei_a_picasapy_mereset_adjak() -> Result<(), String> {
    let fajl = fajl()?;
    fs::write(&fajl.0, meres_minta()).map_err(|hiba| hiba.to_string())?;
    let bejegyzesek =
        crate::pmp_thumbindex::read_thumb_index(&fajl.0).map_err(|hiba| hiba.to_string())?;
    let utak: Vec<_> = bejegyzesek
        .iter()
        .map(|bejegyzes| crate::pmp_thumbindex::resolve_path(&bejegyzesek, bejegyzes))
        .collect();
    assert_eq!(
        utak,
        [
            "C:\\kepek\\",
            "C:\\kepek\\a.jpg",
            "D:\\archiv\\B.JPG",
            "C:\\kepek-old\\outside.jpg",
        ]
    );
    assert_eq!(bejegyzesek[1].creation_filetime, 132_537_600_000_000_000);
    assert_eq!(bejegyzesek[1].modified_filetime, 132_537_700_000_000_000);
    Ok(())
}

#[test]
fn az_utvonalat_a_leghosszabb_es_komponenshataros_prefix_irja_at() -> Result<(), String> {
    let lekepzo = crate::pmp_thumbindex::PathRemapper::from_mappings([
        ("C:\\".to_string(), "/drive".to_string()),
        ("C:\\kepek".to_string(), "/photos".to_string()),
        ("D:\\".to_string(), "/archive".to_string()),
    ]);
    assert_eq!(
        lekepzo.remap("c:\\KEPEK\\a.JPG"),
        Some("/photos/a.JPG".to_string())
    );
    assert_eq!(
        lekepzo.remap("C:\\kepek-old\\outside.jpg"),
        Some("/drive/kepek-old/outside.jpg".to_string())
    );
    assert_eq!(
        lekepzo.remap("D:\\archiv\\B.JPG"),
        Some("/archive/archiv/B.JPG".to_string())
    );
    assert_eq!(lekepzo.remap("E:\\masik\\a.jpg"), None);
    Ok(())
}

#[test]
fn a_windowsos_azonos_lekepezes_az_unc_utvonalat_a_picasapy_alakban_hagyja() {
    let lekepzo = crate::pmp_thumbindex::PathRemapper::azonos_lekepezes();
    assert_eq!(
        lekepzo.remap(r"\\NAS\foto\a.jpg").as_deref(),
        Some(crate::picasapy_meres::PICASAPY_UNC_UTVONAL)
    );
}

#[test]
fn a_szakadt_thumbindex_hiba() -> Result<(), String> {
    let fajl = fajl()?;
    fs::write(&fajl.0, [0_u8; 3]).map_err(|hiba| hiba.to_string())?;
    assert!(crate::pmp_thumbindex::read_thumb_index(&fajl.0).is_err());

    let minta = meres_minta();
    fs::write(&fajl.0, &minta[..15]).map_err(|hiba| hiba.to_string())?;
    assert!(crate::pmp_thumbindex::read_thumb_index(&fajl.0).is_err());
    Ok(())
}
