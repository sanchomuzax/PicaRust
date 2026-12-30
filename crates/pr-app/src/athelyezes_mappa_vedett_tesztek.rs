//! A védett mappák áthelyezési próbái (#937): a PicasaPy ismert mappáinak
//! védelme pontos egyezés, az alattuk álló mappa mozgatható marad.

use std::fs;
use std::path::{Path, PathBuf};

use super::vedett::Vedett;
use super::{mappat_athelyez, MappaMuveletek};
use crate::kepernyokep::racs_tesztek::TesztMappa;

type Eredmeny = Result<(), Box<dyn std::error::Error>>;

fn kepes_mappa(szulo: &Path, nev: &str) -> Result<PathBuf, Box<dyn std::error::Error>> {
    let mappa = szulo.join(nev);
    fs::create_dir_all(&mappa)?;
    fs::write(mappa.join("a.jpg"), b"elso kep")?;
    fs::write(mappa.join(".picasa.ini"), b"[a.jpg]\r\nstar=yes\r\n")?;
    Ok(mappa)
}

fn nevek(mappa: &Path) -> Result<Vec<String>, Box<dyn std::error::Error>> {
    let mut nevek: Vec<String> = Vec::new();
    for elem in fs::read_dir(mappa)? {
        nevek.push(elem?.file_name().to_string_lossy().into_owned());
    }
    nevek.sort();
    Ok(nevek)
}

#[test]
fn a_vedett_mappa_vegrehajtasa_megall_es_a_forras_erintetlen() -> Eredmeny {
    let alap = TesztMappa::uj("mappa-vedett")?;
    let profil = alap.0.join("profil");
    let cel = alap.0.join("Cél mappa");
    fs::create_dir(&cel)?;
    let muveletek = MappaMuveletek::valodi();
    for nev in ["Pictures", "Desktop", "Documents", "Music", "Videos"] {
        let forras = kepes_mappa(&profil, nev)?;
        let vedettek = Vedett::uj(Some(profil.clone()), vec![forras.clone()]);
        let hiba = mappat_athelyez(&forras, &cel, &vedettek, &muveletek)
            .err()
            .ok_or("hibát vártunk a védett mappánál")?;
        assert_eq!(hiba, "Rendszermappa nem helyezhető át.");
        assert_eq!(fs::read(forras.join("a.jpg"))?, b"elso kep");
        assert!(nevek(&cel)?.is_empty(), "a cél üres marad: {nev}");
    }
    Ok(())
}

#[test]
fn a_vedett_mappa_almappaja_athelyezheto() -> Eredmeny {
    let alap = TesztMappa::uj("mappa-vedett-al")?;
    let profil = alap.0.join("profil");
    let kepek = kepes_mappa(&profil, "Pictures")?;
    let forras = kepes_mappa(&kepek, "Nyári képek")?;
    let cel = alap.0.join("Cél mappa");
    fs::create_dir(&cel)?;
    let vedettek = Vedett::uj(Some(profil), vec![kepek.clone()]);
    assert!(!vedettek.vedett(&forras), "az almappa nem védett");

    let kesz = mappat_athelyez(&forras, &cel, &vedettek, &MappaMuveletek::valodi())?;

    assert_eq!(kesz.uj, cel.join("Nyári képek"));
    assert!(!forras.exists());
    assert_eq!(fs::read(kesz.uj.join("a.jpg"))?, b"elso kep");
    assert_eq!(
        fs::read(kesz.uj.join(".picasa.ini"))?,
        b"[a.jpg]\r\nstar=yes\r\n"
    );
    Ok(())
}

#[test]
fn a_testver_mappa_elotaggal_es_utotaggal_sem_vedett() -> Eredmeny {
    let alap = TesztMappa::uj("mappa-vedett-testver")?;
    let profil = alap.0.join("profil");
    let kepek = kepes_mappa(&profil, "Pictures")?;
    let vedettek = Vedett::uj(Some(profil.clone()), vec![kepek]);
    for nev in ["Pictures2", "My Pictures", "Pictures-old"] {
        let testver = kepes_mappa(&profil, nev)?;
        assert!(!vedettek.vedett(&testver), "{nev} nem védett");
    }
    Ok(())
}

#[cfg(not(windows))]
#[test]
fn a_kisbetus_testver_masik_mappa() -> Eredmeny {
    let alap = TesztMappa::uj("mappa-vedett-kisbetu")?;
    let profil = alap.0.join("profil");
    let kepek = kepes_mappa(&profil, "Pictures")?;
    let vedettek = Vedett::uj(Some(profil.clone()), vec![kepek]);
    let testver = kepes_mappa(&profil, "pictures")?;
    assert!(!vedettek.vedett(&testver), "a kisbetűs testvér másik mappa");
    Ok(())
}

#[cfg(windows)]
#[test]
fn windowson_a_vedett_mappa_mas_irasmodja_is_vedett() -> Eredmeny {
    let alap = TesztMappa::uj("mappa-vedett-irasmod")?;
    let profil = alap.0.join("profil");
    let kepek = kepes_mappa(&profil, "Pictures")?;
    let vedettek = Vedett::uj(Some(profil.clone()), vec![kepek]);
    assert!(
        vedettek.vedett(&profil.join("PICTURES")),
        "a másik írásmód is védett"
    );
    Ok(())
}
