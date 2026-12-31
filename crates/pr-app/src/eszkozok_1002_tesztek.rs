//! Az Eszközök menü keresés mentése (#1002) valódi egér- és billentyűeseménnyel:
//! album a találatok alapján, megerősítő ablak, rejtett és szűrő gombbal szűkített
//! találat, írási hiba. A Fotómegjelenítő beállítása tétele szürke.
use super::*;
use crate::felulet_generalt::EszkozokAllapot;
use std::cell::RefCell;
use std::rc::Rc;
/// A menüsor kirajzolt sorai: panel, sor, bal, felső, magasság.
type Rajzoltak = Rc<RefCell<Vec<(i32, i32, f32, f32, f32)>>>;
fn pihen(p: &Proba) {
    rajz(&p.ablak);
    std::thread::sleep(Duration::from_millis(3));
    slint::platform::update_timers_and_animations();
}
fn menu_figyeles(p: &Proba) -> Rajzoltak {
    let rajzoltak = Rajzoltak::default();
    let jegyzet = Rc::clone(&rajzoltak);
    let menu = p.app.global::<MenuAllapot>();
    menu.on_megjelent(move |panel, sor, _, _, x, y, _, magassag| {
        jegyzet.borrow_mut().push((panel, sor, x, y, magassag));
    });
    menu.set_jelentsen(true);
    rajzoltak
}
fn sorra_kattint(p: &mut Proba, rajzoltak: &Rajzoltak, panel: i32, sor: i32) -> Result<(), String> {
    for _ in 0..100 {
        let hely = rajzoltak
            .borrow()
            .iter()
            .rev()
            .find(|r| r.0 == panel && r.1 == sor)
            .map(|&(_, _, x, y, magassag)| (x + 12.0, y + magassag / 2.0));
        if let Some(hely) = hely {
            p.kattint(hely);
            pihen(p);
            return Ok(());
        }
        pihen(p);
    }
    Err(format!("nincs kirajzolt sor: {panel}/{sor}"))
}
fn tetel(p: &Proba, panel: i32, azonosito: &str) -> Result<(i32, crate::MenuTetel), String> {
    let panelek = p.app.global::<MenuAllapot>().get_panelek();
    let tetelek = usize::try_from(panel)
        .ok()
        .and_then(|i| panelek.row_data(i))
        .ok_or_else(|| format!("nincs ilyen panel: {panel}"))?
        .tetelek;
    (0..tetelek.row_count())
        .filter_map(|i| Some((i32::try_from(i).ok()?, tetelek.row_data(i)?)))
        .find(|(_, tetel)| tetel.azonosito == azonosito)
        .ok_or_else(|| format!("nincs ilyen tétel: {azonosito}"))
}
/// Az Eszközök menü (a Kísérleti almenün át is) megnevezett tételének helye és
/// tiltása, a menü nyitva marad.
fn eszkozok_tetel(
    p: &mut Proba,
    rajzoltak: &Rajzoltak,
    azonosito: &str,
    kiserleti: bool,
) -> Result<(i32, i32, bool), String> {
    pihen(p);
    sorra_kattint(p, rajzoltak, -1, 6)?;
    let mut panel = p
        .app
        .global::<MenuAllapot>()
        .get_cimek()
        .row_data(6)
        .ok_or("nincs Eszközök cím")?
        .panel;
    if kiserleti {
        let (sor, nyito) = tetel(p, panel, "menuToolsExperimental")?;
        sorra_kattint(p, rajzoltak, panel, sor)?;
        panel = nyito.almenu;
    }
    let (sor, adat) = tetel(p, panel, azonosito)?;
    Ok((panel, sor, adat.tiltott))
}
fn var_feltetel(p: &mut Proba, mi: &str, kesz: impl Fn(&Proba) -> bool) -> Result<(), String> {
    let veg = Instant::now() + VARAKOZAS;
    loop {
        p.kezelo.utem(&p.app);
        slint::platform::update_timers_and_animations();
        if kesz(p) {
            return Ok(());
        }
        if Instant::now() > veg {
            return Err(format!("nem történt meg: {mi}"));
        }
        std::thread::sleep(Duration::from_millis(10));
    }
}
fn fajl_tartalma(ut: &Path) -> Result<String, String> {
    // a hiányzó fájl üres, más olvasási hiba nem maradhat rejtve
    match std::fs::read_to_string(ut) {
        Ok(szoveg) => Ok(szoveg),
        Err(hiba) if hiba.kind() == std::io::ErrorKind::NotFound => Ok(String::new()),
        Err(hiba) => Err(format!("olvasási hiba: {hiba}")),
    }
}
fn fajl_tartalmaz(ut: &Path, resz: &str) -> bool {
    fajl_tartalma(ut).is_ok_and(|szoveg| szoveg.contains(resz))
}
fn fajl_darab(ut: &Path, resz: &str) -> usize {
    fajl_tartalma(ut).map_or(0, |szoveg| szoveg.matches(resz).count())
}
#[test]
fn a_kereses_mentese_albumot_csinal_a_talalatokbol() -> Result<(), String> {
    let mut p = Proba::uj("eszkozok-kereses-mentes")?;
    let rajzoltak = menu_figyeles(&p);
    p.var(&MIND)?;
    // keresés nélkül a tétel szürke
    let (_, _, tiltott) = eszkozok_tetel(&mut p, &rajzoltak, "menuToolsSaveSearch", true)?;
    assert!(tiltott, "keresés nélkül is él a mentés tétele");
    p.esc();
    // üres találatnál is szürke
    p.kattint(MEZO);
    p.gepel("nincsilyen");
    p.kivar()?;
    var_feltetel(&mut p, "üres találat", |p| {
        p.app.global::<EszkozokAllapot>().get_kereses_talalat_db() == 0
    })?;
    let (_, _, tiltott) = eszkozok_tetel(&mut p, &rajzoltak, "menuToolsSaveSearch", true)?;
    assert!(tiltott, "üres találatnál is él a mentés tétele");
    p.esc();
    // valódi találat mellett él, kattintásra album jön létre a keresés nevével
    p.kattint(MEZO);
    let ctrl = SharedString::from(Key::Control);
    p.app
        .window()
        .dispatch_event(WindowEvent::KeyPressed { text: ctrl.clone() });
    p.billentyu("a".into());
    p.app
        .window()
        .dispatch_event(WindowEvent::KeyReleased { text: ctrl });
    p.gepel("tenger");
    p.var(&["tenger-este.png", "Tenger-reggel.png"])?;
    var_feltetel(&mut p, "két találat", |p| {
        p.app.global::<EszkozokAllapot>().get_kereses_talalat_db() == 2
    })?;
    let (panel, sor, tiltott) = eszkozok_tetel(&mut p, &rajzoltak, "menuToolsSaveSearch", true)?;
    assert!(!tiltott, "találat mellett is szürke a mentés tétele");
    sorra_kattint(&mut p, &rajzoltak, panel, sor)?;
    let csalad_ini = p.keptar.join("csalad").join(".picasa.ini");
    let nyaralas_ini = p.keptar.join("nyaralas").join(".picasa.ini");
    var_feltetel(&mut p, "album az ini fájlokban", |_| {
        fajl_tartalmaz(&csalad_ini, "name=tenger") && fajl_tartalmaz(&nyaralas_ini, "name=tenger")
    })?;
    let csalad = fajl_tartalma(&csalad_ini)?;
    let nyaralas = fajl_tartalma(&nyaralas_ini)?;
    // a tagság pontosan a két találat tagsága, a tokennel
    let token = csalad
        .lines()
        .find_map(|sor| sor.strip_prefix("token="))
        .ok_or("nincs token a definíció sorában")?;
    assert!(nyaralas.contains(&format!("token={token}")), "eltérő token");
    let tagsag = format!("albums={token}");
    assert_eq!(
        csalad.matches(&tagsag).count(),
        1,
        "a „család” mappa találata nem kapott tagságot"
    );
    assert_eq!(
        nyaralas.matches(&tagsag).count(),
        1,
        "a nyaralas mappa találata nem kapott tagságot"
    );
    // az album sora megjelenik a bal hasábon
    var_feltetel(&mut p, "album sor a bal hasábon", |p| {
        p.app.get_albumok().iter().any(|a| a.nev == "tenger")
    })?;
    // az album nem nyílik meg, a keresés marad
    assert_eq!(p.mezo(), "tenger");
    assert!(p.app.get_aktiv_album().is_empty(), "az album megnyílt");
    // új keresés gépelése után a régi találat nem menthető a válasz előtt
    p.kattint(MEZO);
    p.gepel("x");
    let (_, _, tiltott) = eszkozok_tetel(&mut p, &rajzoltak, "menuToolsSaveSearch", true)?;
    assert!(tiltott, "a megválaszolatlan keresés régi találata menthető");
    Ok(())
}
#[test]
fn ezer_talalat_felett_megerositest_ker_es_nemre_nem_csinal_albumot() -> Result<(), String> {
    let mut p = Proba::uj("eszkozok-kereses-kerdes")?;
    let rajzoltak = menu_figyeles(&p);
    p.var(&MIND)?;
    // 1001 találat egy valódi mappában, a keresés szövege „kep”
    let sok = p._mappa.0.join("sok");
    std::fs::create_dir_all(&sok).map_err(|hiba| hiba.to_string())?;
    let fotok: Vec<crate::munkasok::Foto> = (0..1001)
        .map(|index| crate::munkasok::Foto {
            ut: sok.join(format!("kep{index:04}.jpg")),
            meret: 1,
            mtime_ns: 0,
        })
        .collect();
    let utak: std::collections::HashSet<PathBuf> =
        fotok.iter().map(|foto| foto.ut.clone()).collect();
    let allapot = Rc::new(RefCell::new(crate::racsmodell::Allapot::uj(
        4,
        std::sync::Arc::new(crate::feladat::Sorban::uj()),
    )));
    allapot.borrow_mut().hozzaad(
        crate::munkasok::Mappa {
            ut: sok.clone(),
            nev: "sok".to_owned(),
            fotok,
        },
        1001,
    );
    allapot.borrow_mut().szurd(Some(utak.clone()));
    crate::felulet::eszkozok_felulet::bekot(
        &p.app,
        Rc::clone(&allapot),
        crate::mappa_muveletek::IroSzalak::default(),
    );
    // pontosan 1000 találatnál még nem kérdez, csendben ment
    let ezer: std::collections::HashSet<PathBuf> = utak.iter().take(1000).cloned().collect();
    allapot.borrow_mut().szurd(Some(ezer));
    p.app.global::<KeresoAllapot>().set_szoveg("ezer".into());
    p.app
        .global::<EszkozokAllapot>()
        .set_kereses_megvalaszolva(true);
    p.app.global::<KeresoAllapot>().set_mezo_elhagyva(false);
    var_feltetel(&mut p, "1000 találat a régi válasz előtt", |p| {
        p.app.global::<EszkozokAllapot>().get_kereses_talalat_db() == 1000
    })?;
    // a régi válasz neve mellett a szám az előbb mért 1000-ről esik nullára
    p.app
        .global::<EszkozokAllapot>()
        .set_kereses_megvalaszolva(false);
    var_feltetel(&mut p, "régi válasz", |p| {
        p.app.global::<EszkozokAllapot>().get_kereses_talalat_db() == 0
    })?;
    p.app
        .global::<EszkozokAllapot>()
        .set_kereses_megvalaszolva(true);
    p.app.global::<KeresoAllapot>().set_mezo_elhagyva(false);
    var_feltetel(&mut p, "1000 találat", |p| {
        p.app.global::<EszkozokAllapot>().get_kereses_talalat_db() == 1000
    })?;
    let (panel, sor, _) = eszkozok_tetel(&mut p, &rajzoltak, "menuToolsSaveSearch", true)?;
    sorra_kattint(&mut p, &rajzoltak, panel, sor)?;
    assert!(
        !p.app
            .global::<EszkozokAllapot>()
            .get_kereses_mentes_kerdes(),
        "1000 találatnál is kérdezett"
    );
    var_feltetel(&mut p, "album 1000 képpel", |_| {
        let Ok(ini) = fajl_tartalma(&sok.join(".picasa.ini")) else {
            return false;
        };
        ini.contains("name=ezer") && ini.matches("albums=").count() == 1000
    })?;
    // 1001 találatnál már kérdez
    allapot.borrow_mut().szurd(Some(utak.clone()));
    p.app.global::<KeresoAllapot>().set_szoveg("kep".into());
    p.app
        .global::<EszkozokAllapot>()
        .set_kereses_megvalaszolva(true);
    // a másodpéldány-nézet sem menthető a keresés nevén
    p.app.global::<KeresoAllapot>().set_dupe_aktiv(true);
    var_feltetel(&mut p, "másodpéldány-nézet", |p| {
        p.app.global::<EszkozokAllapot>().get_kereses_talalat_db() == 0
    })?;
    p.app.global::<KeresoAllapot>().set_dupe_aktiv(false);
    var_feltetel(&mut p, "1001 találat", |p| {
        p.app.global::<EszkozokAllapot>().get_kereses_talalat_db() == 1001
    })?;
    let ini = sok.join(".picasa.ini");
    let (panel, sor, tiltott) = eszkozok_tetel(&mut p, &rajzoltak, "menuToolsSaveSearch", true)?;
    assert!(!tiltott, "1001 találat mellett szürke a mentés tétele");
    sorra_kattint(&mut p, &rajzoltak, panel, sor)?;
    assert!(
        p.app
            .global::<EszkozokAllapot>()
            .get_kereses_mentes_kerdes(),
        "1000 felett nem kérdezett"
    );
    p.esc();
    assert!(
        !p.app
            .global::<EszkozokAllapot>()
            .get_kereses_mentes_kerdes(),
        "az Esc nem zárta a kérdést"
    );
    std::thread::sleep(Duration::from_millis(300));
    assert!(
        !fajl_tartalma(&ini)?.contains("name=kep"),
        "elutasítás után is album íródott"
    );
    // billentyűzettel is elutasít: Tab körbejár, a Szóköz a Nem gombot nyomja
    let (panel, sor, _) = eszkozok_tetel(&mut p, &rajzoltak, "menuToolsSaveSearch", true)?;
    sorra_kattint(&mut p, &rajzoltak, panel, sor)?;
    rajz(&p.ablak);
    for _ in 0..3 {
        p.billentyu(Key::Tab.into());
    }
    p.billentyu(Key::Space.into());
    assert!(
        !p.app
            .global::<EszkozokAllapot>()
            .get_kereses_mentes_kerdes(),
        "a Tab és Szóköz nem zárta a kérdést a Nem gombbal"
    );
    // a Nem és a Mégse gomb is elutasít, album nélkül
    for gomb in [(571.0, 398.0), (631.0, 398.0)] {
        let (panel, sor, _) = eszkozok_tetel(&mut p, &rajzoltak, "menuToolsSaveSearch", true)?;
        sorra_kattint(&mut p, &rajzoltak, panel, sor)?;
        rajz(&p.ablak);
        // az ablak üres részére kattintás nem zár: így a gomb kattintása bizonyít
        p.kattint((512.0, 340.0));
        assert!(
            p.app
                .global::<EszkozokAllapot>()
                .get_kereses_mentes_kerdes(),
            "az ablak üres része zárta a kérdést"
        );
        p.kattint(gomb);
        assert!(
            !p.app
                .global::<EszkozokAllapot>()
                .get_kereses_mentes_kerdes(),
            "a gomb nem zárta a kérdést"
        );
    }
    std::thread::sleep(Duration::from_millis(300));
    assert!(
        !fajl_tartalma(&ini)?.contains("name=kep"),
        "Nem vagy Mégse után album íródott"
    );
    // a háttérre kattintás is elutasít
    let (panel, sor, _) = eszkozok_tetel(&mut p, &rajzoltak, "menuToolsSaveSearch", true)?;
    sorra_kattint(&mut p, &rajzoltak, panel, sor)?;
    rajz(&p.ablak);
    p.kattint((60.0, 60.0));
    assert!(
        !p.app
            .global::<EszkozokAllapot>()
            .get_kereses_mentes_kerdes(),
        "a háttér kattintása nem zárta a kérdést"
    );
    // ha a kérdés alatt a keresés újrafut, nem készül album, de a program szól
    let (panel, sor, _) = eszkozok_tetel(&mut p, &rajzoltak, "menuToolsSaveSearch", true)?;
    sorra_kattint(&mut p, &rajzoltak, panel, sor)?;
    rajz(&p.ablak);
    p.app
        .global::<EszkozokAllapot>()
        .set_kereses_megvalaszolva(false);
    p.kattint((477.0, 398.0));
    assert!(
        !p.app
            .global::<EszkozokAllapot>()
            .get_kereses_mentes_kerdes(),
        "a kérdés nyitva maradt"
    );
    assert_eq!(
        p.app.global::<crate::HibasavAllapot>().get_szoveg(),
        "A keresési eredményeket nem sikerült albumként menteni."
    );
    p.app
        .global::<crate::HibasavAllapot>()
        .set_szoveg("".into());
    p.app
        .global::<EszkozokAllapot>()
        .set_kereses_megvalaszolva(true);
    var_feltetel(&mut p, "1001 találat újra", |p| {
        p.app.global::<EszkozokAllapot>().get_kereses_talalat_db() == 1001
    })?;
    std::thread::sleep(Duration::from_millis(300));
    assert!(
        !fajl_tartalma(&ini)?.contains("name=kep"),
        "újrafutó keresés mellett album íródott"
    );
    // újra kérve az Album létrehozása gombbal létrejön
    let (panel, sor, _) = eszkozok_tetel(&mut p, &rajzoltak, "menuToolsSaveSearch", true)?;
    sorra_kattint(&mut p, &rajzoltak, panel, sor)?;
    assert!(
        p.app
            .global::<EszkozokAllapot>()
            .get_kereses_mentes_kerdes(),
        "másodszor nem kérdezett"
    );
    rajz(&p.ablak);
    p.kattint((477.0, 398.0));
    var_feltetel(&mut p, "album 1001 képpel", |_| {
        let Ok(szoveg) = fajl_tartalma(&ini) else {
            return false;
        };
        // a token helyei: szakaszfejléc, definíció sor és 1001 tagság sor
        let token = szoveg
            .lines()
            .filter_map(|sor| sor.strip_prefix("token="))
            .next_back()
            .unwrap_or_default();
        szoveg.contains("name=kep") && !token.is_empty() && szoveg.matches(token).count() == 1003
    })?;
    // mappára szűkítve egy látszó találat mellett is kérdez, mert az
    // összes találat 1000 felett van, mint a PicasaPyban
    let nyitott = p._mappa.0.join("nyitott");
    std::fs::create_dir_all(&nyitott).map_err(|hiba| hiba.to_string())?;
    let uj_ut = nyitott.join("kep1001.jpg");
    allapot.borrow_mut().hozzaad(
        crate::munkasok::Mappa {
            ut: nyitott,
            nev: "nyitott".to_owned(),
            fotok: vec![crate::munkasok::Foto {
                ut: uj_ut.clone(),
                meret: 1,
                mtime_ns: 0,
            }],
        },
        1,
    );
    let mut osszes = utak.clone();
    osszes.insert(uj_ut);
    allapot.borrow_mut().szurd(Some(osszes));
    allapot
        .borrow_mut()
        .zart_mappak_beallit([sok.clone()].into_iter().collect());
    p.app
        .global::<KeresoAllapot>()
        .set_szoveg("szukitett".into());
    p.app
        .global::<EszkozokAllapot>()
        .set_kereses_megvalaszolva(true);
    var_feltetel(&mut p, "egy látszó találat", |p| {
        p.app.global::<EszkozokAllapot>().get_kereses_talalat_db() == 1
    })?;
    let (panel, sor, _) = eszkozok_tetel(&mut p, &rajzoltak, "menuToolsSaveSearch", true)?;
    sorra_kattint(&mut p, &rajzoltak, panel, sor)?;
    assert!(
        p.app
            .global::<EszkozokAllapot>()
            .get_kereses_mentes_kerdes(),
        "szűkített nézetben az összes találat felett nem kérdezett"
    );
    p.esc();
    assert!(
        !fajl_tartalma(&ini)?.contains("name=szukitett"),
        "elutasítás után is album íródott"
    );
    Ok(())
}
#[test]
fn a_mentett_halmaz_a_rejtettet_es_a_szurogombbal_szukitettet_kihagyja() -> Result<(), String> {
    let mut p = Proba::uj("eszkozok-rejtett-szuro")?;
    let rajzoltak = menu_figyeles(&p);
    p.var(&MIND)?;
    // a Fotómegjelenítő beállítása szürke, amíg a jelölők hatása nincs bekötve
    let (_, _, tiltott) =
        eszkozok_tetel(&mut p, &rajzoltak, "menuToolsPhotoViewerSettings", false)?;
    assert!(
        tiltott,
        "a Fotómegjelenítő beállítása tétele él hatás nélkül"
    );
    p.esc();
    let csalad_ini = p.keptar.join("csalad").join(".picasa.ini");
    let nyaralas_ini = p.keptar.join("nyaralas").join(".picasa.ini");
    // rejtett találat: a PicasaPy keresése kizárja, albumba sem kerül
    let rejtett = p.keptar.join("csalad").join("tenger-este.png");
    p.kezelo
        .allapot
        .borrow_mut()
        .rejtettek_beallit([rejtett].into_iter().collect());
    p.kattint(MEZO);
    p.gepel("tenger");
    p.var(&["Tenger-reggel.png"])?;
    var_feltetel(&mut p, "egy látszó találat", |p| {
        p.app.global::<EszkozokAllapot>().get_kereses_talalat_db() == 1
    })?;
    let (panel, sor, _) = eszkozok_tetel(&mut p, &rajzoltak, "menuToolsSaveSearch", true)?;
    sorra_kattint(&mut p, &rajzoltak, panel, sor)?;
    var_feltetel(&mut p, "album a látszó találat alapján", |_| {
        fajl_tartalmaz(&nyaralas_ini, "name=tenger")
    })?;
    assert!(
        !fajl_tartalma(&csalad_ini)?.contains("name=tenger"),
        "a rejtett találat albumba került"
    );
    assert_eq!(
        fajl_tartalma(&nyaralas_ini)?.matches("albums=").count(),
        1,
        "nem csak a látszó találat kapott tagságot"
    );
    // szűrő gombbal szűkített találat: a csillag metszete mentődik, a többi nem
    p.esc();
    p.kezelo
        .allapot
        .borrow_mut()
        .rejtettek_beallit(Default::default());
    p.kattint(MEZO);
    p.gepel("tenger");
    p.var(&["tenger-este.png", "Tenger-reggel.png"])?;
    p.kattint(CSILLAG);
    p.var(&["Tenger-reggel.png"])?;
    var_feltetel(&mut p, "szűkített találat", |p| {
        p.app.global::<EszkozokAllapot>().get_kereses_talalat_db() == 1
    })?;
    let (panel, sor, _) = eszkozok_tetel(&mut p, &rajzoltak, "menuToolsSaveSearch", true)?;
    sorra_kattint(&mut p, &rajzoltak, panel, sor)?;
    // a második tagság ugyanabba az albums= sorba kerül, a definíció száma nő
    var_feltetel(&mut p, "második album", |_| {
        fajl_darab(&nyaralas_ini, "name=tenger") == 2
    })?;
    assert!(
        !fajl_tartalma(&csalad_ini)?.contains("name=tenger"),
        "a szűrővel kizárt találat albumba került"
    );
    Ok(())
}
#[test]
fn irasi_hibanal_a_tagsag_nem_valtozik_es_a_hibasav_szol() -> Result<(), String> {
    let mut p = Proba::uj("eszkozok-irasi-hiba")?;
    let rajzoltak = menu_figyeles(&p);
    p.var(&MIND)?;
    // a .picasa.ini helyén mappa áll: az írás hibára fut
    std::fs::create_dir_all(p.keptar.join("csalad").join(".picasa.ini"))
        .map_err(|hiba| hiba.to_string())?;
    p.kattint(MEZO);
    p.gepel("tenger");
    p.var(&["tenger-este.png", "Tenger-reggel.png"])?;
    var_feltetel(&mut p, "két találat", |p| {
        p.app.global::<EszkozokAllapot>().get_kereses_talalat_db() == 2
    })?;
    let (panel, sor, _) = eszkozok_tetel(&mut p, &rajzoltak, "menuToolsSaveSearch", true)?;
    sorra_kattint(&mut p, &rajzoltak, panel, sor)?;
    var_feltetel(&mut p, "hibasáv", |p| {
        p.app
            .global::<crate::HibasavAllapot>()
            .get_szoveg()
            .contains("nem sikerült")
    })?;
    // a memóriabeli tagság nem változott: album sor nincs, a másik mappa ini fájlja érintetlen
    assert!(
        !p.app.get_albumok().iter().any(|a| a.nev == "tenger"),
        "hibás írás után album jelent meg"
    );
    let nyaralas = fajl_tartalma(&p.keptar.join("nyaralas").join(".picasa.ini"))?;
    assert!(
        !nyaralas.contains("name=tenger") && !nyaralas.contains("albums="),
        "hibás írás után tagság íródott"
    );
    Ok(())
}
#[test]
fn a_csillag_vege_nem_torli_a_mentes_varakozasi_jelzojet() -> Result<(), String> {
    let mut p = Proba::uj("eszkozok-csillag-jelzo")?;
    let rajzoltak = menu_figyeles(&p);
    p.var(&MIND)?;
    p.kattint(MEZO);
    p.gepel("tenger");
    p.var(&["tenger-este.png", "Tenger-reggel.png"])?;
    var_feltetel(&mut p, "két találat", |p| {
        p.app.global::<EszkozokAllapot>().get_kereses_talalat_db() == 2
    })?;
    // az író sorát kapu tartja: előbb a csillagírás áll sorba, utána a mentés
    let (kapu1_ki, kapu1) = std::sync::mpsc::channel::<()>();
    p.kezelo.athelyezes.irok.sorban(move || {
        let _ = kapu1.recv();
    });
    let csillag_ut = p.keptar.join("csalad").join("tenger-este.png");
    p.kezelo.varakozo_sorba_allit(
        crate::felulet::racs_felulet::FeluletiEsemeny::TalcaCsillagUtak(vec![csillag_ut]),
    );
    p.kezelo.utem(&p.app);
    assert!(
        p.kezelo.athelyezes.varakozo_iras_fut,
        "a csillagírás nem állította be a jelzőt"
    );
    let (kapu2_ki, kapu2) = std::sync::mpsc::channel::<()>();
    p.kezelo.athelyezes.irok.sorban(move || {
        let _ = kapu2.recv();
    });
    // a tétel szürke lehet, amíg a keresés válasza meg nem érkezik: csak
    // engedélyezett tételre kattintunk, különben a menüt újra nyitjuk
    for _ in 0..50 {
        let (panel, sor, tiltott) =
            eszkozok_tetel(&mut p, &rajzoltak, "menuToolsSaveSearch", true)?;
        if !tiltott {
            sorra_kattint(&mut p, &rajzoltak, panel, sor)?;
            for _ in 0..20 {
                p.kezelo.utem(&p.app);
                if crate::felulet::eszkozok_felulet::sajat_iras_fut() {
                    break;
                }
                pihen(&p);
            }
            if crate::felulet::eszkozok_felulet::sajat_iras_fut() {
                break;
            }
        } else {
            p.esc();
        }
        pihen(&p);
    }
    // a mentés parancsa késleltetve érkezhet: előbb induljon el a mentés,
    // csak utána futhat a csillagírás vége
    var_feltetel(&mut p, "mentés sorba állt", |_| {
        crate::felulet::eszkozok_felulet::sajat_iras_fut()
    })?;
    // a csillagírás a mentés előtt ér véget, a mentés a második kapu mögött vár
    kapu1_ki.send(()).map_err(|hiba| hiba.to_string())?;
    let csalad_ini = p.keptar.join("csalad").join(".picasa.ini");
    var_feltetel(&mut p, "csillag az ini fájlban", |_| {
        fajl_tartalmaz(&csalad_ini, "star=yes")
    })?;
    p.kezelo.utem(&p.app);
    assert!(
        p.kezelo.athelyezes.varakozo_iras_fut,
        "a csillag vége törölte a mentés várakozási jelzőjét"
    );
    assert!(
        p.app.global::<crate::AthelyezesAllapot>().get_mappa_mozog(),
        "a mentés alatt a közvetlen művelet nem áll sorba"
    );
    assert!(
        !fajl_tartalma(&csalad_ini)?.contains("name=tenger"),
        "a mentés a kapu előtt lefutott"
    );
    kapu2_ki.send(()).map_err(|hiba| hiba.to_string())?;
    var_feltetel(&mut p, "album sor a bal hasábon", |p| {
        p.app.get_albumok().iter().any(|a| a.nev == "tenger")
    })?;
    assert!(
        !p.kezelo.athelyezes.varakozo_iras_fut,
        "a mentés vége nem törölte a jelzőt"
    );
    Ok(())
}
#[test]
fn kesobbi_mappa_hibaja_utan_az_elso_kep_albumban_latszik() -> Result<(), String> {
    let mut p = Proba::uj("eszkozok-kesobbi-hiba")?;
    let rajzoltak = menu_figyeles(&p);
    p.var(&MIND)?;
    // a későbbi mappa ini fájlja helyén mappa áll, az első mappa írása sikerül
    // a meglévő ini fájlt előbb töröljük, különben a mappa nem jöhet létre
    let nyaralas_ini = p.keptar.join("nyaralas").join(".picasa.ini");
    std::fs::remove_file(&nyaralas_ini).map_err(|hiba| hiba.to_string())?;
    std::fs::create_dir_all(&nyaralas_ini).map_err(|hiba| hiba.to_string())?;
    p.kattint(MEZO);
    p.gepel("tenger");
    p.var(&["tenger-este.png", "Tenger-reggel.png"])?;
    var_feltetel(&mut p, "két találat", |p| {
        p.app.global::<EszkozokAllapot>().get_kereses_talalat_db() == 2
    })?;
    let (panel, sor, _) = eszkozok_tetel(&mut p, &rajzoltak, "menuToolsSaveSearch", true)?;
    sorra_kattint(&mut p, &rajzoltak, panel, sor)?;
    var_feltetel(&mut p, "hibasáv", |p| {
        p.app
            .global::<crate::HibasavAllapot>()
            .get_szoveg()
            .contains("nem sikerült")
    })?;
    // az első mappa képe bekerült: az album sorában egy tag látszik, a későbbi nem
    let csalad = fajl_tartalma(&p.keptar.join("csalad").join(".picasa.ini"))?;
    assert!(
        csalad.contains("name=tenger") && csalad.matches("albums=").count() == 1,
        "az első kép nem került albumba"
    );
    var_feltetel(&mut p, "album egy taggal", |p| {
        p.app
            .get_albumok()
            .iter()
            .any(|a| a.nev == "tenger" && a.db == 1)
    })?;
    Ok(())
}
