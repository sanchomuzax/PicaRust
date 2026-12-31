//! Az albumsor és a Legutóbb frissítve sor menüjének tételei a valódi `Kezelo`-n (#971): a
//! tételek sorrendje és engedélyezése, a parancsok hatása és az album törlése a lemezen.

use std::path::Path;
use std::sync::atomic::Ordering;
use std::time::Instant;

use super::*;
use crate::albumok_olvasas::AlbumForras;
use crate::ures_allapot::tesztek::ProbaOra;
use crate::{AthelyezesAllapot, AthelyezesLap};

/// A menütétel neve a listában; a `~` a szürke tételt jelöli, a `-` az elválasztót.
const ALBUM_TETELEK: &[&str] = &[
    "albumMenuDelete",
    "albumMenuEditDescription",
    "albumMenuAddNameTags",
    "-",
    "albumMenuSelectAll",
    "albumMenuClearSelection",
    "albumMenuInvertSelection",
    "-",
    "albumMenuRefreshThumbnails",
    "albumMenuSortAlbumBy",
    "-",
    "~albumMenuOnlineActions",
    "~albumMenuUploadToGooglePhotos",
    "~albumMenuExportAsHtml",
];

const ALBUM_RENDEZES: &[&str] = &[
    "albumMenuSortByDate",
    "albumMenuSortByName",
    "albumMenuSortBySize",
    "albumMenuSortReverse",
];

const FRISS_TETELEK: &[&str] = &[
    "recentMenuEditDescription",
    "-",
    "recentMenuSelectAll",
    "recentMenuClearSelection",
    "recentMenuInvertSelection",
    "-",
    "recentMenuRefreshThumbnails",
    "recentMenuSortAlbumBy",
    "-",
    "~recentMenuDelete",
    "-",
    "~recentMenuUploadToGooglePhotos",
    "-",
    "~recentMenuExportAsHtml",
    "recentMenuAddNameTags",
];

const FRISS_RENDEZES: &[&str] = &[
    "recentMenuSortByDate",
    "recentMenuSortByName",
    "recentMenuSortBySize",
    "recentMenuSortReverse",
];

/// A törlés utáni `.picasa.ini` a két próbamappában: a tagság eltűnik, a törölt album
/// szakaszában csak a `token=` sor marad (PicasaPy `without_album_everywhere`).
const EGY_UTAN: &str = "[.album:tok]\ntoken=tok\n[.album:masik]\nname=Másik\ntoken=masik\n\
                        [kep-0.jpg]\nalbums=masik\n[kep-1.jpg]\nstar=yes\n";
const KETTO_UTAN: &str = "[.album:tok]\ntoken=tok\n[kep-0.jpg]\nalbums=masik\n";

const EGY_ELOTTE: &str = "[.album:tok]\nname=Próba\ntoken=tok\n[.album:masik]\nname=Másik\n\
                          token=masik\n[kep-0.jpg]\nalbums=tok,masik\nalbumorder=tok:1.0\n\
                          [kep-1.jpg]\nstar=yes\nalbums=tok\nalbumorder=tok:2.0\n";
/// Ebben a mappában nincs tagja a törölt albumnak, csak a definíciója: az index mappalistája
/// nélkül kimaradna.
const KETTO_ELOTTE: &str = "[.album:tok]\nname=Próba\ntoken=tok\n[kep-0.jpg]\nalbums=masik\n";

struct Valodi {
    proba: Proba,
    egy: PathBuf,
    ketto: PathBuf,
}

/// Két valódi mappa `.picasa.ini` fájlokkal, az albumlista és az index a program útján.
fn valodi_proba(nev: &str) -> Result<Valodi, String> {
    let gyorstar = TesztGyorstar::uj(nev)?;
    let io = |h: std::io::Error| h.to_string();
    let egy = gyorstar.0.join("kepek").join("egy");
    let ketto = gyorstar.0.join("kepek").join("ketto");
    for (mappa, meretek, ini) in [
        (&egy, &[20usize, 10][..], EGY_ELOTTE),
        (&ketto, &[5usize][..], KETTO_ELOTTE),
    ] {
        std::fs::create_dir_all(mappa).map_err(io)?;
        for (i, meret) in meretek.iter().enumerate() {
            std::fs::write(mappa.join(format!("kep-{i}.jpg")), vec![0u8; *meret]).map_err(io)?;
        }
        std::fs::write(mappa.join(".picasa.ini"), ini).map_err(io)?;
    }
    let ido = 1_646_092_800_000_000_000;
    let mappak = vec![
        teszt_mappa(&egy.to_string_lossy(), vec![(20, ido), (10, ido)]),
        teszt_mappa(&ketto.to_string_lossy(), vec![(5, ido)]),
    ];
    let lista = AlbumForras::uj(&gyorstar.0).olvas(&mappak).1;
    let mut proba = Proba::mappakkal_figyelo_nelkul(gyorstar, mappak)?;
    proba
        .kezelo
        .egy_eredmeny(&proba.app, Eredmeny::AlbumAdat(lista, None));
    proba.rajzol();
    Ok(Valodi { proba, egy, ketto })
}

fn ini(mappa: &Path) -> Result<String, String> {
    std::fs::read_to_string(mappa.join(".picasa.ini")).map_err(|h| h.to_string())
}

/// Jobb kattintás az albumsoron, majd a felsorolt tételek sorban.
fn menubol(proba: &mut Proba, token: &str, utvonal: &[&str]) -> Result<(), String> {
    proba.jobb_kattint(albumsor_kozepe(proba, token)?);
    for felirat in utvonal {
        let tetel = proba.sor(felirat)?;
        proba.kattint(tetel, PointerEventButton::Left);
    }
    proba.feldolgoz();
    Ok(())
}

/// Mint a `menubol`, de az utolsó tételre Shift lenyomása mellett kattint.
fn menubol_shift(proba: &mut Proba, token: &str, utvonal: &[&str]) -> Result<(), String> {
    proba.jobb_kattint(albumsor_kozepe(proba, token)?);
    let (utolso, eleje) = utvonal.split_last().ok_or("üres menüút")?;
    for felirat in eleje {
        let tetel = proba.sor(felirat)?;
        proba.kattint(tetel, PointerEventButton::Left);
    }
    let tetel = proba.sor(utolso)?;
    let shift: SharedString = Key::Shift.into();
    proba.app.window().dispatch_event(WindowEvent::KeyPressed {
        text: shift.clone(),
    });
    proba.kattint(tetel, PointerEventButton::Left);
    proba
        .app
        .window()
        .dispatch_event(WindowEvent::KeyReleased { text: shift });
    proba.feldolgoz();
    Ok(())
}

/// A sorrendtartó író bevárása és a válaszának feldolgozása.
fn irasra_var(proba: &mut Proba) {
    proba.kezelo.athelyezes.irok.bevar();
    proba.feldolgoz();
}

/// A törlés ablakának bal felső sarka (332x99 az ablak közepén).
fn ablak_sarka(proba: &Proba) -> (f32, f32) {
    let meret = proba.app.window().size();
    (
        ((meret.width as f32 - 332.0) / 2.0).floor(),
        ((meret.height as f32 - 99.0) / 2.0).floor(),
    )
}

fn gomb(proba: &Proba, x: f32) -> (f32, f32) {
    let (bal, felso) = ablak_sarka(proba);
    (bal + x, felso + 64.0 + 14.0)
}

const IGEN_X: f32 = 172.0 + 49.0;
const NEM_X: f32 = 279.0 + 23.0;

fn torles_kerdez(proba: &Proba) -> bool {
    proba
        .app
        .global::<HelyiMenuAllapot>()
        .get_album_torles_kerdes()
}

#[test]
fn az_album_torlese_elvetheto_es_elfogadva_a_lemezrol_is_torol() -> Result<(), String> {
    let mut v = valodi_proba("album-971-torles")?;
    // a törölt album van nyitva
    let sor = albumsor_kozepe(&v.proba, "tok")?;
    v.proba.kijelol(sor, false);
    assert_eq!(v.proba.app.get_aktiv_album().as_str(), "tok");

    menubol(&mut v.proba, "tok", &["Album törlése"])?;
    assert!(torles_kerdez(&v.proba), "nincs megerősítő ablak");
    assert_eq!(
        v.proba
            .app
            .global::<HelyiMenuAllapot>()
            .get_album_torles_szoveg()
            .as_str(),
        "Biztosan törli a(z) \"Próba\" albumot?"
    );
    let nem = gomb(&v.proba, NEM_X);
    v.proba.kattint(nem, PointerEventButton::Left);
    v.proba.feldolgoz();
    irasra_var(&mut v.proba);
    assert!(!torles_kerdez(&v.proba), "a Nem után is nyitva");
    assert_eq!(ini(&v.egy)?, EGY_ELOTTE, "a Nem átírta az ini-t");
    assert_eq!(ini(&v.ketto)?, KETTO_ELOTTE);
    albumsor_kozepe(&v.proba, "tok")?;

    // Esc és az alapértelmezett fókusz (Nem) Enterrel sem töröl
    for billentyu in [Key::Escape, Key::Return] {
        menubol(&mut v.proba, "tok", &["Album törlése"])?;
        assert!(torles_kerdez(&v.proba));
        v.proba.billentyu(billentyu.into());
        irasra_var(&mut v.proba);
        assert!(!torles_kerdez(&v.proba));
        assert_eq!(ini(&v.egy)?, EGY_ELOTTE);
    }

    menubol(&mut v.proba, "tok", &["Album törlése"])?;
    let igen = gomb(&v.proba, IGEN_X);
    v.proba.kattint(igen, PointerEventButton::Left);
    v.proba.feldolgoz();
    irasra_var(&mut v.proba);
    assert!(!torles_kerdez(&v.proba));
    assert_eq!(ini(&v.egy)?, EGY_UTAN);
    assert_eq!(ini(&v.ketto)?, KETTO_UTAN);
    assert!(
        albumsor_kozepe(&v.proba, "tok").is_err(),
        "a törölt album sora megmaradt"
    );
    albumsor_kozepe(&v.proba, "masik")?;
    // a nyitott törölt album helyett a teljes képtár látszik
    assert_eq!(v.proba.app.get_aktiv_album().as_str(), "");
    assert_eq!(v.proba.kezelo.allapot.borrow().fotok.len(), 3);
    Ok(())
}

#[test]
fn a_meret_szerinti_rendezes_es_a_forditott_sorrend_az_ini_be_kerul() -> Result<(), String> {
    let mut v = valodi_proba("album-971-rendez")?;
    let helyek = |mappa: &Path| -> Result<(String, String), String> {
        let dok = pr_ini::iras::betolt_vagy_ures(&mappa.join(".picasa.ini"))
            .map_err(|h| h.to_string())?;
        let hely = |nev: &str| {
            dok.section(nev)
                .and_then(|s| s.get("albumorder"))
                .unwrap_or_default()
                .to_owned()
        };
        Ok((hely("kep-0.jpg"), hely("kep-1.jpg")))
    };
    menubol(
        &mut v.proba,
        "tok",
        &["Album rendezésének alapja...", "Méret"],
    )?;
    irasra_var(&mut v.proba);
    // a kep-1 a kisebb, ezért az első
    assert_eq!(helyek(&v.egy)?, ("tok:2.0".into(), "tok:1.0".into()));

    menubol(
        &mut v.proba,
        "tok",
        &["Album rendezésének alapja...", "Fordított sorrend"],
    )?;
    irasra_var(&mut v.proba);
    assert_eq!(helyek(&v.egy)?, ("tok:1.0".into(), "tok:2.0".into()));

    menubol(
        &mut v.proba,
        "tok",
        &["Album rendezésének alapja...", "Név"],
    )?;
    irasra_var(&mut v.proba);
    assert_eq!(helyek(&v.egy)?, ("tok:1.0".into(), "tok:2.0".into()));

    // Shift mellett a méret szerinti rendezés csökkenő: a nagyobb kep-0 kerül előre
    menubol_shift(
        &mut v.proba,
        "tok",
        &["Album rendezésének alapja...", "Méret"],
    )?;
    irasra_var(&mut v.proba);
    assert_eq!(helyek(&v.egy)?, ("tok:1.0".into(), "tok:2.0".into()));

    // a fordított sorrenden a Shift nem változtat, ugyanúgy megfordít
    menubol_shift(
        &mut v.proba,
        "tok",
        &["Album rendezésének alapja...", "Fordított sorrend"],
    )?;
    irasra_var(&mut v.proba);
    assert_eq!(helyek(&v.egy)?, ("tok:2.0".into(), "tok:1.0".into()));

    // Shift nélkül újra növekvő a rendezés, a lenyomott Shift nem ragad be
    menubol(
        &mut v.proba,
        "tok",
        &["Album rendezésének alapja...", "Név"],
    )?;
    irasra_var(&mut v.proba);
    assert_eq!(helyek(&v.egy)?, ("tok:1.0".into(), "tok:2.0".into()));
    Ok(())
}

/// A nyitott menü gyökérpanelja, a `~` a szürke, a `-` az elválasztó.
fn panel(proba: &Proba, index: i32) -> Result<Vec<String>, String> {
    let panelek = proba.app.global::<MenuAllapot>().get_panelek();
    let index = usize::try_from(index).map_err(|h| h.to_string())?;
    let tetelek = panelek.row_data(index).ok_or("hiányzó menüpanel")?.tetelek;
    Ok((0..tetelek.row_count())
        .filter_map(|i| tetelek.row_data(i))
        .map(|tetel| {
            if tetel.elvalaszto {
                "-".to_owned()
            } else if tetel.tiltott {
                format!("~{}", tetel.azonosito)
            } else {
                tetel.azonosito.to_string()
            }
        })
        .collect())
}

/// A gyökérpanel almenüjének panelje.
fn almenu_panel(proba: &Proba, gyoker: i32, azonosito: &str) -> Result<i32, String> {
    let panelek = proba.app.global::<MenuAllapot>().get_panelek();
    let gyoker = usize::try_from(gyoker).map_err(|h| h.to_string())?;
    let tetelek = panelek.row_data(gyoker).ok_or("hiányzó panel")?.tetelek;
    (0..tetelek.row_count())
        .filter_map(|i| tetelek.row_data(i))
        .find(|tetel| tetel.azonosito == azonosito)
        .map(|tetel| tetel.almenu)
        .ok_or_else(|| format!("hiányzó almenü: {azonosito}"))
}

/// Három kép a memóriában, `tok` albummal és a Legutóbb frissítve sorral.
fn friss_proba(nev: &str) -> Result<Proba, String> {
    let mut proba = Proba::mappakkal_figyelo_nelkul(TesztGyorstar::uj(nev)?, vec![mappa(3)])?;
    // friss módosítási idővel a Legutóbb frissítve sor is látszik
    proba.kezelo.egy_eredmeny(
        &proba.app,
        Eredmeny::AlbumAdat(album_idovel(&[0, 1, 2], u128::MAX), None),
    );
    proba.rajzol();
    Ok(proba)
}

#[test]
fn a_ket_albummenu_tetelei_sorrendben_a_sajat_engedelyezettsegukkel() -> Result<(), String> {
    let mut proba = friss_proba("album-971-tetelek")?;
    for (token, vart, rendezes, rendezes_tetelei) in [
        ("tok", ALBUM_TETELEK, "albumMenuSortAlbumBy", ALBUM_RENDEZES),
        (
            "]updated",
            FRISS_TETELEK,
            "recentMenuSortAlbumBy",
            FRISS_RENDEZES,
        ),
    ] {
        proba.jobb_kattint(albumsor_kozepe(&proba, token)?);
        let gyoker = proba.app.global::<HelyiMenuAllapot>().get_panel();
        assert_eq!(panel(&proba, gyoker)?, vart, "{token}");
        let almenu = almenu_panel(&proba, gyoker, rendezes)?;
        assert_eq!(panel(&proba, almenu)?, rendezes_tetelei, "{token}");
        proba.billentyu(Key::Escape.into());
        proba.feldolgoz();
    }
    Ok(())
}

#[test]
fn a_kepernyokep_mod_mindket_albummenut_megnyitja() -> Result<(), String> {
    let mut proba = friss_proba("album-971-minta")?;
    for (nev, vart) in [
        ("albumContextMenu", ALBUM_TETELEK),
        ("recentlyUpdatedContextMenu", FRISS_TETELEK),
    ] {
        assert!(
            crate::helyimenu_felulet::mintanyitas(&proba.app, nev),
            "{nev}"
        );
        proba.rajzol();
        let gyoker = proba.app.global::<HelyiMenuAllapot>().get_panel();
        assert_eq!(panel(&proba, gyoker)?, vart, "{nev}");
        proba.billentyu(Key::Escape.into());
        proba.feldolgoz();
    }
    Ok(())
}

#[test]
fn a_kijeloles_tetelei_a_racs_kijeloleset_valtoztatjak() -> Result<(), String> {
    let mut proba = friss_proba("album-971-kijeloles")?;
    for token in ["tok", "]updated"] {
        menubol(&mut proba, token, &["Az összes kép kijelölése"])?;
        assert_eq!(proba.kijeloltek(), [0, 1, 2], "{token}");
        menubol(&mut proba, token, &["Kijelölés törlése"])?;
        assert!(proba.kijeloltek().is_empty(), "{token}");
        menubol(&mut proba, token, &["Kiválasztás megfordítása"])?;
        assert_eq!(proba.kijeloltek(), [0, 1, 2], "{token}");
        menubol(&mut proba, token, &["Kijelölés törlése"])?;
    }
    Ok(())
}

#[test]
fn az_indexkep_frissites_a_megnyitott_mappa_ujraolvasasat_keri() -> Result<(), String> {
    let mut proba = friss_proba("album-971-frissites")?;
    for token in ["tok", "]updated"] {
        proba.kezelo.figyelo_olvasas.ujraolvasando_elvesz();
        menubol(&mut proba, token, &["Indexképek frissítése"])?;
        assert_eq!(
            proba.kezelo.figyelo_olvasas.ujraolvasando_elvesz(),
            [PathBuf::from("/teszt/keptar/egy")],
            "{token}"
        );
    }
    Ok(())
}

#[test]
fn a_nevcimkek_az_album_kepeit_az_arckereso_sorba_teszi() -> Result<(), String> {
    let mut proba = friss_proba("album-971-arcok")?;
    let (ki, be) = std::sync::mpsc::channel();
    proba.kezelo.arc_ki = ki;
    let eddig = proba.kezelo.arc_szamlalo.osszes.load(Ordering::SeqCst);
    menubol(&mut proba, "tok", &["Névcímkék hozzáadása"])?;
    let kuldott: Vec<PathBuf> = be.try_iter().map(|foto: Foto| foto.ut).collect();
    let vart: Vec<PathBuf> = mappa(3).fotok.into_iter().map(|foto| foto.ut).collect();
    assert_eq!(kuldott, vart);
    assert_eq!(
        proba.kezelo.arc_szamlalo.osszes.load(Ordering::SeqCst),
        eddig + 3
    );
    // a Legutóbb frissítve soron a PicasaPy sem ad át albumot: semmi nem indul
    menubol(&mut proba, "]updated", &["Névcímkék hozzáadása"])?;
    assert_eq!(be.try_iter().count(), 0);
    Ok(())
}

#[test]
fn a_leiras_szerkesztese_az_album_lapjat_nyitja() -> Result<(), String> {
    let mut v = valodi_proba("album-971-leiras")?;
    menubol(&mut v.proba, "tok", &["Albumleírás szerkesztése..."])?;
    let hatarido = Instant::now() + Duration::from_secs(20);
    while v.proba.app.global::<AthelyezesAllapot>().get_lap() != AthelyezesLap::UjMappa {
        assert!(Instant::now() < hatarido, "az album lapja nem nyílt meg");
        v.proba.kezelo.utem(&v.proba.app);
        v.proba.rajzol();
    }
    Ok(())
}

#[test]
fn a_soron_kivul_elengedett_jobb_gomb_nem_nyit_menut() -> Result<(), String> {
    let proba = friss_proba("album-971-kivul")?;
    let (x, y) = albumsor_kozepe(&proba, "tok")?;
    let ablak = proba.app.window();
    let button = PointerEventButton::Right;
    let position = LogicalPosition::new(x, y);
    ablak.dispatch_event(WindowEvent::PointerMoved { position });
    ablak.dispatch_event(WindowEvent::PointerPressed { position, button });
    let position = LogicalPosition::new(x + 400.0, y + 200.0);
    ablak.dispatch_event(WindowEvent::PointerMoved { position });
    ablak.dispatch_event(WindowEvent::PointerReleased { position, button });
    proba.rajzol();
    assert!(!proba.helyi_nyitva(), "a soron kívül elengedve menü nyílt");
    Ok(())
}

#[test]
fn az_album_ugro_gomb_lenyomaskor_lep_es_nyomva_tartva_ismetel() -> Result<(), String> {
    let proba = Proba::kepekkel("album-971-ugras", 200)?;
    let ugrasok = Rc::new(RefCell::new(0));
    let szamlalo = Rc::clone(&ugrasok);
    proba
        .app
        .on_album_ugras(move |_| *szamlalo.borrow_mut() += 1);
    let ablak = proba.app.window();
    // a görgetősáv alsó gombja a rács jobb alsó sarkában (a rács 994x549-ig tart)
    let position = LogicalPosition::new(989.0, 537.0);
    let button = PointerEventButton::Left;
    // álló óra: az ismétlés ideje nem függ a gép terhelésétől
    let ora = ProbaOra::megallit();
    ablak.dispatch_event(WindowEvent::PointerMoved { position });
    ablak.dispatch_event(WindowEvent::PointerPressed { position, button });
    assert_eq!(*ugrasok.borrow(), 1, "lenyomáskor nem lépett");
    ora.tovabb(Duration::ZERO);
    for (lepes_ms, vart) in [(290, 1), (20, 2), (90, 2), (20, 3), (110, 4)] {
        ora.tovabb(Duration::from_millis(lepes_ms));
        assert_eq!(*ugrasok.borrow(), vart, "{lepes_ms} ms lépés után");
    }
    ablak.dispatch_event(WindowEvent::PointerReleased { position, button });
    ora.tovabb(Duration::ZERO);
    ora.tovabb(Duration::from_millis(500));
    assert_eq!(*ugrasok.borrow(), 4, "elengedve is ismétel");
    Ok(())
}
