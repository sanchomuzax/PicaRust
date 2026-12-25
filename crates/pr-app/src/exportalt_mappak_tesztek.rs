//! Az „Exportált képek” listájának tárolása (#738).

use std::path::PathBuf;

use super::{dekodol, egyesitve, kodol, LEGFELJEBB};

fn utak(nevek: &[&str]) -> Vec<PathBuf> {
    nevek.iter().map(PathBuf::from).collect()
}

#[test]
fn a_legfrissebb_elol_ismetles_nelkul() {
    let lista = egyesitve(&utak(&["/b"]), &utak(&["/a", "/b", "/c"]));
    assert_eq!(lista, utak(&["/b", "/a", "/c"]));
}

#[test]
fn legfeljebb_husz_mappa_marad() {
    let regiek: Vec<PathBuf> = (0..LEGFELJEBB)
        .map(|i| PathBuf::from(format!("/{i}")))
        .collect();
    let lista = egyesitve(&utak(&["/uj"]), &regiek);
    assert_eq!(lista.len(), 20);
    assert_eq!(lista.first(), Some(&PathBuf::from("/uj")));
    assert!(!lista.contains(&PathBuf::from("/19")));
}

#[test]
fn a_kulonleges_jeleket_tartalmazo_utvonal_epen_visszajon() {
    let lista = utak(&[r"C:\Kepek\100%25 nyár", "/a|b/ záró ", "/x"]);
    let kodolt = kodol(&lista);
    assert!(!kodolt.contains(' ') && !kodolt.contains('\n'), "{kodolt}");
    assert_eq!(dekodol(&kodolt), lista);
    assert!(dekodol("").is_empty());
}
