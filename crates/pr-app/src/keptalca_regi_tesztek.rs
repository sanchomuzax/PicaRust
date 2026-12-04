//! A régóta tartott elemek felkínált ürítése: a spec 4.2 kérdése a 13. szabályával (#278).

use super::tesztek::{foto, semleges_lepesek, tartott_es_tukrozott_talca, valtoztato_lepesek};
use super::*;

fn regi_kerdes() -> TalcaParancs {
    TalcaParancs::RegiElemekUritesKeres {
        kerdes_angol: REGI_ELEMEK_URITES_KERDES_ANGOL,
        kerdes_magyar: REGI_ELEMEK_URITES_KERDES_MAGYAR,
        igen_angol: REGI_ELEMEK_URITES_IGEN_ANGOL,
        igen_magyar: REGI_ELEMEK_URITES_IGEN_MAGYAR,
        nem_angol: REGI_ELEMEK_URITES_NEM_ANGOL,
        nem_magyar: REGI_ELEMEK_URITES_NEM_MAGYAR,
    }
}

fn kuld(talca: &mut KepTalca, muvelet: TalcaMuvelet) -> Option<TalcaParancs> {
    talca.vegrehajt(muvelet, &TalcaKontextus::default())
}

fn ellenoriz(talca: &mut KepTalca) -> Option<TalcaParancs> {
    kuld(talca, TalcaMuvelet::RegiElemekEllenorzese)
}

fn igen(talca: &mut KepTalca) -> Option<TalcaParancs> {
    kuld(talca, TalcaMuvelet::RegiElemekUritesMegerosites)
}

fn nem(talca: &mut KepTalca) -> Option<TalcaParancs> {
    kuld(talca, TalcaMuvelet::RegiElemekUritesMellozese)
}

fn eltavolitva(fotok: &[&TalcaFoto]) -> Option<TalcaParancs> {
    Some(TalcaParancs::RegiElemekEltavolitva {
        utak: fotok.iter().map(|foto| foto.ut.clone()).collect(),
    })
}

/// `[a: régi megtartott, b: tükör]` tálca, függő 4.2 kérdéssel.
fn fuggo_regi_kerdes() -> KepTalca {
    let mut talca = KepTalca::uj();
    talca.megtart(&[foto("a.jpg", false)]);
    assert_eq!(ellenoriz(&mut talca), None);
    talca.kijeloles_valtozik(&[foto("b.jpg", false)]);
    assert_eq!(ellenoriz(&mut talca), Some(regi_kerdes()));
    assert_eq!(talca.utak(), tartott_es_tukrozott_talca().utak());
    talca
}

#[test]
fn a_regi_elemek_kerdese_novekedeskor_jelenik_meg_es_a_mellozes_mindent_megtart() {
    let [a, b, c] = ["a.jpg", "b.jpg", "c.jpg"].map(|nev| foto(nev, false));
    let mut talca = KepTalca::uj();
    assert_eq!(ellenoriz(&mut talca), None);

    // Az első növekedés előtt semmi nem volt bent: nincs mit felkínálni.
    talca.megtart(&[a.clone(), b.clone()]);
    assert_eq!(ellenoriz(&mut talca), None);
    assert!(!talca.regi_elemek_urites_fuggoben());
    // Nem nőtt: nincs kérdés.
    assert_eq!(ellenoriz(&mut talca), None);

    talca.megtart(std::slice::from_ref(&c));
    assert_eq!(ellenoriz(&mut talca), Some(regi_kerdes()));
    assert!(talca.regi_elemek_urites_fuggoben());
    assert_eq!(talca.darab(), 3);

    assert_eq!(
        nem(&mut talca),
        Some(TalcaParancs::RegiElemekUritesMellozve)
    );
    assert!(!talca.regi_elemek_urites_fuggoben());
    assert_eq!(talca.utak(), vec![a.ut, b.ut, c.ut]);
    let utana = talca.clone();
    assert_eq!(igen(&mut talca), None);
    assert_eq!(nem(&mut talca), None);
    assert_eq!(talca, utana);
    // A küszöb a kérdéskori darabszám: növekedés nélkül nincs újabb kérdés.
    assert_eq!(ellenoriz(&mut talca), None);
}

#[test]
fn a_regi_elemek_igen_aga_csak_a_novekedes_elott_is_tartott_fel_nem_hasznalt_elemet_veszi_ki() {
    let [a, u, m, n, o, p] =
        ["a.jpg", "u.jpg", "m.jpg", "n.jpg", "o.jpg", "p.jpg"].map(|nev| foto(nev, false));
    let mut talca = KepTalca::uj();
    talca.megtart(&[a.clone(), u.clone()]);
    talca.felhasznalt_beallit(std::slice::from_ref(&u.ut), true);
    talca.kijeloles_valtozik(std::slice::from_ref(&m));
    assert_eq!(ellenoriz(&mut talca), None);

    talca.megtart(std::slice::from_ref(&n));
    assert_eq!(ellenoriz(&mut talca), Some(regi_kerdes()));
    // `u` kizárt (felhasznált), `m` csak a kijelölés tükre, `n` maga a növekedés.
    assert_eq!(igen(&mut talca), eltavolitva(&[&a]));
    assert!(!talca.regi_elemek_urites_fuggoben());
    assert_eq!(talca.utak(), vec![u.ut.clone(), m.ut.clone(), n.ut.clone()]);
    assert_eq!(igen(&mut talca), None);

    // A küszöb a kérdéskori 3 marad (spec 13., `0x00571f97`): 3-ra visszanőve nincs kérdés.
    talca.megtart(std::slice::from_ref(&o));
    assert_eq!(ellenoriz(&mut talca), None);
    talca.megtart(std::slice::from_ref(&p));
    assert_eq!(ellenoriz(&mut talca), Some(regi_kerdes()));
    assert_eq!(igen(&mut talca), eltavolitva(&[&n, &o]));
    assert_eq!(talca.utak(), vec![u.ut, m.ut, p.ut]);
}

#[test]
fn a_regi_szellemelem_is_kikerul_a_talcarol() {
    let a = foto("a.jpg", false);
    let b = foto("b.jpg", false);
    let mut talca = KepTalca::uj();
    talca.megtart(std::slice::from_ref(&a));
    assert_eq!(ellenoriz(&mut talca), None);
    assert!(talca.kep_torlese(&a.ut));
    talca.megtart(std::slice::from_ref(&b));
    assert_eq!(ellenoriz(&mut talca), Some(regi_kerdes()));
    assert_eq!(igen(&mut talca), eltavolitva(&[&a]));
    assert_eq!(talca.darab(), 1);
    assert_eq!(talca.utak(), vec![b.ut]);
}

#[test]
fn csak_a_kijeloles_tukrenek_novekedese_nem_kinal_urites() {
    let a = foto("a.jpg", false);
    let b = foto("b.jpg", false);
    let mut talca = KepTalca::uj();
    talca.kijeloles_valtozik(std::slice::from_ref(&a));
    assert_eq!(ellenoriz(&mut talca), None);
    talca.kijeloles_valtozik(&[a, b]);
    assert_eq!(ellenoriz(&mut talca), None);
    assert!(!talca.regi_elemek_urites_fuggoben());
}

#[test]
fn a_fuggo_regi_elemes_kerdes_a_talca_tartalmanak_valtozasakor_ervenyet_veszti() {
    for (nev, lepes) in valtoztato_lepesek() {
        let mut talca = fuggo_regi_kerdes();
        lepes(&mut talca);
        assert!(!talca.regi_elemek_urites_fuggoben(), "{nev}");
        let valtozas_utan = talca.clone();
        assert_eq!(igen(&mut talca), None, "{nev}");
        assert_eq!(nem(&mut talca), None, "{nev}");
        assert_eq!(talca, valtozas_utan, "{nev}");
    }
}

#[test]
fn a_fuggo_regi_elemes_kerdes_megmarad_ha_a_talca_tartalma_nem_valtozik() {
    let a = foto("a.jpg", false);
    for (nev, lepes) in semleges_lepesek() {
        let mut talca = fuggo_regi_kerdes();
        lepes(&mut talca);
        assert!(talca.regi_elemek_urites_fuggoben(), "{nev}");
        assert_eq!(igen(&mut talca), eltavolitva(&[&a]), "{nev}");
    }
}

#[test]
fn a_ket_urites_kerdes_valaszai_nem_mosodnak_ossze() {
    let mut talca = fuggo_regi_kerdes();
    assert_eq!(kuld(&mut talca, TalcaMuvelet::UritesMegerosites), None);
    assert_eq!(kuld(&mut talca, TalcaMuvelet::UritesMegszakitasa), None);
    assert!(talca.regi_elemek_urites_fuggoben());

    // A teljes ürítés megerősítése mindent visz, és vele a régi elemek kérdése is elavul.
    assert!(kuld(&mut talca, TalcaMuvelet::Urites).is_some());
    assert_eq!(
        kuld(&mut talca, TalcaMuvelet::UritesMegerosites),
        Some(TalcaParancs::Kiuritve)
    );
    assert!(!talca.regi_elemek_urites_fuggoben());

    let mut talca = tartott_es_tukrozott_talca();
    assert!(kuld(&mut talca, TalcaMuvelet::Urites).is_some());
    assert_eq!(igen(&mut talca), None);
    assert_eq!(nem(&mut talca), None);
    assert!(talca.urites_megerosites_fuggoben());
    assert_eq!(talca.darab(), 2);
}
