//! Minden tálca-művelet kiadott parancsa és célpontja (#278).

use super::tesztek::{foto, tartott_es_tukrozott_talca};
use super::*;

/// Kimerítő felsorolás: új művelet addig nem fordul le, amíg itt sorszámot nem kap,
/// a lefedettségi teszt pedig minden sorszámot megkövetel a táblájában.
fn muvelet_sorszama(muvelet: &TalcaMuvelet) -> usize {
    use TalcaMuvelet as M;
    match muvelet {
        M::Megtartas => 0,
        M::MegtartasGyorsbillentyu => 1,
        M::MenuKijelolesMegtartasa => 2,
        M::Urites => 3,
        M::UritesMegerosites => 4,
        M::UritesMegszakitasa => 5,
        M::RegiElemekEllenorzese => 6,
        M::RegiElemekUritesMegerosites => 7,
        M::RegiElemekUritesMellozese => 8,
        M::KijelolesEltavolitasa => 9,
        M::CsillagKapcsolas => 10,
        M::ForgatasBalra => 11,
        M::ForgatasJobbra => 12,
        M::NezoIllesztes => 13,
        M::NezoTenylegesMeret => 14,
        M::FeltoltesGoogleFotokba => 15,
        M::Nyomtatas => 16,
        M::Email => 17,
        M::Exportalas => 18,
        M::Kollazs => 19,
        M::Mozgofilm => 20,
        M::AlbumhozAdas { .. } => 21,
        M::MegjelenitesEsSzerkesztes => 22,
        M::KeresesALemezen => 23,
        M::Tulajdonsagok => 24,
    }
}

const MUVELETEK_SZAMA: usize = 25;

/// Műveletenként a várt parancs; a `None` azt jelenti, hogy nem megy ki parancs.
type Elvaras = (TalcaMuvelet, Option<TalcaParancs>);

/// Minden műveletet friss másolaton ad ki, hogy a módosítók ne hassanak egymásra.
fn minden_muvelet_celja(talca: &KepTalca, ctx: &TalcaKontextus, elvart: &[Elvaras]) {
    let lefedett: std::collections::BTreeSet<usize> =
        elvart.iter().map(|(m, _)| muvelet_sorszama(m)).collect();
    assert_eq!(
        lefedett.len(),
        MUVELETEK_SZAMA,
        "hiányzó művelet a táblában"
    );
    for (muvelet, vart) in elvart {
        assert_eq!(
            &talca.clone().vegrehajt(muvelet.clone(), ctx),
            vart,
            "{muvelet:?}"
        );
    }
}

fn utak(fotok: &[&TalcaFoto]) -> Vec<PathBuf> {
    fotok.iter().map(|foto| foto.ut.clone()).collect()
}

fn album() -> TalcaMuvelet {
    TalcaMuvelet::AlbumhozAdas {
        album_kulcs: "a1".to_string(),
    }
}

/// Könyvtárnézet, `[a: megtartott, b: tükör]` tálca, `b` kijelölve.
///
/// A tálca alatti műveletsor a tálca tartalmán dolgozik (spec 8. és 21.). A csillag, a
/// forgatás és a helyi menü célpontjáról a spec nem dönt, ott a PicasaPy a mérce.
fn konyvtari_elvarasok(a: &TalcaFoto, b: &TalcaFoto) -> Vec<Elvaras> {
    use TalcaMuvelet as M;
    use TalcaParancs as P;
    let talcan = utak(&[a, b]);
    let racson = utak(&[b]);
    let megtartva = Some(P::Megtartva {
        utak: racson.clone(),
    });
    vec![
        (M::Megtartas, megtartva.clone()),
        (M::MegtartasGyorsbillentyu, megtartva.clone()),
        (M::MenuKijelolesMegtartasa, megtartva),
        (
            M::Urites,
            Some(P::UritesMegerositesKeres {
                kerdes_angol: TELJES_URITES_KERDES_ANGOL,
                kerdes_magyar: TELJES_URITES_KERDES_MAGYAR,
                igen_angol: TELJES_URITES_IGEN_ANGOL,
                igen_magyar: TELJES_URITES_IGEN_MAGYAR,
            }),
        ),
        (M::UritesMegerosites, None),
        (M::UritesMegszakitasa, None),
        (M::RegiElemekEllenorzese, None),
        (M::RegiElemekUritesMegerosites, None),
        (M::RegiElemekUritesMellozese, None),
        (
            M::KijelolesEltavolitasa,
            Some(P::Eltavolitva {
                utak: racson.clone(),
            }),
        ),
        (
            M::CsillagKapcsolas,
            Some(P::CsillagKapcsolas {
                utak: racson.clone(),
            }),
        ),
        (
            M::ForgatasBalra,
            Some(P::ForgatasBalra {
                utak: racson.clone(),
            }),
        ),
        (
            M::ForgatasJobbra,
            Some(P::ForgatasJobbra {
                utak: racson.clone(),
            }),
        ),
        (M::NezoIllesztes, None),
        (M::NezoTenylegesMeret, None),
        (
            M::FeltoltesGoogleFotokba,
            Some(P::FeltoltesGoogleFotokba {
                utak: talcan.clone(),
            }),
        ),
        (
            M::Nyomtatas,
            Some(P::Nyomtatas {
                utak: talcan.clone(),
            }),
        ),
        (
            M::Email,
            Some(P::Email {
                utak: talcan.clone(),
            }),
        ),
        (
            M::Exportalas,
            Some(P::Exportalas {
                utak: talcan.clone(),
            }),
        ),
        (
            M::Kollazs,
            Some(P::Kollazs {
                utak: talcan.clone(),
            }),
        ),
        (
            M::Mozgofilm,
            Some(P::Mozgofilm {
                utak: talcan.clone(),
            }),
        ),
        (
            album(),
            Some(P::AlbumhozAdas {
                album_kulcs: "a1".to_string(),
                utak: talcan,
            }),
        ),
        (
            M::MegjelenitesEsSzerkesztes,
            Some(P::MegjelenitesEsSzerkesztes {
                utak: racson.clone(),
            }),
        ),
        (
            M::KeresesALemezen,
            Some(P::KeresesALemezen { utak: racson }),
        ),
        (M::Tulajdonsagok, Some(P::Tulajdonsagok)),
    ]
}

/// A könyvtári tábla azon sorai, amelyek a nézőben mást adnak (`c` a megjelenített kép).
fn nezo_elteresek(a: &TalcaFoto, b: &TalcaFoto, c: &TalcaFoto) -> Vec<Elvaras> {
    use TalcaMuvelet as M;
    use TalcaParancs as P;
    let nezett = utak(&[c]);
    let mut elteresek: Vec<Elvaras> = [
        M::Megtartas,
        M::MegtartasGyorsbillentyu,
        M::Exportalas,
        M::Kollazs,
        M::Mozgofilm,
        M::MegjelenitesEsSzerkesztes,
    ]
    .into_iter()
    .map(|muvelet| (muvelet, None))
    .collect();
    elteresek.extend([
        (
            M::CsillagKapcsolas,
            Some(P::CsillagKapcsolas {
                utak: nezett.clone(),
            }),
        ),
        (
            M::ForgatasBalra,
            Some(P::ForgatasBalra {
                utak: nezett.clone(),
            }),
        ),
        (M::ForgatasJobbra, Some(P::ForgatasJobbra { utak: nezett })),
        (M::NezoIllesztes, Some(P::NezoIllesztes)),
        (M::NezoTenylegesMeret, Some(P::NezoTenylegesMeret)),
        (
            M::Nyomtatas,
            Some(P::Nyomtatas {
                utak: utak(&[a, b]),
            }),
        ),
        (
            M::Email,
            Some(P::Email {
                utak: utak(&[a, b]),
            }),
        ),
    ]);
    elteresek
}

/// Az `alap` tábla, az `elteresek` soraival felülírva.
fn felulirva(alap: Vec<Elvaras>, elteresek: &[Elvaras]) -> Vec<Elvaras> {
    alap.into_iter()
        .map(|sor| {
            elteresek
                .iter()
                .find(|(muvelet, _)| *muvelet == sor.0)
                .cloned()
                .unwrap_or(sor)
        })
        .collect()
}

#[test]
fn kimeneti_gombok_es_helyi_menu_parancsok_teljes_lefedettsege() {
    let a = foto("a.jpg", false);
    let b = foto("b.jpg", false);
    let c = foto("c.jpg", false);
    let mut talca = tartott_es_tukrozott_talca();
    let ctx = TalcaKontextus::konyvtar(vec![b.clone()]);
    minden_muvelet_celja(&talca, &ctx, &konyvtari_elvarasok(&a, &b));

    let mut nezo = TalcaKontextus::nezo(c.clone(), false);
    nezo.racs_kijeloles = vec![b.clone()];
    nezo.racs_kurzor = Some(b.clone());
    let nezoben = felulirva(konyvtari_elvarasok(&a, &b), &nezo_elteresek(&a, &b, &c));
    minden_muvelet_celja(&talca, &nezo, &nezoben);

    // Üres tálca, kijelölés nélkül: a Tulajdonságokon kívül semmi nem ad ki parancsot.
    let semmi: Vec<Elvaras> = konyvtari_elvarasok(&a, &b)
        .into_iter()
        .map(|(muvelet, _)| {
            let vart =
                (muvelet == TalcaMuvelet::Tulajdonsagok).then_some(TalcaParancs::Tulajdonsagok);
            (muvelet, vart)
        })
        .collect();
    minden_muvelet_celja(&KepTalca::uj(), &TalcaKontextus::default(), &semmi);

    // A tálca saját kijelölése a keresést és az eltávolítást viszi el, a csillagot nem.
    talca.talca_kattintas(0, false, false);
    let sajat = [
        (
            TalcaMuvelet::KeresesALemezen,
            Some(TalcaParancs::KeresesALemezen { utak: utak(&[&a]) }),
        ),
        (
            TalcaMuvelet::KijelolesEltavolitasa,
            Some(TalcaParancs::Eltavolitva { utak: utak(&[&a]) }),
        ),
    ];
    minden_muvelet_celja(
        &talca,
        &ctx,
        &felulirva(konyvtari_elvarasok(&a, &b), &sajat),
    );
    assert_eq!(
        talca.vegrehajt(TalcaMuvelet::KijelolesEltavolitasa, &ctx),
        sajat[1].1
    );
    assert_eq!(talca.utak(), utak(&[&b]));
    assert!(talca.talca_kijeloles().is_empty());
}
