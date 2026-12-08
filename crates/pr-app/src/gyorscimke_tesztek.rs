//! A gyorscímke-modell tesztjei a futtatott PicasaPy-mérés (`tests/gyorscimke_meres.py`) ellen.
//!
//! Ahol a spec felülírja a PicasaPy-t, a várt érték a mért értékből képzett spec szerinti alak,
//! és a teszt azt is igazolja, hogy a mintákban az eltérés tényleg előfordul.

use super::szoveg;
use super::{
    Beallito, Cimkelista, Gyorscimkek, Iras, TaroltGyorscimkek, FOGLALT_HELYEK, GOMB_KORLAT,
    JELOLT_KORLAT, KULCS_FOGLALAS, KULCS_LEGUTOBBI, KULCS_MEZOK, KULCS_REGI_KITOLTES, MEZOK_SZAMA,
};

mod meres {
    include!("../tests/data/gyorscimke_meres.rs");
}

#[path = "gyorscimke_cimkelista_tesztek.rs"]
mod cimkelista_tesztek;
#[path = "gyorscimke_lemez_tesztek.rs"]
mod lemez_tesztek;
#[path = "gyorscimke_parbeszed_tesztek.rs"]
mod parbeszed_tesztek;

fn szovegek(lista: &[&str]) -> Vec<String> {
    lista.iter().map(|&elem| elem.to_owned()).collect()
}

fn konyvtar(kepek: &[&[&str]]) -> Vec<Vec<String>> {
    kepek.iter().map(|cimkek| szovegek(cimkek)).collect()
}

fn betoltve(
    mezok: &[&str],
    foglalas: Option<&str>,
    legutobbi: &[&str],
    regi_kitoltes: Option<&str>,
    kepek: &[Vec<String>],
) -> (Gyorscimkek, Vec<Iras>) {
    let mezok = szovegek(mezok);
    let legutobbi = szovegek(legutobbi);
    let tarolt = TaroltGyorscimkek {
        mezok: &mezok,
        foglalas,
        legutobbi: &legutobbi,
        regi_kitoltes,
    };
    Gyorscimkek::betolt(&tarolt, kepek.iter().map(Vec::as_slice))
}

/// A spec szerinti gombsor a PicasaPy mért gombjaiból: bekapcsolt Legutóbbiak mellett a két
/// felső hely a `recent0/1`, hiányzó előzménynél üres (a PicasaPy ott a kézi mezőt mutatja).
fn spec_gombok(picasapy: &[&str; 10], foglalt: bool, legutobbi: &[&str]) -> Vec<String> {
    picasapy
        .iter()
        .enumerate()
        .map(|(hely, &gomb)| {
            let ures = foglalt && hely < FOGLALT_HELYEK && hely >= legutobbi.len();
            if ures {
                String::new()
            } else {
                gomb.to_owned()
            }
        })
        .collect()
}

#[test]
fn a_betoltes_egyezik_a_meressel_a_spec_szerinti_gombokkal() {
    let mut spec_elteres = 0;
    for minta in meres::BETOLTES {
        let (allapot, irasok) = betoltve(minta.mezok, minta.foglalas, minta.legutobbi, None, &[]);
        let nev = minta.nev;
        assert!(irasok.is_empty(), "{nev}: {irasok:?}");
        assert_eq!(
            allapot.mezok().to_vec(),
            szovegek(&minta.vart_mezok),
            "{nev}"
        );
        assert_eq!(allapot.foglalt(), minta.vart_foglalt, "{nev}");
        assert_eq!(
            allapot.legutobbi().to_vec(),
            szovegek(minta.vart_legutobbi),
            "{nev}"
        );
        let vart = spec_gombok(&minta.vart_gombok, minta.vart_foglalt, minta.vart_legutobbi);
        spec_elteres += usize::from(vart != szovegek(&minta.vart_gombok));
        assert_eq!(allapot.gombok().to_vec(), vart, "{nev}");
    }
    assert!(
        spec_elteres > 0,
        "a spec szerinti eltérés egy mintában sem látszik"
    );
}

#[test]
fn a_foglalt_hely_elozmeny_nelkul_ures_es_a_kezi_mezo_megmarad() {
    let (allapot, _) = betoltve(&["m0", "m1", "m2"], None, &["r0"], None, &[]);
    assert_eq!(allapot.gombok()[..3], ["r0", "", "m2"]);
    assert_eq!(allapot.mezok()[..3], ["m0", "m1", "m2"]);
}

#[test]
fn a_legutobbiak_frissitese_egyezik_a_meressel() -> Result<(), String> {
    for minta in meres::ELOZMENY {
        let (allapot, _) = betoltve(&[], minta.foglalas, minta.legutobbi, None, &[]);
        let (uj, iras) = allapot.hozzaadas_utan(minta.cimke);
        let nev = minta.nev;
        assert_eq!(iras.is_some(), minta.vart_iras, "{nev}");
        let tarolt = match iras {
            Some(Iras::Legutobbi(lista)) => lista,
            None => szovegek(minta.legutobbi),
            Some(mas) => return Err(format!("{nev}: váratlan írás: {mas:?}")),
        };
        assert_eq!(tarolt, szovegek(minta.vart_tarolt), "{nev}");
        let latott = tarolt.len().min(FOGLALT_HELYEK);
        assert_eq!(uj.legutobbi(), &tarolt[..latott], "{nev}");
        assert_eq!(uj.mezok(), allapot.mezok(), "{nev}");
        assert_eq!(uj.foglalt(), allapot.foglalt(), "{nev}");
    }
    Ok(())
}

#[test]
fn a_regi_tartos_kitoltes_attelepitese_egyezik_a_meressel() -> Result<(), String> {
    let kepek = konyvtar(meres::MIGRACIO_KONYVTAR);
    for minta in meres::MIGRACIO {
        let (allapot, irasok) = betoltve(
            minta.mezok,
            minta.foglalas,
            minta.legutobbi,
            minta.regi,
            &kepek,
        );
        let nev = minta.nev;
        let mut tarolt = szovegek(minta.mezok);
        let mut regi_maradt = minta.regi.is_some();
        for iras in irasok {
            match iras {
                Iras::Mezok(lista) => tarolt = lista,
                Iras::RegiKitoltesTorlese => regi_maradt = false,
                mas => return Err(format!("{nev}: váratlan írás: {mas:?}")),
            }
        }
        assert_eq!(tarolt, szovegek(minta.vart_tarolt), "{nev}");
        assert_eq!(regi_maradt, minta.vart_regi_maradt, "{nev}");
        let vart = spec_gombok(&minta.vart_gombok, allapot.foglalt(), minta.legutobbi);
        assert_eq!(allapot.gombok().to_vec(), vart, "{nev}");
    }
    Ok(())
}

#[test]
fn a_konyvtarat_betolteskor_csak_a_regi_kapcsolo_attelepitese_olvassa() {
    let kepek = konyvtar(meres::MIGRACIO_KONYVTAR);
    for (regi_kitoltes, vart) in [(None, 0), (Some("false"), 0), (Some("true"), kepek.len())] {
        let tarolt = TaroltGyorscimkek {
            mezok: &[],
            foglalas: None,
            legutobbi: &[],
            regi_kitoltes,
        };
        let mut olvasott = 0;
        let _ = Gyorscimkek::betolt(
            &tarolt,
            kepek.iter().map(|cimkek| {
                olvasott += 1;
                cimkek.as_slice()
            }),
        );
        assert_eq!(olvasott, vart, "{regi_kitoltes:?}");
    }
}

#[test]
fn a_kulcsok_es_a_darabszamok_a_picasapy_es_a_spec_szerintiek() {
    assert_eq!((MEZOK_SZAMA, FOGLALT_HELYEK), (10, 2));
    assert_eq!((JELOLT_KORLAT, GOMB_KORLAT), (100, 10));
    let vart = [
        (Iras::Mezok(Vec::new()), "quickTags/labels", KULCS_MEZOK),
        (
            Iras::Foglalas(true),
            "quickTags/reserveRecentForTop2",
            KULCS_FOGLALAS,
        ),
        (
            Iras::Legutobbi(Vec::new()),
            "quickTags/recentKeywords",
            KULCS_LEGUTOBBI,
        ),
        (
            Iras::RegiKitoltesTorlese,
            "quickTags/autoFillFrequent",
            KULCS_REGI_KITOLTES,
        ),
    ];
    for (iras, kulcs, allando) in vart {
        assert_eq!(iras.kulcs(), kulcs);
        assert_eq!(allando, kulcs);
    }
}

#[test]
fn a_ket_parbeszed_feliratai_egyeznek_a_futtatott_qml_lel() -> Result<(), String> {
    assert_eq!(meres::FELIRATOK.len(), 11);
    for &(kulcs, mert) in meres::FELIRATOK {
        let modell = match kulcs {
            "beallito_cim" => Beallito::CIM,
            "beallito_foglalas" => Beallito::FOGLALAS_FELIRAT,
            "beallito_kitoltes" => Beallito::KITOLTES_FELIRAT,
            "beallito_utmutato" => Beallito::UTMUTATO,
            "lista_add" => Cimkelista::HOZZAADAS_FELIRAT,
            "lista_cim" => Cimkelista::CIM,
            "lista_done" => Cimkelista::KESZ_FELIRAT,
            "lista_fejlec" => Cimkelista::FEJLEC,
            "lista_irasvedett" => Cimkelista::IRASVEDETT_FIGYELMEZTETES,
            "lista_mezo" => Cimkelista::MEZO_FELIRAT,
            "lista_remove" => Cimkelista::ELTAVOLITAS_FELIRAT,
            mas => return Err(format!("ismeretlen felirat a mérésben: {mas}")),
        };
        assert_eq!(modell, mert, "{kulcs}");
    }
    Ok(())
}

#[test]
fn a_cimke_tisztitasa_egyezik_a_meressel() {
    for &(be, vart) in meres::TISZTITAS {
        assert_eq!(szoveg::tisztitott(be), vart, "{be:?}");
    }
}

#[test]
fn a_tisztitas_elvalasztoi_minden_jelre_egyeznek_a_meressel() {
    for jel in '\0'..=char::MAX {
        assert_eq!(
            jel == ',' || szoveg::python_ures(jel),
            meres::PYTHON_ELVALASZTOK.contains(&jel),
            "{jel:?}"
        );
    }
}

#[test]
fn a_betuhajtas_minden_jelre_a_python_casefold_ja() {
    let elteresek: Vec<String> = ('\0'..=char::MAX)
        .filter_map(|jel| {
            // a mért tábla jel szerint rendezett; ahol hallgat, a casefold a kisbetűsítés
            let vart = meres::CASEFOLD_ELTERESEK
                .binary_search_by_key(&jel, |&(mert, _)| mert)
                .ok()
                .and_then(|hely| meres::CASEFOLD_ELTERESEK.get(hely))
                .map_or_else(
                    || jel.to_lowercase().collect::<String>(),
                    |&(_, hajtott)| hajtott.to_owned(),
                );
            let kapott = szoveg::casefold(jel.encode_utf8(&mut [0; 4]));
            (kapott != vart).then(|| format!("{jel:?}: {kapott:?} (várt: {vart:?})"))
        })
        .collect();
    assert!(!meres::CASEFOLD_ELTERESEK.is_empty());
    assert!(elteresek.is_empty(), "{}", elteresek.join("\n"));
}

#[test]
fn a_qml_ures_szoveg_jelei_minden_jelre_egyeznek_a_meressel() {
    for jel in '\0'..=char::MAX {
        assert_eq!(
            szoveg::qml_ures(jel.encode_utf8(&mut [0; 4])),
            meres::QML_TRIM_JELEK.contains(&jel),
            "{jel:?}"
        );
    }
}
