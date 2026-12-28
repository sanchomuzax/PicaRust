//! A valódi főmenü-kattintástól az ini-ig és a megjelenített rácsig (#935).

use super::*;

#[test]
fn a_menukattintas_az_inibe_es_a_racsba_is_az_uj_sorrendet_viszi() -> Result<(), String> {
    let alap = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../.tmp")
        .join(format!("picarust-935-vegiut-{}", std::process::id()));
    let mappa = alap.join("kepek");
    let gyorstar = alap.join("gyorstar");
    std::fs::create_dir_all(&mappa).map_err(|h| h.to_string())?;
    std::fs::create_dir_all(&gyorstar).map_err(|h| h.to_string())?;
    for nev in ["a.jpg", "b.jpg", "c.jpg"] {
        std::fs::write(mappa.join(nev), b"kep").map_err(|h| h.to_string())?;
    }
    std::fs::write(
        mappa.join(".picasa.ini"),
        "[b.jpg]\npriority=1.0\n[a.jpg]\npriority=2.0\n[c.jpg]\npriority=3.0\n",
    )
    .map_err(|h| h.to_string())?;
    let beolvasott = pr_scan::mappa_beolvas(&mappa);
    let mut index = pr_index::Index::megnyit(&gyorstar.join(crate::munkasok::INDEX_FAJL))
        .map_err(|h| h.to_string())?;
    index
        .frissit(std::slice::from_ref(&beolvasott))
        .map_err(|h| h.to_string())?;
    drop(index);

    let mut racs = crate::felulet::racs_tesztek::Proba::uj(680)?;
    racs.kezelo.konyvtarat_cserel(
        &racs.app,
        &pr_scan::Valtozasok::default(),
        vec![beolvasott],
        None,
    );
    let racs_nevek = |proba: &crate::felulet::racs_tesztek::Proba| {
        proba
            .kezelo
            .allapot
            .borrow()
            .fotok
            .iter()
            .filter_map(|foto| {
                foto.ut
                    .file_name()
                    .map(|n| n.to_string_lossy().into_owned())
            })
            .collect::<Vec<_>>()
    };
    assert_eq!(racs_nevek(&racs), ["b.jpg", "a.jpg", "c.jpg"]);
    // a név, a dátum és a méret szerinti rend itt mind a, b, c: a fordított sorrend egyikkel sem téveszthető össze

    let menumappa = mappa.clone();
    let menugyorstar = gyorstar.clone();
    let rendezett = std::thread::spawn(move || {
        crate::menusor_felulet::tesztek::mappa_rendezesi_menu_eredmeny(
            &menumappa,
            menugyorstar,
            "menuFolderSortReverse",
        )
    })
    .join()
    .map_err(|_| "a menükattintás próbája váratlanul leállt".to_owned())??;
    rendezes_kesz(&mut racs.kezelo, &racs.app, rendezett);
    assert_eq!(racs_nevek(&racs), ["c.jpg", "a.jpg", "b.jpg"]);
    let ini = std::fs::read_to_string(mappa.join(".picasa.ini")).map_err(|h| h.to_string())?;
    for vart in [
        "[c.jpg]\npriority=1.0",
        "[a.jpg]\npriority=2.0",
        "[b.jpg]\npriority=3.0",
    ] {
        assert!(ini.contains(vart), "hiányzik {vart:?} az ini-ből: {ini:?}");
    }
    Ok(())
}
