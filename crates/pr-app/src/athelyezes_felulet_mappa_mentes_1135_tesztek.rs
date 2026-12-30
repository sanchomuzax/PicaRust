//! A szerkesztés mentése mappaáthelyezés és -átnevezés alatt (#1135): a mentő szál a kapun vár,
//! és a lezárt mozgatás szerint ír. A mozgatás a próbában a kapu zárása után megáll.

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

/// Elég időt hagy a mentő szálnak: ami a kapu ellenére íródna, az addigra a lemezen van.
fn pihen(k: &mut Kornyezet) {
    std::thread::sleep(Duration::from_millis(300));
    utem(k);
}

#[test]
fn a_mozgatas_alatti_panel_vagas_es_felirat_az_uj_iniben_van_es_visszavonhato() -> Eredmeny {
    let (mut k, forras, masik, enged, _orzo) = megallitott_athelyezes(None)?;
    let (a, b) = (forras.join("a.jpg"), forras.join("b.jpg"));
    panel_alkalmaz(&mut k)?;
    vag(&mut k);
    felirat_alkalmaz(&mut k)?;
    pihen(&mut k);
    assert_eq!(ini_olvas(&forras), ELOTTE, "a régi helyre semmi");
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
            && ["enhance=1;", "unsharp", "crop=", "Abc;", "textactive=1"]
                .iter()
                .all(|resz| ini.contains(resz))
    })?;
    assert!(!forras.exists(), "a régi mappa nem jön létre újra");
    nezo_megnyit(&mut k, &uj.join("a.jpg"))?;
    lancra_var(&mut k, "unsharp")?;
    k.p.app.invoke_szerkeszto_esemeny("undo".into(), 0.0);
    k.var("a Visszavonás az utolsó lépést veszi vissza", |_| {
        let ini = ini_olvas(&uj);
        !ini.contains("crop=") && ini.contains("unsharp")
    })
}

#[test]
fn a_mozgatas_alatti_aa_mentes_az_uj_iniben_van() -> Eredmeny {
    use crate::felulet_generalt::KetkepAllapot;
    let (mut k, forras, masik, enged, _orzo) = megallitott_athelyezes(None)?;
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
    pihen(&mut k);
    assert_eq!(ini_olvas(&forras), ELOTTE, "a régi helyre semmi");
    enged.send(())?;
    let uj = masik.join("Nyári képek");
    k.var("az utolsó A/A mentés az új helyen", |k| {
        let ini = ini_olvas(&uj);
        lezarult(k, &uj.join("a.jpg")) && ini.contains("enhance=1;") && ini.contains("crop=")
    })?;
    assert!(!forras.exists(), "a régi mappa nem jön létre újra");
    Ok(())
}

#[test]
fn a_meghiusult_athelyezes_utan_a_mentes_a_regi_helyre_kerul() -> Eredmeny {
    let (mut k, forras, _, enged, _orzo) = megallitott_athelyezes(Some("Nyári képek"))?;
    panel_alkalmaz(&mut k)?;
    pihen(&mut k);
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
    pihen(&mut k);
    assert_eq!(ini_olvas(&forras), ELOTTE, "a régi helyre semmi");
    enged.send(())?;
    k.var("a mentés az új nevű mappában", |_| {
        ini_olvas(&uj).contains("unsharp")
    })?;
    assert!(!forras.exists(), "a régi mappa nem jön létre újra");
    Ok(())
}
