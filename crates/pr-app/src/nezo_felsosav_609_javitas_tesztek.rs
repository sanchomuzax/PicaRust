//! A #609 átvételi lelet célzott javításpróbái.

use super::*;

#[test]
fn rejtett_adat_frissitesekor_a_filmszalag_es_a_nyilak_frissulnek() -> Result<(), String> {
    nagy_vermu_proba(|| {
        let mut pad = FelsosavProba::uj("609-rejtett-adat-frissites")?;
        pad.proba.kezelo.racs_rejtett_adatai(
            &pad.proba.app,
            HashSet::from([pad.fotok[1].ut.clone()]),
            HashSet::new(),
        );
        let idk = pad.cella_idk();
        assert!(!idk.contains(&1), "a rejtett kép tűnjön el a filmszalagról");
        assert_eq!(idk[4], 2, "a filmszalag a következő látható képet mutassa");
        Ok(())
    })
}

#[test]
fn fokozatos_mappabetolteskor_az_utolso_filmszalagcella_es_a_kovetkezo_nyil_frissul(
) -> Result<(), String> {
    nagy_vermu_proba(|| {
        let mut pad = FelsosavProba::uj("609-fokozatos-betoltes")?;
        for id in 1..=4 {
            pad.kovetkezo(id)?;
        }
        assert_eq!(pad.cella_idk()[4], -1, "az ötödik kép kezdetben mappaszéli");

        let album = pad._alap.0.join("keptar/2024-nyar");
        let ut = album.join("kep-5.jpg");
        let foto = foto_iras(
            &ut,
            &RgbImage::from_pixel(12, 8, Rgb([80, 120, 160])),
            ImageFormat::Jpeg,
        )?;
        pad.proba.kezelo.felvesz(
            &pad.proba.app,
            vec![crate::felulet::UtemezettMappa::uj(Mappa {
                ut: album,
                nev: "2024-nyar".to_owned(),
                fotok: vec![foto],
            })],
        );
        assert_eq!(pad.cella_idk()[4], 5, "az új kép kerüljön a filmszalagra");
        pad.kovetkezo(5)?;
        Ok(())
    })
}

#[test]
fn megszakitott_nyillenytartas_utan_leall_az_ismetles() -> Result<(), String> {
    nagy_vermu_proba(|| {
        let mut pad = FelsosavProba::uj("609-filmszalag-megszakitas")?;
        let album = pad._alap.0.join("keptar/2024-nyar");
        let mut tovabbi_fotok = Vec::new();
        for id in 5..15 {
            let ut = album.join(format!("ismetles-{id}.jpg"));
            tovabbi_fotok.push(foto_iras(
                &ut,
                &RgbImage::from_pixel(12, 8, Rgb([80, 120, 160])),
                ImageFormat::Jpeg,
            )?);
        }
        pad.proba.kezelo.allapot.borrow_mut().hozzaad(
            Mappa {
                ut: album,
                nev: "2024-nyar".to_owned(),
                fotok: tovabbi_fotok,
            },
            15,
        );
        crate::felulet::nezo_felulet::filmszalag_frissites(
            &pad.proba.app,
            &pad.proba.kezelo.allapot,
        );
        let pont = slint::LogicalPosition::new(767.0, 52.0);
        pad.proba
            .app
            .window()
            .dispatch_event(slint::platform::WindowEvent::PointerMoved { position: pont });
        pad.proba
            .app
            .window()
            .dispatch_event(slint::platform::WindowEvent::PointerPressed {
                position: pont,
                button: slint::platform::PointerEventButton::Left,
            });
        assert_eq!(
            pad.proba.kezelo.allapot.borrow().nezett,
            Some(1),
            "a nyíl a lenyomásra lépjen",
        );
        pad.idofuttatas(std::time::Duration::from_millis(250));
        assert_eq!(
            pad.proba.kezelo.allapot.borrow().nezett,
            Some(1),
            "a nyíl az első 300 ezredmásodpercben még ne ismételjen",
        );
        pad.proba
            .app
            .window()
            .dispatch_event(slint::platform::WindowEvent::PointerMoved {
                position: slint::LogicalPosition::new(700.0, 52.0),
            });
        pad.idofuttatas(std::time::Duration::from_millis(450));
        assert_eq!(
            pad.proba.kezelo.allapot.borrow().nezett,
            Some(1),
            "a gombról lenyomva lecsúszó mutató állítsa le a nyíl ismétlését",
        );
        Ok(())
    })
}

#[test]
fn lapozas_fuggo_retuscelpont_utan_a_retus_nyitva_marad() -> Result<(), String> {
    nagy_vermu_proba(|| {
        let mut pad = FelsosavProba::uj("609-retus-lapozas")?;
        {
            let mut szerkeszto = pad.proba.kezelo.szerkeszto.borrow_mut();
            szerkeszto.set_aktiv_eszkoz("retouch");
            szerkeszto.retouch_megnyitasa();
            assert_eq!(szerkeszto.retouch_kattintas(0.5, 0.5), None);
            assert!(szerkeszto.retouch_fuggo_cel().is_some());
            pad.proba
                .app
                .set_szerkeszto_allapot(szerkeszto.feluleti_allapot());
        }
        pad.kovetkezo(1)?;
        pad.proba.varj(
            "az új kép retusálási állapotának betöltése",
            |proba| proba.app.get_szerkeszto_allapot().szerkesztheto,
        )?;
        assert_eq!(
            pad.proba.app.get_szerkeszto_allapot().aktiv_eszkoz.as_str(),
            "retouch",
            "függő célpont eldobása mellett a retusálás maradjon nyitva",
        );
        assert!(!pad.proba.app.get_szerkeszto_allapot().retouch_cel_van);
        Ok(())
    })
}

#[test]
fn lapozas_fuggo_retuscelpont_nelkul_is_nyitva_hagyja_a_retust() -> Result<(), String> {
    nagy_vermu_proba(|| {
        let mut pad = FelsosavProba::uj("609-retus-lapozas-cel-nelkul")?;
        {
            let mut szerkeszto = pad.proba.kezelo.szerkeszto.borrow_mut();
            szerkeszto.retouch_megnyitasa();
            pad.proba
                .app
                .set_szerkeszto_allapot(szerkeszto.feluleti_allapot());
        }
        pad.kovetkezo(1)?;
        pad.proba.varj(
            "az új kép retusálási állapotának betöltése",
            |proba| proba.app.get_szerkeszto_allapot().szerkesztheto,
        )?;
        assert_eq!(
            pad.proba.app.get_szerkeszto_allapot().aktiv_eszkoz.as_str(),
            "retouch",
            "függő célpont nélkül is maradjon nyitva a retusálás lapozáskor",
        );
        Ok(())
    })
}

#[test]
fn diavetites_azonos_keprol_visszaterve_nem_tolti_ujra_a_szerkesztot() -> Result<(), String> {
    nagy_vermu_proba(|| {
        let mut pad = FelsosavProba::uj("609-vetites-azonos-kep")?;
        {
            let mut szerkeszto = pad.proba.kezelo.szerkeszto.borrow_mut();
            *szerkeszto = Szerkeszto::betolt(0, "enhance=1;".to_owned());
            szerkeszto.set_aktiv_eszkoz("retouch");
            pad.proba
                .app
                .set_szerkeszto_allapot(szerkeszto.feluleti_allapot());
        }
        let nagy_kep_sorszam = pad.proba.kezelo.allapot.borrow().nagy_kep_sorszam();
        pad.proba.kattint(451.0, 52.0);
        pad.proba
            .app
            .global::<crate::DiavetitesAllapot>()
            .invoke_kilepes();
        assert_eq!(
            pad.proba.kezelo.allapot.borrow().nagy_kep_sorszam(),
            nagy_kep_sorszam,
            "az aktuális dia nem indítson fölösleges nagy-kép betöltést",
        );
        assert_eq!(
            pad.proba.app.get_szerkeszto_allapot().aktiv_eszkoz.as_str(),
            "retouch",
            "az aktuális kép retusálási eszköze maradjon nyitva",
        );
        assert!(pad.proba.app.get_szerkeszto_allapot().visszavonhato);
        Ok(())
    })
}

#[test]
fn diavetites_utan_a_vagaseszkoz_az_uj_kepen_is_nyitva_marad() -> Result<(), String> {
    nagy_vermu_proba(|| {
        let mut pad = FelsosavProba::uj("609-vetites-eszkoz-vagas")?;
        pad.proba
            .kezelo
            .szerkeszto
            .borrow_mut()
            .set_aktiv_eszkoz("crop");
        pad.proba
            .app
            .set_szerkeszto_allapot(pad.proba.kezelo.szerkeszto.borrow().feluleti_allapot());
        pad.proba.kattint(451.0, 52.0);
        let dia = pad.proba.app.global::<crate::DiavetitesAllapot>();
        dia.invoke_kovetkezo();
        dia.invoke_kilepes();
        pad.proba
            .varj("az új kép szerkesztőjének betöltése", |proba| {
                proba.app.get_szerkeszto_allapot().szerkesztheto
            })?;
        assert_eq!(pad.proba.kezelo.allapot.borrow().nezett, Some(1));
        assert_eq!(
            pad.proba.app.get_szerkeszto_allapot().aktiv_eszkoz.as_str(),
            "crop",
            "a vágóeszköz maradjon nyitva diavetítés után",
        );
        Ok(())
    })
}

#[test]
fn diavetites_utan_a_retusaleszkoz_az_uj_kepen_is_nyitva_marad() -> Result<(), String> {
    nagy_vermu_proba(|| {
        let mut pad = FelsosavProba::uj("609-vetites-eszkoz-retusalas")?;
        pad.proba
            .kezelo
            .szerkeszto
            .borrow_mut()
            .set_aktiv_eszkoz("retouch");
        pad.proba
            .app
            .set_szerkeszto_allapot(pad.proba.kezelo.szerkeszto.borrow().feluleti_allapot());
        pad.proba.kattint(451.0, 52.0);
        let dia = pad.proba.app.global::<crate::DiavetitesAllapot>();
        dia.invoke_kovetkezo();
        dia.invoke_kilepes();
        pad.proba.varj(
            "az új kép retusálási állapotának betöltése",
            |proba| proba.app.get_szerkeszto_allapot().szerkesztheto,
        )?;
        assert_eq!(pad.proba.kezelo.allapot.borrow().nezett, Some(1));
        assert_eq!(
            pad.proba.app.get_szerkeszto_allapot().aktiv_eszkoz.as_str(),
            "retouch",
            "a retusálóeszköz maradjon nyitva diavetítés után",
        );
        Ok(())
    })
}

#[test]
fn a_nezo_ujranyitasakor_uj_feluleti_reszfa_epul_fel() {
    let app = include_str!("../ui/app.slint");
    assert!(
        app.contains("if (root.nezo-nyitva) : nezo-nezet := Rectangle {")
            && app.contains("nezo-szerkeszto := NezoSzerkeszto {"),
        "bezáráskor a néző alkotórésze tűnjön el, hogy a belső nagyítás, eltolás és görgetés újranyitáskor alaphelyzetből induljon",
    );
}

#[test]
fn a_nezo_fotojara_nem_kerul_a_fajl_teljes_utvonala() {
    let nezo = include_str!("../ui/nezo_szerkeszto.slint");
    assert!(nezo.contains("A fájl elérési útja nem kerül a fotóra (#608)"));
    assert!(!nezo.contains("text: root.cim"));
}
