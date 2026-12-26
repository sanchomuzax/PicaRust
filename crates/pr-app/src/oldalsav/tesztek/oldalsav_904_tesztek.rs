use super::*;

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
fn a_sajat_gyujtemenyek_fejlecekkel_darabszammal_es_sorokkal_jelennek_meg() {
    let mut modell = OldalsavModell::uj(
        &TaroltBeallitas::default(),
        RendszerMappak::default(),
        Vec::new(),
    );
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
    assert!(sorok.iter().any(|sor| {
        sor.fajta == "folder" && sor.nev == "a-kep" && sor.ut == "/keptar/a"
    }));
    assert!(sorok.iter().any(|sor| {
        sor.fajta == "folder" && sor.nev == "z-kep" && sor.ut == "/keptar/z"
    }));
}

#[test]
fn az_osszecsukott_gyujtemenyek_tartosan_beolvashatok_es_rendezve_menthetok() {
    let mut modell = OldalsavModell::uj(
        &TaroltBeallitas::default(),
        RendszerMappak::default(),
        Vec::new(),
    );
    modell.gyujtemeny_sorrend_betoltese("Zeta\nAlfa");
    modell.frissit_adatok(vec![
        rendezesi_sor("z-kep", "/keptar/z", Some("Zeta")),
        rendezesi_sor("a-kep", "/keptar/a", Some("Alfa")),
    ]);

    modell.osszecsukott_gyujtemenyek_betoltese("Zeta\nAlfa");
    let csukott = modell.slint_elemek(&HashMap::new());
    assert_eq!(
        csukott
            .iter()
            .filter(|sor| sor.fajta == "collection" && !sor.kibontva)
            .map(|sor| sor.nev.to_string())
            .collect::<Vec<_>>(),
        ["Zeta", "Alfa"]
    );
    assert!(!csukott.iter().any(|sor| sor.fajta == "folder"));
    assert_eq!(modell.gyujtemeny_sorrend_mentese(), "Zeta\nAlfa");
    assert_eq!(modell.osszecsukott_gyujtemenyek_mentese(), "Zeta\nAlfa");
}
