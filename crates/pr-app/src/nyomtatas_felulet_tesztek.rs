//! A nyomtatás forrásválasztásának próbái.

use super::{nyomtatando_utak, vegleges_pdf_ut};
use std::path::PathBuf;

#[test]
fn a_nem_ures_talca_felulirja_a_kijelolest() {
    let talca = vec![PathBuf::from("masik-mappa").join("talcas.jpg")];
    let kijeloles = vec![PathBuf::from("mappa").join("kijelolt.jpg")];
    assert_eq!(nyomtatando_utak(&talca, &kijeloles), talca);
}

#[test]
fn ures_talcaval_a_kijeloles_marad_a_forras() {
    let kijeloles = vec![PathBuf::from("mappa").join("kijelolt.jpg")];
    assert_eq!(nyomtatando_utak(&[], &kijeloles), kijeloles);
}

#[test]
fn a_fajlvalaszto_vegleges_neve_pdf_kiterjesztest_kap() {
    assert_eq!(
        vegleges_pdf_ut(PathBuf::from("mappa").join("nyomat")),
        PathBuf::from("mappa").join("nyomat.pdf")
    );
    assert_eq!(
        vegleges_pdf_ut(PathBuf::from("mappa").join("nyomat.pdf")),
        PathBuf::from("mappa").join("nyomat.pdf")
    );
}
