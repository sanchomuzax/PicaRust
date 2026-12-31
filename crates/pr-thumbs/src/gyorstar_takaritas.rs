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

/// A bejegyzés az átnézés kezdetének idejét írja, nem a vége idejét: így az
/// átnézés közben készült bélyegkép sem marad észrevétlen a következő
/// induláskor, mert a gyökér módosítási ideje későbbi lesz nála.
fn bejegyzes_ir(gyoker: &Path, ossz: u64, kezdet: u64) {
    let _ = std::fs::write(gyoker.join(BEJEGYZES_FAJL), format!("{kezdet}:{ossz}"));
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

/// A nagy szint almappáinak legkésőbbi módosítási ideje. Olvasási hibánál
/// `None`, ilyenkor az átnézés nem maradhat ki. Ha nincs nagy szintű
/// almappa, az idő nulla.
fn nagy_szint_ideje(gyoker: &Path) -> Option<u64> {
    let mut legkesobbi = 0u64;
    for elem in std::fs::read_dir(gyoker).ok()? {
        let elem = elem.ok()?;
        let nev = elem.file_name();
        let Some(szam) = nev.to_str().and_then(|nev| nev.strip_prefix("sz")) else {
            continue;
        };
        if szam.is_empty() || !szam.bytes().all(|b| b.is_ascii_digit()) {
            continue;
        }
        // csak a mappa szint, az ilyen nevű fájl nem
        if elem.file_type().ok()?.is_dir() {
            legkesobbi = legkesobbi.max(gyoker_ideje(&elem.path())?);
        }
    }
    Some(legkesobbi)
}

/// Az átnézés kimarad, ha a bejegyzés egy napnál frissebb, a méret a
/// korlát alatt volt, és sem a gyökér, sem a nagy szint almappája nem
/// változott az átnézés kezdete óta. Azonos másodperc már változás, ahogy
/// a PicasaPy is kezeli, mert a bejegyzés egész másodpercet tart.
fn kihagyhato(
    ido: u64,
    meret: u64,
    gyoker_ido: Option<u64>,
    nagy_ido: Option<u64>,
    korlat: u64,
    most: u64,
) -> bool {
    most.saturating_sub(ido) < SZUNET_MASODPERC
        && meret <= korlat
        && gyoker_ido.is_some_and(|gyoker_ido| gyoker_ido < ido)
        && nagy_ido.is_some_and(|nagy_ido| nagy_ido < ido)
}

/// A takarítás, ha kell: friss bejegyzés és változatlan gyökér mellett
/// kimarad, a korlát felett viszont azonnal fut. A visszatérés a törölt
/// bájtok száma.
pub fn szukseg_eseten(gyoker: &Path, korlat: u64) -> u64 {
    if !gyoker.is_dir() {
        return 0;
    }
    let kezdet = most_masodperc();
    if let Some((ido, meret)) = bejegyzes_olvas(gyoker) {
        if kihagyhato(
            ido,
            meret,
            gyoker_ideje(gyoker),
            nagy_szint_ideje(gyoker),
            korlat,
            kezdet,
        ) {
            return 0;
        }
    }
    takarit_kezdettel(gyoker, korlat, kezdet)
}

/// Egy gyorstárfájl: használat ideje, mérete és útvonala.
type Fajl = (SystemTime, u64, PathBuf);

/// A program saját bélyegképe: a neve 16 jegyű, kisbetűs hexadecimális
/// kulcs és jpg végződés, ahogy a bélyegkép készítése adja. Más fájl sem
/// a méretbe nem számít, sem törlésre nem kerülhet.
fn sajat_belyegkep(ut: &Path) -> bool {
    ut.extension().is_some_and(|veg| veg == "jpg")
        && ut.file_stem().is_some_and(|nev| {
            nev.to_str().is_some_and(|nev| {
                nev.len() == 16
                    && nev
                        .chars()
                        .all(|jegy| jegy.is_ascii_digit() || ('a'..='f').contains(&jegy))
            })
        })
}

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
            } else if adatok.is_file() && sajat_belyegkep(&ut) {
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

/// Az üres almappák eltávolítása minden szinten, a gyökér marad. A
/// mélyebb mappa előbb kerül sorra, hogy a szülője is üres legyen.
fn ures_mappak(gyoker: &Path) {
    let mut mappak = Vec::new();
    let mut varakozok = vec![gyoker.to_path_buf()];
    while let Some(mappa) = varakozok.pop() {
        let Ok(elemek) = std::fs::read_dir(&mappa) else {
            continue;
        };
        for elem in elemek.flatten() {
            if elem.path().is_dir() {
                varakozok.push(elem.path());
                mappak.push(elem.path());
            }
        }
    }
    mappak.sort_by_key(|mappa| std::cmp::Reverse(mappa.components().count()));
    for mappa in mappak {
        let _ = std::fs::remove_dir(mappa);
    }
}

/// A gyorstár takarítása a korlátig, a legrégebben használt fájlokkal
/// kezdve. Nem létező gyökérnél nulla, hiba nélkül.
pub fn takarit(gyoker: &Path, korlat: u64) -> u64 {
    takarit_kezdettel(gyoker, korlat, most_masodperc())
}

fn takarit_kezdettel(gyoker: &Path, korlat: u64, kezdet: u64) -> u64 {
    if !gyoker.is_dir() {
        return 0;
    }
    let (mut lista, mut ossz) = fajlok(gyoker);
    if ossz <= korlat {
        bejegyzes_ir(gyoker, ossz, kezdet);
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
    bejegyzes_ir(gyoker, ossz, kezdet);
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
        fajl_ir(&gyoker.join("ffffffffffffffff.jpg"), 100)?;
        fajl_ir(&gyoker.join("ab/8888888888888888.jpg"), 100)?;
        fajl_ir(&gyoker.join("0000000000000000.jpg"), 100)?;
        fajl_ir(&gyoker.join("jegyzet.txt"), 500)?;
        fajl_ir(&gyoker.join("idegen.jpg"), 500)?;
        assert_eq!(takarit(&gyoker, 150), 200);
        assert!(!gyoker.join("ffffffffffffffff.jpg").exists());
        assert!(!gyoker.join("ab/8888888888888888.jpg").exists());
        assert!(!gyoker.join("ab").exists(), "az üres almappa marad");
        assert!(gyoker.join("0000000000000000.jpg").is_file());
        assert!(gyoker.join("jegyzet.txt").is_file(), "más fájl törlődött");
        assert!(gyoker.join("idegen.jpg").is_file(), "idegen kép törlődött");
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
        fajl_ir(&gyoker.join("0123456789abcdef.jpg"), 10)?;
        assert_eq!(takarit(&gyoker, 100), 0);
        assert!(gyoker.join("0123456789abcdef.jpg").is_file());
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
        fajl_ir(&gyoker.join("0123456789abcdef.jpg"), 300)?;
        let kesobb = most_masodperc() + 60;
        let bejegyzes = gyoker.join(BEJEGYZES_FAJL);
        std::fs::write(&bejegyzes, format!("{kesobb}:50")).map_err(hiba)?;
        assert_eq!(
            szukseg_eseten(&gyoker, 100),
            0,
            "friss bejegyzésnél is futott"
        );
        assert!(gyoker.join("0123456789abcdef.jpg").is_file());
        std::fs::write(&bejegyzes, format!("{kesobb}:300")).map_err(hiba)?;
        assert_eq!(
            szukseg_eseten(&gyoker, 100),
            300,
            "a korlát felett kimaradt"
        );
        assert!(!gyoker.join("0123456789abcdef.jpg").exists());
        let _ = std::fs::remove_dir_all(&gyoker);
        Ok(())
    }

    fn idok_beallit(ut: &Path, hozzaferes: u64, modositas: u64) -> Result<(), String> {
        let fajl = std::fs::OpenOptions::new()
            .write(true)
            .open(ut)
            .map_err(hiba)?;
        fajl.set_times(
            std::fs::FileTimes::new()
                .set_accessed(UNIX_EPOCH + std::time::Duration::from_secs(hozzaferes))
                .set_modified(UNIX_EPOCH + std::time::Duration::from_secs(modositas)),
        )
        .map_err(hiba)
    }

    #[test]
    fn a_bejegyzes_az_atnezes_kezdetet_irja() -> Result<(), String> {
        let gyoker =
            std::env::temp_dir().join(format!("pr-gyorstar-kezdet-1027-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&gyoker);
        std::fs::create_dir_all(&gyoker).map_err(hiba)?;
        fajl_ir(&gyoker.join("0123456789abcdef.jpg"), 10)?;
        let kezdet = most_masodperc().saturating_sub(3600);
        assert_eq!(takarit_kezdettel(&gyoker, 100, kezdet), 0);
        let (ido, meret) = bejegyzes_olvas(&gyoker).ok_or("nincs bejegyzés")?;
        assert_eq!(ido, kezdet, "a bejegyzés nem a kezdet idejét írja");
        assert_eq!(meret, 10);
        let _ = std::fs::remove_dir_all(&gyoker);
        Ok(())
    }

    #[test]
    fn csak_a_sajat_kulcsu_belyegkep_torlodik() -> Result<(), String> {
        let gyoker =
            std::env::temp_dir().join(format!("pr-gyorstar-sajat-1027-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&gyoker);
        std::fs::create_dir_all(&gyoker).map_err(hiba)?;
        fajl_ir(&gyoker.join("0123456789abcdef.jpg"), 300)?;
        // rövid név, nem hexadecimális jegy, nagybetűs kulcs és hosszú kulcs; a nagybetűs név
        // más jegyekből áll, mert Windowson a csak betűméretben eltérő név ugyanaz a fájl
        for nev in [
            "rovid.jpg",
            "gggggggggggggggg.jpg",
            "FEDCBA9876543210.jpg",
            "0123456789abcdef0.jpg",
        ] {
            fajl_ir(&gyoker.join(nev), 300)?;
        }
        assert_eq!(takarit(&gyoker, 100), 300);
        assert!(!gyoker.join("0123456789abcdef.jpg").exists());
        for nev in [
            "rovid.jpg",
            "gggggggggggggggg.jpg",
            "FEDCBA9876543210.jpg",
            "0123456789abcdef0.jpg",
        ] {
            assert!(gyoker.join(nev).is_file(), "idegen fájl törlődött: {nev}");
        }
        let _ = std::fs::remove_dir_all(&gyoker);
        Ok(())
    }

    #[test]
    fn napi_kihagyas_es_oreg_bejegyzes_utan_futas() -> Result<(), String> {
        let most = 2_000_000_000u64;
        // egy napon belül, korlát alatt és változatlan gyökérrel kimarad
        assert!(kihagyhato(
            most - 3600,
            50,
            Some(most - 3601),
            Some(0),
            100,
            most
        ));
        // azonos másodperces módosítás már változás, ahogy a PicasaPy is
        // kezeli, és olvasási hiba mellett sem maradhat ki az átnézés
        assert!(!kihagyhato(
            most - 3600,
            50,
            Some(most - 3601),
            Some(most - 3600),
            100,
            most
        ));
        assert!(!kihagyhato(
            most - 3600,
            50,
            Some(most - 3601),
            None,
            100,
            most
        ));
        assert!(!kihagyhato(most - 3600, 50, None, Some(0), 100, most));
        // frissebb nagy szintű almappa mellett sem hagyható ki
        assert!(!kihagyhato(
            most - 3600,
            50,
            Some(most - 3601),
            Some(most - 60),
            100,
            most
        ));
        // pontosan egy nap után már nem hagyható ki
        assert!(!kihagyhato(
            most - SZUNET_MASODPERC,
            50,
            Some(most - SZUNET_MASODPERC),
            Some(0),
            100,
            most
        ));
        // korlát feletti mérettel és változott gyökérrel sem hagyható ki
        assert!(!kihagyhato(
            most - 3600,
            300,
            Some(most - 3600),
            Some(0),
            100,
            most
        ));
        assert!(!kihagyhato(
            most - 3600,
            50,
            Some(most - 60),
            Some(0),
            100,
            most
        ));
        // régi bejegyzés mellett a takarítás valóban lefut és töröl
        let gyoker =
            std::env::temp_dir().join(format!("pr-gyorstar-napi-1027-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&gyoker);
        std::fs::create_dir_all(&gyoker).map_err(hiba)?;
        fajl_ir(&gyoker.join("0123456789abcdef.jpg"), 300)?;
        let regi = most_masodperc().saturating_sub(SZUNET_MASODPERC + 3600);
        std::fs::write(gyoker.join(BEJEGYZES_FAJL), format!("{regi}:50")).map_err(hiba)?;
        assert_eq!(szukseg_eseten(&gyoker, 100), 300);
        assert!(!gyoker.join("0123456789abcdef.jpg").exists());
        let _ = std::fs::remove_dir_all(&gyoker);
        Ok(())
    }

    #[test]
    fn a_sorrend_a_beallitott_fajlidoket_koveti() -> Result<(), String> {
        let gyoker =
            std::env::temp_dir().join(format!("pr-gyorstar-sorrend-1027-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&gyoker);
        std::fs::create_dir_all(&gyoker).map_err(hiba)?;
        // a nevek sorrendje fordított a kor szerinti sorrendhez képest, a
        // középső fájl módosítása régi, a hozzáférése friss
        fajl_ir(&gyoker.join("ffffffffffffffff.jpg"), 100)?;
        fajl_ir(&gyoker.join("8888888888888888.jpg"), 100)?;
        fajl_ir(&gyoker.join("0000000000000000.jpg"), 100)?;
        idok_beallit(&gyoker.join("ffffffffffffffff.jpg"), 1000, 1000)?;
        idok_beallit(&gyoker.join("8888888888888888.jpg"), 2500, 500)?;
        idok_beallit(&gyoker.join("0000000000000000.jpg"), 3000, 3000)?;
        assert_eq!(takarit(&gyoker, 150), 200);
        assert!(!gyoker.join("ffffffffffffffff.jpg").exists());
        assert!(!gyoker.join("8888888888888888.jpg").exists());
        assert!(gyoker.join("0000000000000000.jpg").is_file());
        let _ = std::fs::remove_dir_all(&gyoker);
        Ok(())
    }

    #[test]
    fn a_torolt_belyegkep_ujra_elkeszul() -> Result<(), String> {
        let alap =
            std::env::temp_dir().join(format!("pr-gyorstar-ujra-1027-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&alap);
        std::fs::create_dir_all(&alap).map_err(hiba)?;
        let forras = alap.join("forras.jpg");
        image::RgbImage::from_pixel(200, 100, image::Rgb([40, 80, 120]))
            .save(&forras)
            .map_err(hiba)?;
        let gyorstar = alap.join("gyorstar");
        let elso = crate::belyegkep::betolt_vagy_keszit(&forras, 1, 1, &gyorstar, |_| {})?;
        assert_eq!((elso.szel, elso.mag), (144, 72));
        let cel = crate::belyegkep::gyorstar_ut(&gyorstar, &forras, 1, 1);
        assert!(cel.is_file(), "a bélyegkép nem készült el");
        let torolt = takarit(&gyorstar.join("belyegkep"), 1);
        assert!(torolt > 0, "a takarítás nem törölt");
        assert!(!cel.exists(), "a bélyegkép megmaradt");
        let masodik = crate::belyegkep::betolt_vagy_keszit(&forras, 1, 1, &gyorstar, |_| {})?;
        assert_eq!((masodik.szel, masodik.mag), (144, 72));
        assert!(cel.is_file(), "a törölt bélyegkép nem készült újra");
        let _ = std::fs::remove_dir_all(&alap);
        Ok(())
    }

    #[test]
    fn a_szintek_ures_mappai_is_eltunnek() -> Result<(), String> {
        let gyoker =
            std::env::temp_dir().join(format!("pr-gyorstar-szintek-1027-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&gyoker);
        std::fs::create_dir_all(gyoker.join("ab/cd")).map_err(hiba)?;
        fajl_ir(&gyoker.join("ab/cd/ffffffffffffffff.jpg"), 100)?;
        fajl_ir(&gyoker.join("ab/8888888888888888.jpg"), 100)?;
        fajl_ir(&gyoker.join("0000000000000000.jpg"), 100)?;
        assert_eq!(takarit(&gyoker, 150), 200);
        assert!(!gyoker.join("ab/cd").exists(), "a mélyebb szint marad");
        assert!(!gyoker.join("ab").exists(), "a felső szint marad");
        assert!(gyoker.join("0000000000000000.jpg").is_file());
        assert!(gyoker.is_dir(), "a gyökér eltűnt");
        let _ = std::fs::remove_dir_all(&gyoker);
        Ok(())
    }

    /// A korlát közös: a 144-es szint fájljai a gyökérben, a 256-osé a
    /// `sz256` almappa alatt vannak, a takarítás mindkettőt számolja és a
    /// legrégebbi törlődik, szinttől függetlenül.
    #[test]
    fn a_korlat_es_a_takaritas_mindket_szintre_hat() -> Result<(), String> {
        let gyoker =
            std::env::temp_dir().join(format!("pr-gyorstar-ketszint-1027-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&gyoker);
        std::fs::create_dir_all(gyoker.join("sz256")).map_err(hiba)?;
        fajl_ir(&gyoker.join("sz256/ffffffffffffffff.jpg"), 100)?;
        fajl_ir(&gyoker.join("8888888888888888.jpg"), 100)?;
        fajl_ir(&gyoker.join("sz256/0000000000000000.jpg"), 100)?;
        // közös korlát: 300 bájtból 150 maradhat, a két legrégebbi törlődik
        assert_eq!(takarit(&gyoker, 150), 200);
        assert!(!gyoker.join("sz256/ffffffffffffffff.jpg").exists());
        assert!(!gyoker.join("8888888888888888.jpg").exists());
        assert!(gyoker.join("sz256/0000000000000000.jpg").is_file());
        // a maradék méret a bejegyzésben is a két szint együttese
        let (_, meret) = bejegyzes_olvas(&gyoker).ok_or("nincs bejegyzés")?;
        assert_eq!(meret, 100);
        let _ = std::fs::remove_dir_all(&gyoker);
        Ok(())
    }

    /// Valódi `sz256` mappával: a gyökér változatlan, csak a nagy szint
    /// nőtt a bejegyzés óta, az átnézés mégis lefut és töröl.
    // mappát Windowson nem nyit meg a File::open, ott ez a próba nem fut
    #[cfg(unix)]
    #[test]
    fn a_csak_sz256ban_nott_gyorstar_is_sorra_kerul() -> Result<(), String> {
        let gyoker =
            std::env::temp_dir().join(format!("pr-gyorstar-sz256-1027-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&gyoker);
        std::fs::create_dir_all(gyoker.join("sz256")).map_err(hiba)?;
        fajl_ir(&gyoker.join("sz256/0123456789abcdef.jpg"), 300)?;
        let ido = most_masodperc().saturating_sub(60);
        std::fs::write(gyoker.join(BEJEGYZES_FAJL), format!("{ido}:50")).map_err(hiba)?;
        let mappa_ido = |ut: &Path, masodperc: u64| -> Result<(), String> {
            std::fs::File::open(ut)
                .map_err(hiba)?
                .set_times(
                    std::fs::FileTimes::new()
                        .set_modified(UNIX_EPOCH + std::time::Duration::from_secs(masodperc)),
                )
                .map_err(hiba)
        };
        // mindkét mappa a bejegyzés előtti: az átnézés kimarad
        mappa_ido(&gyoker, ido - 10)?;
        mappa_ido(&gyoker.join("sz256"), ido - 10)?;
        assert_eq!(szukseg_eseten(&gyoker, 100), 0, "változatlanul is futott");
        assert!(gyoker.join("sz256/0123456789abcdef.jpg").is_file());
        // csak a sz256 mozdult, a bejegyzéssel azonos másodpercben: az is
        // változás, sorra kerül és töröl
        mappa_ido(&gyoker.join("sz256"), ido)?;
        assert_eq!(
            szukseg_eseten(&gyoker, 100),
            300,
            "a sz256 növekedése kimaradt"
        );
        assert!(!gyoker.join("sz256/0123456789abcdef.jpg").exists());
        let _ = std::fs::remove_dir_all(&gyoker);
        Ok(())
    }

    #[test]
    fn a_korlat_a_picasapy_ertek() {
        assert_eq!(KORLAT, 512 * 1024 * 1024);
    }
}
