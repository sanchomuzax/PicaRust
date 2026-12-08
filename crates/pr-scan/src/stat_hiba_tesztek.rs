//! A csak részben olvasható adatú mappa sorsa (#316) rendes fájlon, injektált hibával: valódi
//! fájlrendszeren egy mappán belül csak fájllinken állítható elő. A mérce a
//! `pr-app/tests/valtozas_meres.py` futtatott PicasaPy-mérése (`_RESZLEGES_MINTAK`):
//!
//! - részleges hiba: a hibás kép nem találat, a mappa többi képe és az almappái bejárásra kerülnek,
//!   a hibás képet a bejárás külön jelzi, hogy a hívó a korábbi rekordját megtarthassa;
//! - a mappa minden képe hibás, de a mappa listázható: a mappa kimarad, az almappái maradnak.

use std::path::{Path, PathBuf};

use super::{bejar_olvasoval, BejarasBeallitas, Fajl, FotoOlvaso, Jarat};
use crate::Foto;

struct Keptar(PathBuf);

impl Keptar {
    fn uj(nev: &str) -> Result<Self, String> {
        let munkafa = Path::new(env!("CARGO_MANIFEST_DIR"))
            .ancestors()
            .nth(2)
            .ok_or_else(|| "nem található a munkafa gyökere".to_string())?;
        let ut = munkafa
            .join(".tmp")
            .join(format!("picarust-stat-hiba-{nev}-{}", std::process::id()));
        if ut.exists() {
            std::fs::remove_dir_all(&ut).map_err(|hiba| hiba.to_string())?;
        }
        for kep in [
            "album/a.jpg",
            "album/al/al.jpg",
            "album/b.jpg",
            "testver/t.jpg",
        ] {
            let kep = ut.join(kep);
            if let Some(szulo) = kep.parent() {
                std::fs::create_dir_all(szulo).map_err(|hiba| hiba.to_string())?;
            }
            std::fs::write(&kep, b"kep").map_err(|hiba| hiba.to_string())?;
        }
        Ok(Self(ut))
    }

    fn jaras(&self, szigoru: bool, olvaso: FotoOlvaso) -> Jarat {
        bejar_olvasoval(&self.0, &BejarasBeallitas::alap(), szigoru, olvaso)
    }
}

impl Drop for Keptar {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

fn hibas_ha(fajl: &Fajl, hibas: &[&str]) -> std::io::Result<Foto> {
    let nev = fajl.bejegyzes.file_name();
    if hibas.iter().any(|hibas| nev == *hibas) {
        return Err(std::io::Error::other("injektált hiba"));
    }
    fajl.foto()
}

fn a_b_hibas(fajl: &Fajl) -> std::io::Result<Foto> {
    hibas_ha(fajl, &["b.jpg"])
}

fn az_album_minden_kepe_hibas(fajl: &Fajl) -> std::io::Result<Foto> {
    hibas_ha(fajl, &["a.jpg", "b.jpg"])
}

/// A talált mappák és képeik neve.
fn talalatok(jarat: &Jarat) -> Vec<String> {
    jarat
        .mappak
        .iter()
        .flat_map(|mappa| {
            mappa.fotok.iter().map(move |foto| {
                let kep = foto.ut.file_name().unwrap_or_default().to_string_lossy();
                format!("{}/{kep}", mappa.nev)
            })
        })
        .collect()
}

#[test]
fn reszleges_adathiba_csak_a_hibas_kepet_hagyja_ki_es_kulon_jelzi() -> Result<(), String> {
    let keptar = Keptar::uj("reszleges")?;
    for szigoru in [true, false] {
        let jarat = keptar.jaras(szigoru, a_b_hibas);
        assert_eq!(
            talalatok(&jarat),
            ["album/a.jpg", "al/al.jpg", "testver/t.jpg"],
            "szigorú: {szigoru}"
        );
        assert_eq!(
            jarat.olvashatatlan,
            Vec::<PathBuf>::new(),
            "szigorú: {szigoru}"
        );
        assert_eq!(
            jarat.hibas_kepek,
            [keptar.0.join("album").join("b.jpg")],
            "szigorú: {szigoru}"
        );
    }
    Ok(())
}

#[test]
fn teljes_adathiba_utan_a_mappa_nem_talalat_es_a_kepei_sem_megtartandok() -> Result<(), String> {
    let keptar = Keptar::uj("teljes")?;
    for szigoru in [true, false] {
        let jarat = keptar.jaras(szigoru, az_album_minden_kepe_hibas);
        assert_eq!(
            talalatok(&jarat),
            ["al/al.jpg", "testver/t.jpg"],
            "szigorú: {szigoru}"
        );
        assert_eq!(
            jarat.olvashatatlan,
            Vec::<PathBuf>::new(),
            "szigorú: {szigoru}"
        );
        assert_eq!(
            jarat.hibas_kepek,
            Vec::<PathBuf>::new(),
            "szigorú: {szigoru}"
        );
    }
    Ok(())
}
