//! A képtálca (#967) valódi egéreseményekkel, 1000x680-as ablakban.

use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

use slint::platform::{Key, PointerEventButton, WindowEvent};
use slint::{ComponentHandle, LogicalPosition, Model};

use super::racs_tesztek::Proba;
use crate::felulet_generalt::KeptalcaAllapot;
use crate::keptalca::felulet::talca_utak;
use crate::megnyitas_ezzel_felulet::probamappa::Probamappa;
use crate::munkasok::{Eredmeny, Foto, Mappa};
use crate::{AppWindow, AthelyezesAllapot, AthelyezesLap, HibasavAllapot, MenuAllapot};

#[path = "albumtagsag_felulet_tesztek.rs"]
mod albumtagsag; // a kép menüjének albumtételei (#990) ugyanezekkel a segédekkel
#[path = "keptalca_lelet_tesztek.rs"]
mod lelet;
#[path = "keptalca_felulet_967_tesztek.rs"]
mod maradek_967;

// A doboz x = 5..350, y = 595..676 (`app_allapot_sav.slint`, `talca.slint`).
const MEGTARTAS: (f32, f32) = (326.0, 611.0);
const URITES: (f32, f32) = (326.0, 637.0);
const HOZZAADAS: (f32, f32) = (326.0, 665.0);
const ELSO_BELYEG: (f32, f32) = (37.0, 627.0);
/// A sáv üres része a doboz és a képműveletek között.
const URES_SAV: (f32, f32) = (357.0, 640.0);
/// Az ürítés kérdésének gombjai (385x87-es lap az ablak közepén).
const TORLES_GOMB: (f32, f32) = (557.0, 368.0);
const MEGSE_GOMB: (f32, f32) = (648.0, 368.0);
const EXPORT_GOMB: (f32, f32) = (642.0, 653.0);
const LEVEL_GOMB: (f32, f32) = (587.0, 653.0);

fn utak(nevek: &[&str]) -> Vec<PathBuf> {
    nevek.iter().map(PathBuf::from).collect()
}

fn egeresemeny(app: &AppWindow, pont: (f32, f32), gomb: PointerEventButton, le: bool) {
    let position = LogicalPosition::new(pont.0, pont.1);
    let esemeny = if le {
        WindowEvent::PointerPressed {
            position,
            button: gomb,
        }
    } else {
        WindowEvent::PointerReleased {
            position,
            button: gomb,
        }
    };
    app.window()
        .dispatch_event(WindowEvent::PointerMoved { position });
    app.window().dispatch_event(esemeny);
}

/// Rajzolás és egy ütem: a modell változása a következő kattintás előtt elemekké válik.
fn lep(proba: &mut Proba) {
    proba.menut_rajzol();
    proba.kezelo.utem(&proba.app);
    proba.menut_rajzol();
}

fn bal(proba: &mut Proba, pont: (f32, f32)) {
    proba.menupontok.borrow_mut().retain(|m| m.0 == -1);
    proba.menut_rajzol();
    proba.kattint(pont.0, pont.1, &[]);
    lep(proba);
}

fn jobb(proba: &mut Proba, pont: (f32, f32)) {
    proba.menupontok.borrow_mut().retain(|m| m.0 == -1);
    proba.menut_rajzol();
    egeresemeny(&proba.app, pont, PointerEventButton::Right, true);
    egeresemeny(&proba.app, pont, PointerEventButton::Right, false);
    lep(proba);
}

/// Lenyomás, mozgatás és felengedés a bal gombbal.
fn huz(proba: &mut Proba, honnan: (f32, f32), hova: (f32, f32), kozben: impl Fn(&AppWindow)) {
    proba.menut_rajzol();
    egeresemeny(&proba.app, honnan, PointerEventButton::Left, true);
    for resz in [0.5_f32, 1.0] {
        let position = LogicalPosition::new(
            honnan.0 + (hova.0 - honnan.0) * resz,
            honnan.1 + (hova.1 - honnan.1) * resz,
        );
        proba
            .app
            .window()
            .dispatch_event(WindowEvent::PointerMoved { position });
    }
    kozben(&proba.app);
    egeresemeny(&proba.app, hova, PointerEventButton::Left, false);
    lep(proba);
}

/// A megnyitott menü tételei sorrendben.
fn menutetelek(proba: &Proba) -> Vec<(usize, usize, String, bool)> {
    let panelek = proba.app.global::<MenuAllapot>().get_panelek();
    panelek
        .iter()
        .enumerate()
        .flat_map(|(panel, adat)| {
            adat.tetelek
                .iter()
                .enumerate()
                .map(|(sor, tetel)| (panel, sor, tetel.azonosito.to_string(), tetel.tiltott))
                .collect::<Vec<_>>()
        })
        .collect()
}

fn tetel_hely(proba: &Proba, azonosito: &str) -> Result<(f32, f32, f32, f32), String> {
    let (panel, sor, _, tiltott) = menutetelek(proba)
        .into_iter()
        .find(|tetel| tetel.2 == azonosito)
        .ok_or_else(|| format!("nincs {azonosito} a megnyitott menüben"))?;
    if tiltott {
        return Err(format!("a(z) {azonosito} tétel szürke"));
    }
    proba
        .menupontok
        .borrow()
        .iter()
        .find(|(p, s, ..)| *p == panel as i32 && *s == sor as i32)
        .map(|(_, _, x, y, szel, mag)| (*x, *y, *szel, *mag))
        .ok_or_else(|| format!("nem rajzolódott ki a(z) {azonosito} tétel"))
}

fn tetelre(proba: &mut Proba, azonosito: &str) -> Result<(), String> {
    let (x, y, szel, mag) = tetel_hely(proba, azonosito)?;
    bal(proba, (x + szel / 2.0, y + mag / 2.0));
    Ok(())
}

/// A mappasor közepe a hasábon.
fn mappasor(proba: &Proba, mappa: &str) -> Result<(usize, (f32, f32)), String> {
    let sorok = proba.app.get_mappak();
    let sor = sorok
        .iter()
        .position(|elem| elem.ut == mappa)
        .ok_or_else(|| format!("nincs {mappa} mappasor"))?;
    let y = proba.app.get_mappafejlec_y() + 33.0 + 22.0 * sor as f32;
    Ok((sor, (60.0, y)))
}

fn var(proba: &mut Proba, mi: &str, kesz: impl Fn(&Proba) -> bool) -> Result<(), String> {
    let hatarido = Instant::now() + Duration::from_secs(20);
    while !kesz(proba) {
        if Instant::now() > hatarido {
            return Err(format!("nem történt meg: {mi}"));
        }
        std::thread::sleep(Duration::from_millis(10));
        proba.kezelo.utem(&proba.app);
    }
    Ok(())
}

/// Valódi mappa három fájllal a rács végén; a rácsbeli sorszámuk 6, 7, 8.
fn lemezes_mappa(proba: &mut Proba) -> Result<(Probamappa, Vec<PathBuf>), String> {
    let tar = Probamappa::uj("967-talca")?;
    let mappa = tar.ut().join("kepek");
    std::fs::create_dir_all(&mappa).map_err(|hiba| hiba.to_string())?;
    let mut fotok = Vec::new();
    for nev in ["a.jpg", "b.jpg", "c.jpg"] {
        let ut = mappa.join(nev);
        std::fs::write(&ut, b"x").map_err(|hiba| hiba.to_string())?;
        fotok.push(Foto {
            ut,
            meret: 1,
            mtime_ns: 0,
        });
    }
    let utak = fotok.iter().map(|foto| foto.ut.clone()).collect();
    let uj = Mappa {
        ut: mappa,
        nev: "kepek".to_owned(),
        fotok,
    };
    proba.kezelo.allapot.borrow_mut().hozzaad(uj, 3);
    proba.kezelo.modell.ujraepit();
    Ok((tar, utak))
}

fn ini(mappa_kepe: &Path) -> String {
    mappa_kepe
        .parent()
        .and_then(|mappa| std::fs::read_to_string(mappa.join(".picasa.ini")).ok())
        .unwrap_or_default()
}

fn talca_sorai(proba: &Proba) -> Vec<(String, bool, bool)> {
    proba
        .app
        .global::<KeptalcaAllapot>()
        .get_kepek()
        .iter()
        .map(|sor| (sor.ut.to_string(), sor.megtartott, sor.kijelolt))
        .collect()
}

#[test]
fn a_racsbol_tukrozott_kep_eltunik_a_megtartott_mappavaltas_utan_is_marad() -> Result<(), String> {
    let mut proba = Proba::ket_mappas()?;
    proba.kep_kattintas(0, &[])?;
    assert_eq!(talca_utak(), utak(&["album/0.jpg"]));
    bal(&mut proba, MEGTARTAS);
    proba.kep_kattintas(1, &[])?;
    assert_eq!(talca_utak(), utak(&["album/0.jpg", "album/1.jpg"]));
    let (_, masodik_mappasor) = mappasor(&proba, "masodik")?;
    bal(&mut proba, masodik_mappasor);
    assert!(
        proba.kijelolt().is_empty(),
        "a mappaváltás törli a jelölést"
    );
    assert_eq!(talca_utak(), utak(&["album/0.jpg"]));
    assert_eq!(
        talca_sorai(&proba),
        [("album/0.jpg".to_owned(), true, false)]
    );
    Ok(())
}

#[test]
fn az_urites_kerdez_a_megse_megtart_a_torles_uriti() -> Result<(), String> {
    let mut proba = Proba::uj(680)?;
    proba.kep_kattintas(0, &[])?;
    proba.kep_kattintas(1, &[Key::Control])?;
    bal(&mut proba, MEGTARTAS);
    let kerdez = |proba: &Proba| proba.app.global::<KeptalcaAllapot>().get_urites_kerdes();
    bal(&mut proba, URITES);
    assert!(kerdez(&proba), "nincs ürítés-kérdés");
    bal(&mut proba, MEGSE_GOMB);
    assert!(!kerdez(&proba), "a Mégse nem zárta be a kérdést");
    assert_eq!(talca_utak().len(), 2);
    bal(&mut proba, URITES);
    bal(&mut proba, TORLES_GOMB);
    assert!(!kerdez(&proba));
    assert!(talca_utak().is_empty());
    assert!(talca_sorai(&proba).is_empty());
    Ok(())
}

#[test]
fn a_menu_a_talcan_kijelolt_kepet_veszi_le_a_racs_jelolese_marad() -> Result<(), String> {
    let mut proba = Proba::uj(680)?;
    proba.kep_kattintas(0, &[])?;
    proba.kep_kattintas(1, &[Key::Control])?;
    bal(&mut proba, ELSO_BELYEG);
    assert!(talca_sorai(&proba)[0].2, "a bélyegre kattintás nem jelöl");
    // a jobb gomb a bélyegképen is menüt nyit
    jobb(&mut proba, ELSO_BELYEG);
    tetelre(&mut proba, "trayMenuRemoveSelection")?;
    assert_eq!(talca_utak(), utak(&["album/1.jpg"]));
    assert_eq!(proba.kijelolt(), [0, 1]);
    Ok(())
}

#[test]
fn a_sav_ures_reszen_nyilo_menu_megtartasa_a_racs_kijelolesere_hat() -> Result<(), String> {
    let mut proba = Proba::uj(680)?;
    proba.kep_kattintas(0, &[])?;
    jobb(&mut proba, URES_SAV);
    let azonositok: Vec<String> = menutetelek(&proba).into_iter().map(|t| t.2).collect();
    for tetel in [
        "trayMenuViewAndEdit",
        "trayMenuLocate",
        "trayMenuProperties",
    ] {
        assert!(azonositok.iter().any(|a| a == tetel), "{azonositok:?}");
    }
    tetelre(&mut proba, "trayMenuKeepSelection")?;
    proba.kep_kattintas(1, &[])?;
    assert_eq!(talca_utak(), utak(&["album/0.jpg", "album/1.jpg"]));
    assert!(talca_sorai(&proba)[0].1);
    Ok(())
}

#[test]
fn a_forgatas_es_a_megkereses_a_menubol_a_megfelelo_kepekre_hat() -> Result<(), String> {
    let mut proba = Proba::uj(680)?;
    let kertek = std::rc::Rc::new(std::cell::RefCell::new(Vec::<String>::new()));
    let menu = proba.app.global::<MenuAllapot>();
    let ide = std::rc::Rc::clone(&kertek);
    menu.on_csoportos_kerve(move |mit| ide.borrow_mut().push(mit.to_string()));
    let ide = std::rc::Rc::clone(&kertek);
    menu.on_lemezen_kerve(move |mit| ide.borrow_mut().push(mit.to_string()));
    proba.kep_kattintas(0, &[])?;
    proba.kep_kattintas(1, &[Key::Control])?;
    for tetel in ["trayMenuRotateRight", "trayMenuRotateLeft"] {
        jobb(&mut proba, URES_SAV);
        tetelre(&mut proba, tetel)?;
    }
    bal(&mut proba, ELSO_BELYEG);
    jobb(&mut proba, URES_SAV);
    tetelre(&mut proba, "trayMenuLocate")?;
    assert_eq!(
        *kertek.borrow(),
        ["menuBatchRotateRight", "menuBatchRotateLeft", "helyi-kepek"]
    );
    assert_eq!(
        crate::keptalca::felulet::lemez_celok(),
        Some(utak(&["album/0.jpg"]))
    );
    assert_eq!(proba.kijelolt(), [0, 1], "a menü átírta a rács jelölését");
    Ok(())
}

#[test]
fn a_megjelenites_megnyit_es_a_nezoben_a_megtartas_tiltott() -> Result<(), String> {
    let mut proba = Proba::uj(680)?;
    proba.kep_kattintas(2, &[])?;
    jobb(&mut proba, URES_SAV);
    tetelre(&mut proba, "trayMenuViewAndEdit")?;
    assert!(proba.app.get_nezo_nyitva(), "nem nyílt meg a néző");
    bal(&mut proba, MEGTARTAS);
    assert!(
        talca_sorai(&proba).iter().all(|sor| !sor.1),
        "a nézőben a Megtartás gomb működött"
    );
    Ok(())
}

#[test]
fn a_racsbol_a_talcara_huzott_kijeloles_megtartodik() -> Result<(), String> {
    let mut proba = Proba::uj(680)?;
    proba.kep_kattintas(0, &[])?;
    proba.kep_kattintas(1, &[Key::Control])?;
    let honnan = proba.cella_kozepe(0)?;
    huz(&mut proba, honnan, (200.0, 640.0), |_| {});
    assert!(
        talca_sorai(&proba).iter().all(|sor| sor.1),
        "nem tartotta meg"
    );
    proba.kep_kattintas(3, &[])?;
    assert_eq!(
        talca_utak(),
        utak(&["album/0.jpg", "album/1.jpg", "album/3.jpg"])
    );
    Ok(())
}

/// Valódi forrás- és célmappa a hasábon: az áthelyezés a lemezt olvassa.
fn ket_lemezes_mappasor(proba: &mut Proba) -> Result<(Probamappa, PathBuf), String> {
    let (tar, forras) = lemezes_mappa(proba)?;
    let forras_mappa = forras[0].parent().ok_or("nincs forrásmappa")?.to_path_buf();
    let cel = tar.ut().join("cel");
    std::fs::create_dir_all(&cel).map_err(|hiba| hiba.to_string())?;
    let mappa = |ut: &Path, nev: &str, fotok: &[PathBuf]| Mappa {
        ut: ut.to_path_buf(),
        nev: nev.to_owned(),
        fotok: fotok
            .iter()
            .map(|ut| Foto {
                ut: ut.clone(),
                meret: 1,
                mtime_ns: 0,
            })
            .collect(),
    };
    let sorok = [
        mappa(&forras_mappa, "kepek", &forras),
        mappa(&cel, "cel", &[]),
    ];
    proba
        .kezelo
        .oldalsav_kezelo
        .borrow_mut()
        .alkalmaz_mappak(&proba.app, &sorok);
    Ok((tar, cel))
}

#[test]
fn a_talcarol_mappasorra_huzas_athelyezest_ker() -> Result<(), String> {
    let mut proba = Proba::uj(680)?;
    let (_tar, cel_mappa) = ket_lemezes_mappasor(&mut proba)?;
    proba.kep_kattintas(6, &[])?;
    proba.menut_rajzol();
    let (sor, cel) = mappasor(&proba, &cel_mappa.to_string_lossy())?;
    // a PicasaPy-ban is csak a tálcán kijelölt kép húzható
    bal(&mut proba, ELSO_BELYEG);
    huz(&mut proba, ELSO_BELYEG, cel, |app| {
        let cel_sor = app.global::<AthelyezesAllapot>().get_cel_sor();
        assert_eq!(usize::try_from(cel_sor), Ok(sor), "nincs cél-kiemelés");
    });
    var(&mut proba, "megerősítő ablak", |proba| {
        proba.app.global::<AthelyezesAllapot>().get_lap() == AthelyezesLap::Megerosites
    })?;
    let allapot = proba.app.global::<AthelyezesAllapot>();
    assert_eq!(allapot.get_cel_sor(), -1);
    let szoveg = format!("{} {}", allapot.get_szoveg(), allapot.get_cel_szoveg());
    assert!(szoveg.contains("cel"), "{szoveg}");
    Ok(())
}

#[test]
fn a_kesve_erkezo_belyegkep_jelolesvaltas_nelkul_megjelenik() -> Result<(), String> {
    let mut proba = Proba::uj(680)?;
    proba.kep_kattintas(0, &[])?;
    let szelesseg = |proba: &Proba| {
        let kepek = proba.app.global::<KeptalcaAllapot>().get_kepek();
        kepek.row_data(0).map_or(0, |sor| sor.kep.size().width)
    };
    assert_eq!(szelesseg(&proba), 0, "a próbakép már be volt töltve");
    let foto = proba.kezelo.allapot.borrow().fotok[0].clone();
    proba
        .kezelo
        .eredmeny_ki
        .send(Eredmeny::Belyegkep {
            id: 0,
            foto,
            kep: Some(pr_thumbs::belyegkep::Pixelek {
                szel: 16,
                mag: 16,
                rgb: vec![90; 16 * 16 * 3],
            }),
            szerkesztett: false,
        })
        .map_err(|hiba| hiba.to_string())?;
    var(&mut proba, "bélyegkép a tálcán", |proba| {
        szelesseg(proba) == 16
    })
}

#[test]
fn a_torolt_kep_lekerul_az_athelyezett_az_uj_utvonalan_marad() -> Result<(), String> {
    let mut proba = Proba::uj(680)?;
    proba.kep_kattintas(0, &[])?;
    proba.kep_kattintas(1, &[Key::Control])?;
    bal(&mut proba, MEGTARTAS);
    crate::keptalca::felulet::konyvtar_valtozott(&proba.app, &utak(&["album/0.jpg"]), &[]);
    assert_eq!(talca_utak(), utak(&["album/1.jpg"]));
    let parok = [(PathBuf::from("album/1.jpg"), PathBuf::from("uj/1.jpg"))];
    crate::keptalca::felulet::athelyezve(&proba.app, &parok);
    assert_eq!(talca_utak(), utak(&["uj/1.jpg"]));
    Ok(())
}

#[test]
fn az_exportalas_a_talca_tartalmat_viszi() -> Result<(), String> {
    let mut proba = Proba::ket_mappas()?;
    proba.kep_kattintas(6, &[])?;
    bal(&mut proba, MEGTARTAS);
    // PicasaPy `TrayActionArea.qml`: rács-kijelölés nélkül a gomb tiltott, teli tálcánál is
    proba.kijeloles_nelkul();
    lep(&mut proba);
    assert_eq!(talca_sorai(&proba).len(), 1);
    let allapot = proba.app.global::<AthelyezesAllapot>();
    assert!(!allapot.get_export_engedelyezett());
    proba.kep_kattintas(1, &[])?;
    bal(&mut proba, EXPORT_GOMB);
    var(&mut proba, "export ablak", |proba| {
        proba.app.global::<AthelyezesAllapot>().get_export_nyitva()
    })?;
    // az ablak a tálca első képének mappáját ajánlja névnek, nem a rács kijelöléséét
    let allapot = proba.app.global::<AthelyezesAllapot>();
    assert_eq!(allapot.get_export_nev().as_str(), "masodik");
    Ok(())
}

#[test]
fn az_email_gomb_a_talca_tartalmat_kuldi() -> Result<(), String> {
    let mut proba = Proba::ket_mappas()?;
    if let Ok(mut rogzitett) = crate::keptalca::felulet::LEVEL_ROGZITES.lock() {
        rogzitett.clear();
    }
    proba.kep_kattintas(6, &[])?;
    bal(&mut proba, MEGTARTAS);
    // PicasaPy `TrayActionArea.qml`: rács-kijelölés nélkül a gomb tiltott, teli tálcánál is
    proba.kijeloles_nelkul();
    lep(&mut proba);
    assert_eq!(talca_sorai(&proba).len(), 1);
    assert!(!proba
        .app
        .global::<KeptalcaAllapot>()
        .get_level_engedelyezett());
    bal(&mut proba, LEVEL_GOMB);
    assert!(
        crate::keptalca::felulet::LEVEL_ROGZITES
            .lock()
            .map(|rogzitett| rogzitett.is_empty())
            .unwrap_or(false),
        "a tiltott E-mail gomb küldést indított"
    );
    // kijelöléssel a gomb él, és a tálca tartalma megy, nem a rács kijelölése
    proba.kep_kattintas(1, &[])?;
    lep(&mut proba);
    assert!(proba
        .app
        .global::<KeptalcaAllapot>()
        .get_level_engedelyezett());
    bal(&mut proba, LEVEL_GOMB);
    var(&mut proba, "küldés indítása", |_| {
        crate::keptalca::felulet::LEVEL_ROGZITES
            .lock()
            .map(|rogzitett| !rogzitett.is_empty())
            .unwrap_or(false)
    })?;
    let kuldott = crate::keptalca::felulet::LEVEL_ROGZITES
        .lock()
        .map_err(|hiba| hiba.to_string())?
        .last()
        .cloned()
        .unwrap_or_default();
    assert_eq!(kuldott, talca_utak());
    Ok(())
}

#[test]
fn a_hozzaadas_menu_a_gomb_folott_nyilik_es_a_csillag_kapcsol() -> Result<(), String> {
    let mut proba = Proba::uj(680)?;
    let (_tar, fajlok) = lemezes_mappa(&mut proba)?;
    proba.kep_kattintas(6, &[])?;
    proba.kep_kattintas(7, &[Key::Control])?;
    bal(&mut proba, HOZZAADAS);
    let azonositok: Vec<String> = menutetelek(&proba).into_iter().map(|t| t.2).collect();
    assert_eq!(
        azonositok,
        [
            "trayAddToScreensaverItem",
            "trayAddToStarredPhotosItem",
            "trayAddToNewAlbumItem"
        ]
    );
    assert!(
        menutetelek(&proba)
            .iter()
            .find(|tetel| tetel.2 == "trayAddToScreensaverItem")
            .is_some_and(|tetel| tetel.3),
        "a meg nem írt képernyővédő-tétel aktív"
    );
    let (x, y, _, magassag) = tetel_hely(&proba, "trayAddToNewAlbumItem")?;
    assert!(
        y + magassag <= HOZZAADAS.1 - 10.0,
        "a menü nem a gomb fölött: {x} {y} {magassag}"
    );
    assert!((x - 309.0).abs() <= 4.0, "a menü bal széle: {x}");
    tetelre(&mut proba, "trayAddToStarredPhotosItem")?;
    var(&mut proba, "csillag az ini-ben", |_| {
        ini(&fajlok[0]).matches("star=yes").count() == 2
    })?;
    bal(&mut proba, HOZZAADAS);
    tetelre(&mut proba, "trayAddToStarredPhotosItem")?;
    var(&mut proba, "csillag levétele", |_| {
        !ini(&fajlok[0]).contains("star=yes")
    })
}

/// Az első két képből a gomb menüjével új album, majd vissza a mappára; az album tokenjét adja.
fn uj_album_ket_keppel(proba: &mut Proba) -> Result<String, String> {
    proba.kep_kattintas(6, &[])?;
    proba.kep_kattintas(7, &[Key::Control])?;
    bal(proba, HOZZAADAS);
    tetelre(proba, "trayAddToNewAlbumItem")?;
    var(proba, "Album tulajdonságai ablak", |proba| {
        proba.app.global::<AthelyezesAllapot>().get_lap() == AthelyezesLap::UjMappa
    })?;
    proba.billentyu(Key::Return);
    var(proba, "az új album megnyílik", |proba| {
        !proba.app.get_aktiv_album().is_empty()
    })?;
    let token = proba.app.get_aktiv_album().to_string();
    let (_, album_mappasor) = mappasor(proba, "album")?;
    bal(proba, album_mappasor);
    Ok(token)
}

#[test]
fn az_uj_album_megkapja_a_kepeket_es_a_menubol_bovitheto() -> Result<(), String> {
    let mut proba = Proba::uj(680)?;
    let (_tar, fajlok) = lemezes_mappa(&mut proba)?;
    let token = uj_album_ket_keppel(&mut proba)?;
    let szoveg = ini(&fajlok[0]);
    assert!(szoveg.contains(&format!("[.album:{token}]")), "{szoveg}");
    assert_eq!(
        szoveg.matches(&format!("albums={token}")).count(),
        2,
        "{szoveg}"
    );

    // a harmadik kép a menüből kerül az albumba
    proba.kep_kattintas(8, &[])?;
    bal(&mut proba, HOZZAADAS);
    let tetel = format!("trayAddToAlbumItem:{token}");
    tetelre(&mut proba, &tetel)?;
    var(&mut proba, "a harmadik kép az albumban", |_| {
        ini(&fajlok[0]).matches(&format!("albums={token}")).count() == 3
    })?;
    var(&mut proba, "az album darabszáma", |proba| {
        proba
            .kezelo
            .oldalsav_kezelo
            .borrow()
            .albumok
            .albumlista
            .albumok()
            .iter()
            .any(|sor| sor.token() == token && sor.tagok().len() == 3)
    })
}

#[test]
fn a_sikertelen_albumba_iras_a_hibasavon_latszik() -> Result<(), String> {
    let mut proba = Proba::uj(680)?;
    let (_tar, fajlok) = lemezes_mappa(&mut proba)?;
    let token = uj_album_ket_keppel(&mut proba)?;
    // az ini helyén könyvtár áll, így a harmadik kép beírása biztosan elbukik
    let ini_ut = fajlok[0].with_file_name(".picasa.ini");
    std::fs::remove_file(&ini_ut).map_err(|hiba| hiba.to_string())?;
    std::fs::create_dir(&ini_ut).map_err(|hiba| hiba.to_string())?;
    proba.kep_kattintas(8, &[])?;
    bal(&mut proba, HOZZAADAS);
    tetelre(&mut proba, &format!("trayAddToAlbumItem:{token}"))?;
    var(&mut proba, "a hibasáv", |proba| {
        proba
            .app
            .global::<HibasavAllapot>()
            .get_szoveg()
            .starts_with("Albumhoz adás sikertelen: ")
    })
}

#[test]
fn a_talcan_a_shift_tartomanyt_jelol_a_ctrl_egy_kepet_kapcsol() -> Result<(), String> {
    let mut proba = Proba::uj(680)?;
    proba.kep_kattintas(0, &[])?;
    proba.kep_kattintas(1, &[Key::Control])?;
    proba.kep_kattintas(2, &[Key::Control])?;
    bal(&mut proba, MEGTARTAS);
    let kijeloltek =
        |proba: &Proba| -> Vec<bool> { talca_sorai(proba).iter().map(|sor| sor.2).collect() };
    // a három 54 px-es bélyegkép 56 px-enként követi egymást
    let harmadik = (ELSO_BELYEG.0 + 112.0, ELSO_BELYEG.1);
    let masodik = (ELSO_BELYEG.0 + 56.0, ELSO_BELYEG.1);

    bal(&mut proba, ELSO_BELYEG);
    assert_eq!(kijeloltek(&proba), [true, false, false]);
    proba.kattint(harmadik.0, harmadik.1, &[Key::Shift]);
    lep(&mut proba);
    assert_eq!(kijeloltek(&proba), [true, true, true]);
    proba.kattint(masodik.0, masodik.1, &[Key::Control]);
    lep(&mut proba);
    assert_eq!(kijeloltek(&proba), [true, false, true]);
    Ok(())
}
