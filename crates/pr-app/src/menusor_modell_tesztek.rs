//! A menüsor megjelenő feliratait és sorrendjét a modellhez hasonlítja.

use super::*;
use crate::menusor::{Fajta, Tetel};

fn mnemonik_nelkul_vart(felirat: &str) -> String {
    felirat.replace('&', "")
}

/// A modellből várt sorok: felirat és billentyűfelirat, az elválasztó üres pár.
fn vart_sorok(tetelek: &[Tetel]) -> Vec<(String, String)> {
    tetelek
        .iter()
        .filter(|t| !REJTETT.contains(&t.azonosito))
        .map(|t| {
            (
                mnemonik_nelkul_vart(&crate::programnev::felirat(t.magyar)),
                t.gyorsbillentyu.to_string(),
            )
        })
        .collect()
}

#[test]
fn a_savon_a_nyolc_fomenu_a_modell_sorrendjeben_latszik() -> Result<(), String> {
    let proba = Proba::uj()?;
    let latott: Vec<&str> = proba.cimek.iter().map(|c| c.felirat.as_str()).collect();
    assert_eq!(
        latott,
        [
            "Fájl",
            "Szerkesztés",
            "Nézet",
            "Mappa",
            "Kép",
            "Létrehozás",
            "Eszközök",
            "Súgó"
        ]
    );
    let vart: Vec<String> = fomenuk()
        .iter()
        .map(|m| mnemonik_nelkul_vart(m.magyar))
        .collect();
    assert_eq!(latott, vart);
    // balról jobbra, egy sorban
    assert!(proba.cimek.windows(2).all(|p| p[0].x < p[1].x));
    Ok(())
}

/// A panel kirajzolt sorai egyeznek a modellel; az almenüket valódi kattintás nyitja.
fn panelt_ellenoriz(
    proba: &Proba,
    sorok: &[Rajzolt],
    tetelek: &[Tetel],
    utvonal: &str,
) -> Result<usize, String> {
    let latott: Vec<(String, String)> = sorok
        .iter()
        .map(|r| (r.felirat.clone(), r.billentyu.clone()))
        .collect();
    assert_eq!(latott, vart_sorok(tetelek), "{utvonal}");
    assert!(
        sorok.windows(2).all(|p| p[0].y < p[1].y),
        "{utvonal}: a sorok nem egymás alatt állnak"
    );
    assert!(
        sorok
            .iter()
            .all(|r| r.x >= 0.0 && r.x + r.szelesseg <= SZELES as f32 + 0.5),
        "{utvonal}: a panel kilóg az ablakból"
    );
    assert!(
        sorok
            .iter()
            .all(|r| r.y >= 0.0 && r.y + r.magassag <= MAGAS as f32 + 0.5),
        "{utvonal}: a panel alja kilóg az ablakból"
    );

    let mut ellenorzott = sorok.len();
    let lathatok = tetelek.iter().filter(|t| !REJTETT.contains(&t.azonosito));
    for (sor, tetel) in sorok.iter().zip(lathatok) {
        if tetel.fajta != Fajta::Almenu {
            continue;
        }
        let panel = proba.tetel(sor.panel, sor.sor)?.almenu;
        assert!(panel >= 0, "{utvonal}: {} nem almenü", tetel.magyar);
        proba.al_almenut_bezar();
        proba.rajzoltak.borrow_mut().clear();
        proba.sorra_kattint(sor);
        let alsorok = proba.panel_sorai(panel);
        ellenorzott += panelt_ellenoriz(
            proba,
            &alsorok,
            tetel.gyerekek,
            &format!("{utvonal} > {}", tetel.magyar),
        )?;
    }
    Ok(ellenorzott)
}

#[test]
fn minden_menu_es_almenu_a_modell_feliratait_es_sorrendjet_mutatja() -> Result<(), String> {
    let proba = Proba::uj()?;
    let mut ellenorzott = 0;
    for (sorszam, menu) in fomenuk().iter().enumerate() {
        let sorok = proba.menut_nyit(sorszam)?;
        if menu.azonosito == "menuView" {
            let mut vart = menu.gyerekek.to_vec();
            let Some(jelszopont) = crate::helyimenu::keres("collectionMenuPassword") else {
                return Err("a gyűjtemény helyi menüje nem tartalmazza a jelszókezelőt".into());
            };
            let jelszopont = jelszopont.tetel;
            let jelszo_menu = Tetel {
                azonosito: "menuViewHiddenPassword",
                angol: jelszopont.angol,
                magyar: jelszopont.magyar,
                ..crate::menusor::ALAP
            };
            let Some(rejtett) = vart
                .iter()
                .position(|tetel| tetel.azonosito == "menuViewHidden")
            else {
                return Err("a Nézet menü nem tartalmazza a rejtett képek kapcsolóját".into());
            };
            vart.insert(rejtett + 1, jelszo_menu);
            ellenorzott += panelt_ellenoriz(&proba, &sorok, &vart, menu.magyar)?;
        } else {
            ellenorzott += panelt_ellenoriz(&proba, &sorok, menu.gyerekek, menu.magyar)?;
        }
    }
    // a teljes fa: főmenük és rejtett tételek (és a dinamikus sablon) nélkül
    let vart = bejar()
        .iter()
        .filter(|h| h.szint > 0)
        .filter(|h| !REJTETT.contains(&h.tetel.azonosito) && h.tetel.azonosito != "menuLanguage")
        .count()
        + 1; // a Nézet menü külön beszúrt rejtettjelszó-kezelője nincs a statikus menüfában
    assert_eq!(ellenorzott, vart);
    Ok(())
}
