//! A #502 elfogadási útja az alkalmazás szintjén: valódi kattintás, lemezen lévő index, és a
//! program újraindítása (új `Kezelo` ugyanazon az indexfájlon).

use crate::munkasok::egyszeri::FigyeloEmlek;
use std::collections::HashSet;
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

use image::{ImageFormat, Rgb, RgbImage};
use pr_index::Index;
use slint::PhysicalSize;

use super::super::mappalista_felulet_tesztek::{teszt_mappa, TesztGyorstar};
use super::*;
use crate::albumlista::{self, AlbumDefinicio, AlbumFotoAdat, AlbumLista, AlbumMappaAdat};
use crate::felulet_generalt::KeresoAllapot;
use crate::mappalista_nezet::RendszerMappak;
use crate::munkasok::INDEX_FAJL;

/// A háttérszál befejezésére ennyit várunk; az esemény érkezése szabja meg, nem az idő.
const VARAKOZAS_HATAR: Duration = Duration::from_secs(20);

fn kep_ir(mappa: &Path, szin: u8) -> Result<(), String> {
    std::fs::create_dir_all(mappa).map_err(|hiba| hiba.to_string())?;
    RgbImage::from_pixel(8, 8, Rgb([szin, 80, 40]))
        .save_with_format(mappa.join("kep.png"), ImageFormat::Png)
        .map_err(|hiba| hiba.to_string())
}

fn harmadik_kep_ir(mappa: &Path, szin: u8) -> Result<(), String> {
    RgbImage::from_pixel(8, 8, Rgb([szin, 120, 40]))
        .save_with_format(mappa.join("harmadik.png"), ImageFormat::Png)
        .map_err(|hiba| hiba.to_string())
}

fn masodik_kep_ir(mappa: &Path, szin: u8) -> Result<(), String> {
    RgbImage::from_pixel(8, 8, Rgb([szin, 40, 80]))
        .save_with_format(mappa.join("masodik.png"), ImageFormat::Png)
        .map_err(|hiba| hiba.to_string())
}

/// A program indulása: bejárás, induló indexelés, és a `Kezelo` feltöltése, mint az ablakban.
fn inditas(app: &AppWindow, gyorstar: &Path, gyoker: &Path) -> Result<Kezelo, String> {
    inditas_rendszermappakkal(app, gyorstar, gyoker, None)
}

fn inditas_rendszermappakkal(
    app: &AppWindow,
    gyorstar: &Path,
    gyoker: &Path,
    rendszer_mappak: Option<RendszerMappak>,
) -> Result<Kezelo, String> {
    let mappak: Vec<Mappa> = pr_scan::fa_beolvas(gyoker);
    let mut albumok = AlbumForras::uj(gyorstar);
    let (_, lista, _) = albumok.olvas(&mappak);
    let mut kezelo = match rendszer_mappak {
        Some(rendszer) => Kezelo::teszt_uj(
            app,
            gyoker.to_path_buf(),
            gyorstar.to_path_buf(),
            rendszer,
            Vec::new(),
        ),
        None => Kezelo::teszt_uj_indulo_nelkul(app, gyoker.to_path_buf(), gyorstar.to_path_buf()),
    };
    kezelo.teszt_betolt_figyelo_nelkul(app, mappak)?;
    kezelo.egy_eredmeny(app, Eredmeny::AlbumAdat(lista, Some(albumok)));
    Ok(kezelo)
}

fn olvasatlan(kezelo: &Kezelo, mappa: &Path) -> Result<bool, String> {
    Ok(sor_kotelezo(kezelo, &mappa.to_string_lossy())?.1.olvasatlan)
}

/// Az indexfájlban tárolt olvasatlan mappák (a háttérszál befejezése után olvasható).
fn index_olvasatlan(gyorstar: &Path) -> Result<HashSet<PathBuf>, String> {
    Index::megnyit(&gyorstar.join(INDEX_FAJL))
        .and_then(|index| index.olvasatlan_mappak())
        .map_err(|hiba| hiba.to_string())
}

/// Megvárja az indexbeli törlések `OlvasottraAllitva` eseményét.
fn varj_az_index_irasra(app: &AppWindow, kezelo: &mut Kezelo) -> Result<(), String> {
    let hatar = Instant::now() + VARAKOZAS_HATAR;
    while Instant::now() < hatar {
        kezelo.utem(app);
        if kezelo.oldalsav_kezelo.borrow().olvasatlan_torles_fuggoben() == 0 {
            return Ok(());
        }
        std::thread::sleep(Duration::from_millis(5));
    }
    Err("az index háttérbeli írása nem fejeződött be".to_owned())
}

/// Valódi kattintás a mappa sorára, majd várakozás arra, hogy a sor normálra váltson és az
/// index háttérbeli írása (esemény) befejeződjön.
fn megnyit_kattintassal(
    ablak: &slint::platform::software_renderer::MinimalSoftwareWindow,
    app: &AppWindow,
    kezelo: &mut Kezelo,
    mappa: &Path,
) -> Result<(), String> {
    let (index, _) = sor_kotelezo(kezelo, &mappa.to_string_lossy())?;
    kattint_a_sorra(ablak, app, index);
    let hatar = Instant::now() + VARAKOZAS_HATAR;
    while Instant::now() < hatar {
        kezelo.utem(app);
        if !olvasatlan(kezelo, mappa)?
            && kezelo.oldalsav_kezelo.borrow().olvasatlan_torles_fuggoben() == 0
        {
            return Ok(());
        }
        std::thread::sleep(Duration::from_millis(5));
    }
    Err(format!(
        "a kattintás után a sor nem vált normálra, vagy az index írása nem fejeződött be: {}",
        mappa.display()
    ))
}

#[test]
fn az_olvasatlan_sor_az_ujraindulas_utan_felkoveren_marad_es_a_kattintas_tartosan_torli(
) -> Result<(), String> {
    let gyorstar = TesztGyorstar::uj("olvasatlan-ujranyitas")?;
    let gyoker = gyorstar.0.join("keptar");
    let masik: PathBuf = gyoker.join("masik-mappa");
    let cel: PathBuf = gyoker.join("megse-mappa");
    kep_ir(&masik, 200)?;
    kep_ir(&cel, 120)?;
    let (ablak, app) = probaablak()?;
    ablak.set_size(PhysicalSize::new(1000, 680));

    // első indulás: az először indexelt képek mappái olvasatlanok; a másikat megnyitjuk
    let mut kezelo = inditas(&app, &gyorstar.0, &gyoker)?;
    assert!(olvasatlan(&kezelo, &masik)?, "az első indexelés nem jelölt");
    assert!(olvasatlan(&kezelo, &cel)?, "az első indexelés nem jelölt");
    megnyit_kattintassal(&ablak, &app, &mut kezelo, &masik)?;
    assert!(
        olvasatlan(&kezelo, &cel)?,
        "a másik mappa megnyitása a célmappa jelölését is törölte"
    );
    drop(kezelo);

    // újraindulás: a megnyitott mappa normál, a meg nem nyitott továbbra is félkövér
    let mut kezelo = inditas(&app, &gyorstar.0, &gyoker)?;
    assert!(
        !olvasatlan(&kezelo, &masik)?,
        "a megnyitott mappa újraindítás után újra olvasatlan"
    );
    assert!(
        olvasatlan(&kezelo, &cel)?,
        "a meg nem nyitott mappa jelölése újraindítás után elveszett"
    );
    megnyit_kattintassal(&ablak, &app, &mut kezelo, &cel)?;
    drop(kezelo);

    // harmadik indulás: már egyik sem olvasatlan
    let kezelo = inditas(&app, &gyorstar.0, &gyoker)?;
    assert!(!olvasatlan(&kezelo, &masik)?, "tartósan olvasatlan maradt");
    assert!(
        !olvasatlan(&kezelo, &cel)?,
        "a kattintás törlése nem tartós"
    );
    Ok(())
}

#[test]
fn a_mappanezet_menu_gyorsmappa_ugrasa_tartosan_torli_a_megnyitott_mappa_jelolest(
) -> Result<(), String> {
    let gyorstar = TesztGyorstar::uj("olvasatlan-menu")?;
    let gyoker = gyorstar.0.join("keptar");
    // a gyorsmappa-ugrás magát a rendszermappát nyitja meg (`onRootFolderRevealed`)
    let kepek = gyoker.join("Kepek");
    let masik = gyoker.join("masik-mappa");
    kep_ir(&kepek, 90)?;
    kep_ir(&masik, 200)?;
    let rendszer = RendszerMappak {
        mypics: Some(kepek.to_string_lossy().into_owned()),
        ..RendszerMappak::default()
    };
    let (_ablak, app) = probaablak()?;
    let mut kezelo = inditas_rendszermappakkal(&app, &gyorstar.0, &gyoker, Some(rendszer))?;
    assert_eq!(
        index_olvasatlan(&gyorstar.0)?,
        HashSet::from([kepek, masik.clone()])
    );

    app.invoke_nezet_menu_valasztva("menuViewShortcutMyPictures".into());
    varj_az_index_irasra(&app, &mut kezelo)?;

    assert_eq!(
        index_olvasatlan(&gyorstar.0)?,
        HashSet::from([masik]),
        "a gyorsmappa-ugrás nem törölte a megnyitott mappa jelölését az indexben"
    );
    Ok(())
}

#[test]
fn a_racskepre_kattintas_nem_torli_a_mappa_jeloleset() -> Result<(), String> {
    let gyorstar = TesztGyorstar::uj("olvasatlan-racs")?;
    let gyoker = gyorstar.0.join("keptar");
    let masik = gyoker.join("masik-mappa");
    let cel = gyoker.join("megse-mappa");
    kep_ir(&masik, 200)?;
    kep_ir(&cel, 120)?;
    let (_ablak, app) = probaablak()?;
    let mut kezelo = inditas(&app, &gyorstar.0, &gyoker)?;
    let kep_mappaja = kezelo.allapot.borrow().fotok[0]
        .ut
        .parent()
        .map(Path::to_path_buf)
        .ok_or("a rács első képének nincs mappája")?;

    // a rácskép kattintása (`focusFolder`) kijelöli a mappát, de nem nyitja meg
    app.invoke_kep_kattintas(0, false, false);
    varj_az_index_irasra(&app, &mut kezelo)?;

    assert!(
        app.get_aktiv_mappa() >= 0,
        "a rácskép kattintása nem jutott el a mappalistáig"
    );
    assert!(
        olvasatlan(&kezelo, &kep_mappaja)?,
        "a rácskép kattintása törölte a jelölést a memóriában"
    );
    assert_eq!(
        index_olvasatlan(&gyorstar.0)?,
        HashSet::from([masik, cel]),
        "a rácskép kattintása törölte a jelölést az indexben"
    );
    Ok(())
}

/// Vár, amíg a `Kezelo` megkap egy bizonyos típusú eredményt, közben futtatja az ütemet.
fn varj_eredmenyre(
    app: &AppWindow,
    kezelo: &mut Kezelo,
    talalt: impl Fn(&Eredmeny) -> bool,
) -> Result<(), String> {
    let hatar = Instant::now() + VARAKOZAS_HATAR;
    while Instant::now() < hatar {
        let mut kesz = false;
        while let Ok(eredmeny) = kezelo.be.try_recv() {
            kesz |= talalt(&eredmeny);
            kezelo.egy_eredmeny(app, eredmeny);
        }
        if kesz {
            return Ok(());
        }
        std::thread::sleep(Duration::from_millis(5));
    }
    Err("a várt háttéreredmény nem érkezett meg".to_owned())
}

#[test]
fn az_uj_kep_esemenye_foglalt_indexsornal_is_azonnal_megerkezik() -> Result<(), String> {
    let gyorstar = TesztGyorstar::uj("olvasatlan-figyelo-azonnali")?;
    let gyoker = gyorstar.0.join("keptar");
    let mappa = gyoker.join("mappa");
    kep_ir(&mappa, 70)?;
    let elozo = pr_scan::fa_beolvas(&gyoker);
    let mut albumok = AlbumForras::uj(&gyorstar.0);
    albumok.olvas(&elozo);
    masodik_kep_ir(&mappa, 100)?;

    let (ki, be) = std::sync::mpsc::channel();
    let index_ut = gyorstar.0.join(INDEX_FAJL);
    let index_sor = crate::index_sor::sorra_var(&index_ut);
    let _jelzo = crate::munkasok::figyelt_gyokerek::indit_mappafigyelot_figyelt_gyokerekkel(
        gyoker,
        gyorstar.0.clone(),
        HashSet::new(),
        elozo,
        ki,
        Some(albumok),
    );

    let esemeny = be
        .recv_timeout(Duration::from_secs(3))
        .map_err(|hiba| format!("az új kép eseménye elakadt a foglalt indexsornál: {hiba}"))?;
    assert!(
        matches!(esemeny, Eredmeny::Valtozasok { .. }),
        "nem változásesemény érkezett elsőnek"
    );
    // az elérhetetlen mappák jelzése nem az indexből jön, ezért nem vár a sorra (#1021)
    assert!(
        be.try_iter()
            .all(|esemeny| matches!(esemeny, Eredmeny::ElerhetetlenMappak(_))),
        "az albumfrissítés az indexsor elengedése előtt megérkezett"
    );
    drop(index_sor);

    let hatar = Instant::now() + VARAKOZAS_HATAR;
    let mut album_erkezett = false;
    while Instant::now() < hatar {
        if matches!(
            be.recv_timeout(Duration::from_millis(100)),
            Ok(Eredmeny::AlbumAdat(..))
        ) {
            album_erkezett = true;
            break;
        }
    }
    assert!(album_erkezett, "az albumfrissítés később sem érkezett meg");
    Ok(())
}

#[test]
fn a_frissites_elotti_megnyitas_ujrainditas_utan_sem_olvasatlan_figyelt_gyokerekkel(
) -> Result<(), String> {
    let gyorstar = TesztGyorstar::uj("olvasatlan-figyelt-ujraindit")?;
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
    let valtozott = crate::munkasok::figyelt_gyokerek::mappafigyelo_lepes(
        &gyoker,
        &gyorstar.0,
        &mut elozo,
        &mut emlek,
        kezelo.eredmeny_kuldo(),
    );
    assert_eq!(valtozott, Some(true));
    varj_eredmenyre(&app, &mut kezelo, |e| {
        matches!(e, Eredmeny::Valtozasok { .. })
    })?;
    assert!(olvasatlan(&kezelo, &mappa)?);

    // a felületen át nyitjuk meg a mappát, még az indexfrissítés előtt
    {
        let mut oldalsav = kezelo.oldalsav_kezelo.borrow_mut();
        oldalsav.olvasatlan_torlese(&mappa.to_string_lossy());
        oldalsav.szinkronizal(&app);
    }
    assert!(!olvasatlan(&kezelo, &mappa)?);
    varj_az_index_irasra(&app, &mut kezelo)?;

    // az index átmeneti hibája (None) nem felejtheti el a megnyitott mappát
    let index_ut = gyorstar.0.join(INDEX_FAJL);
    let mentett_index = gyorstar.0.join("index.sqlite.bak");
    std::fs::rename(&index_ut, &mentett_index).map_err(|h| h.to_string())?;
    std::fs::create_dir(&index_ut).map_err(|h| h.to_string())?;
    assert!(albumok.frissites(&elozo, true).is_none());
    std::fs::remove_dir(&index_ut).map_err(|h| h.to_string())?;
    std::fs::rename(&mentett_index, &index_ut).map_err(|h| h.to_string())?;

    let lista = albumok
        .frissites(&elozo, false)
        .ok_or("a helyreállt indexfrissítés nem adott listát")?;
    assert!(
        index_olvasatlan(&gyorstar.0)?.contains(&mappa),
        "az indexfrissítésnek előbb jelölnie kell a lekésett mappát"
    );
    kezelo.egy_eredmeny(&app, Eredmeny::AlbumAdat(lista, None));
    varj_az_index_irasra(&app, &mut kezelo)?;
    drop(kezelo);

    let kezelo_ujra = inditas(&app, &gyorstar.0, &gyoker)?;
    assert!(
        !olvasatlan(&kezelo_ujra, &mappa)?,
        "a frissítés előtt megnyitott mappa újraindítás után újra olvasatlan lett"
    );
    assert!(index_olvasatlan(&gyorstar.0)?.is_empty());
    Ok(())
}

#[test]
fn a_frissites_elotti_megnyitas_ujrainditas_utan_sem_olvasatlan_parancssori_gyokerrel(
) -> Result<(), String> {
    let gyorstar = TesztGyorstar::uj("olvasatlan-parancssori-ujraindit")?;
    let gyoker = gyorstar.0.join("keptar");
    let mappa = gyoker.join("mappa");
    kep_ir(&mappa, 70)?;
    let (ablak, app) = probaablak()?;
    ablak.set_size(PhysicalSize::new(1000, 680));

    let mut kezelo = inditas(&app, &gyorstar.0, &gyoker)?;
    megnyit_kattintassal(&ablak, &app, &mut kezelo, &mappa)?;
    let elozo = pr_scan::fa_beolvas(&gyoker);
    let mut albumok = AlbumForras::uj(&gyorstar.0);
    albumok.olvas(&elozo);

    masodik_kep_ir(&mappa, 100)?;
    let index_ut = gyorstar.0.join(INDEX_FAJL);
    let index_sor = crate::index_sor::sorra_var(&index_ut);
    let _jelzo = crate::munkasok::indit_mappafigyelot_gyorstarral(
        gyoker.clone(),
        gyorstar.0.clone(),
        HashSet::new(),
        elozo,
        kezelo.eredmeny_kuldo().clone(),
        Some(albumok),
    );
    varj_eredmenyre(&app, &mut kezelo, |e| {
        matches!(e, Eredmeny::Valtozasok { .. })
    })?;
    assert!(olvasatlan(&kezelo, &mappa)?);

    kezelo
        .oldalsav_kezelo
        .borrow_mut()
        .olvasatlan_torlese(&mappa.to_string_lossy());
    drop(index_sor);
    varj_eredmenyre(&app, &mut kezelo, |e| matches!(e, Eredmeny::AlbumAdat(..)))?;
    varj_az_index_irasra(&app, &mut kezelo)?;
    drop(kezelo);

    let kezelo_ujra = inditas(&app, &gyorstar.0, &gyoker)?;
    assert!(
        !olvasatlan(&kezelo_ujra, &mappa)?,
        "parancssori gyökérnél a megnyitott mappa újraindítás után újra olvasatlan lett"
    );
    assert!(index_olvasatlan(&gyorstar.0)?.is_empty());
    drop(kezelo_ujra);

    // kényszerített sorrenddel is: a törlés befejeződik, mielőtt a frissítés indexet ír
    let gyorstar_k = TesztGyorstar::uj("olvasatlan-parancssori-kenyszer")?;
    let gyoker_k = gyorstar_k.0.join("keptar");
    let mappa_k = gyoker_k.join("mappa");
    kep_ir(&mappa_k, 70)?;
    let mut kezelo_k = inditas(&app, &gyorstar_k.0, &gyoker_k)?;
    megnyit_kattintassal(&ablak, &app, &mut kezelo_k, &mappa_k)?;
    let mut elozo_k = pr_scan::fa_beolvas(&gyoker_k);
    let mut albumok_k = AlbumForras::uj(&gyorstar_k.0);
    albumok_k.olvas(&elozo_k);
    let mut emlek_k = FigyeloEmlek::default();
    masodik_kep_ir(&mappa_k, 120)?;
    assert_eq!(
        crate::munkasok::mappafigyelo_lepes_gyorstarral(
            &gyoker_k,
            &gyorstar_k.0,
            &mut elozo_k,
            &mut emlek_k,
            kezelo_k.eredmeny_kuldo(),
        ),
        Some(true)
    );
    varj_eredmenyre(&app, &mut kezelo_k, |e| {
        matches!(e, Eredmeny::Valtozasok { .. })
    })?;
    kezelo_k
        .oldalsav_kezelo
        .borrow_mut()
        .olvasatlan_torlese(&mappa_k.to_string_lossy());
    varj_az_index_irasra(&app, &mut kezelo_k)?;
    let lista_k = albumok_k
        .frissites(&elozo_k, true)
        .ok_or("a parancssori gyökeres frissítés nem adott listát")?;
    kezelo_k.egy_eredmeny(&app, Eredmeny::AlbumAdat(lista_k, None));
    varj_az_index_irasra(&app, &mut kezelo_k)?;
    drop(kezelo_k);

    let kezelo_k_ujra = inditas(&app, &gyorstar_k.0, &gyoker_k)?;
    assert!(!olvasatlan(&kezelo_k_ujra, &mappa_k)?);
    assert!(index_olvasatlan(&gyorstar_k.0)?.is_empty());
    Ok(())
}

#[test]
fn a_mappak_osszevetese_elotti_megnyitas_ujrainditas_utan_sem_olvasatlan() -> Result<(), String> {
    let gyorstar = TesztGyorstar::uj("olvasatlan-osszevetes")?;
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
    assert!(olvasatlan(&kezelo, &mappa)?);

    // a megnyitás és annak háttérbeli törlése befejeződik, mielőtt a keresőszál indexet ír
    kezelo
        .oldalsav_kezelo
        .borrow_mut()
        .olvasatlan_torlese(&mappa.to_string_lossy());
    varj_az_index_irasra(&app, &mut kezelo)?;

    kezelo.inditsd_a_keresot(&app, &gyorstar.0);
    kezelo.kereses.borrow_mut().mappak_valtoztak(uj_mappak);
    varj_eredmenyre(&app, &mut kezelo, |e| {
        matches!(e, Eredmeny::AllapotAdatok { .. })
    })?;
    varj_az_index_irasra(&app, &mut kezelo)?;
    drop(kezelo);

    let kezelo_ujra = inditas(&app, &gyorstar.0, &gyoker)?;
    assert!(
        !olvasatlan(&kezelo_ujra, &mappa)?,
        "mappafa-összevetésnél a megnyitott mappa újraindítás után újra olvasatlan lett"
    );
    assert!(index_olvasatlan(&gyorstar.0)?.is_empty());
    Ok(())
}

#[test]
fn a_megnyitas_utani_ujabb_kep_olvasatlan_marad() -> Result<(), String> {
    let gyorstar = TesztGyorstar::uj("olvasatlan-ujabb-kep")?;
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

    // első új kép -> megnyitás az indexfrissítés előtt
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

    // újabb kép érkezik ugyanabba a mappába az első frissítés eredménye előtt
    harmadik_kep_ir(&mappa, 140)?;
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

    let lista = albumok
        .frissites(&elozo, true)
        .ok_or("a frissítés nem adott albumlistát")?;
    kezelo.egy_eredmeny(&app, Eredmeny::AlbumAdat(lista, None));
    varj_az_index_irasra(&app, &mut kezelo)?;

    assert!(
        olvasatlan(&kezelo, &mappa)?,
        "a megnyitás utáni újabb kép olvasatlan jelölése eltűnt a felületről"
    );
    assert_eq!(
        index_olvasatlan(&gyorstar.0)?,
        HashSet::from([mappa.clone()]),
        "a megnyitás utáni újabb kép jelölése törlődött az indexből"
    );
    drop(kezelo);

    let kezelo_ujra = inditas(&app, &gyorstar.0, &gyoker)?;
    assert!(olvasatlan(&kezelo_ujra, &mappa)?);
    Ok(())
}

#[test]
fn kereses_kozben_a_mappasorra_kattintas_nem_torol_kereses_nelkul_igen() -> Result<(), String> {
    let gyorstar = TesztGyorstar::uj("olvasatlan-kereses")?;
    let gyoker = gyorstar.0.join("keptar");
    let masik = gyoker.join("masik-mappa");
    let cel = gyoker.join("megse-mappa");
    kep_ir(&masik, 200)?;
    kep_ir(&cel, 120)?;
    let (ablak, app) = probaablak()?;
    ablak.set_size(PhysicalSize::new(1000, 680));
    let mut kezelo = inditas(&app, &gyorstar.0, &gyoker)?;

    // aktív keresés: a PicasaPy `selectFolderKeepSearch`-e nem töröl
    app.global::<KeresoAllapot>().set_szoveg("nyár".into());
    let (cel_index, _) = sor_kotelezo(&kezelo, &cel.to_string_lossy())?;
    kattint_a_sorra(&ablak, &app, cel_index);
    let hatar = Instant::now() + Duration::from_secs(2);
    while Instant::now() < hatar && usize::try_from(app.get_aktiv_mappa()) != Ok(cel_index) {
        kezelo.utem(&app);
        std::thread::sleep(Duration::from_millis(5));
    }
    assert_eq!(
        usize::try_from(app.get_aktiv_mappa()),
        Ok(cel_index),
        "a keresés közbeni kattintás nem jutott el a mappalistáig"
    );
    varj_az_index_irasra(&app, &mut kezelo)?;
    assert!(
        olvasatlan(&kezelo, &cel)?,
        "keresés közben a sor normálra váltott"
    );
    assert_eq!(
        index_olvasatlan(&gyorstar.0)?,
        HashSet::from([masik.clone(), cel.clone()])
    );

    // a keresés törlése után ugyanez a kattintás töröl (másik sor: ne legyen dupla kattintás)
    app.global::<KeresoAllapot>().set_szoveg("".into());
    megnyit_kattintassal(&ablak, &app, &mut kezelo, &masik)?;
    varj_az_index_irasra(&app, &mut kezelo)?;
    assert_eq!(index_olvasatlan(&gyorstar.0)?, HashSet::from([cel]));
    Ok(())
}

#[test]
fn az_idorendbol_megnyitott_mappa_jelolese_az_indexben_is_torlodik() -> Result<(), String> {
    let gyorstar = TesztGyorstar::uj("olvasatlan-idorend")?;
    let gyoker = gyorstar.0.join("keptar");
    let masik = gyoker.join("masik-mappa");
    let cel = gyoker.join("megse-mappa");
    kep_ir(&masik, 200)?;
    kep_ir(&cel, 120)?;
    let (ablak, app) = probaablak()?;
    ablak.set_size(PhysicalSize::new(1000, 680));
    let mut kezelo = inditas(&app, &gyorstar.0, &gyoker)?;
    assert_eq!(
        index_olvasatlan(&gyorstar.0)?,
        HashSet::from([masik.clone(), cel.clone()])
    );

    // az Időrend megnyílik, a körhinta a másik kártyára lép, majd kilépés a mappára
    let idorend = app.global::<crate::IdorendAllapot>();
    idorend.invoke_kapcsol();
    idorend.invoke_lapozas(1);
    for _ in 0..2 {
        crate::idorend_felulet::ora::leptet(5.0);
        idorend.invoke_utem();
    }
    idorend.invoke_kilepes();
    varj_az_index_irasra(&app, &mut kezelo)?;

    let maradt = index_olvasatlan(&gyorstar.0)?;
    assert_eq!(
        maradt.len(),
        1,
        "az Időrendből megnyitott mappa jelölése nem törlődött az indexben"
    );
    let nyitott = [&masik, &cel]
        .into_iter()
        .find(|mappa| !maradt.contains(*mappa))
        .ok_or("mindkét mappa olvasatlan maradt")?;
    let aktiv = usize::try_from(app.get_aktiv_mappa()).map_err(|hiba| hiba.to_string())?;
    let aktiv_ut = kezelo
        .oldalsav_lista()
        .row_data(aktiv)
        .map(|sor| sor.ut.to_string());
    assert_eq!(
        aktiv_ut.as_deref(),
        Some(nyitott.to_string_lossy().as_ref()),
        "a kilépés nem a törölt jelölésű mappát jelölte ki"
    );
    assert!(
        !olvasatlan(&kezelo, nyitott)?,
        "a megnyitott sor még félkövér"
    );
    Ok(())
}

/// Az `album(…)` próbaalbum: a másik mappa egyetlen képe, `tok` jellel.
fn album_a_masik_kepevel() -> AlbumLista {
    let kep = AlbumFotoAdat {
        ut: PathBuf::from(format!("{MASIK}/kep-0.jpg")),
        modositva_ns: 0,
        felvetel_mp: None,
        kezi_datum_mp: None,
        csillagos: false,
        album_tokenek: vec!["tok".to_owned()],
        albumorder: None,
    };
    let mappa = AlbumMappaAdat {
        albumok: vec![AlbumDefinicio::uj("tok", Some("Próba"))],
        fotok: vec![kep],
    };
    albumlista::osszeallit(&[mappa], u128::MAX)
}

#[test]
fn albumnezetben_a_mappak_ujratoltese_az_albumon_kivuli_mappat_nem_jeloli_olvasatlannak(
) -> Result<(), String> {
    let gyorstar = TesztGyorstar::uj("olvasatlan-album")?;
    let (_ablak, app) = probaablak()?;
    let mut kezelo = Kezelo::teszt_uj_indulo_nelkul(
        &app,
        PathBuf::from("/teszt/olvasatlan"),
        gyorstar.0.clone(),
    );
    let mappak = vec![
        teszt_mappa(MASIK, vec![(10, 0)]),
        teszt_mappa(CEL, vec![(10, 0)]),
    ];
    kezelo.teszt_betolt(&app, mappak.clone())?;
    kezelo.egy_eredmeny(&app, Eredmeny::AlbumAdat(album_a_masik_kepevel(), None));
    app.invoke_album_valasztva("tok".into());
    kezelo.utem(&app);
    assert_eq!(
        app.get_aktiv_album().as_str(),
        "tok",
        "az albumnézet nem nyílt meg"
    );

    // a lemezen semmi nem változott: az újraolvasás után egy mappa sem lehet olvasatlan
    kezelo.egy_eredmeny(&app, Eredmeny::MappakUjratoltes(mappak));
    let hatar = Instant::now() + VARAKOZAS_HATAR;
    loop {
        let maradek = hatar.saturating_duration_since(Instant::now());
        let esemeny = kezelo
            .be
            .recv_timeout(maradek)
            .map_err(|hiba| format!("nem érkezett meg a mappák összevetése: {hiba}"))?;
        let osszevetes = matches!(esemeny, Eredmeny::Valtozasok { .. });
        kezelo.egy_eredmeny(&app, esemeny);
        if osszevetes {
            break;
        }
    }

    assert!(
        !sor_kotelezo(&kezelo, CEL)?.1.olvasatlan,
        "az albumon kívüli mappa tévesen olvasatlan lett"
    );
    assert!(!sor_kotelezo(&kezelo, MASIK)?.1.olvasatlan);
    Ok(())
}

#[path = "oldalsav_olvasatlan_538_tesztek.rs"]
mod kilepes_es_hibak_538;
