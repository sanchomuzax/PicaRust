use std::fs;
use std::io;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicUsize, Ordering};

use super::{mappa_kukaba, mappa_kukaba_mozgatassal, MappaHiba};

/// Próbamappa a munkafa `.tmp` mappájában; eldobáskor törlődik.
struct Proba(PathBuf);

impl Proba {
    fn uj(nev: &str) -> Result<Self, String> {
        static SORSZAM: AtomicUsize = AtomicUsize::new(0);
        let gyoker = Path::new(env!("CARGO_MANIFEST_DIR"))
            .ancestors()
            .nth(2)
            .ok_or("nem található a munkafa gyökere")?;
        let sorszam = SORSZAM.fetch_add(1, Ordering::Relaxed);
        let ut = gyoker.join(".tmp").join(format!(
            "pr-942-lomtar-{nev}-{}-{sorszam}",
            std::process::id()
        ));
        if ut.exists() {
            fs::remove_dir_all(&ut).map_err(|h| h.to_string())?;
        }
        fs::create_dir_all(&ut).map_err(|h| h.to_string())?;
        Ok(Self(ut))
    }
}

impl Drop for Proba {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

fn ir(ut: &Path, tartalom: &[u8]) -> Result<(), String> {
    if let Some(szulo) = ut.parent() {
        fs::create_dir_all(szulo).map_err(|h| h.to_string())?;
    }
    fs::write(ut, tartalom).map_err(|h| h.to_string())
}

/// A törlendő mappa: kép, nem képfájl, saját ini és almappa.
fn minta(mappa: &Path) -> Result<(), String> {
    ir(&mappa.join("kep.jpg"), b"kep")?;
    ir(&mappa.join("jegyzet.txt"), b"nem kep")?;
    ir(&mappa.join(".picasa.ini"), b"[Picasa]\r\nname=Nyar\r\n")?;
    ir(&mappa.join("al").join("al-kep.jpg"), b"al-kep")
}

fn mintat_ellenoriz(mappa: &Path) {
    for (ut, tartalom) in [
        (mappa.join("kep.jpg"), b"kep".to_vec()),
        (mappa.join("jegyzet.txt"), b"nem kep".to_vec()),
        (
            mappa.join(".picasa.ini"),
            b"[Picasa]\r\nname=Nyar\r\n".to_vec(),
        ),
        (mappa.join("al").join("al-kep.jpg"), b"al-kep".to_vec()),
    ] {
        assert_eq!(fs::read(&ut).ok(), Some(tartalom), "{}", ut.display());
    }
}

fn bejegyzesek(mappa: &Path) -> Vec<String> {
    let mut nevek: Vec<String> = fs::read_dir(mappa)
        .map(|sorok| {
            sorok
                .filter_map(|s| s.ok())
                .map(|s| s.file_name().to_string_lossy().into_owned())
                .collect()
        })
        .unwrap_or_default();
    nevek.sort();
    nevek
}

#[test]
fn shell_utan_csak_a_notfound_olvasasi_hiba_jelent_sikert() {
    assert_eq!(
        super::utolagos_olvasasi_hiba(io::Error::from(io::ErrorKind::NotFound), true),
        None
    );
    assert!(matches!(
        super::utolagos_olvasasi_hiba(io::Error::from(io::ErrorKind::PermissionDenied), true),
        Some(MappaHiba::Nem(_))
    ));
    assert!(matches!(
        super::utolagos_olvasasi_hiba(io::Error::from(io::ErrorKind::NotFound), false),
        Some(MappaHiba::Nem(_))
    ));
}

#[test]
fn a_teljes_mappa_minden_tartalmaval_a_lomtarba_kerul() -> Result<(), String> {
    let p = Proba::uj("teljes")?;
    let mappa = p.0.join("kepek").join("2024 nyár");
    let kuka = p.0.join("kuka");
    minta(&mappa)?;

    let hely = mappa_kukaba(&mappa, Some(&kuka)).map_err(|h| h.to_string())?;

    assert!(!mappa.exists(), "a mappa eltűnt a helyéről");
    assert_eq!(hely, Some(kuka.join("files").join("2024 nyár")));
    mintat_ellenoriz(&kuka.join("files").join("2024 nyár"));
    let info = fs::read_to_string(kuka.join("info").join("2024 nyár.trashinfo"))
        .map_err(|h| h.to_string())?;
    let sorok: Vec<&str> = info.lines().collect();
    assert_eq!(sorok.first(), Some(&"[Trash Info]"));
    assert!(sorok
        .iter()
        .any(|s| s.starts_with("Path=") && s.ends_with("2024%20ny%C3%A1r")));
    assert!(sorok.iter().any(|s| s.starts_with("DeletionDate=")));
    Ok(())
}

#[test]
fn azonos_nevu_mappak_kulon_helyet_kapnak_a_lomtarban() -> Result<(), String> {
    let p = Proba::uj("azonos")?;
    let kuka = p.0.join("kuka");
    for szulo in ["egy", "ket"] {
        let mappa = p.0.join(szulo).join("nyar");
        ir(&mappa.join("kep.jpg"), szulo.as_bytes())?;
        mappa_kukaba(&mappa, Some(&kuka)).map_err(|h| h.to_string())?;
    }
    assert_eq!(bejegyzesek(&kuka.join("files")), ["nyar", "nyar_1"]);
    assert_eq!(
        bejegyzesek(&kuka.join("info")),
        ["nyar.trashinfo", "nyar_1.trashinfo"]
    );
    assert_eq!(
        fs::read(kuka.join("files").join("nyar_1").join("kep.jpg")).ok(),
        Some(b"ket".to_vec())
    );
    Ok(())
}

#[test]
fn a_hianyzo_ut_es_a_fajl_hibat_ad_es_semmit_nem_hagy_maga_utan() -> Result<(), String> {
    let p = Proba::uj("hianyzo")?;
    let kuka = p.0.join("kuka");
    assert_eq!(
        mappa_kukaba(&p.0.join("nincs"), Some(&kuka)),
        Err(MappaHiba::Nincs)
    );
    let fajl = p.0.join("kep.jpg");
    ir(&fajl, b"kep")?;
    assert_eq!(mappa_kukaba(&fajl, Some(&kuka)), Err(MappaHiba::NemMappa));
    assert!(fajl.is_file());
    assert!(!kuka.exists(), "hibánál a lomtár sem keletkezik");
    Ok(())
}

#[test]
fn a_meghajto_gyokere_nem_torolheto() -> Result<(), String> {
    let p = Proba::uj("gyoker")?;
    let gyoker = p.0.ancestors().last().ok_or("nincs gyökér")?;
    assert_eq!(
        mappa_kukaba(gyoker, Some(&p.0.join("kuka"))),
        Err(MappaHiba::Gyoker)
    );
    Ok(())
}

#[test]
fn ha_az_atnevezes_nem_sikerul_nincs_masolas_es_torles_es_nem_marad_arva_info() -> Result<(), String>
{
    let p = Proba::uj("atnevezes")?;
    let mappa = p.0.join("kepek").join("nyar");
    let kuka = p.0.join("kuka");
    minta(&mappa)?;

    let eredmeny = mappa_kukaba_mozgatassal(&mappa, &kuka, |_, _| {
        Err(io::Error::from(io::ErrorKind::CrossesDevices))
    });

    assert!(matches!(eredmeny, Err(MappaHiba::Nem(_))), "{eredmeny:?}");
    mintat_ellenoriz(&mappa);
    assert!(
        bejegyzesek(&kuka.join("files")).is_empty(),
        "nincs félkész másolat"
    );
    assert!(
        bejegyzesek(&kuka.join("info")).is_empty(),
        "nincs árva info"
    );
    Ok(())
}

#[cfg(unix)]
#[test]
fn az_irasvedett_forras_mappa_hibajanak_nincs_lemezes_mellekhatasa() -> Result<(), String> {
    use std::os::unix::fs::PermissionsExt;

    let p = Proba::uj("irasvedett-forras")?;
    let mappa = p.0.join("kepek").join("nyar");
    let kuka = p.0.join("kuka");
    minta(&mappa)?;
    let elotte = bejegyzesek(&mappa);
    fs::set_permissions(&mappa, fs::Permissions::from_mode(0o555))
        .map_err(|hiba| hiba.to_string())?;

    let eredmeny = mappa_kukaba_mozgatassal(&mappa, &kuka, |honnan, hova| {
        let adat = fs::metadata(honnan)?;
        if adat.permissions().mode() & 0o222 == 0 {
            Err(io::Error::from(io::ErrorKind::PermissionDenied))
        } else {
            fs::rename(honnan, hova)
        }
    });
    fs::set_permissions(&mappa, fs::Permissions::from_mode(0o755))
        .map_err(|hiba| hiba.to_string())?;

    assert!(matches!(eredmeny, Err(MappaHiba::Nem(_))));
    assert_eq!(bejegyzesek(&mappa), elotte, "a forrásfájlok megmaradtak");
    assert!(bejegyzesek(&kuka.join("files")).is_empty());
    assert!(bejegyzesek(&kuka.join("info")).is_empty());
    Ok(())
}

#[cfg(windows)]
#[test]
fn shell_hiba_utan_a_reszleges_mappatorles_picasapy_uzenetet_ad() -> Result<(), String> {
    let p = Proba::uj("reszleges-hiba")?;
    let mappa = p.0.join("kepek").join("nyar");
    ir(&mappa.join("kep.jpg"), b"kep")?;

    let elemek = super::mappa_alatti_utak(&mappa).map_err(|hiba| hiba.to_string())?;
    fs::remove_file(mappa.join("kep.jpg")).map_err(|hiba| hiba.to_string())?;
    let eredmeny =
        super::lomtarba_eredmenyt_ellenoriz(&mappa, &elemek, Err("Shell hiba".to_owned()));

    let Err(hiba) = eredmeny else {
        return Err("a hiba nem lehet siker".to_owned());
    };
    assert!(matches!(hiba, MappaHiba::Reszleges), "{hiba:?}");
    assert_eq!(
        hiba.to_string(),
        "A program a mappában lévő képeket törölte, de magát a mappát nem, mert más fájlok és/vagy mappák is vannak benne."
    );
    assert!(!mappa.join("kep.jpg").exists());
    Ok(())
}

#[cfg(windows)]
#[test]
fn sikeres_shell_kod_mellett_megmaradt_mappat_nem_jelent_sikernek() -> Result<(), String> {
    let p = Proba::uj("siker-utan-maradt")?;
    let mappa = p.0.join("kepek").join("nyar");
    ir(&mappa.join("kep.jpg"), b"kep")?;

    let elemek = super::mappa_alatti_utak(&mappa).map_err(|hiba| hiba.to_string())?;
    let eredmeny = super::lomtarba_eredmenyt_ellenoriz(&mappa, &elemek, Ok(()));

    assert!(matches!(eredmeny, Err(MappaHiba::Nem(_))));
    assert!(mappa.join("kep.jpg").is_file());
    Ok(())
}

#[cfg(windows)]
#[test]
fn sikeres_shell_kodnal_az_eltunt_mappa_siker() -> Result<(), String> {
    let p = Proba::uj("shell-siker-eltunt")?;
    let mappa = p.0.join("kepek").join("nyar");
    ir(&mappa.join("kep.jpg"), b"kep")?;
    let elemek = super::mappa_alatti_utak(&mappa).map_err(|hiba| hiba.to_string())?;
    fs::remove_dir_all(&mappa).map_err(|hiba| hiba.to_string())?;

    let eredmeny = super::lomtarba_eredmenyt_ellenoriz(&mappa, &elemek, Ok(()));

    assert_eq!(eredmeny, Ok(None));
    Ok(())
}

#[cfg(windows)]
#[test]
fn shell_hiba_utan_eltunt_mappa_is_hibauzenetet_ad() -> Result<(), String> {
    let p = Proba::uj("shell-hiba-eltunt")?;
    let mappa = p.0.join("kepek").join("nyar");
    ir(&mappa.join("kep.jpg"), b"kep")?;
    let elemek = super::mappa_alatti_utak(&mappa).map_err(|hiba| hiba.to_string())?;
    fs::remove_dir_all(&mappa).map_err(|hiba| hiba.to_string())?;

    let eredmeny =
        super::lomtarba_eredmenyt_ellenoriz(&mappa, &elemek, Err("Shell hiba".to_owned()));

    assert!(matches!(eredmeny, Err(MappaHiba::Nem(hiba)) if hiba == "Shell hiba"));
    Ok(())
}

#[cfg(unix)]
#[test]
fn a_linkelt_mappa_trashinfo_ja_a_link_sajat_utjat_tarolja() -> Result<(), String> {
    use std::os::unix::fs::symlink;

    let p = Proba::uj("linkelt-mappa")?;
    let cel = p.0.join("cel");
    let link = p.0.join("link");
    let kuka = p.0.join("kuka");
    ir(&cel.join("kep.jpg"), b"kep")?;
    symlink(&cel, &link).map_err(|h| h.to_string())?;

    let hely = mappa_kukaba(&link, Some(&kuka)).map_err(|h| h.to_string())?;

    assert!(cel.join("kep.jpg").is_file(), "a link célja érintetlen");
    assert!(!link.exists(), "a link került a Lomtárba");
    let info =
        fs::read_to_string(kuka.join("info").join("link.trashinfo")).map_err(|h| h.to_string())?;
    assert!(
        info.lines()
            .any(|sor| sor.starts_with("Path=") && sor.ends_with("/link")),
        "a link saját útvonala legyen benne: {info}"
    );
    let hely = hely.ok_or("nem ismert a link lomtári útja")?;
    assert!(fs::symlink_metadata(hely)
        .map_err(|h| h.to_string())?
        .file_type()
        .is_symlink());
    Ok(())
}

#[cfg(unix)]
mod meghajto {
    use super::super::meghajto_kukaja;
    use super::{fs, Path, Proba};
    use std::os::unix::fs::PermissionsExt;

    /// Próbaeszköz: a `nas` alatt minden a 2-es, minden más az 1-es meghajtón van.
    fn eszkoz(nas: &Path) -> impl Fn(&Path) -> Option<u64> + '_ {
        move |ut| Some(if ut.starts_with(nas) { 2 } else { 1 })
    }

    fn mappak(nev: &str) -> Result<(Proba, std::path::PathBuf, std::path::PathBuf), String> {
        let p = Proba::uj(nev)?;
        let nas = p.0.join("nas");
        let szulo = nas.join("kepek");
        fs::create_dir_all(&szulo).map_err(|h| h.to_string())?;
        Ok((p, nas, szulo))
    }

    #[test]
    fn ugyanazon_a_meghajton_a_sajat_lomtar_a_cel() -> Result<(), String> {
        let (p, nas, _) = mappak("sajat")?;
        let otthoni = p.0.join("adat").join("Trash");
        assert_eq!(
            meghajto_kukaja(&p.0.join("kepek"), &otthoni, 1000, &eszkoz(&nas)),
            Some(otthoni.clone())
        );
        Ok(())
    }

    #[test]
    fn masik_meghajton_a_meghajto_sajat_lomtara_a_cel() -> Result<(), String> {
        let (p, nas, szulo) = mappak("masik")?;
        let otthoni = p.0.join("adat").join("Trash");
        let valaszt = || meghajto_kukaja(&szulo, &otthoni, 1000, &eszkoz(&nas));

        assert_eq!(valaszt(), Some(nas.join(".Trash-1000")));

        // közös `.Trash`: csak a ragadós bittel használható
        let kozos = nas.join(".Trash");
        fs::create_dir(&kozos).map_err(|h| h.to_string())?;
        assert_eq!(valaszt(), Some(nas.join(".Trash-1000")));
        fs::set_permissions(&kozos, fs::Permissions::from_mode(0o1777))
            .map_err(|h| h.to_string())?;
        assert_eq!(valaszt(), Some(kozos.join("1000")));
        Ok(())
    }

    #[test]
    fn ha_a_meghajton_nem_hozhato_letre_lomtar_nincs_cel() -> Result<(), String> {
        let (p, nas, szulo) = mappak("nincs-lomtar")?;
        // a név foglalt fájllal: rendszergazdaként sem lehet mappát létrehozni
        fs::write(nas.join(".Trash-1000"), b"x").map_err(|h| h.to_string())?;
        assert_eq!(
            meghajto_kukaja(&szulo, &p.0.join("adat"), 1000, &eszkoz(&nas)),
            None
        );
        Ok(())
    }
}
