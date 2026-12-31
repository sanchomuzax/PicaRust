use std::fs;
use std::path::PathBuf;
use std::sync::atomic::{AtomicU64, Ordering};

static KOVETKEZO: AtomicU64 = AtomicU64::new(0);

struct TesztMappa(PathBuf);

impl Drop for TesztMappa {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

fn mappa() -> Result<TesztMappa, String> {
    let gyoker = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .ancestors()
        .nth(2)
        .ok_or_else(|| "nem talalhato a munkafa gyokere".to_string())?
        .join(".tmp");
    fs::create_dir_all(&gyoker).map_err(|hiba| hiba.to_string())?;
    let sorszam = KOVETKEZO.fetch_add(1, Ordering::Relaxed);
    let cel = gyoker.join(format!("pmp-table-{}-{sorszam}", std::process::id()));
    fs::create_dir(&cel).map_err(|hiba| hiba.to_string())?;
    Ok(TesztMappa(cel))
}

fn oszlop(tipus: u16, ertekek: &[&[u8]]) -> Result<Vec<u8>, String> {
    let mut adat = Vec::new();
    adat.extend_from_slice(&0x3fcccccd_u32.to_le_bytes());
    adat.extend_from_slice(&tipus.to_le_bytes());
    adat.extend_from_slice(&0x1332_u16.to_le_bytes());
    adat.extend_from_slice(&2_u32.to_le_bytes());
    adat.extend_from_slice(&tipus.to_le_bytes());
    adat.extend_from_slice(&0x1332_u16.to_le_bytes());
    let darabszam = u32::try_from(ertekek.len()).map_err(|hiba| hiba.to_string())?;
    adat.extend_from_slice(&darabszam.to_le_bytes());
    for ertek in ertekek {
        adat.extend_from_slice(ertek);
        if matches!(tipus, 0x00 | 0x06) {
            adat.push(0);
        }
    }
    Ok(adat)
}

#[test]
fn a_sparse_pmp_oszlopok_a_picasapy_futtatott_mereset_adjak() -> Result<(), String> {
    let mappa = mappa()?;
    fs::write(
        mappa.0.join("imagedata_caption.pmp"),
        oszlop(0x00, &[b"", "Tópart".as_bytes(), b"harmadik"]).map_err(|hiba| hiba.to_string())?,
    )
    .map_err(|hiba| hiba.to_string())?;
    fs::write(
        mappa.0.join("imagedata_lat.pmp"),
        oszlop(0x02, &[&0.0_f64.to_le_bytes(), &47.4979_f64.to_le_bytes()])
            .map_err(|hiba| hiba.to_string())?,
    )
    .map_err(|hiba| hiba.to_string())?;

    let tabla =
        crate::pmp_table::read_table(&mappa.0, "imagedata").map_err(|hiba| hiba.to_string())?;

    assert_eq!(tabla.row_count, 3);
    assert_eq!(
        tabla.value("caption", 1),
        Some(&crate::pmp_column::PmpValue::Szoveg("Tópart".to_string()))
    );
    assert_eq!(
        tabla.value("lat", 1),
        Some(&crate::pmp_column::PmpValue::Double(47.4979))
    );
    assert_eq!(tabla.value("lat", 2), None);
    assert_eq!(tabla.value("hianyzik", 0), None);
    Ok(())
}

#[test]
fn ismeretlen_pmp_oszlop_hianyzo_fajlkent_ter_vissza() -> Result<(), String> {
    let mappa = mappa()?;
    let hiba = crate::pmp_table::read_table(&mappa.0, "imagedata")
        .err()
        .ok_or_else(|| "a hiányzó oszlopfájl nem adott hibát".to_string())?;
    assert!(hiba.to_string().contains("imagedata_"));
    Ok(())
}

/// A PicasaPy `test_pmp_oszlop_tipus_2521.py` utolsó esete: a tábla olvasója
/// átadja az oszlopnevet, ezért a rossz típusú `lat` a táblán át is hiba.
#[test]
fn a_tabla_a_rossz_tipusu_lat_oszlopot_elutasitja_2521() -> Result<(), String> {
    let mappa = mappa()?;
    fs::write(
        mappa.0.join("imagedata_lat.pmp"),
        oszlop(0x01, &[&7_u32.to_le_bytes()]).map_err(|hiba| hiba.to_string())?,
    )
    .map_err(|hiba| hiba.to_string())?;

    let hiba = crate::pmp_table::read_table(&mappa.0, "imagedata")
        .err()
        .ok_or_else(|| "a rossz típusú lat oszlop a táblán át nem adott hibát".to_string())?
        .to_string();
    assert!(hiba.contains("lat"), "{hiba}");
    assert!(hiba.contains("0x02"), "{hiba}");
    Ok(())
}
