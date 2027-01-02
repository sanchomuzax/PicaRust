//! A gyűjtemények követése futás közben (#904): az átnevezett mappa, a más programmal módosított
//! `.picasa.ini` és az időközben elrejtett mappa a valódi mappafigyelővel.

use std::collections::HashMap;

use super::super::iro::{ir, Besorolas, Besorolva, Utana};
use super::super::kovetes::MappaKategoriak;
use super::*;

const UTAZAS: &str = "[Picasa]\r\nP2category=Utazás\r\n";
const REJTETT: &str = "[Picasa]\r\nP2category=Hidden Folders\r\n";

fn ini_iras(gyoker: &Path, mappa: &str, tartalom: &str) -> Eredmeny904 {
    std::fs::write(gyoker.join(mappa).join(".picasa.ini"), tartalom).map_err(|h| h.to_string())
}

#[test]
fn gyujtemeny_904_az_atnevezett_mappa_a_gyujtemenyeben_marad() -> Eredmeny904 {
    let gyoker = keptar("904-atnevezett", [Some(UTAZAS), None])?;
    let gyorstar = TesztGyorstar::uj("904-atnevezett-adat")?;
    let mut proba = Proba::indit(&gyoker.0, &gyorstar.0)?;
    proba.var("a gyűjtemény", |p| {
        p.gyujtemenyek() == ["#Utazás (1)", "  2025-tel"]
    })?;

    crate::lomtar::atnevez_kivarva(&gyoker.0.join("2025-tel"), &gyoker.0.join("2025-tavasz"))
        .map_err(|h| h.to_string())?;
    proba.var("az új név a gyűjtemény alatt", |p| {
        p.gyujtemenyek() == ["#Utazás (1)", "  2025-tavasz"]
            && p.lista() == ["2025-tavasz", "2026-nyar"]
    })?;

    // a bezárt gyűjtemény képe az átnevezés után sem jelenik meg
    proba.jelzore_kattint("Utazás")?;
    proba.var("a bezárt gyűjtemény", |p| p.lathato() == 1)?;
    crate::lomtar::atnevez_kivarva(&gyoker.0.join("2025-tavasz"), &gyoker.0.join("2025-osz"))
        .map_err(|h| h.to_string())?;
    proba.var("az átnevezett mappa képe rejtve", |p| {
        p.lista() == ["2025-osz", "2026-nyar"] && p.lathato() == 1
    })
}

#[test]
fn gyujtemeny_904_a_mas_programban_atsorolt_mappa_ujrainditas_nelkul_atkerul() -> Eredmeny904 {
    let gyoker = keptar("904-kulso", [Some(UTAZAS), None])?;
    let gyorstar = TesztGyorstar::uj("904-kulso-adat")?;
    let mut proba = Proba::indit(&gyoker.0, &gyorstar.0)?;
    proba.var("a gyűjtemény", |p| {
        p.gyujtemenyek() == ["#Utazás (1)", "  2025-tel"]
    })?;

    ini_iras(&gyoker.0, "2026-nyar", UTAZAS)?;
    proba.var("a kívül besorolt mappa is a gyűjteményben", |p| {
        p.gyujtemenyek() == ["#Utazás (2)", "  2025-tel", "  2026-nyar"]
    })?;

    ini_iras(&gyoker.0, "2025-tel", "[Picasa]\r\nname=Tél\r\n")?;
    proba.var("a kívül kivett mappa már nincs benne", |p| {
        p.gyujtemenyek() == ["#Utazás (1)", "  2026-nyar"]
    })
}

#[test]
fn gyujtemeny_904_az_idokozben_elrejtett_mappat_az_atnevezes_es_a_torles_nem_hozza_elo(
) -> Eredmeny904 {
    let gyoker = keptar("904-elrejtett", [Some(REJTETT), Some(UTAZAS)])?;
    let mappak: Vec<String> = ["2025-tel", "2026-nyar"]
        .map(|mappa| gyoker.0.join(mappa).to_string_lossy().into_owned())
        .into();
    let keres = |utana: Utana| Besorolas {
        mappak: mappak.clone(),
        kategoria: Some("Utak".to_owned()),
        utana,
    };

    for utana in [
        Utana::Atnevezes {
            regi: "Utazás".to_owned(),
            uj: "Utak".to_owned(),
        },
        Utana::Torles("Utazás".to_owned()),
    ] {
        ini_iras(&gyoker.0, "2026-nyar", UTAZAS)?;
        let eredmeny = ir(keres(utana));
        assert_eq!(eredmeny.hiba, None);
        assert_eq!(eredmeny.rejtve_maradt, mappak[..1]);
        assert_eq!(eredmeny.sikeres, mappak[1..]);
        assert_eq!(ini(&gyoker.0, "2025-tel"), REJTETT);
        assert!(ini(&gyoker.0, "2026-nyar").contains("P2category=Utak"));
    }

    // a kifejezett áthelyezés és a megjelenítés felülírja
    let eredmeny = ir(keres(Utana::Semmi));
    assert_eq!(eredmeny.sikeres, mappak);
    assert!(ini(&gyoker.0, "2025-tel").contains("P2category=Utak"));
    Ok(())
}

#[test]
fn gyujtemeny_904_az_exportalt_kepek_es_a_webalbumok_besorolas_a_lemezre_kerul() -> Eredmeny904 {
    let gyoker = keptar("904-webalbum", [None, None])?;
    let gyorstar = TesztGyorstar::uj("904-webalbum-adat")?;
    let mut proba = Proba::indit(&gyoker.0, &gyorstar.0)?;
    for (felirat, ertek) in [
        ("Exportált képek", "Exported Pictures"),
        ("Webalbumok", "Web Albums"),
    ] {
        proba.menubol("folder", "2025-tel", &["Áthelyezés gyűjteménybe", felirat])?;
        let gyoker = gyoker.0.clone();
        proba.var(felirat, move |p| {
            ini(&gyoker, "2025-tel").contains(&format!("P2category={ertek}"))
                && p.lista() == ["2025-tel", "2026-nyar"]
                && p.gyujtemenyek().is_empty()
        })?;
    }
    Ok(())
}

/// Az írás előtt kezdett, de utána megérkező olvasás a régi besorolást nem hozhatja vissza.
#[test]
fn gyujtemeny_904_a_keson_erkezo_regi_olvasas_nem_allitja_vissza_a_besorolast() -> Eredmeny904 {
    let gyoker = keptar("904-kesoi", [Some(UTAZAS), None])?;
    let gyorstar = TesztGyorstar::uj("904-kesoi-adat")?;
    let proba = Proba::indit(&gyoker.0, &gyorstar.0)?;
    let tel = gyoker.0.join("2025-tel");
    let regi_olvasas = Instant::now();
    let olvasas = |olvasva: Instant| MappaKategoriak {
        olvasva,
        ertekek: HashMap::from([(tel.clone(), Some("Utazás".to_owned()))]),
    };
    let utak = ["#Utak (1)", "  2025-tel"];

    let kezelo = Rc::clone(&proba.kezelo.oldalsav_kezelo);
    let irva = Besorolva {
        sikeres: vec![tel.to_string_lossy().into_owned()],
        rejtve_maradt: Vec::new(),
        sikertelen: Vec::new(),
        nem_elerheto: Vec::new(),
        kategoria: Some("Utak".to_owned()),
        utana: Utana::Atnevezes {
            regi: "Utazás".to_owned(),
            uj: "Utak".to_owned(),
        },
        kesz: Instant::now(),
        hiba: None,
    };
    kezelo.borrow_mut().gyujtemeny_besorolva(&proba.app, irva);
    proba.rajzol();
    assert_eq!(proba.gyujtemenyek(), utak);

    kezelo
        .borrow_mut()
        .kategoriakat_frissit(&proba.app, olvasas(regi_olvasas));
    proba.rajzol();
    assert_eq!(proba.gyujtemenyek(), utak);

    // az írás után kezdett olvasás már érvényes
    std::thread::sleep(Duration::from_millis(2));
    kezelo
        .borrow_mut()
        .kategoriakat_frissit(&proba.app, olvasas(Instant::now()));
    proba.rajzol();
    assert!(proba.gyujtemenyek().contains(&"#Utazás (1)".to_owned()));
    Ok(())
}
