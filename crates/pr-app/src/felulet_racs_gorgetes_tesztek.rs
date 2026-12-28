//! A rács görgetése: a `viewport-y` valódi képpont, mert a sorok magassága eltér (#400).

use slint::platform::WindowEvent;
use slint::{ComponentHandle, LogicalPosition, PhysicalSize};

use super::{Proba, RACS_BAL, RACS_TETEJE};

#[test]
fn hosszu_mappaban_kepre_kattintas_nem_gorget_es_dupla_kattintas_megnyitja() -> Result<(), String> {
    let mut proba = Proba::hosszu_mappa()?;
    let cel = 30;
    let mut utolso_hely = (0.0, 0.0);
    for magassag in [675, 680, 685] {
        proba.ablak.set_size(PhysicalSize::new(1000, magassag));
        let (sor, oszlop, sor_magassag, sorok) = {
            let allapot = proba.kezelo.allapot.borrow();
            let sor = crate::elrendezes::foto_sora(&allapot.sorok, cel)
                .ok_or_else(|| "a célképnek nincs rácssora".to_string())?;
            let Some(crate::elrendezes::SorTipus::Kepek { elso, .. }) = allapot.sorok.get(sor)
            else {
                return Err("a célkép sora nem képsor".to_string());
            };
            (
                sor,
                cel - elso,
                allapot.sor_magassag(),
                allapot.sorok.clone(),
            )
        };
        let gorgetes = crate::elrendezes::gorgetes_sorhoz(
            &sorok,
            sor,
            proba.app.get_racs_magassag(),
            sor_magassag,
        );
        proba.app.set_gorgetes(gorgetes);
        let gorgetes_kattintas_elott = proba.app.get_gorgetes();
        let meret = proba.app.get_cella_meret();
        let cella_szel =
            crate::elrendezes::cella_kiosztott_szelesseg(proba.app.get_racs_szelesseg(), meret);
        let x = RACS_BAL + oszlop as f32 * cella_szel + cella_szel / 2.0;
        let y = RACS_TETEJE
            + crate::elrendezes::sor_teteje(&sorok, sor, sor_magassag)
            + 9.0
            + meret / 2.0
            + gorgetes;
        utolso_hely = (x, y);

        proba.kattint(x, y, &[]);
        assert_eq!(proba.app.get_gorgetes(), gorgetes_kattintas_elott);
    }
    proba.dupla_kattintas(utolso_hely.0, utolso_hely.1);
    assert!(proba.app.get_nezo_nyitva());
    assert_eq!(proba.app.get_nezo_cim().as_str(), "album/30.jpg");
    Ok(())
}

#[test]
fn a_tulgorgetett_racs_a_lista_vegere_all_vissza() -> Result<(), String> {
    let mut proba = Proba::hosszu_mappa()?;
    proba.kezelo.utem(&proba.app);
    slint::platform::update_timers_and_animations();
    let vege = proba.app.get_racs_magassag() - proba.kezelo.allapot.borrow().teljes_magassag();
    assert!(vege < 0.0, "a hosszú mappa nem görgethető");

    proba.app.set_gorgetes(-100_000.0);
    slint::platform::update_timers_and_animations();

    assert_eq!(proba.app.get_gorgetes(), vege);
    assert_eq!(
        proba.app.get_racs_tartalom(),
        proba.app.get_racs_magassag() - vege
    );
    Ok(())
}

#[test]
fn az_egerkerek_foka_egy_sort_lep_a_racsban_es_a_szelen_megall() -> Result<(), String> {
    let mut proba = Proba::hosszu_mappa()?;
    proba.kezelo.utem(&proba.app);
    let sor = proba.app.get_racs_sor_magassag();
    // a lista tetején felfelé nem mozdul, és nem számít felhasználói görgetésnek
    proba.app.set_racs_felhasznalo_gorgetett(false);
    gorget(&mut proba, RACS_BAL + 100.0, RACS_TETEJE + 60.0, 60.0);
    assert_eq!(proba.app.get_gorgetes(), 0.0);
    assert!(!proba.app.get_racs_felhasznalo_gorgetett());
    // az üres terület kezelője: a fejlécsor fölött egy valódi fok (60 egység) egy rácssor
    gorget(&mut proba, RACS_BAL + 100.0, RACS_TETEJE + 60.0, -60.0);
    assert_eq!(proba.app.get_gorgetes(), -sor);
    assert!(proba.app.get_racs_felhasznalo_gorgetett());
    // képen is pontosan egy sor, két átfedő kezelő sem léptet kétszer
    gorget(&mut proba, RACS_BAL + 100.0, RACS_TETEJE + 200.0, -60.0);
    assert_eq!(proba.app.get_gorgetes(), -2.0 * sor);
    // több egymás utáni fok együtt több sort lép
    gorget(&mut proba, RACS_BAL + 100.0, RACS_TETEJE + 200.0, -60.0);
    assert_eq!(proba.app.get_gorgetes(), -3.0 * sor);
    // a tört fok arányos, felfelé a lista tetején megáll
    gorget(&mut proba, RACS_BAL + 100.0, RACS_TETEJE + 200.0, 30.0);
    assert!((proba.app.get_gorgetes() + 2.5 * sor).abs() < 0.01);
    gorget(&mut proba, RACS_BAL + 100.0, RACS_TETEJE + 200.0, 600.0);
    assert_eq!(proba.app.get_gorgetes(), 0.0);
    // lefelé a lista alján áll meg
    let vege = proba.app.get_racs_magassag() - proba.app.get_racs_tartalom();
    gorget(&mut proba, RACS_BAL + 100.0, RACS_TETEJE + 200.0, -60_000.0);
    assert_eq!(proba.app.get_gorgetes(), vege);
    Ok(())
}

// A #972 próbái: a görgő léptetése és a Tulajdonságok panel menüje, valódi eseményekkel.
use slint::platform::PointerEventButton;
use slint::{Model, VecModel};

use crate::munkasok::{Foto, Mappa};
use crate::{IdobelyegAllapot, MenuAllapot, TulajdonsagAllapot, TulajdonsagSor};
use std::path::PathBuf;

fn gorget(proba: &mut Proba, x: f32, y: f32, delta_y: f32) {
    proba
        .app
        .window()
        .dispatch_event(WindowEvent::PointerScrolled {
            position: LogicalPosition::new(x, y),
            delta_x: 0.0,
            delta_y,
        });
    proba.kezelo.utem(&proba.app);
}

#[test]
fn lenyomott_gombnal_a_gorgo_nem_mozditja_a_racsot() -> Result<(), String> {
    let mut proba = Proba::hosszu_mappa()?;
    let position = LogicalPosition::new(RACS_BAL + 100.0, RACS_TETEJE + 200.0);
    let button = PointerEventButton::Left;
    proba
        .ablak
        .dispatch_event(WindowEvent::PointerMoved { position });
    proba
        .ablak
        .dispatch_event(WindowEvent::PointerPressed { position, button });
    gorget(&mut proba, position.x, position.y, -60.0);
    assert_eq!(proba.app.get_gorgetes(), 0.0);
    proba
        .ablak
        .dispatch_event(WindowEvent::PointerReleased { position, button });
    // felengedés után ugyanaz a fok már léptet
    gorget(&mut proba, position.x, position.y, -60.0);
    assert_eq!(proba.app.get_gorgetes(), -proba.app.get_racs_sor_magassag());
    Ok(())
}

#[test]
fn a_mappalista_gorgetese_a_szomszed_mappahoz_lep() -> Result<(), String> {
    let mut proba = Proba::ket_mappas()?;
    // harmadik mappa, évszám sorral a lista közepén: egy 2024-es mappa, évszám, két 2023-as mappa
    let mappa = |nev: &str, ido: i128| Mappa {
        ut: PathBuf::from(nev),
        nev: nev.to_string(),
        fotok: vec![Foto {
            ut: PathBuf::from(format!("{nev}/0.jpg")),
            meret: 1,
            mtime_ns: ido,
        }],
    };
    let (uj, regi) = (1_704_067_200_000_000_000, 1_672_531_200_000_000_000);
    proba
        .kezelo
        .allapot
        .borrow_mut()
        .hozzaad(mappa("harmadik", regi), 1);
    let sorok = [
        mappa("album", uj),
        mappa("masodik", regi),
        mappa("harmadik", regi),
    ];
    proba
        .kezelo
        .oldalsav_kezelo
        .borrow_mut()
        .alkalmaz_mappak(&proba.app, &sorok);
    proba.kezelo.modell.ujraepit();
    assert!(proba.app.get_mappak().iter().any(|sor| sor.fajta == "year"));
    proba.kep_kattintas(0, &[])?;
    assert_eq!(proba.aktiv_mappa_ut().as_deref(), Some("album"));
    let y = proba.app.get_mappafejlec_y() + 33.0;
    // fél fok még nem lép, a második fél gyűjtve az évszám soron át lép
    gorget(&mut proba, 60.0, y, -30.0);
    assert_eq!(proba.aktiv_mappa_ut().as_deref(), Some("album"));
    gorget(&mut proba, 60.0, y, -30.0);
    assert_eq!(proba.aktiv_mappa_ut().as_deref(), Some("masodik"));
    // egy eseményben két fok két mappát lép, a szélén megáll
    gorget(&mut proba, 60.0, y, 120.0);
    assert_eq!(proba.aktiv_mappa_ut().as_deref(), Some("album"));
    gorget(&mut proba, 60.0, y, -120.0);
    assert_eq!(proba.aktiv_mappa_ut().as_deref(), Some("harmadik"));
    gorget(&mut proba, 60.0, y, -60.0);
    assert_eq!(proba.aktiv_mappa_ut().as_deref(), Some("harmadik"));
    gorget(&mut proba, 60.0, y, 60.0);
    assert_eq!(proba.aktiv_mappa_ut().as_deref(), Some("masodik"));
    Ok(())
}

/// Negyven mappa egy év alatt: a lista jóval hosszabb az oldalsávnál.
fn hosszu_mappalista() -> Result<Proba, String> {
    let proba = Proba::ket_mappas()?;
    let sorok: Vec<Mappa> = (0..40)
        .map(|sorszam| {
            let nev = if sorszam == 0 {
                "album".to_owned()
            } else {
                format!("mappa-{sorszam:02}")
            };
            Mappa {
                ut: PathBuf::from(&nev),
                fotok: vec![Foto {
                    ut: PathBuf::from(format!("{nev}/0.jpg")),
                    meret: 1,
                    mtime_ns: 1_704_067_200_000_000_000,
                }],
                nev,
            }
        })
        .collect();
    proba
        .kezelo
        .oldalsav_kezelo
        .borrow_mut()
        .alkalmaz_mappak(&proba.app, &sorok);
    Ok(proba)
}

#[test]
fn a_gorgovel_leptetett_mappa_sora_a_listan_latszik_marad() -> Result<(), String> {
    const SOR: f32 = 22.0;
    let mut proba = hosszu_mappalista()?;
    let y = proba.app.get_mappafejlec_y() + 33.0;
    for _ in 0..30 {
        gorget(&mut proba, 60.0, y, -60.0);
    }
    let magassag = proba.app.get_oldalsav_magassag();
    let also = proba.app.get_aktiv_mappa() as f32;
    let felso = -proba.app.get_oldalsav_gorgetes();
    assert!(also > 25.0, "a léptetés nem jutott le: {also}");
    assert!(felso > 0.0, "a lista nem gördült");
    // a lista csak a szélig mozdul (PicasaPy `ensurePaneRowVisible`): a sor alul áll meg
    assert!(
        ((also + 1.0) * SOR - (felso + magassag)).abs() <= 0.5,
        "a kijelölt sor nem az alsó szélen áll: {also}. sor, görgetés {felso}"
    );

    let lathato = (magassag / SOR) as i32;
    for _ in 0..lathato + 3 {
        gorget(&mut proba, 60.0, y, 60.0);
    }
    let index = proba.app.get_aktiv_mappa() as f32;
    let felul = -proba.app.get_oldalsav_gorgetes();
    assert!(felul < felso, "a lista felfelé nem gördült");
    assert!(
        (index * SOR - felul).abs() <= 0.5,
        "a kijelölt sor nem a felső szélen áll: {index}. sor, görgetés {felul}"
    );
    Ok(())
}

#[test]
fn a_fa_nezetben_a_gorgo_gorget_es_nem_valt_mappat() -> Result<(), String> {
    let mut proba = hosszu_mappalista()?;
    proba.menupont_kattintas("menuView", "menuViewTreeView")?;
    assert!(proba.app.get_fa_nezet(), "a valódi fanézet nem nyílt meg");
    let mappak = proba.app.get_mappak();
    let sorok = (0..mappak.row_count())
        .filter_map(|index| mappak.row_data(index))
        .collect::<Vec<_>>();
    assert!(sorok.iter().any(|sor| sor.fajta == "root"));
    assert!(sorok.iter().filter(|sor| sor.fajta == "folder").count() >= 40);
    let mappa_sor = sorok
        .iter()
        .position(|sor| sor.fajta == "folder")
        .ok_or_else(|| "a fanézetben nincs mappasor".to_owned())?;
    let elotte = proba.app.get_aktiv_mappa();
    let y = proba.app.get_mappafejlec_y() + 33.0 + mappa_sor as f32 * 22.0;
    gorget(&mut proba, 60.0, y, -60.0);
    assert_eq!(proba.app.get_aktiv_mappa(), elotte);
    assert!(
        proba.app.get_oldalsav_gorgetes() < 0.0,
        "a lista nem gördült"
    );
    Ok(())
}

#[test]
fn a_gorgo_a_gyujtemeny_soran_nem_leptet_a_fo_soron_igen() -> Result<(), String> {
    let mut proba = Proba::ket_mappas()?;
    {
        let mut oldalsav = proba.kezelo.oldalsav_kezelo.borrow_mut();
        let mut sorok = oldalsav.modell.lapos_sorok().to_vec();
        sorok
            .last_mut()
            .ok_or_else(|| "nincs próbamappa".to_owned())?
            .kategoria = Some("Utazás".to_owned());
        oldalsav.modell.gyujtemenyek_betoltese("00Utazás");
        oldalsav.modell.frissit_adatok(sorok);
        let fo_sor = oldalsav
            .modell
            .slint_elemek(&std::collections::HashMap::new())
            .iter()
            .rposition(|sor| sor.fajta == "folder" && !sor.gyujtemenyben)
            .ok_or_else(|| "nincs fő mappasor".to_owned())?;
        oldalsav.modell.sor_kattintas(fo_sor);
        oldalsav.szinkronizal(&proba.app);
    }
    let mappak = proba.app.get_mappak();
    let sorok = (0..mappak.row_count())
        .filter_map(|index| mappak.row_data(index))
        .collect::<Vec<_>>();
    let fo_sor = sorok
        .iter()
        .rposition(|sor| sor.fajta == "folder" && !sor.gyujtemenyben)
        .ok_or_else(|| "nincs fő mappasor".to_owned())?;
    let masolat = sorok
        .iter()
        .position(|sor| sor.fajta == "folder" && sor.gyujtemenyben)
        .ok_or_else(|| "nincs gyűjteménybeli másolat".to_owned())?;
    assert_eq!(fo_sor, proba.app.get_aktiv_mappa() as usize);

    let y = proba.app.get_mappafejlec_y() + 33.0 + masolat as f32 * 22.0;
    for delta in [-60.0, 60.0] {
        gorget(&mut proba, 60.0, y, delta);
        assert_eq!(
            proba.app.get_aktiv_mappa(),
            fo_sor as i32,
            "a görgő a gyűjtemény sora fölött mappát váltott"
        );
    }
    // ellenpróba: ugyanaz a felfelé görgetés a fő mappasor fölött vált
    let y = proba.app.get_mappafejlec_y() + 33.0 + fo_sor as f32 * 22.0;
    gorget(&mut proba, 60.0, y, 60.0);
    assert!(
        proba.app.get_aktiv_mappa() < fo_sor as i32,
        "a fő mappasoron a görgő nem léptetett"
    );
    Ok(())
}

fn jobb_kattint(proba: &mut Proba, x: f32, y: f32) {
    let hely = LogicalPosition::new(x, y);
    let ablak = proba.app.window();
    for esemeny in [
        WindowEvent::PointerMoved { position: hely },
        WindowEvent::PointerPressed {
            position: hely,
            button: PointerEventButton::Right,
        },
        WindowEvent::PointerReleased {
            position: hely,
            button: PointerEventButton::Right,
        },
    ] {
        ablak.dispatch_event(esemeny);
    }
    proba.kezelo.utem(&proba.app);
}

/// A panel listáján felülről lefelé jobb kattint, amíg a keresett tétel menüje meg nem nyílik.
fn panel_menut_keres(proba: &mut Proba, azonosito: &str) -> bool {
    let teto = proba.app.global::<MenuAllapot>().get_magassag() + 75.0;
    for lepes in 0..40 {
        jobb_kattint(proba, 800.0, teto + lepes as f32 * 5.0);
        let menu = proba.app.global::<MenuAllapot>();
        if menu.get_nyitott() == 1005 {
            let talalt = menu
                .get_panelek()
                .iter()
                .flat_map(|panel| panel.tetelek.iter().collect::<Vec<_>>())
                .any(|tetel| tetel.azonosito == azonosito);
            if talalt {
                return true;
            }
            menu.invoke_zarj();
        }
    }
    false
}

/// A panel egyetlen sora a megadott legyen. A panel a saját modelljét minden ütemben visszateszi,
/// ezért a sor abba kerül, a kijelölt kép valódi adatainak megérkezése után.
fn panel_sorok(proba: &mut Proba, cimke: &str) -> Result<(), String> {
    let hatarido = std::time::Instant::now() + std::time::Duration::from_secs(10);
    let sorok = loop {
        proba.kezelo.utem(&proba.app);
        let sorok = proba.app.global::<TulajdonsagAllapot>().get_sorok();
        if sorok.row_count() > 0 {
            break sorok;
        }
        if std::time::Instant::now() > hatarido {
            return Err("a kijelölt kép adatai nem érkeztek meg".to_string());
        }
        std::thread::sleep(std::time::Duration::from_millis(10));
    };
    sorok
        .as_any()
        .downcast_ref::<VecModel<TulajdonsagSor>>()
        .ok_or_else(|| "a panel sorai nem a várt modellben állnak".to_string())?
        .set_vec(vec![TulajdonsagSor {
            cimke: cimke.into(),
            ertek: "érték".into(),
        }]);
    proba.kezelo.utem(&proba.app);
    assert_eq!(
        sorok
            .row_data(0)
            .map(|sor| sor.cimke.to_string())
            .as_deref(),
        Some(cimke),
        "a panel felülírta a próba sorát"
    );
    proba.menut_rajzol();
    Ok(())
}

/// A dátum tételének rajza a futó PicasaPy `propertiesMenuAdjustTimestamp` tételéhez mérve; a
/// felirat nélküli sáv ellenpróbája mutatja, hogy az 5%-os határ fogja a hiányzó szöveget.
fn datum_tetel_kepe(proba: &Proba, x: u32, y: u32) -> Result<(), String> {
    let magassag = proba.ablak.size().height as usize;
    let mut puffer = vec![slint::Rgb8Pixel::default(); 1000 * magassag];
    proba.ablak.request_redraw();
    proba.ablak.draw_if_needed(|rajzolo| {
        rajzolo.render(&mut puffer, 1000);
    });
    let referencia =
        crate::kepernyokep::picasapy_referencia_fajl("picasapy-tulajdonsagok/menu-datum.png")?;
    let picasapy = image::open(referencia)
        .map_err(|hiba| hiba.to_string())?
        .into_rgb8();
    let (szel, mag) = picasapy.dimensions();
    let picarust = image::RgbImage::from_fn(szel, mag, |kx, ky| {
        let pont = puffer[((y + ky) * 1000 + x + kx) as usize];
        image::Rgb([pont.r, pont.g, pont.b])
    });
    let ures = image::RgbImage::from_pixel(szel, mag, *picasapy.get_pixel(szel - 3, 3));
    let osszes = (szel * mag) as usize;
    let elteres = |kep: &image::RgbImage| -> Result<usize, String> {
        Ok(crate::kepernyokep::kepek_osszevetese(kep, &picasapy, 64)?.eltero_pixel)
    };
    let (eltero, felirat_nelkul) = (elteres(&picarust)?, elteres(&ures)?);
    let jelentes = format!(
        "FELULETHUSEG: panel-menu-datum terulet={x},{y},{szel}x{mag} kuszob=64 eltero={eltero}/{osszes}\n"
    );
    std::io::Write::write_all(&mut std::io::stdout(), jelentes.as_bytes())
        .map_err(|hiba| hiba.to_string())?;
    assert!(eltero * 100 <= osszes * 5, "eltérés: {eltero}/{osszes}");
    assert!(
        felirat_nelkul * 100 > osszes * 5,
        "a határ nem fogja a hiányzó feliratot: {felirat_nelkul}/{osszes}"
    );
    Ok(())
}

#[test]
fn a_tulajdonsagok_panel_jobb_gombja_csak_a_datum_es_kulcsszavak_soron_nyit_menut(
) -> Result<(), String> {
    let mut proba = Proba::uj_gyorstarral(680, PathBuf::from(".tmp/972-fiok"))?;
    proba.kep_kattintas(0, &[])?;
    proba.menupont_kattintas("menuView", "menuViewProperties")?;
    assert!(proba.app.global::<TulajdonsagAllapot>().get_nyitva());

    // más soron nincs menü
    panel_sorok(&mut proba, "Fájlméret")?;
    assert!(!panel_menut_keres(
        &mut proba,
        "propertiesMenuAdjustTimestamp"
    ));
    assert!(!panel_menut_keres(&mut proba, "propertiesMenuEditTags"));

    // a kulcsszavak tétele szürke, a panel valódi kulcsszavak területén nyílik a menü
    panel_sorok(&mut proba, "Fájlméret")?;
    jobb_kattint(&mut proba, 900.0, 552.0);
    assert_eq!(proba.app.global::<MenuAllapot>().get_nyitott(), 1005);
    let tetel = proba
        .app
        .global::<MenuAllapot>()
        .get_panelek()
        .iter()
        .flat_map(|panel| panel.tetelek.iter().collect::<Vec<_>>())
        .find(|tetel| tetel.azonosito == "propertiesMenuEditTags")
        .ok_or_else(|| "nincs kulcsszavak tétel".to_string())?;
    assert_eq!(tetel.felirat.as_str(), "Szerkesztési címkék");
    assert!(tetel.tiltott, "a kulcsszavak tétele nem szürke");
    proba.app.global::<MenuAllapot>().invoke_zarj();

    // az adatsorok közti Címkék sor ugyanezt a menüt adja
    panel_sorok(&mut proba, "Címkék")?;
    assert!(panel_menut_keres(&mut proba, "propertiesMenuEditTags"));
    proba.app.global::<MenuAllapot>().invoke_zarj();

    // a dátum tétele a meglévő párbeszédet nyitja valódi kattintással, két kijelölt képnél is
    // csak a panelen látott képre
    proba.kep_kattintas(1, &[slint::platform::Key::Control])?;
    assert_eq!(proba.app.get_kijelolt_db(), 2);
    let adatok = std::collections::HashMap::from([
        (
            std::ffi::OsString::from("album/0.jpg"),
            pr_index::AllapotAdat {
                felveteli_ido: Some("2022-05-10T14:30:00".to_owned()),
                fajl_ido: Some("2022-05-10T00:00:00".to_owned()),
                ..Default::default()
            },
        ),
        (
            std::ffi::OsString::from("album/1.jpg"),
            pr_index::AllapotAdat {
                felveteli_ido: Some("2022-06-01T08:15:00".to_owned()),
                fajl_ido: Some("2022-06-01T00:00:00".to_owned()),
                ..Default::default()
            },
        ),
    ]);
    proba
        .kezelo
        .allapot
        .borrow_mut()
        .felirat_adatok_beallit(adatok);
    for magassag in [675, 680, 685] {
        proba.ablak.set_size(PhysicalSize::new(1000, magassag));
        panel_sorok(&mut proba, "Fényképezőgép dátuma")?;
        proba.menupontok.borrow_mut().retain(|m| m.0 == -1);
        assert!(panel_menut_keres(
            &mut proba,
            "propertiesMenuAdjustTimestamp"
        ));
        proba.menut_rajzol();
        let (panel, sor) = proba
            .app
            .global::<MenuAllapot>()
            .get_panelek()
            .iter()
            .enumerate()
            .find_map(|(panel, adat)| {
                adat.tetelek
                    .iter()
                    .position(|tetel| tetel.azonosito == "propertiesMenuAdjustTimestamp")
                    .map(|sor| (panel, sor))
            })
            .ok_or_else(|| "nincs dátum tétel".to_string())?;
        let (_, _, x, y, szelesseg, menumagassag) = proba
            .menupontok
            .borrow()
            .iter()
            .find(|(p, s, ..)| *p == panel as i32 && *s == sor as i32)
            .copied()
            .ok_or_else(|| "nem rajzolódott ki a dátum tétel".to_string())?;
        datum_tetel_kepe(&proba, x as u32, y as u32)?;
        proba.kattint(x + szelesseg / 2.0, y + menumagassag / 2.0, &[]);
        assert!(
            proba.app.global::<IdobelyegAllapot>().get_nyitva(),
            "a dátum tétele nem nyitotta meg a párbeszédet"
        );
        assert_eq!(
            proba.app.global::<IdobelyegAllapot>().get_cim().as_str(),
            "Fotó dátumának módosítása"
        );
        let hatarido = std::time::Instant::now() + std::time::Duration::from_secs(3);
        while proba
            .app
            .global::<IdobelyegAllapot>()
            .get_jelenlegi_datum()
            .as_str()
            != "2022-06-01"
            && std::time::Instant::now() < hatarido
        {
            std::thread::sleep(std::time::Duration::from_millis(50));
            proba.kezelo.utem(&proba.app);
        }
        assert_eq!(
            proba
                .app
                .global::<IdobelyegAllapot>()
                .get_jelenlegi_datum()
                .as_str(),
            "2022-06-01",
            "több kijelölt kép mellett a panelen látható kép dátuma nyílik meg"
        );
        proba.app.global::<IdobelyegAllapot>().invoke_megse();
        proba.kezelo.utem(&proba.app);
    }
    Ok(())
}
