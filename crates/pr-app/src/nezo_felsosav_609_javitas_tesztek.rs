//! A #609 átvételi lelet célzott javításpróbái.

use super::kep_tesztek::{egeret_felenged, egeret_lenyom};
use super::*;
use std::collections::HashMap;

fn eszkoz_csempe_kattint(pad: &mut FelsosavProba, sor_y: f32) {
    let menumagassag = pad.proba.app.global::<crate::MenuAllapot>().get_magassag();
    let y = menumagassag + 46.0 + 45.0 + sor_y + 32.0;
    pad.proba.kattint(59.0, y);
}

fn diavetites_vezerlokkel_lep(pad: &mut FelsosavProba) -> Result<(), String> {
    let helyek = Rc::new(std::cell::RefCell::new(HashMap::new()));
    let cel = Rc::clone(&helyek);
    let dia = pad.proba.app.global::<crate::DiavetitesAllapot>();
    dia.set_jelentsen(true);
    dia.on_megjelent(move |nev, _szoveg, x, y, szel, magas| {
        cel.borrow_mut()
            .insert(nev.to_string(), (x, y, szel, magas));
    });
    pad.proba.kattint(451.0, 52.0);
    pad.proba
        .varj("a Lejátszás megnyitja a diavetítést", |proba| {
            proba.app.global::<crate::DiavetitesAllapot>().get_nyitva()
                && helyek.borrow().contains_key("slideshowNextButton")
                && helyek.borrow().contains_key("slideshowExitButton")
        })?;
    let (x, y, szel, magas) = helyek.borrow()["slideshowNextButton"];
    pad.proba.kattint(x + szel / 2.0, y + magas / 2.0);
    pad.proba
        .varj("a diavetítés következő gombja lapoz", |proba| {
            proba
                .app
                .global::<crate::DiavetitesAllapot>()
                .get_aktualis_index()
                == 1
        })?;
    let (x, y, szel, magas) = helyek.borrow()["slideshowExitButton"];
    pad.proba.kattint(x + szel / 2.0, y + magas / 2.0);
    pad.proba.varj("a kilépés visszatér a képnézőbe", |proba| {
        !proba.app.global::<crate::DiavetitesAllapot>().get_nyitva()
    })
}

fn filmszalag_belyegkepek_betoltese(pad: &FelsosavProba) -> Result<(), String> {
    for (id, foto) in pad.fotok.iter().enumerate() {
        pad.proba
            .kezelo
            .eredmeny_kuldo()
            .send(Eredmeny::Belyegkep {
                id,
                foto: foto.clone(),
                kep: Some(Pixelek {
                    szel: 8,
                    mag: 8,
                    rgb: [90, 130, 170].repeat(64),
                }),
                szerkesztett: false,
            })
            .map_err(|hiba| hiba.to_string())?;
    }
    Ok(())
}

#[test]
fn a_nezett_kep_kek_kerete_a_kozepso_filmszalagcellan_latszik() -> Result<(), String> {
    nagy_vermu_proba(|| {
        let mut pad = FelsosavProba::uj("609-filmszalag-kek-keret")?;
        let ablak_szel = pad.proba.ablak.size().width as f32;
        let nav_x = (ablak_szel / 2.0 - 90.0).min(ablak_szel - 505.0).max(138.0);
        let kek = Rgb([0, 158, 255]);
        for magassag in [675, 680, 685] {
            pad.proba
                .ablak
                .set_size(slint::PhysicalSize::new(1000, magassag));
            let kep = pad.proba.rajzol();
            let menu_y = pad.proba.app.global::<crate::MenuAllapot>().get_magassag() as u32;
            let szalag_x = nav_x as u32 + 123;
            let aktualis_x = szalag_x + 3 * 31;
            let keret_y = menu_y + 9;
            let aktualis_kek = (aktualis_x..aktualis_x + 28)
                .filter(|&x| *kep.get_pixel(x, keret_y) == kek)
                .count();
            let szomszed_kek = (szalag_x + 2 * 31..szalag_x + 2 * 31 + 28)
                .filter(|&x| *kep.get_pixel(x, keret_y) == kek)
                .count();
            assert!(
                aktualis_kek >= 20,
                "{magassag}px magas ablakban a kék keret a nézett kép középső cellájának felső élén legyen: {aktualis_kek} pixel",
            );
            assert_eq!(
                szomszed_kek, 0,
                "{magassag}px magas ablakban a szomszédos cella ne kapja meg a keretet",
            );

            if magassag == 680 {
                let cel = image::imageops::crop_imm(&kep, aktualis_x, keret_y, 28, 28).to_image();
                let mut keret_nelkul = cel.clone();
                for pixel in keret_nelkul.pixels_mut() {
                    if *pixel == kek || *pixel == Rgb([212, 212, 212]) {
                        *pixel = Rgb([226, 226, 226]);
                    }
                }
                let rontas = crate::kepernyokep::kepek_osszevetese(&keret_nelkul, &cel, 64)?;
                assert!(
                    rontas.eltero_arany() >= 0.05,
                    "a kék keret törlése azonos 64-es küszöbbel és teljes cellaterülettel legyen piros: {}/{}",
                    rontas.eltero_pixel,
                    rontas.osszes_pixel,
                );
            }
        }
        Ok(())
    })
}

#[test]
fn a_filmszalag_belyegkepe_lenyomaskor_picasapy_szerint_sotetedik() -> Result<(), String> {
    nagy_vermu_proba(|| {
        let mut pad = FelsosavProba::uj("609-filmszalag-nyomas")?;
        pad.kovetkezo(1)?;
        filmszalag_belyegkepek_betoltese(&pad)?;
        pad.proba.varj("a filmszalag képei betöltődnek", |proba| {
            let cellak = proba.app.get_nezo_filmszalag();
            (0..cellak.row_count()).all(|i| {
                cellak
                    .row_data(i)
                    .is_some_and(|cella| cella.id < 0 || cella.van)
            })
        })?;

        let menu_y = pad.proba.app.global::<crate::MenuAllapot>().get_magassag();
        let x = 410.0 + 123.0 + 4.0 * 31.0 + 14.0;
        let y = menu_y + 23.0;
        let nyugalmi = *pad.proba.rajzol().get_pixel(x as u32, y as u32);
        egeret_lenyom(&pad.proba, x, y);
        let lenyomott = *pad.proba.rajzol().get_pixel(x as u32, y as u32);
        assert!(
            lenyomott
                .0
                .iter()
                .zip(nyugalmi.0)
                .all(|(utana, elotte)| utana + 10 < elotte),
            "a bélyegkép nyomott rétege sötétítsen: nyugalmi={nyugalmi:?}, lenyomott={lenyomott:?}",
        );
        egeret_felenged(&pad.proba, x, y);
        Ok(())
    })
}

#[test]
fn az_azonos_foto_regi_azonositoju_belyegkepe_frissiti_a_filmszalagot() -> Result<(), String> {
    nagy_vermu_proba(|| {
        let mut pad = FelsosavProba::uj("609-filmszalag-regi-azonosito")?;
        let mut mappak = pad.proba.kezelo.allapot.borrow().konyvtar_pillanatkep();
        mappak[0].fotok.remove(0);
        pad.proba.kezelo.valtozasok_erkeztek(
            &pad.proba.app,
            pr_scan::Valtozasok::default(),
            mappak,
        );
        let regi = pad.proba.app.get_nezo_filmszalag();
        assert!(
            (0..regi.row_count()).any(|i| regi.row_data(i).is_some_and(|cella| cella.id == 3)),
            "a régi negyedik kép az új azonosítójával a filmszalag cellája",
        );
        pad.proba
            .kezelo
            .eredmeny_kuldo()
            .send(Eredmeny::Belyegkep {
                id: 4,
                foto: pad.fotok[4].clone(),
                kep: Some(Pixelek {
                    szel: 8,
                    mag: 8,
                    rgb: [220, 30, 40].repeat(64),
                }),
                szerkesztett: false,
            })
            .map_err(|hiba| hiba.to_string())?;
        pad.proba.kezelo.utem(&pad.proba.app);
        let uj = pad.proba.app.get_nezo_filmszalag();
        let cella = (0..uj.row_count())
            .filter_map(|i| uj.row_data(i))
            .find(|cella| cella.id == 3)
            .ok_or("nincs meg a kép cellája")?;
        let kep = cella.kep.to_rgb8().ok_or("nincs bélyegkép a cellában")?;
        assert!(
            cella.van && kep.as_bytes().starts_with(&[220, 30, 40]),
            "a háttérből késve érkező bélyegkép a fotó új azonosítójú celláját frissítse",
        );
        // ugyanakkora, de más tartalmú kép is lecseréli a régit
        pad.proba
            .kezelo
            .eredmeny_kuldo()
            .send(Eredmeny::Belyegkep {
                id: 3,
                foto: pad.fotok[4].clone(),
                kep: Some(Pixelek {
                    szel: 8,
                    mag: 8,
                    rgb: [10, 200, 90].repeat(64),
                }),
                szerkesztett: false,
            })
            .map_err(|hiba| hiba.to_string())?;
        pad.proba.kezelo.utem(&pad.proba.app);
        let csere = (0..uj.row_count())
            .filter_map(|i| uj.row_data(i))
            .find(|cella| cella.id == 3)
            .and_then(|cella| cella.kep.to_rgb8())
            .ok_or("a csere után nincs bélyegkép a cellában")?;
        assert!(csere.as_bytes().starts_with(&[10, 200, 90]));
        Ok(())
    })
}

#[test]
fn a_nezo_megnyitasakor_a_fomenu_cimei_egyszer_jeleznek() -> Result<(), String> {
    nagy_vermu_proba(|| {
        let mut pad = FelsosavProba::uj("609-nezo-egy-menusor")?;
        let jelentett = Rc::new(std::cell::RefCell::new(Vec::new()));
        let cel = Rc::clone(&jelentett);
        let menu = pad.proba.app.global::<crate::MenuAllapot>();
        menu.on_megjelent(
            move |panel, sorszam, _szoveg, _bill, _x, _y, _szel, _magas| {
                if panel == -1 {
                    cel.borrow_mut().push(sorszam);
                }
            },
        );
        let vart = menu.get_cimek().row_count();
        menu.set_jelentsen(true);
        let hatarido = std::time::Instant::now() + std::time::Duration::from_secs(3);
        let mut valtozas = std::time::Instant::now();
        let mut elozoleg = 0;
        while std::time::Instant::now() < hatarido {
            slint::platform::update_timers_and_animations();
            let _ = pad.proba.rajzol();
            let most = jelentett.borrow().len();
            if most != elozoleg {
                elozoleg = most;
                valtozas = std::time::Instant::now();
            } else if most >= vart
                && std::time::Instant::now().duration_since(valtozas)
                    > std::time::Duration::from_millis(25)
            {
                break;
            }
            std::thread::sleep(std::time::Duration::from_millis(2));
        }
        assert_eq!(
            jelentett.borrow().len(),
            vart,
            "a képnéző nyitva tartása alatt minden főmenücím pontosan egyszer rajzolódjon ki",
        );
        Ok(())
    })
}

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
fn nyomva_tartott_nyil_lecsusztatva_ismetel() -> Result<(), String> {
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
        // határidős várakozás: terhelt gépen egy rajzolás is tarthat száz ezredmásodpercekig
        let ismetles_hatarideje = std::time::Instant::now() + std::time::Duration::from_secs(3);
        while pad.proba.kezelo.allapot.borrow().nezett.unwrap_or(0) <= 1
            && std::time::Instant::now() < ismetles_hatarideje
        {
            pad.idofuttatas(std::time::Duration::from_millis(50));
        }
        assert!(
            pad.proba.kezelo.allapot.borrow().nezett.unwrap_or(0) > 1,
            "a gombról lenyomva lecsúszó mutató mellett is ismételjen a PicasaPy szerint",
        );
        // A gomb területén kívül felengedve az ismétlés megáll.
        pad.proba
            .app
            .window()
            .dispatch_event(slint::platform::WindowEvent::PointerReleased {
                position: slint::LogicalPosition::new(700.0, 52.0),
                button: slint::platform::PointerEventButton::Left,
            });
        pad.idofuttatas(std::time::Duration::from_millis(150));
        let felengedeskori = pad.proba.kezelo.allapot.borrow().nezett;
        pad.idofuttatas(std::time::Duration::from_millis(400));
        assert_eq!(
            pad.proba.kezelo.allapot.borrow().nezett,
            felengedeskori,
            "a területen kívül felengedett nyíl ismétlése álljon meg",
        );
        // Diavetítés nyitásakor elveszett felengedés sem lapoz tovább.
        let lenyomas_elott = pad.proba.kezelo.allapot.borrow().nezett;
        pad.proba
            .app
            .window()
            .dispatch_event(slint::platform::WindowEvent::PointerPressed {
                position: pont,
                button: slint::platform::PointerEventButton::Left,
            });
        assert_eq!(
            pad.proba.kezelo.allapot.borrow().nezett,
            lenyomas_elott.map(|id| id + 1),
            "a nyíl a lenyomásra lépjen, még a diavetítés nyitása előtt",
        );
        // Valódi Ctrl+4 billentyű nyitja a diavetítést.
        let ablak = pad.proba.app.window();
        let ctrl: slint::SharedString = slint::platform::Key::Control.into();
        ablak.dispatch_event(slint::platform::WindowEvent::KeyPressed { text: ctrl.clone() });
        ablak.dispatch_event(slint::platform::WindowEvent::KeyPressed {
            text: slint::SharedString::from("4"),
        });
        ablak.dispatch_event(slint::platform::WindowEvent::KeyReleased {
            text: slint::SharedString::from("4"),
        });
        ablak.dispatch_event(slint::platform::WindowEvent::KeyReleased { text: ctrl });
        pad.proba.kezelo.utem(&pad.proba.app);
        pad.proba
            .varj("a diavetítés megnyitása billentyűvel", |proba| {
                proba.app.global::<crate::DiavetitesAllapot>().get_nyitva()
            })?;
        let nyitaskori = pad.proba.kezelo.allapot.borrow().nezett;
        pad.idofuttatas(std::time::Duration::from_millis(600));
        assert_eq!(
            pad.proba.kezelo.allapot.borrow().nezett,
            nyitaskori,
            "diavetítés alatt a tartott nyíl ne lapozzon tovább",
        );
        Ok(())
    })
}

#[test]
fn lapozas_fuggo_retuscelpont_utan_a_retus_nyitva_marad() -> Result<(), String> {
    nagy_vermu_proba(|| {
        let mut pad = FelsosavProba::uj("609-retus-lapozas")?;
        eszkoz_csempe_kattint(&mut pad, 128.0);
        pad.proba
            .varj("a Retusálás felületi gombja megnyit", |proba| {
                proba.app.get_szerkeszto_allapot().aktiv_eszkoz.as_str() == "retouch"
            })?;
        pad.proba.kattint(500.0, 300.0);
        pad.proba
            .varj("a retusálási célpont megjelölése", |proba| {
                proba.app.get_szerkeszto_allapot().retouch_cel_van
            })?;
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
        eszkoz_csempe_kattint(&mut pad, 0.0);
        pad.proba.varj("a Vágás felületi gombja megnyit", |proba| {
            proba.app.get_szerkeszto_allapot().aktiv_eszkoz.as_str() == "crop"
        })?;
        {
            let vagas = pad.proba.app.global::<crate::VagasAllapot>();
            vagas.set_sel_bal(0.2);
            vagas.set_sel_felso(0.2);
            vagas.set_sel_szel(0.5);
            vagas.set_sel_mag(0.5);
            vagas.set_sel_van(true);
        }
        diavetites_vezerlokkel_lep(&mut pad)?;
        assert!(
            !pad.proba.app.global::<crate::VagasAllapot>().get_sel_van(),
            "a diavetítésből kilépés a Vágás kijelölését azonnal ürítse",
        );
        pad.proba
            .varj("az új kép szerkesztőjének betöltése", |proba| {
                proba.kezelo.allapot.borrow().nezett == Some(1)
                    && proba.app.get_szerkeszto_allapot().szerkesztheto
            })?;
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
        eszkoz_csempe_kattint(&mut pad, 128.0);
        pad.proba
            .varj("a Retusálás felületi gombja megnyit", |proba| {
                proba.app.get_szerkeszto_allapot().aktiv_eszkoz.as_str() == "retouch"
            })?;
        foto_iras(
            &pad.fotok[1].ut,
            &RgbImage::from_pixel(800, 600, Rgb([120, 80, 40])),
            ImageFormat::Jpeg,
        )?;
        diavetites_vezerlokkel_lep(&mut pad)?;
        pad.proba.varj(
            "az új kép retusálási nagyítása betöltődik",
            |proba| {
                let allapot = proba.app.get_szerkeszto_allapot();
                proba.kezelo.allapot.borrow().nezett == Some(1)
                    && allapot.szerkesztheto
                    && allapot.forras_szel == 800
                    && allapot.forras_mag == 600
            },
        )?;
        assert_eq!(pad.proba.kezelo.allapot.borrow().nezett, Some(1));
        assert_eq!(
            pad.proba.app.get_szerkeszto_allapot().aktiv_eszkoz.as_str(),
            "retouch",
            "a retusálóeszköz maradjon nyitva diavetítés után",
        );
        let zoom = f64::from(pad.proba.app.get_szerkeszto_allapot().retouch_nagyitas);
        assert!(
            (zoom - 451.0 / 600.0).abs() < 0.01,
            "a 800x600-as új képhez a Retusálás nagyítását újra kell mérni: {zoom}",
        );
        Ok(())
    })
}

#[test]
fn rejtett_nezett_kepnel_a_filmszalag_es_a_nyilak_megmaradnak() -> Result<(), String> {
    nagy_vermu_proba(|| {
        let mut pad = FelsosavProba::uj("718-rejtett-nezett")?;
        pad.kovetkezo(1)?;
        pad.kovetkezo(2)?;
        // Két mappa: az első három kép az első, a többi a második
        // mappában áll, így a második kép az első mappa utolsó képe.
        {
            let mut allapot = pad.proba.kezelo.allapot.borrow_mut();
            let mut masodik = allapot.mappak[0].clone();
            allapot.mappak[0].tartomany.db = 3;
            masodik.tartomany.elso = 3;
            masodik.tartomany.db = 2;
            allapot.mappak.push(masodik);
        }
        // Lapozás után a csempe csak a betöltött képen kattintható.
        pad.proba.varj("a lapozott kép szerkesztője", |proba| {
            proba.app.get_szerkeszto_allapot().szerkesztheto
        })?;
        // Nyitott Vágás mellett a helyettes megnyitása a lapozás
        // eszközlezárásával történik.
        eszkoz_csempe_kattint(&mut pad, 0.0);
        pad.proba.varj("a Vágás megnyitása", |proba| {
            proba.app.get_szerkeszto_allapot().aktiv_eszkoz.as_str() == "crop"
        })?;
        pad.proba
            .app
            .global::<crate::VagasAllapot>()
            .set_sel_van(true);
        {
            let mut allapot = pad.proba.kezelo.allapot.borrow_mut();
            allapot.rejtettek_beallit([pad.fotok[2].ut.clone()].into_iter().collect());
        }
        crate::felulet::nezo_felulet::filmszalag_frissites(
            &pad.proba.app,
            &pad.proba.kezelo.allapot,
        );
        // Futó PicasaPy mérése: a sorszám marad, így mappa végén a
        // következő mappa első képe kerül a nézőbe.
        pad.proba.varj("a helyettesítő kép megnyitása", |proba| {
            proba.kezelo.allapot.borrow().nezett == Some(3)
        })?;
        assert_eq!(
            pad.cella_idk(),
            vec![-1, -1, -1, 3, 4, -1, -1],
            "a helyettesítő kép középen álljon, a második mappa képeivel",
        );
        let kozepso = pad
            .proba
            .app
            .get_nezo_filmszalag()
            .row_data(3)
            .ok_or("a középső cella hiányzik")?;
        // A bélyegkép a háttérben érkezik, ezért a `van` itt még hamis is lehet.
        assert!(
            kozepso.aktualis && kozepso.id == 3,
            "a középső cella a helyettesítő kép legyen"
        );
        assert!(
            !pad.proba.app.global::<crate::VagasAllapot>().get_sel_van(),
            "a helyettes megnyitása ürítse a Vágás kijelölését",
        );
        // A szerkesztő az új képet kapja, nem a régit.
        let uj_ut = pad.fotok[3].ut.clone();
        pad.proba.varj("a szerkesztő az új képet kapja", |proba| {
            proba.kezelo.szerkeszto.borrow().foto_ut() == Some(uj_ut.as_path())
        })?;
        assert_eq!(pad.proba.kezelo.allapot.borrow().nezo_szomszed(-1), None);
        assert_eq!(pad.proba.kezelo.allapot.borrow().nezo_szomszed(1), Some(4));
        // Az utolsó kép elrejtése után a mérés szerint a sorszám a
        // tartományon kívül marad: a nagy kép marad, a sáv üres.
        pad.kovetkezo(4)?;
        {
            let mut allapot = pad.proba.kezelo.allapot.borrow_mut();
            allapot.rejtettek_beallit(
                [pad.fotok[2].ut.clone(), pad.fotok[4].ut.clone()]
                    .into_iter()
                    .collect(),
            );
        }
        crate::felulet::nezo_felulet::filmszalag_frissites(
            &pad.proba.app,
            &pad.proba.kezelo.allapot,
        );
        assert_eq!(pad.proba.kezelo.allapot.borrow().nezett, Some(4));
        assert_eq!(
            pad.cella_idk(),
            vec![-1, -1, -1, -1, -1, -1, -1],
            "az utolsó kép elrejtése után a sáv üres legyen",
        );
        // A PicasaPy a tartományon kívüli sorszámról egyik irányba sem lép.
        assert_eq!(
            pad.proba.kezelo.allapot.borrow().nezo_szomszed(-1),
            None,
            "eltűnt utolsó képről balra sem lehet lépni"
        );
        assert_eq!(pad.proba.kezelo.allapot.borrow().nezo_szomszed(1), None);
        Ok(())
    })
}
