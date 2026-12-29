//! A #735 záró próbái: görgetés az oldalsávban és a rácsban eltávolítás után, visszatérés
//! album- és keresésnézetből, üres kijelölés visszaállítása OK után, figyelő második köre,
//! leválasztott meghajtó és elavult AktivMappaEltunt üzenet.

use super::tesztek_735::{gyorstar, kepes_mappa, Inditas};
use super::tesztek_735_folytatas::{
    aktiv_szoveg, harom_mappa, mappakezelo, mint_aktiv, valassz_ut, varj_ig,
};
use super::*;
use crate::felulet::mappalista_felulet_tesztek::rajz;
use crate::felulet::Kezelo;
use crate::felulet_generalt::KeresoAllapot;
use crate::mappakezelo_felulet::Valtozas;
use crate::munkasok::{Eredmeny, Mappa};
use crate::ures_allapot::tesztek::probaablak;
use crate::ures_allapot::OlvasasJelzo;
use slint::{Model, PhysicalSize};
use std::sync::{mpsc, Arc};
use std::time::Duration;

fn oldalsav_sor_lathato(app: &AppWindow, ut: &Path) -> Result<bool, String> {
    let lista = app.get_mappak();
    let ut_szoveg = ut.to_string_lossy();
    let index = (0..lista.row_count())
        .find(|&i| {
            lista
                .row_data(i)
                .is_some_and(|sor| sor.ut == ut_szoveg.as_ref())
        })
        .ok_or_else(|| format!("hiányzik a mappa az oldalsávból: {}", ut.display()))?;
    let teteje = index as f32 * OLDALSAV_SOR;
    let alja = teteje + OLDALSAV_SOR;
    let latszo_teteje = -app.get_oldalsav_gorgetes();
    let latszo_alja = latszo_teteje + app.get_oldalsav_magassag();
    Ok(teteje >= latszo_teteje - 0.5 && alja <= latszo_alja + 0.5)
}

#[test]
fn figyelt_eltavolitasa_utan_a_racs_es_az_oldalsav_gorget_735() -> Result<(), String> {
    let mut p = Inditas::uj("gorgetes-eltavolit", None)?;
    p.ablak.set_size(PhysicalSize::new(1000, 500));
    p.k.oldalsav_kezelo
        .borrow_mut()
        .modell
        .valaszt_menu("menuViewSortByName")
        .ok_or("név szerinti rendezés nem választható")?;
    let utak: Vec<PathBuf> = (0..25).map(|i| p.gyok.join(format!("M{i:02}"))).collect();
    let mappak: Vec<Mappa> = utak.iter().map(|ut| kepes_mappa(ut, 10)).collect();
    p.nezet(&mappak);
    p.indulo_erkezik(mappak);
    p.vegig();
    let _ = rajz(&p.ablak);
    assert!(p.app.get_oldalsav_magassag() > 0.0);
    assert!(p.app.get_racs_magassag() > 0.0);

    let minden_ref: Vec<&Path> = utak.iter().map(PathBuf::as_path).collect();
    mappakezelo(&mut p, &minden_ref, &[])?;

    // Mentett mappa a lista végén: M20, majd visszagörgetünk a tetejére és fókusz M00-ra
    let cel = &utak[20];
    valassz_ut(&mut p.k, &p.app, cel)?;
    p.app.set_gorgetes(0.0);
    p.app.set_oldalsav_gorgetes(0.0);
    p.kep_kattintas(0)?;
    assert_eq!(p.aktiv(), mint_aktiv(&utak[0]));

    // M00 eltávolítása kizárással: a háttérszál kivétele után is M20 tetején kell állnia
    let marado: Vec<&Path> = utak[1..].iter().map(PathBuf::as_path).collect();
    mappakezelo(&mut p, &marado, &[&utak[0]])?;

    assert_eq!(p.aktiv(), mint_aktiv(cel));
    let vart_racs = p
        .fejlec_fent(&cel.to_string_lossy())?
        .max(p.app.get_racs_magassag() - p.k.allapot.borrow().teljes_magassag());
    assert!(vart_racs < 0.0, "a rács görgethető");
    assert_eq!(
        p.app.get_gorgetes(),
        vart_racs,
        "a rácsnak a visszaállított mappa fejlécéhez kell görgetnie"
    );
    let _ = rajz(&p.ablak);
    p.utem();
    let _ = rajz(&p.ablak);
    assert!(
        p.app.get_oldalsav_gorgetes() < 0.0,
        "az oldalsávnak is görgetnie kell: magasság {}, aktív mappa {}, görgetés {}",
        p.app.get_oldalsav_magassag(),
        p.app.get_aktiv_mappa(),
        p.app.get_oldalsav_gorgetes()
    );
    assert!(
        oldalsav_sor_lathato(&p.app, cel)?,
        "a visszaállított mappa sora látható legyen az oldalsávban"
    );
    Ok(())
}

/// Nagy ugrás az utolsó sorra olyan hasábmagassággal, amely nem a sormagasság többszöröse.
#[test]
fn az_utolso_mappasorra_ugrava_a_hasab_nem_gordul_tul_967() -> Result<(), String> {
    let mut p = Inditas::uj("gorgetes-utolso", None)?;
    p.ablak.set_size(PhysicalSize::new(1000, 507));
    let utak: Vec<PathBuf> = (0..40).map(|i| p.gyok.join(format!("M{i:02}"))).collect();
    let mappak: Vec<Mappa> = utak.iter().map(|ut| kepes_mappa(ut, 1)).collect();
    p.nezet(&mappak);
    p.indulo_erkezik(mappak);
    p.vegig();
    let _ = rajz(&p.ablak);
    let sorok = p.app.get_mappak().row_count();
    let magassag = p.app.get_oldalsav_magassag();
    assert!(magassag % OLDALSAV_SOR > 1.0, "magasság: {magassag}");
    // A hasáb alja már felépült: az ugrás előtt a lista a végén járt (#1112 előtt induláskor
    // itt állt, mert az aktív mappa az utolsó sor volt).
    p.app
        .set_oldalsav_gorgetes(magassag - sorok as f32 * OLDALSAV_SOR);
    let _ = rajz(&p.ablak);
    p.app.set_oldalsav_gorgetes(0.0);
    p.app
        .set_aktiv_mappa(i32::try_from(sorok - 1).map_err(|hiba| hiba.to_string())?);
    aktiv_sorhoz_gorget(&p.app);
    let legalul = sorok as f32 * OLDALSAV_SOR - magassag;
    assert!(
        (-p.app.get_oldalsav_gorgetes() - legalul).abs() <= 0.5,
        "görgetés {}, a lista vége {legalul}",
        p.app.get_oldalsav_gorgetes()
    );
    let _ = rajz(&p.ablak);
    let _ = rajz(&p.ablak);
    let latszo_alja = magassag - p.app.get_oldalsav_gorgetes();
    let vege = sorok as f32 * OLDALSAV_SOR;
    assert!(
        (latszo_alja - vege).abs() <= 0.5,
        "az utolsó sor alja {vege}, a látszó rész alja {latszo_alja}"
    );
    Ok(())
}

#[test]
fn albumnezetbol_mappanezetbe_vissza_735() -> Result<(), String> {
    let (mut p, [a, b, c]) = harom_mappa("albumbol-vissza")?;
    p.ablak.set_size(PhysicalSize::new(1000, 500));
    let _ = rajz(&p.ablak);
    let mappak = vec![
        kepes_mappa(&a, 20),
        kepes_mappa(&b, 20),
        kepes_mappa(&c, 20),
    ];
    p.nezet(&mappak);
    p.ujratoltes(mappak)?;
    mappakezelo(&mut p, &[&a, &b, &c], &[])?;
    valassz_ut(&mut p.k, &p.app, &b)?;
    p.app.set_gorgetes(p.fejlec_fent(&c.to_string_lossy())?);
    p.kep_kattintas(40)?; // fókusz C-re, mentett marad B
    assert_eq!(p.aktiv(), mint_aktiv(&c));

    p.k.oldalsav_kezelo.borrow_mut().albumok.albumlista = crate::albumlista::osszeallit(&[], 0);
    {
        let mut ok = p.k.oldalsav_kezelo.borrow_mut();
        let mut allapot = p.k.allapot.borrow_mut();
        ok.albumok.album_valasztas(
            &p.app,
            &mut allapot,
            &mut p.k.kijeloles,
            &p.k.modell,
            "]star",
        );
    }
    assert!(p.k.oldalsav_kezelo.borrow().albumok.aktiv_e());
    assert!(!p.app.get_aktiv_album().is_empty());

    // Eltávolítjuk C-t, ami alá az aktív mappa esett
    mappakezelo(&mut p, &[&a, &b], &[&c])?;
    assert!(
        !p.k.oldalsav_kezelo.borrow().albumok.aktiv_e(),
        "album-nézetből vissza kell térni mappanézetbe"
    );
    assert!(p.app.get_aktiv_album().is_empty());
    assert_eq!(p.aktiv(), mint_aktiv(&b));
    assert_eq!(p.k.allapot.borrow().fotok.len(), 40);
    let vart_b = p
        .fejlec_fent(&b.to_string_lossy())?
        .max(p.app.get_racs_magassag() - p.k.allapot.borrow().teljes_magassag());
    assert!(vart_b < 0.0);
    assert_eq!(p.app.get_gorgetes(), vart_b);
    Ok(())
}

#[test]
fn keresesnezetbol_mappanezetbe_szuro_nelkul_vissza_735() -> Result<(), String> {
    let (mut p, [a, b, c]) = harom_mappa("keresesbol-vissza")?;
    p.ablak.set_size(PhysicalSize::new(1000, 500));
    let _ = rajz(&p.ablak);
    let gyorstar_ut = p.beallitas.clone();
    p.k.inditsd_a_keresot(&p.app, &gyorstar_ut);
    let mappak = vec![
        kepes_mappa(&a, 20),
        kepes_mappa(&b, 20),
        kepes_mappa(&c, 20),
    ];
    p.nezet(&mappak);
    p.ujratoltes(mappak)?;
    mappakezelo(&mut p, &[&a, &b, &c], &[])?;
    valassz_ut(&mut p.k, &p.app, &b)?;
    p.app.set_gorgetes(p.fejlec_fent(&c.to_string_lossy())?);
    p.kep_kattintas(40)?; // fókusz C-re, mentett marad B
    assert_eq!(p.aktiv(), mint_aktiv(&c));
    p.app.set_gorgetes(0.0);

    p.k.keress(&p.app, "0000");
    p.app.global::<KeresoAllapot>().invoke_gomb_nyomva(0); // Csillag szűrő is be
    p.k.varj_keresesre(&p.app, Duration::from_secs(10))?;
    assert!(!p.app.global::<KeresoAllapot>().get_szoveg().is_empty());
    assert!(p.app.global::<KeresoAllapot>().get_csillag_aktiv());
    assert!(p.k.allapot.borrow().szurt());

    mappakezelo(&mut p, &[&a, &b], &[&c])?;
    p.utem();
    assert!(
        !p.app.global::<KeresoAllapot>().get_szoveg().is_empty()
            && p.app.global::<KeresoAllapot>().get_mezo_elhagyva(),
        "a mező szövege megmarad, de már nem szűr (PicasaPy `selectFolder`)"
    );
    assert!(
        !p.app.global::<KeresoAllapot>().get_csillag_aktiv(),
        "a csillag szűrőgombnak ki kell kapcsolnia"
    );
    assert!(!p.k.allapot.borrow().szurt(), "a rács ne maradjon szűrve");
    assert_eq!(p.aktiv(), mint_aktiv(&b));
    let vart_b = p
        .fejlec_fent(&b.to_string_lossy())?
        .max(p.app.get_racs_magassag() - p.k.allapot.borrow().teljes_magassag());
    assert!(vart_b < 0.0);
    assert_eq!(p.app.get_gorgetes(), vart_b);
    Ok(())
}

#[test]
fn ures_kijelolesnel_a_mappakezelo_ok_utan_visszaall_a_mentett_mappa_735() -> Result<(), String> {
    let (mut p, [a, b, c]) = harom_mappa("ures-ok-utan")?;
    p.ablak.set_size(PhysicalSize::new(1000, 500));
    let gyorstar_ut = p.beallitas.clone();
    p.k.inditsd_a_keresot(&p.app, &gyorstar_ut);
    let _ = rajz(&p.ablak);
    let mappak = vec![
        kepes_mappa(&a, 20),
        kepes_mappa(&b, 20),
        kepes_mappa(&c, 20),
    ];
    p.nezet(&mappak);
    p.ujratoltes(mappak)?;
    // a közös szülő a figyelt gyökér: magában figyelt, eltűnt mappa képei megmaradnak (#942)
    let szulo = a.parent().ok_or("nincs szülőmappa")?.to_path_buf();
    mappakezelo(&mut p, &[&szulo], &[])?;

    // Mentett: B, majd C-re fókuszálunk és C törlődik -> üres kijelölés
    for ut in [&a, &b, &c] {
        std::fs::create_dir_all(ut).map_err(|h| h.to_string())?;
    }
    valassz_ut(&mut p.k, &p.app, &b)?;
    p.app.set_gorgetes(p.fejlec_fent(&c.to_string_lossy())?);
    p.kep_kattintas(40)?;
    assert_eq!(p.aktiv(), mint_aktiv(&c));
    std::fs::remove_dir_all(&c).map_err(|h| h.to_string())?;
    p.ujratoltes(vec![kepes_mappa(&a, 20), kepes_mappa(&b, 20)])?;
    assert_eq!(p.aktiv(), None, "törlés után üres a kijelölés");
    p.app.set_gorgetes(0.0);

    // A Mappakezelő puszta megnyitása, a betöltés, még nem állít vissza üres kijelölésnél
    let egy = [a.as_path(), b.as_path()].map(|ut| ut.to_string_lossy().into_owned());
    p.k.mappakezelo_valtozas(
        &p.app,
        Valtozas::Betoltve(egy.to_vec(), Vec::new(), egy.to_vec()),
    );
    assert_eq!(p.aktiv(), None, "megnyitáskor marad üres a kijelölés");

    // Szűrt nézetben az OK sem vált mappát (PicasaPy `_reload`)
    p.app.global::<KeresoAllapot>().invoke_gomb_nyomva(0);
    assert!(p.app.global::<KeresoAllapot>().get_csillag_aktiv());
    mappakezelo(&mut p, &[&a, &b], &[])?;
    assert_eq!(p.aktiv(), None, "szűrt nézetben marad üres a kijelölés");
    p.app.global::<KeresoAllapot>().invoke_gomb_nyomva(0);

    // Mappakezelő OK után üres kijelölésnél is visszaáll B, és odagörget
    mappakezelo(&mut p, &[&a, &b], &[])?;
    assert_eq!(
        p.aktiv(),
        mint_aktiv(&b),
        "üres kijelölésnél a mentett B álljon vissza OK után"
    );
    assert_eq!(p.app.get_gorgetes(), p.fejlec_fent(&b.to_string_lossy())?);

    // a visszaállás lezárult: egy későbbi, független frissítés nem viszi vissza a rácsot (#735)
    p.app.set_gorgetes(0.0);
    p.ujratoltes(vec![kepes_mappa(&a, 21), kepes_mappa(&b, 20)])?;
    assert_eq!(p.app.get_gorgetes(), 0.0, "a rács nem ugorhat el magától");
    Ok(())
}

#[test]
fn a_kiurult_meglevo_mappa_a_figyelo_masodik_kore_utan_is_kijelolt_marad_735() -> Result<(), String>
{
    let gyok = gyorstar("masodik-kor")?;
    let (keptar, tar) = (gyok.join("keptar"), gyok.join("gyorstar"));
    let (a, b) = (keptar.join("A"), keptar.join("B"));
    for ut in [&a, &b] {
        std::fs::create_dir_all(ut).map_err(|h| h.to_string())?;
        std::fs::write(ut.join("kep.jpg"), b"tesztkep").map_err(|h| h.to_string())?;
    }
    std::fs::create_dir_all(&tar).map_err(|h| h.to_string())?;

    let (_ablak, app) = probaablak()?;
    let mut k = Kezelo::teszt_uj_indulo_nelkul(&app, keptar.clone(), tar.clone());
    k.olvasd_be(&tar, std::slice::from_ref(&keptar), true);
    varj_ig(&mut k, &app, "induló beolvasás", |k| {
        k.kesz_az_indulas() && k.mappak_szama() == 2
    })?;
    k.utem(&app);

    valassz_ut(&mut k, &app, &b)?;
    std::fs::remove_file(b.join("kep.jpg")).map_err(|h| h.to_string())?;
    varj_ig(&mut k, &app, "B kiürülése az első körben", |k| {
        k.allapot
            .borrow()
            .mappa_index_ut(&b.to_string_lossy())
            .is_none()
    })?;
    assert_eq!(aktiv_szoveg(&k), mint_aktiv(&b));

    // A figyelő 1 mp-enként fut: várjunk 2,3 mp-et (több második kör), hogy B továbbra is maradjon
    let veg = std::time::Instant::now() + Duration::from_millis(2300);
    while std::time::Instant::now() < veg {
        k.utem(&app);
        std::thread::sleep(Duration::from_millis(40));
    }
    assert_eq!(
        aktiv_szoveg(&k),
        mint_aktiv(&b),
        "a kiürült, meglévő mappa a figyelő második köre után is kijelölt marad"
    );

    // Közvetlen egységpróba is a második körre: korábban nem aktív mappánál is tartja, ha a mappa létezik
    let (ki, be) = mpsc::channel();
    let jelzo = Arc::new(OlvasasJelzo::default());
    jelzo.aktiv_mappa_beallit(Some(b.clone()));
    let elozo = vec![kepes_mappa(&a, 1)];
    assert!(crate::munkasok::picasa::ures_aktiv_ellenorzese(&jelzo, false, &elozo, &ki).is_some());
    assert!(
        be.try_recv().is_err(),
        "meglévő üres mappánál a második kör sem küldhet AktivMappaEltunt-et"
    );

    let _ = std::fs::remove_dir_all(&gyok);
    Ok(())
}

#[cfg(unix)]
#[test]
fn levalasztott_meghajton_a_kiurult_aktiv_mappa_kijelolt_marad_735() -> Result<(), String> {
    use std::os::unix::fs::symlink;

    let gyok = gyorstar("levalasztott")?;
    let (a, hurok_1, hurok_2) = (gyok.join("A"), gyok.join("meghajto"), gyok.join("hurok"));
    std::fs::create_dir_all(&a).map_err(|h| h.to_string())?;
    symlink(&hurok_2, &hurok_1).map_err(|h| h.to_string())?;
    symlink(&hurok_1, &hurok_2).map_err(|h| h.to_string())?;
    assert!(!hurok_1.is_dir());
    assert!(
        pr_scan::levalasztottnak_latszik(&hurok_1),
        "az önmagára mutató hivatkozás leválasztottnak látszik"
    );

    // 1. az aktív mappa ellenőrzése nem jelez eltűnést
    let (ki, be) = mpsc::channel();
    let jelzo = Arc::new(OlvasasJelzo::default());
    jelzo.aktiv_mappa_beallit(Some(hurok_1.clone()));
    let elozo = vec![kepes_mappa(&a, 1)];
    assert!(crate::munkasok::picasa::ures_aktiv_ellenorzese(&jelzo, false, &elozo, &ki).is_some());
    assert!(
        be.try_recv().is_err(),
        "leválasztott meghajtón nem küldhet AktivMappaEltunt-et"
    );

    // 2. a mappák összevetése nem sorolja a megszűntek közé
    let (ki, be) = mpsc::channel();
    crate::munkasok::picasa::indit_mappak_osszevetese(
        elozo.clone(),
        elozo,
        Some(hurok_1.clone()),
        ki,
    );
    let Eredmeny::Valtozasok { valtozasok, .. } = be
        .recv_timeout(Duration::from_secs(5))
        .map_err(|h| format!("nem jött összevetés: {h}"))?
    else {
        return Err("váratlan eredménytípus".to_owned());
    };
    assert!(
        !valtozasok.megszunt_mappak.contains(&hurok_1),
        "leválasztott aktív mappa nem kerülhet a megszűntek közé"
    );

    let _ = std::fs::remove_dir_all(&gyok);
    Ok(())
}

#[test]
fn elavult_aktiv_mappa_eltunt_uzenet_nem_engedi_el_az_uj_aktiv_mappat_735() -> Result<(), String> {
    let mut p = Inditas::uj("elavult-eltunt", None)?;
    let [a, b] = ["A", "B"].map(|nev| p.gyok.join(nev));
    let mappak = vec![kepes_mappa(&a, 1), kepes_mappa(&b, 1)];
    p.nezet(&mappak);
    p.indulo_erkezik(mappak);
    p.vegig();

    valassz_ut(&mut p.k, &p.app, &b)?;
    assert_eq!(p.aktiv(), mint_aktiv(&b));

    // A felhasználó már átváltott A-ra, amikor megérkezik a korábbi B-ről szóló üzenet
    valassz_ut(&mut p.k, &p.app, &a)?;
    p.k.egy_eredmeny(&p.app, Eredmeny::AktivMappaEltunt(b));
    p.utem();
    assert_eq!(
        p.aktiv(),
        mint_aktiv(&a),
        "az elavult AktivMappaEltunt nem engedheti el az új aktív mappát"
    );

    // Az aktuális aktív mappáról szóló üzenet elengedi
    p.k.egy_eredmeny(&p.app, Eredmeny::AktivMappaEltunt(a));
    p.utem();
    assert_eq!(p.aktiv(), None);
    Ok(())
}
