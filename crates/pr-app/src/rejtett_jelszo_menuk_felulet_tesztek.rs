//! A Rejtett mappák helyi menüjéből nyíló jelszókezelő valódi kattintásos próbái.

use std::time::{Duration, Instant};

use slint::platform::{PointerEventButton, WindowEvent};
use slint::{ComponentHandle, LogicalPosition, Model};

use super::jelszo_felulet_tesztek::{
    jelszo_csere_gombra_kattint, jelszo_ellenorzes_megvarasa, jelszo_torles_gombra_kattint,
    modvaltas_megvarasa,
};
use super::{
    jelszo_gombra_kattint, mentes_megvarasa, proba_magassag, rejtett_menupont_kattintasa, Proba,
    Torles,
};
use crate::beallitas_tar;
use crate::felulet_generalt::RejtettJelszoAllapot;
use crate::gyujtemeny_jelszo::{GyujtemenyAllapot, Jelszo, Lenyomat};

fn jelszoablak_megvarasa(proba: &mut Proba) -> Result<(), String> {
    let hatarido = Instant::now() + Duration::from_secs(3);
    loop {
        proba.kezelo.utem(&proba.app);
        proba.menut_rajzol();
        if proba.app.global::<RejtettJelszoAllapot>().get_nyitva() {
            return Ok(());
        }
        if Instant::now() >= hatarido {
            return Err("a helyi menüpont nem nyitotta meg a jelszóablakot".to_owned());
        }
        std::thread::sleep(Duration::from_millis(20));
    }
}

fn jelszoablak_megse(proba: &mut Proba) -> Result<(), String> {
    proba.app.window().dispatch_event(WindowEvent::KeyPressed {
        text: slint::platform::Key::Escape.into(),
    });
    proba.app.window().dispatch_event(WindowEvent::KeyReleased {
        text: slint::platform::Key::Escape.into(),
    });
    proba.kezelo.utem(&proba.app);
    if proba.app.global::<RejtettJelszoAllapot>().get_nyitva() {
        return Err("a jelszóablak bezárási kérése nem zárta be az ablakot".to_owned());
    }
    Ok(())
}

pub(super) fn rejtett_csoport_elokeszites(proba: &mut Proba) {
    let mut oldalsav = proba.kezelo.oldalsav_kezelo.borrow_mut();
    oldalsav.rejtett_adatok_beallit(
        &proba.app,
        std::collections::HashSet::from([std::path::PathBuf::from("album")]),
        std::collections::HashSet::new(),
    );
    oldalsav.rejtettek_latszanak(&proba.app, true);
}

fn rejtett_fejlec_sor(proba: &Proba) -> Result<usize, String> {
    let lista = proba.kezelo.oldalsav_lista();
    (0..lista.row_count())
        .find(|&index| {
            lista
                .row_data(index)
                .is_some_and(|elem| elem.fajta == "hidden" && elem.nev == "Rejtett mappák")
        })
        .ok_or_else(|| "hiányzik a hidden fajtájú Rejtett mappák csoport fejléc".to_owned())
}

fn jobb_kattint_sorra(proba: &mut Proba, sor: usize) {
    let y = proba.app.get_mappafejlec_y()
        + 33.0
        + 22.0 * sor as f32
        + proba.app.get_oldalsav_gorgetes();
    let hely = LogicalPosition::new(60.0, y);
    let ablak = proba.app.window();
    ablak.dispatch_event(WindowEvent::PointerMoved { position: hely });
    ablak.dispatch_event(WindowEvent::PointerPressed {
        position: hely,
        button: PointerEventButton::Right,
    });
    ablak.dispatch_event(WindowEvent::PointerReleased {
        position: hely,
        button: PointerEventButton::Right,
    });
    proba.kezelo.utem(&proba.app);
    proba.menut_rajzol();
}

fn nyitott_helyi_menu_azonositok(proba: &Proba) -> Vec<String> {
    let allapot = proba.app.global::<crate::MenuAllapot>();
    if allapot.get_nyitott() != proba.app.global::<crate::HelyiMenuAllapot>().get_jel() {
        return Vec::new();
    }
    let Ok(panel) = usize::try_from(proba.app.global::<crate::HelyiMenuAllapot>().get_panel())
    else {
        return Vec::new();
    };
    let Some(adat) = allapot.get_panelek().row_data(panel) else {
        return Vec::new();
    };
    adat.tetelek
        .iter()
        .map(|tetel| tetel.azonosito.to_string())
        .collect()
}

pub(super) fn jelszomenupont_kattintas_rejtett_fejlecrol(
    proba: &mut Proba,
) -> Result<(), String> {
    proba.menut_rajzol();
    let sor = rejtett_fejlec_sor(proba)?;
    jobb_kattint_sorra(proba, sor);

    let allapot = proba.app.global::<crate::MenuAllapot>();
    let (panel, menupont_sor) = allapot
        .get_panelek()
        .iter()
        .enumerate()
        .find_map(|(panel, adat)| {
            adat.tetelek
                .iter()
                .position(|tetel| tetel.azonosito == "collectionMenuPassword")
                .map(|sor| (panel, sor))
        })
        .ok_or("a Rejtett mappák helyi menüje nem tartalmaz jelszókezelőt")?;
    let panel_adat = allapot
        .get_panelek()
        .row_data(panel)
        .ok_or("hiányzik a gyűjteménymenü paneladata")?;
    let rename = panel_adat
        .tetelek
        .iter()
        .find(|tetel| tetel.azonosito == "collectionMenuRename")
        .ok_or("hiányzik az átnevezés tétel")?;
    assert!(
        rename.tiltott,
        "az átnevezés tételnek szürkének kell lennie"
    );
    let remove = panel_adat
        .tetelek
        .iter()
        .find(|tetel| tetel.azonosito == "collectionMenuRemove")
        .ok_or("hiányzik az eltávolítás tétel")?;
    assert!(
        remove.tiltott,
        "az eltávolítás tételnek szürkének kell lennie"
    );
    let tetel = panel_adat
        .tetelek
        .row_data(menupont_sor)
        .ok_or("hiányzik a jelszókezelő menüsor")?;
    assert!(!tetel.tiltott, "a jelszókezelő menüpont szürke");
    assert_eq!(tetel.felirat.as_str(), "Jelszó megadása/módosítása...");
    let (x, y, szelesseg, magassag) = proba
        .menupontok
        .borrow()
        .iter()
        .find(|(rajzolt_panel, rajzolt_sor, ..)| {
            *rajzolt_panel == panel as i32 && *rajzolt_sor == menupont_sor as i32
        })
        .map(|(_, _, x, y, szelesseg, magassag)| (*x, *y, *szelesseg, *magassag))
        .ok_or("a jelszókezelő menüpont nem rajzolódott ki")?;
    proba.kattint(x + szelesseg / 2.0, y + magassag / 2.0, &[]);
    jelszoablak_megvarasa(proba)
}

#[test]
fn a_rejtett_csoport_jobbkattintasos_jelszomenuje_feloldva_mukodik() -> Result<(), String> {
    let (mut proba, gyoker) = proba_magassag(680)?;
    let _tak = Torles(&gyoker);
    *proba.kezelo.rejtett_jelszo.borrow_mut() = GyujtemenyAllapot {
        lenyomat: Lenyomat::picasa(&Jelszo::uj("titok")),
        feloldva: true,
        ..GyujtemenyAllapot::default()
    };
    rejtett_csoport_elokeszites(&mut proba);
    jelszomenupont_kattintas_rejtett_fejlecrol(&mut proba)?;

    let felulet = proba.app.global::<RejtettJelszoAllapot>();
    assert_eq!(felulet.get_uzemmod().as_str(), "manage");
    assert_eq!(felulet.get_cim().as_str(), "Jelszó megadása");
    assert!(felulet.get_kezelo_gombok_latszanak());
    jelszoablak_megse(&mut proba)
}

#[test]
fn a_rejtett_csoport_fejlecerol_beallitas_modositas_es_torles_menti_a_lemezt() -> Result<(), String>
{
    let (mut proba, gyoker) = proba_magassag(680)?;
    let _tak = Torles(&gyoker);
    assert!(!proba.kezelo.rejtett_jelszo.borrow().van_jelszo());
    rejtett_csoport_elokeszites(&mut proba);

    // 1. Első beállítás a fejléc helyi menüjéből.
    jelszomenupont_kattintas_rejtett_fejlecrol(&mut proba)?;
    {
        let felulet = proba.app.global::<RejtettJelszoAllapot>();
        assert_eq!(felulet.get_uzemmod().as_str(), "set");
        assert_eq!(felulet.get_cim().as_str(), "Jelszó megadása");
        assert!(felulet.get_uj_latszik());
        assert!(!felulet.get_jelenlegi_latszik());
        felulet.set_uj_jelszo("titok".into());
        felulet.set_ellenorzes("titok".into());
    }
    jelszo_gombra_kattint(&mut proba)?;
    jelszo_ellenorzes_megvarasa(&mut proba)?;
    assert!(!proba.app.global::<RejtettJelszoAllapot>().get_nyitva());
    let elso_lenyomat = Lenyomat::picasa(&Jelszo::uj("titok")).szoveg().to_owned();
    assert_eq!(
        proba.kezelo.rejtett_jelszo.borrow().lenyomat.szoveg(),
        elso_lenyomat
    );
    mentes_megvarasa(&proba);
    let mentett = beallitas_tar::beolvas(&gyoker);
    assert_eq!(
        mentett.rejtett_jelszo_lenyomat.as_deref(),
        Some(elso_lenyomat.as_str()),
        "az első jelszó nem íródott a lemezre"
    );
    assert_eq!(mentett.rejtettek_latszanak.as_deref(), Some("false"));

    // Feloldás a Nézet > Rejtett képek úton, hogy a fejléc ismét látszódjon.
    proba.app.global::<crate::MenuAllapot>().invoke_frissites();
    rejtett_menupont_kattintasa(&mut proba)?;
    {
        let felulet = proba.app.global::<RejtettJelszoAllapot>();
        assert!(felulet.get_nyitva());
        felulet.set_jelszo("titok".into());
    }
    jelszo_gombra_kattint(&mut proba)?;
    jelszo_ellenorzes_megvarasa(&mut proba)?;
    assert!(proba.kezelo.rejtett_jelszo.borrow().feloldva);

    // 2. Feloldott állapotban módosítás a fejléc helyi menüjéből, mentett ellenőrzéssel.
    jelszomenupont_kattintas_rejtett_fejlecrol(&mut proba)?;
    jelszo_csere_gombra_kattint(&mut proba)?;
    modvaltas_megvarasa(&mut proba, "change")?;
    {
        let felulet = proba.app.global::<RejtettJelszoAllapot>();
        assert_eq!(felulet.get_uzemmod().as_str(), "change");
        assert!(!felulet.get_jelenlegi_latszik());
        felulet.set_uj_jelszo("ujtitok".into());
        felulet.set_ellenorzes("ujtitok".into());
    }
    jelszo_gombra_kattint(&mut proba)?;
    jelszo_ellenorzes_megvarasa(&mut proba)?;
    let uj_lenyomat = Lenyomat::picasa(&Jelszo::uj("ujtitok")).szoveg().to_owned();
    assert_eq!(
        proba.kezelo.rejtett_jelszo.borrow().lenyomat.szoveg(),
        uj_lenyomat
    );
    mentes_megvarasa(&proba);
    let mentett_csere = beallitas_tar::beolvas(&gyoker);
    assert_eq!(
        mentett_csere.rejtett_jelszo_lenyomat.as_deref(),
        Some(uj_lenyomat.as_str()),
        "a módosított jelszó nem íródott a lemezre"
    );
    assert_eq!(mentett_csere.rejtettek_latszanak.as_deref(), Some("false"));

    // Újra feloldás az új jelszóval.
    proba.app.global::<crate::MenuAllapot>().invoke_frissites();
    rejtett_menupont_kattintasa(&mut proba)?;
    proba
        .app
        .global::<RejtettJelszoAllapot>()
        .set_jelszo("ujtitok".into());
    jelszo_gombra_kattint(&mut proba)?;
    jelszo_ellenorzes_megvarasa(&mut proba)?;
    assert!(proba.kezelo.rejtett_jelszo.borrow().feloldva);

    // 3. Feloldott állapotban törlés a fejléc helyi menüjéből, mentett ellenőrzéssel.
    jelszomenupont_kattintas_rejtett_fejlecrol(&mut proba)?;
    jelszo_torles_gombra_kattint(&mut proba)?;
    jelszo_ellenorzes_megvarasa(&mut proba)?;
    assert!(!proba.kezelo.rejtett_jelszo.borrow().van_jelszo());
    assert!(!proba.app.global::<RejtettJelszoAllapot>().get_nyitva());
    mentes_megvarasa(&proba);
    let mentett_torles = beallitas_tar::beolvas(&gyoker);
    assert_eq!(
        mentett_torles.rejtett_jelszo_lenyomat, None,
        "a törlés után a tárolt jelszólenyomat a lemezen maradt"
    );
    assert_eq!(mentett_torles.rejtettek_latszanak.as_deref(), Some("false"));
    Ok(())
}

#[test]
fn zart_allapotban_a_fejlec_menubol_rossz_jelszoval_a_modositas_es_torles_elutasitva(
) -> Result<(), String> {
    let (mut proba, gyoker) = proba_magassag(680)?;
    let _tak = Torles(&gyoker);
    let lenyomat = Lenyomat::picasa(&Jelszo::uj("titok"));
    let lenyomat_szoveg = lenyomat.szoveg().to_owned();
    beallitas_tar::kiir(
        &gyoker,
        &[(
            beallitas_tar::KULCS_REJTETT_JELSZO,
            crate::mappalista_nezet::TaroltErtek::Szoveg(lenyomat_szoveg.clone()),
        )],
    )?;
    *proba.kezelo.rejtett_jelszo.borrow_mut() = GyujtemenyAllapot {
        lenyomat,
        feloldva: false,
        ..GyujtemenyAllapot::default()
    };
    rejtett_csoport_elokeszites(&mut proba);

    jelszomenupont_kattintas_rejtett_fejlecrol(&mut proba)?;
    {
        let felulet = proba.app.global::<RejtettJelszoAllapot>();
        assert_eq!(felulet.get_uzemmod().as_str(), "manage");
        assert!(felulet.get_jelenlegi_latszik());
        felulet.set_jelszo("hibas".into());
    }
    jelszo_csere_gombra_kattint(&mut proba)?;
    modvaltas_megvarasa(&mut proba, "change")?;
    {
        let felulet = proba.app.global::<RejtettJelszoAllapot>();
        assert!(felulet.get_nyitva());
        assert_eq!(felulet.get_uzemmod().as_str(), "manage");
        assert_eq!(felulet.get_hiba().as_str(), "Adjon meg érvényes jelszót.");
        felulet.set_jelszo("hibas".into());
    }

    jelszo_torles_gombra_kattint(&mut proba)?;
    jelszo_ellenorzes_megvarasa(&mut proba)?;
    {
        let felulet = proba.app.global::<RejtettJelszoAllapot>();
        assert!(felulet.get_nyitva());
        assert_eq!(felulet.get_uzemmod().as_str(), "manage");
        assert_eq!(felulet.get_hiba().as_str(), "Adjon meg érvényes jelszót.");
    }
    assert_eq!(
        proba.kezelo.rejtett_jelszo.borrow().lenyomat.szoveg(),
        lenyomat_szoveg
    );
    mentes_megvarasa(&proba);
    assert_eq!(
        beallitas_tar::beolvas(&gyoker)
            .rejtett_jelszo_lenyomat
            .as_deref(),
        Some(lenyomat_szoveg.as_str()),
        "hibás jelszóra a lemezen tárolt jelszó nem változhat"
    );
    Ok(())
}

#[test]
fn azonos_nevu_valodi_mappan_mappamenu_nyilik_evfejlecen_semmi() -> Result<(), String> {
    let (mut proba, gyoker) = proba_magassag(680)?;
    let _tak = Torles(&gyoker);
    let mappa_ut = gyoker.join("keptar").join("Rejtett mappák");
    std::fs::create_dir_all(&mappa_ut).map_err(|hiba| hiba.to_string())?;
    let mappa = crate::munkasok::Mappa {
        ut: mappa_ut.clone(),
        nev: "Rejtett mappák".to_owned(),
        fotok: vec![crate::munkasok::Foto {
            ut: mappa_ut.join("kep.jpg"),
            meret: 1,
            mtime_ns: 0,
        }],
    };
    proba
        .kezelo
        .oldalsav_kezelo
        .borrow_mut()
        .alkalmaz_mappak(&proba.app, std::slice::from_ref(&mappa));
    proba.menut_rajzol();

    // Lapos nézetben a valódi "Rejtett mappák" nevű mappán a mappamenü nyílik.
    let lista = proba.kezelo.oldalsav_lista();
    let sor = (0..lista.row_count())
        .find(|&index| {
            lista
                .row_data(index)
                .is_some_and(|elem| elem.fajta == "folder" && elem.nev == "Rejtett mappák")
        })
        .ok_or("hiányzik a Rejtett mappák nevű valódi mappa a listából")?;
    jobb_kattint_sorra(&mut proba, sor);
    let tetelek = nyitott_helyi_menu_azonositok(&proba);
    assert!(
        tetelek.iter().any(|id| id == "folderMenuLocate"),
        "lapos nézetben a valódi mappán mappamenüt vártunk, kaptuk: {tetelek:?}"
    );
    assert!(
        !tetelek.iter().any(|id| id == "collectionMenuPassword"),
        "lapos nézetben a valódi mappa nem kaphat gyűjteménymenüt: {tetelek:?}"
    );

    // Bezárás, majd fanézetben is ugyanaz a valódi mappa kapja a mappamenüt.
    proba.app.global::<crate::MenuAllapot>().invoke_zarj();
    proba
        .app
        .invoke_nezet_menu_valasztva("menuViewTreeView".into());
    proba.kezelo.utem(&proba.app);
    proba.menut_rajzol();
    let lista = proba.kezelo.oldalsav_lista();
    let fa_sor = (0..lista.row_count())
        .find(|&index| {
            lista
                .row_data(index)
                .is_some_and(|elem| elem.fajta == "folder" && elem.nev == "Rejtett mappák")
        })
        .ok_or("hiányzik a Rejtett mappák nevű valódi mappa a fanézetből")?;
    jobb_kattint_sorra(&mut proba, fa_sor);
    let fa_tetelek = nyitott_helyi_menu_azonositok(&proba);
    assert!(
        fa_tetelek.iter().any(|id| id == "folderMenuLocate"),
        "fanézetben a valódi mappán mappamenüt vártunk, kaptuk: {fa_tetelek:?}"
    );
    assert!(
        !fa_tetelek.iter().any(|id| id == "collectionMenuPassword"),
        "fanézetben a valódi mappa nem kaphat gyűjteménymenüt: {fa_tetelek:?}"
    );

    // Egy "Rejtett mappák" nevű évfejlécen egyáltalán nem nyílik helyi menü.
    proba.app.global::<crate::MenuAllapot>().invoke_zarj();
    proba
        .app
        .set_mappak(slint::ModelRc::new(slint::VecModel::from(vec![
            crate::MappaElem {
                nev: "Rejtett mappák".into(),
                fajta: "year".into(),
                ..crate::MappaElem::default()
            },
        ])));
    proba.menut_rajzol();
    jobb_kattint_sorra(&mut proba, 0);
    assert!(
        nyitott_helyi_menu_azonositok(&proba).is_empty(),
        "az azonos nevű évfejléc nem nyithat helyi menüt"
    );
    Ok(())
}

#[test]
fn a_rejtett_csoport_fejlece_hidden_fajta_es_csak_jobb_kattintasra_nyit() -> Result<(), String> {
    let (mut proba, gyoker) = proba_magassag(680)?;
    let _tak = Torles(&gyoker);
    rejtett_csoport_elokeszites(&mut proba);
    proba.menut_rajzol();
    let sor = rejtett_fejlec_sor(&proba)?;

    // Bal kattintás nem nyit menüt és nem jelöli ki a fejlécet.
    let y = proba.app.get_mappafejlec_y() + 33.0 + 22.0 * sor as f32;
    proba.kattint(60.0, y, &[]);
    assert!(nyitott_helyi_menu_azonositok(&proba).is_empty());
    assert_ne!(proba.app.get_aktiv_mappa(), sor as i32);

    // Jobb kattintás megnyitja a gyűjteménymenüt: átnevezés/eltávolítás szürke, jelszó aktív.
    jobb_kattint_sorra(&mut proba, sor);
    let allapot = proba.app.global::<crate::MenuAllapot>();
    let panel = usize::try_from(proba.app.global::<crate::HelyiMenuAllapot>().get_panel())
        .map_err(|_| "hiányzik a nyitott gyűjteménymenü panelje".to_owned())?;
    let adat = allapot
        .get_panelek()
        .row_data(panel)
        .ok_or("hiányzik a gyűjteménymenü paneladata")?;
    let tetelek: Vec<_> = adat.tetelek.iter().collect();
    assert_eq!(tetelek.len(), 3);
    assert_eq!(tetelek[0].azonosito.as_str(), "collectionMenuRename");
    assert!(tetelek[0].tiltott, "az átnevezésnek szürkének kell lennie");
    assert_eq!(tetelek[1].azonosito.as_str(), "collectionMenuRemove");
    assert!(
        tetelek[1].tiltott,
        "az eltávolításnak szürkének kell lennie"
    );
    assert_eq!(tetelek[2].azonosito.as_str(), "collectionMenuPassword");
    assert!(
        !tetelek[2].tiltott,
        "a jelszókezelőnek aktívnak kell lennie"
    );
    Ok(())
}
