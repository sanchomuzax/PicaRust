//! A bélyegképek lemezes gyorstára méretkorlátja (#1027), a PicasaPy nyomán.
//!
//! A gyorstár kulcsa a fájl útvonalából, méretéből és módosítási idejéből
//! áll, ezért minden változás új fájlt szül, a régi maguktól nem tűnnek el.
//! A takarítás a legrégebben használt fájlokat törli, amíg a teljes méret a
//! korlát alá nem esik. A használat ideje a hozzáférési és a módosítási idő
//! közül a későbbi. Minden fájlhiba némán kimarad: a gyorstár tartalma
//! újra készíthető.

use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

/// A gyorstár méretkorlátja bájtban, ahogy a PicasaPy beállítása.
pub const KORLAT: u64 = 512 * 1024 * 1024;
/// A takarítás legfeljebb naponta fut, ha a méret a korlát alatt van.
const SZUNET_MASODPERC: u64 = 86_400;
/// A legutóbbi takarítás idejét és méretét őrző fájl neve.
const BEJEGYZES_FAJL: &str = ".prune_stamp";

/// A takarítás indítása háttérszálon, az indulást nem lassítja.
/// A gyorstár gyökere alatt csak a bélyegkép almappa a cél, más fájl nem
/// törlődik.
pub fn indits_hatterben(gyorstar: &Path) {
    let gyoker = gyorstar.join("belyegkep");
    std::thread::spawn(move || {
        szukseg_eseten(&gyoker, KORLAT);
    });
}

fn most_masodperc() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|ido| ido.as_secs())
        .unwrap_or(0)
}

fn bejegyzes_olvas(gyoker: &Path) -> Option<(u64, u64)> {
    let szoveg = std::fs::read_to_string(gyoker.join(BEJEGYZES_FAJL)).ok()?;
    let (ido, meret) = szoveg.split_once(':')?;
    Some((ido.trim().parse().ok()?, meret.trim().parse().ok()?))
}

fn bejegyzes_ir(gyoker: &Path, ossz: u64) {
    let _ = std::fs::write(
        gyoker.join(BEJEGYZES_FAJL),
        format!("{}:{ossz}", most_masodperc()),
    );
}

/// A gyökér módosítási ideje másodpercben, ha olvasható.
fn gyoker_ideje(gyoker: &Path) -> Option<u64> {
    std::fs::metadata(gyoker)
        .ok()?
        .modified()
        .ok()?
        .duration_since(UNIX_EPOCH)
        .ok()
        .map(|ido| ido.as_secs())
}

/// A takarítás, ha kell: friss bejegyzés és változatlan gyökér mellett
/// kimarad, a korlát felett viszont azonnal fut. A visszatérés a törölt
/// bájtok száma.
pub fn szukseg_eseten(gyoker: &Path, korlat: u64) -> u64 {
    if !gyoker.is_dir() {
        return 0;
    }
    if let Some((ido, meret)) = bejegyzes_olvas(gyoker) {
        let friss = most_masodperc().saturating_sub(ido) < SZUNET_MASODPERC;
        let valtozatlan = gyoker_ideje(gyoker).is_some_and(|gyoker_ido| gyoker_ido <= ido);
        if friss && meret <= korlat && valtozatlan {
            return 0;
        }
    }
    takarit(gyoker, korlat)
}

/// Egy gyorstárfájl: használat ideje, mérete és útvonala.
type Fajl = (SystemTime, u64, PathBuf);

fn fajlok(gyoker: &Path) -> (Vec<Fajl>, u64) {
    let mut lista = Vec::new();
    let mut ossz = 0u64;
    let mut varakozok = vec![gyoker.to_path_buf()];
    while let Some(mappa) = varakozok.pop() {
        let Ok(elemek) = std::fs::read_dir(&mappa) else {
            continue;
        };
        for elem in elemek.flatten() {
            let ut = elem.path();
            let Ok(adatok) = elem.metadata() else {
                continue;
            };
            if adatok.is_dir() {
                varakozok.push(ut);
            } else if adatok.is_file() && ut.extension().is_some_and(|veg| veg == "jpg") {
                let hasznalat = match (adatok.accessed(), adatok.modified()) {
                    (Ok(hozzaferes), Ok(modositas)) => hozzaferes.max(modositas),
                    (Ok(hozzaferes), Err(_)) => hozzaferes,
                    (Err(_), Ok(modositas)) => modositas,
                    (Err(_), Err(_)) => UNIX_EPOCH,
                };
                ossz += adatok.len();
                lista.push((hasznalat, adatok.len(), ut));
            }
        }
    }
    (lista, ossz)
}

/// Az üres almappák eltávolítása, a gyökér marad.
fn ures_mappak(gyoker: &Path) {
    let Ok(elemek) = std::fs::read_dir(gyoker) else {
        return;
    };
    for elem in elemek.flatten() {
        if elem.path().is_dir() {
            let _ = std::fs::remove_dir(elem.path());
        }
    }
}

/// A gyorstár takarítása a korlátig, a legrégebben használt fájlokkal
/// kezdve. Nem létező gyökérnél nulla, hiba nélkül.
pub fn takarit(gyoker: &Path, korlat: u64) -> u64 {
    if !gyoker.is_dir() {
        return 0;
    }
    let (mut lista, mut ossz) = fajlok(gyoker);
    if ossz <= korlat {
        bejegyzes_ir(gyoker, ossz);
        return 0;
    }
    lista.sort_by(|a, b| a.0.cmp(&b.0).then_with(|| a.2.cmp(&b.2)));
    let mut torolt = 0u64;
    for (_, meret, ut) in lista {
        if ossz <= korlat {
            break;
        }
        if std::fs::remove_file(&ut).is_ok() {
            ossz -= meret;
            torolt += meret;
        }
    }
    ures_mappak(gyoker);
    bejegyzes_ir(gyoker, ossz);
    torolt
}

#[cfg(test)]
mod tesztek {
    use super::*;

    fn hiba(e: impl std::fmt::Display) -> String {
        e.to_string()
    }

    fn fajl_ir(ut: &Path, meret: usize) -> Result<(), String> {
        std::fs::write(ut, vec![7u8; meret]).map_err(hiba)?;
        std::thread::sleep(std::time::Duration::from_millis(5));
        Ok(())
    }

    #[test]
    fn a_legregebbi_fajlok_torlodnek_a_korlatig() -> Result<(), String> {
        let gyoker = std::env::temp_dir().join(format!("pr-gyorstar-1027-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&gyoker);
        std::fs::create_dir_all(gyoker.join("ab")).map_err(hiba)?;
        // a betűrend a korral ellentétes, így csak a kor szerinti sorrend jó
        fajl_ir(&gyoker.join("z-regi.jpg"), 100)?;
        fajl_ir(&gyoker.join("ab/kozep.jpg"), 100)?;
        fajl_ir(&gyoker.join("a-uj.jpg"), 100)?;
        fajl_ir(&gyoker.join("jegyzet.txt"), 500)?;
        assert_eq!(takarit(&gyoker, 150), 200);
        assert!(!gyoker.join("z-regi.jpg").exists());
        assert!(!gyoker.join("ab/kozep.jpg").exists());
        assert!(!gyoker.join("ab").exists(), "az üres almappa marad");
        assert!(gyoker.join("a-uj.jpg").is_file());
        assert!(gyoker.join("jegyzet.txt").is_file(), "más fájl törlődött");
        assert!(gyoker.join(BEJEGYZES_FAJL).is_file());
        let _ = std::fs::remove_dir_all(&gyoker);
        Ok(())
    }

    #[test]
    fn korlat_alatt_es_hianyzo_gyokernel_nincs_torles() -> Result<(), String> {
        let gyoker =
            std::env::temp_dir().join(format!("pr-gyorstar-kicsi-1027-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&gyoker);
        std::fs::create_dir_all(&gyoker).map_err(hiba)?;
        fajl_ir(&gyoker.join("kep.jpg"), 10)?;
        assert_eq!(takarit(&gyoker, 100), 0);
        assert!(gyoker.join("kep.jpg").is_file());
        assert_eq!(szukseg_eseten(&gyoker, 100), 0);
        assert_eq!(takarit(&gyoker.join("nincs"), 100), 0);
        assert_eq!(szukseg_eseten(&gyoker.join("nincs"), 100), 0);
        let _ = std::fs::remove_dir_all(&gyoker);
        Ok(())
    }

    /// A friss bejegyzés melletti kihagyás és a korlát feletti azonnali futás: a mappában
    /// mindkétszer a korlátnál több adat van, csak a bejegyzés tartalma más.
    #[test]
    fn friss_bejegyzesnel_kimarad_korlat_felett_azonnal_fut() -> Result<(), String> {
        let gyoker =
            std::env::temp_dir().join(format!("pr-gyorstar-friss-1027-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&gyoker);
        std::fs::create_dir_all(&gyoker).map_err(hiba)?;
        fajl_ir(&gyoker.join("kep.jpg"), 300)?;
        let kesobb = most_masodperc() + 60;
        let bejegyzes = gyoker.join(BEJEGYZES_FAJL);
        std::fs::write(&bejegyzes, format!("{kesobb}:50")).map_err(hiba)?;
        assert_eq!(
            szukseg_eseten(&gyoker, 100),
            0,
            "friss bejegyzésnél is futott"
        );
        assert!(gyoker.join("kep.jpg").is_file());
        std::fs::write(&bejegyzes, format!("{kesobb}:300")).map_err(hiba)?;
        assert_eq!(
            szukseg_eseten(&gyoker, 100),
            300,
            "a korlát felett kimaradt"
        );
        assert!(!gyoker.join("kep.jpg").exists());
        let _ = std::fs::remove_dir_all(&gyoker);
        Ok(())
    }

    #[test]
    fn a_korlat_a_picasapy_ertek() {
        assert_eq!(KORLAT, 512 * 1024 * 1024);
    }
}
