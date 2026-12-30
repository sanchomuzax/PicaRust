//! A mappaáthelyezés záró próbái (#937): a PicasaPy próbái alapján maradt esetek valódi
//! kattintással, húzással és billentyűvel. A próbakörnyezet a `tesztek` modulé.

use std::fs;
use std::path::Path;

use slint::platform::{Key, PointerEventButton, WindowEvent};
use slint::{ComponentHandle, LogicalPosition, Model};

use super::tesztek::Kornyezet;
use super::{listakat_atir, Szakasz};
use crate::athelyezes::mappa::vedett::{self, Vedett};
use crate::beallitas_tar;
use crate::felulet_generalt::{MappaMuveletAllapot, MappaParbeszedFajta};
use crate::kepernyokep::racs_tesztek::TesztMappa;
use crate::{AthelyezesLap, MenuAllapot, UjMappaAllapot};

type Eredmeny = Result<(), Box<dyn std::error::Error>>;

/// A nyitott menü tételének szürke állapota.
fn tetel_szurke(k: &Kornyezet, azonosito: &str) -> Result<bool, Box<dyn std::error::Error>> {
    let panelek = k.p.app.global::<MenuAllapot>().get_panelek();
    panelek
        .iter()
        .flat_map(|adat| adat.tetelek.iter().collect::<Vec<_>>())
        .find(|tetel| tetel.azonosito == azonosito)
        .map(|tetel| tetel.tiltott)
        .ok_or_else(|| format!("nincs {azonosito} a menükben").into())
}

/// A sor közepének függőleges helye az oldalsávon.
fn sor_y(k: &mut Kornyezet, ut: &Path) -> Result<f32, Box<dyn std::error::Error>> {
    k.p.menut_rajzol();
    let sor = k.sor(ut)?;
    Ok(k.p.app.get_mappafejlec_y() + 33.0 + 22.0 * sor as f32)
}

fn billentyu(k: &Kornyezet, gomb: Key) {
    let ablak = k.p.app.window();
    ablak.dispatch_event(WindowEvent::KeyPressed { text: gomb.into() });
    ablak.dispatch_event(WindowEvent::KeyReleased { text: gomb.into() });
}

/// A tulajdonságok ablakának megnyitása a mappasor dupla kattintásakor.
fn tulajdonsag_nyit(k: &mut Kornyezet, mappa: &Path) -> Eredmeny {
    let y = sor_y(k, mappa)?;
    k.p.kattint(80.0, y, &[]);
    k.p.menut_rajzol();
    k.p.kattint(80.0, y, &[]);
    k.var("a tulajdonságok ablaka", |k| {
        k.lap() == AthelyezesLap::UjMappa
    })?;
    k.p.menut_rajzol();
    Ok(())
}

/// A Név mező teljes cseréje és az OK gomb valódi kattintása.
fn atnevez(k: &mut Kornyezet, uj_nev: &str) {
    k.p.menut_rajzol();
    k.p.kattint(603.0, 231.0, &[]);
    let ablak = k.p.app.window();
    ablak.dispatch_event(WindowEvent::KeyPressed {
        text: Key::Control.into(),
    });
    ablak.dispatch_event(WindowEvent::KeyPressed { text: "a".into() });
    ablak.dispatch_event(WindowEvent::KeyReleased { text: "a".into() });
    ablak.dispatch_event(WindowEvent::KeyReleased {
        text: Key::Control.into(),
    });
    for betu in uj_nev.chars() {
        let szoveg: slint::SharedString = betu.to_string().into();
        ablak.dispatch_event(WindowEvent::KeyPressed {
            text: szoveg.clone(),
        });
        ablak.dispatch_event(WindowEvent::KeyReleased { text: szoveg });
    }
    k.p.kezelo.utem(&k.p.app);
    k.p.menut_rajzol();
    k.p.kattint(644.0, 472.0, &[]);
    k.p.kezelo.utem(&k.p.app);
}

#[test]
fn a_sikertelen_athelyezes_nem_olvas_ujra_es_a_hiba_nyitas_nelkul_megjelenik() -> Eredmeny {
    let mut k = Kornyezet::uj()?;
    let forras = k.mappa("Nyári képek");
    let hianyzo_cel = k.gyoker.join("Nincs ilyen cél");
    assert_eq!(k.lap(), AthelyezesLap::Nincs, "induláskor nincs párbeszéd");
    k.bal_kattintas_a_soron(&forras)?;
    let fotok_elotte = k.fotok();
    let aktiv_elotte = k.p.aktiv_mappa_ut();
    k.valaszt(&hianyzo_cel)?;

    k.menusor_athelyezes()?;
    k.var("a hibaablak", |k| k.lap() == AthelyezesLap::Hiba)?;

    assert!(
        k.hibaszoveg().contains("A célmappa nem található"),
        "{}",
        k.hibaszoveg()
    );
    assert_eq!(k.fotok(), fotok_elotte, "a képek listája nem változott");
    assert_eq!(k.p.aktiv_mappa_ut(), aktiv_elotte);
    assert!(k.sor(&forras).is_ok(), "a forrás sora megmaradt");
    assert!(forras.join("a.jpg").is_file());
    assert!(!hianyzo_cel.exists());
    k.var("a háttérszál vége", |k| {
        matches!(k.p.kezelo.athelyezes.szakasz, Szakasz::Nyugalom)
    })
}

#[test]
fn a_regi_helyen_ujra_letrehozott_mappa_mellett_a_horgony_nem_irodik_at() -> Eredmeny {
    let alap = TesztMappa::uj("mappa-horgony")?;
    let gyorstar = alap.0.join("gyorstar");
    fs::create_dir_all(&gyorstar)?;
    let gyoker = alap.0.join("képek");
    let uj = alap.0.join("máshol").join("képek");
    let szoveg = |ut: &Path| ut.to_string_lossy().into_owned();
    fs::write(
        gyorstar.join("watchedfolders.txt"),
        pr_scan::watched::write_watched_folders(&[szoveg(&gyoker)]),
    )?;
    fs::write(
        gyorstar.join(beallitas_tar::SCANLIST_FAJL),
        pr_scan::scanlist::write_scan_list(&[], &[szoveg(&gyoker.join("titkos"))], &[]),
    )?;
    // a régi néven már másik mappa áll, ezért a horgony nem követi az áthelyezést
    fs::create_dir_all(&gyoker)?;

    assert!(listakat_atir(&gyorstar, &gyoker, &gyoker, &uj));

    let figyelt =
        pr_scan::watched::read_watched_folders(&fs::read(gyorstar.join("watchedfolders.txt"))?)?;
    assert_eq!(figyelt, [szoveg(&gyoker)]);
    let lista = beallitas_tar::scanlista_beolvas(&gyorstar);
    assert_eq!(lista.excluded, [szoveg(&gyoker.join("titkos"))]);
    Ok(())
}

#[test]
fn a_szerkesztes_alatt_allo_kep_mappaja_nem_nevezheto_at() -> Eredmeny {
    let mut k = Kornyezet::uj()?;
    let forras = k.mappa("Nyári képek");
    let cel = k.mappa("Új név");
    k.bal_kattintas_a_soron(&forras)?;
    let id = k
        .fotok()
        .iter()
        .position(|ut| ut == &forras.join("a.jpg"))
        .ok_or("nincs kép")?;
    k.p.app.invoke_kep_megnyitva(i32::try_from(id)?);
    assert!(k.p.app.get_nezo_nyitva());

    tulajdonsag_nyit(&mut k, &forras)?;
    atnevez(&mut k, "Új név");
    k.var("az átnevezés hibája", |k| {
        k.p.app
            .global::<UjMappaAllapot>()
            .get_hiba()
            .contains("szerkesztés alatt")
    })?;

    assert_eq!(k.lap(), AthelyezesLap::UjMappa, "az ablak nyitva marad");
    assert!(forras.join("a.jpg").is_file());
    assert!(!cel.exists());
    Ok(())
}

#[test]
fn az_indexhiba_mellett_a_lemezes_atnevezes_nem_indul_el() -> Eredmeny {
    let mut k = Kornyezet::uj()?;
    let forras = k.mappa("Nyári képek");
    let cel = k.mappa("Új név");
    // az index helyén mappa áll: az index nem nyitható meg
    fs::create_dir_all(k.gyorstar.join(crate::munkasok::INDEX_FAJL))?;
    k.bal_kattintas_a_soron(&forras)?;

    tulajdonsag_nyit(&mut k, &forras)?;
    atnevez(&mut k, "Új név");
    k.var("az index hibája", |k| {
        k.p.app
            .global::<UjMappaAllapot>()
            .get_hiba()
            .contains("index")
    })?;

    assert!(forras.join("a.jpg").is_file(), "a forrás ép maradt");
    assert!(!cel.exists(), "a cél nem jött létre");
    Ok(())
}

#[test]
fn a_vedett_mappan_a_torles_tetele_valtozatlan_es_a_kerdese_megnyilik() -> Eredmeny {
    let mut k = Kornyezet::uj()?;
    let forras = k.mappa("Nyári képek");
    vedett::feluleti_beallit(Vedett::uj(None, vec![forras.clone()]));
    k.bal_kattintas_a_soron(&forras)?;

    k.mappa_menu();
    assert!(tetel_szurke(&k, "menuFolderMove")?, "az áthelyezés szürke");
    assert!(
        !tetel_szurke(&k, "menuFolderDelete")?,
        "a törlés tétele nem változik"
    );
    k.p.app.global::<MenuAllapot>().invoke_zarj();
    k.jobb_kattintas_a_soron(&forras)?;
    assert!(tetel_szurke(&k, "folderMenuMoveFolder")?);
    assert!(!tetel_szurke(&k, "folderMenuDeleteFolder")?);

    k.nyitott_tetel("folderMenuDeleteFolder")?;
    k.p.kezelo.utem(&k.p.app);
    assert_eq!(
        k.p.app.global::<MappaMuveletAllapot>().get_parbeszed(),
        MappaParbeszedFajta::Torles,
        "a törlés kérdése megnyílik"
    );
    billentyu(&k, Key::Escape);
    k.p.kezelo.utem(&k.p.app);
    assert_eq!(
        k.p.app.global::<MappaMuveletAllapot>().get_parbeszed(),
        MappaParbeszedFajta::Nincs
    );
    assert!(forras.join("a.jpg").is_file());
    assert!(k.hivasok().is_empty(), "választó nem nyílt");
    Ok(())
}

#[test]
fn a_mappasor_huzasa_nem_mozditja_a_mappat() -> Eredmeny {
    let mut k = Kornyezet::uj()?;
    let forras = k.mappa("Nyári képek");
    let cel = k.mappa("Cél mappa");
    let ini_elotte = fs::read(forras.join(".picasa.ini"))?;
    let fotok_elotte = k.fotok();
    let (y0, y1) = (sor_y(&mut k, &forras)?, sor_y(&mut k, &cel)?);

    let ablak = k.p.app.window();
    let kezdo = LogicalPosition::new(80.0, y0);
    ablak.dispatch_event(WindowEvent::PointerMoved { position: kezdo });
    ablak.dispatch_event(WindowEvent::PointerPressed {
        position: kezdo,
        button: PointerEventButton::Left,
    });
    for lepes in 1..=4 {
        let y = y0 + (y1 - y0) * lepes as f32 / 4.0;
        ablak.dispatch_event(WindowEvent::PointerMoved {
            position: LogicalPosition::new(80.0, y),
        });
        k.p.kezelo.utem(&k.p.app);
    }
    ablak.dispatch_event(WindowEvent::PointerReleased {
        position: LogicalPosition::new(80.0, y1),
        button: PointerEventButton::Left,
    });
    k.p.kezelo.utem(&k.p.app);
    k.var("a háttérszál vége", |k| {
        matches!(k.p.kezelo.athelyezes.szakasz, Szakasz::Nyugalom)
    })?;

    assert!(forras.join("a.jpg").is_file(), "a forrás a helyén maradt");
    assert!(!cel.join("Nyári képek").exists(), "a célban nincs másolat");
    assert_eq!(fs::read(forras.join(".picasa.ini"))?, ini_elotte);
    assert_eq!(k.fotok(), fotok_elotte);
    assert_eq!(k.lap(), AthelyezesLap::Nincs);
    assert!(k.hivasok().is_empty(), "választó nem nyílt");
    Ok(())
}
