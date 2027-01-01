use std::collections::HashSet;
use std::path::PathBuf;
use std::sync::Arc;

use super::*;
use crate::feladat::Sorban;
use crate::tipusok::{Foto, Mappa};
use pr_scan::Valtozasok;
use pr_thumbs::belyegkep::Pixelek;
use slint::Model;

fn mappa(nev: &str, fotok: &[&str]) -> Mappa {
    Mappa {
        ut: nev.into(),
        nev: nev.to_string(),
        fotok: fotok
            .iter()
            .map(|foto| Foto {
                ut: PathBuf::from(nev).join(foto),
                meret: 1,
                mtime_ns: 1,
            })
            .collect(),
    }
}

fn utak(utak: &[&str]) -> Option<HashSet<PathBuf>> {
    Some(utak.iter().map(PathBuf::from).collect())
}

#[test]
fn az_elrejtett_mappa_csak_a_kozvetlen_kepeit_rejti_el() {
    let mut allapot = allapot();
    allapot.hozzaad(mappa("a/b", &["gyerek.jpg"]), 1);
    let mappak = [PathBuf::from("a")].into();

    let (rejtettek, sajat) = allapot.rejtett_utakat_mappa_alapjan(&mappak);

    assert_eq!(
        rejtettek,
        ["a/1", "a/2", "a/3"]
            .into_iter()
            .map(PathBuf::from)
            .collect()
    );
    assert!(sajat.is_empty());
}

#[test]
fn mappa_l3l4_album_nezetbol_az_elotte_rejtett_mappa_is_megmarad() {
    let mut allapot = Allapot::uj(1, Arc::new(Sorban::uj()));
    allapot.hozzaad(mappa("rejtett", &["korabbi.jpg"]), 1);
    allapot.hozzaad(mappa("album", &["album.jpg"]), 1);
    let regi = PathBuf::from("rejtett/korabbi.jpg");
    allapot.rejtett_adatok_beallit([regi.clone()].into(), HashSet::new());
    allapot.rejtett_mappak_beallit([PathBuf::from("rejtett")].into());
    allapot.alkalmaz_valtozasok(&[mappa("album", &["album.jpg"])], &Valtozasok::default());

    let uj_mappak = [PathBuf::from("rejtett"), PathBuf::from("album")].into();
    let (rejtettek, sajat) = allapot.rejtett_utakat_mappa_alapjan(&uj_mappak);

    assert_eq!(rejtettek, [regi, PathBuf::from("album/album.jpg")].into());
    assert!(sajat.is_empty());
}

/// Három mappa, két oszlop: az azonosítók 0..=2, 3, 4..=5.
fn allapot() -> Allapot {
    let mut allapot = Allapot::uj(2, Arc::new(Sorban::uj()));
    for m in [
        mappa("a", &["1", "2", "3"]),
        mappa("b", &["4"]),
        mappa("c", &["5", "6"]),
    ] {
        let db = m.fotok.len();
        allapot.hozzaad(m, db);
    }
    allapot
}

/// A rács sorai úgy, ahogy a felület megkapja: fejléc címmel, képsor azonosítókkal.
fn sorok(allapot: &mut Allapot) -> Vec<String> {
    (0..allapot.sorok.len())
        .filter_map(|i| allapot.sor_adat(i))
        .map(|sor| {
            if sor.fejlec {
                return sor.cim.to_string();
            }
            (0..sor.cellak.row_count())
                .filter_map(|c| sor.cellak.row_data(c))
                .map(|cella| cella.id.to_string())
                .collect::<Vec<_>>()
                .join(" ")
        })
        .collect()
}

#[test]
fn a_fejlecsor_a_mappa_nevet_datumat_es_a_csoportkozt_viszi() {
    let mut allapot = allapot();
    let datum = (PathBuf::from("b"), "2026. január 2., péntek".to_owned());
    let datumok: std::collections::HashMap<_, _> = [datum].into_iter().collect();
    let fejlec_b = allapot.datumok_beallit(datumok.clone());
    assert_eq!(fejlec_b.len(), 1);
    assert!(allapot.datumok_beallit(datumok).is_empty());
    let sorok: Vec<_> = (0..allapot.sorok.len())
        .filter_map(|i| allapot.sor_adat(i))
        .collect();
    let fejlecek: Vec<(String, String)> = sorok
        .iter()
        .filter(|sor| sor.fejlec)
        .map(|sor| (sor.nev.to_string(), sor.datum.to_string()))
        .collect();
    assert_eq!(
        fejlecek,
        [
            ("a".to_owned(), String::new()),
            ("b".to_owned(), "2026. január 2., péntek".to_owned()),
            ("c".to_owned(), String::new()),
        ]
    );
    // térköz csak a következő fejléc előtti sor alatt van, a lista végén nincs
    let kozok: Vec<bool> = sorok.iter().map(|sor| sor.koz).collect();
    let vart: Vec<bool> = (0..sorok.len())
        .map(|i| sorok.get(i + 1).is_some_and(|sor| sor.fejlec))
        .collect();
    assert_eq!(kozok, vart);
    assert_eq!(kozok.iter().filter(|koz| **koz).count(), 2);
}

#[test]
fn a_szurt_racs_a_talalatokat_mappankent_mutatja_az_ures_mappat_elhagyja() {
    let mut allapot = allapot();
    allapot.szurd(utak(&["a/1", "a/3", "c/6"]));

    assert_eq!(sorok(&mut allapot), ["a (2)", "0 2", "c (1)", "5"]);
    assert_eq!(allapot.lathato_db(), 3);
    // a fejléc sorszáma a mappáé marad: az oldalsávról ugrás a helyes mappára visz
    assert_eq!(elrendezes::mappa_sora(&allapot.sorok, 2), Some(2));
    assert_eq!(elrendezes::mappa_sora(&allapot.sorok, 1), None);

    allapot.szurd(None);
    assert_eq!(
        sorok(&mut allapot),
        ["a (3)", "0 1", "2", "b (1)", "3", "c (2)", "4 5"]
    );
    assert_eq!(allapot.lathato_db(), 6);
}

#[test]
fn a_belyegkep_a_szurt_racs_soraba_erkezik_a_rejtett_kep_nem_frissit_sort() {
    let mut allapot = allapot();
    allapot.szurd(utak(&["c/6"]));
    let kep = || {
        Some(Pixelek {
            szel: 1,
            mag: 1,
            rgb: vec![0; 3],
        })
    };
    let lathato = allapot.fotok[5].clone();
    let rejtett = allapot.fotok[0].clone();

    assert_eq!(allapot.kep_erkezett(5, &lathato, kep()), Some(1));
    assert_eq!(allapot.kep_erkezett(0, &rejtett, kep()), None);
}

#[test]
fn szurt_racsban_a_kijeloles_a_kep_latszo_sorat_frissiti() {
    let mut allapot = allapot();
    allapot.szurd(utak(&["c/6"]));

    // az 5-ös azonosítójú kép a szűrt rács 0. helye, az 1. sorban
    assert_eq!(allapot.kijeloles_frissit(&[5]), [1]);
    // a rejtett kép egyetlen sort sem érint
    assert_eq!(allapot.kijeloles_frissit(&[5, 0]), Vec::<usize>::new());
}

#[test]
fn a_szures_az_atrendezest_es_a_mappavaltozast_is_tuleli() {
    let mut allapot = allapot();
    allapot.szurd(utak(&["a/1", "a/2", "a/3", "c/5"]));

    allapot.atrendez(4, 0);
    assert_eq!(sorok(&mut allapot), ["a (3)", "0 1 2", "c (1)", "4"]);

    // új kép kerül az elejére: a szűrés útvonal szerint követi a képeket
    allapot.alkalmaz_valtozasok(
        &[mappa("a", &["0", "1", "2", "3"]), mappa("c", &["5"])],
        &Valtozasok::default(),
    );
    assert_eq!(sorok(&mut allapot), ["a (3)", "1 2 3", "c (1)", "4"]);
}

/// A nézett kép törlése után a következő látszó kép jön, a rejtett sosem (#718).
#[test]
fn a_nezett_kep_torlese_utan_nem_rejtett_kep_kovetkezik() {
    let mut allapot = allapot();
    allapot.rejtettek_beallit([PathBuf::from("a/2"), PathBuf::from("c/6")].into());
    allapot.nezett = Some(0);
    let mappak = [mappa("a", &["2", "3"]), mappa("b", &["4"])];
    let utolso = mappa("c", &["5", "6"]);
    let ujak = [&mappak[..], &[utolso][..]].concat();
    allapot.alkalmaz_valtozasok(&ujak, &Valtozasok::default());
    let nezett = |allapot: &Allapot| {
        let foto = allapot.nezett.and_then(|id| allapot.fotok.get(id));
        foto.map(|foto| foto.ut.clone())
    };
    assert_eq!(nezett(&allapot), Some(PathBuf::from("a/3")));

    // az utolsó látszó kép után csak rejtett áll: nincs mire lépni
    allapot.nezett = Some(3);
    assert_eq!(nezett(&allapot), Some(PathBuf::from("c/5")));
    let ujak = [&mappak[..], &[mappa("c", &["6"])][..]].concat();
    allapot.alkalmaz_valtozasok(&ujak, &Valtozasok::default());
    assert_eq!(nezett(&allapot), None);
    assert_eq!(allapot.nezo_horgony(), None);
}

/// Az elrejtett nézett kép horgonya a könyvtár változása után is ugyanaz a kép; a nagy kép
/// akkor vált rá, ha a horgony sorszáma eltolódik (futó PicasaPy-ban mérve, #718).
#[test]
fn az_elrejtett_nezett_kep_horgonya_koveti_a_konyvtar_valtozasat() {
    let mut allapot = allapot();
    allapot.nezett = Some(1);
    allapot.nezo_helyet_jegyez();
    allapot.rejtettek_beallit([PathBuf::from("a/2")].into());
    assert_eq!(allapot.nezo_horgony(), Some(2));

    // a horgony mögé érkező kép nem cseréli le a nézettet
    let vegen = [
        mappa("a", &["1", "2", "3"]),
        mappa("b", &["4"]),
        mappa("c", &["5", "6", "7"]),
    ];
    allapot.alkalmaz_valtozasok(&vegen, &Valtozasok::default());
    assert_eq!(allapot.nezett, Some(1), "a nézett kép nem változik");

    // elé érkezve a horgony sorszáma eltolódik: a horgonykép lesz a nézett
    let elol = [
        mappa("a", &["0", "1", "2", "3"]),
        mappa("b", &["4"]),
        mappa("c", &["5", "6", "7"]),
    ];
    allapot.alkalmaz_valtozasok(&elol, &Valtozasok::default());
    assert_eq!(allapot.nezett, Some(3), "a horgonykép a nézett");
    assert_eq!(
        allapot.nezo_horgony(),
        Some(3),
        "a horgony másik képre ugrott"
    );
}

/// Szűretlen rácsban a horgony mindig a nézett kép, a könyvtár változása után is: erre hat a
/// törlés és ezt írja az állapotsor (#718).
#[test]
fn szuretlen_racsban_a_horgony_a_konyvtar_valtozasa_utan_is_a_nezett_kep() {
    let mut allapot = allapot();
    allapot.nezett = Some(1);
    allapot.nezo_helyet_jegyez();
    allapot.alkalmaz_valtozasok(
        &[
            mappa("a", &["0", "1", "2", "3"]),
            mappa("b", &["4"]),
            mappa("c", &["5", "6"]),
        ],
        &Valtozasok::default(),
    );
    assert_eq!(allapot.nezett, Some(2), "a nézett kép ugyanaz a fotó");
    assert_eq!(allapot.nezo_horgony(), Some(2), "a horgony elavult helyen");
}

#[test]
fn a_racs_szurt_es_a_talalatok_rejtettekkel_egyutt_helyesen_szur() {
    let mut allapot = allapot();
    assert!(!allapot.racs_szurt());

    let rejtettek: HashSet<PathBuf> = [PathBuf::from("a/2"), PathBuf::from("b/4")].into();
    let valtozat_elotti = allapot.valtozat;
    allapot.rejtettek_beallit(rejtettek.clone());
    assert!(allapot.valtozat > valtozat_elotti);
    let valtozat_ism = allapot.valtozat;
    allapot.rejtettek_beallit(rejtettek);
    assert_eq!(allapot.valtozat, valtozat_ism);

    // Rejtettek elrejtve, keresés nélkül.
    assert!(allapot.racs_szurt());
    assert!(!allapot.szurt());
    assert_eq!(sorok(&mut allapot), ["a (2)", "0 2", "c (2)", "4 5"]);

    // Keresés és rejtettek szűrése együtt.
    allapot.szurd(utak(&["a/1", "a/2", "b/4", "c/5"]));
    assert!(allapot.racs_szurt());
    assert!(allapot.szurt());
    assert_eq!(sorok(&mut allapot), ["a (1)", "0", "c (1)", "4"]);

    // Rejtettek bekapcsolása a keresés mellett is láthatóvá teszi őket.
    allapot.rejtettek_latszanak(true);
    assert!(allapot.racs_szurt());
    assert_eq!(
        sorok(&mut allapot),
        ["a (2)", "0 1", "b (1)", "3", "c (1)", "4"]
    );

    // Keresés törlése + rejtettek látszanak -> teljes, szűretlen rács.
    allapot.szurd(None);
    assert!(!allapot.racs_szurt());
    assert!(!allapot.szurt());
    assert_eq!(allapot.lathato_db(), 6);
}

/// Csak a kikapcsolt csoport képe marad ki a rácsból: a kiterjesztés nélküli és a
/// JPEG-kép kikapcsolt PNG mellett is látszik, a fejléc a látszókat számolja (#1003).
#[test]
fn a_kikapcsolt_csoport_csak_a_sajat_tipusat_rejti_el_1003() {
    let mut allapot = Allapot::uj(2, Arc::new(Sorban::uj()));
    allapot.hozzaad(mappa("a", &["1", "2.jpg", "3.png"]), 3);

    allapot.fajltipusok_beallit(vec![pr_scan::fajltipusok::Csoport::Png]);

    assert_eq!(sorok(&mut allapot), ["a (2)", "0 1"]);
    assert_eq!(allapot.lathato_db(), 2);
}
