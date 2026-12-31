use super::super::Proba;
use crate::felulet_generalt::ImportalasAllapot;
use crate::felulet_generalt::CimkePanelAllapot;
use crate::{MenuAllapot, TulajdonsagAllapot};
use slint::platform::{Key, PointerEventButton, WindowEvent};
use slint::{ComponentHandle, LogicalPosition, Model, Rgb8Pixel, SharedString};
use std::collections::HashMap;
use std::fs;
use std::path::PathBuf;
use std::time::{Duration, Instant};

#[test]
fn a_cimkek_menu_valodi_kattintasa_megnyitja_a_jobb_fiokot() -> Result<(), String> {
    let mut proba = Proba::uj_gyorstarral(680, PathBuf::from(".tmp/973-cimkek"))?;
    proba.menupont_kattintas("menuView", "menuViewTags")?;
    proba.kezelo.utem(&proba.app);
    assert!(
        proba.app.global::<TulajdonsagAllapot>().get_nyitva(),
        "a Címkék menüpontnak a jobb oldali fiókot kell megnyitnia"
    );
    Ok(())
}

#[test]
fn ctrl_t_valodi_billentyuesemenye_nyitja_es_zarja_a_cimkefiotkot() -> Result<(), String> {
    let mut proba = Proba::uj_gyorstarral(680, PathBuf::from(".tmp/973-cimkek"))?;
    ctrl_t(&mut proba);
    assert!(proba.app.global::<TulajdonsagAllapot>().get_nyitva());
    assert_eq!(proba.app.global::<TulajdonsagAllapot>().get_lap(), "tags");
    ctrl_t(&mut proba);
    assert!(!proba.app.global::<TulajdonsagAllapot>().get_nyitva());
    Ok(())
}

#[test]
fn a_cimkepanel_a_kozos_es_reszleges_cimkeket_mutatja() -> Result<(), String> {
    let mut proba = Proba::uj_gyorstarral(680, PathBuf::from(".tmp/973-cimkek"))?;
    proba.kep_kattintas(0, &[])?;
    proba.kep_kattintas(1, &[Key::Control])?;
    let allapot = pr_index::AllapotAdat {
        cimkek: vec!["tenger".to_owned(), "hegy".to_owned()],
        kulcsszavak: Some("tenger,hegy".to_owned()),
        ..Default::default()
    };
    let masik = pr_index::AllapotAdat {
        cimkek: vec!["tenger".to_owned()],
        kulcsszavak: Some("tenger".to_owned()),
        ..Default::default()
    };
    proba.kezelo.allapot.borrow_mut().felirat_adatok_beallit(HashMap::from([
        ("album/0.jpg".into(), allapot),
        ("album/1.jpg".into(), masik),
    ]));
    proba.menupont_kattintas("menuView", "menuViewTags")?;
    let panel = proba.app.global::<CimkePanelAllapot>();
    for _ in 0..60 {
        proba.kezelo.utem(&proba.app);
        if panel.get_adat_betoltve() {
            break;
        }
        std::thread::sleep(std::time::Duration::from_millis(50));
    }
    let sorok = panel.get_cimkek();
    let cimkek: Vec<_> = (0..sorok.row_count())
        .filter_map(|sor| sorok.row_data(sor))
        .map(|sor| (sor.szoveg.to_string(), sor.darab))
        .collect();
    assert_eq!(cimkek, [("tenger".to_owned(), 2), ("hegy".to_owned(), 1)]);
    Ok(())
}

#[test]
fn cimke_ures_figyelmeztetes_es_hozzaadas_valodi_billentyuvel() -> Result<(), String> {
    let mappa = PathBuf::from(".tmp")
        .join("973-cimke-esemeny")
        .join(std::process::id().to_string());
    let _orzo = MappaOrzo(mappa.clone());
    fs::create_dir_all(&mappa).map_err(|hiba| hiba.to_string())?;

    for magassag in [675, 680, 685] {
        let gyoker = mappa.join(magassag.to_string());
        let album = gyoker.join("album");
        fs::create_dir_all(&album).map_err(|hiba| hiba.to_string())?;
        let foto = album.join("0.jpg");
        image::RgbImage::from_pixel(32, 24, image::Rgb([48, 96, 144]))
            .save(&foto)
            .map_err(|hiba| hiba.to_string())?;

        let mut proba = Proba::uj_gyorstarral(magassag, gyoker.join("beallitasok"))?;
        proba.kezelo.allapot.borrow_mut().fotok[0].ut = foto.clone();
        proba.kep_kattintas(0, &[])?;
        proba.menupont_kattintas("menuView", "menuViewTags")?;
        varj_panelre(&mut proba, |proba| {
            proba.app.global::<CimkePanelAllapot>().get_adat_betoltve()
        })
        .map_err(|hiba| format!("a panel adatbetöltése: {hiba}"))?;

        let fejlec = proba.app.global::<MenuAllapot>().get_magassag() + 35.0;
        kattint(&proba, 800.0, fejlec + 52.0, PointerEventButton::Left);
        billentyu(&proba, Key::Return.into());
        proba.kezelo.utem(&proba.app);
        assert!(
            proba.app.global::<CimkePanelAllapot>().get_ures_ablak(),
            "Enterre jelenjen meg az üres címke figyelmeztetése"
        );
        kattint(
            &proba,
            673.0,
            (magassag as f32 - 190.0) / 2.0 + 166.5,
            PointerEventButton::Left,
        );
        proba.kezelo.utem(&proba.app);
        assert!(!proba.app.global::<CimkePanelAllapot>().get_ures_ablak());

        kattint(&proba, 800.0, fejlec + 52.0, PointerEventButton::Left);
        for jel in "probe973".chars() {
            billentyu(&proba, SharedString::from(jel.to_string()));
        }
        assert_eq!(proba.app.global::<CimkePanelAllapot>().get_beirt(), "probe973");
        billentyu(&proba, Key::Return.into());
        proba.kezelo.utem(&proba.app);
        varj_panelre(&mut proba, |proba| {
            proba
                .kezelo
                .allapot
                .borrow()
                .felirat_adatok()
                .get(foto.as_os_str())
                .is_some_and(|adat| adat.cimkek.iter().any(|cimke| cimke == "probe973"))
        })
        .map_err(|hiba| format!("a címke hozzáadása: {hiba}"))?;
        let fajl = fs::read(&foto).map_err(|hiba| hiba.to_string())?;
        assert_eq!(pr_index::iptc::olvas(&fajl).kulcsszavak, ["probe973"]);
    }
    Ok(())
}

#[test]
fn cimkesor_valodi_kattintasa_iptcbol_es_indexbol_torol() -> Result<(), String> {
    let mappa = PathBuf::from(".tmp")
        .join("973-cimke-torles")
        .join(std::process::id().to_string());
    let _orzo = MappaOrzo(mappa.clone());
    fs::create_dir_all(&mappa).map_err(|hiba| hiba.to_string())?;
    for magassag in [675, 680, 685] {
        let gyoker = mappa.join(magassag.to_string());
        let album = gyoker.join("album");
        fs::create_dir_all(&album).map_err(|hiba| hiba.to_string())?;
        let foto = album.join("0.jpg");
        image::RgbImage::from_pixel(32, 24, image::Rgb([48, 96, 144]))
            .save(&foto)
            .map_err(|hiba| hiba.to_string())?;
        let bajtok = fs::read(&foto).map_err(|hiba| hiba.to_string())?;
        let bajtok = pr_index::iptc::kulcsszavak_beirva(&bajtok, &["probe973".to_owned()])
            .ok_or("nem írható a próbacímke az IPTC-be")?;
        fs::write(&foto, bajtok).map_err(|hiba| hiba.to_string())?;

        let mut proba = Proba::uj_gyorstarral(magassag, gyoker.join("beallitasok"))?;
        proba.kezelo.allapot.borrow_mut().fotok[0].ut = foto.clone();
        proba
            .kezelo
            .allapot
            .borrow_mut()
            .felirat_adatok_beallit(HashMap::from([(
                foto.as_os_str().to_owned(),
                pr_index::AllapotAdat {
                    cimkek: vec!["probe973".to_owned()],
                    kulcsszavak: Some("probe973".to_owned()),
                    ..Default::default()
                },
            )]));
        proba.kep_kattintas(0, &[])?;
        proba.menupont_kattintas("menuView", "menuViewTags")?;
        varj_panelre(&mut proba, |proba| {
            proba.app.global::<CimkePanelAllapot>().get_adat_betoltve()
        })
        .map_err(|hiba| format!("a törlés előtti panelbetöltés: {hiba}"))?;
        assert_eq!(
            proba.app.global::<CimkePanelAllapot>().get_cimkek().row_count(),
            1,
            "egy címkesornak látszania kell a törlés előtt"
        );

        let y = proba.app.global::<MenuAllapot>().get_magassag() + 35.0 + 122.0;
        proba.app.window().dispatch_event(WindowEvent::PointerMoved {
            position: LogicalPosition::new(975.0, y),
        });
        let kep = rajzol(&mut proba);
        let torlogomb = kep[y as usize * 1000 + 975];
        assert!(
            torlogomb.r > 180 && torlogomb.g < 120 && torlogomb.b < 100,
            "a mért sor törlőgombja nem lett hover állapotú: {torlogomb:?}"
        );
        kattint(&proba, 975.0, y, PointerEventButton::Left);
        proba.kezelo.utem(&proba.app);
        varj_panelre(&mut proba, |proba| {
            proba
                .kezelo
                .allapot
                .borrow()
                .felirat_adatok()
                .get(foto.as_os_str())
                .is_some_and(|adat| adat.cimkek.is_empty())
        })?;
        let bajtok = fs::read(&foto).map_err(|hiba| hiba.to_string())?;
        assert!(pr_index::iptc::olvas(&bajtok).kulcsszavak.is_empty());
    }
    Ok(())
}

struct MappaOrzo(PathBuf);

impl Drop for MappaOrzo {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

fn varj_panelre(proba: &mut Proba, kesz: impl Fn(&Proba) -> bool) -> Result<(), String> {
    let hatarido = Instant::now() + Duration::from_secs(3);
    while Instant::now() < hatarido {
        proba.kezelo.utem(&proba.app);
        if kesz(proba) {
            return Ok(());
        }
        std::thread::sleep(Duration::from_millis(20));
    }
    Err("a címke-panel művelet nem készült el 3 másodpercen belül".to_owned())
}

fn kattint(proba: &Proba, x: f32, y: f32, gomb: PointerEventButton) {
    let hely = LogicalPosition::new(x, y);
    let ablak = proba.app.window();
    ablak.dispatch_event(WindowEvent::PointerMoved { position: hely });
    ablak.dispatch_event(WindowEvent::PointerPressed { position: hely, button: gomb });
    ablak.dispatch_event(WindowEvent::PointerReleased { position: hely, button: gomb });
}

fn billentyu(proba: &Proba, szoveg: SharedString) {
    let ablak = proba.app.window();
    ablak.dispatch_event(WindowEvent::KeyPressed { text: szoveg.clone() });
    ablak.dispatch_event(WindowEvent::KeyReleased { text: szoveg });
}

#[test]
fn menu_es_fejlec_kattintas_nezo_alt_enter_nyitja_zarja_a_panelt() -> Result<(), String> {
    let mut proba = Proba::uj_gyorstarral(680, PathBuf::from(".tmp/905-fiok"))?;
    proba.kep_kattintas(0, &[])?;
    let _ = rajzol(&mut proba);
    let teljes_racs = proba.app.get_racs_szelesseg();

    proba.menupont_kattintas("menuView", "menuViewProperties")?;
    assert!(proba.app.global::<TulajdonsagAllapot>().get_nyitva());
    let _ = rajzol(&mut proba);
    assert_eq!(
        proba.app.get_racs_szelesseg(),
        teljes_racs - 280.0,
        "a PicasaPy-ban a rács a fiók mellé húzódik össze, nem alá"
    );

    let felso = proba.app.global::<MenuAllapot>().get_magassag() + 35.0;
    proba.kattint(987.0, felso + 15.0, &[]);
    assert!(!proba.app.global::<TulajdonsagAllapot>().get_nyitva());
    let (x, y) = proba.cella_kozepe(0)?;
    proba.dupla_kattintas(x, y);
    assert!(
        proba.app.get_nezo_nyitva(),
        "a valódi dupla kattintás nyissa meg a nézőt"
    );

    let teljes_kepterulet = proba.app.get_nezo_kepterulet_szel();
    alt_enter(&mut proba);
    assert!(proba.app.global::<TulajdonsagAllapot>().get_nyitva());
    assert_eq!(
        proba.app.get_nezo_kepterulet_szel(),
        teljes_kepterulet - 210.0,
        "a néző képterülete a 210 px-es panel mellé húzódik össze"
    );

    let meret = proba.ablak.size();
    proba.ablak.request_redraw();
    let mut puffer = vec![Rgb8Pixel::default(); 1000 * meret.height as usize];
    proba.ablak.draw_if_needed(|rajzolo| {
        rajzolo.render(&mut puffer, 1000);
    });
    let panelen_kivuli_pont = puffer[80 * 1000 + 760];
    assert_ne!(
        panelen_kivuli_pont,
        Rgb8Pixel::new(243, 243, 243),
        "a 210 px-es nézőpanel bal széle x=790; x=760 a nézőterület része"
    );
    alt_enter(&mut proba);
    assert!(!proba.app.global::<TulajdonsagAllapot>().get_nyitva());
    Ok(())
}

#[test]
fn kijelolesvaltas_frissit_es_elavult_tulajdonsagot_elutasit() -> Result<(), String> {
    let mut proba = Proba::uj_gyorstarral(680, PathBuf::from(".tmp/905-fiok"))?;
    proba.kep_kattintas(0, &[])?;
    proba.menupont_kattintas("menuView", "menuViewProperties")?;
    assert_eq!(
        proba.app.global::<TulajdonsagAllapot>().get_fajl_cim(),
        "0.jpg tulajdonságai:"
    );

    proba.kep_kattintas(1, &[])?;
    proba.kezelo.utem(&proba.app);
    assert_eq!(
        proba.app.global::<TulajdonsagAllapot>().get_fajl_cim(),
        "1.jpg tulajdonságai:"
    );

    // a régi kérés ugyanarra a képre, és a mostani kérés egy másik képre is elavult
    let mostani = proba.kezelo.tulajdonsag.keres_id;
    for (keres_id, ut) in [(mostani - 1, "album/1.jpg"), (mostani, "album/0.jpg")] {
        proba
            .kezelo
            .eredmeny_ki
            .send(crate::munkasok::Eredmeny::Tulajdonsagok {
                keres_id,
                foto_ut: PathBuf::from(ut),
                sorok: vec![("Hely".to_owned(), "ELAVULT".to_owned())],
            })
            .map_err(|hiba| hiba.to_string())?;
    }
    proba.kezelo.utem(&proba.app);
    assert_eq!(
        proba.app.global::<TulajdonsagAllapot>().get_fajl_cim(),
        "1.jpg tulajdonságai:"
    );
    assert!(!proba
        .app
        .global::<TulajdonsagAllapot>()
        .get_sorok()
        .iter()
        .any(|sor| sor.ertek == "ELAVULT"));
    Ok(())
}

// a sorok cseréje után a kirajzolás a Slint részleges rajzolójában pánikolt
#[test]
fn uj_sorok_kirajzolasa_a_nyitott_panelen_nem_panikol() -> Result<(), String> {
    let mut proba = Proba::uj_gyorstarral(680, PathBuf::from(".tmp/905-fiok"))?;
    proba.kep_kattintas(0, &[])?;
    proba.menupont_kattintas("menuView", "menuViewProperties")?;
    for kep in [0, 1, 0] {
        proba.kep_kattintas(kep, &[])?;
        // az első kirajzolás még az üres listát, a későbbiek a megérkezett sorokat látják
        for _ in 0..500 {
            let _ = rajzol(&mut proba);
            let panel = proba.app.global::<TulajdonsagAllapot>();
            if panel.get_sorok().row_count() > 0 {
                break;
            }
            std::thread::sleep(std::time::Duration::from_millis(10));
        }
        let _ = rajzol(&mut proba);
        let panel = proba.app.global::<TulajdonsagAllapot>();
        assert!(panel.get_sorok().row_count() > 0, "{kep}. kép: nincs sor");
    }
    Ok(())
}

// a PicasaPy menüpontja (`valtsFiokLapot`) a már nyitott panelt nyitva hagyja
#[test]
fn a_menupont_ujra_valasztva_nyitva_hagyja_a_panelt() -> Result<(), String> {
    let mut proba = nyitott_panel()?;
    for (menu, pont) in [
        ("menuView", "menuViewProperties"),
        ("menuPicture", "menuPictureProperties"),
    ] {
        proba.menupont_kattintas(menu, pont)?;
        proba.kezelo.utem(&proba.app);
        assert!(
            proba.app.global::<TulajdonsagAllapot>().get_nyitva(),
            "{pont}"
        );
    }
    Ok(())
}

#[test]
fn a_keson_erkezo_kulcsszavak_megjelennek_a_nyitott_panelen() -> Result<(), String> {
    let mut proba = nyitott_panel()?;
    let panel = proba.app.global::<TulajdonsagAllapot>();
    assert_eq!(panel.get_kulcsszavak(), "");
    for kulcsszo in ["tenger", "hegy"] {
        let adat = pr_index::AllapotAdat {
            kulcsszavak: Some(kulcsszo.to_owned()),
            ..Default::default()
        };
        let _ = proba
            .kezelo
            .allapot
            .borrow_mut()
            .felirat_adatok_beallit(HashMap::from([("album/0.jpg".into(), adat)]));
        proba.kezelo.utem(&proba.app);
        assert_eq!(panel.get_kulcsszavak(), kulcsszo);
    }
    Ok(())
}

// a PicasaPy `selectedIndex`-e a leválasztott képen marad
#[test]
fn ctrl_kattintassal_levalasztott_kep_adata_a_panelen_marad() -> Result<(), String> {
    let mut proba = nyitott_panel()?;
    proba.kep_kattintas(0, &[Key::Control])?;
    proba.kezelo.utem(&proba.app);
    assert_eq!(proba.app.get_kijelolt_db(), 0);
    let panel = proba.app.global::<TulajdonsagAllapot>();
    assert!(panel.get_van_kijeloles());
    assert_eq!(panel.get_fajl_cim(), "0.jpg tulajdonságai:");
    Ok(())
}

#[test]
fn uj_kepnel_a_lista_az_elejere_ugrik() -> Result<(), String> {
    let mut proba = nyitott_panel()?;
    let _ = rajzol(&mut proba);
    proba.app.global::<TulajdonsagAllapot>().set_gorgetes(-40.0);
    slint::platform::update_timers_and_animations();
    proba.kep_kattintas(1, &[])?;
    proba.kezelo.utem(&proba.app);
    slint::platform::update_timers_and_animations();
    assert_eq!(proba.app.global::<TulajdonsagAllapot>().get_gorgetes(), 0.0);
    Ok(())
}

// a PicasaPy `WrapAtWordBoundaryOrAnywhere` módja a szóköz nélküli útvonalat is tördeli
#[test]
fn a_hosszu_szokoz_nelkuli_utvonal_tobb_sorba_tordel() -> Result<(), String> {
    let mut proba = nyitott_panel()?;
    let _ = rajzol(&mut proba);
    let sor = |cimke: &str, ertek: String| crate::TulajdonsagSor {
        cimke: cimke.into(),
        ertek: ertek.into(),
    };
    let modell = proba.app.global::<TulajdonsagAllapot>().get_sorok();
    modell
        .as_any()
        .downcast_ref::<slint::VecModel<crate::TulajdonsagSor>>()
        .ok_or("a panel sorai nem VecModelben állnak")?
        .set_vec(vec![
            sor("Hely", "W".repeat(200)),
            sor("Fájlméret", "1 KB".to_owned()),
        ]);
    let kep = {
        proba.ablak.request_redraw();
        let mut puffer = vec![Rgb8Pixel::default(); 1000 * 680];
        proba.ablak.draw_if_needed(|rajzolo| {
            rajzolo.render(&mut puffer, 1000);
        });
        puffer
    };
    let utolso = (126..530)
        .rev()
        .find(|y| (730..980).any(|x| kep[y * 1000 + x].r < 100))
        .ok_or("nincs szöveg a panelen")?;
    assert!(utolso > 126 + 130, "az utolsó szövegsor: y={utolso}");
    Ok(())
}

#[test]
fn importalas_kozben_a_panel_nem_latszik() -> Result<(), String> {
    let mut proba = nyitott_panel()?;
    proba.app.global::<ImportalasAllapot>().set_nyitva(true);
    let nyitott = rajzol(&mut proba);
    proba.app.global::<TulajdonsagAllapot>().set_nyitva(false);
    let csukott = rajzol(&mut proba);
    let eltero = nyitott
        .iter()
        .zip(&csukott)
        .enumerate()
        .filter(|(i, (a, b))| i % 1000 >= 720 && a != b)
        .count();
    assert_eq!(eltero, 0, "a fiók az importálás panelje fölé rajzolódott");
    Ok(())
}

#[test]
fn a_nezo_paneljere_kattintva_nem_nyilik_a_nezo_menuje() -> Result<(), String> {
    let mut proba = nyitott_panel()?;
    let (x, y) = proba.cella_kozepe(0)?;
    proba.dupla_kattintas(x, y);
    assert!(proba.app.get_nezo_nyitva());
    let _ = rajzol(&mut proba);
    let menu_nyilt = |proba: &mut Proba, x: f32| {
        let position = LogicalPosition::new(x, 400.0);
        let button = PointerEventButton::Right;
        let ablak = proba.app.window();
        ablak.dispatch_event(WindowEvent::PointerMoved { position });
        ablak.dispatch_event(WindowEvent::PointerPressed { position, button });
        ablak.dispatch_event(WindowEvent::PointerReleased { position, button });
        proba.kezelo.utem(&proba.app);
        let menu = proba.app.global::<MenuAllapot>();
        let nyitva = menu.get_helyi_nyitva();
        menu.invoke_zarj();
        nyitva
    };
    assert!(!menu_nyilt(&mut proba, 900.0), "a panel fölött");
    assert!(menu_nyilt(&mut proba, 600.0), "a kép fölött");
    Ok(())
}

#[test]
fn csukott_panelnel_masik_kepre_valtva_a_lista_az_elejerol_indul() -> Result<(), String> {
    let mut proba = nyitott_panel()?;
    // a panel a rajzoláskor jön létre, előbb nem kattintható
    let _ = rajzol(&mut proba);
    proba.app.global::<TulajdonsagAllapot>().set_gorgetes(-40.0);
    let felso = proba.app.global::<MenuAllapot>().get_magassag() + 35.0;
    proba.kattint(987.0, felso + 15.0, &[]);
    assert!(!proba.app.global::<TulajdonsagAllapot>().get_nyitva());
    proba.kep_kattintas(1, &[])?;
    proba.menupont_kattintas("menuView", "menuViewProperties")?;
    proba.kezelo.utem(&proba.app);
    let _ = rajzol(&mut proba);
    let allapot = proba.app.global::<TulajdonsagAllapot>();
    assert!(allapot.get_nyitva());
    assert_eq!(allapot.get_gorgetes(), 0.0);
    Ok(())
}

#[test]
fn a_fejlec_gombjai_fole_allva_megjelenik_a_sugo() -> Result<(), String> {
    let mut proba = nyitott_panel()?;
    let felso = proba.app.global::<MenuAllapot>().get_magassag() + 35.0;
    let krem = |kep: &[Rgb8Pixel]| {
        let sorok = (felso as usize - 16)..(felso as usize + 4);
        sorok
            .flat_map(|y| (700..1000).map(move |x| y * 1000 + x))
            .filter(|&i| kep[i] == Rgb8Pixel::new(244, 241, 229))
            .count()
    };
    assert_eq!(krem(&rajzol(&mut proba)), 0);
    for x in [733.0, 987.0] {
        proba
            .app
            .window()
            .dispatch_event(WindowEvent::PointerMoved {
                position: LogicalPosition::new(x, felso + 15.0),
            });
        slint::platform::update_timers_and_animations();
        assert!(krem(&rajzol(&mut proba)) > 500, "x={x}");
    }
    Ok(())
}

// az eredeti Picasa a fájl helyét Hely, a kulcsszavakat Címkék néven mutatja,
// a címke már az adatsor előállítása közben így készül
#[test]
fn a_panel_cimkei_az_eredeti_picasa_feliratai() -> Result<(), String> {
    let mut proba = nyitott_panel()?;
    // a sorokat háttérszál olvassa, a menükattintás után megérkeznek
    for _ in 0..500 {
        let _ = rajzol(&mut proba);
        if proba
            .app
            .global::<TulajdonsagAllapot>()
            .get_sorok()
            .row_count()
            > 0
        {
            break;
        }
        std::thread::sleep(std::time::Duration::from_millis(10));
    }
    let cimkek: Vec<String> = proba
        .app
        .global::<TulajdonsagAllapot>()
        .get_sorok()
        .iter()
        .map(|sor| sor.cimke.to_string())
        .collect();
    assert_eq!(
        cimkek.first().map(String::as_str),
        Some("Hely"),
        "{cimkek:?}"
    );
    assert!(
        !cimkek
            .iter()
            .any(|cimke| cimke == "Fájl útvonala" || cimke == "Kulcsszavak"),
        "{cimkek:?}"
    );
    Ok(())
}

/// Kijelölés nélkül a szöveg a panel közepén áll, a futó PicasaPy képéhez mérve. A próba a szöveg
/// helyét méri, a betűk alakját nem: a PicasaPy dőlt betűje a beágyazott Open Sansban nincs meg.
#[test]
fn kijeloles_nelkul_a_szoveg_helye_a_picasapyval_egyezik() -> Result<(), String> {
    const HELY: (usize, usize) = (722, 300);
    let mut proba = Proba::uj_gyorstarral(680, PathBuf::from(".tmp/905-fiok"))?;
    // az Alt+Enter kijelölés nélkül nem nyit, a menüpont igen
    proba.menupont_kattintas("menuView", "menuViewProperties")?;
    proba.kezelo.utem(&proba.app);
    let panel = proba.app.global::<TulajdonsagAllapot>();
    assert!(panel.get_nyitva());
    assert!(!panel.get_van_kijeloles());
    let kep = rajzol(&mut proba);
    let minta = image::open(crate::kepernyokep::picasapy_referencia_fajl(
        "picasapy-tulajdonsagok/ures.png",
    )?)
    .map_err(|hiba| hiba.to_string())?
    .into_rgb8();
    let (szel, mag) = minta.dimensions();
    let kivagas = |le: usize| {
        image::RgbImage::from_fn(szel, mag, |x, y| {
            let p = kep[(HELY.1 + le + y as usize) * 1000 + HELY.0 + x as usize];
            image::Rgb([p.r, p.g, p.b])
        })
    };
    let elvart = szoveg_kerete(&minta)?;
    let sajat = szoveg_kerete(&kivagas(0))?;
    assert!(
        kozel(sajat, elvart),
        "a szöveg kerete (bal, felső, alsó): {sajat:?}, a PicasaPy-ban: {elvart:?}"
    );
    let csuszott = szoveg_kerete(&kivagas(4))?;
    assert!(
        !kozel(csuszott, elvart),
        "a 4 képponttal elcsúszott szöveg is átmenne: {csuszott:?}"
    );
    Ok(())
}

/// A háttértől elütő képpontok bal, felső és alsó határa, a panel 1 képpontos szegélye nélkül.
fn szoveg_kerete(kep: &image::RgbImage) -> Result<(u32, u32, u32), String> {
    let hatter = kep.get_pixel(4, 4).0;
    let elut = |p: &image::Rgb<u8>| p.0.iter().zip(hatter).any(|(a, b)| a.abs_diff(b) > 40);
    let (szel, _) = kep.dimensions();
    let pontok: Vec<(u32, u32)> = kep
        .enumerate_pixels()
        .filter(|(x, _, p)| (4..szel - 4).contains(x) && elut(p))
        .map(|(x, y, _)| (x, y))
        .collect();
    let bal = pontok.iter().map(|p| p.0).min();
    let felso = pontok.iter().map(|p| p.1).min();
    let also = pontok.iter().map(|p| p.1).max();
    match (bal, felso, also) {
        (Some(bal), Some(felso), Some(also)) => Ok((bal, felso, also)),
        _ => Err("nincs szöveg a képen".to_string()),
    }
}

/// Egy képpont eltérés a betűk élsimításából adódhat, a dőlés miatt balra kettő.
fn kozel(a: (u32, u32, u32), b: (u32, u32, u32)) -> bool {
    a.0.abs_diff(b.0) <= 2 && a.1.abs_diff(b.1) <= 1 && a.2.abs_diff(b.2) <= 1
}

fn nyitott_panel() -> Result<Proba, String> {
    let mut proba = Proba::uj_gyorstarral(680, PathBuf::from(".tmp/905-fiok"))?;
    proba.kep_kattintas(0, &[])?;
    proba.menupont_kattintas("menuView", "menuViewProperties")?;
    proba.kezelo.utem(&proba.app);
    assert!(proba.app.global::<TulajdonsagAllapot>().get_nyitva());
    Ok(proba)
}

fn rajzol(proba: &mut Proba) -> Vec<Rgb8Pixel> {
    proba.ablak.request_redraw();
    let mut puffer = vec![Rgb8Pixel::default(); 1000 * 680];
    proba.ablak.draw_if_needed(|rajzolo| {
        rajzolo.render(&mut puffer, 1000);
    });
    proba.kezelo.utem(&proba.app);
    puffer
}

fn ctrl_t(proba: &mut Proba) {
    let ablak = proba.app.window();
    let ctrl = SharedString::from(Key::Control);
    let billentyu = SharedString::from("t");
    ablak.dispatch_event(WindowEvent::KeyPressed { text: ctrl.clone() });
    ablak.dispatch_event(WindowEvent::KeyPressed {
        text: billentyu.clone(),
    });
    ablak.dispatch_event(WindowEvent::KeyReleased { text: billentyu });
    ablak.dispatch_event(WindowEvent::KeyReleased { text: ctrl });
    proba.kezelo.utem(&proba.app);
}

fn alt_enter(proba: &mut Proba) {
    let ablak = proba.app.window();
    ablak.dispatch_event(WindowEvent::KeyPressed {
        text: Key::Alt.into(),
    });
    ablak.dispatch_event(WindowEvent::KeyPressed {
        text: Key::Return.into(),
    });
    ablak.dispatch_event(WindowEvent::KeyReleased {
        text: Key::Return.into(),
    });
    ablak.dispatch_event(WindowEvent::KeyReleased {
        text: Key::Alt.into(),
    });
    proba.kezelo.utem(&proba.app);
}
