//! A dátummező naptárának számításai (#548).

use super::*;

/// A rács 0., utolsó előtti és megnevezett cellája `(iso, saját hónap-e)` alakban.
fn cella(racs: &[RacsNap], hely: usize) -> Option<(&str, bool)> {
    racs.get(hely)
        .map(|nap| (nap.iso.as_str(), nap.sajat_honap))
}

#[test]
fn a_racs_hat_hetes_hetfovel_kezd_es_a_szomszed_honapok_nem_sajatok() {
    let julius = racs(2024 * 12 + 6);
    assert_eq!(julius.len(), 42);
    assert_eq!(cella(&julius, 0), Some(("2024-07-01", true)));
    assert_eq!(cella(&julius, 30), Some(("2024-07-31", true)));
    assert_eq!(cella(&julius, 31), Some(("2024-08-01", false)));
    assert_eq!(cella(&julius, 41), Some(("2024-08-11", false)));
    assert_eq!(julius.get(30).map(|nap| nap.nap), Some(31));
}

#[test]
fn a_szokoev_februarja_es_az_evfordulo_is_jo() {
    let februar = racs(2024 * 12 + 1);
    assert_eq!(cella(&februar, 0), Some(("2024-01-29", false)));
    assert_eq!(cella(&februar, 3), Some(("2024-02-01", true)));
    assert_eq!(cella(&februar, 31), Some(("2024-02-29", true)));
    assert_eq!(cella(&februar, 32), Some(("2024-03-01", false)));
    let januar = racs(2025 * 12);
    assert_eq!(cella(&januar, 0), Some(("2024-12-30", false)));
    assert_eq!(cella(&januar, 2), Some(("2025-01-01", true)));
}

#[test]
fn a_cim_a_honap_neve_es_az_ev() {
    assert_eq!(cim(2024 * 12 + 6), "július 2024");
    assert_eq!(cim(2025 * 12), "január 2025");
    assert_eq!(cim(2023 * 12 + 11), "december 2023");
}

#[test]
fn a_mutatott_honap_a_mezo_napjae_hibas_vagy_ures_mezonel_a_mai() {
    let ma = "2026-12-16";
    assert_eq!(mutatott_honap("2024. 07. 15.", ma), 2024 * 12 + 6);
    assert_eq!(mutatott_honap("2025-01-02", ma), 2025 * 12);
    assert_eq!(mutatott_honap("", ma), 2026 * 12 + 11);
    assert_eq!(mutatott_honap("tavaly", ma), 2026 * 12 + 11);
}
