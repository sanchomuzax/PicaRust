use std::ops::Deref;
use std::os::unix::fs::symlink;
use std::path::{Path, PathBuf};

use super::NevSzuro;
use crate::almappak_szurovel;

include!("../tests/adatok/picasapy_almappak_meres.rs");

struct TesztFa(PathBuf);

impl TesztFa {
    fn uj(nev: &str) -> Result<Self, String> {
        let munkafa = Path::new(env!("CARGO_MANIFEST_DIR"))
            .ancestors()
            .nth(2)
            .ok_or_else(|| "nem található a munkafa gyökere".to_string())?;
        let ut = munkafa.join(".tmp").join(format!(
            "picarust-felhasznalo-almappak-{nev}-{}",
            std::process::id()
        ));
        if ut.exists() {
            std::fs::remove_dir_all(&ut).map_err(|e| e.to_string())?;
        }
        std::fs::create_dir_all(&ut).map_err(|e| e.to_string())?;
        Ok(Self(ut))
    }

    fn felepit(&self) -> Result<(), String> {
        for nev in ["proc", "sys", "usr", "tmp"] {
            std::fs::create_dir_all(self.0.join("felhasznalo").join(nev))
                .map_err(|e| e.to_string())?;
        }
        Ok(())
    }

    fn felepit_linkeket(&self) -> Result<(), String> {
        for (fajta, relativis_ut, cel) in PICASAPY_ALMAPPAK_FA {
            let ut = self.0.join(relativis_ut);
            if let Some(szulo) = ut.parent() {
                std::fs::create_dir_all(szulo).map_err(|e| e.to_string())?;
            }
            match *fajta {
                "fajl" => std::fs::write(&ut, b"x").map_err(|e| e.to_string())?,
                "link" => {
                    let cel = cel
                        .strip_prefix('@')
                        .map_or_else(|| PathBuf::from(cel), |x| self.0.join(x));
                    symlink(cel, &ut).map_err(|e| e.to_string())?;
                }
                egyeb => return Err(format!("ismeretlen fajta: {egyeb}")),
            }
        }
        Ok(())
    }

    fn felhasznalo(&self) -> PathBuf {
        self.0.join("felhasznalo")
    }
}

impl Deref for TesztFa {
    type Target = Path;

    fn deref(&self) -> &Self::Target {
        &self.0
    }
}

impl Drop for TesztFa {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

#[test]
fn az_almappak_link_nelkuli_gyors_aga_a_meres_szerint_szur_utvonalat() -> Result<(), String> {
    let fa = TesztFa::uj("gyors_ag")?;
    fa.felepit()?;
    let felhasznalo = fa.felhasznalo();
    let elotagok: Vec<PathBuf> = ["proc", "sys", "usr"]
        .map(|nev| felhasznalo.join(nev))
        .into_iter()
        .collect();
    let szuro = NevSzuro::uj(&[], &elotagok);
    for (relativis, vart) in PICASAPY_ALMAPPAK_UTVONAL_MERES
        .iter()
        .filter(|sor| !sor.0.starts_with('/'))
    {
        assert_eq!(
            szuro.utvonal_kizart(&fa.join(relativis)),
            *vart,
            "eltérő PicasaPy útvonalszűrés: {relativis}"
        );
    }
    let vart = [felhasznalo.join("tmp")];
    assert_eq!(almappak_szurovel(&felhasznalo, &szuro), vart);
    Ok(())
}

#[cfg(target_os = "linux")]
#[test]
fn az_almappak_a_gyokerben_kihagyja_a_meres_szerinti_rendszerutakat() {
    let szuro = NevSzuro::alapertelmezett_otthonnal(None);
    for (utvonal, vart) in PICASAPY_ALMAPPAK_UTVONAL_MERES
        .iter()
        .filter(|sor| sor.0.starts_with('/'))
    {
        assert_eq!(
            szuro.utvonal_kizart(Path::new(utvonal)),
            *vart,
            "eltérő PicasaPy útvonalszűrés: {utvonal}"
        );
    }
    let mappak = almappak_szurovel(Path::new("/"), &szuro);
    for utvonal in ["/proc", "/sys", "/usr"] {
        assert!(!mappak.iter().any(|mappa| mappa == Path::new(utvonal)));
    }
    assert!(mappak.contains(&PathBuf::from("/tmp")));
}

#[test]
fn az_almappak_a_kettozott_linkeket_a_meres_szerinti_elso_utvonalon_adja() -> Result<(), String> {
    let fa = TesztFa::uj("kettos")?;
    fa.felepit_linkeket()?;
    let szuro = NevSzuro::alapertelmezett_otthonnal(None);
    for (nev, gyoker, mert) in PICASAPY_ALMAPPAK_MERES {
        let vart = mert
            .lines()
            .filter_map(|sor| sor.split_once('|').map(|(ut, _)| fa.join(ut)))
            .collect::<Vec<_>>();
        assert_eq!(
            almappak_szurovel(&fa.join(gyoker), &szuro),
            vart,
            "eltérő PicasaPy almappalista: {nev}"
        );
    }
    Ok(())
}
