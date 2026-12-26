//! A dátumírás következményei a könyvtárban: index, oldalsáv, Időrend, billentyűk, hibás szál.

use std::fs;

use slint::platform::Key;
use slint::{ComponentHandle, Model};

use super::super::TesztHiba;
use super::*;
use crate::idorend::IdorendDatum;
use crate::idorend_felulet::Mappaforras;
use crate::AthelyezesAllapot;

/// L2, L20, L21, L24: sérült fájlnál és PNG-nél indexfelülírás jelzés nélkül; a mappa dátuma, az
/// oldalsáv évcsoportja, az állapotsor és az Időrend az új dátumot mutatja, az ini-dátum marad.
#[test]
fn az_index_az_oldalsav_es_az_idorend_az_uj_datumot_mutatja() -> Eredmeny {
    let (jpg1, jpg2, png) = bemenetek()?;
    let hatar = 4 + usize::from(u16::from_be_bytes([jpg1[4], jpg1[5]]));
    let serult = &jpg1[..hatar + 12];
    let (mut proba, _tar, lib, gyorstar) = felulettel(
        "index-frissul",
        680,
        &[
            ("elso", "a_serult.jpg", serult),
            ("elso", "b.png", &png),
            ("elso", "c.jpg", &jpg2),
            ("masik", "d.jpg", &jpg1),
            ("masik", ".picasa.ini", b"[Picasa]\ndate=2001-02-03\n"),
            // a kettő közé eső év: az átdátumozott mappa elé kerül, ezt mutatják az évfejlécek
            ("koztes", "e.jpg", &jpg1),
            ("koztes", ".picasa.ini", b"[Picasa]\ndate=2023-05-05\n"),
        ],
    )?;
    let index_ut = gyorstar.join(crate::munkasok::INDEX_FAJL);
    let ir_datumot = |proba: &mut Proba, sorok: &[usize]| -> Eredmeny {
        kijelol(proba, sorok);
        nyit(proba);
        assert!(allapot(proba).get_nyitva());
        allapot(proba).set_eltolas_mod(false);
        allapot(proba).set_uj_datum("2025-01-19".into());
        allapot(proba).set_uj_ido_szoveg("00:02:10".into());
        allapot(proba).invoke_elfogad();
        var_iras_vegere(proba)
    };
    let mappa_datum = |nev: &str| -> Result<Option<String>, String> {
        let index = pr_index::Index::megnyit(&index_ut).map_err(|h| h.to_string())?;
        Ok(index
            .mappa_rendezesi_sorok(false)
            .map_err(|h| h.to_string())?
            .into_iter()
            .find(|sor| sor.ut.ends_with(nev))
            .and_then(|sor| sor.datum))
    };

    let sorai = |proba: &Proba, mappa: &str| -> Vec<usize> {
        let elotag = lib.join(mappa);
        proba
            .kezelo
            .allapot
            .borrow()
            .fotok
            .iter()
            .enumerate()
            .filter(|(_, foto)| foto.ut.starts_with(&elotag))
            .map(|(sor, _)| sor)
            .collect()
    };
    let evek = |proba: &Proba| -> Vec<String> {
        proba
            .app
            .get_mappak()
            .iter()
            .filter(|elem| elem.fajta == "year")
            .map(|elem| elem.nev.to_string())
            .collect()
    };
    assert_eq!(evek(&proba), ["2022", "2001"], "oldalsáv az írás előtt");
    let elso_sorok = sorai(&proba, "elso");
    assert_eq!(elso_sorok.len(), 3);

    ir_datumot(&mut proba, &elso_sorok)?;
    assert!(proba.app.global::<HibasavAllapot>().get_szoveg().is_empty());
    assert_eq!(
        fs::read(lib.join("elso").join("a_serult.jpg")).map_err(|h| h.to_string())?,
        serult
    );
    for nev in ["a_serult.jpg", "b.png", "c.jpg"] {
        let ut = lib.join("elso").join(nev);
        assert_eq!(
            felveteli_ido(&proba, &ut).as_deref(),
            Some("2025-01-19T00:02:10"),
            "{nev}"
        );
    }
    assert!(mappa_datum("elso")?.is_some_and(|d| d.starts_with("2025-01-19")));
    hattermunka_lezarasa(&mut proba, &gyorstar);
    let sav = proba.app.get_allapot();
    assert!(sav.contains("2025"), "állapotsor: {sav}");
    // a mappafigyelő a módosult képre előbb fájlidőkből építi a listát, utána jön az index
    var(&mut proba, "oldalsáv az írás után", |p| {
        evek(p) == ["2023", "2001"]
    })
    .map_err(|h| format!("{h}: {:?}", evek(&proba)))?;

    // az ini-ben rögzített mappadátumot a képek átírása nem változtatja meg
    let masik = lib.join("masik").to_string_lossy().into_owned();
    let id = proba
        .kezelo
        .allapot
        .borrow()
        .mappa_index_ut(&masik)
        .ok_or("masik mappa")?;
    proba.kezelo.valassz_mappat(&proba.app, id);
    utemek(&mut proba, 2);
    let d_sorok = sorai(&proba, "masik");
    assert_eq!(d_sorok.len(), 1);
    ir_datumot(&mut proba, &d_sorok)?;
    assert_eq!(mappa_datum("masik")?.as_deref(), Some("2001-02-03"));

    // az Időrend kártyái ugyanebből a mappalistából épülnek: a dátumsáv vége az új dátum
    var(&mut proba, "oldalsáv a második írás után", |p| {
        evek(p) == ["2023", "2001"]
    })
    .map_err(|h| format!("{h}: {:?}", evek(&proba)))?;
    let kezelo = proba.kezelo.oldalsav_kezelo.borrow();
    let tartalom = crate::idorend_kartyak::tartalom_lathatosaggal(
        Mappaforras::mappa_sorok(&*kezelo),
        Mappaforras::albumlista(&*kezelo),
        None,
        false,
    );
    assert_eq!(tartalom.utolso.map(IdorendDatum::ev), Some(2025));
    Ok(())
}

/// L4: írás közben a billentyűk nem jutnak a könyvtárhoz.
#[test]
fn iras_kozben_a_billentyuk_nem_jutnak_a_konyvtarhoz() -> Eredmeny {
    let (jpg1, _, _) = bemenetek()?;
    let (mut proba, _tar, lib, _gy) = felulettel("iras-kozben", 680, &[("mappa", "a.jpg", &jpg1)])?;
    let parancsok = std::rc::Rc::new(std::cell::Cell::new(0));
    let szamlalo = std::rc::Rc::clone(&parancsok);
    proba
        .app
        .global::<MenuAllapot>()
        .on_billentyu(move |_, _, _, _, _| szamlalo.set(szamlalo.get() + 1));
    kijelol(&mut proba, &[0]);
    // ellenpróba: írás nélkül mindkét billentyű eljut a könyvtár parancsaihoz
    billentyu(&mut proba, Key::Delete);
    billentyu(&mut proba, Key::Return);
    assert_eq!(parancsok.get(), 2, "az ellenpróba billentyűi elvesztek");

    allapot(&proba).set_halad(true);
    utemek(&mut proba, 2);
    billentyu(&mut proba, Key::Delete);
    billentyu(&mut proba, Key::Return);
    assert_eq!(parancsok.get(), 2, "írás közben parancs ment a könyvtárnak");
    assert!(!proba.app.get_nezo_nyitva());
    assert_eq!(
        proba.app.global::<AthelyezesAllapot>().get_lap(),
        crate::AthelyezesLap::Nincs
    );
    assert!(lib.join("mappa").join("a.jpg").exists());
    Ok(())
}

/// L12: ha az író szál nem indul el vagy hibával áll le, a jelző eltűnik és a hiba látszik.
#[test]
fn a_hatterszal_hibaja_eltunteti_a_jelzot_es_latszik() -> Eredmeny {
    let (jpg1, _, _) = bemenetek()?;
    let (mut proba, _tar, _lib, _gy) = felulettel("szalhiba", 680, &[("mappa", "a.jpg", &jpg1)])?;
    for hiba in [TesztHiba::NemIndul, TesztHiba::Panik] {
        proba.app.global::<HibasavAllapot>().set_szoveg("".into());
        kijelol(&mut proba, &[0]);
        nyit(&mut proba);
        proba.kezelo.idobelyeg.teszt_hiba_beallit(hiba);
        allapot(&proba).invoke_elfogad();
        var_iras_vegere(&mut proba)?;
        assert!(
            proba
                .app
                .global::<HibasavAllapot>()
                .get_szoveg()
                .contains("megszakadt"),
            "{hiba:?}"
        );
        // a következő írás újra indulhat
        nyit(&mut proba);
        assert!(allapot(&proba).get_nyitva(), "{hiba:?} után nem nyílik");
        allapot(&proba).invoke_megse();
    }
    Ok(())
}
