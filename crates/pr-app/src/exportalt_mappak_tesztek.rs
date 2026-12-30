//! Az „Exportált képek” listájának tárolása (#738).

use std::path::PathBuf;

use super::{dekodol, egyesitve, kodol, sorok_osszegyujtese, Sor, LEGFELJEBB};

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

/// A nem válaszoló mappa vizsgálata: a próba a lassú útvonalon vár.
fn lassu_proba(ut: PathBuf) -> Option<Sor> {
    if ut.to_string_lossy().contains("lassu") {
        std::thread::sleep(std::time::Duration::from_secs(2));
    }
    Some((ut.clone(), ut, String::new(), false))
}

#[test]
fn a_nem_valaszolo_kulso_mappa_nem_akasztja_meg_a_tobbieket_904() {
    let lista = utak(&["/lassu-halozati", "/gyors"]);
    let kezdete = std::time::Instant::now();
    let sorok = sorok_osszegyujtese(lista, std::time::Duration::from_millis(200), lassu_proba);
    assert!(kezdete.elapsed() < std::time::Duration::from_secs(1));
    // mindkét sor megvan: a lassú jelölve van, a gyors rendben
    assert_eq!(sorok.len(), 2);
    assert!(sorok[0].3, "a lassú mappa jelölve van");
    assert!(!sorok[1].3, "a gyors mappa rendben van");
}
