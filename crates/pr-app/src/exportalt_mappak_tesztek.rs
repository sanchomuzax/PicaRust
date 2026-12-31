//! Az „Exportált képek” listájának tárolása (#738).

use std::path::PathBuf;
use std::time::{Duration, Instant};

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
            Ok(super::Uzenet::Letezok(_, lista)) => break lista,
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
            Ok(super::Uzenet::Letezok(_, lista)) => break lista,
            Ok(_) => continue,
            Err(h) => return Err(h.to_string()),
        }
    };
    assert_eq!(masodik.len(), 1, "a törölt célmappa eltűnik a listából");
    assert_eq!(masodik[0].0, megvan);

    let _ = std::fs::remove_dir_all(&alap);
    Ok(())
}

/// A nem válaszoló mappa vizsgálata: a próba a lassú útvonalon vár.
fn lassu_proba(ut: PathBuf) -> Option<Sor> {
    if ut.to_string_lossy().contains("lassu") {
        std::thread::sleep(Duration::from_secs(2));
    }
    Some((ut.clone(), ut, "Utazás".to_owned(), false))
}

/// A küldött listák: az idejük, és soronként a besorolás és a lassú jelölés.
fn kuldesek(hataridok: [Duration; 2]) -> Vec<(Duration, Vec<(String, bool)>)> {
    let lista = utak(&["/lassu-halozati", "/gyors"]);
    let kezdet = Instant::now();
    let mut kuldott = Vec::new();
    sorok_osszegyujtese(lista, hataridok, lassu_proba, |sorok| {
        let sorok = sorok
            .into_iter()
            .map(|(_, _, kategoria, lassu)| (kategoria, lassu));
        kuldott.push((kezdet.elapsed(), sorok.collect()));
    });
    kuldott
}

#[test]
fn a_nem_valaszolo_kulso_mappa_nem_akasztja_meg_a_tobbieket_904() {
    let kuldott = kuldesek([Duration::from_millis(200), Duration::from_millis(500)]);
    let kesz = ("Utazás".to_owned(), false);
    assert_eq!(kuldott.len(), 2);
    assert!(kuldott.iter().all(|(ido, _)| *ido < Duration::from_secs(2)));
    // előbb mindkét sor megvan, a hallgató csak a végső határidőnél számít nem elérhetőnek
    assert_eq!(kuldott[0].1, [(String::new(), false), kesz.clone()]);
    assert_eq!(kuldott[1].1, [(String::new(), true), kesz]);
}

#[test]
fn a_kesve_valaszolo_kulso_mappa_nem_lesz_elerhetetlen_904() {
    let kuldott = kuldesek([Duration::from_millis(200), Duration::from_secs(20)]);
    let kesz = ("Utazás".to_owned(), false);
    assert_eq!(kuldott.len(), 2);
    assert_eq!(kuldott[0].1, [(String::new(), false), kesz.clone()]);
    assert_eq!(kuldott[1].1, [kesz.clone(), kesz]);
}
