//! A tálca parancsainak célpontja a futó PicasaPy mért táblájával összevetve, valamint
//! a kurzor és az üres kijelölési lista esete (#278).
//!
//! A tábla a `tests/keptalca_celpont_meres.py` kimenete, a `tests/keptalca_meres.py`
//! veti össze a frissen mérttel. Oszlopok: helyzet, tálcaelemek, darabszám, csillag,
//! forgatás balra és jobbra, nyomtatás, e-mail, export, kollázs, film, feltöltés,
//! keresés a lemezen, megjelenítés. `-` tiltott gomb, `ø` nem történik semmi.

use super::tesztek::{foto, ures_talca_hiba};
use super::*;

pub const PICASAPY_CELPONT_MERES: &str = r###"c01_egy_kijelolt|a.jpg:S|1|a.jpg|a.jpg|a.jpg|a.jpg|a.jpg|a.jpg|a.jpg|a.jpg|a.jpg|a.jpg|a.jpg
c02_tartott_es_mas_kijeloles|a.jpg:H,b.jpg:S|2|b.jpg|b.jpg|b.jpg|a.jpg,b.jpg|a.jpg,b.jpg|a.jpg,b.jpg|a.jpg,b.jpg|a.jpg,b.jpg|a.jpg,b.jpg|b.jpg|b.jpg
c03_tartott_kijeloles_nelkul|a.jpg:H|1|-|-|-|-|-|-|-|-|a.jpg|ø|racs-eleje
c04_kurzor_ures_listaval||0|a.jpg|a.jpg|a.jpg|-|-|-|-|-|-|a.jpg|a.jpg
c05_video_kurzor_ures_listaval||0|v.mp4|-|-|-|-|-|-|-|-|v.mp4|v.mp4
c06_ket_kijelolt|a.jpg:S,b.jpg:S|2|a.jpg,b.jpg|a.jpg,b.jpg|a.jpg,b.jpg|a.jpg,b.jpg|a.jpg,b.jpg|a.jpg,b.jpg|a.jpg,b.jpg|a.jpg,b.jpg|a.jpg,b.jpg|a.jpg,b.jpg|a.jpg
c07_egy_kijelolt_mas_kurzor|a.jpg:S|1|b.jpg|b.jpg|b.jpg|a.jpg|a.jpg|a.jpg|a.jpg|a.jpg|a.jpg|a.jpg|a.jpg
c08_kep_kijelolt_video_kurzor|a.jpg:S|1|v.mp4|ø|ø|a.jpg|a.jpg|a.jpg|a.jpg|a.jpg|a.jpg|a.jpg|a.jpg
c09_video_kijelolt_kep_kurzor|v.mp4:S|1|a.jpg|-|-|v.mp4|v.mp4|v.mp4|v.mp4|v.mp4|v.mp4|v.mp4|v.mp4
c10_kep_es_video|a.jpg:S,v.mp4:S|2|a.jpg,v.mp4|a.jpg|a.jpg|a.jpg,v.mp4|a.jpg,v.mp4|a.jpg,v.mp4|a.jpg,v.mp4|a.jpg,v.mp4|a.jpg,v.mp4|a.jpg,v.mp4|a.jpg
c11_urites_utan_kijelolessel||0|a.jpg|a.jpg|a.jpg|a.jpg|a.jpg|a.jpg|a.jpg|a.jpg|-|a.jpg|a.jpg
c12_csak_szellem_kijelolessel||1|b.jpg|b.jpg|b.jpg|b.jpg|b.jpg|hiba|b.jpg|b.jpg|hiba|b.jpg|b.jpg
c13_szellem_es_tukrozott|a.jpg:S|2|a.jpg|a.jpg|a.jpg|a.jpg|a.jpg|a.jpg|a.jpg|a.jpg|a.jpg|a.jpg|a.jpg
c14_nezo_tartott_elemmel|a.jpg:H|1|b.jpg|b.jpg|b.jpg|a.jpg|a.jpg|-|-|-|a.jpg|ø|ø
c15_nezo_ures_talcaval||0|b.jpg|b.jpg|b.jpg|b.jpg|b.jpg|-|-|-|-|ø|ø
c16_nezo_video||0|v.mp4|-|-|v.mp4|v.mp4|-|-|-|-|ø|ø
c17_nezo_konyvtari_kijelolessel|a.jpg:S|1|b.jpg|b.jpg|b.jpg|a.jpg|a.jpg|-|-|-|a.jpg|a.jpg|ø
c18_talca_sajat_kijelolese|b.jpg:H,a.jpg:S|2|a.jpg|a.jpg|a.jpg|b.jpg,a.jpg|b.jpg,a.jpg|b.jpg,a.jpg|b.jpg,a.jpg|b.jpg,a.jpg|b.jpg,a.jpg|b.jpg|a.jpg
"###;

/// A mérőképtár egy képe; a kiterjesztés mondja meg, hogy videó-e.
fn kep(nev: &str) -> TalcaFoto {
    foto(nev, nev.ends_with(".mp4"))
}

fn kepek(nevek: &[&str]) -> Vec<TalcaFoto> {
    nevek.iter().map(|nev| kep(nev)).collect()
}

/// Új tálca: előbb a megtartott képek, utána a rács kijelölésének tükre.
fn talca(tartott: &[&str], tukor: &[&str]) -> KepTalca {
    let mut talca = KepTalca::uj();
    talca.megtart(&kepek(tartott));
    talca.kijeloles_valtozik(&kepek(tukor));
    talca
}

/// Könyvtárnézet külön megadott kijelölési listával és kurzorral.
fn racsban(lista: &[&str], kurzor: Option<&str>) -> TalcaKontextus {
    TalcaKontextus {
        racs_kijeloles: kepek(lista),
        racs_kurzor: kurzor.map(kep),
        ..TalcaKontextus::default()
    }
}

/// Nézőnézet a megjelenített képpel, mögötte a könyvtár kijelölésével.
fn nezoben(nezett: &str, lista: &[&str], kurzor: Option<&str>) -> TalcaKontextus {
    TalcaKontextus {
        nezo_nyitva: true,
        nezo_foto: Some(kep(nezett)),
        ..racsban(lista, kurzor)
    }
}

type Helyzet = (&'static str, KepTalca, TalcaKontextus);

fn konyvtari_helyzetek() -> Vec<Helyzet> {
    const A: &str = "a.jpg";
    const B: &str = "b.jpg";
    const V: &str = "v.mp4";
    let mut urites_utan = talca(&[], &[A]);
    urites_utan.urites();
    let mut csak_szellem = talca(&[], &[A]);
    assert!(csak_szellem.kep_torlese(&kep(A).ut));
    let mut szellem_es_tukor = talca(&[B], &[A]);
    assert!(szellem_es_tukor.kep_torlese(&kep(B).ut));
    vec![
        ("c01_egy_kijelolt", talca(&[], &[A]), racsban(&[A], Some(A))),
        (
            "c02_tartott_es_mas_kijeloles",
            talca(&[A], &[B]),
            racsban(&[B], Some(B)),
        ),
        (
            "c03_tartott_kijeloles_nelkul",
            talca(&[A], &[]),
            racsban(&[], None),
        ),
        (
            "c04_kurzor_ures_listaval",
            talca(&[], &[]),
            racsban(&[], Some(A)),
        ),
        (
            "c05_video_kurzor_ures_listaval",
            talca(&[], &[]),
            racsban(&[], Some(V)),
        ),
        (
            "c06_ket_kijelolt",
            talca(&[], &[A, B]),
            racsban(&[A, B], Some(B)),
        ),
        (
            "c07_egy_kijelolt_mas_kurzor",
            talca(&[], &[A]),
            racsban(&[A], Some(B)),
        ),
        (
            "c08_kep_kijelolt_video_kurzor",
            talca(&[], &[A]),
            racsban(&[A], Some(V)),
        ),
        (
            "c09_video_kijelolt_kep_kurzor",
            talca(&[], &[V]),
            racsban(&[V], Some(A)),
        ),
        (
            "c10_kep_es_video",
            talca(&[], &[A, V]),
            racsban(&[A, V], Some(V)),
        ),
        (
            "c11_urites_utan_kijelolessel",
            urites_utan,
            racsban(&[A], Some(A)),
        ),
        (
            "c12_csak_szellem_kijelolessel",
            csak_szellem,
            racsban(&[B], Some(B)),
        ),
        (
            "c13_szellem_es_tukrozott",
            szellem_es_tukor,
            racsban(&[A], Some(A)),
        ),
    ]
}

fn nezoi_es_talcas_helyzetek() -> Vec<Helyzet> {
    const A: &str = "a.jpg";
    const B: &str = "b.jpg";
    const V: &str = "v.mp4";
    let mut sajat_kijeloles = talca(&[B], &[A]);
    sajat_kijeloles.talca_kattintas(0, false, false);
    vec![
        (
            "c14_nezo_tartott_elemmel",
            talca(&[A], &[]),
            nezoben(B, &[], None),
        ),
        (
            "c15_nezo_ures_talcaval",
            talca(&[], &[]),
            nezoben(B, &[], None),
        ),
        ("c16_nezo_video", talca(&[], &[]), nezoben(V, &[], None)),
        (
            "c17_nezo_konyvtari_kijelolessel",
            talca(&[], &[A]),
            nezoben(B, &[A], Some(A)),
        ),
        (
            "c18_talca_sajat_kijelolese",
            sajat_kijeloles,
            racsban(&[A], Some(A)),
        ),
    ]
}

fn nev(ut: &Path) -> String {
    ut.file_name()
        .map_or_else(String::new, |nev| nev.to_string_lossy().into_owned())
}

/// A parancs célképei. Üres célú parancs nem mehet ki, ezért azt külön jelöli.
fn celok(parancs: &TalcaParancs) -> Vec<String> {
    use TalcaParancs as P;
    let (P::CsillagKapcsolas { utak }
    | P::ForgatasBalra { utak }
    | P::ForgatasJobbra { utak }
    | P::Nyomtatas { utak }
    | P::Email { utak }
    | P::Exportalas { utak }
    | P::Kollazs { utak }
    | P::Mozgofilm { utak }
    | P::FeltoltesGoogleFotokba { utak }
    | P::KeresesALemezen { utak }
    | P::MegjelenitesEsSzerkesztes { utak }) = parancs
    else {
        return vec![format!("váratlan parancs: {parancs:?}")];
    };
    if utak.is_empty() {
        return vec!["üres célú parancs".to_string()];
    }
    utak.iter().map(|ut| nev(ut)).collect()
}

fn cella(helyzet: &Helyzet, muvelet: TalcaMuvelet, engedelyezett: bool) -> String {
    if !engedelyezett {
        return "-".to_string();
    }
    match helyzet.1.clone().vegrehajt(muvelet, &helyzet.2) {
        None => "ø".to_string(),
        Some(parancs) if parancs == ures_talca_hiba() => "hiba".to_string(),
        Some(parancs) => celok(&parancs).join(","),
    }
}

/// A PicasaPy a jelöltek közül a rács szerinti elsőt nyitja meg; a modell a jelölteket
/// adja át. A mérőképtárban a rács sorrendje a nevek sorrendje.
fn megjelenites_cella(helyzet: &Helyzet) -> String {
    let cella = cella(helyzet, TalcaMuvelet::MegjelenitesEsSzerkesztes, true);
    cella.split(',').min().unwrap_or_default().to_string()
}

fn mert_sor(helyzet: &Helyzet) -> String {
    use TalcaMuvelet as M;
    let (cimke, talca, ctx) = helyzet;
    let eng = talca.engedelyezes(ctx);
    let elemek: Vec<String> = talca
        .elemek()
        .iter()
        .map(|elem| {
            let jel = if elem.megtartott { "H" } else { "S" };
            format!("{}:{jel}", nev(&elem.ut))
        })
        .collect();
    [
        (*cimke).to_string(),
        elemek.join(","),
        talca.darab().to_string(),
        cella(helyzet, M::CsillagKapcsolas, eng.csillag_gomb),
        cella(helyzet, M::ForgatasBalra, eng.forgat_balra_gomb),
        cella(helyzet, M::ForgatasJobbra, eng.forgat_jobbra_gomb),
        cella(helyzet, M::Nyomtatas, eng.nyomtatas_gomb),
        cella(helyzet, M::Email, eng.email_gomb),
        cella(helyzet, M::Exportalas, eng.export_gomb),
        cella(helyzet, M::Kollazs, eng.kollazs_gomb),
        cella(helyzet, M::Mozgofilm, eng.mozgofilm_gomb),
        cella(helyzet, M::FeltoltesGoogleFotokba, eng.feltoltes_gomb),
        cella(helyzet, M::KeresesALemezen, eng.menu_kereses_a_lemezen),
        megjelenites_cella(helyzet),
    ]
    .join("|")
}

#[test]
fn a_parancsok_celpontja_egyezik_a_futtatott_picasapy_mereseivel() {
    let mut helyzetek = konyvtari_helyzetek();
    helyzetek.extend(nezoi_es_talcas_helyzetek());
    let mert: Vec<&str> = PICASAPY_CELPONT_MERES.trim_end().lines().collect();
    assert_eq!(mert.len(), helyzetek.len());
    for (helyzet, sor) in helyzetek.iter().zip(mert) {
        // Ismert eltérés: kijelölés nélkül a PicasaPy a rács első képét nyitja meg,
        // a modell viszont a rácsot nem ismeri, ezért nem ad ki parancsot.
        let vart = sor.replace("|racs-eleje", "|ø");
        assert_eq!(mert_sor(helyzet), vart);
    }
}

#[test]
fn ervenyes_kurzor_es_ures_kijelolesi_lista_mellett_az_engedelyezes_es_a_cel_osszhangban_van() {
    use TalcaMuvelet as M;
    let ket_kep = TalcaKontextus::konyvtar(kepek(&["a.jpg", "b.jpg"]));
    assert_eq!(ket_kep.racs_kurzor, Some(kep("b.jpg")));

    for (kurzor, forgathato) in [("a.jpg", true), ("v.mp4", false)] {
        let talca = KepTalca::uj();
        let ctx = racsban(&[], Some(kurzor));
        let cel = vec![kep(kurzor).ut];
        let eng = talca.engedelyezes(&ctx);
        assert!(eng.csillag_gomb, "{kurzor}");
        assert_eq!(eng.forgat_balra_gomb, forgathato, "{kurzor}");
        assert_eq!(eng.forgat_jobbra_gomb, forgathato, "{kurzor}");

        // Gombnál az engedélyezés pontosan akkor igaz, ha parancs is megy ki.
        let gombok = [
            (M::Megtartas, eng.megtartas_gomb),
            (M::MegtartasGyorsbillentyu, eng.megtartas_gyorsbillentyu),
            (M::CsillagKapcsolas, eng.csillag_gomb),
            (M::ForgatasBalra, eng.forgat_balra_gomb),
            (M::ForgatasJobbra, eng.forgat_jobbra_gomb),
            (M::Nyomtatas, eng.nyomtatas_gomb),
            (M::Email, eng.email_gomb),
            (M::Exportalas, eng.export_gomb),
            (M::Kollazs, eng.kollazs_gomb),
            (M::Mozgofilm, eng.mozgofilm_gomb),
            (M::FeltoltesGoogleFotokba, eng.feltoltes_gomb),
        ];
        for (muvelet, engedelyezett) in gombok {
            let parancs = talca.clone().vegrehajt(muvelet.clone(), &ctx);
            assert_eq!(parancs.is_some(), engedelyezett, "{kurzor}: {muvelet:?}");
        }

        let parancs = |muvelet| talca.clone().vegrehajt(muvelet, &ctx);
        assert_eq!(
            parancs(M::CsillagKapcsolas),
            Some(TalcaParancs::CsillagKapcsolas { utak: cel.clone() })
        );
        assert_eq!(
            parancs(M::ForgatasBalra),
            forgathato.then(|| TalcaParancs::ForgatasBalra { utak: cel.clone() })
        );
        assert_eq!(
            parancs(M::KeresesALemezen),
            Some(TalcaParancs::KeresesALemezen { utak: cel.clone() })
        );
        assert_eq!(
            parancs(M::MegjelenitesEsSzerkesztes),
            Some(TalcaParancs::MegjelenitesEsSzerkesztes { utak: cel })
        );
        // A helyi menü megtartása és eltávolítása a listán dolgozik: üres listán semmi.
        assert_eq!(parancs(M::MenuKijelolesMegtartasa), None);
        assert_eq!(parancs(M::KijelolesEltavolitasa), None);
    }
}
