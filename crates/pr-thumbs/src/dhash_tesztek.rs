use std::collections::HashMap;
use std::path::{Path, PathBuf};

use super::{compute_dhash, hamming_distance};

fn picasapy_minta_mappa() -> Result<PathBuf, String> {
    let gyoker = Path::new(env!("CARGO_MANIFEST_DIR"))
        .ancestors()
        .nth(2)
        .ok_or("nem található a munkafa gyökere")?;
    Ok(gyoker.join("crates/pr-app/referencia/picasapy-dedup"))
}

fn picasapy_dhashek(mappa: &Path) -> Result<HashMap<String, u64>, String> {
    let szoveg = std::fs::read_to_string(mappa.join("meres.txt"))
        .map_err(|hiba| format!("meres.txt olvasási hiba: {hiba}"))?;
    let mut eredmeny = HashMap::new();
    for sor in szoveg.lines() {
        let mezok: Vec<&str> = sor.split('\t').collect();
        if mezok.first() == Some(&"dhash") && mezok.len() >= 4 {
            let ertek: u64 = mezok[3]
                .parse()
                .map_err(|hiba| format!("hibás dhash érték: {hiba}"))?;
            eredmeny.insert(mezok[1].to_string(), ertek);
        }
    }
    Ok(eredmeny)
}

#[test]
fn a_dhash_egyezik_a_picasapy_mert_ujjlenyomataival() -> Result<(), String> {
    let alap = picasapy_minta_mappa()?;
    let elvart = picasapy_dhashek(&alap)?;
    assert!(
        !elvart.is_empty(),
        "hiányoznak a dhash sorok a meres.txt-ből"
    );
    let minta = alap.join("minta");
    for (nev, vart_hash) in &elvart {
        let kapott = compute_dhash(&minta.join(nev))
            .ok_or_else(|| format!("a(z) {nev} dhash számítása None lett"))?;
        assert_eq!(
            kapott, *vart_hash,
            "eltérő dHash {nev}: kapott={kapott:#018x}, várt={vart_hash:#018x}"
        );
    }
    let a1 = elvart["a1.jpg"];
    let c1 = elvart["c1.png"];
    let c2 = elvart["c2_mod.jpg"];
    assert_eq!(hamming_distance(c1, c2), 5);
    assert!(hamming_distance(a1, c1) > 10);
    Ok(())
}

#[test]
fn a_nem_letezo_vagy_ures_fajl_none_dhasht_ad() -> Result<(), String> {
    let munkafa = Path::new(env!("CARGO_MANIFEST_DIR"))
        .ancestors()
        .nth(2)
        .ok_or("nem található a munkafa gyökere")?;
    let tmp = munkafa
        .join(".tmp")
        .join(format!("dhash-ures-{}", std::process::id()));
    std::fs::create_dir_all(&tmp).map_err(|h| h.to_string())?;
    let ures = tmp.join("ures.jpg");
    std::fs::write(&ures, []).map_err(|h| h.to_string())?;
    assert_eq!(compute_dhash(&ures), None);
    assert_eq!(compute_dhash(&tmp.join("hianyzo.jpg")), None);
    let _ = std::fs::remove_dir_all(&tmp);
    Ok(())
}
