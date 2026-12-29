use std::cell::Cell;
use std::rc::Rc;

use super::*;

#[test]
fn az_alt_es_a_gyorsbetu_a_megfelelo_fomenut_nyitja() -> Result<(), String> {
    let proba = Proba::uj()?;
    // a magyar gyorsbetűk a PicasaPy-éi, például S&zerkesztés és &Eszközök
    for (sorszam, betu) in ["F", "Z", "N", "M", "P", "R", "E", "S"]
        .into_iter()
        .enumerate()
    {
        proba.billentyuzik(&format!("Alt+{betu}"))?;
        assert_eq!(proba.nyitott(), sorszam as i32, "Alt+{betu}");
        proba.billentyuzik("Esc")?;
        assert_eq!(proba.nyitott(), -1, "Esc az Alt+{betu} után");
    }
    assert_eq!(proba.kilepesek.get(), 0);
    Ok(())
}

#[test]
fn a_mappakezelo_gyorsbetuje_alt_e_utan_mukodik_valodi_billentyuvel() -> Result<(), String> {
    let proba = Proba::uj()?;
    proba.billentyuzik("Alt+E")?;
    assert_eq!(proba.nyitott(), 6);
    proba.billentyuzik("M")?;
    assert!(proba.app.get_mappakezelo_nyitva());
    Ok(())
}

/// A futtatott PicasaPy főmenüsora (`PicasaMenuBar`, a címekben `&` gyorsbetű): nyitott menünél az
/// Alt+betű a másik főmenüre vált, és nem vált ki tételt. A tételt a sima betű váltja ki.
#[test]
fn nyitott_menunel_az_alt_betu_a_masik_fomenure_valt_es_tetelt_nem_valt_ki() -> Result<(), String> {
    let proba = Proba::uj()?;
    proba.billentyuzik("Alt+E")?;
    assert_eq!(proba.nyitott(), 6);
    // az Eszközök menü tétele a „&Mappakezelő”, a Mappa főmenü gyorsbetűje is M
    proba.billentyuzik("Alt+M")?;
    assert_eq!(proba.nyitott(), 3, "az Alt+M nem a Mappa főmenüre váltott");
    assert!(
        !proba.app.get_mappakezelo_nyitva(),
        "az Alt+M a Mappakezelő tételt váltotta ki"
    );
    Ok(())
}

/// A PicasaPy zárt menünél a sima betűt nem veszi gyorsbetűnek.
#[test]
fn zart_menunel_a_sima_gyorsbetu_semmit_nem_csinal() -> Result<(), String> {
    let proba = Proba::uj()?;
    for betu in ["M", "E", "F"] {
        proba.billentyuzik(betu)?;
        assert_eq!(proba.nyitott(), -1, "a {betu} menüt nyitott");
        assert!(
            !proba.app.get_mappakezelo_nyitva(),
            "a {betu} megnyitotta a Mappakezelőt"
        );
    }
    Ok(())
}

#[test]
fn a_tiltott_pont_billentyuje_semmit_nem_valtoztat() -> Result<(), String> {
    let proba = Proba::uj()?;
    let billentyuk: BTreeSet<&str> = bejar()
        .iter()
        .map(|h| h.tetel.gyorsbillentyu)
        .filter(|b| !b.is_empty())
        .collect();
    assert!(billentyuk.len() >= 20, "{billentyuk:?}");
    let kapcsolasok = Rc::new(Cell::new(0));
    let szamlalo = kapcsolasok.clone();
    proba
        .app
        .global::<crate::TulajdonsagAllapot>()
        .on_kapcsol(move || szamlalo.set(szamlalo.get() + 1));
    for nezoben in [false, true] {
        proba.app.set_nezo_nyitva(nezoben);
        proba.rajz();
        for billentyu in &billentyuk {
            let elotte = proba.lenyomat();
            kapcsolasok.set(0);
            proba.billentyuzik(billentyu)?;
            if nezoben && *billentyu == "Alt+Enter" {
                // Az eredeti Picasa a nézőben is a Tulajdonságokat kapcsolja vele (az eltérések
                // listájában `alt-enter`, #905); a PicasaPy ilyenkor a sima Enterrel zár.
                assert_eq!(proba.lenyomat(), elotte, "{billentyu} a nézőben");
                assert_eq!(
                    kapcsolasok.get(),
                    1,
                    "{billentyu} a nézőben egyszer kapcsol"
                );
            } else {
                assert_eq!(proba.lenyomat(), elotte, "{billentyu}, nézőben: {nezoben}");
            }
            assert_eq!(proba.nyitott(), -1, "{billentyu} menüt nyitott");
        }
    }
    Ok(())
}

/// #1001: a keresőbe ugrás, a teljes képernyő és a jobb fiók billentyűi valódi
/// billentyűeseménnyel, a PicasaPy kötései szerint.
#[test]
fn a_kereso_a_teljes_kepernyo_es_a_jobb_fiok_billentyuje_el() -> Result<(), String> {
    let proba = Proba::uj()?;
    let kereso = proba.app.global::<crate::KeresoAllapot>();
    proba.billentyuzik("Ctrl+F")?;
    assert_eq!(kereso.get_fokusz_keres(), 1, "a Ctrl+F nem ugrott a keresőbe");
    proba.billentyuzik("F3")?;
    assert_eq!(kereso.get_fokusz_keres(), 2, "az F3 nem ugrott a keresőbe");
    assert!(!proba.app.window().is_fullscreen());
    proba.billentyuzik("F11")?;
    assert!(proba.app.window().is_fullscreen(), "az F11 nem kapcsolt");
    proba.billentyuzik("F11")?;
    assert!(!proba.app.window().is_fullscreen(), "az F11 nem kapcsolt vissza");
    let kapcsolasok = Rc::new(Cell::new(0));
    let szamlalo = kapcsolasok.clone();
    proba
        .app
        .global::<crate::TulajdonsagAllapot>()
        .on_kapcsol(move || szamlalo.set(szamlalo.get() + 1));
    proba.billentyuzik("Ctrl+0")?;
    assert_eq!(kapcsolasok.get(), 1, "a Ctrl+0 nem kapcsolta a jobb fiókot");
    Ok(())
}
