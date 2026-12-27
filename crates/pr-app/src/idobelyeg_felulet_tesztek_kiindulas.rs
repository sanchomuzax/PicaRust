//! A párbeszéd kiinduló ideje index-adat nélkül, és a két mód bekötése (#912).

use std::cell::Cell;
use std::collections::HashMap;
use std::path::Path;
use std::time::Duration;

use super::*;
use crate::exportalas::metaadat::IDOZONA_OLVASASOK;

/// Üres gyorstár: a rácsban látszó képeknek nincs index-adata (első indítás, friss képek).
fn ures_index(proba: &mut Proba) {
    proba
        .kezelo
        .allapot_adatok_erkeztek(&proba.app, Some(HashMap::new()), 0);
    assert!(proba.kezelo.allapot.borrow().felirat_adatok().is_empty());
}

fn felvetel_a_fajlbol(ut: &Path) -> Option<String> {
    fs::read(ut)
        .ok()
        .and_then(|bajtok| pr_meta::olvas(&bajtok).keszitve)
}

fn ket_kep(nev: &str) -> Result<(Proba, Tar, PathBuf, PathBuf), String> {
    let (jpg1, jpg2, _) = bemenetek()?;
    felulettel(
        nev,
        680,
        &[("mappa", "a.jpg", &jpg1), ("mappa", "b.jpg", &jpg2)],
    )
}

/// L1, L8: index-adat nélkül az eltolás a kép saját felvételi idejéből indul, nem a fájlidőből, és
/// az időzónát nem a felület szála olvassa.
#[test]
fn index_adat_nelkul_az_eltolas_a_kep_sajat_felveteli_idejebol_indul() -> Eredmeny {
    let (mut proba, _tar, lib, _gy) = ket_kep("ures-index")?;
    ures_index(&mut proba);
    kijelol(&mut proba, &[0, 1]);
    IDOZONA_OLVASASOK.with(|db| db.set(0));
    proba.kezelo.idobelyeg_nyitas(&proba.app, false);
    assert_eq!(
        IDOZONA_OLVASASOK.with(Cell::get),
        0,
        "a felület szála olvasta az időzónát"
    );
    rajzol(&proba, 680);
    var(&mut proba, "kiinduló idő", |p| {
        !allapot(p).get_uj_datum().is_empty()
    })?;
    assert_eq!(allapot(&proba).get_jelenlegi_datum(), "2022-05-10");
    assert_eq!(allapot(&proba).get_jelenlegi_ido(), "14:30:00");

    let (dx, dy) = parbeszed_origo(680);
    kattint_ponton(&mut proba, dx + 516.0, dy + 124.0); // +1 perc
    kattint_ponton(&mut proba, dx + 408.0, dy + 249.5); // OK
    var_iras_vegere(&mut proba)?;
    assert_eq!(
        felvetel_a_fajlbol(&lib.join("mappa").join("a.jpg")).as_deref(),
        Some("2022-05-10T14:31:00")
    );
    assert_eq!(
        felvetel_a_fajlbol(&lib.join("mappa").join("b.jpg")).as_deref(),
        Some("2022-06-01T08:16:00")
    );
    Ok(())
}

/// L12: a két rádiógomb valódi kattintással, két eltérő idejű képen.
#[test]
fn a_ket_mod_valodi_kattintassal_ket_eltero_idoju_kepre() -> Eredmeny {
    let (mut proba, _tar, lib, _gy) = ket_kep("ket-mod")?;
    let (a, b) = (
        lib.join("mappa").join("a.jpg"),
        lib.join("mappa").join("b.jpg"),
    );
    let (dx, dy) = parbeszed_origo(680);
    kijelol(&mut proba, &[0, 1]);

    // eltolás: előbb a másik módra, majd vissza, hogy mindkét gomb bekötése számítson
    nyit(&mut proba);
    kattint_ponton(&mut proba, dx + 40.0, dy + 210.0);
    kattint_ponton(&mut proba, dx + 40.0, dy + 169.0);
    kattint_ponton(&mut proba, dx + 516.0, dy + 124.0);
    kattint_ponton(&mut proba, dx + 408.0, dy + 249.5);
    var_iras_vegere(&mut proba)?;
    assert_eq!(
        felvetel_a_fajlbol(&a).as_deref(),
        Some("2022-05-10T14:31:00")
    );
    assert_eq!(
        felvetel_a_fajlbol(&b).as_deref(),
        Some("2022-06-01T08:16:00")
    );

    // azonos mód: mindkét kép az első új idejét kapja
    kijelol(&mut proba, &[0, 1]);
    nyit(&mut proba);
    kattint_ponton(&mut proba, dx + 40.0, dy + 210.0);
    kattint_ponton(&mut proba, dx + 516.0, dy + 124.0);
    kattint_ponton(&mut proba, dx + 408.0, dy + 249.5);
    var_iras_vegere(&mut proba)?;
    for ut in [&a, &b] {
        assert_eq!(
            felvetel_a_fajlbol(ut).as_deref(),
            Some("2022-05-10T14:32:00"),
            "{}",
            ut.display()
        );
    }
    Ok(())
}

/// Egérkattintás ütem nélkül: a háttérből érkező eredmény közben nem dolgozódik fel.
fn kattint_utem_nelkul(proba: &Proba, x: f32, y: f32) {
    let position = LogicalPosition::new(x, y);
    let button = PointerEventButton::Left;
    let ablak = proba.app.window();
    ablak.dispatch_event(WindowEvent::PointerMoved { position });
    ablak.dispatch_event(WindowEvent::PointerPressed { position, button });
    ablak.dispatch_event(WindowEvent::PointerReleased { position, button });
}

/// L1: amíg a kiinduló idő a háttérből nem jött meg, az OK nem nyomható (egérrel és szóközzel sem),
/// és részben indexelt kijelölésnél is a hiányzó kép saját ideje számít.
#[test]
fn amig_a_kiindulo_ido_nem_jott_meg_az_ok_nem_nyomhato() -> Eredmeny {
    let (mut proba, _tar, lib, _gy) = ket_kep("ok-var")?;
    let (a, b) = (
        lib.join("mappa").join("a.jpg"),
        lib.join("mappa").join("b.jpg"),
    );
    let mut adatok = proba.kezelo.allapot.borrow().felirat_adatok().clone();
    assert!(adatok.remove(b.as_os_str()).is_some());
    proba
        .kezelo
        .allapot_adatok_erkeztek(&proba.app, Some(adatok), 0);
    let elotte = fs::read(&b).map_err(|h| h.to_string())?;
    let (engedely, var_ra) = std::sync::mpsc::channel();
    proba.kezelo.idobelyeg.teszt_olvasas_visszatart(var_ra);

    kijelol(&mut proba, &[0, 1]);
    proba.kezelo.idobelyeg_nyitas(&proba.app, false);
    rajzol(&proba, 680);
    assert!(allapot(&proba).get_nyitva() && allapot(&proba).get_adat_var());
    assert!(allapot(&proba).get_uj_datum().is_empty());
    let (dx, dy) = parbeszed_origo(680);
    kattint_utem_nelkul(&proba, dx + 408.0, dy + 249.5);
    billentyu(&mut proba, " ");
    assert!(
        allapot(&proba).get_nyitva() && !allapot(&proba).get_halad(),
        "az OK betöltés közben elfogadott"
    );

    engedely.send(()).map_err(|h| h.to_string())?;
    var(&mut proba, "kiinduló idő", |p| !allapot(p).get_adat_var())?;
    assert_eq!(fs::read(&b).map_err(|h| h.to_string())?, elotte);
    rajzol(&proba, 680);
    kattint_ponton(&mut proba, dx + 516.0, dy + 124.0);
    kattint_ponton(&mut proba, dx + 408.0, dy + 249.5);
    var_iras_vegere(&mut proba)?;
    assert_eq!(
        felvetel_a_fajlbol(&a).as_deref(),
        Some("2022-05-10T14:31:00")
    );
    assert_eq!(
        felvetel_a_fajlbol(&b).as_deref(),
        Some("2022-06-01T08:16:00")
    );
    Ok(())
}

/// Olvashatatlan index-adat nélküli kép: a párbeszéd hibával bezár, semmi nem íródik.
#[test]
fn olvashatatlan_kepnel_a_parbeszed_hibaval_bezar_es_nem_ir() -> Eredmeny {
    let (mut proba, _tar, lib, _gy) = ket_kep("olvashatatlan")?;
    let (a, b) = (
        lib.join("mappa").join("a.jpg"),
        lib.join("mappa").join("b.jpg"),
    );
    ures_index(&mut proba);
    let elotte = fs::read(&a).map_err(|h| h.to_string())?;
    kijelol(&mut proba, &[0, 1]);
    fs::remove_file(&b).map_err(|h| h.to_string())?;
    proba.kezelo.idobelyeg_nyitas(&proba.app, false);
    var(&mut proba, "hibajelzés", |p| !allapot(p).get_nyitva())?;
    assert!(proba
        .app
        .global::<HibasavAllapot>()
        .get_szoveg()
        .contains("b.jpg"));
    assert_eq!(fs::read(&a).map_err(|h| h.to_string())?, elotte);
    Ok(())
}

/// Elindít egy kétképes írást, amelyben minden kép előtt 300 ms telik el; a csatornán a kép
/// sorszáma jön.
fn lassu_iras(proba: &mut Proba) -> std::sync::mpsc::Receiver<usize> {
    let (jel, sorszamok) = std::sync::mpsc::channel();
    kijelol(proba, &[0, 1]);
    nyit(proba);
    proba
        .kezelo
        .idobelyeg
        .teszt_iras_horog(Box::new(move |sorszam| {
            let _ = jel.send(sorszam);
            std::thread::sleep(Duration::from_millis(300));
        }));
    allapot(proba).set_eltolas_mod(false);
    allapot(proba).set_uj_datum("2025-01-19".into());
    allapot(proba).set_uj_ido_szoveg("00:02:10".into());
    allapot(proba).invoke_elfogad();
    sorszamok
}

/// Kilépés írás közben: az őrt eldobva (`hatarido` nélkül), vagy lejáró határidővel zárva
/// megmondja, mi került a fájlokba és az indexbe; a két kép közül az első mindig kész.
fn kilepes_iras_kozben(nev: &str, hatarido: Option<Duration>, masodik_is: bool) -> Eredmeny {
    let (mut proba, _tar, lib, gyorstar) = ket_kep(nev)?;
    let or = proba.kezelo.idobelyeg.lezaro();
    let sorszamok = lassu_iras(&mut proba);
    let elso = sorszamok
        .recv_timeout(Duration::from_secs(20))
        .map_err(|h| h.to_string())?;
    assert_eq!(elso, 1);
    match hatarido {
        Some(hatarido) => or.zar(hatarido),
        None => drop(or),
    }
    let index = pr_index::Index::megnyit(&gyorstar.join(crate::munkasok::INDEX_FAJL))
        .and_then(|index| index.allapot_adatok())
        .map_err(|h| h.to_string())?;
    for (fajl, megirt) in [("a.jpg", true), ("b.jpg", masodik_is)] {
        let ut = lib.join("mappa").join(fajl);
        let uj = Some("2025-01-19T00:02:10");
        let indexben = index
            .iter()
            .find(|(u, _)| *u == ut)
            .and_then(|(_, adat)| adat.felveteli_ido.as_deref());
        assert_eq!(
            felvetel_a_fajlbol(&ut).as_deref() == uj,
            megirt,
            "{nev} {fajl}"
        );
        assert_eq!(indexben == uj, megirt, "{nev} {fajl} index");
    }
    Ok(())
}

/// L2: a kilépés (a program végén eldobott őr) megvárja a köteg végét.
#[test]
fn a_kilepes_megvarja_a_koteg_veget() -> Eredmeny {
    kilepes_iras_kozben("kilepes-teljes", None, true)
}

/// L2: lejárt határidőnél az éppen írt képet várja meg, új képet nem kezd, és az index a megírt
/// kép új idejét adja.
#[test]
fn lejart_hataridonel_az_eppen_irt_kep_elkeszul_uj_nem_kezdodik() -> Eredmeny {
    kilepes_iras_kozben("kilepes-lejart", Some(Duration::from_millis(10)), false)
}
