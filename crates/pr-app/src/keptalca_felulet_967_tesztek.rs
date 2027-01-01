//! A képtálca hiányzó felső sora, infósávja és albumejtései (#967).
use super::*;
use crate::felulet::athelyezes_felulet::cel_a_pontban;
use crate::felulet_generalt::KeresoAllapot;
use slint::PhysicalSize;
use std::io::Write;
use std::time::{Duration, Instant};
const CSILLAG_GOMB: (f32, f32) = (380.0, 607.0);
const FORGATAS_BALRA_GOMB: (f32, f32) = (421.0, 607.0);
const FORGATAS_JOBBRA_GOMB: (f32, f32) = (459.0, 607.0);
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
fn a_felso_forgatogombok_valodi_kattintasa_a_kijelolesre_kuldi_a_parancsot() -> Result<(), String> {
    let mut proba = Proba::uj(680)?;
    for magassag in [675, 680, 685] {
        proba.ablak.set_size(PhysicalSize::new(1000, magassag));
        proba.kezelo.atmeretezes(&proba.app);
        let kert = std::rc::Rc::new(std::cell::RefCell::new(Vec::<String>::new()));
        let celt = std::rc::Rc::clone(&kert);
        proba
            .app
            .global::<MenuAllapot>()
            .on_csoportos_kerve(move |azonosito| celt.borrow_mut().push(azonosito.to_string()));
        proba.kep_kattintas(0, &[])?;
        proba.kep_kattintas(1, &[Key::Control])?;
        bal(&mut proba, (FORGATAS_BALRA_GOMB.0, magassag as f32 - 74.0));
        bal(&mut proba, (FORGATAS_JOBBRA_GOMB.0, magassag as f32 - 74.0));
        assert_eq!(
            *kert.borrow(),
            ["menuBatchRotateLeft", "menuBatchRotateRight"],
            "{} px magas ablakban mindkét valós kattintás a kijelölt képekre küldte az irányt",
            magassag
        );
        assert_eq!(
            proba.kijelolt(),
            [0, 1],
            "a forgatás nem írta át a kijelölést"
        );
    }
    Ok(())
}
#[test]
fn nagy_kijelolesnel_a_talcakattintas_nem_jarja_be_ujra_a_keptarat() -> Result<(), String> {
    const DB: usize = 20_000;
    let mut proba = Proba::uj(680)?;
    let fotok: Vec<Foto> = (0..DB)
        .map(|index| Foto {
            ut: PathBuf::from("meres").join(format!("{index}.jpg")),
            meret: 1,
            mtime_ns: 0,
        })
        .collect();
    let _ = proba.kezelo.allapot.borrow_mut().hozzaad(
        Mappa {
            ut: PathBuf::from("meres"),
            nev: "meres".to_owned(),
            fotok,
        },
        DB,
    );
    proba.kezelo.modell.ujraepit();
    crate::keptalca::felulet::racs_kijeloles(&proba.app, &proba.kezelo.allapot, 6..6 + DB);
    assert_eq!(proba.app.global::<KeptalcaAllapot>().get_darab(), DB as i32);
    crate::keptalca::felulet::teszt_teljes_fotolista_bejarasok_nullazasa();
    let kezdet = Instant::now();
    // 20 000 elemnél a rács 12 px-es bélyegképekre törik; az első cella közepe 16,606.
    proba.menupontok.borrow_mut().retain(|m| m.0 == -1);
    proba.menut_rajzol();
    crate::keptalca::felulet::teszt_nagy_talca_meres(true);
    let kattintas_kezdete = Instant::now();
    proba.kattint(16.0, 606.0, &[]);
    let kattintas = kattintas_kezdete.elapsed();
    let frissites_kezdete = Instant::now();
    lep(&mut proba);
    let frissites_us = frissites_kezdete.elapsed().as_micros();
    crate::keptalca::felulet::teszt_nagy_talca_meres(false);
    let eltelt = kezdet.elapsed();
    let bejarasok = crate::keptalca::felulet::teszt_teljes_fotolista_bejarasok();
    let meres = format!(
        "TALCA_NAGY_KIJELOLES: kijelolt={DB} kattintas_us={} utani_fixture_us={frissites_us} teljes_ms={} teljes_keptar_bejaras={bejarasok}\n",
        kattintas.as_micros(),
        eltelt.as_millis(),
    );
    std::io::stdout()
        .write_all(meres.as_bytes())
        .map_err(|hiba| hiba.to_string())?;
    assert_eq!(
        bejarasok, 0,
        "a kattintás nem járhatja be újra mind a {DB} képet"
    );
    assert!(
        kattintas <= Duration::from_millis(250),
        "20 000 kijelölt képnél a kattintás nem akadhat: {} ms",
        kattintas.as_millis()
    );
    assert!(
        proba
            .app
            .global::<KeptalcaAllapot>()
            .get_kepek()
            .row_data(0)
            .is_some_and(|kep| kep.kijelolt),
        "a valós tálcakattintás után látszik a kijelölés"
    );
    assert!(
        proba
            .app
            .global::<KeptalcaAllapot>()
            .get_kepek()
            .row_data(1)
            .is_some_and(|kep| !kep.kijelolt),
        "a sima kattintás a tálca többi képének kijelölését elengedi"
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
        // a PicasaPy albumsora húzás közben nem színeződik, csak ejteni lehet rá
        assert!(!app.global::<AthelyezesAllapot>().get_uj_album_cel());
        assert_eq!(app.get_uj_album_magassag(), 0.0, "van saját album");
    });
    var(&mut proba, "a húzott kép bekerül az albumba", |_| {
        ini(&fajlok[2]).contains(&format!("albums={token}"))
    })
}
fn uj_album_cel(app: &AppWindow) -> bool {
    app.global::<AthelyezesAllapot>().get_uj_album_cel()
}
/// Az új album ablakát Enterrel elfogadja, és megvárja, hogy pontosan `darab` kép tagja legyen.
fn uj_album_tagjai(proba: &mut Proba, kep: &Path, darab: usize) -> Result<(), String> {
    var(proba, "az album létrehozása megnyílik", |proba| {
        proba.app.global::<AthelyezesAllapot>().get_lap() == AthelyezesLap::UjMappa
    })?;
    proba.billentyu(Key::Return);
    var(proba, "az új album megnyílik", |proba| {
        !proba.app.get_aktiv_album().is_empty()
    })?;
    let token = proba.app.get_aktiv_album().to_string();
    let szoveg = ini(kep);
    assert_eq!(
        szoveg.matches(&format!("albums={token}")).count(),
        darab,
        "{szoveg}"
    );
    Ok(())
}
#[test]
fn az_ures_albumlistara_ejtett_kijeloles_uj_album_lesz_es_a_kiemeles_eltunik() -> Result<(), String>
{
    let mut proba = Proba::uj(680)?;
    let (_tar, fajlok) = lemezes_mappa(&mut proba)?;
    proba.kep_kattintas(6, &[])?;
    proba.kep_kattintas(7, &[Key::Control])?;
    let kezdo = proba.cella_kozepe(6)?;
    huz(&mut proba, kezdo, UJ_ALBUM_CEL, |app| {
        assert!(uj_album_cel(app), "az üres albumlista nem lett újalbum-cél");
    });
    assert!(!uj_album_cel(&proba.app), "a kiemelés ejtés után megmaradt");
    uj_album_tagjai(&mut proba, &fajlok[0], 2)
}
#[test]
fn a_talcarol_az_ures_albumlistara_huzott_kep_uj_album_lesz_es_a_kiemeles_eltunik(
) -> Result<(), String> {
    let mut proba = Proba::uj(680)?;
    let (_tar, fajlok) = lemezes_mappa(&mut proba)?;
    proba.kep_kattintas(6, &[])?;
    bal(&mut proba, ELSO_BELYEG);
    huz(&mut proba, ELSO_BELYEG, UJ_ALBUM_CEL, |app| {
        assert!(uj_album_cel(app), "a tálcáról húzva nincs célkiemelés");
    });
    assert!(!uj_album_cel(&proba.app), "a kiemelés ejtés után megmaradt");
    uj_album_tagjai(&mut proba, &fajlok[0], 1)
}
#[test]
fn az_osszecsukott_csoport_es_a_kereses_alatt_nincs_uj_album_cel() -> Result<(), String> {
    let mut proba = Proba::uj(680)?;
    proba.kep_kattintas(0, &[])?;
    proba.app.global::<KeresoAllapot>().set_szoveg("a".into());
    // a mezőben maradt szöveg önmagában nem keresés: a súgó marad (#971)
    assert_eq!(proba.app.get_uj_album_magassag(), 40.0, "két sorba törik");
    proba
        .app
        .global::<KeresoAllapot>()
        .set_szoveges_kereses(true);
    assert_eq!(proba.app.get_uj_album_magassag(), 0.0, "keresés közben");
    proba
        .app
        .global::<KeresoAllapot>()
        .set_szoveges_kereses(false);
    proba.app.global::<KeresoAllapot>().set_szoveg("".into());
    assert_eq!(proba.app.get_uj_album_magassag(), 40.0, "két sorba törik");
    bal(&mut proba, (60.0, 75.0));
    assert!(
        proba.app.get_albumok_csukva(),
        "az Albumok csoport nem csukódott össze"
    );
    proba.kep_kattintas(0, &[])?;
    let kezdo = proba.cella_kozepe(0)?;
    huz(&mut proba, kezdo, UJ_ALBUM_CEL, |app| {
        assert!(
            !uj_album_cel(app),
            "az összecsukott albumcsoport még mindig célpont"
        );
    });
    Ok(())
}
/// A szűrőgomb nem szöveges keresés: az üres szakasz súgója látszik, és a
/// szakasz üres részére húzott kép új albumot hoz létre (#971).
#[test]
fn a_szurogomb_mellett_is_uj_album_lesz_a_szakasz_ures_reszere_huzott_kepbol() -> Result<(), String>
{
    let mut proba = Proba::uj(680)?;
    let (_tar, fajlok) = lemezes_mappa(&mut proba)?;
    proba.app.global::<KeresoAllapot>().set_csillag_aktiv(true);
    assert_eq!(
        proba.app.get_uj_album_magassag(),
        40.0,
        "a szűrőgomb mellett eltűnt a súgó"
    );
    proba.kep_kattintas(6, &[])?;
    let kezdo = proba.cella_kozepe(6)?;
    huz(&mut proba, kezdo, UJ_ALBUM_CEL, |app| {
        assert!(uj_album_cel(app), "a súgó nem lett újalbum-cél");
    });
    assert!(!uj_album_cel(&proba.app), "a kiemelés ejtés után megmaradt");
    uj_album_tagjai(&mut proba, &fajlok[0], 1)
}
#[test]
fn az_ures_albumlista_sugoja_szeles_hasabon_egysoros() -> Result<(), String> {
    let mut proba = Proba::uj(680)?;
    proba.app.set_oldalsav_szelesseg(400.0);
    lep(&mut proba);
    // 4 képpont fölötte, 6 alatta, közte egy 15 képpontos sor, ahogy a PicasaPy-ban
    assert_eq!(proba.app.get_uj_album_magassag(), 25.0);
    Ok(())
}
#[test]
fn a_felso_csillag_a_ctrllal_visszavont_fokuszkepre_hat() -> Result<(), String> {
    let mut proba = Proba::uj(680)?;
    let csillagos = |proba: &Proba, nev: &str| {
        let ut = PathBuf::from("album").join(nev);
        proba.kezelo.allapot.borrow().csillag_e(&ut)
    };
    // 0 és 1 kijelölt, majd az 1 visszavonva: a fókusz az 1-en marad
    proba.kep_kattintas(0, &[])?;
    proba.kep_kattintas(1, &[Key::Control])?;
    proba.kep_kattintas(1, &[Key::Control])?;
    assert_eq!(proba.kijelolt(), [0]);
    bal(&mut proba, CSILLAG_GOMB);
    assert!(csillagos(&proba, "1.jpg"), "a fókuszkép kap csillagot");
    assert!(!csillagos(&proba, "0.jpg"), "a kijelölt kép nem változik");
    assert!(proba.app.global::<KeptalcaAllapot>().get_csillagos());
    Ok(())
}
#[test]
fn a_felso_csillag_kijeloles_nelkul_is_a_fokuszkepre_hat() -> Result<(), String> {
    let mut proba = Proba::uj(680)?;
    proba.kep_kattintas(0, &[])?;
    proba.kep_kattintas(0, &[Key::Control])?;
    assert!(proba.kijelolt().is_empty());
    assert!(proba.app.global::<KeptalcaAllapot>().get_van_csillag_cel());
    bal(&mut proba, CSILLAG_GOMB);
    let ut = PathBuf::from("album").join("0.jpg");
    assert!(proba.kezelo.allapot.borrow().csillag_e(&ut));
    Ok(())
}
#[test]
fn az_infosav_a_mar_nem_latott_mappa_megtartott_kepet_is_szamolja() -> Result<(), String> {
    let mut proba = Proba::uj(680)?;
    proba.kep_kattintas(0, &[])?;
    bal(&mut proba, MEGTARTAS);
    proba.kijeloles_nelkul();
    lep(&mut proba);
    let elotte = info(&proba);
    assert!(elotte.starts_with("0.jpg"), "{elotte}");
    // a rács másik nézetre vált, a tálca képe már nincs a listájában
    let fotok = std::mem::take(&mut proba.kezelo.allapot.borrow_mut().fotok);
    crate::keptalca::felulet::adatok_frissultek(&proba.app);
    assert_eq!(info(&proba), elotte);
    proba.kezelo.allapot.borrow_mut().fotok = fotok;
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
#[test]
fn a_talca_uj_album_pontja_racskijeloles_nelkul_is_megnyitja_az_ablakot() -> Result<(), String> {
    let mut proba = Proba::uj(680)?;
    proba.kep_kattintas(0, &[])?;
    bal(&mut proba, MEGTARTAS);
    proba.kijeloles_nelkul();
    lep(&mut proba);
    bal(&mut proba, HOZZAADAS);
    tetelre(&mut proba, "trayAddToNewAlbumItem")?;
    var(&mut proba, "az új album ablaka", |proba| {
        proba.app.global::<AthelyezesAllapot>().get_lap() == AthelyezesLap::UjMappa
    })
}
#[test]
fn a_nezo_ala_takart_oldalsavra_ejtve_semmi_nem_tortenik() -> Result<(), String> {
    let mut proba = Proba::uj(680)?;
    proba.kep_kattintas(0, &[])?;
    let (_, mappa_pont) = mappasor(&proba, "album")?;
    assert!(cel_a_pontban(&proba.app, mappa_pont.0, mappa_pont.1).is_some());
    proba.app.invoke_kep_megnyitva(0);
    lep(&mut proba);
    assert!(proba.app.get_nezo_nyitva());
    for pont in [UJ_ALBUM_CEL, mappa_pont] {
        huz(&mut proba, ELSO_BELYEG, pont, |app| {
            assert!(!uj_album_cel(app), "a néző alatti albumlista célpont");
        });
        lep(&mut proba);
        let lap = proba.app.global::<AthelyezesAllapot>().get_lap();
        assert_eq!(lap, AthelyezesLap::Nincs, "{pont:?}");
    }
    assert!(cel_a_pontban(&proba.app, mappa_pont.0, mappa_pont.1).is_none());
    Ok(())
}
#[test]
fn az_infosav_az_atnevezett_de_mar_nem_listazott_kepet_is_szamolja() -> Result<(), String> {
    let mut proba = Proba::uj(680)?;
    proba.kep_kattintas(0, &[])?;
    bal(&mut proba, MEGTARTAS);
    proba.kijeloles_nelkul();
    lep(&mut proba);
    let elotte = info(&proba);
    let fotok = {
        let mut allapot = proba.kezelo.allapot.borrow_mut();
        allapot.mappat_atir(Path::new("album"), Path::new("uj"));
        std::mem::take(&mut allapot.fotok)
    };
    crate::keptalca::felulet::konyvtar_valtozott(&proba.app, &[], &[]);
    assert_eq!(talca_utak(), utak(&["uj/0.jpg"]));
    assert_eq!(info(&proba), elotte);
    proba.kezelo.allapot.borrow_mut().fotok = fotok;
    Ok(())
}
/// PicasaPy `trayMainBar`: a jobb gomb a forgatógombok fölött is a tálca menüjét nyitja.
#[test]
fn a_forgatogombokon_a_jobb_gomb_a_talca_menujet_nyitja() -> Result<(), String> {
    let mut proba = Proba::uj(680)?;
    proba.kep_kattintas(0, &[])?;
    for pont in [FORGATAS_BALRA_GOMB, FORGATAS_JOBBRA_GOMB] {
        jobb(&mut proba, pont);
        assert!(
            menutetelek(&proba)
                .iter()
                .any(|tetel| tetel.2 == "trayMenuRotateRight"),
            "{pont:?}: {:?}",
            menutetelek(&proba)
        );
        assert_eq!(proba.kijelolt(), [0], "a jobb gomb nem jelöl");
        proba.app.global::<MenuAllapot>().invoke_zarj();
        lep(&mut proba);
        assert!(!proba.app.global::<MenuAllapot>().get_helyi_nyitva());
    }
    Ok(())
}
/// Az ablak szélesítése után a tálca a frissen elférő képeket is mutatja, kattintás nélkül.
#[test]
fn ablakszelesites_utan_a_talca_tobb_kepet_mutat() -> Result<(), String> {
    const DB: usize = 200;
    let mut proba = Proba::uj(680)?;
    let fotok: Vec<Foto> = (0..DB)
        .map(|index| Foto {
            ut: PathBuf::from("szeles").join(format!("{index}.jpg")),
            meret: 1,
            mtime_ns: 0,
        })
        .collect();
    let _ = proba.kezelo.allapot.borrow_mut().hozzaad(
        Mappa {
            ut: PathBuf::from("szeles"),
            nev: "szeles".to_owned(),
            fotok,
        },
        DB,
    );
    proba.kezelo.modell.ujraepit();
    crate::keptalca::felulet::racs_kijeloles(&proba.app, &proba.kezelo.allapot, 6..6 + DB);
    let latszik = |proba: &Proba| {
        proba
            .app
            .global::<KeptalcaAllapot>()
            .get_kepek()
            .row_count()
    };
    // a doboz 700 képpont széles ablakban 13, 1000-esben 20 oszlopos, öt sorral
    proba.ablak.set_size(PhysicalSize::new(700, 680));
    lep(&mut proba);
    assert_eq!(latszik(&proba), 65, "keskeny ablakban");
    proba.ablak.set_size(PhysicalSize::new(1000, 680));
    lep(&mut proba);
    assert_eq!(latszik(&proba), 100, "szélesítés után");
    Ok(())
}
fn huzas_mozog(proba: &Proba, pont: (f32, f32)) {
    let position = LogicalPosition::new(pont.0, pont.1);
    proba
        .app
        .window()
        .dispatch_event(WindowEvent::PointerMoved { position });
}
/// A felengedés utáni eseményeket megvárja, a megszakított húzás nem ejthet (#967).
fn felengedes_utan_nem_ejt(proba: &mut Proba) {
    for _ in 0..50 {
        lep(proba);
        assert_ne!(
            proba.app.global::<AthelyezesAllapot>().get_lap(),
            AthelyezesLap::UjMappa,
            "a megszakított húzás új albumot nyitott"
        );
        std::thread::sleep(Duration::from_millis(20));
    }
}
/// Escape a célkiemelés fölött: kiemelés el, húzás nem indul újra, nem ejt (#967).
fn escape_megszakit(proba: &mut Proba) -> Result<(), String> {
    assert!(uj_album_cel(&proba.app), "húzás közben nincs célkiemelés");
    let talca_elotte = talca_utak();
    // a mappasor fölött valódi kiemelés áll, nem üres az állítás (#967)
    let (_, mappa_pont) = mappasor(proba, "album")?;
    huzas_mozog(proba, mappa_pont);
    assert!(
        proba.app.global::<AthelyezesAllapot>().get_cel_sor() >= 0,
        "nincs mappasor kiemelés"
    );
    proba.billentyu(Key::Escape);
    assert!(
        !uj_album_cel(&proba.app),
        "az Escape után megmaradt a kiemelés"
    );
    assert_eq!(
        proba.app.global::<AthelyezesAllapot>().get_cel_sor(),
        -1,
        "mappasor kiemelés maradt"
    );
    assert!(
        !proba.app.global::<AthelyezesAllapot>().get_huzas(),
        "az Escape után fut tovább a húzás"
    );
    huzas_mozog(proba, (UJ_ALBUM_CEL.0 + 4.0, UJ_ALBUM_CEL.1));
    assert!(!uj_album_cel(&proba.app), "a megszakított húzás újraindult");
    egeresemeny(&proba.app, UJ_ALBUM_CEL, PointerEventButton::Left, false);
    felengedes_utan_nem_ejt(proba);
    assert_eq!(talca_elotte.len(), 1, "húzás előtt a kép a tálcán áll");
    assert_eq!(talca_utak(), talca_elotte, "a megszakítás a tálcához nyúlt");
    Ok(())
}
fn escape_utan_uj_huzas(
    proba: &mut Proba,
    kezdo: (f32, f32),
    fajl: &std::path::Path,
) -> Result<(), String> {
    proba.menut_rajzol();
    egeresemeny(&proba.app, kezdo, PointerEventButton::Left, true);
    huzas_mozog(proba, (120.0, 400.0));
    huzas_mozog(proba, UJ_ALBUM_CEL);
    escape_megszakit(proba)?;
    proba.menut_rajzol();
    egeresemeny(&proba.app, kezdo, PointerEventButton::Left, true);
    huzas_mozog(proba, (120.0, 400.0));
    huzas_mozog(proba, UJ_ALBUM_CEL);
    assert!(uj_album_cel(&proba.app), "az új húzás nem indult el");
    egeresemeny(&proba.app, UJ_ALBUM_CEL, PointerEventButton::Left, false);
    uj_album_tagjai(proba, fajl, 1)
}
#[test]
fn az_escape_a_talcarol_huzast_a_cel_kiemelesevel_egyutt_szakitja_meg() -> Result<(), String> {
    let mut proba = Proba::uj(680)?;
    let (_tar, fajlok) = lemezes_mappa(&mut proba)?;
    proba.kep_kattintas(6, &[])?;
    bal(&mut proba, ELSO_BELYEG);
    escape_utan_uj_huzas(&mut proba, ELSO_BELYEG, &fajlok[0])?;
    // az új album megnyílik, ez törli a kijelölést, és a nem megtartott kép lekerül a tálcáról
    // (PicasaPy `Main.qml`, `openAlbum`: `clearSelection`)
    assert!(
        talca_utak().is_empty(),
        "az új album után is ott a kijelölt kép"
    );
    Ok(())
}
#[test]
fn az_escape_a_racsbol_huzast_is_megszakitja_es_az_uj_huzas_elindul() -> Result<(), String> {
    let mut proba = Proba::uj(680)?;
    let (_tar, fajlok) = lemezes_mappa(&mut proba)?;
    proba.kep_kattintas(6, &[])?;
    let kezdo = proba.cella_kozepe(6)?;
    escape_utan_uj_huzas(&mut proba, kezdo, &fajlok[0])
}

#[path = "infosav_feny_967_tesztek.rs"]
mod infosav_feny;
