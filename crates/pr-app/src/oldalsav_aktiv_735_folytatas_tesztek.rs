//! A #735 folytató próbái: kiürült majd törölt/átnevezett mappa mindkét valódi figyelőúton,
//! figyelt mappa eltávolítása utáni első mappa, induláskori képkattintás és szűrőgombok.

use super::tesztek_735::{gyorstar, kepes_mappa, varakozo_gorgetes, Inditas};
use super::*;
use crate::felulet::Kezelo;
use crate::felulet_generalt::KeresoAllapot;
use crate::mappakezelo_felulet::Valtozas;
use crate::munkasok::picasa::KizartMappak;
use crate::ures_allapot::tesztek::probaablak;
use crate::AppWindow;
use std::time::{Duration, Instant};

pub(super) fn varj_ig(
    k: &mut Kezelo,
    app: &AppWindow,
    uzenet: &str,
    feltetel: impl Fn(&Kezelo) -> bool,
) -> Result<(), String> {
    let hatarido = Instant::now() + Duration::from_secs(12);
    loop {
        k.utem(app);
        if feltetel(k) {
            return Ok(());
        }
        if Instant::now() >= hatarido {
            return Err(format!("időtúllépés: {uzenet}"));
        }
        std::thread::sleep(Duration::from_millis(40));
    }
}

pub(super) fn valassz_ut(k: &mut Kezelo, app: &AppWindow, ut: &Path) -> Result<(), String> {
    let index = k
        .allapot
        .borrow()
        .mappa_index_ut(&ut.to_string_lossy())
        .ok_or_else(|| format!("hiányzik a mappa a rácsból: {}", ut.display()))?;
    k.valassz_mappat(app, index);
    k.utem(app);
    Ok(())
}

pub(super) fn aktiv_szoveg(k: &Kezelo) -> Option<String> {
    k.oldalsav_kezelo
        .borrow()
        .modell
        .aktiv_ut()
        .map(str::to_owned)
}

#[test]
fn a_kiurult_majd_torolt_es_atnevezett_mappa_elenged_ujratoltesnel_735() -> Result<(), String> {
    let mut p = Inditas::uj("kiurult-torolt-ujratoltes", None)?;
    let [a, b, b2, c2] = ["A", "B", "B2", "C2"].map(|nev| p.gyok.join(nev));
    for ut in [&a, &b, &b2] {
        std::fs::create_dir_all(ut).map_err(|h| h.to_string())?;
    }
    let (ma, mb, mb2) = (kepes_mappa(&a, 1), kepes_mappa(&b, 1), kepes_mappa(&b2, 1));
    p.nezet(&[ma.clone(), mb.clone(), mb2.clone()]);
    p.indulo_erkezik(vec![ma.clone(), mb, mb2.clone()]);
    p.vegig();

    valassz_ut(&mut p.k, &p.app, &b)?;
    p.ujratoltes(vec![ma.clone(), mb2.clone()])?;
    assert_eq!(
        p.aktiv(),
        Some(b.to_string_lossy().into_owned()),
        "a kiürült, meglevő mappa kijelölt marad"
    );
    std::fs::remove_dir_all(&b).map_err(|h| h.to_string())?;
    p.ujratoltes(vec![ma.clone(), mb2])?;
    assert_eq!(p.aktiv(), None, "a kiürült majd törölt mappa elenged");

    valassz_ut(&mut p.k, &p.app, &b2)?;
    p.ujratoltes(vec![ma.clone()])?;
    assert_eq!(p.aktiv(), Some(b2.to_string_lossy().into_owned()));
    std::fs::rename(&b2, &c2).map_err(|h| h.to_string())?;
    p.ujratoltes(vec![ma])?;
    assert_eq!(p.aktiv(), None, "a kiürült majd átnevezett mappa elenged");
    Ok(())
}

fn valodi_mappafigyelo_proba(csak_gyoker: bool) -> Result<(), String> {
    let nev = if csak_gyoker {
        "figyelo-csak-gyoker"
    } else {
        "figyelo-gyorstar"
    };
    let gyok = gyorstar(nev)?;
    let (keptar, tar) = (gyok.join("keptar"), gyok.join("gyorstar"));
    let [a, b, b2, c2, d, e] = ["A", "B", "B2", "C2", "D", "E"].map(|m| keptar.join(m));
    for ut in [&a, &b, &b2, &d] {
        std::fs::create_dir_all(ut).map_err(|h| h.to_string())?;
        std::fs::write(ut.join("kep.jpg"), b"tesztkep").map_err(|h| h.to_string())?;
    }
    std::fs::create_dir_all(&tar).map_err(|h| h.to_string())?;

    let (_ablak, app) = probaablak()?;
    let mut k = Kezelo::teszt_uj_indulo_nelkul(&app, keptar.clone(), tar.clone());
    k.olvasd_be(&tar, std::slice::from_ref(&keptar), csak_gyoker);
    varj_ig(&mut k, &app, "induló beolvasás", |k| {
        k.kesz_az_indulas() && k.mappak_szama() == 4
    })?;
    k.utem(&app);

    // 1. Kiürül -> marad, majd törlődik -> elenged
    valassz_ut(&mut k, &app, &b)?;
    std::fs::remove_file(b.join("kep.jpg")).map_err(|h| h.to_string())?;
    varj_ig(&mut k, &app, "B kiürülése a figyelőben", |k| {
        k.allapot
            .borrow()
            .mappa_index_ut(&b.to_string_lossy())
            .is_none()
    })?;
    assert_eq!(
        aktiv_szoveg(&k),
        Some(b.to_string_lossy().into_owned()),
        "csak_gyoker={csak_gyoker}: kiürült B maradjon kijelölve"
    );
    std::fs::remove_dir_all(&b).map_err(|h| h.to_string())?;
    varj_ig(&mut k, &app, "kiürült B törlése a figyelőben", |k| {
        aktiv_szoveg(k).is_none()
    })?;

    // 2. Kiürül -> marad, majd átneveződik -> elenged (nem ragad a nem létező B2-n)
    valassz_ut(&mut k, &app, &b2)?;
    std::fs::remove_file(b2.join("kep.jpg")).map_err(|h| h.to_string())?;
    varj_ig(&mut k, &app, "B2 kiürülése a figyelőben", |k| {
        k.allapot
            .borrow()
            .mappa_index_ut(&b2.to_string_lossy())
            .is_none()
    })?;
    assert_eq!(aktiv_szoveg(&k), Some(b2.to_string_lossy().into_owned()));
    std::fs::rename(&b2, &c2).map_err(|h| h.to_string())?;
    varj_ig(
        &mut k,
        &app,
        "kiürült B2 átnevezése a figyelőben",
        |k| aktiv_szoveg(k).is_none(),
    )?;

    // 3. Képes mappa átnevezése -> az új útra áll
    valassz_ut(&mut k, &app, &d)?;
    std::fs::rename(&d, &e).map_err(|h| h.to_string())?;
    let e_ut = e.to_string_lossy().into_owned();
    varj_ig(&mut k, &app, "D átnevezése E-re a figyelőben", |k| {
        aktiv_szoveg(k).as_deref() == Some(e_ut.as_str())
    })?;

    let _ = std::fs::remove_dir_all(&gyok);
    Ok(())
}

#[test]
fn valodi_mappafigyelo_csak_gyoker_735() -> Result<(), String> {
    valodi_mappafigyelo_proba(true)
}

#[test]
fn valodi_mappafigyelo_gyorstarral_735() -> Result<(), String> {
    valodi_mappafigyelo_proba(false)
}

/// A Mappakezelő mentése: a figyelt gyökerek és a kizárt mappák.
pub(super) fn mappakezelo(
    p: &mut Inditas,
    figyelt: &[&Path],
    kizart: &[&Path],
) -> Result<(), String> {
    let szoveg = |utak: &[&Path]| -> Vec<String> {
        utak.iter()
            .map(|ut| ut.to_string_lossy().into_owned())
            .collect()
    };
    let valtozas = Valtozas::Beallitasok(szoveg(figyelt), szoveg(kizart), szoveg(figyelt));
    p.k.mappakezelo_valtozas(&p.app, valtozas);
    // háttérfrissítés csak kizárás mellett indul
    if !kizart.is_empty() {
        crate::munkasok::picasa::kizaras_szalak::bevar()?;
    }
    p.utem();
    Ok(())
}

/// Az A, B és C mappa egy-egy képpel, beolvasva.
pub(super) fn harom_mappa(nev: &str) -> Result<(Inditas, [PathBuf; 3]), String> {
    let mut p = Inditas::uj(nev, None)?;
    p.ablak.set_size(slint::PhysicalSize::new(1000, 900));
    let utak = ["A", "B", "C"].map(|nev| p.gyok.join(nev));
    let mappak: Vec<_> = utak.iter().map(|ut| kepes_mappa(ut, 1)).collect();
    p.nezet(&mappak);
    p.indulo_erkezik(mappak);
    p.vegig();
    Ok((p, utak))
}

pub(super) fn mint_aktiv(ut: &Path) -> Option<String> {
    Some(ut.to_string_lossy().into_owned())
}

#[test]
fn gyoker_eltavolitasa_utan_a_mentett_mappa_all_vissza_735() -> Result<(), String> {
    let (mut p, [a, b, c]) = harom_mappa("eltavolit-mentett")?;
    mappakezelo(&mut p, &[&a, &b, &c], &[])?;
    valassz_ut(&mut p.k, &p.app, &b)?;
    p.kep_kattintas(2)?;
    assert_eq!(p.aktiv(), mint_aktiv(&c), "a rácsbeli kattintás fókuszál");
    assert_eq!(p.mentett()?, mint_aktiv(&b), "a fókusz nem ment");

    mappakezelo(&mut p, &[&a, &b], &[&c])?;
    assert_eq!(p.aktiv(), mint_aktiv(&b), "a mentett mappa, nem az első");
    assert_eq!(p.mentett()?, mint_aktiv(&b));
    Ok(())
}

#[test]
fn a_mentett_mappat_vivo_gyoker_utan_az_elso_maradek_mappa_jon_735() -> Result<(), String> {
    let (mut p, [a, b, c]) = harom_mappa("eltavolit-elso")?;
    mappakezelo(&mut p, &[&a, &b, &c], &[])?;
    valassz_ut(&mut p.k, &p.app, &a)?;

    // kizárás nélkül kerül ki: a kivett gyökér mappája akkor sem jöhet, ha a névsorban első
    mappakezelo(&mut p, &[&b, &c], &[])?;
    assert_eq!(p.aktiv(), mint_aktiv(&b));
    assert_eq!(p.mentett()?, mint_aktiv(&b));
    Ok(())
}

#[test]
fn almappa_kizarasa_nem_valt_mappat_735() -> Result<(), String> {
    let (mut p, [_, b, c]) = harom_mappa("almappa-kizaras")?;
    let gyok = p.gyok.clone();
    mappakezelo(&mut p, &[&gyok], &[])?;
    valassz_ut(&mut p.k, &p.app, &b)?;

    mappakezelo(&mut p, &[&gyok], &[&b])?;
    let b_sora = p.k.allapot.borrow().mappa_index_ut(&b.to_string_lossy());
    assert_eq!(b_sora, None, "a kizárt mappa kikerül a rácsból");
    assert_eq!(p.aktiv(), mint_aktiv(&b), "a kizárás nem vált mappát");
    assert_eq!(p.mentett()?, mint_aktiv(&b));

    // a linken át kizárt mappa a háttérszál eredményével jön, ez sem vált mappát
    valassz_ut(&mut p.k, &p.app, &c)?;
    let [gyok_szoveg, b_szoveg] = [&gyok, &b].map(|ut| ut.to_string_lossy().into_owned());
    p.k.kizaras_erkezett(
        &p.app,
        KizartMappak {
            kizart: vec![b_szoveg],
            befoglalo: vec![gyok_szoveg],
            mappak: HashSet::from([c.clone()]),
        },
    );
    let c_sora = p.k.allapot.borrow().mappa_index_ut(&c.to_string_lossy());
    assert_eq!(c_sora, None, "a linken kizárt mappa kikerül a rácsból");
    assert_eq!(p.aktiv(), mint_aktiv(&c));

    // elrejtés (PicasaPy `toggleFolderHidden`): elenged, másikat nem választ
    p.k.oldalsav_kezelo
        .borrow_mut()
        .rejtett_mappak_beallit(&p.app, HashSet::from([c]));
    assert_eq!(p.aktiv(), None);
    Ok(())
}

#[test]
fn indulaskor_kepre_kattintas_utan_a_racs_nem_ugrik_a_fejlecre_735() -> Result<(), String> {
    let mut p = varakozo_gorgetes("kep-katt-indulas")?;
    let elotte = p.app.get_gorgetes();
    assert!(elotte > p.fejlec_fent("t/B")?);
    p.kep_kattintas(255)?;
    assert!(
        !p.var_e(),
        "a képkattintás után nem várhat fejléchez görgetésre"
    );
    assert_eq!(p.app.get_gorgetes(), elotte);
    p.adag(vec![kepes_mappa("t/C", 1), kepes_mappa("t/D", 300)]);
    assert_eq!(
        p.app.get_gorgetes(),
        elotte,
        "a képkattintás után a később érkező tartalom sem ránthatja a fejlécre a rácsot"
    );
    Ok(())
}

#[test]
fn nem_elso_mentett_mappa_nezetadattal_visszaall_735() -> Result<(), String> {
    let mut p = Inditas::uj("nem-elso-nezet", Some("t/C"))?;
    let mappak = vec![
        kepes_mappa("t/A", 255),
        kepes_mappa("t/B", 100),
        kepes_mappa("t/C", 255),
    ];
    p.nezet(&mappak);
    p.indulo_erkezik(mappak);
    p.vegig();
    assert_eq!(p.aktiv().as_deref(), Some("t/C"));
    assert_eq!(p.mentett()?.as_deref(), Some("t/C"));
    assert_eq!(p.app.get_gorgetes(), p.fejlec_fent("t/C")?);
    Ok(())
}

#[test]
fn nem_elso_mentett_mappa_nezetadat_nelkul_visszaall_735() -> Result<(), String> {
    let mut p = Inditas::uj("nem-elso-indulo", Some("t/B"))?;
    p.indulo_erkezik(vec![
        kepes_mappa("t/C", 1),
        kepes_mappa("t/A", 1),
        kepes_mappa("t/B", 1),
    ]);
    p.vegig();
    assert_eq!(p.aktiv().as_deref(), Some("t/B"));
    assert_eq!(p.mentett()?.as_deref(), Some("t/B"));
    Ok(())
}

#[test]
fn a_racskattintas_az_arc_video_es_masodpeldany_szuro_mellett_sem_valt_mappat_735(
) -> Result<(), String> {
    let mut p = Inditas::uj("szuro-arc-video-dupe", Some("t/A"))?;
    p.ablak.set_size(slint::PhysicalSize::new(1000, 900));
    let mappak = vec![kepes_mappa("t/A", 1), kepes_mappa("t/B", 3)];
    p.nezet(&mappak);
    p.indulo_erkezik(mappak);
    p.vegig();
    assert_eq!(p.aktiv().as_deref(), Some("t/A"));

    p.app.global::<KeresoAllapot>().set_arc_aktiv(true);
    p.kep_kattintas(1)?;
    assert_eq!(
        p.aktiv().as_deref(),
        Some("t/A"),
        "arcszűrő mellett nem vált"
    );
    p.app.global::<KeresoAllapot>().set_arc_aktiv(false);

    p.app.global::<KeresoAllapot>().set_video_aktiv(true);
    p.kep_kattintas(2)?;
    assert_eq!(
        p.aktiv().as_deref(),
        Some("t/A"),
        "videószűrő mellett nem vált"
    );
    p.app.global::<KeresoAllapot>().set_video_aktiv(false);

    p.app.global::<KeresoAllapot>().set_dupe_aktiv(true);
    p.kep_kattintas(1)?;
    assert_eq!(
        p.aktiv().as_deref(),
        Some("t/A"),
        "másodpéldány-szűrő mellett nem vált"
    );
    p.app.global::<KeresoAllapot>().set_dupe_aktiv(false);

    p.app.global::<KeresoAllapot>().set_csillag_aktiv(true);
    p.kep_kattintas(2)?;
    assert_eq!(
        p.aktiv().as_deref(),
        Some("t/A"),
        "csillagszűrő mellett nem vált"
    );
    p.app.global::<KeresoAllapot>().set_csillag_aktiv(false);

    p.app.global::<KeresoAllapot>().set_szoveg("kep".into());
    p.kep_kattintas(1)?;
    assert_eq!(
        p.aktiv().as_deref(),
        Some("t/A"),
        "keresés mellett nem vált"
    );
    p.app.global::<KeresoAllapot>().set_szoveg("".into());

    p.kep_kattintas(3)?;
    assert_eq!(p.aktiv().as_deref(), Some("t/B"));
    assert_eq!(p.mentett()?.as_deref(), Some("t/A"));
    Ok(())
}
