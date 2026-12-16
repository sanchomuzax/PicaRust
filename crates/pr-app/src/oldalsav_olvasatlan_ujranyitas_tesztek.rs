//! A #502 elfogadási útja az alkalmazás szintjén: valódi kattintás, lemezen lévő index, és a
//! program újraindítása (új `Kezelo` ugyanazon az indexfájlon).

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
    kezelo.teszt_betolt(app, mappak)?;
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

#[test]
fn az_uj_kep_valtozas_esemenye_megvarja_az_index_jeloleset() -> Result<(), String> {
    let gyorstar = TesztGyorstar::uj("olvasatlan-figyelo-sorrend")?;
    let gyoker = gyorstar.0.join("keptar");
    let mappa = gyoker.join("mappa");
    kep_ir(&mappa, 70)?;
    let elozo = pr_scan::fa_beolvas(&gyoker);
    let mut albumok = AlbumForras::uj(&gyorstar.0);
    albumok.olvas(&elozo);
    Index::megnyit(&gyorstar.0.join(INDEX_FAJL))
        .and_then(|mut index| index.olvasottra_allit(&mappa))
        .map_err(|hiba| hiba.to_string())?;
    masodik_kep_ir(&mappa, 100)?;

    let (ki, be) = std::sync::mpsc::channel();
    let index_sor = crate::index_sor::sorra_var();
    let _jelzo = crate::munkasok::figyelt_gyokerek::indit_mappafigyelot_figyelt_gyokerekkel(
        gyoker,
        gyorstar.0.clone(),
        HashSet::new(),
        elozo,
        ki,
        Some(albumok),
    );

    assert!(
        be.recv_timeout(Duration::from_secs(3)).is_err(),
        "az új kép eseménye megérkezett, miközben az index frissítése az indexsorra várt"
    );
    drop(index_sor);

    let hatar = Instant::now() + VARAKOZAS_HATAR;
    let mut valtozas_erkezett = false;
    while Instant::now() < hatar {
        if matches!(
            be.recv_timeout(Duration::from_millis(100)),
            Ok(Eredmeny::Valtozasok { .. })
        ) {
            valtozas_erkezett = true;
            break;
        }
    }
    assert!(
        valtozas_erkezett,
        "az indexfrissítés után nem érkezett változásesemény"
    );
    assert_eq!(
        index_olvasatlan(&gyorstar.0)?,
        HashSet::from([mappa.clone()]),
        "a változásesemény az új kép mappájának indexbeli jelölése előtt érkezett"
    );

    let (torles_ki, _torles_be) = std::sync::mpsc::channel();
    let mut torlo =
        crate::olvasatlan_torles::OlvasatlanTorlo::uj(gyorstar.0.join(INDEX_FAJL), torles_ki);
    torlo.torol(mappa);
    let varakozas = torlo.varakozas();
    assert_eq!(
        varakozas.varj_kilepeskor(VARAKOZAS_HATAR),
        Some(true),
        "az esemény utáni mappamegnyitás törlése nem fejeződött be"
    );
    assert!(index_olvasatlan(&gyorstar.0)?.is_empty());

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
