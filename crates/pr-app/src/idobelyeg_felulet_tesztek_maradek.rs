//! A párbeszéd maradék viselkedései a futó PicasaPy mérése szerint (#912, `maradek.txt`): a
//! nyitott ablak billentyűi, a naptár Tab-lépése, a léptetőnyíl ismétlése, az elutasított
//! beillesztés és a kijelölés nélküli megnyitás.

use std::rc::Rc;

use slint::platform::Key;
use slint::Model;

use super::mezo::{ctrl, egy_kep, kurzor_egyezik, mezo_pont};
use super::*;
use crate::felulet_generalt::KeresoAllapot;
use crate::ures_allapot::tesztek::{vagolap_ir, ProbaOra};
use crate::{AthelyezesAllapot, IdorendAllapot};

fn maradek_meres() -> Result<String, String> {
    fs::read_to_string(picasapy_referencia_fajl("picasapy-idobelyeg/maradek.txt")?)
        .map_err(|h| h.to_string())
}

/// A menüsor könyvtári billentyűparancsainak számlálója.
fn parancsszamlalo(proba: &Proba) -> Rc<std::cell::Cell<usize>> {
    let parancsok = Rc::new(std::cell::Cell::new(0));
    let szamlalo = Rc::clone(&parancsok);
    proba
        .app
        .global::<MenuAllapot>()
        .on_billentyu(move |_, _, _, _, _| szamlalo.set(szamlalo.get() + 1));
    parancsok
}

/// Egy háttéresemény (az export-ablak zárása) a főablakra teszi a fókuszt.
fn hatteresemeny(proba: &mut Proba) {
    proba
        .app
        .global::<AthelyezesAllapot>()
        .set_export_nyitva(true);
    utemek(proba, 2);
    proba
        .app
        .global::<AthelyezesAllapot>()
        .set_export_nyitva(false);
    utemek(proba, 2);
}

#[test]
fn hatteresemeny_utan_sem_jut_delete_a_konyvtarhoz() -> Eredmeny {
    let (mut proba, _tar, lib, _gy) = egy_kep("maradek-delete")?;
    let parancsok = parancsszamlalo(&proba);
    kijelol(&mut proba, &[0]);
    billentyu(&mut proba, Key::Delete);
    assert_eq!(parancsok.get(), 1, "az ellenpróba billentyűje elveszett");

    nyit(&mut proba);
    hatteresemeny(&mut proba);
    billentyu(&mut proba, Key::Delete);
    assert_eq!(parancsok.get(), 1, "a Delete a könyvtárhoz jutott");
    assert!(allapot(&proba).get_nyitva());

    // a párbeszéd visszakapja a fókuszt: Tab a Mégsére, szóköz bezár
    billentyu(&mut proba, Key::Tab);
    billentyu(&mut proba, " ");
    assert!(!allapot(&proba).get_nyitva(), "a Mégse nem kapott fókuszt");
    assert!(lib.join("mappa").join("a.jpg").exists());

    // az Esc a fókusz elvesztése után is bezár
    nyit(&mut proba);
    hatteresemeny(&mut proba);
    billentyu(&mut proba, Key::Escape);
    assert!(!allapot(&proba).get_nyitva());
    assert_eq!(parancsok.get(), 1);
    Ok(())
}

#[test]
fn a_jegy_912_naptar_szokoze_ismetelt_billentyuesemenyre_is_egyet_lep() -> Eredmeny {
    let (mut proba, _tar, _lib, _gy) = egy_kep("maradek-szokoz-ismetles")?;
    kijelol(&mut proba, &[0]);
    nyit(&mut proba);
    let (dx, dy) = parbeszed_origo(680);
    kattint_ponton(&mut proba, dx + 274.0, dy + 130.5);
    shift_tab(&mut proba);
    let honap = allapot(&proba).get_naptar_honap();
    let text: SharedString = " ".into();
    proba
        .app
        .window()
        .dispatch_event(WindowEvent::KeyPressed { text: text.clone() });
    utemek(&mut proba, 1);
    // Az operációs rendszer ismétlődő lenyomásai nem küldenek közéjük KeyReleased eseményt.
    for _ in 0..8 {
        proba
            .app
            .window()
            .dispatch_event(WindowEvent::KeyPressed { text: text.clone() });
        utemek(&mut proba, 1);
    }
    proba
        .app
        .window()
        .dispatch_event(WindowEvent::KeyReleased { text });
    utemek(&mut proba, 1);
    assert_eq!(allapot(&proba).get_naptar_honap() - honap, 1);
    Ok(())
}

#[test]
fn a_jegy_912_fokuszvesztes_utan_az_elso_tab_celba_er() -> Eredmeny {
    let (mut proba, _tar, _lib, _gy) = egy_kep("maradek-elso-billentyu")?;
    kijelol(&mut proba, &[0]);
    nyit(&mut proba);
    assert_eq!(allapot(&proba).get_teszt_fokusz(), 0);
    hatteresemeny(&mut proba);
    billentyu(&mut proba, Key::Tab);
    assert_eq!(allapot(&proba).get_teszt_fokusz(), 1);
    Ok(())
}

#[test]
fn a_jegy_912_nyilrol_lehuzott_eger_a_picasapy_szerint_lep() -> Eredmeny {
    let meres = maradek_meres()?;
    let vart = meres
        .lines()
        .find(|sor| sor.starts_with("nyil lehuzva tartva 1.55: lepes="))
        .and_then(|sor| sor.split_once("lepes="))
        .and_then(|(_, lepes)| lepes.parse::<i64>().ok())
        .ok_or("hiányzó nyíl-lehúzás mérés")?;
    let (mut proba, _tar, _lib, _gy) = egy_kep("maradek-nyil-lehuzva")?;
    kijelol(&mut proba, &[0]);
    for magassag in [675, 680, 685] {
        proba
            .ablak
            .set_size(slint::PhysicalSize::new(1000, magassag));
        utemek(&mut proba, 1);
        let _ = rajzol(&proba, magassag);
        proba
            .app
            .global::<MenuAllapot>()
            .invoke_valaszt("menuToolsAdjustTimestamp".into());
        utemek(&mut proba, 2);
        let _ = rajzol(&proba, magassag);
        let (dx, dy) = parbeszed_origo(magassag);
        let position = LogicalPosition::new(dx + 525.0, dy + 124.0);
        let kint = LogicalPosition::new(5.0, 5.0);
        let button = PointerEventButton::Left;
        proba
            .app
            .window()
            .dispatch_event(WindowEvent::PointerMoved { position });
        proba
            .app
            .window()
            .dispatch_event(WindowEvent::PointerPressed { position, button });
        let kezdet = percek(&allapot(&proba).get_uj_ido_szoveg())?;
        let ora = ProbaOra::megallit();
        for _ in 0..40 {
            ora.tovabb(Duration::from_millis(10));
            utemek(&mut proba, 1);
        }
        proba
            .app
            .window()
            .dispatch_event(WindowEvent::PointerMoved { position: kint });
        for _ in 40..155 {
            ora.tovabb(Duration::from_millis(10));
            utemek(&mut proba, 1);
        }
        proba
            .app
            .window()
            .dispatch_event(WindowEvent::PointerReleased {
                position: kint,
                button,
            });
        utemek(&mut proba, 2);
        drop(ora);
        assert_eq!(
            percek(&allapot(&proba).get_uj_ido_szoveg())? - kezdet,
            vart,
            "{magassag} px ablakmagasságnál"
        );
        allapot(&proba).invoke_megse();
        utemek(&mut proba, 1);
    }
    Ok(())
}

/// A naptár gombjai: szóköz, Shift+Tab, Tab a mért `naptar …` sorok szerint.
#[test]
fn a_nyitott_naptar_tab_lepese_es_szokoze_a_picasapy_szerinti() -> Eredmeny {
    let meres = maradek_meres()?;
    for vart in [
        "naptar friss_szokoz: honap=2022-5 nyitva=True datum=2022-05-10 fokusz=Popup",
        "naptar friss_shift_tab: honap=2022-5 nyitva=True datum=2022-05-10 fokusz=adjustTimestampNextMonth",
        "naptar ujranyitva: honap=2022-5 nyitva=True datum=2022-05-10 fokusz=adjustTimestampPreviousMonth",
    ] {
        assert!(meres.lines().any(|sor| sor == vart), "{vart}");
    }
    let (mut proba, _tar, _lib, _gy) = egy_kep("maradek-naptar")?;
    kijelol(&mut proba, &[0]);
    nyit(&mut proba);
    let (dx, dy) = parbeszed_origo(680);
    let datumgomb = (dx + 274.0, dy + 130.5);
    kattint_ponton(&mut proba, datumgomb.0, datumgomb.1);
    assert!(allapot(&proba).get_naptar_nyitva());
    let honap = allapot(&proba).get_naptar_honap();
    let datum = allapot(&proba).get_uj_datum();
    let lepes = |proba: &Proba| allapot(proba).get_naptar_honap() - honap;

    // friss naptárban nincs fókuszált gomb; az Enter és a nyíl sem csinál semmit
    for jel in [
        " ".into(),
        SharedString::from(Key::Return),
        Key::LeftArrow.into(),
    ] {
        billentyu(&mut proba, jel);
    }
    assert_eq!(lepes(&proba), 0);
    // Shift+Tab: a következő hónap gombja
    shift_tab(&mut proba);
    billentyu(&mut proba, " ");
    assert_eq!(lepes(&proba), 1);
    // Tab: vissza az előzőre, majd megint a következőre
    billentyu(&mut proba, Key::Tab);
    billentyu(&mut proba, " ");
    assert_eq!(lepes(&proba), 0);
    billentyu(&mut proba, Key::Tab);
    billentyu(&mut proba, " ");
    assert_eq!(lepes(&proba), 1);
    billentyu(&mut proba, Key::Tab);
    assert!(allapot(&proba).get_naptar_nyitva());
    assert_eq!(allapot(&proba).get_uj_datum(), datum);

    // Esc a gombról: a naptár zár, a fókusz a dátumgombon; a naptár a gombot megjegyzi
    billentyu(&mut proba, Key::Escape);
    assert!(!allapot(&proba).get_naptar_nyitva());
    assert!(allapot(&proba).get_nyitva());
    // a bezárt naptár a tesztpadon csak rajzoláskor szűnik meg; enélkül a régi éledne újra
    rajzol(&proba, 680);
    billentyu(&mut proba, " ");
    assert!(
        allapot(&proba).get_naptar_nyitva(),
        "a dátumgomb nem nyitott"
    );
    // a billentyűvel nyitott naptár a tesztpadon csak rajzoláskor jön létre
    rajzol(&proba, 680);
    let honap2 = allapot(&proba).get_naptar_honap();
    billentyu(&mut proba, " ");
    assert_eq!(allapot(&proba).get_naptar_honap() - honap2, -1);

    // a párbeszéd újranyitása után is
    billentyu(&mut proba, Key::Escape);
    billentyu(&mut proba, Key::Escape);
    assert!(!allapot(&proba).get_nyitva());
    nyit(&mut proba);
    kattint_ponton(&mut proba, datumgomb.0, datumgomb.1);
    let honap3 = allapot(&proba).get_naptar_honap();
    billentyu(&mut proba, " ");
    assert_eq!(allapot(&proba).get_naptar_honap() - honap3, -1);
    Ok(())
}

/// Az időszöveg percei a nap kezdetétől.
fn percek(szoveg: &str) -> Result<i64, String> {
    let mut reszek = szoveg.split(':').map(str::parse::<i64>);
    match (reszek.next(), reszek.next()) {
        (Some(Ok(ora)), Some(Ok(perc))) => Ok(ora * 60 + perc),
        _ => Err(format!("nem időszöveg: {szoveg}")),
    }
}

#[test]
fn a_lenyomva_tartott_leptetonyil_a_picasapy_utemeben_ismetel() -> Eredmeny {
    let meres = maradek_meres()?;
    let esetek = meres
        .lines()
        .filter_map(|sor| sor.strip_prefix("nyil tartva "))
        .map(|sor| {
            let (mp, lepes) = sor.split_once(": lepes=").ok_or("hibás mérés")?;
            let mp: f64 = mp.parse().map_err(|_| "hibás idő")?;
            let lepes: i64 = lepes.parse().map_err(|_| "hibás lépés")?;
            Ok::<_, String>(((mp * 1000.0).round() as u64, lepes))
        })
        .collect::<Result<Vec<_>, _>>()?;
    assert_eq!(esetek.len(), 6);
    let (mut proba, _tar, _lib, _gy) = egy_kep("maradek-nyil")?;
    kijelol(&mut proba, &[0]);
    let (dx, dy) = parbeszed_origo(680);
    let position = LogicalPosition::new(dx + 525.0, dy + 124.0);
    let button = PointerEventButton::Left;
    for (tartas, lepes) in esetek {
        nyit(&mut proba);
        let elotte = percek(&allapot(&proba).get_uj_ido_szoveg())?;
        let ora = ProbaOra::megallit();
        proba
            .app
            .window()
            .dispatch_event(WindowEvent::PointerMoved { position });
        proba
            .app
            .window()
            .dispatch_event(WindowEvent::PointerPressed { position, button });
        utemek(&mut proba, 2);
        for _ in 0..tartas / 10 {
            ora.tovabb(Duration::from_millis(10));
            utemek(&mut proba, 1);
        }
        proba
            .app
            .window()
            .dispatch_event(WindowEvent::PointerReleased { position, button });
        utemek(&mut proba, 2);
        drop(ora);
        assert_eq!(
            percek(&allapot(&proba).get_uj_ido_szoveg())? - elotte,
            lepes,
            "{tartas} ms tartás"
        );
        allapot(&proba).invoke_megse();
        utemek(&mut proba, 1);
    }
    Ok(())
}

/// Az elutasított (és az elfogadott) beillesztés szövege, kurzora és kijelölése a mért.
#[test]
fn az_elutasitott_beillesztes_a_kurzort_es_a_kijelolest_is_megtartja() -> Eredmeny {
    let meres = maradek_meres()?;
    let (mut proba, _tar, _lib, _gy) = egy_kep("maradek-beillesztes")?;
    kijelol(&mut proba, &[0]);
    // (név, horgony, kurzor, vágólap) a mérőszkript `_BEILLESZTESEK` táblája szerint
    let esetek: [(&str, usize, usize, &str); 9] = [
        ("betu_kurzor2", 2, 2, "abc"),
        ("betu_kurzor0", 0, 0, "abc"),
        ("jegy_vegen", 8, 8, "99"),
        ("betu_kijeloles35", 3, 5, "x"),
        ("jegy_kijeloles35_hibas", 3, 5, "99"),
        ("betu_kijeloles_vissza", 5, 3, "x"),
        ("ervenyes_kijeloles35", 3, 5, "45"),
        ("betu_mind", 0, 8, "xx:yy"),
        ("ervenyes_mind", 0, 8, "11:22:33"),
    ];
    let mert = meres
        .lines()
        .filter(|sor| sor.starts_with("beillesztes "))
        .count();
    assert_eq!(mert, esetek.len(), "a mérés és a próba táblája eltér");
    for (nev, horgony, kurzor, vagolap) in esetek {
        nyit(&mut proba);
        let p = mezo_pont(54.0);
        kattint_ponton(&mut proba, p.0, p.1);
        billentyu(&mut proba, Key::Home);
        for _ in 0..horgony {
            billentyu(&mut proba, Key::RightArrow);
        }
        if kurzor != horgony {
            let shift: SharedString = Key::Shift.into();
            proba.app.window().dispatch_event(WindowEvent::KeyPressed {
                text: shift.clone(),
            });
            let nyil = if kurzor > horgony {
                Key::RightArrow
            } else {
                Key::LeftArrow
            };
            for _ in 0..kurzor.abs_diff(horgony) {
                billentyu(&mut proba, nyil);
            }
            proba
                .app
                .window()
                .dispatch_event(WindowEvent::KeyReleased { text: shift });
        }
        vagolap_ir(Some(vagolap));
        ctrl(&mut proba, "v");
        let kezdet = format!("beillesztes {nev}:");
        let vart = meres
            .lines()
            .find_map(|sor| sor.strip_prefix(&kezdet))
            .and_then(|sor| sor.split_once("szoveg='"))
            .and_then(|(_, tobbi)| tobbi.split_once('\''))
            .map(|(szoveg, _)| szoveg.to_owned())
            .ok_or_else(|| format!("nincs mérés: {nev}"))?;
        assert_eq!(allapot(&proba).get_uj_ido_szoveg().as_str(), vart, "{nev}");
        kurzor_egyezik(&mut proba, &meres, &kezdet)?;
        allapot(&proba).invoke_megse();
        utemek(&mut proba, 1);
    }
    Ok(())
}

/// Kijelölés nélkül az aktív mappa, Időrendben is; függő keresésnél és szűrőnél semmi.
#[test]
fn kijeloles_nelkul_a_picasapy_szerint_nyilik() -> Eredmeny {
    let meres = maradek_meres()?;
    for vart in [
        "megnyitas ket_mappa_elso: nyitva=True cim=Fotó dátumának módosítása - 2 elem. nezet=folder idorend=False",
        "megnyitas idorend: nyitva=True cim=Fotó dátumának módosítása - 2 elem. nezet=folder idorend=True",
        "megnyitas kereses_azonnal: nyitva=False cim=- nezet=search idorend=False",
        "megnyitas csillag_szuro: nyitva=False cim=- nezet=starred idorend=False",
    ] {
        assert!(meres.lines().any(|sor| sor == vart), "{vart}");
    }
    let (jpg1, jpg2, _) = bemenetek()?;
    let (mut proba, _tar, _lib, gyorstar) = felulettel(
        "maradek-megnyitas",
        680,
        &[
            ("album", "a.jpg", &jpg1),
            ("album", "b.jpg", &jpg2),
            ("masik", "z.jpg", &jpg1),
        ],
    )?;
    let ketto = "Fotó dátumának módosítása - 2 elem.";

    nyit(&mut proba);
    assert!(allapot(&proba).get_nyitva());
    assert_eq!(allapot(&proba).get_cim().as_str(), ketto);
    allapot(&proba).invoke_megse();
    utemek(&mut proba, 1);

    crate::idorend_felulet::bekot(
        &proba.app,
        &proba.kezelo.allapot,
        &proba.kezelo.oldalsav_kezelo,
    );
    proba.app.global::<IdorendAllapot>().invoke_kapcsol();
    utemek(&mut proba, 2);
    assert!(proba.app.global::<IdorendAllapot>().get_nyitva());
    nyit(&mut proba);
    assert!(allapot(&proba).get_nyitva(), "Időrendben nem nyílt meg");
    assert_eq!(allapot(&proba).get_cim().as_str(), ketto);
    allapot(&proba).invoke_megse();
    utemek(&mut proba, 1);
    proba.app.global::<IdorendAllapot>().set_nyitva(false);
    utemek(&mut proba, 2);

    // a keresés eredménye még nem jött meg: a rács még a teljes mappa
    proba.kezelo.inditsd_a_keresot(&proba.app, &gyorstar);
    proba
        .app
        .global::<KeresoAllapot>()
        .invoke_szoveg_valtozott("nincs-ilyen".into());
    proba.kezelo.idobelyeg_nyitas(&proba.app);
    utemek(&mut proba, 2);
    assert!(!allapot(&proba).get_nyitva(), "függő keresésnél megnyílt");

    proba
        .app
        .global::<KeresoAllapot>()
        .invoke_szoveg_valtozott("".into());
    utemek(&mut proba, 4);
    proba.app.global::<KeresoAllapot>().invoke_gomb_nyomva(0);
    proba.kezelo.idobelyeg_nyitas(&proba.app);
    utemek(&mut proba, 2);
    assert!(!allapot(&proba).get_nyitva(), "függő szűrőnél megnyílt");
    Ok(())
}

/// A naptárrács 42 napja öt hónapban a mért `naptar napok` sorok szerint.
#[test]
fn a_naptar_napszamai_a_picasapy_szerintiek() -> Eredmeny {
    let meres = maradek_meres()?;
    let (mut proba, _tar, _lib, _gy) = egy_kep("maradek-napok")?;
    kijelol(&mut proba, &[0]);
    nyit(&mut proba);
    allapot(&proba).invoke_naptar_nyit();
    utemek(&mut proba, 2);
    let mut mert = 0;
    for (kulcs, napok) in meres
        .lines()
        .filter_map(|sor| sor.strip_prefix("naptar napok "))
        .filter_map(|sor| sor.split_once(": "))
    {
        let (ev, ho) = kulcs.split_once('-').ok_or("hibás hónap")?;
        let cel = ev.parse::<i32>().map_err(|_| "hibás év")? * 12
            + ho.parse::<i32>().map_err(|_| "hibás hónap")?
            - 1;
        while allapot(&proba).get_naptar_honap() != cel {
            let irany = (cel - allapot(&proba).get_naptar_honap()).signum();
            allapot(&proba).invoke_naptar_lapoz(irany);
        }
        let kapott = allapot(&proba)
            .invoke_naptar_napok(cel, "".into())
            .iter()
            .map(|nap| format!("{}{}", if nap.sajat { "" } else { "-" }, nap.szam))
            .collect::<Vec<_>>()
            .join(",");
        assert_eq!(kapott, napok, "{kulcs}");
        mert += 1;
    }
    assert_eq!(mert, 5);
    Ok(())
}

/// A még be nem töltött előnézet is a szerkesztett képet mutatja (a forgatott kép áll).
#[test]
fn a_szerkesztett_kep_elonezete_is_szerkesztett() -> Eredmeny {
    let (jpg1, _, _) = bemenetek()?;
    let ini = b"[a.jpg]\r\nrotate=rotate(1)\r\n".as_slice();
    let (mut proba, _tar, _lib, _gy) = felulettel(
        "maradek-elonezet",
        680,
        &[
            ("mappa", "a.jpg", &jpg1),
            ("mappa", "b.jpg", &jpg1),
            ("mappa", ".picasa.ini", ini),
        ],
    )?;
    let mut meretek = Vec::new();
    for sor in [0, 1] {
        kijelol(&mut proba, &[sor]);
        nyit(&mut proba);
        var(&mut proba, "előnézet", |p| {
            allapot(p).get_elonezet().size().width > 0
        })?;
        meretek.push(allapot(&proba).get_elonezet().size());
        allapot(&proba).invoke_megse();
        utemek(&mut proba, 1);
    }
    let (forgatott, eredeti) = (meretek[0], meretek[1]);
    assert_ne!(eredeti.width, eredeti.height, "a minta négyzetes");
    assert_eq!(
        (forgatott.width, forgatott.height),
        (eredeti.height, eredeti.width)
    );
    Ok(())
}
