//! A be nem járható mappa bejárása és a leválasztottnak látszó mappa felismerése (#316).
//!
//! A mérce a `pr-app/tests/valtozas_meres.py` futtatott PicasaPy-mintái (`_BEJARHATATLAN_MINTAK`,
//! `_IDEGEN_ESZKOZ_MINTAK`), illetve a PicasaPy `folder_looks_offline` függvénye.
#![cfg(unix)]

use std::os::unix::fs::{symlink, MetadataExt, PermissionsExt};
use std::os::unix::process::CommandExt;
use std::path::{Path, PathBuf};

use pr_scan::{fa_beolvas, fa_beolvas_hibaval, levalasztottnak_latszik, Mappa};

/// Egy ideiglenes mappa a munkafa `.tmp/` mappájában.
struct Munkamappa(PathBuf);

impl Munkamappa {
    fn uj(nev: &str) -> Result<Self, String> {
        let munkafa = Path::new(env!("CARGO_MANIFEST_DIR"))
            .ancestors()
            .nth(2)
            .ok_or_else(|| "nem található a munkafa gyökere".to_string())?;
        let ut = munkafa
            .join(".tmp")
            .join(format!("picarust-nemelerheto-{nev}-{}", std::process::id()));
        if ut.exists() {
            std::fs::remove_dir_all(&ut).map_err(|hiba| hiba.to_string())?;
        }
        std::fs::create_dir_all(&ut).map_err(|hiba| hiba.to_string())?;
        Ok(Self(ut))
    }
}

impl Drop for Munkamappa {
    fn drop(&mut self) {
        // A remove_dir_all a linkeket nem követi: csak a linket törli.
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

/// Eldobáskor, bukáskor is, visszaadja a mappa jogait.
struct Jogvisszaado(PathBuf);

impl Drop for Jogvisszaado {
    fn drop(&mut self) {
        let _ = jogokat_allit(&self.0, 0o755);
    }
}

fn jogokat_allit(ut: &Path, mod_: u32) -> Result<(), String> {
    std::fs::set_permissions(ut, std::fs::Permissions::from_mode(mod_))
        .map_err(|hiba| hiba.to_string())
}

fn elvett_jog(ut: &Path, mod_: u32) -> Result<Jogvisszaado, String> {
    jogokat_allit(ut, mod_)?;
    Ok(Jogvisszaado(ut.to_path_buf()))
}

fn fajlt_ir(ut: &Path) -> Result<(), String> {
    if let Some(szulo) = ut.parent() {
        std::fs::create_dir_all(szulo).map_err(|hiba| hiba.to_string())?;
    }
    std::fs::write(ut, b"x").map_err(|hiba| hiba.to_string())
}

fn mappa_utak(mappak: &[Mappa]) -> Vec<PathBuf> {
    mappak.iter().map(|mappa| mappa.ut.clone()).collect()
}

/// A gyerekfolyamatnak átadott munkamappa környezeti változója.
const JOGTALAN_ALAP: &str = "PICARUST_SCAN_JOGTALAN_ALAP";

/// Igaz, ha az elvett jog ennek a folyamatnak tényleg tilt (rootnak nem).
fn chmod_tilt(alap: &Path) -> Result<bool, String> {
    let proba = alap.join("proba");
    std::fs::create_dir_all(&proba).map_err(|hiba| hiba.to_string())?;
    let orzo = elvett_jog(&proba, 0o000)?;
    let tilt = std::fs::read_dir(&proba).is_err();
    drop(orzo);
    std::fs::remove_dir(&proba).map_err(|hiba| hiba.to_string())?;
    Ok(tilt)
}

/// A jogosultságra épülő próbát futtatja; rootként a megnevezett tesztet uid/gid 65534-es
/// gyerekfolyamatban indítja újra, hogy ott valódi hibát kapjon.
fn jogtalanul(teszt: &str, proba: fn(&Path) -> Result<(), String>) -> Result<(), String> {
    if let Some(alap) = std::env::var_os(JOGTALAN_ALAP) {
        let alap = Path::new(&alap);
        assert!(chmod_tilt(alap)?, "a gyerekfolyamat is átlép a jogokon");
        return proba(alap);
    }
    let alap = Munkamappa::uj(teszt)?;
    if chmod_tilt(&alap.0)? {
        return proba(&alap.0);
    }
    let szulo = alap
        .0
        .parent()
        .ok_or_else(|| "a munkamappának nincs szülője".to_string())?;
    jogokat_allit(szulo, 0o755)?;
    jogokat_allit(&alap.0, 0o777)?;
    let kimenet = std::process::Command::new(std::env::current_exe().map_err(|h| h.to_string())?)
        .arg(teszt)
        .env(JOGTALAN_ALAP, &alap.0)
        .uid(65534)
        .gid(65534)
        .output()
        .map_err(|hiba| hiba.to_string())?;
    let stdout = String::from_utf8_lossy(&kimenet.stdout);
    // A "1 passed" nélküli siker azt jelentené, hogy a szűrő egyetlen tesztet sem talált.
    if kimenet.status.success() && stdout.contains("1 passed") {
        return Ok(());
    }
    Err(format!(
        "a jogtalan gyerekfolyamat elbukott (stdout: {stdout}, stderr: {})",
        String::from_utf8_lossy(&kimenet.stderr)
    ))
}

fn be_nem_jarhato_mappa(alap: &Path) -> Result<(), String> {
    let gyoker = alap.join("keptar");
    for kep in [
        "testver/t.jpg",
        "zart/z.jpg",
        "zart/.picasa.ini",
        "zart/al/al.jpg",
    ] {
        fajlt_ir(&gyoker.join(kep))?;
    }
    let zart = gyoker.join("zart");
    let al = zart.join("al");
    let _orzo = elvett_jog(&zart, 0o444)?;

    let bejaras = fa_beolvas_hibaval(&gyoker);
    // A képek adata nem olvasható: a mappa sem találat, sem ismeretlen részfa, az almappája az.
    assert_eq!(mappa_utak(&bejaras.mappak), [gyoker.join("testver")]);
    assert_eq!(bejaras.olvashatatlan_mappak, std::slice::from_ref(&al));
    // Az induló beolvasás ugyanezt a listát adja.
    assert_eq!(fa_beolvas(&gyoker), bejaras.mappak);
    // A listázható, nem üres mappa nem leválasztott; a be nem járható alatti nem listázható.
    assert!(!levalasztottnak_latszik(&zart));
    assert!(levalasztottnak_latszik(&al));
    Ok(())
}

#[test]
fn a_listazhato_de_be_nem_jarhato_mappa_nem_talalat_es_nem_ismeretlen() -> Result<(), String> {
    jogtalanul(
        "a_listazhato_de_be_nem_jarhato_mappa_nem_talalat_es_nem_ismeretlen",
        be_nem_jarhato_mappa,
    )
}

fn nem_listazhato_mappa(alap: &Path) -> Result<(), String> {
    for (nev, mod_) in [("zart", 0o000), ("csak_bejarhato", 0o111)] {
        let mappa = alap.join(nev);
        std::fs::create_dir_all(&mappa).map_err(|hiba| hiba.to_string())?;
        let _orzo = elvett_jog(&mappa, mod_)?;
        assert!(levalasztottnak_latszik(&mappa), "{nev}");
    }
    Ok(())
}

#[test]
fn a_nem_listazhato_mappa_levalasztottnak_latszik() -> Result<(), String> {
    jogtalanul(
        "a_nem_listazhato_mappa_levalasztottnak_latszik",
        nem_listazhato_mappa,
    )
}

/// Egy meglévő, üres mappa a `helyi` mappától eltérő fájlrendszeren.
fn idegen_ures_mappa(helyi: &Path) -> Result<PathBuf, String> {
    const JELOLTEK: [&str; 5] = [
        "/dev/mqueue",
        "/dev/hugepages",
        "/dev/shm",
        "/run/lock",
        "/run",
    ];
    let sajat = std::fs::metadata(helyi)
        .map_err(|hiba| hiba.to_string())?
        .dev();
    JELOLTEK
        .iter()
        .map(Path::new)
        .find(|jelolt| {
            std::fs::metadata(jelolt).is_ok_and(|adat| adat.dev() != sajat)
                && std::fs::read_dir(jelolt).is_ok_and(|mut tartalom| tartalom.next().is_none())
        })
        .map(Path::to_path_buf)
        .ok_or_else(|| format!("nincs üres mappa másik fájlrendszeren: {JELOLTEK:?}"))
}

#[test]
fn az_ures_mappa_csak_a_csatolasi_hataron_latszik_levalasztottnak() -> Result<(), String> {
    let alap = Munkamappa::uj("hatar")?;
    let gyoker = alap.0.join("keptar");
    std::fs::create_dir_all(gyoker.join("ures")).map_err(|hiba| hiba.to_string())?;
    fajlt_ir(&gyoker.join("nem_ures").join("jegyzet.txt"))?;
    let idegen = idegen_ures_mappa(&gyoker)?;
    // A `/dev` nem üres, és más eszközön ül, mint a képtár: a tartalom dönt, nem az eszköz.
    let eszkoz = |ut: &Path| std::fs::metadata(ut).map(|adat| adat.dev());
    assert_ne!(
        eszkoz(Path::new("/dev")).map_err(|hiba| hiba.to_string())?,
        eszkoz(&gyoker).map_err(|hiba| hiba.to_string())?
    );
    for (nev, cel) in [
        ("link_ures", gyoker.join("ures")),
        ("link_idegen", idegen),
        ("link_idegen_nem_ures", PathBuf::from("/dev")),
        ("link_torott", gyoker.join("nincs_ilyen")),
        ("link_hurok", gyoker.join("link_hurok")),
    ] {
        symlink(cel, gyoker.join(nev)).map_err(|hiba| hiba.to_string())?;
    }

    for (nev, vart) in [
        ("ures", false),
        ("nem_ures", false),
        ("nincs_ilyen", false),
        ("nem_ures/jegyzet.txt", false),
        ("link_ures", false),
        ("link_idegen", true),
        ("link_idegen_nem_ures", false),
        ("link_torott", false),
        ("link_hurok", true),
    ] {
        assert_eq!(levalasztottnak_latszik(&gyoker.join(nev)), vart, "{nev}");
    }
    Ok(())
}

#[test]
fn a_torott_fajllink_a_megtalalt_mappa_olvashatatlan_kepe() -> Result<(), String> {
    let alap = Munkamappa::uj("fajllink")?;
    let gyoker = alap.0.join("keptar");
    fajlt_ir(&gyoker.join("album").join("a.jpg"))?;
    fajlt_ir(&gyoker.join("album").join("al").join("al.jpg"))?;
    std::fs::create_dir_all(gyoker.join("csak_torott")).map_err(|hiba| hiba.to_string())?;
    let torott = gyoker.join("album").join("torott.jpg");
    let magaban = gyoker.join("csak_torott").join("torott.jpg");
    for link in [&torott, &magaban] {
        symlink(alap.0.join("nincs_ilyen.jpg"), link).map_err(|hiba| hiba.to_string())?;
    }

    let bejaras = fa_beolvas_hibaval(&gyoker);

    // A csak törött linket tartalmazó mappa nem találat, ezért a linkje sem megtartandó.
    assert_eq!(
        mappa_utak(&bejaras.mappak),
        [gyoker.join("album"), gyoker.join("album").join("al")]
    );
    assert_eq!(bejaras.olvashatatlan_mappak, Vec::<PathBuf>::new());
    assert_eq!(bejaras.olvashatatlan_kepek, [torott]);
    // Az induló beolvasás ugyanezt a listát adja.
    assert_eq!(fa_beolvas(&gyoker), bejaras.mappak);
    Ok(())
}
