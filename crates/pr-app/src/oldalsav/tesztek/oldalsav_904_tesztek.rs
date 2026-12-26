//! A saját gyűjtemények sorai az oldalsáv modelljében (#904).

use super::*;
use crate::gyujtemeny_lista;

fn modell() -> OldalsavModell {
    OldalsavModell::uj(
        &TaroltBeallitas::default(),
        RendszerMappak::default(),
        Vec::new(),
    )
}

fn rendezesi_sor(nev: &str, ut: &str, kategoria: Option<&str>) -> MappaRendezesiSor {
    MappaRendezesiSor {
        nev: nev.to_owned(),
        ut: ut.to_owned(),
        kategoria: kategoria.map(str::to_owned),
        kep_db: 1,
        datum: None,
        osszmeret: 1,
        utolso_valtozas: 1,
    }
}

#[test]
fn gyujtemeny_904_fejlecek_darabszammal_es_nev_szerinti_sorokkal() {
    let mut modell = modell();
    modell.frissit_adatok(vec![
        rendezesi_sor("sima", "/keptar/sima", None),
        rendezesi_sor("z-kep", "/keptar/z", Some("Zeta")),
        rendezesi_sor("a-kep", "/keptar/a", Some("Alfa")),
    ]);

    let sorok = modell.slint_elemek(&HashMap::new());
    let fejlecek: Vec<_> = sorok
        .iter()
        .filter(|sor| sor.fajta == "collection")
        .map(|sor| (sor.nev.to_string(), sor.db))
        .collect();
    assert_eq!(fejlecek, [("Alfa".to_owned(), 1), ("Zeta".to_owned(), 1)]);
    for (nev, ut) in [("a-kep", "/keptar/a"), ("z-kep", "/keptar/z")] {
        assert!(sorok.iter().any(|sor| {
            sor.fajta == "folder" && sor.gyujtemenyben && sor.nev == nev && sor.ut == ut
        }));
    }
    // a besorolás nélküli mappa a Mappák alatt marad
    assert!(sorok
        .iter()
        .any(|sor| sor.ut == "/keptar/sima" && !sor.gyujtemenyben));
}

#[test]
fn gyujtemeny_904_a_tarolt_sorrend_csukott_allapot_es_ures_gyujtemeny_megmarad() {
    let mut modell = modell();
    modell.gyujtemenyek_betoltese("10Zeta|10Alfa|00Üres");
    modell.frissit_adatok(vec![
        rendezesi_sor("z-kep", "/keptar/z", Some("Zeta")),
        rendezesi_sor("a-kep", "/keptar/a", Some("Alfa")),
    ]);

    let sorok = modell.slint_elemek(&HashMap::new());
    let fejlecek: Vec<_> = sorok
        .iter()
        .filter(|sor| sor.fajta == "collection")
        .map(|sor| (sor.nev.to_string(), sor.kibontva, sor.db))
        .collect();
    assert_eq!(
        fejlecek,
        [
            ("Zeta".to_owned(), false, 1),
            ("Alfa".to_owned(), false, 1),
            ("Üres".to_owned(), true, 0),
        ]
    );
    assert!(!sorok.iter().any(|sor| sor.fajta == "folder"));
    assert_eq!(
        gyujtemeny_lista::kodol(modell.gyujtemenyek()),
        "10Zeta|10Alfa|00Üres"
    );
}

#[test]
fn gyujtemeny_904_a_bezart_gyujtemeny_mappai_zartak_de_a_listaban_maradnak() {
    let mut modell = modell();
    modell.gyujtemenyek_betoltese("01Zárt|00Nyitott");
    modell.frissit_adatok(vec![
        rendezesi_sor("zart", "/keptar/zart", Some("Zárt")),
        rendezesi_sor("nyitott", "/keptar/nyitott", Some("Nyitott")),
    ]);

    assert_eq!(
        modell.zart_mappak(),
        std::collections::HashSet::from([std::path::PathBuf::from("/keptar/zart")])
    );
    let sorok = modell.slint_elemek(&HashMap::new());
    let fejlecek: Vec<_> = sorok
        .iter()
        .filter(|sor| sor.fajta == "collection")
        .map(|sor| (sor.nev.to_string(), sor.bezart))
        .collect();
    assert_eq!(
        fejlecek,
        [("Zárt".to_owned(), true), ("Nyitott".to_owned(), false)]
    );
    assert!(sorok.iter().any(|sor| sor.ut == "/keptar/zart"));
    // a másik bezárása után egyetlen képes mappa sem maradna
    assert!(modell.zaras_mindent_elrejt("Nyitott"));
    assert!(!modell.zaras_mindent_elrejt("Zárt"));
}
