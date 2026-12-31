//! A végleges törlés esetei a PicasaPy próbái szerint:
//! a kép a kísérőivel együtt megy, a maradt kísérőket a hiba kimondja, és a
//! könyvelés csak az elment kísérők szakaszát törli.

use std::fs;
use std::path::{Path, PathBuf};

use super::{kep_kukaba, kep_kukaba_windows_kerdezett, KukabaHiba};

struct TesztMappa(PathBuf);

impl TesztMappa {
    fn uj(nev: &str) -> Result<Self, String> {
        let ut =
            std::env::temp_dir().join(format!("pr-lomtar-vegleges-{nev}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&ut);
        fs::create_dir_all(&ut).map_err(|hiba| hiba.to_string())?;
        Ok(Self(ut))
    }
}

impl Drop for TesztMappa {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

fn ir(ut: &Path, tartalom: &[u8]) -> Result<(), String> {
    if let Some(szulo) = ut.parent() {
        fs::create_dir_all(szulo).map_err(|hiba| hiba.to_string())?;
    }
    fs::write(ut, tartalom).map_err(|hiba| hiba.to_string())
}

/// A végleges törlés útja: a kísérőket a program saját keresése adja, a
/// rendszerkuka elutasítja a képet, a felhasználó a végleges törlést
/// hagyja jóvá.
fn veglegesen_torol(kep: &Path) -> Result<super::KepTorlesEredmeny, String> {
    let kiserok: Vec<PathBuf> = crate::athelyezes::kisero::kiserok(kep)
        .map_err(|hiba| hiba.to_string())?
        .into_iter()
        .flat_map(|(_, ut)| crate::mentes_masolat::eredeti::allapottal(ut))
        .collect();
    kep_kukaba_windows_kerdezett(kep, &kiserok, |_| Err(KukabaHiba::Azonnali), |_| true)?
        .ok_or_else(|| "a végleges törlés nem futott le".to_owned())
}

#[test]
fn a_vegleges_torles_viszi_az_eredetit_es_a_pillanatkepet() -> Result<(), String> {
    let alap = TesztMappa::uj("teljes")?;
    let mappa = alap.0.join("kepek");
    let eredetik = mappa.join(".picasaoriginals");
    let kep = mappa.join("a.jpg");
    let masik = mappa.join("b.jpg");
    let harmadik = mappa.join("c.jpg");
    ir(&kep, b"szerkesztett")?;
    ir(&masik, b"masik-kep")?;
    ir(&harmadik, b"harmadik-kep")?;
    ir(&eredetik.join("a.jpg"), b"erintetlen")?;
    ir(&eredetik.join("a.1.jpg"), b"pillanatkep")?;
    ir(
        &eredetik.join(".picasapy-snapshots").join("a.2.jpg"),
        b"uj-pillanatkep",
    )?;
    ir(&eredetik.join("b.jpg"), b"b-eredetije")?;
    ir(&eredetik.join("a.jpg.picarust-state"), b"allapot")?;
    ir(
        &eredetik.join(".picasa.ini"),
        b"[a.jpg]\nfilters=redeye=1;\n[a.1.jpg]\nfilters=crop64=1;\n[b.jpg]\nstar=yes\n",
    )?;

    let eredmeny = veglegesen_torol(&kep)?;

    assert_eq!(eredmeny.utolagos_hiba, None);
    assert!(!kep.exists(), "a kép ott maradt");
    assert!(
        !eredetik.join("a.jpg.picarust-state").exists(),
        "az állapotfájl árva maradt"
    );
    assert!(!eredetik.join("a.jpg").exists(), "az eredeti árva maradt");
    assert!(
        !eredetik.join("a.1.jpg").exists(),
        "a pillanatkép árva maradt"
    );
    assert!(
        !eredetik
            .join(".picasapy-snapshots")
            .join("a.2.jpg")
            .exists(),
        "az új helyen álló pillanatkép árva maradt"
    );
    // A kísérők ini-szakaszai törlődnek, a másik képé marad. Minden kísérő
    // külön írást kap, mindegyik .bak másolatot készít, így a végső
    // .bak az utolsó szakasz törlése előtti állapotot mutatja.
    let ini = fs::read_to_string(eredetik.join(".picasa.ini")).map_err(|hiba| hiba.to_string())?;
    assert!(
        !ini.contains("[a.jpg]"),
        "az eredeti szakasza maradt: {ini}"
    );
    assert!(
        !ini.contains("[a.1.jpg]"),
        "a pillanatkép szakasza maradt: {ini}"
    );
    assert!(
        ini.contains("[b.jpg]"),
        "a másik kép szakasza eltűnt: {ini}"
    );
    let bak = fs::read_to_string(eredetik.join(".picasa.ini.bak"))
        .map_err(|hiba| format!("a .bak másolat hiányzik: {hiba}"))?;
    assert!(
        bak.contains("[a.1.jpg]") && bak.contains("[b.jpg]") && !bak.contains("[a.jpg]"),
        "a .bak nem az utolsó törlés előtti állapot: {bak}"
    );
    assert_eq!(
        fs::read(eredetik.join("b.jpg")).map_err(|hiba| hiba.to_string())?,
        b"b-eredetije",
        "a másik kép eredetije megváltozott"
    );
    assert!(eredetik.is_dir(), "a másik eredetijével a mappa is eltűnt");

    // Az azonos nevű új kép nem örökli az idegen eredetit.
    ir(&kep, b"vadonatuj-kep")?;
    let orokolt = crate::athelyezes::kisero::kiserok(&kep).map_err(|hiba| hiba.to_string())?;
    assert!(orokolt.is_empty(), "az új kép idegen eredetit örökölt");

    // Eredeti nélküli kép is törölhető véglegesen: a saját keresés üres
    // listát ad rá, a másik kép eredetije közben a helyén marad.
    let sajat = crate::athelyezes::kisero::kiserok(&harmadik).map_err(|hiba| hiba.to_string())?;
    assert!(sajat.is_empty(), "eredeti nélküli képhez kísérő került");
    let eredmeny = veglegesen_torol(&harmadik)?;
    assert_eq!(eredmeny.utolagos_hiba, None);
    assert!(!harmadik.exists(), "az eredeti nélküli kép ott maradt");
    assert!(masik.exists(), "a másik kép eltűnt");
    assert!(eredetik.join("b.jpg").is_file(), "a másik eredetije eltűnt");
    Ok(())
}

#[test]
fn a_vegleges_torles_maradt_kiserot_kimond_es_a_konyvelese_marad() -> Result<(), String> {
    let alap = TesztMappa::uj("maradt")?;
    let mappa = alap.0.join("kepek");
    let eredetik = mappa.join("Originals");
    let kep = mappa.join("a.jpg");
    let eredeti = eredetik.join("a.jpg");
    let pillanatkep = eredetik.join("a.1.jpg");
    ir(&kep, b"szerkesztett")?;
    ir(&eredeti, b"erintetlen")?;
    // A pillanatkép helyén mappa áll: fájlként nem törölhető, ott marad.
    fs::create_dir_all(&pillanatkep).map_err(|hiba| hiba.to_string())?;
    ir(
        &eredetik.join(".picasa.ini"),
        b"[a.jpg]\nfilters=redeye=1;\n[a.1.jpg]\nfilters=crop64=1;\n",
    )?;

    let eredmeny = veglegesen_torol(&kep)?;

    assert!(!kep.exists(), "a kép ott maradt");
    assert!(!eredeti.exists(), "az eredeti ott maradt");
    assert!(pillanatkep.exists(), "a nem törölhető pillanatkép eltűnt");
    let hiba = eredmeny
        .utolagos_hiba
        .ok_or_else(|| "a maradt kísérő hibája hiányzik".to_owned())?;
    assert!(
        hiba.contains(&pillanatkep.display().to_string()),
        "a hiba nem nevezi meg, mi maradt ott: {hiba}"
    );
    assert!(
        hiba.contains("idegen"),
        "a hiba nem mondja ki a veszélyt, hogy az új kép örökli: {hiba}"
    );
    // A könyvelés csak az elment kísérők szakaszát törli: az ott maradt pillanatkép
    // szakasza megmarad, az elment eredetié törlődik.
    let ini = fs::read_to_string(eredetik.join(".picasa.ini")).map_err(|hiba| hiba.to_string())?;
    assert!(
        !ini.contains("[a.jpg]"),
        "az elment kísérő szakasza maradt: {ini}"
    );
    assert!(
        ini.contains("[a.1.jpg]"),
        "az ott maradt kísérő szakasza eltűnt: {ini}"
    );
    let bak = fs::read_to_string(eredetik.join(".picasa.ini.bak"))
        .map_err(|hiba| format!("a .bak másolat hiányzik: {hiba}"))?;
    assert!(
        bak.contains("[a.jpg]") && bak.contains("[a.1.jpg]"),
        "a .bak nem az ini előző állapota: {bak}"
    );
    Ok(())
}

#[test]
fn nem_irhato_bak_mellett_a_szakasz_marad_es_a_hiba_latszik() -> Result<(), String> {
    let alap = TesztMappa::uj("bak-hiba")?;
    let mappa = alap.0.join("kepek");
    let eredetik = mappa.join(".picasaoriginals");
    let kep = mappa.join("a.jpg");
    ir(&kep, b"szerkesztett")?;
    ir(&eredetik.join("a.jpg"), b"erintetlen")?;
    ir(&eredetik.join(".picasa.ini"), b"[a.jpg]\nstar=yes\n")?;
    // A .bak helyén mappa áll: a másolat nem írható.
    fs::create_dir_all(eredetik.join(".picasa.ini.bak")).map_err(|hiba| hiba.to_string())?;

    let eredmeny = veglegesen_torol(&kep)?;

    assert!(!kep.exists(), "a kép ott maradt");
    assert!(!eredetik.join("a.jpg").exists(), "az eredeti ott maradt");
    let hiba = eredmeny
        .utolagos_hiba
        .ok_or_else(|| "a .bak írásának hibája hiányzik".to_owned())?;
    assert!(!hiba.is_empty(), "a hiba üres");
    // A szakasz bent marad, mert az ini írása a .bak hibáján megáll.
    let ini = fs::read_to_string(eredetik.join(".picasa.ini")).map_err(|hiba| hiba.to_string())?;
    assert!(ini.contains("[a.jpg]"), "a szakasz eltűnt: {ini}");
    Ok(())
}

#[test]
fn a_regi_nevu_ini_erintetlen_marad_es_uj_keszul_a_tartalmabol() -> Result<(), String> {
    // Csak régi nevű ini áll az eredetik mellett: törléskor az érintetlen
    // marad, és új `.picasa.ini` készül a tartalmából, a kísérő szakasza nélkül.
    let alap = TesztMappa::uj("regi-ini")?;
    let mappa = alap.0.join("kepek");
    let eredetik = mappa.join(".picasaoriginals");
    let kep = mappa.join("a.jpg");
    ir(&kep, b"szerkesztett")?;
    ir(&eredetik.join("a.jpg"), b"erintetlen")?;
    ir(&eredetik.join("b.jpg"), b"b-eredetije")?;
    let regi = b"[a.jpg]\nstar=yes\n[b.jpg]\nstar=yes\n";
    ir(&eredetik.join("Picasa.ini"), regi)?;

    let eredmeny = veglegesen_torol(&kep)?;

    assert_eq!(eredmeny.utolagos_hiba, None);
    assert_eq!(
        fs::read(eredetik.join("Picasa.ini")).map_err(|hiba| hiba.to_string())?,
        regi,
        "a régi nevű ini megváltozott"
    );
    assert!(
        !eredetik.join("Picasa.ini.bak").exists(),
        "a régi nevű ini mellé .bak készült"
    );
    let uj = fs::read_to_string(eredetik.join(".picasa.ini"))
        .map_err(|hiba| format!("az új ini hiányzik: {hiba}"))?;
    assert!(!uj.contains("[a.jpg]"), "a kísérő szakasza maradt: {uj}");
    assert!(uj.contains("[b.jpg]"), "a másik szakasz eltűnt: {uj}");

    // Mindkét név áll: írni csak az újba szabad, a régi ekkor is érintetlen.
    let alap = TesztMappa::uj("ket-ini")?;
    let mappa = alap.0.join("kepek");
    let eredetik = mappa.join(".picasaoriginals");
    let kep = mappa.join("a.jpg");
    ir(&kep, b"szerkesztett")?;
    ir(&eredetik.join("a.jpg"), b"erintetlen")?;
    ir(&eredetik.join("Picasa.ini"), regi)?;
    ir(&eredetik.join(".picasa.ini"), regi)?;

    let eredmeny = kep_kukaba(&kep, Some(&alap.0.join("kuka")))?;

    assert_eq!(eredmeny.utolagos_hiba, None);
    assert_eq!(
        fs::read(eredetik.join("Picasa.ini")).map_err(|hiba| hiba.to_string())?,
        regi,
        "a régi nevű ini megváltozott"
    );
    let uj = fs::read_to_string(eredetik.join(".picasa.ini")).map_err(|hiba| hiba.to_string())?;
    assert!(!uj.contains("[a.jpg]"), "a kísérő szakasza maradt: {uj}");
    assert!(uj.contains("[b.jpg]"), "a másik szakasz eltűnt: {uj}");
    Ok(())
}

#[test]
fn a_sima_kukazas_bak_masolatot_keszit() -> Result<(), String> {
    // A sima kukázás is .bak másolatot készít a kísérők ini-jéről, nem csak
    // a végleges törlés: a másolat a szakasz törlése előtti állapot.
    let alap = TesztMappa::uj("sima-bak")?;
    let mappa = alap.0.join("kepek");
    let eredetik = mappa.join(".picasaoriginals");
    let kep = mappa.join("a.jpg");
    ir(&kep, b"szerkesztett")?;
    ir(&eredetik.join("a.jpg"), b"erintetlen")?;
    let ini_elotte = b"[a.jpg]\nstar=yes\n[b.jpg]\nstar=yes\n";
    ir(&eredetik.join(".picasa.ini"), ini_elotte)?;

    let eredmeny = kep_kukaba(&kep, Some(&alap.0.join("kuka")))?;

    assert_eq!(eredmeny.utolagos_hiba, None);
    assert!(!kep.exists(), "a kép ott maradt");
    assert!(eredmeny.kuka_ut.is_some(), "a kép nem a kukába került");
    assert_eq!(
        fs::read(eredetik.join(".picasa.ini.bak"))
            .map_err(|hiba| format!("a .bak másolat hiányzik: {hiba}"))?,
        ini_elotte,
        "a .bak nem a törlés előtti állapot"
    );
    let ini = fs::read_to_string(eredetik.join(".picasa.ini")).map_err(|hiba| hiba.to_string())?;
    assert!(!ini.contains("[a.jpg]"), "a kísérő szakasza maradt: {ini}");
    assert!(ini.contains("[b.jpg]"), "a másik szakasz eltűnt: {ini}");
    Ok(())
}
