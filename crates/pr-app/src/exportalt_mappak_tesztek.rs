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

#[test]
fn a_hianyzo_vagy_torolt_mappa_eltunik_az_exportalt_listabol_1115() -> Result<(), String> {
    let alap = std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .ancestors()
        .nth(2)
        .ok_or("nem található a munkafa gyökere")?
        .join(".tmp")
        .join(format!("pr-exportalt-1115-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&alap);
    let megvan = alap.join("megvan");
    let torolt = alap.join("torolt");
    std::fs::create_dir_all(&megvan).map_err(|h| h.to_string())?;
    std::fs::create_dir_all(&torolt).map_err(|h| h.to_string())?;

    let mut nyilvantarto = super::ExportaltMappak::default();
    nyilvantarto.megjegyez(&megvan, None, None);
    nyilvantarto.megjegyez(&torolt, None, None);

    nyilvantarto.frissit();
    let elso = loop {
        match nyilvantarto
            .be
            .recv_timeout(std::time::Duration::from_secs(3))
        {
            Ok(super::Uzenet::Letezok(lista)) => break lista,
            Ok(_) => continue,
            Err(h) => return Err(h.to_string()),
        }
    };
    assert_eq!(elso.len(), 2, "mindkét létező mappa megjelenik");

    std::fs::remove_dir_all(&torolt).map_err(|h| h.to_string())?;
    nyilvantarto.frissit();
    let masodik = loop {
        match nyilvantarto
            .be
            .recv_timeout(std::time::Duration::from_secs(3))
        {
            Ok(super::Uzenet::Letezok(lista)) => break lista,
            Ok(_) => continue,
            Err(h) => return Err(h.to_string()),
        }
    };
    assert_eq!(masodik.len(), 1, "a törölt célmappa eltűnik a listából");
    assert_eq!(masodik[0].0, megvan);

    let _ = std::fs::remove_dir_all(&alap);
    Ok(())
}
