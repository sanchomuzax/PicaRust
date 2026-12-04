//! A hibagyűjtő bejárás (`fa_beolvas_hibaval`) döntése a gyökérről, ha nem talál képet (#306).
//!
//! A mérce a `pr-app/tests/valtozas_meres.py` futtatott PicasaPy-mintái: ahol a PicasaPy
//! takarít, a gyökér elérhető; ahol megtartja a rácsot, a gyökér ismeretlen részfa.

use std::path::{Path, PathBuf};

use pr_scan::{fa_beolvas_hibaval, Bejaras};

/// Egy ideiglenes mappa, benne a `keptar` gyökérrel; a mellette lévő mappák a képtáron kívüliek.
struct Keptar(PathBuf);

impl Keptar {
    fn uj(nev: &str) -> Result<Self, String> {
        let munkafa = Path::new(env!("CARGO_MANIFEST_DIR"))
            .ancestors()
            .nth(2)
            .ok_or_else(|| "nem talalhato a munkafa gyokere".to_string())?;
        let ut = munkafa.join(".tmp").join(format!(
            "picarust-gyokerdontes-{nev}-{}",
            std::process::id()
        ));
        if ut.exists() {
            std::fs::remove_dir_all(&ut).map_err(|hiba| hiba.to_string())?;
        }
        std::fs::create_dir_all(ut.join("keptar")).map_err(|hiba| hiba.to_string())?;
        Ok(Self(ut))
    }

    fn gyoker(&self) -> PathBuf {
        self.0.join("keptar")
    }

    /// A gyökérhez képest létrehoz egy bejegyzést: a `/` végű útvonal üres mappa, más fájl.
    fn letrehoz(&self, relativis: &str) -> Result<(), String> {
        let ut = self.gyoker().join(relativis);
        if relativis.ends_with('/') {
            return std::fs::create_dir_all(&ut).map_err(|hiba| hiba.to_string());
        }
        if let Some(szulo) = ut.parent() {
            std::fs::create_dir_all(szulo).map_err(|hiba| hiba.to_string())?;
        }
        std::fs::write(&ut, b"x").map_err(|hiba| hiba.to_string())
    }

    /// Szimbolikus link a gyökérben; a relatív cél a gyökérhez képest értendő.
    #[cfg(unix)]
    fn link(&self, nev: &str, cel: &str) -> Result<(), String> {
        std::os::unix::fs::symlink(cel, self.gyoker().join(nev)).map_err(|hiba| hiba.to_string())
    }

    fn bejaras(&self) -> Bejaras {
        fa_beolvas_hibaval(&self.gyoker())
    }
}

impl Drop for Keptar {
    fn drop(&mut self) {
        // A remove_dir_all a linkeket nem követi: csak a linket törli.
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

fn mappa_utak(bejaras: &Bejaras) -> Vec<PathBuf> {
    bejaras
        .mappak
        .iter()
        .map(|mappa| mappa.ut.clone())
        .collect()
}

/// A gyökér elérhető, kép nélküli: sem találat, sem ismeretlen részfa.
fn elerheto_ures(keptar: &Keptar, nev: &str) {
    assert_eq!(keptar.bejaras(), Bejaras::default(), "{nev}");
}

/// A gyökér ismeretlen részfa: a hívó megtartja az előző állapotot.
fn ismeretlen_gyoker(keptar: &Keptar, nev: &str) {
    let bejaras = keptar.bejaras();
    assert_eq!(mappa_utak(&bejaras), Vec::<PathBuf>::new(), "{nev}");
    assert_eq!(bejaras.olvashatatlan_mappak, [keptar.gyoker()], "{nev}");
}

#[test]
fn a_nevszurovel_kihagyott_almappa_elerhetonek_mutatja_a_gyokeret() -> Result<(), String> {
    for (nev, bejegyzes) in [
        ("temp", "temp/"),
        ("originals", "Originals/regi.jpg"),
        ("thumbs", "THUMBS/"),
        ("melyebben", "ures/temp/"),
    ] {
        let keptar = Keptar::uj(nev)?;
        keptar.letrehoz(bejegyzes)?;
        elerheto_ures(&keptar, nev);
    }
    Ok(())
}

#[test]
fn a_rejtett_a_hasonlo_nevu_mappa_es_a_temp_nevu_fajl_nem_bizonyit() -> Result<(), String> {
    for (nev, bejegyzes) in [
        ("rejtett", ".picasaoriginals/regi.jpg"),
        ("rejtettben", ".rejtett/temp/"),
        ("hasonlo", "temp2/"),
        ("tempfajl", "temp"),
    ] {
        let keptar = Keptar::uj(nev)?;
        keptar.letrehoz(bejegyzes)?;
        ismeretlen_gyoker(&keptar, nev);
    }
    Ok(())
}

#[test]
fn a_nevszurt_es_a_rejtett_almappa_kepe_nem_kerul_a_listaba() -> Result<(), String> {
    let keptar = Keptar::uj("kizart_kepek")?;
    for bejegyzes in ["testver/a.jpg", "temp/b.jpg", ".rejtett/c.jpg"] {
        keptar.letrehoz(bejegyzes)?;
    }
    let bejaras = keptar.bejaras();
    assert_eq!(mappa_utak(&bejaras), [keptar.gyoker().join("testver")]);
    assert_eq!(bejaras.olvashatatlan_mappak, Vec::<PathBuf>::new());
    Ok(())
}

#[cfg(unix)]
#[test]
fn a_linkelt_almappa_kepe_a_link_utvonalan_jon() -> Result<(), String> {
    let keptar = Keptar::uj("link_kep")?;
    keptar.letrehoz("../kulso/kulso.jpg")?;
    keptar.link("link", "../kulso")?;
    let bejaras = keptar.bejaras();
    assert_eq!(mappa_utak(&bejaras), [keptar.gyoker().join("link")]);
    assert_eq!(
        bejaras.mappak[0].fotok[0].ut,
        keptar.gyoker().join("link").join("kulso.jpg")
    );
    assert_eq!(bejaras.olvashatatlan_mappak, Vec::<PathBuf>::new());
    Ok(())
}

#[cfg(unix)]
#[test]
fn a_linkelt_csak_inis_es_a_nevszurt_nevu_linkelt_mappa_bizonyit() -> Result<(), String> {
    for (nev, link, tartalom) in [
        ("link_ini", "link", "../kulso/.picasa.ini"),
        ("link_temp", "temp", "../kulso/kulso.jpg"),
    ] {
        let keptar = Keptar::uj(nev)?;
        keptar.letrehoz(tartalom)?;
        keptar.link(link, "../kulso")?;
        elerheto_ures(&keptar, nev);
    }
    Ok(())
}

#[cfg(unix)]
#[test]
fn az_ures_a_koros_a_torott_a_rejtett_es_a_rendszerutra_mutato_link_nem_bizonyit(
) -> Result<(), String> {
    for (nev, link, cel) in [
        ("link_ures", "link", "../ures"),
        ("link_koros", "koros", "."),
        ("link_torott", "link", "../nincs_ilyen"),
        ("link_torott_temp", "temp", "../nincs_ilyen"),
        ("link_rejtett", ".rejtett", "../kulso"),
        ("link_rendszer", "rendszer", "/usr/share"),
    ] {
        let keptar = Keptar::uj(nev)?;
        keptar.letrehoz("../ures/")?;
        keptar.letrehoz("../kulso/kulso.jpg")?;
        keptar.link(link, cel)?;
        ismeretlen_gyoker(&keptar, nev);
    }
    Ok(())
}

/// A linkhurok célja nem deríthető ki (rootként sem), a törött link viszont megszűnt útvonal.
/// A PicasaPy az előbbi helyén megtartja a képeket (`linkelt_almappa_linkhurokka_valik`).
#[cfg(unix)]
#[test]
fn a_linkhurok_ismeretlen_reszfa_a_torott_link_nem() -> Result<(), String> {
    let keptar = Keptar::uj("link_hurok")?;
    keptar.letrehoz("testver/a.jpg")?;
    keptar.link("hurok", "hurok")?;
    keptar.link("torott", "../nincs_ilyen")?;
    let bejaras = keptar.bejaras();
    assert_eq!(mappa_utak(&bejaras), [keptar.gyoker().join("testver")]);
    assert_eq!(
        bejaras.olvashatatlan_mappak,
        [keptar.gyoker().join("hurok")]
    );
    Ok(())
}
