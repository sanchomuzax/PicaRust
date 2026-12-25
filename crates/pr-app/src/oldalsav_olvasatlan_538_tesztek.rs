//! A #538 három ritkább eset elfogadási tesztjei: az olvasatlan jelölés visszatérése.

use crate::munkasok::egyszeri::FigyeloEmlek;
use std::path::Path;
use std::time::{Duration, Instant};

use slint::platform::WindowEvent;
use slint::PhysicalSize;

use super::super::mappalista_felulet_tesztek::TesztGyorstar;
use super::{
    harmadik_kep_ir, index_olvasatlan, inditas, kep_ir, masodik_kep_ir, megnyit_kattintassal,
    olvasatlan, varj_az_index_irasra, varj_eredmenyre,
};
use crate::albumok_olvasas::AlbumForras;
use crate::felulet::*;
use crate::munkasok::{Eredmeny, KeresoKeres, INDEX_FAJL};
use crate::olvasatlan_torles::{self, FuggobenOlvasott};
use crate::szurogombok::SzuroAllapot;
use crate::ures_allapot::tesztek::probaablak;

fn kilepes_es_ellenorzes_hatarido(
    app: &AppWindow,
    gyorstar: &Path,
    gyoker: &Path,
    mappa: &Path,
    elvart_olvasatlan: bool,
) -> Result<(), String> {
    let kezelo_ujra = inditas(app, gyorstar, gyoker)?;
    assert_eq!(
        olvasatlan(&kezelo_ujra, mappa)?,
        elvart_olvasatlan,
        "újraindítás után váratlan olvasatlan állapot: {}",
        mappa.display()
    );
    Ok(())
}

/// A teljes kilépés ideje, ahogy a program teszi: a bezárási esemény, majd az eseményhurok vége
/// után még egyszer a közös kilépési várakozás.
fn teljes_kilepes_ideje(app: &AppWindow, kezelo: &Kezelo) -> Duration {
    let (iro, torles) = kezelo.oldalsav_kezelo.borrow().kilepo_varakozasok();
    let kezdet = Instant::now();
    app.window().dispatch_event(WindowEvent::CloseRequested);
    oldalsav_felulet::varj_kilepeskor(iro.as_deref(), torles.as_ref(), None);
    kezdet.elapsed()
}

#[test]
fn a_felulet_ertesitese_elotti_kilepes_utan_sem_olvasatlan_es_max_ket_mp() -> Result<(), String> {
    let gyorstar = TesztGyorstar::uj("olvasatlan-538-kilepes-frissites-kozben")?;
    let gyoker = gyorstar.0.join("keptar");
    let mappa = gyoker.join("mappa");
    kep_ir(&mappa, 70)?;
    let (ablak, app) = probaablak()?;
    ablak.set_size(PhysicalSize::new(1000, 680));

    let mut kezelo = inditas(&app, &gyorstar.0, &gyoker)?;
    megnyit_kattintassal(&ablak, &app, &mut kezelo, &mappa)?;
    let mut elozo = pr_scan::fa_beolvas(&gyoker);
    let mut albumok = AlbumForras::uj(&gyorstar.0);
    albumok.olvas(&elozo);
    let mut emlek = FigyeloEmlek::default();

    masodik_kep_ir(&mappa, 100)?;
    assert_eq!(
        crate::munkasok::mappafigyelo_lepes_gyorstarral(
            &gyoker,
            &gyorstar.0,
            &mut elozo,
            &mut emlek,
            kezelo.eredmeny_kuldo(),
        ),
        Some(true)
    );
    varj_eredmenyre(&app, &mut kezelo, |e| {
        matches!(e, Eredmeny::Valtozasok { .. })
    })?;
    assert!(olvasatlan(&kezelo, &mappa)?);

    // megnyitjuk a mappát még az indexfrissítés előtt, és a korai törlés befejeződik
    kezelo
        .oldalsav_kezelo
        .borrow_mut()
        .olvasatlan_torlese(&mappa.to_string_lossy());
    varj_az_index_irasra(&app, &mut kezelo)?;

    // a háttérbeli indexfrissítés lefutott (az új kép és az olvasatlan jelölés már az indexben
    // van), de a felület még nem kapta meg az AlbumAdat-ot; közben az indexsor 250 ezredmásodpercig foglalt
    let _ = albumok.frissites(&elozo, true);
    let (indult_ki, indult_be) = std::sync::mpsc::channel();
    let index_ut = gyorstar.0.join(INDEX_FAJL);
    let keslelteto = std::thread::spawn(move || {
        let _sor = crate::index_sor::sorra_var(&index_ut);
        let _ = indult_ki.send(());
        std::thread::sleep(Duration::from_millis(250));
    });
    indult_be
        .recv_timeout(Duration::from_secs(10))
        .map_err(|h| format!("az indexsor késleltetése nem indult el: {h}"))?;

    let eltelt = teljes_kilepes_ideje(&app, &kezelo);
    keslelteto
        .join()
        .map_err(|_| "az indexsor késleltető szála pánikolt")?;
    assert!(
        eltelt <= Duration::from_secs(2),
        "a kilépés túl sokáig tartott: {eltelt:?}"
    );
    drop(kezelo);

    kilepes_es_ellenorzes_hatarido(&app, &gyorstar.0, &gyoker, &mappa, false)?;
    assert!(index_olvasatlan(&gyorstar.0)?.is_empty());
    Ok(())
}

#[test]
fn zart_indexsornal_a_kilepes_ket_masodpercen_belul_kilep_es_ujrainditas_utan_sem_olvasatlan(
) -> Result<(), String> {
    let gyorstar = TesztGyorstar::uj("olvasatlan-538-kilepes-hatarido")?;
    let gyoker = gyorstar.0.join("keptar");
    let mappa = gyoker.join("mappa");
    kep_ir(&mappa, 70)?;
    let (ablak, app) = probaablak()?;
    ablak.set_size(PhysicalSize::new(1000, 680));

    let mut kezelo = inditas(&app, &gyorstar.0, &gyoker)?;
    megnyit_kattintassal(&ablak, &app, &mut kezelo, &mappa)?;
    let mut elozo = pr_scan::fa_beolvas(&gyoker);
    let mut emlek = FigyeloEmlek::default();
    masodik_kep_ir(&mappa, 100)?;
    assert_eq!(
        crate::munkasok::mappafigyelo_lepes_gyorstarral(
            &gyoker,
            &gyorstar.0,
            &mut elozo,
            &mut emlek,
            kezelo.eredmeny_kuldo(),
        ),
        Some(true)
    );
    varj_eredmenyre(&app, &mut kezelo, |e| {
        matches!(e, Eredmeny::Valtozasok { .. })
    })?;
    kezelo
        .oldalsav_kezelo
        .borrow_mut()
        .olvasatlan_torlese(&mappa.to_string_lossy());

    // az indexsor a 2 másodperces kilépési határidőn túl is foglalt
    let (felold_ki, felold_be) = std::sync::mpsc::channel::<()>();
    let (zarva_ki, zarva_be) = std::sync::mpsc::channel::<()>();
    let index_ut = gyorstar.0.join(INDEX_FAJL);
    let zarolo = std::thread::spawn(move || {
        let _sor = crate::index_sor::sorra_var(&index_ut);
        let _ = zarva_ki.send(());
        let _ = felold_be.recv();
    });
    zarva_be
        .recv_timeout(Duration::from_secs(10))
        .map_err(|h| format!("az indexsor zárolása nem indult el: {h}"))?;

    let eltelt = teljes_kilepes_ideje(&app, &kezelo);
    let _ = felold_ki.send(());
    zarolo
        .join()
        .map_err(|_| "az indexsor zároló szála pánikolt")?;
    assert!(
        eltelt >= Duration::from_millis(1900),
        "a foglalt indexsornál a kilépés nem várta ki a határidőt: {eltelt:?}"
    );
    // a 100 ms a terhelt gép ütemezésének tartaléka; egy második várakozás 2 másodperccel lenne több
    assert!(
        eltelt <= Duration::from_millis(2100),
        "a kilépés a második várakozással együtt túllépte a 2 másodperces határidőt: {eltelt:?}"
    );
    let varakozas = kezelo
        .oldalsav_kezelo
        .borrow()
        .olvasatlan_torles_varakozas();
    drop(kezelo);
    if let Some(varakozas) = varakozas {
        varakozas.kivar();
    }

    kilepes_es_ellenorzes_hatarido(&app, &gyorstar.0, &gyoker, &mappa, false)?;

    // a zárás után érkező újabb kép viszont újraindításkor továbbra is olvasatlan
    harmadik_kep_ir(&mappa, 140)?;
    kilepes_es_ellenorzes_hatarido(&app, &gyorstar.0, &gyoker, &mappa, true)?;
    Ok(())
}

#[test]
fn harom_indexhiba_utan_az_index_nelkuli_lista_nem_uriti_a_fuggo_torlest() -> Result<(), String> {
    let gyorstar = TesztGyorstar::uj("olvasatlan-538-harom-hiba")?;
    let gyoker = gyorstar.0.join("keptar");
    let mappa = gyoker.join("mappa");
    kep_ir(&mappa, 70)?;
    let (ablak, app) = probaablak()?;
    ablak.set_size(PhysicalSize::new(1000, 680));

    let mut kezelo = inditas(&app, &gyorstar.0, &gyoker)?;
    megnyit_kattintassal(&ablak, &app, &mut kezelo, &mappa)?;
    let mut elozo = pr_scan::fa_beolvas(&gyoker);
    let mut albumok = AlbumForras::uj(&gyorstar.0);
    albumok.olvas(&elozo);
    let mut emlek = FigyeloEmlek::default();

    masodik_kep_ir(&mappa, 100)?;
    assert_eq!(
        crate::munkasok::figyelt_gyokerek::mappafigyelo_lepes(
            &gyoker,
            &gyorstar.0,
            &mut elozo,
            &mut emlek,
            kezelo.eredmeny_kuldo(),
        ),
        Some(true)
    );
    varj_eredmenyre(&app, &mut kezelo, |e| {
        matches!(e, Eredmeny::Valtozasok { .. })
    })?;
    kezelo
        .oldalsav_kezelo
        .borrow_mut()
        .olvasatlan_torlese(&mappa.to_string_lossy());
    varj_az_index_irasra(&app, &mut kezelo)?;

    // három egymás utáni indexhiba -> index nélküli lista (a mappafigyelő útvonala)
    std::fs::write(
        mappa.join(".picasa.ini"),
        "[.album:uj]\nname=Uj\ntoken=uj\n",
    )
    .map_err(|h| h.to_string())?;
    let index_ut = gyorstar.0.join(INDEX_FAJL);
    let mentett_index = gyorstar.0.join("index.sqlite.bak");
    std::fs::rename(&index_ut, &mentett_index).map_err(|h| h.to_string())?;
    std::fs::create_dir(&index_ut).map_err(|h| h.to_string())?;

    let figyelo_ki = kezelo.eredmeny_kuldo().clone();
    let _jelzo = crate::munkasok::figyelt_gyokerek::indit_mappafigyelot_figyelt_gyokerekkel(
        gyoker.clone(),
        gyorstar.0.clone(),
        emlek.ismert,
        elozo,
        figyelo_ki,
        Some(albumok),
    );

    // 3 * 1 mp után jön az index nélküli lista az ini új albumával
    let hatar = Instant::now() + Duration::from_secs(12);
    let mut jott_lista = false;
    while Instant::now() < hatar {
        while let Ok(eredmeny) = kezelo.be.try_recv() {
            kezelo.egy_eredmeny(&app, eredmeny);
        }
        if kezelo
            .oldalsav_kezelo
            .borrow()
            .albumok
            .albumlista
            .albumok()
            .iter()
            .any(|sor| sor.token() == "uj")
        {
            jott_lista = true;
            break;
        }
        std::thread::sleep(Duration::from_millis(20));
    }
    assert!(jott_lista, "a három indexhiba után nem jött tartalék lista");

    // helyreállítjuk az indexet, és megvárjuk a következő (valódi) indexfrissítést
    std::fs::remove_dir(&index_ut).map_err(|h| h.to_string())?;
    std::fs::rename(&mentett_index, &index_ut).map_err(|h| h.to_string())?;

    let mut van_valodi_frissites = false;
    let hatar = Instant::now() + Duration::from_secs(6);
    while Instant::now() < hatar {
        while let Ok(eredmeny) = kezelo.be.try_recv() {
            if matches!(eredmeny, Eredmeny::AlbumAdat(..)) {
                van_valodi_frissites = true;
            }
            kezelo.egy_eredmeny(&app, eredmeny);
        }
        if van_valodi_frissites {
            break;
        }
        std::thread::sleep(Duration::from_millis(20));
    }
    assert!(
        van_valodi_frissites,
        "az index helyreállása után nem érkezett valódi AlbumAdat-frissítés"
    );
    varj_az_index_irasra(&app, &mut kezelo)?;
    assert!(!olvasatlan(&kezelo, &mappa)?);
    drop(kezelo);

    let kezelo_ujra = inditas(&app, &gyorstar.0, &gyoker)?;
    assert!(
        !olvasatlan(&kezelo_ujra, &mappa)?,
        "a három indexhiba után kiürült a függő törlés, újraindításkor félkövér maradt"
    );
    assert!(index_olvasatlan(&gyorstar.0)?.is_empty());
    Ok(())
}

#[test]
fn a_keresoszal_ket_koros_indexhibaja_nem_torli_idore_elott_a_fuggo_torlest() -> Result<(), String>
{
    let gyorstar = TesztGyorstar::uj("olvasatlan-538-kereso-ket-kor")?;
    let gyoker = gyorstar.0.join("keptar");
    let mappa = gyoker.join("mappa");
    kep_ir(&mappa, 70)?;
    let (ablak, app) = probaablak()?;
    ablak.set_size(PhysicalSize::new(1000, 680));

    let mut kezelo = inditas(&app, &gyorstar.0, &gyoker)?;
    megnyit_kattintassal(&ablak, &app, &mut kezelo, &mappa)?;

    masodik_kep_ir(&mappa, 100)?;
    let uj_mappak = pr_scan::fa_beolvas(&gyoker);
    kezelo.egy_eredmeny(&app, Eredmeny::MappakUjratoltes(uj_mappak.clone()));
    varj_eredmenyre(&app, &mut kezelo, |e| {
        matches!(e, Eredmeny::Valtozasok { .. })
    })?;
    kezelo
        .oldalsav_kezelo
        .borrow_mut()
        .olvasatlan_torlese(&mappa.to_string_lossy());
    varj_az_index_irasra(&app, &mut kezelo)?;

    // 1. kör: a keresőszál Mappak-at kap, miközben az index hibás
    kezelo.inditsd_a_keresot(&app, &gyorstar.0);
    let index_ut = gyorstar.0.join(INDEX_FAJL);
    let mentett_index = gyorstar.0.join("index.sqlite.bak");
    std::fs::rename(&index_ut, &mentett_index).map_err(|h| h.to_string())?;
    std::fs::create_dir(&index_ut).map_err(|h| h.to_string())?;

    let kereso_ki = kezelo
        .kereses
        .borrow()
        .teszt_kereso_kuldo()
        .ok_or("nincs keresőküldő")?;
    kereso_ki
        .send(KeresoKeres::Mappak(uj_mappak.clone()))
        .map_err(|h| h.to_string())?;
    kereso_ki
        .send(KeresoKeres::Szures {
            sorszam: 1,
            szuro: SzuroAllapot::default().kereses("kep"),
            rejtettek_latszanak: false,
        })
        .map_err(|h| h.to_string())?;
    varj_eredmenyre(&app, &mut kezelo, |e| {
        matches!(e, Eredmeny::Kereses { sorszam: 1, .. })
    })?;

    // 2. kör: az index helyreáll, és jön a külön AllapotAdatok kérés
    std::fs::remove_dir(&index_ut).map_err(|h| h.to_string())?;
    std::fs::rename(&mentett_index, &index_ut).map_err(|h| h.to_string())?;
    kezelo.kereses.borrow_mut().teszt_allapot_adatkeres()?;
    varj_eredmenyre(&app, &mut kezelo, |e| {
        matches!(e, Eredmeny::AllapotAdatok { .. })
    })?;
    varj_az_index_irasra(&app, &mut kezelo)?;

    // 3. kör: az első valóban sikeres Mappak + AllapotAdatok frissítés
    kezelo.kereses.borrow_mut().mappak_valtoztak(uj_mappak);
    varj_eredmenyre(&app, &mut kezelo, |e| {
        matches!(e, Eredmeny::AllapotAdatok { .. })
    })?;
    varj_az_index_irasra(&app, &mut kezelo)?;
    drop(kezelo);

    let kezelo_ujra = inditas(&app, &gyorstar.0, &gyoker)?;
    assert!(
        !olvasatlan(&kezelo_ujra, &mappa)?,
        "a kétkörös indexhiba után kiürült a függő törlés, újraindításkor félkövér maradt"
    );
    assert!(index_olvasatlan(&gyorstar.0)?.is_empty());
    Ok(())
}

#[test]
fn az_ures_kilepesi_keplista_valodi_bezaraskor_kiuriti_a_regi_u_bejegyzest_664(
) -> Result<(), String> {
    let gyorstar = TesztGyorstar::uj("olvasatlan-664-ures-kilepes")?;
    let gyoker = gyorstar.0.join("keptar");
    let mappa = gyoker.join("mappa");
    kep_ir(&mappa, 70)?;
    let (_ablak, app) = probaablak()?;
    let index_ut = gyorstar.0.join(INDEX_FAJL);

    // A mappa olvasatlan állapotával indulunk, de az előző U bejegyzést csak a program indulása
    // után írjuk lemezre. Így a mostani munkamenet megnyitása valóban üres képlistával érkezik.
    let mut kezelo = inditas(&app, &gyorstar.0, &gyoker)?;
    let mut index = pr_index::Index::megnyit(&index_ut).map_err(|hiba| hiba.to_string())?;
    index
        .olvasatlanra_allit(&mappa)
        .map_err(|hiba| hiba.to_string())?;
    drop(index);
    drop(kezelo);
    kezelo = inditas(&app, &gyorstar.0, &gyoker)?;
    assert!(
        olvasatlan(&kezelo, &mappa)?,
        "a mappa olvasatlan állapotú induláskor"
    );

    // A már elindult munkamenet nem ismerheti ezt a korábbi bejegyzést képlistaként.
    let kep = mappa.join("kep.png");
    olvasatlan_torles::tesztek::teszt_fuggoben_olvasott_ir(
        &index_ut,
        &[(mappa.clone(), vec![kep.clone()])],
    )
    .map_err(|hiba| hiba.to_string())?;
    olvasatlan_torles::fuggoben_olvasott_ujabb_kep_jelol(
        &index_ut,
        &[FuggobenOlvasott {
            mappa: mappa.clone(),
            kepek: vec![kep.clone()],
            ujabb_kep: true,
        }],
    )
    .map_err(|hiba| hiba.to_string())?;
    assert_eq!(
        olvasatlan_torles::fuggoben_olvasott_beolvas(&index_ut),
        vec![FuggobenOlvasott {
            mappa: mappa.clone(),
            kepek: vec![kep.clone()],
            ujabb_kep: true,
        }],
        "az előző munkamenet U jelzője ténylegesen lemezre került"
    );
    // A jelölt mappát megnyitjuk, miközben az indexsor foglalt.
    assert!(
        olvasatlan(&kezelo, &mappa)?,
        "a régi U jelző olvasatlanná teszi a sort"
    );
    let (felold_ki, felold_be) = std::sync::mpsc::channel::<()>();
    let (zarva_ki, zarva_be) = std::sync::mpsc::channel::<()>();
    let zarolo_index_ut = index_ut.clone();
    let zarolo = std::thread::spawn(move || {
        let _sor = crate::index_sor::sorra_var(&zarolo_index_ut);
        let _ = zarva_ki.send(());
        let _ = felold_be.recv();
    });
    zarva_be
        .recv_timeout(Duration::from_secs(10))
        .map_err(|hiba| format!("az indexsor zárolása nem indult el: {hiba}"))?;
    kezelo
        .oldalsav_kezelo
        .borrow_mut()
        .olvasatlan_torlese(&mappa.to_string_lossy());

    // Az első valódi CloseRequested mentése után oldjuk fel a zárat, hogy a kilépés megvárja a
    // függő TSV-írást és az indexműveletet is.
    let kiirva = olvasatlan_torles::teszt_kilepo_iras_jelzo(&index_ut);
    let feloldo = std::thread::spawn(move || {
        let _ = kiirva.recv_timeout(Duration::from_secs(15));
        let _ = felold_ki.send(());
    });
    app.window().dispatch_event(WindowEvent::CloseRequested);
    let (iro, torles) = kezelo.oldalsav_kezelo.borrow().kilepo_varakozasok();
    oldalsav_felulet::varj_kilepeskor(iro.as_deref(), torles.as_ref(), None);
    feloldo
        .join()
        .map_err(|_| "az indexsor feloldó szála pánikolt")?;
    zarolo
        .join()
        .map_err(|_| "az indexsort zároló szála pánikolt")?;
    if let Some(torles) = torles {
        torles.kivar();
    }

    let tsv = index_ut.with_file_name("fuggoben_olvasott.tsv");
    assert!(
        !tsv.exists(),
        "az üres képlistával feldolgozott megnyitás törli a régi U bejegyzést"
    );
    drop(kezelo);
    let ujraindult = inditas(&app, &gyorstar.0, &gyoker)?;
    assert!(
        !olvasatlan(&ujraindult, &mappa)?,
        "a megnyitott mappa újraindítás után olvasott marad"
    );
    Ok(())
}

#[test]
fn az_osszevont_mappasor_valodi_bezaras_utan_teljesen_kikerul_a_tsvbol_664() -> Result<(), String> {
    let gyorstar = TesztGyorstar::uj("olvasatlan-664-osszevont-regi-u")?;
    let gyoker = gyorstar.0.join("keptar");
    let mappa = gyoker.join("mappa");
    kep_ir(&mappa, 70)?;
    masodik_kep_ir(&mappa, 100)?;
    let (_ablak, app) = probaablak()?;
    let index_ut = gyorstar.0.join(INDEX_FAJL);

    let elso_kezelo = inditas(&app, &gyorstar.0, &gyoker)?;
    let mut index = pr_index::Index::megnyit(&index_ut).map_err(|hiba| hiba.to_string())?;
    index
        .olvasatlanra_allit(&mappa)
        .map_err(|hiba| hiba.to_string())?;
    drop(index);
    drop(elso_kezelo);
    let kezelo = inditas(&app, &gyorstar.0, &gyoker)?;
    assert!(
        olvasatlan(&kezelo, &mappa)?,
        "a mappa olvasatlan induláskor"
    );

    let hex = |ut: &Path| {
        ut.to_string_lossy()
            .as_bytes()
            .iter()
            .map(|baj| format!("{baj:02x}"))
            .collect::<String>()
    };
    let kep = mappa.join("kep.png");
    let uj_kep = mappa.join("masodik.png");
    let regi_tsv = format!(
        "M\t{mappa}\nK\t{kep}\nM\t{mappa}\tU\nK\t{uj_kep}\n",
        mappa = hex(&mappa),
        kep = hex(&kep),
        uj_kep = hex(&uj_kep),
    );
    std::fs::write(index_ut.with_file_name("fuggoben_olvasott.tsv"), regi_tsv)
        .map_err(|hiba| hiba.to_string())?;
    assert_eq!(
        olvasatlan_torles::fuggoben_olvasott_beolvas(&index_ut),
        vec![FuggobenOlvasott {
            mappa: mappa.clone(),
            kepek: vec![kep.clone(), uj_kep.clone()],
            ujabb_kep: true,
        }],
        "a korábbi munkamenet két sora egy U jelzős bejegyzéssé olvad"
    );

    // A friss képet az indulás utáni értesítés adja a megnyitási mentéshez.
    kezelo
        .oldalsav_kezelo
        .borrow_mut()
        .uj_kepek_erkeztek(std::slice::from_ref(&uj_kep));
    let (felold_ki, felold_be) = std::sync::mpsc::channel::<()>();
    let (zarva_ki, zarva_be) = std::sync::mpsc::channel::<()>();
    let zarolo_index_ut = index_ut.clone();
    let zarolo = std::thread::spawn(move || {
        let _sor = crate::index_sor::sorra_var(&zarolo_index_ut);
        let _ = zarva_ki.send(());
        let _ = felold_be.recv();
    });
    zarva_be
        .recv_timeout(Duration::from_secs(10))
        .map_err(|hiba| format!("az indexsor zárolása nem indult el: {hiba}"))?;
    kezelo
        .oldalsav_kezelo
        .borrow_mut()
        .olvasatlan_torlese(&mappa.to_string_lossy());

    let kiirva = olvasatlan_torles::teszt_kilepo_iras_jelzo(&index_ut);
    let feloldo = std::thread::spawn(move || {
        let _ = kiirva.recv_timeout(Duration::from_secs(15));
        let _ = felold_ki.send(());
    });
    app.window().dispatch_event(WindowEvent::CloseRequested);
    let (iro, torles) = kezelo.oldalsav_kezelo.borrow().kilepo_varakozasok();
    oldalsav_felulet::esemenyhurokkal_kilepes(|| Ok(()), iro.as_deref(), torles.as_ref(), None)
        .map_err(|hiba| hiba.to_string())?;
    feloldo
        .join()
        .map_err(|_| "az indexsor feloldó szála pánikolt")?;
    zarolo
        .join()
        .map_err(|_| "az indexsort zároló szála pánikolt")?;
    if let Some(torles) = &torles {
        torles.kivar();
    }

    let feldolgozas_utan = olvasatlan_torles::fuggoben_olvasott_beolvas(&index_ut);
    let mappasor_teljesen_torolodott = feldolgozas_utan.is_empty();
    drop(kezelo);
    let ujraindult = inditas(&app, &gyorstar.0, &gyoker)?;
    let ujrainditas_utan_olvasott = !olvasatlan(&ujraindult, &mappa)?;
    assert!(
        mappasor_teljesen_torolodott && ujrainditas_utan_olvasott,
        "a teljesen megnyitott mappa összes korábbi összevont sora kikerül a TSV-ből; megmaradt TSV: {feldolgozas_utan:?}, újraindítás után olvasott: {ujrainditas_utan_olvasott}"
    );
    Ok(())
}

#[test]
fn a_valodi_bezaras_eltavolitja_a_sikeres_mappat_a_fuggo_indexlistabol_is_664() -> Result<(), String>
{
    let gyorstar = TesztGyorstar::uj("olvasatlan-664-sikeres-bezaras-lista")?;
    let gyoker = gyorstar.0.join("keptar");
    let mappa = gyoker.join("mappa");
    let masodik_mappa = gyoker.join("masodik-mappa");
    kep_ir(&mappa, 70)?;
    kep_ir(&masodik_mappa, 100)?;
    let (_ablak, app) = probaablak()?;
    let index_ut = gyorstar.0.join(INDEX_FAJL);

    let elso_kezelo = inditas(&app, &gyorstar.0, &gyoker)?;
    let mut index = pr_index::Index::megnyit(&index_ut).map_err(|hiba| hiba.to_string())?;
    for mappa in [&mappa, &masodik_mappa] {
        index
            .olvasatlanra_allit(mappa)
            .map_err(|hiba| hiba.to_string())?;
    }
    drop(index);
    drop(elso_kezelo);
    let kezelo = inditas(&app, &gyorstar.0, &gyoker)?;

    // Az első megnyitási törlés az indexsorra vár, majd a próba az index útját ideiglenesen
    // könyvtárra cseréli, hogy biztosan hibával térjen vissza és újrapróbálható maradjon.
    let (felold_ki, felold_be) = std::sync::mpsc::channel::<()>();
    let (zarva_ki, zarva_be) = std::sync::mpsc::channel::<()>();
    let zarolo_index_ut = index_ut.clone();
    let zarolo = std::thread::spawn(move || {
        let _sor = crate::index_sor::sorra_var(&zarolo_index_ut);
        let _ = zarva_ki.send(());
        let _ = felold_be.recv();
    });
    zarva_be
        .recv_timeout(Duration::from_secs(10))
        .map_err(|hiba| format!("az indexsor zárolása nem indult el: {hiba}"))?;
    kezelo
        .oldalsav_kezelo
        .borrow_mut()
        .olvasatlan_torlese(&mappa.to_string_lossy());

    let mentett_index = gyorstar.0.join("index.sqlite.664-bak");
    std::fs::rename(&index_ut, &mentett_index).map_err(|hiba| hiba.to_string())?;
    std::fs::create_dir(&index_ut).map_err(|hiba| hiba.to_string())?;
    let _ = felold_ki.send(());
    zarolo
        .join()
        .map_err(|_| "az indexsort zároló szála pánikolt")?;
    if let Some(varakozas) = kezelo
        .oldalsav_kezelo
        .borrow()
        .olvasatlan_torles_varakozas()
    {
        varakozas.kivar();
    }
    std::fs::remove_dir(&index_ut).map_err(|hiba| hiba.to_string())?;
    std::fs::rename(&mentett_index, &index_ut).map_err(|hiba| hiba.to_string())?;
    assert!(
        index_olvasatlan(&gyorstar.0)?.contains(&mappa),
        "a szimulált megnyitási törlési hiba után az index mappája olvasatlan marad"
    );

    // A bezárási esemény valódi Slint CloseRequested, majd a program eseményhurok utáni köre.
    let (iro, torles) = kezelo.oldalsav_kezelo.borrow().kilepo_varakozasok();
    let varakozas = torles.ok_or("nincs olvasatlan-törlési várakozás")?;
    app.window().dispatch_event(WindowEvent::CloseRequested);
    varakozas.kivar();
    // A két kör között megnyitott mappa miatt a második kör a teljes függő listát menti.
    let (felold_ki, felold_be) = std::sync::mpsc::channel::<()>();
    let (zarva_ki, zarva_be) = std::sync::mpsc::channel::<()>();
    let zarolo_index_ut = index_ut.clone();
    let zarolo = std::thread::spawn(move || {
        let _sor = crate::index_sor::sorra_var(&zarolo_index_ut);
        let _ = zarva_ki.send(());
        let _ = felold_be.recv();
    });
    zarva_be
        .recv_timeout(Duration::from_secs(10))
        .map_err(|hiba| format!("az indexsor zárolása nem indult el: {hiba}"))?;
    kezelo
        .oldalsav_kezelo
        .borrow_mut()
        .olvasatlan_torlese(&masodik_mappa.to_string_lossy());
    oldalsav_felulet::esemenyhurokkal_kilepes(|| Ok(()), iro.as_deref(), Some(&varakozas), None)
        .map_err(|hiba| hiba.to_string())?;
    let _ = felold_ki.send(());
    zarolo
        .join()
        .map_err(|_| "az indexsort zároló szál pánikolt")?;
    varakozas.kivar();
    assert_eq!(
        olvasatlan_torles::fuggoben_olvasott_beolvas(&index_ut),
        vec![FuggobenOlvasott {
            mappa: masodik_mappa.clone(),
            kepek: Vec::new(),
            ujabb_kep: false,
        }],
        "a második kör a késői megnyitást menti, a sikeresen feldolgozott sort nem írja vissza"
    );
    drop(kezelo);
    let ujraindult = inditas(&app, &gyorstar.0, &gyoker)?;
    for mappa in [&mappa, &masodik_mappa] {
        assert!(
            !olvasatlan(&ujraindult, mappa)?,
            "újraindítás után a megnyitott mappa olvasott"
        );
    }
    Ok(())
}

#[test]
fn a_valodi_bezaras_utani_esemenyhurok_nem_indit_masodik_kilepo_szalat_664() -> Result<(), String> {
    let gyorstar = TesztGyorstar::uj("olvasatlan-664-ketszeri-kilepes")?;
    let gyoker = gyorstar.0.join("keptar");
    let elso_mappa = gyoker.join("elso-mappa");
    let masodik_mappa = gyoker.join("masodik-mappa");
    kep_ir(&elso_mappa, 70)?;
    kep_ir(&masodik_mappa, 100)?;
    let (_ablak, app) = probaablak()?;
    let index_ut = gyorstar.0.join(INDEX_FAJL);

    let elso_kezelo = inditas(&app, &gyorstar.0, &gyoker)?;
    let mut index = pr_index::Index::megnyit(&index_ut).map_err(|hiba| hiba.to_string())?;
    for mappa in [&elso_mappa, &masodik_mappa] {
        index
            .olvasatlanra_allit(mappa)
            .map_err(|hiba| hiba.to_string())?;
    }
    drop(index);
    drop(elso_kezelo);
    let kezelo = inditas(&app, &gyorstar.0, &gyoker)?;
    let (iro, torles) = kezelo.oldalsav_kezelo.borrow().kilepo_varakozasok();
    let varakozas = torles.ok_or("nincs olvasatlan-törlési várakozás")?;

    let (felold_ki, felold_be) = std::sync::mpsc::channel::<()>();
    let (zarva_ki, zarva_be) = std::sync::mpsc::channel::<()>();
    let zarolo_index_ut = index_ut.clone();
    let zarolo = std::thread::spawn(move || {
        let _sor = crate::index_sor::sorra_var(&zarolo_index_ut);
        let _ = zarva_ki.send(());
        let _ = felold_be.recv();
    });
    zarva_be
        .recv_timeout(Duration::from_secs(10))
        .map_err(|hiba| format!("az indexsor zárolása nem indult el: {hiba}"))?;

    let kiirva = olvasatlan_torles::teszt_kilepo_iras_jelzo(&index_ut);
    kezelo
        .oldalsav_kezelo
        .borrow_mut()
        .olvasatlan_torlese(&elso_mappa.to_string_lossy());
    app.window().dispatch_event(WindowEvent::CloseRequested);
    kiirva
        .recv_timeout(Duration::from_secs(5))
        .map_err(|hiba| format!("az első bezárás nem indította el a mentést: {hiba}"))?;

    // Az első zárási várakozás és az eseményhurok visszatérése közti, kép nélküli megnyitás.
    kezelo
        .oldalsav_kezelo
        .borrow_mut()
        .olvasatlan_torlese(&masodik_mappa.to_string_lossy());
    let aktiv_elotte = varakozas.aktiv_munkak_szama();
    let inditasok_elotte = varakozas.teszt_kilepo_munkak_szama();
    oldalsav_felulet::esemenyhurokkal_kilepes(|| Ok(()), iro.as_deref(), Some(&varakozas), None)
        .map_err(|hiba| hiba.to_string())?;
    assert_eq!(
        varakozas.aktiv_munkak_szama(),
        aktiv_elotte,
        "a második valódi kilépési kör nem indíthat új, megváratlan szálat"
    );
    assert_eq!(
        varakozas.teszt_kilepo_munkak_szama(),
        inditasok_elotte,
        "a második valódi kilépési kör nem indít új kilépő munkát akkor sem, ha gyorsan lefutna"
    );
    assert!(
        olvasatlan_torles::fuggoben_olvasott_beolvas(&index_ut)
            .iter()
            .any(|tetel| tetel.mappa == masodik_mappa),
        "a két kör között megnyitott mappa a bezárás végére a függő fájlban van"
    );

    let _ = felold_ki.send(());
    zarolo
        .join()
        .map_err(|_| "az indexsort zároló szál pánikolt")?;
    varakozas.kivar();
    drop(kezelo);
    let ujraindult = inditas(&app, &gyorstar.0, &gyoker)?;
    assert!(
        !olvasatlan(&ujraindult, &elso_mappa)?,
        "az első mappa olvasott"
    );
    assert!(
        !olvasatlan(&ujraindult, &masodik_mappa)?,
        "a második körben megnyitott mappa mentése újraindításkor feldolgozódik"
    );
    Ok(())
}
