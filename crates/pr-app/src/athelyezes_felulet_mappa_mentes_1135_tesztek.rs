//! A szerkesztés mentése mappaáthelyezés és -átnevezés alatt (#1135): a mentő szál a kapun vár,
//! és a lezárt mozgatás szerint ír. A mozgatás a próbában a kapu zárása után megáll. A "régi
//! helyre semmi" állítás előtt az író jelzi, hogy a kapun áll: amit addig beadtak, nincs lemezen.

use super::kepmenu_sor_tesztek::ini_olvas;
use super::*;
use crate::felulet::csoportos_szerkesztes_felulet::bekot_kezelo;
use crate::MenuAllapot;

const ELOTTE: &str = "[a.jpg]\nfilters=enhance=1;\n";

fn nezo_megnyit(k: &mut Kornyezet, ut: &Path) -> Eredmeny {
    let kep_id = id(k, ut)?;
    k.p.app
        .invoke_kep_megnyitva(i32::try_from(kep_id).map_err(|hiba| hiba.to_string())?);
    utem(k);
    assert!(k.p.app.get_nezo_nyitva(), "a nézőnek nyitva kell lennie");
    Ok(())
}

fn panelt_nyit(k: &mut Kornyezet) -> Eredmeny {
    k.var("a kép a szerkesztőben", |k| {
        k.p.app.get_szerkeszto_allapot().szerkesztheto
    })?;
    k.p.app.global::<crate::EffektAllapot>().set_ful(2);
    k.p.app.invoke_szerkeszto_esemeny("effekt".into(), 0.0);
    k.var("a beállítópanel nyitva", |k| {
        k.p.app
            .global::<crate::EffektAllapot>()
            .get_param_panel_nyitva()
    })
}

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

#[test]
fn a_mozgatas_alatti_aa_mentes_az_uj_iniben_van() -> Eredmeny {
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
    for jobb in [true, false] {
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
    let mentes = k.var("az utolsó A/A mentés az új helyen", |k| {
        let ini = ini_olvas(&uj);
        lezarult(k, &uj.join("a.jpg"))
            && sor_ures(k)
            && ini.contains("filters=enhance=1;crop64=")
            && ertek(&uj, "b.jpg", "filters")
                .is_some_and(|lanc| lanc.starts_with("enhance=1;crop64="))
            && ertek(&uj, "b.jpg", "crop").is_some()
    });
    mentes.map_err(|hiba| format!("{hiba}; ini: {:?}", ini_olvas(&uj)))?;
    assert!(!forras.exists(), "a régi mappa nem jön létre újra");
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
        std::thread::sleep(Duration::from_millis(400));
        enged.send(()).is_ok()
    });
    // a felület nem pörög tovább: a kapu a felület átvétele nélkül is nyílik
    assert_eq!(
        munkas
            .ok_or("nincs mentő szál")?
            .varj_kilepeskor(Duration::from_millis(100)),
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
fn a_mozgatas_alatti_beillesztes_koteg_es_felirat_az_uj_helyen_es_visszavonhato() -> Eredmeny {
    use crate::felulet::effektus_vagolap_felulet as vagolap;
    vagolap::allapot_nullazasa();
    let mut k = mentes_kornyezet()?;
    let (forras, masik) = (k.mappa("Nyári képek"), k.mappa("Cél mappa"));
    let _orzo = bekot_kezelo(&k.p.app, &k.p.kezelo, &k.gyorstar);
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
    k.p.menupont_kattintas("menuPicture", "menuBatchSepia")?;
    utem(&mut k);
    nezo_megnyit(&mut k, &b)?;
    felirat_begepel(&mut k, "Nyári fény");
    // a mentő szál (beillesztés, mögötte a köteg) és a felirat író is a kapun áll
    kapun_var(&mut k, 2)?;
    assert_eq!(ini_olvas(&forras), ELOTTE, "a régi helyre semmi");
    assert_eq!(fs::read(&b)?, kep_b, "a régi képfájlhoz sem nyúl");
    enged.send(())?;
    let uj = masik.join("Nyári képek");
    k.var("minden az új helyen", |k| {
        lezarult(k, &uj.join("a.jpg"))
            && sor_ures(k)
            && ertek(&uj, "b.jpg", "filters").as_deref() == Some("enhance=1;sepia=1;")
            && felirat(&uj.join("b.jpg")).as_deref() == Some("Nyári fény")
            && vagolap::van_visszavonas()
    })?;
    assert_eq!(
        ertek(&uj, "a.jpg", "filters").as_deref(),
        Some("enhance=1;")
    );
    assert!(!forras.exists(), "a régi mappa nem jön létre újra");
    // előbb a köteg (a beillesztett láncig), utána a beillesztés vonható vissza
    k.p.menupont_kattintas("menuEdit", "menuEditUndoBatchEdit")?;
    k.var("a köteg visszavonva", |_| {
        ertek(&uj, "b.jpg", "filters").as_deref() == Some("enhance=1;")
    })?;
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
fn a_mozgatas_alatti_menueffekt_es_panel_a_kattintas_sorrendjeben_all_a_lancban() -> Eredmeny {
    let (mut k, forras, masik, enged, _orzo) = megallitott_athelyezes(None)?;
    k.p.app.invoke_vissza();
    k.var("a néző visszatért a rácshoz", |k| {
        !k.p.app.get_nezo_nyitva()
    })?;
    k.p.menupont_kattintas("menuPicture", "menuBatchSepia")?;
    utem(&mut k);
    assert_eq!(sor_hossz(&k), 1, "a köteg jegye");
    nezo_megnyit(&mut k, &forras.join("a.jpg"))?;
    lancra_var(&mut k, "enhance=1")?;
    panel_alkalmaz(&mut k)?;
    kapun_var(&mut k, 1)?;
    assert_eq!(ini_olvas(&forras), ELOTTE, "a régi helyre semmi");
    let lanc = k.p.kezelo.szerkeszto.borrow().lanc().to_owned();
    let panel = lanc
        .strip_prefix("enhance=1;")
        .ok_or("nincs meglévő lánc")?;
    assert!(panel.starts_with("unsharp"), "{lanc}");
    let vart = format!("enhance=1;sepia=1;{panel}");
    enged.send(())?;
    let uj = masik.join("Nyári képek");
    k.var("mindkettő az új helyen, sorrendben", |k| {
        lezarult(k, &uj.join("a.jpg"))
            && sor_ures(k)
            && ertek(&uj, "a.jpg", "filters") == Some(vart.clone())
    })?;
    assert!(!forras.exists(), "a régi mappa nem jön létre újra");
    Ok(())
}

#[test]
fn az_utolso_sorbeli_iras_alatt_a_jelzo_egy_utemre_sem_esik_le() -> Eredmeny {
    let mut k = Kornyezet::uj()?;
    let forras = k.mappa("Nyári képek");
    let _orzo = bekot_kezelo(&k.p.app, &k.p.kezelo, &k.gyorstar);
    let a = forras.join("a.jpg");
    kijelolt(&mut k, &a)?;
    let csillag = FeluletiEsemeny::TalcaCsillagUtak(vec![a.clone()]);
    k.p.kezelo.athelyezes.varakozo.push_back(csillag);
    k.p.kezelo.varakozok_uteme(&k.p.app);
    assert!(sor_ures(&k), "az utolsó tételt kivette");
    assert!(
        k.p.app.global::<AthelyezesAllapot>().get_mappa_mozog(),
        "az írás indult: az ekkor kért művelet is sorba áll"
    );
    // ütem nélkül, közvetlenül a kérés: a menüt rajzoló segéd közben ütemet futtatna
    let menu = k.p.app.global::<MenuAllapot>();
    menu.invoke_csoportos_kerve("menuBatchSepia".into());
    let eredmeny = k.var("a csillag, utána az effekt", |k| {
        sor_ures(k)
            && ini_olvas(&forras).contains("star=yes")
            && ertek(&forras, "a.jpg", "filters").as_deref() == Some("sepia=1;")
    });
    eredmeny.map_err(|hiba| format!("{hiba}; ini: {:?}", ini_olvas(&forras)).into())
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
fn a_kilepes_a_mozgatas_vegere_varo_kotegnel_sem_akad_el() -> Eredmeny {
    use crate::felulet::csoportos_szerkesztes_felulet::{
        lezarassal, teszt_kovetkezo_munkat_lassit,
    };
    let mut k = mentes_kornyezet()?;
    let (forras, masik) = (k.mappa("Nyári képek"), k.mappa("Cél mappa"));
    let orzo = bekot_kezelo(&k.p.app, &k.p.kezelo, &k.gyorstar);
    kijelolt(&mut k, &forras.join("a.jpg"))?;
    let (indult_ki, indult) = mpsc::channel();
    let (enged_ki, enged) = mpsc::channel();
    teszt_kovetkezo_munkat_lassit(indult_ki, enged);
    let kattint = |k: &Kornyezet, parancs: &str| {
        let menu = k.p.app.global::<MenuAllapot>();
        menu.invoke_csoportos_kerve(parancs.into());
    };
    kattint(&k, "jelCsillagozas");
    indult.recv_timeout(Duration::from_secs(5))?;
    // a mozgató szál a mozgatás előtt kért kötegre vár
    let valasz = blokkolo_athelyezes(&mut k, &forras, Some(masik.clone()), None)?;
    valasz.send(())?;
    k.var("a mozgatás elindult", |k| {
        let mozgat = &k.p.kezelo.athelyezes.mappa_mozgat;
        mozgat.load(std::sync::atomic::Ordering::SeqCst)
    })?;
    kattint(&k, "menuBatchRotateRight");
    utem(&mut k);
    assert_eq!(sor_hossz(&k), 1, "a köteg jegye: a mozgatás végét várja");
    let segito = std::thread::spawn(move || {
        std::thread::sleep(Duration::from_millis(200));
        enged_ki.send(()).is_ok()
    });
    // a program kilépési útja; beragadás esetén a próba itt nem tér vissza
    let munkas = k.p.kezelo.szerkeszto_munkas.clone();
    crate::felulet::importalas_felulet::kezelok::esemenyhurokkal_kilepes_importtal(
        lezarassal(|| Ok(()), orzo),
        None,
        None,
        munkas.as_ref(),
        None,
    )?;
    assert!(segito.join().map_err(|_| "a segédszál összeomlott")?);
    let uj = masik.join("Nyári képek");
    assert_eq!(
        ertek(&uj, "a.jpg", "rotate").as_deref(),
        Some("rotate(1)"),
        "a várakozó forgatás kilépéskor is lefut, az új helyen: {}",
        ini_olvas(&uj)
    );
    assert_eq!(ertek(&uj, "a.jpg", "star").as_deref(), Some("yes"));
    assert!(!forras.exists(), "a régi mappa nem jön létre újra");
    Ok(())
}
