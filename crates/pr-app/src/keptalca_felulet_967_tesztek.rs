//! A képtálca hiányzó felső sora, infósávja és albumejtései (#967).

use super::*;

const CSILLAG_GOMB: (f32, f32) = (380.0, 607.0);
const UJ_ALBUM_CEL: (f32, f32) = (120.0, 106.0);

fn album_pont(proba: &Proba, token: &str) -> Result<(f32, f32), String> {
    let albumok = proba.app.get_albumok();
    let sor = albumok
        .iter()
        .position(|album| album.token == token)
        .ok_or_else(|| format!("nincs {token} album"))?;
    let van_sajat = albumok.iter().any(|album| !album.kulonleges);
    let uj_album_sav = if van_sajat || proba.app.get_albumok_csukva() {
        0.0
    } else {
        40.0
    };
    let y = proba.app.global::<MenuAllapot>().get_magassag()
        + 35.0
        + 22.0
        + uj_album_sav
        + sor as f32 * 22.0
        + 11.0;
    Ok((60.0, y))
}

#[test]
fn a_felso_csillag_a_fokuszkepe_vegyes_kijelolesnel_es_kattintasra_valt() -> Result<(), String> {
    let mut proba = Proba::uj(680)?;
    proba
        .kezelo
        .allapot
        .borrow_mut()
        .csillagok_beallit([PathBuf::from("album/0.jpg")].into_iter().collect());

    proba.kep_kattintas(0, &[])?;
    proba.kep_kattintas(1, &[Key::Control])?;
    assert!(
        !proba.app.global::<KeptalcaAllapot>().get_csillagos(),
        "a fókuszkép 1.jpg csillagtalan"
    );

    bal(&mut proba, CSILLAG_GOMB);
    let allapot = proba.kezelo.allapot.borrow();
    assert!(!allapot.csillag_e(Path::new("album/0.jpg")));
    assert!(allapot.csillag_e(Path::new("album/1.jpg")));
    assert!(
        proba.app.global::<KeptalcaAllapot>().get_csillagos(),
        "a kijelölés többi csillaga nem írja felül a fókuszképet"
    );
    Ok(())
}

#[test]
fn a_kek_infosav_a_talca_egy_es_tobb_kepenek_adatait_mutatja() -> Result<(), String> {
    let mut proba = Proba::uj(680)?;
    belyegkepek_megjottek(&mut proba)?;
    proba.kep_kattintas(0, &[])?;
    assert!(info(&proba).starts_with("0.jpg"), "{}", info(&proba));
    bal(&mut proba, MEGTARTAS);
    proba.kijeloles_nelkul();
    lep(&mut proba);
    assert!(info(&proba).starts_with("0.jpg"), "{}", info(&proba));
    // a sáv a tálca képét írja ki, kijelölés nélkül is
    let kiirt = proba.app.get_allapot();
    assert!(kiirt.starts_with("0.jpg"), "{kiirt}");

    proba.kep_kattintas(1, &[])?;
    bal(&mut proba, MEGTARTAS);
    proba.kijeloles_nelkul();
    lep(&mut proba);
    assert!(info(&proba).starts_with("2 kép"), "{}", info(&proba));
    let kiirt = proba.app.get_allapot();
    assert!(kiirt.starts_with("2 kép"), "{kiirt}");

    proba.kep_kattintas(2, &[])?;
    assert!(info(&proba).starts_with("3 kép"), "{}", info(&proba));
    Ok(())
}

/// Minden rácskép megkapja a bélyegképét: különben a „Bélyegképek készítése” munkafelirat
/// (elsőbbségi szöveg) állhatna a sávban.
fn belyegkepek_megjottek(proba: &mut Proba) -> Result<(), String> {
    let fotok = proba.kezelo.allapot.borrow().fotok.clone();
    for (id, foto) in fotok.into_iter().enumerate() {
        proba
            .kezelo
            .eredmeny_ki
            .send(crate::munkasok::Eredmeny::Belyegkep {
                id,
                foto,
                kep: Some(pr_thumbs::belyegkep::Pixelek {
                    szel: 64,
                    mag: 64,
                    rgb: vec![0; 64 * 64 * 3],
                }),
                szerkesztett: false,
            })
            .map_err(|hiba| hiba.to_string())?;
    }
    lep(proba);
    Ok(())
}

fn info(proba: &Proba) -> String {
    proba.app.global::<KeptalcaAllapot>().get_info().to_string()
}

#[test]
fn az_album_sor_es_az_ures_lista_huzasi_cel_a_picasapy_szerint() -> Result<(), String> {
    let mut proba = Proba::uj(680)?;
    let (_tar, fajlok) = lemezes_mappa(&mut proba)?;
    let token = uj_album_ket_keppel(&mut proba)?;
    let album_adat = crate::albumlista::AlbumMappaAdat {
        albumok: vec![crate::albumlista::AlbumDefinicio::uj(
            &token,
            Some("Tálcapróba"),
        )],
        fotok: fajlok
            .iter()
            .enumerate()
            .map(|(index, ut)| crate::albumlista::AlbumFotoAdat {
                ut: ut.clone(),
                modositva_ns: 0,
                felvetel_mp: None,
                kezi_datum_mp: None,
                csillagos: false,
                album_tokenek: if index < 2 {
                    vec![token.clone()]
                } else {
                    Vec::new()
                },
                albumorder: None,
            })
            .collect(),
    };
    let lista = crate::albumlista::osszeallit(&[album_adat], 0);
    proba
        .kezelo
        .oldalsav_kezelo
        .borrow_mut()
        .albumok
        .alkalmaz(&proba.app, lista);
    proba
        .app
        .set_albumok(slint::ModelRc::from(std::rc::Rc::clone(
            &proba.kezelo.oldalsav_kezelo.borrow().albumok.lista,
        )));
    proba.kep_kattintas(8, &[])?;

    let cel = album_pont(&proba, &token)?;
    let kezdo = proba.cella_kozepe(8)?;
    huz(&mut proba, kezdo, cel, |app| {
        assert_eq!(
            app.global::<KeptalcaAllapot>().get_album_cel_token(),
            token,
            "a mutató alatti albumsor nem kapta meg a célkiemelést"
        );
    });
    var(&mut proba, "a húzott kép bekerül az albumba", |_| {
        ini(&fajlok[2]).contains(&format!("albums={token}"))
    })
}

#[test]
fn az_ures_albumlista_es_az_osszecsukott_csoport_celviselkedese() -> Result<(), String> {
    let mut ures = Proba::uj(680)?;
    ures.kep_kattintas(0, &[])?;
    let kezdo = ures.cella_kozepe(0)?;
    huz(&mut ures, kezdo, UJ_ALBUM_CEL, |app| {
        assert_eq!(
            app.global::<KeptalcaAllapot>().get_album_cel_token(),
            "__uj_album__",
            "az üres albumlista nem lett újalbum-cél"
        );
    });
    var(&mut ures, "az album létrehozása megnyílik", |ures| {
        ures.app.global::<AthelyezesAllapot>().get_lap() == AthelyezesLap::UjMappa
    })?;
    ures.billentyu(Key::Escape);
    lep(&mut ures);

    bal(&mut ures, (60.0, 75.0));
    assert!(
        ures.app.get_albumok_csukva(),
        "az Albumok csoport nem csukódott össze"
    );
    ures.kep_kattintas(0, &[])?;
    let kezdo = ures.cella_kozepe(0)?;
    huz(&mut ures, kezdo, UJ_ALBUM_CEL, |app| {
        assert!(
            app.global::<KeptalcaAllapot>()
                .get_album_cel_token()
                .is_empty(),
            "az összecsukott albumcsoport még mindig célpont"
        );
    });
    Ok(())
}

#[test]
fn a_felso_csillag_a_nezoben_a_latott_kepet_mutatja_es_a_tobbi_utrol_is_frissul(
) -> Result<(), String> {
    let mut proba = Proba::uj(680)?;
    proba
        .kezelo
        .allapot
        .borrow_mut()
        .csillagok_beallit([PathBuf::from("album").join("0.jpg")].into_iter().collect());
    proba.kep_kattintas(0, &[])?;
    assert!(proba.app.global::<KeptalcaAllapot>().get_csillagos());

    proba.app.invoke_kep_megnyitva(0);
    lep(&mut proba);
    proba.app.invoke_nezo_lapozas(1);
    lep(&mut proba);
    let gomb = proba.app.global::<KeptalcaAllapot>();
    assert!(gomb.get_van_csillag_cel(), "a nézőben a gomb él");
    assert!(
        !gomb.get_csillagos(),
        "lapozás után az 1.jpg csillagtalan, a gomb a látott képet mutatja"
    );

    // más útról (diavetítés, gyorsnéző, csoportos jelölés) váltott csillag is látszik
    let _ = proba
        .kezelo
        .allapot
        .borrow_mut()
        .csillag_kapcsol(&PathBuf::from("album").join("1.jpg"));
    lep(&mut proba);
    assert!(proba.app.global::<KeptalcaAllapot>().get_csillagos());
    Ok(())
}
