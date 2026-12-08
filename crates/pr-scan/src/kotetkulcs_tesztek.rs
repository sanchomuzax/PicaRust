//! A Windows-kötetkulcs (#316). A kulcs képzése szövegből dolgozik, ezért minden rendszeren
//! mérhető Windows-utakkal.

use std::path::Path;

use super::{kotetgyoker, kotetkulcs};

#[test]
fn a_meghajtobetus_utvonal_kulcsa_a_meghajto() {
    for ut in [
        r"C:\",
        r"c:\Keptar\album",
        r"C:/keptar/album",
        r"\\?\C:\keptar\ures",
    ] {
        assert_eq!(kotetgyoker(ut).as_deref(), Some("c:"), "{ut}");
    }
}

#[test]
fn az_unc_utvonal_kulcsa_a_szerver_es_a_megosztas() {
    for ut in [
        r"\\nas\foto",
        r"\\NAS\Foto\2024\nyar",
        r"\\?\UNC\nas\foto\ures",
        r"//nas/foto/ures",
    ] {
        assert_eq!(kotetgyoker(ut).as_deref(), Some(r"\\nas\foto"), "{ut}");
    }
}

#[test]
fn a_kotet_nevu_utvonal_kulcsa_maga_a_kotetnev() {
    let ut = r"\\?\Volume{0F0F0F0F-0000-0000-0000-000000000000}\ures";
    assert_eq!(
        kotetgyoker(ut).as_deref(),
        Some("volume{0f0f0f0f-0000-0000-0000-000000000000}")
    );
}

#[test]
fn a_mas_koteten_ulo_mappa_kulcsa_elter_a_szulojetol() {
    // A feloldott mappa és a feloldott szülője: a másik meghajtóra vagy megosztásra mutató link.
    for (mappa, szulo) in [
        (r"\\?\D:\ures", r"\\?\C:\keptar"),
        (r"\\?\UNC\nas\foto\ures", r"\\?\C:\keptar"),
        (r"\\nas\video\ures", r"\\nas\foto"),
        (r"\\masik\foto\ures", r"\\nas\foto"),
    ] {
        let (mappa_kulcsa, szulo_kulcsa) = (kotetgyoker(mappa), kotetgyoker(szulo));
        assert!(mappa_kulcsa.is_some() && szulo_kulcsa.is_some(), "{mappa}");
        assert_ne!(mappa_kulcsa, szulo_kulcsa, "{mappa}");
    }
}

#[test]
fn a_kotetgyoker_nelkuli_utvonalnak_nincs_kulcsa() {
    for ut in [
        "",
        "album",
        r"album\kep",
        r"\keptar",
        r"\\nas",
        r"\\nas\",
        r"\\?\UNC\nas",
        r"\\?\",
    ] {
        assert_eq!(kotetgyoker(ut), None, "{ut}");
    }
}

#[test]
fn a_feloldhatatlan_mappa_kulcsa_hiba() {
    let ut = Path::new(env!("CARGO_MANIFEST_DIR")).join("nincs_ilyen_mappa");
    assert_eq!(
        kotetkulcs(&ut).map_err(|hiba| hiba.kind()),
        Err(std::io::ErrorKind::NotFound)
    );
}
