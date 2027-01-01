//! A mappaáthelyezés záró próbái (#937): a PicasaPy próbái alapján maradt esetek valódi
//! kattintással, húzással és billentyűvel. A próbakörnyezet a `tesztek` modulé.

use std::fs;
use std::path::Path;
use std::time::{Duration, Instant};

use slint::platform::{Key, WindowEvent};
use slint::{ComponentHandle, Model};

use super::tesztek::Kornyezet;
use super::Szakasz;
use crate::athelyezes::mappa::vedett::{self, Vedett};
use crate::beallitas_tar;
use crate::felulet_generalt::{MappaMuveletAllapot, MappaParbeszedFajta};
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

/// Egy másodpercnyi ütem: ami a háttérben még hátravan, addig megérkezik.
fn kozben_porog(k: &mut Kornyezet) {
    let vege = Instant::now() + Duration::from_secs(1);
    while Instant::now() < vege {
        k.p.kezelo.utem(&k.p.app);
        std::thread::sleep(Duration::from_millis(20));
    }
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
    // új kép a lemezen: újraolvasás esetén bekerülne a listába, így a hiánya bizonyít
    fs::copy(forras.join("a.jpg"), forras.join("b.jpg"))?;
    k.valaszt(&hianyzo_cel)?;

    k.menusor_athelyezes()?;
    k.var("a hibaablak", |k| k.lap() == AthelyezesLap::Hiba)?;

    assert!(
        k.hibaszoveg().contains("A célmappa nem található"),
        "{}",
        k.hibaszoveg()
    );
    assert_eq!(k.fotok(), fotok_elotte, "a képek listája nem változott");
    assert!(
        !k.fotok().contains(&forras.join("b.jpg")),
        "újraolvasás nem történt"
    );
    assert_eq!(k.p.aktiv_mappa_ut(), aktiv_elotte);
    assert!(k.sor(&forras).is_ok(), "a forrás sora megmaradt");
    assert!(forras.join("a.jpg").is_file());
    assert!(!hianyzo_cel.exists());
    assert!(
        matches!(k.p.kezelo.athelyezes.szakasz, Szakasz::Lezaras),
        "a háttérszál végzett"
    );
    kozben_porog(&mut k);
    // a háttérszál befejezése után sem kerül be az új kép: újraolvasás nem történt
    assert_eq!(
        k.fotok(),
        fotok_elotte,
        "a képek listája végül sem változott"
    );
    assert!(!k.fotok().contains(&forras.join("b.jpg")));
    Ok(())
}

fn szoveg(ut: &Path) -> String {
    ut.to_string_lossy().into_owned()
}

/// A figyelt, beolvasott, kizárt és bevont lista, valamint a sírkő felírása.
fn listak_irasa(k: &Kornyezet, regi: &Path) -> Eredmeny {
    fs::write(
        k.gyorstar.join("watchedfolders.txt"),
        pr_scan::watched::write_watched_folders(&[szoveg(&k.gyoker)]),
    )?;
    fs::write(
        k.gyorstar.join(beallitas_tar::SCANLIST_FAJL),
        pr_scan::scanlist::write_scan_list(
            &[szoveg(&k.gyoker)],
            &[szoveg(&regi.join("titkos"))],
            &[szoveg(&regi.join("bevont"))],
        ),
    )?;
    fs::write(
        k.gyorstar.join("mappakezelo_sirkovek.txt"),
        pr_scan::watched::write_watched_folders(&[szoveg(&regi.join("kivett"))]),
    )?;
    Ok(())
}

/// A listák a megadott útra mutatnak, a figyelt gyökér változatlan.
fn listak_ellenorzese(k: &Kornyezet, regi: &Path) -> Eredmeny {
    let figyelt =
        pr_scan::watched::read_watched_folders(&fs::read(k.gyorstar.join("watchedfolders.txt"))?)?;
    assert_eq!(figyelt, [szoveg(&k.gyoker)]);
    let lista = beallitas_tar::scanlista_beolvas(&k.gyorstar);
    assert_eq!(lista.scanned, [szoveg(&k.gyoker)]);
    assert_eq!(lista.excluded, [szoveg(&regi.join("titkos"))]);
    assert_eq!(lista.included, [szoveg(&regi.join("bevont"))]);
    let sirkovek = pr_scan::watched::read_watched_folders(&fs::read(
        k.gyorstar.join("mappakezelo_sirkovek.txt"),
    )?)?;
    assert_eq!(sirkovek, [szoveg(&regi.join("kivett"))]);
    Ok(())
}

#[test]
fn a_regi_helyen_ujra_letrehozott_mappa_mellett_a_horgony_nem_irodik_at() -> Eredmeny {
    let mut k = Kornyezet::uj()?;
    listak_irasa(&k, &k.gyoker)?;
    let index_ut = k.gyorstar.join(crate::munkasok::INDEX_FAJL);
    let mut index = pr_index::Index::megnyit(&index_ut)?;
    index.frissit(&pr_scan::fa_beolvas(&k.gyoker))?;
    drop(index);
    // élő keresőszállal: a felület új listája az indexet is átírná
    k.p.kezelo.inditsd_a_keresot(&k.p.app, &k.gyorstar);
    let fotok = k.fotok();
    assert!(!fotok.is_empty());
    // a teljes áthelyezés: a figyelt gyökér átkerül, a régi helyen mappa áll újra
    let uj = k
        .gyoker
        .parent()
        .ok_or("nincs szülő")?
        .join("máshol")
        .join("képek");
    fs::create_dir_all(uj.parent().ok_or("nincs szülő")?)?;
    crate::lomtar::atnevez_kivarva(&k.gyoker, &uj)?;
    fs::create_dir(&k.gyoker)?;
    let kapu = k.p.kezelo.mentes_kapu();
    let mut orzo = kapu.zar(&k.gyoker);
    orzo.sikerult(&uj);
    drop(orzo);
    let mut figyelo_sor = Vec::new();
    let (kesz, atvetel) = super::kiserok_atirasa(
        Some(&k.gyorstar),
        &k.gyoker,
        &mut figyelo_sor,
        k.gyoker.clone(),
        uj.clone(),
        None,
    );
    assert!(figyelo_sor.is_empty(), "a figyelő a régi úton marad");
    assert!(!kapu.atvette(1), "a felület még nem tud a mozgatásról");
    k.p.kezelo.mappa_athelyezve(&k.p.app, *kesz);
    super::atvetelre_var(atvetel, true, Some(&k.gyorstar));
    // a beillesztés eredménye nem ragad be, a régi úton kért mentés viszont az új helyre megy (#1135)
    assert!(kapu.atvette(1), "a mentések eredménye mehet");
    let kep = Path::new("Nyári képek").join("a.jpg");
    let jog = kapu.iras_kezd(&k.gyoker.join(&kep), kapu.atvett());
    assert_eq!(jog.ut(), uj.join(&kep));
    drop(jog);

    kozben_porog(&mut k);

    assert_eq!(k.p.kezelo.gyoker, k.gyoker, "a futó program gyökere marad");
    assert_eq!(k.fotok(), fotok, "a képtár sorai a régi úton maradnak");
    listak_ellenorzese(&k, &k.gyoker)?;
    let index = pr_index::Index::megnyit(&index_ut)?;
    assert_eq!(
        index.kepek(&k.gyoker.join("Nyári képek"))?.len(),
        1,
        "az index marad"
    );
    assert!(index.kepek(&uj.join("Nyári képek"))?.is_empty());
    Ok(())
}

#[test]
fn az_almappa_athelyezesekor_a_kizart_almappa_az_uj_helyen_is_kizart_marad() -> Eredmeny {
    let k = Kornyezet::uj()?;
    let forras = k.mappa("Nyári képek");
    listak_irasa(&k, &forras)?;
    let uj = k.mappa("Cél mappa").join("Nyári képek");
    crate::lomtar::atnevez_kivarva(&forras, &uj)?;
    // a régi néven újra mappa áll, de ez nem a figyelt gyökér: a listák átíródnak
    fs::create_dir_all(&forras)?;
    let mut figyelo_sor = Vec::new();
    let (_kesz, _atvetel) = super::kiserok_atirasa(
        Some(&k.gyorstar),
        &k.gyoker,
        &mut figyelo_sor,
        forras.clone(),
        uj.clone(),
        None,
    );

    assert_eq!(figyelo_sor, [(forras, uj.clone())], "a figyelő követi");
    listak_ellenorzese(&k, &uj)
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
    k.var("a kép a szerkesztőben", |k| {
        k.p.app.get_szerkeszto_allapot().szerkesztheto
    })?;

    // nyitott néző mellett az oldalsáv takarva van: az ablakot a mappa menüjének útja nyitja
    k.p.kezelo.mappa_tulajdonsag_nyitas(forras.clone());
    k.var("a tulajdonságok ablaka", |k| {
        k.lap() == AthelyezesLap::UjMappa
    })?;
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
