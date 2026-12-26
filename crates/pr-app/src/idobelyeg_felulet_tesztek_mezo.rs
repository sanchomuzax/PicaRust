//! Az időmező egere és bemeneti ellenőrzése a futó PicasaPy mérése szerint (#912).

use slint::platform::Key;

use super::*;
use crate::ures_allapot::tesztek::{vagolap_ir, vagolap_olvas};

/// A mező pontja a `viselkedes.txt` `eger kattintas x=` mérésének megfelelően.
pub(super) fn mezo_pont(x: f32) -> (f32, f32) {
    let (dx, dy) = parbeszed_origo(680);
    (dx + 408.0 + x, dy + 130.5)
}

pub(super) fn egy_kep(nev: &str) -> Result<(Proba, Tar, PathBuf, PathBuf), String> {
    let (jpg1, _, _) = bemenetek()?;
    felulettel(nev, 680, &[("mappa", "a.jpg", &jpg1)])
}

fn meres() -> Result<String, String> {
    fs::read_to_string(picasapy_referencia_fajl(
        "picasapy-idobelyeg/viselkedes.txt",
    )?)
    .map_err(|h| h.to_string())
}

/// A mért `szoveg='…'` érték a megadott kezdetű sorból.
fn mert_szoveg(meres: &str, kezdet: &str) -> Result<String, String> {
    meres
        .lines()
        .find(|sor| sor.starts_with(kezdet))
        .and_then(|sor| sor.split_once("szoveg='"))
        .and_then(|(_, tobbi)| tobbi.split_once('\''))
        .map(|(szoveg, _)| szoveg.to_owned())
        .ok_or_else(|| format!("nincs mérés: {kezdet}"))
}

fn huz(proba: &mut Proba, honnan: (f32, f32), hova: (f32, f32)) {
    let button = PointerEventButton::Left;
    let ablak = proba.app.window();
    let kezdet = LogicalPosition::new(honnan.0, honnan.1);
    let vege = LogicalPosition::new(hova.0, hova.1);
    ablak.dispatch_event(WindowEvent::PointerMoved { position: kezdet });
    ablak.dispatch_event(WindowEvent::PointerPressed {
        position: kezdet,
        button,
    });
    ablak.dispatch_event(WindowEvent::PointerMoved { position: vege });
    ablak.dispatch_event(WindowEvent::PointerReleased {
        position: vege,
        button,
    });
    utemek(proba, 2);
}

/// Ctrl+betű, ahogy a billentyűzet küldi.
pub(super) fn ctrl(proba: &mut Proba, betu: &str) {
    let ctrl: SharedString = Key::Control.into();
    proba
        .app
        .window()
        .dispatch_event(WindowEvent::KeyPressed { text: ctrl.clone() });
    billentyu(proba, betu);
    proba
        .app
        .window()
        .dispatch_event(WindowEvent::KeyReleased { text: ctrl });
}

/// A mért `kurzor=` és `kijelolt=` érték a megadott kezdetű sorból.
fn mert_kurzor(meres: &str, kezdet: &str) -> Result<(usize, String), String> {
    meres
        .lines()
        .find(|sor| sor.starts_with(kezdet))
        .and_then(|sor| sor.split_once("kurzor="))
        .and_then(|(_, tobbi)| tobbi.split_once(" kijelolt='"))
        .and_then(|(kurzor, kijelolt)| {
            Some((
                kurzor.parse().ok()?,
                kijelolt.strip_suffix('\'')?.to_owned(),
            ))
        })
        .ok_or_else(|| format!("nincs kurzormérés: {kezdet}"))
}

/// A kijelölést a vágólapra másolva, a kurzort pedig egy Shift+nyíllal megmozdítva ellenőrzi:
/// így a horgony és a kurzor helye is látszik.
pub(super) fn kurzor_egyezik(proba: &mut Proba, meres: &str, kezdet: &str) -> Result<(), String> {
    let (kurzor, kijelolt) = mert_kurzor(meres, kezdet)?;
    let szoveg = allapot(proba).get_uj_ido_szoveg().to_string();
    let masolat = |proba: &mut Proba| {
        vagolap_ir(Some("-"));
        ctrl(proba, "c");
        vagolap_olvas().unwrap_or_default()
    };
    let elvart = if kijelolt.is_empty() {
        "-"
    } else {
        kijelolt.as_str()
    };
    assert_eq!(masolat(proba), elvart, "{kezdet} kijelölés");

    let elotte = kurzor
        .checked_sub(kijelolt.len())
        .filter(|&tol| !kijelolt.is_empty() && szoveg.get(tol..kurzor) == Some(&kijelolt));
    let horgony = match elotte {
        Some(tol) => tol,
        None => kurzor + kijelolt.len(),
    };
    let (uj, nyil) = if kurzor > 0 {
        (kurzor - 1, Key::LeftArrow)
    } else {
        ((kurzor + 1).min(szoveg.len()), Key::RightArrow)
    };
    let shift: SharedString = Key::Shift.into();
    proba.app.window().dispatch_event(WindowEvent::KeyPressed {
        text: shift.clone(),
    });
    billentyu(proba, nyil);
    proba
        .app
        .window()
        .dispatch_event(WindowEvent::KeyReleased { text: shift });
    let varhato = szoveg
        .get(uj.min(horgony)..uj.max(horgony))
        .filter(|resz| !resz.is_empty())
        .unwrap_or("-");
    assert_eq!(masolat(proba), varhato, "{kezdet} kurzor");
    Ok(())
}

/// Home, `tol` jobbra, majd Shift mellett `db` jobbra.
fn kijelol_a_mezoben(proba: &mut Proba, tol: usize, db: usize) {
    billentyu(proba, Key::Home);
    for _ in 0..tol {
        billentyu(proba, Key::RightArrow);
    }
    let shift: SharedString = Key::Shift.into();
    proba.app.window().dispatch_event(WindowEvent::KeyPressed {
        text: shift.clone(),
    });
    for _ in 0..db {
        billentyu(proba, Key::RightArrow);
    }
    proba
        .app
        .window()
        .dispatch_event(WindowEvent::KeyReleased { text: shift });
    utemek(proba, 1);
}

/// L3: a kattintás a kurzort a helyére teszi, a húzás kijelöl; Tabra a kurzor a végén áll.
#[test]
fn az_idomezo_egerrel_es_tabbal_a_picasapy_kurzorat_adja() -> Eredmeny {
    let (mut proba, _tar, _lib, _gy) = egy_kep("mezo-eger")?;
    kijelol(&mut proba, &[0]);

    // jobb szélen kattintva a visszatörlés az utolsó jegyet viszi
    nyit(&mut proba);
    let p = mezo_pont(104.0);
    kattint_ponton(&mut proba, p.0, p.1);
    billentyu(&mut proba, Key::Backspace);
    assert_eq!(allapot(&proba).get_uj_ido_szoveg(), "14:30:0");
    allapot(&proba).invoke_megse();
    utemek(&mut proba, 1);

    // a közepén kattintva a kurzor a 4. helyre kerül: Shift+jobbra a „0”-t jelöli ki
    nyit(&mut proba);
    let p = mezo_pont(54.0);
    kattint_ponton(&mut proba, p.0, p.1);
    let shift: SharedString = Key::Shift.into();
    proba.app.window().dispatch_event(WindowEvent::KeyPressed {
        text: shift.clone(),
    });
    billentyu(&mut proba, Key::RightArrow);
    proba
        .app
        .window()
        .dispatch_event(WindowEvent::KeyReleased { text: shift });
    billentyu(&mut proba, "5");
    assert_eq!(allapot(&proba).get_uj_ido_szoveg(), "14:35:00");
    allapot(&proba).invoke_megse();
    utemek(&mut proba, 1);

    // húzással a teljes mező kijelölhető
    nyit(&mut proba);
    huz(&mut proba, mezo_pont(4.0), mezo_pont(104.0));
    billentyu(&mut proba, "2");
    assert_eq!(allapot(&proba).get_uj_ido_szoveg(), "2");
    allapot(&proba).invoke_megse();
    utemek(&mut proba, 1);

    // Tabbal érkezve a kurzor a végén áll, kijelölés nélkül
    nyit(&mut proba);
    for _ in 0..3 {
        billentyu(&mut proba, Key::Tab);
    }
    billentyu(&mut proba, Key::Backspace);
    assert_eq!(allapot(&proba).get_uj_ido_szoveg(), "14:30:0");
    Ok(())
}

/// L4: a mező csak azt a szerkesztést fogadja el, amit a PicasaPy (`viselkedes.txt`
/// `szerkesztes` sorai).
#[test]
fn az_idomezo_csak_a_picasapy_altal_elfogadott_szerkesztest_engedi() -> Eredmeny {
    let (mut proba, _tar, _lib, _gy) = egy_kep("mezo-ellenorzes")?;
    kijelol(&mut proba, &[0]);
    let meres = meres()?;
    let torles = |k: Key| SharedString::from(k);
    let jelek = |s: &str| -> Vec<SharedString> {
        s.chars()
            .map(|c| SharedString::from(c.to_string()))
            .collect()
    };
    let (del, bs) = (torles(Key::Delete), torles(Key::Backspace));
    // (név, kijelölés kezdete, hossza, billentyűk) a mérőszkript `_SZERKESZTESEK` táblája szerint
    let esetek: Vec<(&str, usize, usize, Vec<SharedString>)> = vec![
        ("del_elejen", 0, 0, vec![del.clone()]),
        ("bs_vegen", 8, 0, vec![bs.clone()]),
        ("bs_vegen_ketszer", 8, 0, vec![bs.clone(), bs.clone()]),
        ("bs_kozepen", 5, 0, vec![bs.clone()]),
        ("del_kozepen", 3, 0, vec![del.clone()]),
        (
            "bs_vegen_majd_9",
            8,
            0,
            [vec![bs.clone()], jelek("9")].concat(),
        ),
        (
            "bs_vegen_majd_betu",
            8,
            0,
            [vec![bs.clone()], jelek("a")].concat(),
        ),
        ("kozepre_beszuras", 1, 0, jelek("1")),
        ("vegere_beszuras", 8, 0, jelek("1")),
        ("perc_kijelolve_4", 3, 2, jelek("4")),
        ("egy_jegy_kijelolve_5", 4, 1, jelek("5")),
        ("egy_jegy_kijelolve_7", 3, 1, jelek("7")),
        ("farok_kijelolve_4", 3, 5, jelek("4")),
        ("mind_torolve", 0, 8, vec![del.clone()]),
        (
            "mind_torolve_majd_9",
            0,
            8,
            [vec![del.clone()], jelek("9")].concat(),
        ),
        (
            "mind_torolve_majd_2",
            0,
            8,
            [vec![del.clone()], jelek("2")].concat(),
        ),
        ("mind_kiirva_kilenc_jellel", 0, 8, jelek("11:22:339")),
        ("mind_kiirva_hibas", 0, 8, jelek("25:99:99")),
        ("kettospont_nelkul", 0, 8, jelek("112233")),
    ];
    let mert_sorok = meres
        .lines()
        .filter(|s| s.starts_with("szerkesztes "))
        .count();
    assert_eq!(mert_sorok, esetek.len(), "a mérés és a próba táblája eltér");
    for (nev, tol, db, billentyuk) in esetek {
        nyit(&mut proba);
        let p = mezo_pont(54.0);
        kattint_ponton(&mut proba, p.0, p.1);
        kijelol_a_mezoben(&mut proba, tol, db);
        for jel in billentyuk {
            billentyu(&mut proba, jel);
        }
        assert_eq!(
            allapot(&proba).get_uj_ido_szoveg().as_str(),
            mert_szoveg(&meres, &format!("szerkesztes {nev}:"))?,
            "{nev}"
        );
        kurzor_egyezik(&mut proba, &meres, &format!("szerkesztes {nev}:"))?;
        allapot(&proba).invoke_megse();
        utemek(&mut proba, 1);
    }
    Ok(())
}

/// A mező a súgó területén belül van: az egér alatt a buboréksúgó továbbra is megjelenik.
#[test]
fn az_idomezo_folott_megjelenik_a_buboreksugo() -> Eredmeny {
    let (mut proba, _tar, _lib, _gy) = egy_kep("mezo-sugo")?;
    kijelol(&mut proba, &[0]);
    nyit(&mut proba);
    let (dx, dy) = parbeszed_origo(680);
    // a mező alatti sáv, ahová a súgó kerül
    let sav = move |proba: &Proba| -> Vec<slint::Rgb8Pixel> {
        let kep = rajzol(proba, 680);
        (dy as usize + 147..dy as usize + 165)
            .flat_map(|y| {
                let kezd = y * 1000 + dx as usize + 408;
                kep[kezd..kezd + 108].to_vec()
            })
            .collect()
    };
    let elotte = sav(&proba);
    let (x, y) = mezo_pont(54.0);
    proba
        .app
        .window()
        .dispatch_event(WindowEvent::PointerMoved {
            position: LogicalPosition::new(x, y),
        });
    var(&mut proba, "buboréksúgó", |p| sav(p) != elotte)
}
