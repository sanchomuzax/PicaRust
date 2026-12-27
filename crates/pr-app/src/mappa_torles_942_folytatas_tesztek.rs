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
fn a_helyi_es_fomenu_frissites_csak_a_cel_mappa_kepeit_olvassa_ujra() -> Eredmeny942 {
    let gyoker = keptar("942-celzott-frissites", &["2025-tel", "2026-nyar"])?;
    let gyorstar = TesztGyorstar::uj("942-celzott-frissites-adat")?;
    let kuka = TesztGyorstar::uj("942-celzott-frissites-kuka")?;
    let tel = gyoker.0.join("2025-tel");
    let al = tel.join("belso");
    std::fs::create_dir_all(&al).map_err(hibaszoveg)?;
    std::fs::copy(tel.join("kep.jpg"), al.join("kep.jpg")).map_err(hibaszoveg)?;
    let mut proba = Proba::indit(&gyoker.0, &gyorstar.0, &kuka.0, 3)?;
    proba.var("a három induló mappa", |p| p.lathato() == 3)?;
    proba.valaszd_a_mappat("2025-tel")?;

    let gyokeri = belyeg_utja(&gyorstar.0, &tel.join("kep.jpg"))?;
    let belso = belyeg_utja(&gyorstar.0, &al.join("kep.jpg"))?;
    let masik = belyeg_utja(&gyorstar.0, &gyoker.0.join("2026-nyar").join("kep.jpg"))?;
    proba.var("a három bélyeg elkészült", |_| {
        gyokeri.is_file() && belso.is_file() && masik.is_file()
    })?;
    proba.kezelo.figyelo_olvasas.figyelo_leallit();
    std::fs::write(&gyokeri, b"hibas").map_err(hibaszoveg)?;
    std::fs::write(&belso, b"almappa-szemet").map_err(hibaszoveg)?;
    proba.helyi_menubol("2025-tel", "folderMenuRefreshThumbnails")?;
    proba.var(
        "a helyi frissítés újrakészítette a célmappa bélyegét",
        |_| std::fs::read(&gyokeri).is_ok_and(|adat| image::load_from_memory(&adat).is_ok()),
    )?;
    assert!(
        std::fs::read(&belso).is_ok_and(|adat| adat == b"almappa-szemet"),
        "a helyi frissítés nem törölte az almappa bélyegét"
    );

    std::fs::write(&gyokeri, b"hibas").map_err(hibaszoveg)?;
    std::fs::write(&masik, b"masik-szemet").map_err(hibaszoveg)?;
    proba.fomenubol("refresh-thumbnails")?;
    proba.var("a főmenü a megnyitott mappa bélyegét frissíti", |_| {
        std::fs::read(&gyokeri).is_ok_and(|adat| image::load_from_memory(&adat).is_ok())
    })?;
    assert!(
        std::fs::read(&belso).is_ok_and(|adat| adat == b"almappa-szemet"),
        "a főmenü frissítése nem nyúlt az almappa bélyegéhez"
    );
    assert_eq!(std::fs::read(&masik).map_err(hibaszoveg)?, b"masik-szemet");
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
fn az_eltavolitas_kerdesen_a_szokoz_nem_erosit_meg() -> Eredmeny942 {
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
        "a szóköz a PicasaPy szerint bezárja a kérdést"
    );
    assert_eq!(proba.mappak(), ["2025-tel", "2026-nyar"]);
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
    let mut proba = Proba::indit(&gyoker.0, &gyorstar.0, &kuka.0, 2)?;
    let marad = mappa.join("marad.jpg");
    RgbImage::from_pixel(8, 8, Rgb([33, 44, 55]))
        .save(&marad)
        .map_err(hibaszoveg)?;
    proba.var("a három induló kép", |p| p.lathato() == 3)?;
    // a figyelő magától is észrevenné: az újraolvasást a hibaágnak kell indítania
    proba.kezelo.figyelo_olvasas.figyelo_leallit();
    std::fs::remove_file(&kep).map_err(hibaszoveg)?;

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
    std::fs::rename(gyoker.0.join("2025-tel"), &felreteve).map_err(hibaszoveg)?;
    proba.billentyu(Key::Tab);
    proba.billentyu(Key::Return);
    proba.var("az eltűnt mappa üzenete", |p| {
        p.hiba().contains("már nem található")
    })?;
    assert!(felreteve.join("kep.jpg").is_file());
    Ok(())
}
