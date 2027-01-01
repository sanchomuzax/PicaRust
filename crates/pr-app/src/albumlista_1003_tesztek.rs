use super::{AlbumLista, AlbumSor, AlbumSorTipus};
use std::collections::HashSet;

fn sor(azonosito: &str, nev: &str) -> AlbumSor {
    AlbumSor {
        token: azonosito.to_owned(),
        nev: Some(nev.to_owned()),
        tipus: AlbumSorTipus::Felhasznaloi,
        tagok: Vec::new(),
        tartalek: Vec::new(),
    }
}

#[test]
fn az_uj_album_sora_a_neve_szerinti_helyre_kerul() {
    let mut lista = AlbumLista {
        albumok: vec![sor("a1", "Alfa"), sor("z1", "Zsuzsa")],
        helyi_uresek: Vec::new(),
        rejtettek: HashSet::new(),
        sajat_rejtettek: HashSet::new(),
        rejtett_mappak: HashSet::new(),
        kepidok: std::sync::Arc::default(),
        kikapcsolt: Vec::new(),
    };
    lista.uj_ures_album("k1".to_owned(), Some("Közép".to_owned()));
    let nevek: Vec<&str> = lista
        .albumok()
        .iter()
        .filter_map(|sor| sor.nev.as_deref())
        .collect();
    assert_eq!(nevek, ["Alfa", "Közép", "Zsuzsa"]);
    lista.uj_ures_album("b1".to_owned(), Some("Béta".to_owned()));
    let nevek: Vec<&str> = lista
        .albumok()
        .iter()
        .filter_map(|sor| sor.nev.as_deref())
        .collect();
    assert_eq!(nevek, ["Alfa", "Béta", "Közép", "Zsuzsa"]);
    // Ugyanaz az azonosító nem kerül be kétszer.
    lista.uj_ures_album("k1".to_owned(), Some("Közép".to_owned()));
    assert_eq!(lista.albumok().len(), 4);
    // Azonos névnél az azonosító dönt. A név nélküli album a sor
    // végére megy, ahogy a PicasaPy sorrendjében is.
    lista.uj_ures_album("k0".to_owned(), Some("Közép".to_owned()));
    lista.uj_ures_album("c1".to_owned(), Some("cica".to_owned()));
    lista.uj_ures_album("n1".to_owned(), None);
    let sorrend: Vec<&str> = lista
        .albumok()
        .iter()
        .map(|sor| sor.token.as_str())
        .collect();
    assert_eq!(sorrend, ["a1", "b1", "c1", "k0", "k1", "z1", "n1"]);
}

#[test]
fn a_helyben_letrehozott_ures_album_az_ujraolvasast_is_tuleli() {
    let mut regi = AlbumLista::default();
    regi.uj_ures_album("k1".to_owned(), Some("Közép".to_owned()));
    // A létrehozás előtt indult olvasás még nem hozza az albumot.
    let olvasott = AlbumLista {
        albumok: vec![sor("a1", "Alfa")],
        ..AlbumLista::default()
    }
    .helyi_uresekkel(&regi);
    let sorrend: Vec<&str> = olvasott
        .albumok()
        .iter()
        .map(|sor| sor.token.as_str())
        .collect();
    assert_eq!(sorrend, ["a1", "k1"]);
    // A következő olvasás már hozza: a sor egyszer szerepel, és nem
    // marad helyi, így későbbi törlés után nem éled újra.
    let kesz = AlbumLista {
        albumok: vec![sor("a1", "Alfa"), sor("k1", "Közép")],
        ..AlbumLista::default()
    }
    .helyi_uresekkel(&olvasott);
    assert_eq!(kesz.albumok().len(), 2);
    let torolt = AlbumLista {
        albumok: vec![sor("a1", "Alfa")],
        ..AlbumLista::default()
    }
    .helyi_uresekkel(&kesz);
    assert_eq!(torolt.albumok().len(), 1);
}
