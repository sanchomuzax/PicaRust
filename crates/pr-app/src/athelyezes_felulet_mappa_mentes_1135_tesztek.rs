//! A szerkesztés mentése mappaáthelyezés és -átnevezés alatt (#1135): a mentő szál a kapun vár,
//! és a lezárt mozgatás szerint ír. A mozgatás a próbában a kapu zárása után megáll. A "régi
//! helyre semmi" állítás előtt az író jelzi, hogy a kapun áll: amit addig beadtak, nincs lemezen.

use super::*;

const ELOTTE: &str = "[a.jpg]\nfilters=enhance=1;\n";

/// Két nagy (a nézőben 1:1 méretű) kép a mozgatandó mappában, az elsőn meglévő lánccal.
fn mentes_kornyezet() -> Result<Kornyezet, Box<dyn std::error::Error>> {
    Kornyezet::felepitve(|gyoker| {
        let forras = gyoker.join("Nyári képek");
        fs::create_dir_all(&forras)?;
        let minta = image::RgbImage::from_pixel(608, 456, image::Rgb([40, 80, 120]));
        minta.save(forras.join("a.jpg"))?;
        minta.save(forras.join("b.jpg"))?;
        fs::write(forras.join(".picasa.ini"), ELOTTE)?;
        kep(&gyoker.join("Cél mappa").join("z.jpg"))?;
        Ok(crate::athelyezes::tesztek::datumozas_utvonal_szerint(
            gyoker,
        )?)
    })
}

/// A mozgató szál a kapu zárása után megáll: a küldő engedi tovább, a fogadó jelzi a megállást.
fn mozgatast_megallit(
    k: &Kornyezet,
) -> Result<(mpsc::Sender<()>, mpsc::Receiver<()>), Box<dyn std::error::Error>> {
    let (enged, feloldas) = mpsc::channel();
    let (elert_ki, elert) = mpsc::channel();
    let munkas = k.p.kezelo.szerkeszto_munkas.as_ref();
    munkas
        .ok_or("nincs mentő szál")?
        .kapu()
        .teszt_zaras_utan_megall(feloldas, elert_ki);
    Ok((enged, elert))
}

type Megallitott = (
    Kornyezet,
    PathBuf,
    PathBuf,
    mpsc::Sender<()>,
    crate::felulet::csoportos_szerkesztes_felulet::Orzo,
);

/// Elindított, a lemezművelet előtt megállított áthelyezés, a nézőben az első képpel.
fn megallitott_athelyezes(
    elozetes: Option<&str>,
) -> Result<Megallitott, Box<dyn std::error::Error>> {
    let mut k = mentes_kornyezet()?;
    let (forras, masik) = (k.mappa("Nyári képek"), k.mappa("Cél mappa"));
    if let Some(utkozo) = elozetes {
        fs::create_dir_all(masik.join(utkozo))?;
    }
    let orzo = bekot_kezelo(&k.p.app, &k.p.kezelo, &k.gyorstar);
    let a = forras.join("a.jpg");
    kijelolt(&mut k, &a)?;
    let valasz = blokkolo_athelyezes(&mut k, &forras, Some(masik.clone()), None)?;
    let (enged, elert) = mozgatast_megallit(&k)?;
    valasz.send(())?;
    k.var("a mozgatás lezárta a kaput", |_| elert.try_recv().is_ok())?;
    nezo_megnyit(&mut k, &a)?;
    lancra_var(&mut k, "enhance=1")?;
    Ok((k, forras, masik, enged, orzo))
}

fn lancra_var(k: &mut Kornyezet, resz: &str) -> Eredmeny {
    k.var("a lánc a szerkesztőben", |k| {
        k.p.app.get_szerkeszto_allapot().szerkesztheto
            && k.p.kezelo.szerkeszto.borrow().lanc().contains(resz)
    })
}

/// Az Élesítés beállítópanelje az Alkalmaz gombbal mentve.
fn panel_alkalmaz(k: &mut Kornyezet) -> Eredmeny {
    panelt_nyit(k)?;
    k.p.app
        .global::<crate::EffektAllapot>()
        .invoke_param_alkalmaz();
    utem(k);
    Ok(())
}

fn vag(k: &mut Kornyezet) {
    k.p.app
        .global::<crate::VagasAllapot>()
        .invoke_elfogad(0.1, 0.1, 0.9, 0.9, false);
    utem(k);
}

/// A Szöveg eszköz valódi kattintással és gépeléssel, majd Alkalmaz.
fn felirat_alkalmaz(k: &mut Kornyezet) -> Eredmeny {
    k.p.app.invoke_szerkeszto_esemeny("text".into(), 0.0);
    k.var("a Szöveg eszköz nyitva", |k| {
        k.p.app.get_szerkeszto_allapot().aktiv_eszkoz == "text"
    })?;
    k.p.menut_rajzol();
    k.p.kattint(640.0, 317.0, &[]);
    utem(k);
    k.p.menut_rajzol();
    for jel in ["A", "b", "c"] {
        let ablak = k.p.app.window();
        ablak.dispatch_event(slint::platform::WindowEvent::KeyPressed { text: jel.into() });
        ablak.dispatch_event(slint::platform::WindowEvent::KeyReleased { text: jel.into() });
    }
    utem(k);
    assert_eq!(
        k.p.app.global::<crate::SzovegAllapot>().get_tartalom(),
        "Abc"
    );
    k.p.app.invoke_szerkeszto_esemeny("text-apply".into(), 0.0);
    utem(k);
    Ok(())
}

/// Megvárja, hogy `varakozok` író (mentő szál, felirat író) álljon a kapun.
fn kapun_var(k: &mut Kornyezet, varakozok: usize) -> Eredmeny {
    utem(k);
    let munkas = k.p.kezelo.szerkeszto_munkas.as_ref();
    let kapu = munkas.ok_or("nincs mentő szál")?.kapu();
    if !kapu.teszt_varakozokra(varakozok, Duration::from_secs(5)) {
        return Err(format!("nem áll {varakozok} író a kapun").into());
    }
    utem(k);
    Ok(())
}

/// Megvárja, hogy a mentő szál sora kiürüljön: a lemez ekkor a végállapot.
fn mentesek_bevarasa(k: &Kornyezet) -> Eredmeny {
    let munkas = k.p.kezelo.szerkeszto_munkas.as_ref();
    let munkas = munkas.ok_or("nincs mentő szál")?;
    // a `None` is jó: a szál a bevárás előtt végzett, a sor már üres
    assert_ne!(
        munkas.varj_kilepeskor(Duration::from_secs(10)),
        Some(false),
        "a mentő sor nem ürült ki"
    );
    Ok(())
}

/// A mentő szál a következő szerkesztői írás előtt megáll: a küldő engedi tovább.
fn mentest_megallit(
    k: &Kornyezet,
) -> Result<(mpsc::Sender<()>, mpsc::Receiver<()>), Box<dyn std::error::Error>> {
    let (enged, feloldas) = mpsc::channel();
    let (elert_ki, elert) = mpsc::channel();
    let munkas = k.p.kezelo.szerkeszto_munkas.as_ref();
    munkas
        .ok_or("nincs mentő szál")?
        .teszt_mentes_kaput_beallit(feloldas, elert_ki);
    Ok((enged, elert))
}

/// A kép ini-szakaszának kulcsa.
fn ertek(mappa: &Path, kep: &str, kulcs: &str) -> Option<String> {
    let ini = pr_ini::iras::betolt_vagy_ures(&mappa.join(".picasa.ini")).ok()?;
    ini.section(kep)?.get(kulcs).map(str::to_owned)
}

/// A JPEG-be írt felirat.
fn felirat(kep: &Path) -> Option<String> {
    pr_index::iptc::olvas(&fs::read(kep).ok()?).felirat
}

/// A képaláírás sávjában begépelt és lezárt szöveg.
fn felirat_begepel(k: &mut Kornyezet, szoveg: &str) {
    let sav = k.p.app.global::<crate::KepalairasAllapot>();
    sav.invoke_szerkesztes_kezdve();
    sav.set_szoveg(szoveg.into());
    sav.set_modositva(true);
    sav.invoke_lezaras();
    utem(k);
}

#[test]
fn a_mozgatas_alatti_panel_vagas_es_felirat_az_uj_iniben_van_es_visszavonhato() -> Eredmeny {
    let (mut k, forras, masik, enged, _orzo) = megallitott_athelyezes(None)?;
    let (a, b) = (forras.join("a.jpg"), forras.join("b.jpg"));
    panel_alkalmaz(&mut k)?;
    let panel_utan = k.p.kezelo.szerkeszto.borrow().lanc().to_owned();
    vag(&mut k);
    felirat_alkalmaz(&mut k)?;
    kapun_var(&mut k, 1)?;
    assert_eq!(ini_olvas(&forras), ELOTTE, "a régi helyre semmi");
    let (lanc, crop) = {
        let szerkeszto = k.p.kezelo.szerkeszto.borrow();
        let crop = szerkeszto.crop().map(str::to_owned);
        (szerkeszto.lanc().to_owned(), crop)
    };
    assert!(lanc.starts_with("enhance=1;unsharp"), "{lanc}");
    assert!(
        lanc.starts_with(&panel_utan) && lanc != panel_utan,
        "{lanc}"
    );
    // lapozás és visszalépés várakozó mentés mellett: a szerkesztő az új láncot mutatja
    k.p.app.invoke_nezo_lapozas(1);
    k.var("a második kép", |k| {
        k.p.app.get_szerkeszto_allapot().szerkesztheto
            && k.p.kezelo.szerkeszto.borrow().foto_ut() == Some(b.as_path())
    })?;
    k.p.app.invoke_nezo_lapozas(-1);
    k.var("vissza az elsőre, az új lánccal", |k| {
        let szerkeszto = k.p.kezelo.szerkeszto.borrow();
        szerkeszto.foto_ut() == Some(a.as_path())
            && szerkeszto.lanc().contains("unsharp")
            && szerkeszto.crop().is_some()
    })?;
    enged.send(())?;
    let uj = masik.join("Nyári képek");
    k.var("az új helyen minden mentés megvan", |k| {
        let ini = ini_olvas(&uj);
        lezarult(k, &uj.join("a.jpg"))
            && ertek(&uj, "a.jpg", "filters") == Some(lanc.clone())
            && ertek(&uj, "a.jpg", "crop") == crop
            && ["Abc;", "textactive=1"]
                .iter()
                .all(|resz| ini.contains(resz))
    })?;
    assert!(!forras.exists(), "a régi mappa nem jön létre újra");
    nezo_megnyit(&mut k, &uj.join("a.jpg"))?;
    lancra_var(&mut k, "unsharp")?;
    k.p.app.invoke_szerkeszto_esemeny("undo".into(), 0.0);
    k.var("a Visszavonás az utolsó lépést veszi vissza", |_| {
        ertek(&uj, "a.jpg", "filters") == Some(panel_utan.clone())
            && ertek(&uj, "a.jpg", "crop").is_none()
    })
}

/// Áthelyezés közben beillesztés, majd vágás az A/A nézetben és a megadott fókuszváltások
/// (igaz: a vágatlan fél). A `b.jpg` lemezre került lánca és vágása az új helyen.
fn aa_mentes_mozgatas_alatt(
    valtasok: &[bool],
) -> Result<(Option<String>, Option<String>), Box<dyn std::error::Error>> {
    use crate::felulet::effektus_vagolap_felulet as vagolap;
    use crate::felulet_generalt::KetkepAllapot;
    vagolap::allapot_nullazasa();
    let mut k = mentes_kornyezet()?;
    let (forras, masik) = (k.mappa("Nyári képek"), k.mappa("Cél mappa"));
    let _orzo = bekot_kezelo(&k.p.app, &k.p.kezelo, &k.gyorstar);
    let _effektus = vagolap::bekot(&k.p.app, &k.p.kezelo);
    kijelolt(&mut k, &forras.join("a.jpg"))?;
    utem(&mut k);
    k.p.menupont_kattintas("menuEdit", "menuEditCopyEffects")?;
    k.var("az effektmásolat megvan", |_| vagolap::van_masolat())?;
    let valasz = blokkolo_athelyezes(&mut k, &forras, Some(masik.clone()), None)?;
    let (enged, elert) = mozgatast_megallit(&k)?;
    valasz.send(())?;
    k.var("a mozgatás lezárta a kaput", |_| elert.try_recv().is_ok())?;
    let b = forras.join("b.jpg");
    kijelolt(&mut k, &b)?;
    nezo_megnyit(&mut k, &b)?;
    // A szerkesztő a mozgatás végéig a beillesztés előtti láncot mutathatja; az íráskori összefésülés elég.
    k.p.menupont_kattintas("menuEdit", "menuEditPasteEffects")?;
    utem(&mut k);
    k.p.app.global::<KetkepAllapot>().invoke_kerve(2);
    k.var("az A/A nézet", |k| {
        k.p.app.global::<KetkepAllapot>().get_nezet() == 2
            && k.p.app.get_szerkeszto_allapot().szerkesztheto
    })?;
    vag(&mut k);
    // a fókuszváltás a memóriás (vágatlan) felet írja ki, a visszaváltás a vágottat
    for &jobb in valtasok {
        k.p.app.global::<KetkepAllapot>().invoke_kerve(3);
        k.var("a fókusz átváltott", |k| {
            k.p.app.global::<KetkepAllapot>().get_jobb_fokusz() == jobb
                && k.p.app.get_szerkeszto_allapot().szerkesztheto
                && k.p.kezelo.szerkeszto.borrow().crop().is_some() != jobb
        })?;
    }
    kapun_var(&mut k, 1)?;
    assert_eq!(ini_olvas(&forras), ELOTTE, "a régi helyre semmi");
    enged.send(())?;
    let uj = masik.join("Nyári képek");
    mentesek_bevarasa(&k)?;
    // még az átvétel előtt: az bezárja a nézőt, és az A/A zárása a megváltozott felet tartja meg
    let mentett = (ertek(&uj, "b.jpg", "filters"), ertek(&uj, "b.jpg", "crop"));
    k.var("a felület átvette a mozgatást", |k| {
        lezarult(k, &uj.join("a.jpg")) && sor_ures(k)
    })?;
    assert_eq!(
        ertek(&uj, "a.jpg", "filters").as_deref(),
        Some("enhance=1;")
    );
    assert!(!forras.exists(), "a régi mappa nem jön létre újra");
    Ok(mentett)
}

#[test]
fn a_mozgatas_alatti_aa_mentes_az_uj_iniben_van() -> Eredmeny {
    // a vágott félen végződő váltás: a beillesztés és a vágás is a lemezen van, tehát az A/A
    // mentése tényleg kiíródott, nem csak a beillesztés
    let (lanc, crop) = aa_mentes_mozgatas_alatt(&[true, false])?;
    let lanc = lanc.ok_or("nincs lánc az új helyen")?;
    assert!(lanc.starts_with("enhance=1;crop64="), "{lanc}");
    assert_eq!(lanc.matches(';').count(), 2, "{lanc}");
    assert!(crop.is_some(), "a vágás nem került az új helyre");
    Ok(())
}

#[test]
fn a_mozgatas_alatti_aa_vagatlan_fele_leveszi_a_vagast_1135() -> Eredmeny {
    // az utolsó váltás a vágatlan félé, így a vágásnak a lemezről is le kell kerülnie
    let (lanc, crop) = aa_mentes_mozgatas_alatt(&[true, false, true])?;
    assert_eq!(
        lanc.as_deref(),
        Some("enhance=1;"),
        "a beillesztés megvan, a vágás nincs"
    );
    assert_eq!(crop, None);
    Ok(())
}

#[test]
fn a_meghiusult_athelyezes_utan_a_mentes_a_regi_helyre_kerul() -> Eredmeny {
    let (mut k, forras, _, enged, _orzo) = megallitott_athelyezes(Some("Nyári képek"))?;
    panel_alkalmaz(&mut k)?;
    kapun_var(&mut k, 1)?;
    assert_eq!(ini_olvas(&forras), ELOTTE, "a kapu alatt még semmi");
    enged.send(())?;
    lap_var(&mut k, AthelyezesLap::Hiba)?;
    k.var("a mentés a régi helyen", |_| {
        ini_olvas(&forras).contains("unsharp")
    })
}

#[test]
fn kilepes_mozgatas_kozben_a_mentes_nem_vesz_el() -> Eredmeny {
    let (mut k, forras, masik, enged, _orzo) = megallitott_athelyezes(None)?;
    panel_alkalmaz(&mut k)?;
    let munkas = k.p.kezelo.szerkeszto_munkas.clone();
    let kesobb = std::thread::spawn(move || {
        std::thread::sleep(Duration::from_millis(1500));
        enged.send(()).is_ok()
    });
    // a felület nem pörög tovább: a kapu a felület átvétele nélkül is nyílik
    assert_eq!(
        munkas
            .ok_or("nincs mentő szál")?
            .varj_kilepeskor(Duration::from_secs(1)),
        Some(true)
    );
    assert!(kesobb.join().map_err(|_| "a segédszál összeomlott")?);
    assert!(ini_olvas(&masik.join("Nyári képek")).contains("unsharp"));
    assert!(!forras.exists(), "a régi mappa nem jön létre újra");
    Ok(())
}

#[test]
fn nyitott_mappavalaszto_mellett_a_mentes_azonnal_kiirodik() -> Eredmeny {
    let mut k = mentes_kornyezet()?;
    let forras = k.mappa("Nyári képek");
    let _orzo = bekot_kezelo(&k.p.app, &k.p.kezelo, &k.gyorstar);
    let a = forras.join("a.jpg");
    kijelolt(&mut k, &a)?;
    let valasz = blokkolo_athelyezes(&mut k, &forras, None, None)?;
    nezo_megnyit(&mut k, &a)?;
    lancra_var(&mut k, "enhance=1")?;
    panel_alkalmaz(&mut k)?;
    k.var("a mentés a nyitott választó alatt is kiíródik", |_| {
        ini_olvas(&forras).contains("unsharp")
    })?;
    assert!(sor_ures(&k), "a mentés nem áll sorba");
    valasz.send(())?;
    Ok(())
}

#[test]
fn a_mappa_atnevezese_alatti_mentes_az_uj_nevre_kerul() -> Eredmeny {
    let mut k = mentes_kornyezet()?;
    let (forras, uj) = (k.mappa("Nyári képek"), k.mappa("Téli képek"));
    let (enged, elert) = mozgatast_megallit(&k)?;
    k.p.kezelo.mappa_tulajdonsag_nyitas(forras.clone());
    lap_var(&mut k, AthelyezesLap::UjMappa)?;
    k.p.app
        .global::<crate::UjMappaAllapot>()
        .set_nev("Téli képek".into());
    kuld(&k, FeluletiEsemeny::AthelyezesValasz(1))?;
    k.var("az átnevezés lezárta a kaput", |_| {
        elert.try_recv().is_ok()
    })?;
    nezo_megnyit(&mut k, &forras.join("a.jpg"))?;
    lancra_var(&mut k, "enhance=1")?;
    panel_alkalmaz(&mut k)?;
    kapun_var(&mut k, 1)?;
    assert_eq!(ini_olvas(&forras), ELOTTE, "a régi helyre semmi");
    enged.send(())?;
    k.var("a mentés az új nevű mappában", |_| {
        ini_olvas(&uj).contains("unsharp")
    })?;
    assert!(!forras.exists(), "a régi mappa nem jön létre újra");
    Ok(())
}

#[test]
fn a_mozgatas_alatti_beillesztes_es_felirat_az_uj_helyen_es_visszavonhato() -> Eredmeny {
    use crate::felulet::effektus_vagolap_felulet as vagolap;
    vagolap::allapot_nullazasa();
    let mut k = mentes_kornyezet()?;
    let (forras, masik) = (k.mappa("Nyári képek"), k.mappa("Cél mappa"));
    let _effektus = vagolap::bekot(&k.p.app, &k.p.kezelo);
    let (a, b) = (forras.join("a.jpg"), forras.join("b.jpg"));
    kijelolt(&mut k, &a)?;
    utem(&mut k);
    k.p.menupont_kattintas("menuEdit", "menuEditCopyEffects")?;
    k.var("a másolat megvan", |_| vagolap::van_masolat())?;
    let kep_b = fs::read(&b)?;
    let valasz = blokkolo_athelyezes(&mut k, &forras, Some(masik.clone()), None)?;
    let (enged, elert) = mozgatast_megallit(&k)?;
    valasz.send(())?;
    k.var("a mozgatás lezárta a kaput", |_| elert.try_recv().is_ok())?;
    kijelolt(&mut k, &b)?;
    utem(&mut k);
    k.p.menupont_kattintas("menuEdit", "menuEditPasteEffects")?;
    utem(&mut k);
    nezo_megnyit(&mut k, &b)?;
    felirat_begepel(&mut k, "Nyári fény");
    // a mentő szál (beillesztés) és a felirat író is a kapun áll
    kapun_var(&mut k, 2)?;
    assert_eq!(ini_olvas(&forras), ELOTTE, "a régi helyre semmi");
    assert_eq!(fs::read(&b)?, kep_b, "a régi képfájlhoz sem nyúl");
    enged.send(())?;
    let uj = masik.join("Nyári képek");
    k.var("minden az új helyen", |k| {
        lezarult(k, &uj.join("a.jpg"))
            && sor_ures(k)
            && ertek(&uj, "b.jpg", "filters").as_deref() == Some("enhance=1;")
            && felirat(&uj.join("b.jpg")).as_deref() == Some("Nyári fény")
            && vagolap::van_visszavonas()
    })?;
    assert_eq!(
        ertek(&uj, "a.jpg", "filters").as_deref(),
        Some("enhance=1;")
    );
    assert!(!forras.exists(), "a régi mappa nem jön létre újra");
    k.p.menupont_kattintas("menuEdit", "menuEditUndoPasteAllEffects")?;
    k.var("a beillesztés visszavonva", |_| {
        ertek(&uj, "b.jpg", "filters").is_none()
    })?;
    assert!(!forras.exists(), "a régi mappa nem jön létre újra");
    Ok(())
}

#[test]
fn a_sorban_allo_beillesztes_utan_kert_panel_a_beillesztett_lancra_epul() -> Eredmeny {
    use crate::felulet::effektus_vagolap_felulet as vagolap;
    vagolap::allapot_nullazasa();
    let mut k = mentes_kornyezet()?;
    let (forras, masik) = (k.mappa("Nyári képek"), k.mappa("Cél mappa"));
    let _effektus = vagolap::bekot(&k.p.app, &k.p.kezelo);
    let b = forras.join("b.jpg");
    kijelolt(&mut k, &forras.join("a.jpg"))?;
    utem(&mut k);
    k.p.menupont_kattintas("menuEdit", "menuEditCopyEffects")?;
    k.var("a másolat megvan", |_| vagolap::van_masolat())?;
    let valasz = blokkolo_athelyezes(&mut k, &forras, Some(masik.clone()), None)?;
    let (enged, elert) = mozgatast_megallit(&k)?;
    valasz.send(())?;
    k.var("a mozgatás lezárta a kaput", |_| elert.try_recv().is_ok())?;
    kijelolt(&mut k, &b)?;
    utem(&mut k);
    k.p.menupont_kattintas("menuEdit", "menuEditPasteEffects")?;
    utem(&mut k);
    // a szerkesztő a beillesztés előtti (üres) láncból indul
    nezo_megnyit(&mut k, &b)?;
    panel_alkalmaz(&mut k)?;
    kapun_var(&mut k, 1)?;
    let panel = k.p.kezelo.szerkeszto.borrow().lanc().to_owned();
    assert!(panel.starts_with("unsharp"), "{panel}");
    enged.send(())?;
    let uj = masik.join("Nyári képek");
    let vart = format!("enhance=1;{panel}");
    let eredmeny = k.var("a beillesztett lánc és utána a panel lépése", |k| {
        lezarult(k, &uj.join("a.jpg")) && ertek(&uj, "b.jpg", "filters") == Some(vart.clone())
    });
    eredmeny.map_err(|hiba| format!("{hiba}; ini: {:?}", ini_olvas(&uj)))?;
    assert!(!forras.exists(), "a régi mappa nem jön létre újra");
    Ok(())
}

#[test]
fn a_lezarult_mozgatas_utan_az_ujra_letrehozott_mappa_mentese_ott_marad() -> Eredmeny {
    let mut k = mentes_kornyezet()?;
    let (forras, masik) = (k.mappa("Nyári képek"), k.mappa("Cél mappa"));
    let _orzo = bekot_kezelo(&k.p.app, &k.p.kezelo, &k.gyorstar);
    kijelolt(&mut k, &forras.join("a.jpg"))?;
    let valasz = blokkolo_athelyezes(&mut k, &forras, Some(masik.clone()), None)?;
    valasz.send(())?;
    let uj = masik.join("Nyári képek");
    k.var("az áthelyezés lezárult", |k| {
        lezarult(k, &uj.join("a.jpg"))
    })?;
    // a régi helyen új mappa keletkezik egy másik képpel
    fs::create_dir_all(&forras)?;
    let c = forras.join("c.jpg");
    image::RgbImage::from_pixel(608, 456, image::Rgb([90, 60, 30])).save(&c)?;
    let mappak = pr_scan::fa_beolvas_kizarasokkal(&k.gyoker, &[]);
    let regi = k.p.kezelo.teljes_konyvtar();
    let valtozasok = pr_scan::kulonbseg(&regi, &mappak);
    k.p.kezelo.valtozasok_erkeztek(&k.p.app, valtozasok, mappak);
    k.var("az új kép a könyvtárban", |k| k.fotok().contains(&c))?;
    nezo_megnyit(&mut k, &c)?;
    k.var("a kép a szerkesztőben", |k| {
        k.p.app.get_szerkeszto_allapot().szerkesztheto
            && k.p.kezelo.szerkeszto.borrow().foto_ut() == Some(c.as_path())
    })?;
    panel_alkalmaz(&mut k)?;
    k.var(
        "a mentés a régi helyen újra létrehozott mappában",
        |_| ertek(&forras, "c.jpg", "filters").is_some_and(|lanc| lanc.starts_with("unsharp")),
    )?;
    assert!(
        ertek(&uj, "c.jpg", "filters").is_none(),
        "az átvett mozgatás az új kérést nem írja át: {}",
        ini_olvas(&uj)
    );
    Ok(())
}

#[test]
fn a_sikertelen_mentes_utani_mentes_a_kimaradt_valtozast_is_kiirja() -> Eredmeny {
    use crate::felulet::effektus_vagolap_felulet as vagolap;
    vagolap::allapot_nullazasa();
    let mut k = mentes_kornyezet()?;
    let (forras, masik) = (k.mappa("Nyári képek"), k.mappa("Cél mappa"));
    let _effektus = vagolap::bekot(&k.p.app, &k.p.kezelo);
    let b = forras.join("b.jpg");
    kijelolt(&mut k, &forras.join("a.jpg"))?;
    utem(&mut k);
    k.p.menupont_kattintas("menuEdit", "menuEditCopyEffects")?;
    k.var("a másolat megvan", |_| vagolap::van_masolat())?;
    let valasz = blokkolo_athelyezes(&mut k, &forras, Some(masik.clone()), None)?;
    let (enged, elert) = mozgatast_megallit(&k)?;
    valasz.send(())?;
    k.var("a mozgatás lezárta a kaput", |_| elert.try_recv().is_ok())?;
    kijelolt(&mut k, &b)?;
    utem(&mut k);
    k.p.menupont_kattintas("menuEdit", "menuEditPasteEffects")?;
    utem(&mut k);
    // két szerkesztés a beillesztés mögött: az első (X) a panel, a második (Y) a vágás
    nezo_megnyit(&mut k, &b)?;
    panel_alkalmaz(&mut k)?;
    vag(&mut k);
    let (lanc, crop) = {
        let szerkeszto = k.p.kezelo.szerkeszto.borrow();
        let crop = szerkeszto.crop().map(str::to_owned);
        (szerkeszto.lanc().to_owned(), crop)
    };
    assert!(lanc.starts_with("unsharp") && crop.is_some(), "{lanc}");
    kapun_var(&mut k, 1)?;
    let (x_enged, x_elert) = mentest_megallit(&k)?;
    enged.send(())?;
    k.var("az X mentése sorra került", |_| {
        x_elert.try_recv().is_ok()
    })?;
    // az ini helyén mappa áll, ezért az X írása elbukik
    let uj = masik.join("Nyári képek");
    let (ini, felretett) = (uj.join(".picasa.ini"), uj.join("felretett.ini"));
    fs::rename(&ini, &felretett)?;
    fs::create_dir(&ini)?;
    let (y_enged, y_elert) = mentest_megallit(&k)?;
    x_enged.send(())?;
    k.var("az Y mentése sorra került", |_| {
        y_elert.try_recv().is_ok()
    })?;
    fs::remove_dir(&ini)?;
    fs::rename(&felretett, &ini)?;
    assert_eq!(
        ertek(&uj, "b.jpg", "filters").as_deref(),
        Some("enhance=1;"),
        "az X nem került ki"
    );
    y_enged.send(())?;
    mentesek_bevarasa(&k)?;
    assert_eq!(
        ertek(&uj, "b.jpg", "filters"),
        Some(format!("enhance=1;{lanc}")),
        "a beillesztés, az X és az Y is megvan"
    );
    assert_eq!(ertek(&uj, "b.jpg", "crop"), crop);
    assert!(!forras.exists(), "a régi mappa nem jön létre újra");
    Ok(())
}

#[test]
fn a_beillesztes_utan_lemezrol_toltott_kep_mentese_nem_kettozi_a_beillesztest() -> Eredmeny {
    use crate::felulet::effektus_vagolap_felulet as vagolap;
    vagolap::allapot_nullazasa();
    let mut k = mentes_kornyezet()?;
    let forras = k.mappa("Nyári képek");
    let _effektus = vagolap::bekot(&k.p.app, &k.p.kezelo);
    let b = forras.join("b.jpg");
    kijelolt(&mut k, &forras.join("a.jpg"))?;
    utem(&mut k);
    k.p.menupont_kattintas("menuEdit", "menuEditCopyEffects")?;
    k.var("a másolat megvan", |_| vagolap::van_masolat())?;
    kijelolt(&mut k, &b)?;
    utem(&mut k);
    k.p.menupont_kattintas("menuEdit", "menuEditPasteEffects")?;
    k.var("a beillesztés a lemezen", |_| {
        ertek(&forras, "b.jpg", "filters").as_deref() == Some("enhance=1;")
    })?;
    // a szerkesztő már a beillesztett láncot tölti be, a mentése ezt nem teszi hozzá még egyszer
    nezo_megnyit(&mut k, &b)?;
    lancra_var(&mut k, "enhance=1")?;
    panel_alkalmaz(&mut k)?;
    let lanc = k.p.kezelo.szerkeszto.borrow().lanc().to_owned();
    assert!(lanc.starts_with("enhance=1;unsharp"), "{lanc}");
    mentesek_bevarasa(&k)?;
    assert_eq!(ertek(&forras, "b.jpg", "filters"), Some(lanc));
    Ok(())
}
