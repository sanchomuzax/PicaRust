//! A Mappa felosztása itt és a helyi Mentés (#1000): eltűnő kérések, engedély, képmérés.

use super::*;

/// A felosztás próbáinak közös indulása: felvételi nap a b és c képen, nyitott mappa.
fn felosztas_kezdese(k: &mut Kepernyo) -> Eredmeny {
    let forras = k.forras.clone();
    let adat = pr_index::AllapotAdat {
        felveteli_ido: Some("2024-05-10T12:00:05".to_owned()),
        ..pr_index::AllapotAdat::default()
    };
    k.proba
        .kezelo
        .allapot
        .borrow_mut()
        .felirat_adatok_beallit(std::collections::HashMap::from([
            (forras.join("b.jpg").into_os_string(), adat.clone()),
            (forras.join("c.jpg").into_os_string(), adat),
        ]));
    let (_, x, y) = k.mappasor(&forras)?;
    k.kattint((x, y), &[]);
    Ok(())
}

#[test]
fn a_foglalt_celvalaszto_miatt_eldobott_felosztas_tartomanya_nem_marad_bent() -> Eredmeny {
    let mut k = menus_kepernyo("uj-felosztas-eldobott")?;
    let forras = k.forras.clone();
    felosztas_kezdese(&mut k)?;
    // a célválasztó foglalt: a felosztás kérése eldobódik (#1000)
    k.proba.kezelo.athelyezes.szakasz = Szakasz::MappaAthelyezes;
    let pont = k.cella(&forras.join("b.jpg"))?;
    k.jobb_kattintas(pont);
    k.menupontra_kattint("contextMenuSplitFolder")?;
    assert_eq!(
        k.lap(),
        AthelyezesLap::Nincs,
        "foglalt választónál ablak nyílt"
    );
    k.proba.kezelo.athelyezes.szakasz = Szakasz::Nyugalom;
    // a következő felosztás a saját tartományát jelöli ki: csak a c képet
    let pont = k.cella(&forras.join("c.jpg"))?;
    k.jobb_kattintas(pont);
    k.menupontra_kattint("contextMenuSplitFolder")?;
    assert_eq!(k.lap(), AthelyezesLap::UjMappa);
    assert_eq!(
        k.proba.kezelo.kijeloles.kijelolt().len(),
        1,
        "a régi tartomány jelölt ki"
    );
    k.valaszol(UJ_MEGSE_GOMB);
    Ok(())
}

#[test]
fn a_sorban_elmarado_felosztas_tartomanya_nem_marad_bent() -> Eredmeny {
    let mut k = menus_kepernyo("uj-felosztas-sorban")?;
    let forras = k.forras.clone();
    felosztas_kezdese(&mut k)?;
    // a felosztás kérése sorba áll a mappa áthelyezése mögé (#1000)
    k.proba.kezelo.athelyezes.szakasz = Szakasz::MappaAthelyezes;
    k.proba
        .kezelo
        .athelyezes
        .mappa_mozgat
        .store(true, std::sync::atomic::Ordering::SeqCst);
    let pont = k.cella(&forras.join("b.jpg"))?;
    k.jobb_kattintas(pont);
    k.menupontra_kattint("contextMenuSplitFolder")?;
    assert_eq!(k.lap(), AthelyezesLap::Nincs);
    assert_eq!(
        k.proba.kezelo.athelyezes.varakozo.len(),
        1,
        "nem állt sorba"
    );
    // a képek közben eltűnnek a képtárból: a sorban álló kérés elmarad
    fs::remove_file(forras.join("b.jpg")).map_err(|hiba| hiba.to_string())?;
    fs::remove_file(forras.join("c.jpg")).map_err(|hiba| hiba.to_string())?;
    let b_ut = forras.join("b.jpg");
    k.var("a b kép eltűnt a rácsról", |k| {
        !k.proba
            .kezelo
            .allapot
            .borrow()
            .fotok
            .iter()
            .any(|foto| foto.ut == b_ut)
    })?;
    k.proba.kezelo.athelyezes.szakasz = Szakasz::Nyugalom;
    k.proba
        .kezelo
        .athelyezes
        .mappa_mozgat
        .store(false, std::sync::atomic::Ordering::SeqCst);
    k.var("a sorban álló kérés elmaradt", |k| {
        k.proba.kezelo.athelyezes.varakozo.is_empty()
    })?;
    assert_eq!(
        k.lap(),
        AthelyezesLap::Nincs,
        "elmaradt kérésre ablak nyílt"
    );
    // a képek visszakerülnek: a következő felosztás csak a c képet jelöli ki
    ir(&forras.join("b.jpg"), b"ketto")?;
    ir(&forras.join("c.jpg"), b"harom")?;
    let c_ut = forras.join("c.jpg");
    k.var("a c kép újra a rácson", |k| {
        k.proba
            .kezelo
            .allapot
            .borrow()
            .fotok
            .iter()
            .any(|foto| foto.ut == c_ut)
    })?;
    k.utemek(3);
    let pont = k.cella(&forras.join("c.jpg"))?;
    k.jobb_kattintas(pont);
    k.menupontra_kattint("contextMenuSplitFolder")?;
    assert_eq!(k.lap(), AthelyezesLap::UjMappa);
    assert_eq!(
        k.proba.kezelo.kijeloles.kijelolt().len(),
        1,
        "a régi tartomány jelölt ki"
    );
    k.valaszol(UJ_MEGSE_GOMB);
    Ok(())
}

#[test]
fn sorban_allo_felosztas_kijelolese_a_rogzitett_utake() -> Eredmeny {
    let mut k = menus_kepernyo("uj-felosztas-utak")?;
    let forras = k.forras.clone();
    felosztas_kezdese(&mut k)?;
    k.proba.kezelo.athelyezes.szakasz = Szakasz::MappaAthelyezes;
    k.proba
        .kezelo
        .athelyezes
        .mappa_mozgat
        .store(true, std::sync::atomic::Ordering::SeqCst);
    let pont = k.cella(&forras.join("b.jpg"))?;
    k.jobb_kattintas(pont);
    k.menupontra_kattint("contextMenuSplitFolder")?;
    assert_eq!(k.proba.kezelo.athelyezes.varakozo.len(), 1);
    // a vágópont előtti kép eltűnik, amíg a kérés sorban áll (#1000)
    fs::remove_file(forras.join("a 1.jpg")).map_err(|hiba| hiba.to_string())?;
    let a_ut = forras.join("a 1.jpg");
    k.var("az a kép eltűnt a rácsról", |k| {
        !k.proba
            .kezelo
            .allapot
            .borrow()
            .fotok
            .iter()
            .any(|foto| foto.ut == a_ut)
    })?;
    k.proba.kezelo.athelyezes.szakasz = Szakasz::Nyugalom;
    k.proba
        .kezelo
        .athelyezes
        .mappa_mozgat
        .store(false, std::sync::atomic::Ordering::SeqCst);
    k.var("a felosztás ablaka megnyílt", |k| {
        k.lap() == AthelyezesLap::UjMappa
    })?;
    let kijelolt: Vec<PathBuf> = {
        let allapot = k.proba.kezelo.allapot.borrow();
        k.proba
            .kezelo
            .kijeloles
            .kijelolt()
            .iter()
            .filter_map(|id| allapot.fotok.get(*id).map(|foto| foto.ut.clone()))
            .collect()
    };
    assert_eq!(
        kijelolt,
        [forras.join("b.jpg"), forras.join("c.jpg")],
        "a kijelölés nem a rögzített utak szerinti"
    );
    k.valaszol(UJ_MEGSE_GOMB);
    Ok(())
}

#[test]
fn a_helyi_mentes_engedelye_a_jobb_kattintott_keptol_fugg() -> Eredmeny {
    let mut k = menus_kepernyo("uj-helyi-mentes")?;
    let forras = k.forras.clone();
    // a mentés valódi képet dekódol, a próbapad képe csak egy jelölő
    image::RgbImage::from_pixel(64, 48, image::Rgb([200, 120, 60]))
        .save_with_format(forras.join("c.jpg"), image::ImageFormat::Jpeg)
        .map_err(|hiba| hiba.to_string())?;
    // csak a c képen van el nem mentett szerkesztés
    ir(
        &forras.join(".picasa.ini"),
        b"[c.jpg]\r\nfilters=sepia=1;\r\n",
    )?;
    k.utemek(3);
    let c = k.cella(&forras.join("c.jpg"))?;
    k.kattint(c, &[]);
    k.var("a Fájl menü Mentés pontja él", |k| {
        crate::menusor_felulet::elerheto(&k.proba.app, "menuFileSave")
    })?;
    // a kijelölésbe a szerkesztetlen b is bekerül; a szerkesztett c-n a helyi Mentés él
    let b = k.cella(&forras.join("b.jpg"))?;
    k.kattint(b, &[Key::Control]);
    let c = k.cella(&forras.join("c.jpg"))?;
    k.jobb_kattintas(c);
    let elerheto = |k: &Kepernyo| crate::menusor_felulet::elerheto(&k.proba.app, "contextMenuSave");
    k.var("a helyi Mentés él a szerkesztett képen", elerheto)?;
    // cél váltása a szerkesztetlen b-re: a sor a jobb kattintáskor azonnal szürke,
    // előzetes ütem nélkül is, nem az előző kép állapota (#1000)
    k.billentyu(Key::Escape);
    let b = k.cella(&forras.join("b.jpg"))?;
    k.mozgat(b);
    let position = LogicalPosition::new(b.0, b.1);
    let button = PointerEventButton::Right;
    let ablak = k.proba.app.window();
    ablak.dispatch_event(WindowEvent::PointerPressed { position, button });
    ablak.dispatch_event(WindowEvent::PointerReleased { position, button });
    assert!(
        !k.proba
            .app
            .global::<MentesAllapot>()
            .get_van_helyi_mentendo(),
        "a helyi Mentés engedélye nem állt nullára a jobb kattintáskor"
    );
    k.utemek(3);
    k.rajzol();
    let panelek = k.proba.app.global::<MenuAllapot>().get_panelek();
    let sor = panelek
        .iter()
        .flat_map(|panel| panel.tetelek.iter().collect::<Vec<_>>())
        .find(|tetel| tetel.azonosito == "contextMenuSave")
        .ok_or("nincs Mentés sor a helyi menüben")?;
    assert!(
        sor.tiltott,
        "cél váltásakor a Mentés sor nem szürke azonnal"
    );
    // a próba a háttérszál válaszát várja meg, nem rögzített időt
    let b_ut = forras.join("b.jpg");
    k.var("a háttérszál válasza a b képre", |k| {
        k.proba
            .app
            .global::<MentesAllapot>()
            .get_helyi_probalt()
            .as_str()
            == b_ut.to_string_lossy().as_ref()
    })?;
    assert!(
        crate::menusor_felulet::elerheto(&k.proba.app, "menuFileSave"),
        "a kijelölésben van mentendő, a Fájl menü pontja él"
    );
    assert!(
        !crate::menusor_felulet::elerheto(&k.proba.app, "contextMenuSave"),
        "a jobb kattintott képen nincs szerkesztés, a helyi Mentés szürke"
    );
    // a szerkesztett képre jobb kattintva a helyi Mentés újra él
    k.billentyu(Key::Escape);
    let c = k.cella(&forras.join("c.jpg"))?;
    k.jobb_kattintas(c);
    k.var("a helyi Mentés él a szerkesztett képen", elerheto)?;
    // valódi kattintás a Mentés sorra, az eredmény is látszik (#1000)
    let elotte = fs::read(forras.join("c.jpg")).map_err(|hiba| hiba.to_string())?;
    k.menupontra_kattint("contextMenuSave")?;
    k.var("megnyílt a Mentés kérdése", |k| {
        k.proba.app.global::<MentesAllapot>().get_parbeszed() == 1
    })?;
    k.valaszol((564.0, 378.0));
    k.var("elkészült a mentés", |_| {
        fs::read_to_string(forras.join(".picasa.ini")).is_ok_and(|ini| ini.contains("backuphash="))
    })?;
    assert_eq!(
        fs::read(forras.join(".picasaoriginals/c.jpg")).map_err(|hiba| hiba.to_string())?,
        elotte,
        "a megőrzött eredeti nem a mentés előtti kép"
    );
    Ok(())
}

#[test]
#[cfg(unix)]
fn a_felosztas_ablaka_a_picasapy_kepevel_egyezik() -> Eredmeny {
    let proba = Proba::uj(680)?;
    let nyilt = AthelyezesKezelo::default().felosztas_nyitas(
        &proba.app,
        vec![PathBuf::from("/kepek/forras/kep-0.jpg")],
        Some("2024-07-15T10:00:00"),
        "2026-01-01",
    );
    assert!(nyilt, "a felosztás ablaka nem nyílt meg");
    pillanatkep(&proba)?;
    slint::platform::update_timers_and_animations();
    let kep = pillanatkep(&proba)?;
    // a teljes ablak és az Automatikus dátum gomb szoros területe a PicasaPy
    // felosztás-ablakának képéhez mérve, a referenciát a gépház teszi be (#1000)
    osszevet(
        "felosztas-ablak",
        &kep,
        (208, 183),
        "felosztas-ablak",
        (208, 183, 585, 315),
    )?;
    osszevet(
        "felosztas-gomb",
        &kep,
        (545, 252),
        "felosztas-ablak",
        (545, 252, 139, 26),
    )
}
