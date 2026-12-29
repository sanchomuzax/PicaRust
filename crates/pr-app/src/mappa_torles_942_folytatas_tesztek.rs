//! A #942 későbbi átvételi leleteinek próbái.

use std::path::Path;

use super::*;

fn belyeg_utja(gyorstar: &Path, kep: &Path) -> Result<std::path::PathBuf, String> {
    let adat = std::fs::metadata(kep).map_err(hibaszoveg)?;
    let foto = crate::munkasok::Foto {
        ut: kep.to_path_buf(),
        meret: adat.len(),
        mtime_ns: pr_scan::modositasi_ido_ns(&adat),
    };
    Ok(crate::belyeg_szerkesztes::gyorstar_ut(
        &foto,
        gyorstar,
        &crate::belyeg_szerkesztes::Szerkesztesek::uj().olvas(kep),
    ))
}

#[test]
fn a_helyi_frissites_a_cel_mappat_a_fomenu_a_teljes_konyvtarat_olvassa_ujra() -> Eredmeny942 {
    let gyoker = keptar("942-celzott-frissites", &["2025-tel", "2026-nyar"])?;
    let gyorstar = TesztGyorstar::uj("942-celzott-frissites-adat")?;
    let kuka = TesztGyorstar::uj("942-celzott-frissites-kuka")?;
    let tel = gyoker.0.join("2025-tel");
    let mut proba = Proba::indit(&gyoker.0, &gyorstar.0, &kuka.0, 2)?;
    proba.var("a két induló mappa", |p| p.lathato() == 2)?;
    proba.valaszd_a_mappat("2025-tel")?;
    // a figyelő változásjelzése nem ér célba, így csak a menü frissítése olvashat újra; a
    // bélyegképszálak eredménye, amely ugyanezen a csatornán jön, továbbjut
    let (uj_ki, uj_be) = std::sync::mpsc::channel();
    let regi_be = std::mem::replace(&mut proba.kezelo.be, uj_be);
    proba.kezelo.eredmeny_ki = uj_ki.clone();
    std::thread::spawn(move || {
        for eredmeny in regi_be {
            let figyeloe = matches!(eredmeny, crate::munkasok::Eredmeny::Valtozasok { .. });
            if !figyeloe && uj_ki.send(eredmeny).is_err() {
                break;
            }
        }
    });

    let gyokeri = belyeg_utja(&gyorstar.0, &tel.join("kep.jpg"))?;
    let masik = belyeg_utja(&gyorstar.0, &gyoker.0.join("2026-nyar").join("kep.jpg"))?;
    proba.var("a két bélyeg elkészült", |_| {
        gyokeri.is_file() && masik.is_file()
    })?;
    let al = tel.join("belso");
    std::fs::create_dir_all(&al).map_err(hibaszoveg)?;
    let belso_kep = al.join("kep.jpg");
    std::fs::copy(tel.join("kep.jpg"), &belso_kep).map_err(hibaszoveg)?;
    let belso = belyeg_utja(&gyorstar.0, &belso_kep)?;
    std::fs::write(&belso, b"almappa-szemet").map_err(hibaszoveg)?;
    std::fs::write(&gyokeri, b"hibas").map_err(hibaszoveg)?;
    proba.helyi_menubol("2025-tel", "folderMenuRefreshThumbnails")?;
    proba.var(
        "a helyi frissítés újrakészítette a célmappa bélyegét",
        |_| std::fs::read(&gyokeri).is_ok_and(|adat| image::load_from_memory(&adat).is_ok()),
    )?;
    assert!(
        std::fs::read(&belso).is_ok_and(|adat| adat == b"almappa-szemet"),
        "a helyi frissítés nem törölte az almappa bélyegét"
    );
    assert!(
        !proba.foto_utak().contains(&belso_kep),
        "a helyi menü nem olvassa újra az almappát"
    );

    let uj_mappa = gyoker.0.join("2027-osz");
    std::fs::create_dir(&uj_mappa).map_err(hibaszoveg)?;
    let uj = uj_mappa.join("uj.jpg");
    std::fs::copy(tel.join("kep.jpg"), &uj).map_err(hibaszoveg)?;
    std::fs::write(&gyokeri, b"hibas").map_err(hibaszoveg)?;
    std::fs::write(&masik, b"masik-szemet").map_err(hibaszoveg)?;
    proba.fomenubol("refresh-thumbnails")?;
    proba.var("a főmenü az új mappát is beolvassa", |p| {
        p.foto_utak().contains(&belso_kep)
            && p.foto_utak().contains(&uj)
            && std::fs::read(&gyokeri).is_ok_and(|adat| image::load_from_memory(&adat).is_ok())
    })?;
    assert_eq!(std::fs::read(&masik).map_err(hibaszoveg)?, b"masik-szemet");
    Ok(())
}

#[test]
fn a_nyitott_mappa_nelkul_a_fomenubeli_frissites_a_teljes_konyvtarat_olvassa_ujra() -> Eredmeny942 {
    let gyoker = keptar("942-frissites-esemeny", &["2025-tel"])?;
    let gyorstar = TesztGyorstar::uj("942-frissites-esemeny-adat")?;
    let kuka = TesztGyorstar::uj("942-frissites-esemeny-kuka")?;
    let mut proba = Proba::indit(&gyoker.0, &gyorstar.0, &kuka.0, 1)?;
    while proba.kezelo.teszt_feluleti_esemeny().is_some() {}

    proba
        .kezelo
        .oldalsav_kezelo
        .borrow_mut()
        .modell
        .aktivat_elenged();
    proba.kezelo.mappa_esemeny(
        &proba.app,
        crate::mappa_muveletek::MappaEsemeny::TeljesFrissites,
    );

    assert!(matches!(
        proba.kezelo.teszt_feluleti_esemeny(),
        Some(crate::felulet::racs_felulet::FeluletiEsemeny::PicasaMappakUjratoltese(ut))
            if ut == gyorstar.0
    ));
    Ok(())
}

#[test]
fn mappa_l6_aktiv_mappa_mellett_is_uzenet_jon_ha_nincs_adatmappa() -> Eredmeny942 {
    let gyoker = keptar("942-frissites-adatmappa-nelkul", &["2025-tel"])?;
    let gyorstar = TesztGyorstar::uj("942-frissites-adatmappa-adat")?;
    let kuka = TesztGyorstar::uj("942-frissites-adatmappa-kuka")?;
    let mut proba = Proba::indit(&gyoker.0, &gyorstar.0, &kuka.0, 1)?;
    proba.valaszd_a_mappat("2025-tel")?;
    proba.kezelo.gyorstar = None;

    proba.kezelo.mappa_esemeny(
        &proba.app,
        crate::mappa_muveletek::MappaEsemeny::TeljesFrissites,
    );

    assert!(proba.hiba().contains("nincs adatmappa"));
    Ok(())
}

#[test]
fn parancssori_mappabol_inditott_importalt_kulso_mappa_a_fomenu_frissiteseben_megmarad(
) -> Eredmeny942 {
    let gyoker = keptar("942-import-parancssor", &["2025-tel"])?;
    let kulso = keptar("942-import-kulso", &["import"])?;
    let gyorstar = TesztGyorstar::uj("942-import-parancssor-adat")?;
    let kuka = TesztGyorstar::uj("942-import-parancssor-kuka")?;
    let mut proba = Proba::indit_modban(&gyoker.0, &gyorstar.0, &kuka.0, 1, true)?;
    proba.var("a parancssori mappa képe", |p| p.lathato() == 1)?;
    proba.kezelo.figyelo_olvasas.figyelo_leallit();

    let importalt = kulso.0.join("import");
    let kep = importalt.join("kep.jpg");
    proba
        .kezelo
        .felulet_ki
        .send(
            crate::felulet::racs_felulet::FeluletiEsemeny::ImportUtaniUjratoltes(
                gyorstar.0.clone(),
                vec![importalt.clone()],
            ),
        )
        .map_err(hibaszoveg)?;
    proba.var("a külső import bekerül a képtárba", |p| {
        p.foto_utak().contains(&kep)
    })?;

    let uj = importalt.join("uj.jpg");
    std::fs::copy(&kep, &uj).map_err(hibaszoveg)?;
    assert!(!proba.foto_utak().contains(&uj));
    proba.valaszd_a_mappat("2025-tel")?;
    proba.fomenubol("refresh-thumbnails")?;
    proba.var(
        "a külső import a teljes frissítés után is megmarad",
        |p| p.foto_utak().contains(&uj),
    )?;
    Ok(())
}

#[test]
fn torles_es_eltavolitas_utan_az_aktiv_mappa_utja_megmarad() -> Eredmeny942 {
    let gyoker = keptar("942-aktiv-megmarad", &["2025-tel", "2026-nyar"])?;
    let gyorstar = TesztGyorstar::uj("942-aktiv-megmarad-adat")?;
    let kuka = TesztGyorstar::uj("942-aktiv-megmarad-kuka")?;
    let mut proba = Proba::indit(&gyoker.0, &gyorstar.0, &kuka.0, 2)?;

    let eltavolitott = gyoker.0.join("2025-tel");
    proba.valaszd_a_mappat("2025-tel")?;
    proba.fomenubol("menuFolderRemoveFromPicasa")?;
    proba.billentyu(Key::Return);
    proba.var("az első mappa eltávolítása", |p| {
        p.mappak() == ["2026-nyar"]
    })?;
    assert_eq!(
        proba.kezelo.oldalsav_kezelo.borrow().modell.aktiv_ut(),
        eltavolitott.to_str(),
        "az eltávolított mappa marad aktív"
    );

    let torolt = gyoker.0.join("2026-nyar");
    proba.valaszd_a_mappat("2026-nyar")?;
    proba.fomenubol("menuFolderDelete")?;
    proba.billentyu(Key::Tab);
    proba.billentyu(Key::Return);
    proba.var("a második mappa törlése", |p| p.mappak().is_empty())?;
    assert_eq!(
        proba.kezelo.oldalsav_kezelo.borrow().modell.aktiv_ut(),
        torolt.to_str(),
        "a Lomtárba tett mappa marad aktív"
    );
    Ok(())
}

#[test]
fn az_eltavolitas_kerdesen_a_szokoz_elfogadja_a_megerositest() -> Eredmeny942 {
    let gyoker = keptar("942-eltavolitas-szokoz", &["2025-tel", "2026-nyar"])?;
    let gyorstar = TesztGyorstar::uj("942-eltavolitas-szokoz-adat")?;
    let kuka = TesztGyorstar::uj("942-eltavolitas-szokoz-kuka")?;
    let mappa = gyoker.0.join("2025-tel");
    let mut proba = Proba::indit(&gyoker.0, &gyorstar.0, &kuka.0, 2)?;
    proba.valaszd_a_mappat("2025-tel")?;

    proba.fomenubol("menuFolderRemoveFromPicasa")?;
    proba.billentyu(" ");

    assert_eq!(
        proba.parbeszed(),
        MappaParbeszedFajta::Nincs,
        "a fókuszban álló Igen gombot a szóköz aktiválja"
    );
    proba.var("a szóköz megerősítette az eltávolítást", |p| {
        !p.mappak().contains(&"2025-tel".to_owned())
    })?;
    assert!(mappa.join("kep.jpg").is_file(), "a mappa a lemezen marad");
    Ok(())
}

#[test]
fn mappa_torles_942_reszleges_hiba_utan_a_megmaradt_mappa_ujraolvasodik() -> Eredmeny942 {
    let gyoker = keptar("942-reszleges", &["2025-tel", "2026-nyar"])?;
    let gyorstar = TesztGyorstar::uj("942-reszleges-adat")?;
    let kuka = TesztGyorstar::uj("942-reszleges-kuka")?;
    let mappa = gyoker.0.join("2025-tel");
    let kep = mappa.join("kep.jpg");
    let almappa = mappa.join("belso");
    let al_kep = almappa.join("al.jpg");
    std::fs::create_dir(&almappa).map_err(hibaszoveg)?;
    std::fs::copy(&kep, &al_kep).map_err(hibaszoveg)?;
    let mut proba = Proba::indit(&gyoker.0, &gyorstar.0, &kuka.0, 3)?;
    let marad = mappa.join("marad.jpg");
    RgbImage::from_pixel(8, 8, Rgb([33, 44, 55]))
        .save(&marad)
        .map_err(hibaszoveg)?;
    proba.var("a három induló kép", |p| p.lathato() == 3)?;
    // a figyelő magától is észrevenné: az újraolvasást a hibaágnak kell indítania
    proba.kezelo.figyelo_olvasas.figyelo_leallit();
    std::fs::remove_file(&kep).map_err(hibaszoveg)?;
    std::fs::remove_file(&al_kep).map_err(hibaszoveg)?;

    proba.kezelo.mappa_esemeny(
        &proba.app,
        crate::mappa_muveletek::MappaEsemeny::Torolve(
            mappa.clone(),
            Err(crate::mappa_muveletek::TorlesiHiba::uj(
                &mappa,
                "A program a mappában lévő képeket törölte, de magát a mappát nem, mert más fájlok és/vagy mappák is vannak benne.".to_owned(),
            )),
        ),
    );

    proba.var("a megmaradt mappát újraolvasta", |p| {
        p.mappak().contains(&"2025-tel".to_owned())
            && p.foto_utak().contains(&marad)
            && !p.foto_utak().contains(&kep)
            && !p.foto_utak().contains(&al_kep)
    })?;
    assert!(mappa.is_dir());
    assert!(proba
        .hiba()
        .contains("A program a mappában lévő képeket törölte"));
    Ok(())
}

#[test]
fn mappa_torles_942_sikertelen_torlesnel_hibauzenet_jon_es_minden_fajl_marad() -> Eredmeny942 {
    let gyoker = keptar("942-hiba", &["2025-tel", "2026-nyar"])?;
    let gyorstar = TesztGyorstar::uj("942-hiba-adat")?;
    let akadaly = TesztGyorstar::uj("942-hiba-kuka")?;
    // a kuka útjában egy fájl áll, a Lomtár nem hozható létre
    std::fs::write(akadaly.0.join("fajl.txt"), b"akadaly").map_err(hibaszoveg)?;
    let kuka = akadaly.0.join("fajl.txt").join("kuka");
    let elotte = lenyomat(&gyoker.0)?;
    let mut proba = Proba::indit(&gyoker.0, &gyorstar.0, &kuka, 2)?;
    proba.valaszd_a_mappat("2025-tel")?;
    proba.fomenubol("menuFolderDelete")?;
    proba.billentyu(Key::Tab);
    proba.billentyu(Key::Return);
    proba.var("a hibaüzenet", |p| !p.hiba().is_empty())?;
    assert_eq!(lenyomat(&gyoker.0)?, elotte);
    assert_eq!(proba.mappak(), ["2025-tel", "2026-nyar"]);

    // a kérdés közben eltűnt mappa: üzenet, más nem változik
    proba.app.global::<TarsitasAllapot>().set_hiba("".into());
    proba.fomenubol("menuFolderDelete")?;
    let felreteve = akadaly.0.join("felreteve");
    // Windowson a képet épp olvasó háttérszál rövid ideig fogja a mappát
    proba.var("a mappa félretehető", |_| {
        std::fs::rename(gyoker.0.join("2025-tel"), &felreteve).is_ok()
    })?;
    proba.billentyu(Key::Tab);
    proba.billentyu(Key::Return);
    proba.var("az eltűnt mappa üzenete", |p| {
        p.hiba().contains("már nem található")
    })?;
    assert!(felreteve.join("kep.jpg").is_file());
    Ok(())
}

/// A mappafigyelő a törlés válasza előtt is jelezheti az eltűnést: a mappa ekkor is aktív marad.
/// A meghiúsult törlés után a külső eltűnés viszont elengedi.
#[test]
fn a_figyelo_korabbi_jelzese_sem_engedi_el_a_torolt_aktiv_mappat_942() -> Eredmeny942 {
    let gyoker = keptar("942-figyelo-elobb", &["2025-tel", "2026-nyar"])?;
    let gyorstar = TesztGyorstar::uj("942-figyelo-elobb-adat")?;
    let kuka = TesztGyorstar::uj("942-figyelo-elobb-kuka")?;
    let mut proba = Proba::indit(&gyoker.0, &gyorstar.0, &kuka.0, 2)?;
    proba.valaszd_a_mappat("2026-nyar")?;
    let aktiv = gyoker.0.join("2026-nyar");
    let regi = proba.kezelo.teljes_konyvtar();
    let uj: Vec<_> = regi
        .iter()
        .filter(|mappa| mappa.ut != aktiv)
        .cloned()
        .collect();
    let valtozasok = pr_scan::Valtozasok {
        megszunt_mappak: vec![aktiv.clone()],
        ..Default::default()
    };
    let mut oldalsav = proba.kezelo.oldalsav_kezelo.borrow_mut();
    oldalsav.sajat_torles_indul(&aktiv);
    oldalsav.aktiv_a_valtozas_utan(&valtozasok, &regi, &uj);
    assert_eq!(oldalsav.modell.aktiv_ut(), aktiv.to_str());

    oldalsav.sajat_torles_vege(&aktiv);
    oldalsav.aktiv_a_valtozas_utan(&valtozasok, &regi, &uj);
    assert_eq!(oldalsav.modell.aktiv_ut(), None);
    Ok(())
}

/// A figyelő a sikeres törlés válasza után is jelezheti ugyanazt az eltűnést: a menüből törölt
/// mappa ekkor is aktív marad. Ha közben visszakerült a képtárba, az eltűnése már külső (#1105).
#[test]
fn a_figyelo_kesoi_jelzese_sem_engedi_el_a_torolt_aktiv_mappat_1105() -> Eredmeny942 {
    let gyoker = keptar("1105-figyelo-kesobb", &["2025-tel", "2026-nyar"])?;
    let gyorstar = TesztGyorstar::uj("1105-figyelo-kesobb-adat")?;
    let kuka = TesztGyorstar::uj("1105-figyelo-kesobb-kuka")?;
    let mut proba = Proba::indit(&gyoker.0, &gyorstar.0, &kuka.0, 2)?;
    proba.kezelo.figyelo_olvasas.figyelo_leallit();
    let torolt = gyoker.0.join("2026-nyar");
    let teljes = proba.kezelo.teljes_konyvtar();
    proba.valaszd_a_mappat("2026-nyar")?;
    proba.fomenubol("menuFolderDelete")?;
    proba.billentyu(Key::Tab);
    proba.billentyu(Key::Return);
    proba.var("a mappa törlése", |p| p.mappak() == ["2025-tel"])?;

    // a leállított figyelő helyett a próba küldi a késői jelzést, többször is
    let nelkule = proba.kezelo.teljes_konyvtar();
    let valtozasok = pr_scan::Valtozasok {
        megszunt_mappak: vec![torolt.clone()],
        ..Default::default()
    };
    for _ in 0..2 {
        proba
            .kezelo
            .konyvtarat_cserel(&proba.app, &valtozasok, nelkule.clone(), None);
        let oldalsav = proba.kezelo.oldalsav_kezelo.borrow();
        assert_eq!(oldalsav.modell.aktiv_ut(), torolt.to_str());
    }

    // ugyanott új mappa keletkezik, és azt más program törli
    let vissza = pr_scan::Valtozasok {
        uj_mappak: vec![torolt.clone()],
        ..Default::default()
    };
    proba
        .kezelo
        .konyvtarat_cserel(&proba.app, &vissza, teljes, None);
    proba
        .kezelo
        .konyvtarat_cserel(&proba.app, &valtozasok, nelkule, None);
    let oldalsav = proba.kezelo.oldalsav_kezelo.borrow();
    assert_eq!(oldalsav.modell.aktiv_ut(), None);
    Ok(())
}

/// A sikeres saját törlés jelzője nem marad fenn: ugyanazon az úton új mappa keletkezik, és
/// annak külső eltűnése az aktív kijelölést elengedi (#1105).
#[test]
fn a_sikeres_sajat_torles_utan_az_uj_mappa_kulso_eltunese_elenged_1105() {
    let gyoker = match keptar("1105-torles", &["2025-tel", "2026-nyar"]) {
        Ok(gyoker) => gyoker,
        Err(hiba) => {
            assert!(hiba.is_empty(), "a képtár nem készült el: {hiba}");
            return;
        }
    };
    let gyorstar = match TesztGyorstar::uj("1105-torles-adat") {
        Ok(gyorstar) => gyorstar,
        Err(hiba) => {
            assert!(hiba.is_empty(), "az adatmappa nem készült el: {hiba}");
            return;
        }
    };
    let kuka = match TesztGyorstar::uj("1105-torles-kuka") {
        Ok(kuka) => kuka,
        Err(hiba) => {
            assert!(hiba.is_empty(), "a Lomtár nem készült el: {hiba}");
            return;
        }
    };
    let mut proba = match Proba::indit(&gyoker.0, &gyorstar.0, &kuka.0, 2) {
        Ok(proba) => proba,
        Err(hiba) => {
            assert!(hiba.is_empty(), "a program nem indult el: {hiba}");
            return;
        }
    };
    assert!(proba.var("a két kép", |p| p.lathato() == 2).is_ok());
    assert!(proba.valaszd_a_mappat("2025-tel").is_ok());
    assert!(
        proba
            .helyi_menubol("2025-tel", "folderMenuDeleteFolder")
            .is_ok(),
        "a helyi menü törlése kattintható"
    );
    let gomb = match proba.zold_gomb() {
        Ok(gomb) => gomb,
        Err(hiba) => {
            assert!(hiba.is_empty(), "a megerősítő gomb nem található: {hiba}");
            return;
        }
    };
    proba.kattint(gomb, PointerEventButton::Left);
    assert!(
        proba
            .var("a törölt mappa lekerül", |p| p.mappak() == ["2026-nyar"])
            .is_ok(),
        "a saját törlés a valódi törlő szálon végbemegy"
    );
    let cel = gyoker.0.join("2025-tel");
    assert!(std::fs::create_dir(&cel).is_ok(), "az új mappa létrejön");
    assert!(
        std::fs::copy(
            gyoker.0.join("2026-nyar").join("kep.jpg"),
            cel.join("kep.jpg")
        )
        .is_ok(),
        "az új mappa képet kap"
    );
    assert!(
        proba
            .var("az új mappa megjelenik", |p| {
                p.mappak() == ["2025-tel", "2026-nyar"]
            })
            .is_ok(),
        "az ugyanazon az úton keletkezett mappa a listára kerül"
    );
    assert!(proba.valaszd_a_mappat("2025-tel").is_ok());
    assert!(
        std::fs::remove_dir_all(&cel).is_ok(),
        "a mappa kívülről eltűnik"
    );
    assert!(
        proba
            .var("az aktív kijelölés elenged", |p| {
                p.kezelo
                    .oldalsav_kezelo
                    .borrow()
                    .modell
                    .aktiv_ut()
                    .is_none()
            })
            .is_ok(),
        "a külső eltűnés után az aktív kijelölés nem ragad be"
    );
}
