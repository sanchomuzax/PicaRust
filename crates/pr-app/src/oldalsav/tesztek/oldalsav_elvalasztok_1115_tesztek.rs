//! Az év- és hónapelválasztó csoportfejlécek közvetlen próbái (#7364, #1115).

use super::super::elvalasztok::lapos;
use super::*;
use crate::mappalista_nezet::RendezesMod;

fn mappa_sor(nev: &str, datum: Option<&str>, utolso_valtozas: i128) -> MappaRendezesiSor {
    MappaRendezesiSor {
        nev: nev.to_owned(),
        ut: format!("/keptar/{nev}"),
        datum: datum.map(str::to_owned),
        kep_db: 1,
        osszmeret: 1,
        utolso_valtozas,
        kategoria: None,
    }
}

#[test]
fn az_elso_mappasornal_nincs_fejlec_evvaltaskor_es_honapvaltaskor_van_7364_1115() {
    let sorok = vec![
        mappa_sor("a", Some("2025-11-10"), 1),
        mappa_sor("b", Some("2025-05-02"), 2),
        mappa_sor("c", Some("2024-08-19"), 3),
        mappa_sor("d", None, 4),
    ];

    // Évváltásnál az első sor előtt nincs csoportfejléc, 2024 előtt viszont igen.
    let ev_sorok = lapos(RendezesMod::Date, &sorok);
    assert_eq!(ev_sorok[0].fajta, "folder", "az első sor mindig mappa");
    assert_eq!(ev_sorok[0].nev, "a");
    assert_eq!(ev_sorok[1].fajta, "folder", "azonos évnél nincs elválasztó");
    assert_eq!(ev_sorok[1].nev, "b");
    assert_eq!(ev_sorok[2].fajta, "year");
    assert_eq!(ev_sorok[2].nev, "2024");
    assert_eq!(ev_sorok[3].fajta, "folder");
    assert_eq!(ev_sorok[4].fajta, "folder");

    // Frissítés szerinti rendezésben az első sor fejléc nélküli, hónapváltáskor hónapfejléc jön.
    let nov_mp: i128 = 1_762_000_000 * 1_000_000_000;
    let okt_mp: i128 = 1_760_000_000 * 1_000_000_000;
    let ho_sorok = vec![
        mappa_sor("ho1", None, nov_mp),
        mappa_sor("ho2", None, okt_mp),
    ];
    let ho_kimenet = lapos(RendezesMod::Changed, &ho_sorok);
    assert_eq!(ho_kimenet[0].fajta, "folder");
    assert_eq!(ho_kimenet[1].fajta, "year");
    assert_eq!(ho_kimenet[1].nev, "Frissítve Október 2025");
    assert_eq!(ho_kimenet[2].fajta, "folder");

    // Modell integráció: a dátum szerinti rendezésben is az első sor fejléc nélkül áll.
    let mut m = OldalsavModell::uj(
        &TaroltBeallitas {
            rendezes: Some("date"),
            ..TaroltBeallitas::default()
        },
        RendszerMappak::default(),
        Vec::new(),
    );
    m.frissit_adatok(sorok);
    let elemek = m.slint_elemek(&HashMap::new());
    assert_eq!(elemek[0].fajta, "folder");
    assert!(elemek.iter().any(|e| e.fajta == "year" && e.nev == "2024"));
}
