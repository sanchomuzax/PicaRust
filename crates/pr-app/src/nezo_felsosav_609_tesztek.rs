//! A képnéző felső navigációs sávjának PicasaPy-mérése (#609).

use super::*;
use crate::tipusok::Mappa;
use kep_tesztek::egeret_mozgat;
use pr_thumbs::belyegkep::Pixelek;
use slint::Model;
use std::cell::Cell;
use std::rc::Rc;
struct FelsosavProba {
    proba: Proba,
    _alap: crate::kepernyokep::racs_tesztek::TesztMappa,
    fotok: Vec<Foto>,
}

fn nagy_vermu_proba(
    proba: impl FnOnce() -> Result<(), String> + Send + 'static,
) -> Result<(), String> {
    std::thread::Builder::new()
        .stack_size(8 * 1024 * 1024)
        .spawn(proba)
        .map_err(|hiba| hiba.to_string())?
        .join()
        .map_err(|_| "a képnéző felső sáv próbája pánikolt".to_owned())?
}

impl FelsosavProba {
    fn uj(nev: &str) -> Result<Self, String> {
        Self::uj_mintafoto(nev, None)
    }

    fn uj_mintafoto(nev: &str, minta_id: Option<usize>) -> Result<Self, String> {
        let alap = crate::kepernyokep::racs_tesztek::TesztMappa::uj(nev)?;
        let keptar = alap.0.join("keptar");
        let gyorstar = alap.0.join("gyorstar");
        crate::kepernyokep::racs_tesztek::keptar_ir(&keptar, &gyorstar)?;
        let album = keptar.join("2024-nyar");
        if let Some(id) = minta_id {
            let minta =
                crate::kepernyokep::picasapy_referencia_fajl("picasapy-nezo-627/minta.jpg")?;
            std::fs::copy(minta, album.join(format!("kep-{id}.jpg")))
                .map_err(|hiba| hiba.to_string())?;
        }
        let fotok: Vec<Foto> = (0..5)
            .map(|sorszam| {
                let ut = album.join(format!("kep-{sorszam}.jpg"));
                let meret = std::fs::metadata(&ut)
                    .map_err(|hiba| format!("{}: {hiba}", ut.display()))?
                    .len();
                Ok(Foto {
                    ut,
                    meret,
                    mtime_ns: 0,
                })
            })
            .collect::<Result<_, String>>()?;
        let mut proba = Proba::uj(&album, &fotok)?;
        let _ = proba.rajzol();
        let racs_szel = 1000.0 - 278.0;
        let cella_szel = crate::elrendezes::cella_kiosztott_szelesseg(racs_szel, 144.0);
        proba.dupla_kattint(272.0 + cella_szel / 2.0, 90.0 + 135.0 + 9.0 + 72.0);
        proba.varj("a képnéző megnyitása", |proba| {
            proba.app.get_nezo_nyitva() && proba.kezelo.allapot.borrow().nezett == Some(0)
        })?;
        proba.varj("a nézett kép szerkesztési állapota", |proba| {
            proba.app.get_szerkeszto_allapot().szerkesztheto
        })?;
        Ok(Self {
            proba,
            _alap: alap,
            fotok,
        })
    }

    fn cella_idk(&self) -> Vec<i32> {
        let cellak = self.proba.app.get_nezo_filmszalag();
        (0..cellak.row_count())
            .filter_map(|i| cellak.row_data(i).map(|cella| cella.id))
            .collect()
    }

    fn kovetkezo(&mut self, vart: usize) -> Result<(), String> {
        self.proba.kattint(767.0, 52.0);
        self.proba
            .varj("a következő látható kép megnyitása", |proba| {
                proba.kezelo.allapot.borrow().nezett == Some(vart)
            })
    }

    fn idofuttatas(&mut self, idotartam: std::time::Duration) {
        let hatarido = std::time::Instant::now() + idotartam;
        while std::time::Instant::now() < hatarido {
            slint::platform::update_timers_and_animations();
            self.proba.kezelo.utem(&self.proba.app);
            let _ = self.proba.rajzol();
            std::thread::sleep(std::time::Duration::from_millis(10));
        }
    }
}

fn belyegkep_eredmeny(pad: &FelsosavProba, id: usize) -> Eredmeny {
    Eredmeny::Belyegkep {
        id,
        foto: pad.fotok[id].clone(),
        kep: Some(Pixelek {
            szel: 8,
            mag: 8,
            rgb: [90, 130, 170].repeat(64),
        }),
        szerkesztett: false,
    }
}

fn sugo_szoveg(proba: &Proba) -> String {
    proba
        .app
        .global::<crate::felulet_generalt::NezoSugoAllapot>()
        .get_szoveg()
        .to_string()
}

fn sugo_felulet_pixel_db(proba: &mut Proba) -> usize {
    let kep = proba.rajzol();
    kep.enumerate_pixels()
        .filter(|(_, _, pixel)| **pixel == Rgb([244, 241, 229]))
        .count()
}

fn sugo_felulet_doboz(proba: &mut Proba) -> Option<(u32, u32, u32, u32)> {
    let kep = proba.rajzol();
    let mut doboz: Option<(u32, u32, u32, u32)> = None;
    for (x, y, pixel) in kep.enumerate_pixels() {
        if *pixel != Rgb([244, 241, 229]) {
            continue;
        }
        doboz = Some(match doboz {
            None => (x, y, x, y),
            Some((x0, y0, x1, y1)) => (x0.min(x), y0.min(y), x1.max(x), y1.max(y)),
        });
    }
    doboz.map(|(x0, y0, x1, y1)| (x0, y0, x1 - x0 + 1, y1 - y0 + 1))
}

fn tiltott_sugo_nem_jelenik_meg(proba: &mut Proba, x: f32, y: f32) -> Result<(), String> {
    proba
        .app
        .window()
        .dispatch_event(slint::platform::WindowEvent::PointerMoved {
            position: slint::LogicalPosition::new(x, y),
        });
    // A buborék 600 ms után jelenhetne meg; 50 ms-os mintavétellel figyeljük végig a határidőt.
    let hatarido = std::time::Instant::now() + std::time::Duration::from_millis(650);
    while std::time::Instant::now() < hatarido {
        slint::platform::update_timers_and_animations();
        proba.kezelo.utem(&proba.app);
        let _ = proba.rajzol();
        if sugo_felulet_pixel_db(proba) > 0 {
            return Err(format!("tiltott eszköz fölött megjelent a súgó: {x},{y}"));
        }
        std::thread::sleep(std::time::Duration::from_millis(50));
    }
    Ok(())
}

#[test]
fn a_filmszalag_a_lathato_fotoket_mutatja_es_mappahataron_megall() -> Result<(), String> {
    nagy_vermu_proba(|| {
        let mut pad = FelsosavProba::uj("609-filmszalag-lathato")?;
        {
            let mut allapot = pad.proba.kezelo.allapot.borrow_mut();
            allapot.rejtettek_beallit([pad.fotok[1].ut.clone()].into_iter().collect());
            allapot.rejtettek_latszanak(true);
        }
        pad.proba
            .app
            .global::<crate::felulet_generalt::RejtettJelszoAllapot>()
            .set_rejtettek_latszanak(true);
        pad.proba
            .app
            .invoke_nezet_menu_valasztva("menuViewHidden".into());
        pad.proba.kezelo.utem(&pad.proba.app);
        assert!(
            !pad.cella_idk().contains(&1),
            "a Nézet menü Rejtett képek kapcsolójának bekapcsolása után a rejtett kép ne legyen a sáv cellája",
        );
        let masik_album = pad._alap.0.join("keptar").join("masik-mappa");
        let masik_ut = masik_album.join("kep-0.jpg");
        let masik_foto = foto_iras(
            &masik_ut,
            &RgbImage::from_pixel(12, 8, Rgb([80, 120, 160])),
            ImageFormat::Jpeg,
        )?;
        pad.proba.kezelo.allapot.borrow_mut().hozzaad(
            Mappa {
                ut: masik_album,
                nev: "masik-mappa".to_owned(),
                fotok: vec![masik_foto],
            },
            1,
        );
        crate::felulet::nezo_felulet::filmszalag_frissites(
            &pad.proba.app,
            &pad.proba.kezelo.allapot,
        );
        let idk = pad.cella_idk();
        assert_eq!(idk.len(), 7);
        assert!(!idk.contains(&1), "a rejtett kép ne legyen a sáv cellája");
        assert_eq!(idk[4], 2, "a rejtett képet a következő látható kövesse");

        // A rejtett kép korábbi helyén álló látható bélyegképről a látható kép nyíljon meg.
        pad.proba.kattint(671.0, 52.0);
        pad.proba.varj("a rejtett utáni látható kép", |proba| {
            proba.kezelo.allapot.borrow().nezett == Some(2)
        })?;
        pad.kovetkezo(3)?;
        pad.kovetkezo(4)?;
        let idk = pad.cella_idk();
        assert_eq!(idk[3], 4);
        assert_eq!(idk[4], -1, "a következő mappa képe ne kerüljön a sávba");
        assert_eq!(pad.proba.kezelo.allapot.borrow().nezo_szomszed(1), None);

        // A gomb állapotát a visszahívás figyelésével külön ellenőrizzük: a mappahatár miatti
        // eseménytiltás akkor is látható, ha a Rust-lapozó maga is megállna a határon.
        let lapozasi_kiserletek = Rc::new(Cell::new(0));
        let kiserletek = Rc::clone(&lapozasi_kiserletek);
        pad.proba.app.on_nezo_lapozas(move |_| {
            kiserletek.set(kiserletek.get() + 1);
        });
        pad.proba.kattint(767.0, 52.0);
        assert_eq!(lapozasi_kiserletek.get(), 0, "a mappaszéli nyíl letiltott");
        assert_eq!(pad.proba.kezelo.allapot.borrow().nezett, Some(4));
        Ok(())
    })
}

#[test]
fn az_aktualis_belyegkepre_kattintas_megtartja_a_szerkesztest() -> Result<(), String> {
    nagy_vermu_proba(|| {
        let mut pad = FelsosavProba::uj("609-filmszalag-aktualis")?;
        let nagy_kep_sorszam = pad.proba.kezelo.allapot.borrow().nagy_kep_sorszam();
        {
            let mut szerkeszto = pad.proba.kezelo.szerkeszto.borrow_mut();
            *szerkeszto = Szerkeszto::betolt(0, "enhance=1;".to_owned());
            szerkeszto.set_aktiv_eszkoz("retouch");
            pad.proba
                .app
                .set_szerkeszto_allapot(szerkeszto.feluleti_allapot());
        }
        assert!(pad.proba.app.get_szerkeszto_allapot().visszavonhato);
        pad.proba.kattint(640.0, 52.0);
        assert_eq!(
            pad.proba.kezelo.allapot.borrow().nagy_kep_sorszam(),
            nagy_kep_sorszam
        );
        let allapot = pad.proba.app.get_szerkeszto_allapot();
        assert!(allapot.visszavonhato, "a visszavonási lánc maradjon meg");
        assert_eq!(
            allapot.aktiv_eszkoz.as_str(),
            "retouch",
            "az aktív eszköz maradjon nyitva"
        );
        Ok(())
    })
}

#[test]
fn vetites_utan_a_megallt_kep_kerul_a_filmszalag_kozepere() -> Result<(), String> {
    nagy_vermu_proba(|| {
        let mut pad = FelsosavProba::uj("609-filmszalag-vetites")?;
        pad.proba.kattint(451.0, 52.0);
        let dia = pad.proba.app.global::<crate::DiavetitesAllapot>();
        assert!(dia.get_nyitva());
        dia.invoke_kovetkezo();
        assert_eq!(dia.get_aktualis_index(), 1);
        dia.invoke_kilepes();
        assert_eq!(pad.proba.kezelo.allapot.borrow().nezett, Some(1));
        assert_eq!(
            pad.cella_idk()[3],
            1,
            "a filmszalag kövesse a vetítés végén álló képet"
        );
        Ok(())
    })
}

#[test]
fn torles_utan_a_filmszalag_uj_azonositoi_nyiljanak_meg() -> Result<(), String> {
    nagy_vermu_proba(|| {
        let mut pad = FelsosavProba::uj("609-filmszalag-torles")?;
        pad.kovetkezo(1)?;
        pad.kovetkezo(2)?;
        let mut mappak = pad.proba.kezelo.allapot.borrow().konyvtar_pillanatkep();
        mappak[0].fotok.remove(0);
        pad.proba.kezelo.valtozasok_erkeztek(
            &pad.proba.app,
            pr_scan::Valtozasok::default(),
            mappak,
        );
        assert_eq!(pad.proba.kezelo.allapot.borrow().nezett, Some(1));
        assert_eq!(
            pad.cella_idk()[3],
            1,
            "a középső cella az új azonosítót használja"
        );
        assert_eq!(
            pad.cella_idk()[2],
            0,
            "a szomszédcellában a megmaradt előző kép áll"
        );
        pad.proba.kattint(609.0, 52.0);
        assert_eq!(pad.proba.kezelo.allapot.borrow().nezett, Some(0));
        Ok(())
    })
}

#[test]
fn a_lenyomva_tartott_nyil_ismetelten_lapoz() -> Result<(), String> {
    nagy_vermu_proba(|| {
        let mut pad = FelsosavProba::uj("609-filmszalag-ismetles")?;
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
            "lenyomáskor a nyíl azonnal lapozzon",
        );
        pad.idofuttatas(std::time::Duration::from_millis(250));
        assert_eq!(
            pad.proba.kezelo.allapot.borrow().nezett,
            Some(1),
            "a nyíl első ismétléséig 300 ms teljen el",
        );
        let ismetles_hatarideje = std::time::Instant::now() + std::time::Duration::from_secs(20);
        while pad.proba.kezelo.allapot.borrow().nezett.unwrap_or(0) < 3
            && std::time::Instant::now() < ismetles_hatarideje
        {
            pad.idofuttatas(std::time::Duration::from_millis(50));
        }
        pad.proba
            .app
            .window()
            .dispatch_event(slint::platform::WindowEvent::PointerReleased {
                position: pont,
                button: slint::platform::PointerEventButton::Left,
            });
        pad.proba.kezelo.utem(&pad.proba.app);
        let felengedeskori = pad.proba.kezelo.allapot.borrow().nezett;
        let cella_idk = pad.cella_idk();
        pad.idofuttatas(std::time::Duration::from_millis(250));
        assert!(
            felengedeskori.unwrap_or(0) >= 3,
            "lenyomva tartás alatt a nyíl legalább három képet lépjen, érték: {felengedeskori:?}, cellák: {cella_idk:?}",
        );
        assert_eq!(
            pad.proba.kezelo.allapot.borrow().nezett,
            felengedeskori,
            "felengedés után a nyíl ismétlése álljon meg",
        );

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
            Some(4),
            "a következő lenyomás érje el a mappa utolsó képét",
        );
        pad.idofuttatas(std::time::Duration::from_millis(450));
        assert_eq!(
            pad.proba.kezelo.allapot.borrow().nezett,
            Some(4),
            "a nyíl ismétlése a mappahatáron álljon meg",
        );
        pad.proba
            .app
            .window()
            .dispatch_event(slint::platform::WindowEvent::PointerReleased {
                position: pont,
                button: slint::platform::PointerEventButton::Left,
            });
        Ok(())
    })
}

#[test]
fn csak_a_filmszalag_helyen_allo_belyegkep_eredmenye_epiti_ujra_a_sort() -> Result<(), String> {
    nagy_vermu_proba(|| {
        let mut pad = FelsosavProba::uj("609-filmszalag-belyegkep")?;
        let kezdeti = pad.proba.app.get_nezo_filmszalag();
        pad.proba
            .kezelo
            .eredmeny_kuldo()
            .send(belyegkep_eredmeny(&pad, 4))
            .map_err(|hiba| hiba.to_string())?;
        pad.proba.kezelo.utem(&pad.proba.app);
        let kulso = pad.proba.app.get_nezo_filmszalag();
        assert_eq!(
            kezdeti, kulso,
            "a cellán kívüli bélyegkép ne cserélje le a sormodellt"
        );

        pad.proba
            .kezelo
            .eredmeny_kuldo()
            .send(belyegkep_eredmeny(&pad, 0))
            .map_err(|hiba| hiba.to_string())?;
        pad.proba.kezelo.utem(&pad.proba.app);
        let cellan_beluli = pad.proba.app.get_nezo_filmszalag();
        // A frissítés a meglévő sort írja át, nem cseréli le a modellt:
        // így a lenyomás közben érkező bélyegkép sem viszi el a kattintást.
        assert_eq!(
            kulso, cellan_beluli,
            "a hét cella egyikének bélyegképe a meglévő sorban frissüljön"
        );
        let szinesek: Vec<usize> = (0..cellan_beluli.row_count())
            .filter(|&i| {
                cellan_beluli
                    .row_data(i)
                    .and_then(|cella| cella.kep.to_rgb8())
                    .is_some_and(|kep| kep.as_bytes().starts_with(&[90, 130, 170]))
            })
            .collect();
        assert_eq!(
            szinesek,
            vec![3],
            "a megérkezett bélyegkép a saját, középső cellájában látszódjon"
        );
        assert!(cellan_beluli
            .row_data(3)
            .is_some_and(|cella| cella.van && cella.id == 0));
        Ok(())
    })
}

#[test]
fn a_felsosav_szuk_ablakban_sem_csuszik_a_vissza_gombra() -> Result<(), String> {
    nagy_vermu_proba(|| {
        let mut pad = FelsosavProba::uj("609-filmszalag-szuk")?;
        let menu_y = pad.proba.app.global::<crate::MenuAllapot>().get_magassag();
        let sav_y = menu_y as u32 + 22;
        // A navigációs csoport bal széle a PicasaPy képletével: max(138, min(szél/2-90, szél-505)),
        // teljes szélessége 497 px (Lejátszástól a nézetgombok jobb széléig).
        for (szel, nav_x) in [
            (400_u32, 138_u32),
            (640, 138),
            (700, 195),
            (800, 295),
            (1000, 410),
        ] {
            pad.proba.ablak.set_size(PhysicalSize::new(szel, 680));
            if szel >= 640 {
                egeret_mozgat(&pad.proba, nav_x as f32 + 478.0, menu_y + 22.0);
            } else {
                egeret_mozgat(&pad.proba, 10.0, 300.0);
            }
            let kep = pad.proba.rajzol();
            assert_eq!(
                *kep.get_pixel(130, sav_y),
                Rgb([226, 226, 226]),
                "{szel} px: a 12 px-es rés maradjon a Vissza gomb után",
            );
            assert_eq!(
                *kep.get_pixel(nav_x, sav_y),
                Rgb([187, 187, 187]),
                "{szel} px: a Lejátszás bal kerete a {nav_x}. oszlopban",
            );
            assert_eq!(
                *kep.get_pixel(nav_x - 1, sav_y),
                Rgb([226, 226, 226]),
                "{szel} px: a Lejátszás előtt a sáv háttere",
            );
            assert_eq!(
                *kep.get_pixel(nav_x + 82, sav_y),
                Rgb([187, 187, 187]),
                "{szel} px: a Lejátszás jobb kerete a {}. oszlopban",
                nav_x + 82,
            );
            assert_eq!(
                *kep.get_pixel(nav_x + 83, sav_y),
                Rgb([226, 226, 226]),
                "{szel} px: a Lejátszás és az Előző közti rés",
            );
            if szel >= 640 {
                let jobb = nav_x + 497;
                assert_eq!(
                    *kep.get_pixel(nav_x + 383, sav_y),
                    Rgb([195, 155, 98]),
                    "{szel} px: az egyképes nézetgomb bal kerete",
                );
                assert_ne!(
                    *kep.get_pixel(jobb - 1, sav_y),
                    Rgb([226, 226, 226]),
                    "{szel} px: a navigációs csoport jobb széle a {jobb}. oszlop előtt",
                );
                assert_eq!(
                    *kep.get_pixel(jobb, sav_y),
                    Rgb([226, 226, 226]),
                    "{szel} px: a navigációs csoport után a sáv háttere",
                );
            }
        }
        Ok(())
    })
}

#[test]
fn a_lejatszas_nyilak_es_nezetgombok_feletti_sugo_megjelenik() -> Result<(), String> {
    nagy_vermu_proba(|| {
        let mut pad = FelsosavProba::uj("609-filmszalag-sugok")?;
        pad.proba.ablak.set_size(PhysicalSize::new(1000, 675));
        tiltott_sugo_nem_jelenik_meg(&mut pad.proba, 513.0, 52.0)?;

        let menu_y = pad.proba.app.global::<crate::MenuAllapot>().get_magassag();
        for magassag in [675, 680, 685] {
            pad.proba.ablak.set_size(PhysicalSize::new(1000, magassag));
            for (x, y, gomb_tete, szoveg) in [
                (
                    451.0,
                    menu_y + 22.0,
                    8.0,
                    "Állítson össze és nézzen diavetítést ezekből a fotókból",
                ),
                (767.0, menu_y + 22.0, 7.0, "Következő fotó"),
                (812.0, menu_y + 23.0, 12.0, "Csak egy kép megjelenítése"),
            ] {
                pad.proba
                    .app
                    .window()
                    .dispatch_event(slint::platform::WindowEvent::PointerMoved {
                        position: slint::LogicalPosition::new(x, y),
                    });
                pad.proba
                    .varj(&format!("a felső sáv súgója ({x},{y})"), |proba| {
                        sugo_szoveg(proba) == szoveg && sugo_felulet_pixel_db(proba) > 0
                    })?;
                let (sugo_x, sugo_y, sugo_szel, sugo_mag) = sugo_felulet_doboz(&mut pad.proba)
                    .ok_or("nem rajzolódik ki a felső sáv súgója")?;
                let vart_sugo_y = (menu_y + gomb_tete - 24.0) as u32;
                // A buborék és a gomb fele magassága tört képpontra eshet; a képernyőkép
                // egész pixelekre kerekítése legfeljebb 1 px eltérést indokol.
                assert!(
                    sugo_y.abs_diff(vart_sugo_y) <= 1,
                    "a buborék teljes magasságában 1 px-en belül a gomb fölött legyen: {} != {}",
                    sugo_y,
                    vart_sugo_y
                );
                // A 20 px-es buborék 1 px-es kerete miatt a pontos krémszínű belső kitöltés 18 px.
                assert_eq!(
                    sugo_mag, 18,
                    "a súgóbuborék belső kitöltése ne legyen levágva"
                );
                assert!(
                    (sugo_x as f32 + sugo_szel as f32 / 2.0 - x).abs() <= 2.0,
                    "a buborék közepe a vezérlőhöz igazodjon: x={x}, súgó={sugo_x},{sugo_szel}"
                );
            }
        }
        for (x, y) in [(513.0, 52.0), (850.0, 60.0), (888.0, 60.0)] {
            tiltott_sugo_nem_jelenik_meg(&mut pad.proba, x, y)?;
        }
        // A második képen az Előző is engedélyezett, és a saját súgóját mutatja.
        pad.proba.ablak.set_size(PhysicalSize::new(1000, 680));
        let _ = pad.proba.rajzol();
        pad.kovetkezo(1)?;
        egeret_mozgat(&pad.proba, 513.0, menu_y + 22.0);
        pad.proba.varj("az Előző gomb súgója", |proba| {
            sugo_szoveg(proba) == "Előző fotó" && sugo_felulet_pixel_db(proba) > 0
        })?;
        Ok(())
    })
}

#[test]
fn a_belyegkepsor_kattintasa_nem_vesz_el_kozben_erkezo_belyegkepnel() -> Result<(), String> {
    nagy_vermu_proba(|| {
        let mut pad = FelsosavProba::uj("715-filmszalag-kattintas")?;
        // Lenyomás a következő kép celláján (640 a középső, 671 a következő).
        let pos = slint::LogicalPosition::new(671.0, 52.0);
        pad.proba
            .app
            .window()
            .dispatch_event(slint::platform::WindowEvent::PointerMoved { position: pos });
        pad.proba
            .app
            .window()
            .dispatch_event(slint::platform::WindowEvent::PointerPressed {
                position: pos,
                button: slint::platform::PointerEventButton::Left,
            });
        // A lenyomás és a felengedés között megérkezik a cella bélyegképe.
        pad.proba
            .kezelo
            .eredmeny_kuldo()
            .send(belyegkep_eredmeny(&pad, 1))
            .map_err(|hiba| hiba.to_string())?;
        pad.proba.kezelo.utem(&pad.proba.app);
        let _ = pad.proba.rajzol();
        pad.proba
            .app
            .window()
            .dispatch_event(slint::platform::WindowEvent::PointerReleased {
                position: pos,
                button: slint::platform::PointerEventButton::Left,
            });
        pad.proba.varj("a bélyegképsor kattintása lapoz", |proba| {
            proba.kezelo.allapot.borrow().nezett == Some(1)
        })
    })
}

#[test]
fn a_vorosszem_lapozas_utan_is_nyitva_marad() -> Result<(), String> {
    nagy_vermu_proba(|| {
        let mut pad = FelsosavProba::uj("715-vorosszem-lapozas")?;
        if let Some(munkas) = &pad.proba.kezelo.szerkeszto_munkas {
            munkas.modell_beallitasa(pad._alap.0.join("nincs-ilyen-modell.onnx"));
        }
        // A Vörösszem csempe valódi kattintással nyit; az automatika lefut.
        pad.proba.kattint(221.0, 152.0);
        pad.proba.varj("vörösszem megnyitása", |proba| {
            proba.app.get_szerkeszto_allapot().aktiv_eszkoz == "redeye"
                && proba.app.global::<crate::VorosszemAllapot>().get_talalt() >= 0
        })?;
        // A kézzel húzott, még nem alkalmazott kijelölés is elvész lapozáskor.
        pad.proba.huz(564.0, 203.0, 640.0, 317.0);
        pad.proba.varj("kézi vörösszem-kijelölés", |proba| {
            proba
                .app
                .global::<crate::VorosszemAllapot>()
                .get_regiok()
                .row_count()
                == 1
        })?;
        // Lapozás a nyíllal: az eszköz nyitva marad, kijelölés nélkül,
        // és az automatikus keresés az új képen is lefut.
        pad.kovetkezo(1)?;
        pad.proba.varj("vörösszem a nyíl után", |proba| {
            let g = proba.app.global::<crate::VorosszemAllapot>();
            proba.app.get_szerkeszto_allapot().aktiv_eszkoz == "redeye"
                && proba.app.get_szerkeszto_allapot().szerkesztheto
                && g.get_talalt() >= 0
                && g.get_regiok().row_count() == 0
        })?;
        // Lapozás billentyűvel.
        pad.proba.jobb_nyil();
        pad.proba.varj("vörösszem a billentyű után", |proba| {
            proba.kezelo.allapot.borrow().nezett == Some(2)
                && proba.app.get_szerkeszto_allapot().aktiv_eszkoz == "redeye"
                && proba.app.get_szerkeszto_allapot().szerkesztheto
                && proba.app.global::<crate::VorosszemAllapot>().get_talalt() >= 0
        })?;
        // Lapozás bélyegképre kattintással: a következő cella a 3. kép.
        pad.proba.kattint(671.0, 52.0);
        pad.proba.varj("vörösszem a bélyegképsor után", |proba| {
            proba.kezelo.allapot.borrow().nezett == Some(3)
                && proba.app.get_szerkeszto_allapot().aktiv_eszkoz == "redeye"
                && proba.app.get_szerkeszto_allapot().szerkesztheto
                && proba.app.global::<crate::VorosszemAllapot>().get_talalt() >= 0
        })?;
        // Az Előnézet állása lapozáskor megmarad, és olvashatatlan képen az első Esc a
        // nézőt zárja be, ahogy a futó PicasaPy-ban mérve (#715).
        pad.proba
            .app
            .invoke_szerkeszto_esemeny("redeye-preview".into(), 0.0);
        let rejtve = |proba: &Proba| {
            proba
                .app
                .global::<crate::VorosszemAllapot>()
                .get_keretek_rejtve()
        };
        assert!(rejtve(&pad.proba), "az Előnézet nem kapcsolt át");
        std::fs::write(&pad.fotok[4].ut, b"nem kep").map_err(|hiba| hiba.to_string())?;
        pad.proba.jobb_nyil();
        pad.proba.varj("lapozás az olvashatatlan képre", |proba| {
            proba.kezelo.allapot.borrow().nezett == Some(4)
        })?;
        assert!(rejtve(&pad.proba), "az Előnézet állása elveszett");
        pad.proba.billentyu(slint::platform::Key::Escape);
        assert!(!pad.proba.app.get_nezo_nyitva(), "az Esc beragadt");
        Ok(())
    })
}

#[path = "nezo_felsosav_609_kep_tesztek.rs"]
mod kep_tesztek;

#[path = "nezo_felsosav_609_javitas_tesztek.rs"]
mod javitas;

#[path = "nezo_felsosav_609_nyil_tesztek.rs"]
mod nyil_tesztek;

#[path = "nezo_felsosav_715_maradek_tesztek.rs"]
mod maradek;

#[path = "nezo_rejtett_718_tesztek.rs"]
mod rejtett_718;

#[test]
fn ketkepes_nezetbe_lepeskor_kerdes_nyilik_modosult_vagasnal() -> Result<(), String> {
    nagy_vermu_proba(|| {
        let mut pad = FelsosavProba::uj("955-ketkep-kerdes")?;
        pad.proba
            .app
            .invoke_szerkeszto_esemeny("crop-enter".into(), 0.0);
        pad.proba.varj("a vágás megnyílik", |proba| {
            proba.app.get_szerkeszto_allapot().aktiv_eszkoz == "crop"
        })?;
        // Módosult kijelölés, majd valódi kattintás az AB gombra.
        let vagas = pad.proba.app.global::<crate::VagasAllapot>();
        vagas.set_sel_bal(0.25);
        vagas.set_sel_felso(0.25);
        vagas.set_sel_szel(0.5);
        vagas.set_sel_mag(0.5);
        vagas.set_sel_van(true);
        pad.proba.kattint(850.0, 52.0);
        pad.proba.varj("a kérdés megnyílik", |proba| {
            proba
                .app
                .global::<crate::felulet_generalt::KetkepAllapot>()
                .get_nyitva()
        })?;
        // A Módosítások elvetése gomb valódi kattintással zárja az eszközt.
        pad.proba.kattint(597.0, 402.0);
        pad.proba.varj("az elvetés lezárja a vágást", |proba| {
            !proba
                .app
                .global::<crate::felulet_generalt::KetkepAllapot>()
                .get_nyitva()
                && proba.app.get_szerkeszto_allapot().aktiv_eszkoz.is_empty()
        })?;
        // Módosítatlan nyitott eszköz csendben lezárul, kérdés nélkül.
        pad.proba
            .app
            .invoke_szerkeszto_esemeny("crop-enter".into(), 0.0);
        pad.proba.varj("a vágás újra megnyílik", |proba| {
            proba.app.get_szerkeszto_allapot().aktiv_eszkoz == "crop"
        })?;
        pad.proba
            .app
            .global::<crate::VagasAllapot>()
            .set_sel_van(false);
        pad.proba.kattint(888.0, 52.0);
        pad.proba.varj("kérdés nélkül zárul", |proba| {
            !proba
                .app
                .global::<crate::felulet_generalt::KetkepAllapot>()
                .get_nyitva()
                && proba.app.get_szerkeszto_allapot().aktiv_eszkoz.is_empty()
        })
    })
}
