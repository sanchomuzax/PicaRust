//! Az Időrend-modell tesztjei (#277).
//!
//! A mérce az eredeti Picasa: a viselkedés a `docs/specs/picasa-idorend-viselkedes.md`
//! zárókör-táblázatának eredeti oszlopa, a dátumsáv elvárt számai pedig a
//! `picasa-idorend-bemutato-kutatas.md` 38.2.210 §6 szakaszában mért vektorok.

use crate::idorend::{
    Billentyu, Gomb, IdorendDatum, IdorendForras, IdorendHiba, IdorendKartya, IdorendKimenet,
    IdorendModell, KartyaTipus, Szupercsoportok, Vetites, VetitesIrany,
};

pub(crate) type Eredmeny = Result<(), String>;

/// Az előkészítésben van állapotkép; a modellnek csak az számít, hogy a darabszám nem nulla.
const VAN_ALLAPOTKEP: usize = 1;

/// Az eredeti `IDS_MUST_SELECT` szövege (spec zárókör-táblázat).
const NINCS_KEP_UZENET: &str = "You must have images in the Picture Tray to do this.";

/// 38.2.210 §6: a valódi `0x007fc4c0` mért "A tömbje" a
/// `[45748,1; 45778,1; 45809,1; 45839,1]` bemenetre.
const MERT_A_HAVONTA: [f64; 4] = [0.0, 3.433987, 6.899723, 10.33371];

/// Ugyanott a `[46296,5; 45748,2; 46296,9; 45748,7; 46309,3; 949998,0]` bemenetre,
/// rendezett sorrendben.
const MERT_A_DATUM_NELKUL: [f64; 6] = [0.0, 0.0, 6.308098, 6.308098, 6.308098, 20.022354];

/// A mért A tömb hat tizedesre adott, ezért a hányadosok tűrése ennyi.
const TURES: f64 = 0.000_001;

pub(crate) fn datum(ev: i32, honap: u8, nap: u8) -> Result<IdorendDatum, String> {
    IdorendDatum::uj(ev, honap, nap)
        .ok_or_else(|| format!("érvénytelen tesztdátum: {ev}-{honap}-{nap}"))
}

/// Dátum napszakkal: óra, perc, másodperc, mikroszekundum.
pub(crate) fn pillanat(
    ev: i32,
    honap: u8,
    nap: u8,
    ido: (u8, u8, u8, u32),
) -> Result<IdorendDatum, String> {
    let (ora, perc, masodperc, mikro) = ido;
    IdorendDatum::uj_idovel(ev, honap, nap, ora, perc, masodperc, mikro)
        .ok_or_else(|| format!("érvénytelen tesztidőpont: {ev}-{honap}-{nap} {ora}:{perc}"))
}

pub(crate) fn mappa(azonosito: &str, datum: Option<IdorendDatum>, foto_db: usize) -> IdorendForras {
    IdorendForras::mappa(azonosito, azonosito, datum, foto_db)
}

pub(crate) fn album(azonosito: &str, datum: Option<IdorendDatum>, foto_db: usize) -> IdorendForras {
    IdorendForras::album(azonosito, azonosito, datum, foto_db)
}

/// Üres `repository.dat`: a szupercsoport nélküli forrásoknak ez nem számít.
fn ures_repository() -> Szupercsoportok {
    Szupercsoportok::repository_bol([])
}

pub(crate) fn nyit(forrasok: Vec<IdorendForras>) -> Result<IdorendModell, String> {
    nyit_szupercsoportokkal(forrasok, &ures_repository())
}

pub(crate) fn nyit_szupercsoportokkal(
    forrasok: Vec<IdorendForras>,
    szupercsoportok: &Szupercsoportok,
) -> Result<IdorendModell, String> {
    IdorendModell::uj(VAN_ALLAPOTKEP, forrasok, szupercsoportok)
        .map_err(|hiba| format!("az előkészítés nem nyitotta meg az Időrendet: {hiba}"))
}

/// A `MERT_A_HAVONTA` bemenete: OLE 45748,1 = 2025-04-01 02:24 és a három következő hónap.
fn havi_keszlet() -> Result<Vec<IdorendForras>, String> {
    let ido = (2, 24, 0, 0);
    Ok(vec![
        mappa("aprilis", Some(pillanat(2025, 4, 1, ido)?), 1),
        mappa("majus", Some(pillanat(2025, 5, 1, ido)?), 1),
        mappa("junius", Some(pillanat(2025, 6, 1, ido)?), 1),
        mappa("julius", Some(pillanat(2025, 7, 1, ido)?), 1),
    ])
}

/// A `MERT_A_DATUM_NELKUL` bemenete a mérés sorrendjében; a 949998,0 a dátum nélküli kártya.
fn datum_nelkuli_keszlet() -> Result<Vec<IdorendForras>, String> {
    Ok(vec![
        mappa("46296,5", Some(pillanat(2026, 10, 1, (12, 0, 0, 0))?), 1),
        mappa("45748,2", Some(pillanat(2025, 4, 1, (4, 48, 0, 0))?), 1),
        mappa("46296,9", Some(pillanat(2026, 10, 1, (21, 36, 0, 0))?), 1),
        mappa("45748,7", Some(pillanat(2025, 4, 1, (16, 48, 0, 0))?), 1),
        mappa("46309,3", Some(pillanat(2026, 10, 14, (7, 12, 0, 0))?), 1),
        mappa("949998,0", None, 1),
    ])
}

/// A dátumsáv hányadosai az A tömbből (`0x007ffc90`: `A[i] / A[n-1]`).
fn hanyadosok(a_tomb: &[f64]) -> Vec<f64> {
    let vege = a_tomb[a_tomb.len() - 1];
    a_tomb.iter().map(|ertek| ertek / vege).collect()
}

pub(crate) fn azonositok(modell: &IdorendModell) -> Vec<&str> {
    modell
        .kartyak()
        .iter()
        .map(IdorendKartya::azonosito)
        .collect()
}

fn helyek(modell: &IdorendModell) -> Vec<f64> {
    modell
        .kartyak()
        .iter()
        .map(IdorendKartya::sav_pont)
        .collect()
}

pub(crate) fn kozel_mind(vart: &[f64], kapott: &[f64]) {
    assert_eq!(vart.len(), kapott.len(), "darabszám: {vart:?} / {kapott:?}");
    for (index, (v, k)) in vart.iter().zip(kapott).enumerate() {
        assert!((v - k).abs() < TURES, "{index}. hely: várt {v}, kapott {k}");
    }
}

#[test]
fn mappat_es_nem_ures_albumot_kartyava_epit() -> Eredmeny {
    let modell = nyit(vec![
        mappa("ures-mappa", Some(datum(2020, 1, 1)?), 0),
        album("ures-album", Some(datum(2020, 1, 2)?), 0),
        mappa("mappa", Some(datum(2020, 1, 3)?), 2),
        album("album", Some(datum(2020, 1, 4)?), 1),
    ])?;

    assert_eq!(azonositok(&modell), ["mappa", "album"]);
    assert_eq!(modell.kartyak()[0].tipus(), KartyaTipus::Mappa);
    assert_eq!(modell.kartyak()[1].tipus(), KartyaTipus::Album);
    assert_eq!(modell.kijelolt_index(), Some(0));
    assert!(modell.nyitva());
    assert_eq!(modell.vetites(), Vetites::Zarva);
    Ok(())
}

#[test]
fn datum_szerint_rendez_azonos_datumnal_stabil_a_datum_nelkuli_a_vegen() -> Eredmeny {
    let modell = nyit(vec![
        mappa("datum-nelkul-zebra", None, 1),
        mappa("marcius-zebra", Some(datum(2020, 3, 20)?), 1),
        album("januar-zebra", Some(datum(2020, 1, 1)?), 1),
        album("januar-alma", Some(datum(2020, 1, 1)?), 1),
        mappa("marcius-alma", Some(datum(2020, 3, 20)?), 1),
        album("datum-nelkul-alma", None, 1),
    ])?;

    assert_eq!(
        azonositok(&modell),
        [
            "januar-zebra",
            "januar-alma",
            "marcius-zebra",
            "marcius-alma",
            "datum-nelkul-zebra",
            "datum-nelkul-alma"
        ]
    );
    Ok(())
}

#[test]
fn teljes_datummal_rendez_napszak_szerint_es_azonos_idonel_stabil() -> Eredmeny {
    let ido = |ora, perc| pillanat(2020, 3, 20, (ora, perc, 0, 0));
    let modell = nyit(vec![
        mappa("kesoi", Some(ido(18, 0)?), 1),
        mappa("azonos-ido-zebra", Some(ido(12, 30)?), 1),
        album("korai", Some(ido(8, 15)?), 1),
        album("azonos-ido-alma", Some(ido(12, 30)?), 1),
    ])?;

    assert_eq!(
        azonositok(&modell),
        ["korai", "azonos-ido-zebra", "azonos-ido-alma", "kesoi"]
    );
    Ok(())
}

#[test]
fn a_mert_havi_vektor_logaritmikus_pontokat_ad() -> Eredmeny {
    let modell = nyit(havi_keszlet()?)?;

    kozel_mind(&hanyadosok(&MERT_A_HAVONTA), modell.pontok());
    // 38.2.210 "Kész, ha": ugyanezek a helyek hat tizedesre.
    kozel_mind(&[0.0, 0.332_309, 0.667_691, 1.0], modell.pontok());
    kozel_mind(modell.pontok(), &helyek(&modell));
    assert_eq!(modell.kartyak()[1].honap(), Some(datum(2025, 5, 1)?));
    assert_eq!(
        modell.kartyak()[1].datum(),
        Some(pillanat(2025, 5, 1, (2, 24, 0, 0))?)
    );
    Ok(())
}

#[test]
fn a_datum_nelkuli_kartya_a_vegere_kerul_es_nyujtja_a_skalat() -> Eredmeny {
    let modell = nyit(datum_nelkuli_keszlet()?)?;

    assert_eq!(
        azonositok(&modell),
        ["45748,2", "45748,7", "46296,5", "46296,9", "46309,3", "949998,0"]
    );
    kozel_mind(&hanyadosok(&MERT_A_DATUM_NELKUL), modell.pontok());
    kozel_mind(modell.pontok(), &helyek(&modell));
    assert_eq!(modell.kartyak()[4].honap(), Some(datum(2026, 10, 1)?));
    assert_eq!(modell.kartyak()[5].datum(), None);
    assert_eq!(modell.kartyak()[5].honap(), None);
    Ok(())
}

#[test]
fn egy_honap_es_egy_datum_nelkuli_kartya_mellett_van_pont() -> Eredmeny {
    // 38.2.230 §1: ez nem tartozik a nulla nevező esetei közé.
    let mut modell = nyit(vec![
        mappa("datum-nelkul", None, 1),
        mappa("aprilis-eleje", Some(datum(2025, 4, 2)?), 1),
        mappa("aprilis-vege", Some(datum(2025, 4, 29)?), 1),
    ])?;

    assert_eq!(
        azonositok(&modell),
        ["aprilis-eleje", "aprilis-vege", "datum-nelkul"]
    );
    kozel_mind(&[0.0, 0.0, 1.0], modell.pontok());
    assert!(modell.huzas(0.9));
    assert_eq!(modell.kijelolt_index(), Some(2));
    Ok(())
}

#[test]
fn csak_datum_nelkuli_kartyaknal_nincs_pont() -> Eredmeny {
    let mut modell = nyit(vec![
        mappa("harmadik", None, 1),
        album("elso", None, 1),
        mappa("masodik", None, 1),
    ])?;

    assert_eq!(azonositok(&modell), ["harmadik", "elso", "masodik"]);
    assert!(modell.pontok().is_empty());
    kozel_mind(&[0.0, 0.0, 0.0], &helyek(&modell));
    modell.gomb(Gomb::Kovetkezo);
    assert!(!modell.huzas(0.8));
    assert_eq!(modell.kijelolt_index(), Some(1));
    modell.felengedes();
    assert_eq!(modell.kijelolt_index(), Some(0));
    Ok(())
}

#[test]
fn a_mert_azonos_honapu_vektor_nem_ad_pontot_es_felengedeskor_a_nulladik_kartyara_lep() -> Eredmeny
{
    // 38.2.210 §6: `[46309,3217; 46309,3385; 46309,443; 46296,2]` -> `[0; 0; 0; 0]`.
    let mut modell = nyit(vec![
        mappa(
            "46309,3217",
            Some(pillanat(2026, 10, 14, (7, 43, 14, 880_000))?),
            1,
        ),
        mappa(
            "46309,3385",
            Some(pillanat(2026, 10, 14, (8, 7, 26, 400_000))?),
            1,
        ),
        mappa(
            "46309,443",
            Some(pillanat(2026, 10, 14, (10, 37, 55, 200_000))?),
            1,
        ),
        mappa("46296,2", Some(pillanat(2026, 10, 1, (4, 48, 0, 0))?), 1),
    ])?;

    assert_eq!(
        azonositok(&modell),
        ["46296,2", "46309,3217", "46309,3385", "46309,443"]
    );
    for kartya in modell.kartyak() {
        assert_eq!(kartya.honap(), Some(datum(2026, 10, 1)?));
    }
    kozel_mind(&[0.0, 0.0, 0.0, 0.0], &helyek(&modell));
    assert!(modell.pontok().is_empty());
    modell.gomb(Gomb::Kovetkezo);
    assert!(!modell.huzas(0.8));
    assert_eq!(modell.kijelolt_index(), Some(1));
    modell.felengedes();
    assert_eq!(modell.kijelolt_index(), Some(0));
    Ok(())
}

#[test]
fn egyetlen_kartyanal_nincs_datumsavpont() -> Eredmeny {
    let modell = nyit(vec![mappa("egyetlen", Some(datum(2020, 4, 2)?), 1)])?;

    assert_eq!(modell.kartyak().len(), 1);
    assert_eq!(modell.kijelolt_index(), Some(0));
    assert!(modell.pontok().is_empty());
    Ok(())
}

#[test]
fn a_honapkulonbseg_evhataron_es_szokoevben_is_naptari() -> Eredmeny {
    // 2019-12 és 2020-01 között 31, 2020-01 és 2020-02 között 31, a szökőévi februárban 29 nap.
    let modell = nyit(vec![
        mappa("2019-12", Some(datum(2019, 12, 31)?), 1),
        mappa("2020-01", Some(datum(2020, 1, 1)?), 1),
        mappa("2020-02", Some(datum(2020, 2, 29)?), 1),
        mappa("2020-03", Some(datum(2020, 3, 5)?), 1),
    ])?;
    let honap31 = 32.0_f64.ln();
    let honap29 = 30.0_f64.ln();

    kozel_mind(
        &hanyadosok(&[0.0, honap31, 2.0 * honap31, 2.0 * honap31 + honap29]),
        modell.pontok(),
    );
    Ok(())
}

#[test]
fn a_szazados_evek_szokonapja_a_gergely_naptar_szerint_szamit() -> Eredmeny {
    // 2000 szökőév (februárja 29 nap), 2100 nem (28 nap). 2000-03-01 és 2100-02-01
    // között 36496 nap telik el.
    let modell = nyit(vec![
        mappa("2000-02", Some(datum(2000, 2, 10)?), 1),
        mappa("2000-03", Some(datum(2000, 3, 10)?), 1),
        mappa("2100-02", Some(datum(2100, 2, 10)?), 1),
        mappa("2100-03", Some(datum(2100, 3, 10)?), 1),
    ])?;
    let elso = 30.0_f64.ln();
    let masodik = elso + 36_497.0_f64.ln();

    kozel_mind(
        &hanyadosok(&[0.0, elso, masodik, masodik + 29.0_f64.ln()]),
        modell.pontok(),
    );
    Ok(())
}

#[test]
fn a_mert_oadate_ertekek_napkulonbsege_adja_a_savot() -> Eredmeny {
    // A `0x0098b550` mért értékei (38.2.210 §6): 1900-01-01 = 2,0; 1900-03-01 = 61,0;
    // 2000-01-01 = 36526,0.
    let modell = nyit(vec![
        mappa("1900-01", Some(datum(1900, 1, 1)?), 1),
        mappa("1900-03", Some(datum(1900, 3, 1)?), 1),
        mappa("2000-01", Some(datum(2000, 1, 1)?), 1),
    ])?;
    let elso = (1.0_f64 + (61.0 - 2.0)).ln();
    let masodik = elso + (1.0_f64 + (36_526.0 - 61.0)).ln();

    kozel_mind(&hanyadosok(&[0.0, elso, masodik]), modell.pontok());
    Ok(())
}

#[test]
fn ervenytelen_datum_es_napszak_nem_keszul_el() {
    for (ev, honap, nap) in [
        (2019, 2, 29),
        (1900, 2, 29),
        (2020, 2, 30),
        (2020, 4, 31),
        (2020, 13, 1),
        (2020, 0, 1),
        (2020, 1, 0),
        (2020, 1, 32),
        (0, 1, 1),
    ] {
        assert!(
            IdorendDatum::uj(ev, honap, nap).is_none(),
            "{ev}-{honap}-{nap}"
        );
    }
    for (ev, honap, nap) in [(2020, 2, 29), (2000, 2, 29), (2020, 12, 31), (1, 1, 1)] {
        assert!(
            IdorendDatum::uj(ev, honap, nap).is_some(),
            "{ev}-{honap}-{nap}"
        );
    }
    for (ora, perc, masodperc, mikro) in [
        (24, 0, 0, 0),
        (0, 60, 0, 0),
        (0, 0, 60, 0),
        (0, 0, 0, 1_000_000),
    ] {
        assert!(
            IdorendDatum::uj_idovel(2020, 1, 1, ora, perc, masodperc, mikro).is_none(),
            "{ora}:{perc}:{masodperc}.{mikro}"
        );
    }
    assert!(IdorendDatum::uj_idovel(2020, 1, 1, 23, 59, 59, 999_999).is_some());
    assert!(IdorendDatum::uj_idovel(2020, 2, 30, 0, 0, 0, 0).is_none());
}

#[test]
fn kep_nelkul_az_idorend_nem_nyilik_meg_az_eredeti_uzenettel() -> Eredmeny {
    let aprilis = datum(2025, 4, 2)?;
    let esetek = [
        (
            "nincs állapotkép",
            0,
            vec![mappa("mappa", Some(aprilis), 3)],
        ),
        ("üres gyűjteménylista", 5, Vec::new()),
        (
            "minden gyűjtemény üres",
            5,
            vec![mappa("mappa", Some(aprilis), 0), album("album", None, 0)],
        ),
    ];

    for (eset, allapotkep_db, forrasok) in esetek {
        let hiba = IdorendModell::uj(allapotkep_db, forrasok, &ures_repository()).err();
        assert_eq!(hiba, Some(IdorendHiba::NincsKep), "{eset}");
        assert_eq!(
            hiba.map(|hiba| hiba.to_string()).as_deref(),
            Some(NINCS_KEP_UZENET),
            "{eset}"
        );
    }
    Ok(())
}

#[test]
fn gombok_es_nyilak_leptetnek() -> Eredmeny {
    let mut modell = nyit(havi_keszlet()?)?;

    modell.gomb(Gomb::Kovetkezo);
    assert_eq!(modell.kijelolt_index(), Some(1));
    modell.gomb(Gomb::Elozo);
    assert_eq!(modell.kijelolt_index(), Some(0));
    modell.billentyu(Billentyu::Jobbra, false);
    assert_eq!(modell.kijelolt_index(), Some(1));
    modell.billentyu(Billentyu::Le, false);
    assert_eq!(modell.kijelolt_index(), Some(2));
    modell.billentyu(Billentyu::Balra, false);
    assert_eq!(modell.kijelolt_index(), Some(1));
    modell.billentyu(Billentyu::Fel, false);
    assert_eq!(modell.kijelolt_index(), Some(0));
    Ok(())
}

#[test]
fn a_ket_szelen_a_leptetes_helyben_marad() -> Eredmeny {
    let mut modell = nyit(havi_keszlet()?)?;

    modell.gomb(Gomb::Elozo);
    assert_eq!(modell.kijelolt_index(), Some(0));
    modell.billentyu(Billentyu::Balra, false);
    assert_eq!(modell.kijelolt_index(), Some(0));
    assert!(modell.huzas(1.0));
    assert_eq!(modell.kijelolt_index(), Some(3));
    modell.gomb(Gomb::Kovetkezo);
    assert_eq!(modell.kijelolt_index(), Some(3));
    modell.billentyu(Billentyu::Le, false);
    assert_eq!(modell.kijelolt_index(), Some(3));
    Ok(())
}

#[test]
fn a_szokoz_szunetelve_nyit_majd_indit_majd_megallit() -> Eredmeny {
    let mut modell = nyit(havi_keszlet()?)?;
    assert_eq!(modell.vetites(), Vetites::Zarva);

    for vart in [
        Vetites::Szunetel,
        Vetites::Lejatszik,
        Vetites::Szunetel,
        Vetites::Lejatszik,
    ] {
        modell.billentyu(Billentyu::Szokoz, false);
        assert_eq!(modell.vetites(), vart);
        assert_eq!(modell.lejatszik(), vart == Vetites::Lejatszik);
        assert!(modell.nyitva());
        assert_eq!(modell.kijelolt_index(), Some(0));
    }
    Ok(())
}

#[test]
fn a_lejatszas_gomb_ugyanazt_a_sorrendet_jarja_mint_a_szokoz() -> Eredmeny {
    let mut modell = nyit(havi_keszlet()?)?;

    modell.gomb(Gomb::Lejatszas);
    assert_eq!(modell.vetites(), Vetites::Szunetel);
    modell.billentyu(Billentyu::Szokoz, false);
    assert_eq!(modell.vetites(), Vetites::Lejatszik);
    modell.gomb(Gomb::Lejatszas);
    assert_eq!(modell.vetites(), Vetites::Szunetel);
    Ok(())
}

#[test]
fn a_ctrl_szokoz_egyik_allapotban_sem_hat() -> Eredmeny {
    let mut modell = nyit(havi_keszlet()?)?;
    modell.gomb(Gomb::Kovetkezo);

    for allapot in [Vetites::Zarva, Vetites::Szunetel, Vetites::Lejatszik] {
        assert_eq!(modell.vetites(), allapot);
        modell.billentyu(Billentyu::Szokoz, true);
        assert_eq!(modell.vetites(), allapot);
        assert_eq!(modell.kijelolt_index(), Some(1));
        assert!(modell.nyitva());
        modell.billentyu(Billentyu::Szokoz, false);
    }
    Ok(())
}

#[test]
fn a_kilepes_bezarja_a_vetitest_es_leallitja_a_lejatszast() -> Eredmeny {
    let mut escape = nyit(havi_keszlet()?)?;
    escape.billentyu(Billentyu::Szokoz, false);
    escape.billentyu(Billentyu::Szokoz, false);
    assert!(escape.lejatszik());
    escape.billentyu(Billentyu::Escape, false);
    assert!(!escape.nyitva());
    assert!(!escape.lejatszik());
    assert_eq!(escape.vetites(), Vetites::Zarva);

    let mut gomb = nyit(havi_keszlet()?)?;
    gomb.gomb(Gomb::Lejatszas);
    gomb.gomb(Gomb::Kilepes);
    assert!(!gomb.nyitva());
    assert_eq!(gomb.vetites(), Vetites::Zarva);
    Ok(())
}

#[test]
fn kilepes_utan_sem_gomb_sem_billentyu_sem_huzas_nem_hat() -> Eredmeny {
    let mut modell = nyit(havi_keszlet()?)?;
    modell.gomb(Gomb::Kovetkezo);
    modell.gomb(Gomb::Kilepes);

    for gomb in [Gomb::Elozo, Gomb::Kovetkezo, Gomb::Lejatszas, Gomb::Kilepes] {
        modell.gomb(gomb);
        assert_eq!(modell.kijelolt_index(), Some(1), "{gomb:?}");
        assert_eq!(modell.vetites(), Vetites::Zarva, "{gomb:?}");
        assert!(!modell.nyitva(), "{gomb:?}");
    }
    for billentyu in [
        Billentyu::Balra,
        Billentyu::Fel,
        Billentyu::Jobbra,
        Billentyu::Le,
        Billentyu::Szokoz,
        Billentyu::Escape,
    ] {
        modell.billentyu(billentyu, false);
        assert_eq!(modell.kijelolt_index(), Some(1), "{billentyu:?}");
        assert_eq!(modell.vetites(), Vetites::Zarva, "{billentyu:?}");
        assert!(!modell.nyitva(), "{billentyu:?}");
    }
    assert!(!modell.huzas(1.0));
    assert_eq!(modell.kijelolt_index(), Some(1));

    let mut pont_nelkul = nyit(vec![mappa("a", None, 1), mappa("b", None, 1)])?;
    pont_nelkul.gomb(Gomb::Kovetkezo);
    pont_nelkul.gomb(Gomb::Kilepes);
    pont_nelkul.felengedes();
    assert_eq!(pont_nelkul.kijelolt_index(), Some(1));
    Ok(())
}

#[test]
fn huzas_a_legkozelebbi_pontot_valasztja_es_a_savon_marad() -> Eredmeny {
    let mut modell = nyit(havi_keszlet()?)?;

    for (arany, index) in [(0.3, 1), (0.6, 2), (2.0, 3), (-2.0, 0), (0.9, 3)] {
        assert!(modell.huzas(arany));
        assert_eq!(modell.kijelolt_index(), Some(index), "{arany}");
    }
    Ok(())
}

#[test]
fn azonos_pontnal_a_huzas_a_futam_elso_kartyajat_valasztja() -> Eredmeny {
    let mut modell = nyit(datum_nelkuli_keszlet()?)?;

    for (arany, index) in [(1.0, 5), (0.0, 0), (0.32, 2)] {
        assert!(modell.huzas(arany));
        assert_eq!(modell.kijelolt_index(), Some(index), "{arany}");
    }
    Ok(())
}

#[test]
fn nem_szam_huzas_a_sav_elejere_esik() -> Eredmeny {
    let mut modell = nyit(havi_keszlet()?)?;
    assert!(modell.huzas(1.0));
    assert_eq!(modell.kijelolt_index(), Some(3));

    assert!(modell.huzas(f64::NAN));
    assert_eq!(modell.kijelolt_index(), Some(0));
    Ok(())
}

#[test]
fn felengedes_nem_nulla_nevezonel_nem_valtoztat_a_kijelolesen() -> Eredmeny {
    let mut modell = nyit(havi_keszlet()?)?;
    assert!(modell.huzas(0.6));

    modell.felengedes();
    assert_eq!(modell.kijelolt_index(), Some(2));
    Ok(())
}

#[test]
fn azonos_datumnal_a_hivo_sorrendje_marad_a_nev_es_az_azonosito_nem_rendez() -> Eredmeny {
    let azonos_datum = Some(datum(2024, 5, 15)?);
    let modell = nyit(vec![
        IdorendForras::mappa("zeta", "Beta", azonos_datum, 1),
        IdorendForras::album("Z", "ALPHA", azonos_datum, 1),
        IdorendForras::mappa("A", "alpha", azonos_datum, 1),
        IdorendForras::album("c", "bETA", azonos_datum, 1),
    ])?;

    assert_eq!(azonositok(&modell), ["zeta", "Z", "A", "c"]);
    Ok(())
}

#[test]
fn negativ_ev_nem_keszul_el() {
    for ev in [-1, -4, -2025, i32::MIN] {
        assert!(IdorendDatum::uj(ev, 1, 1).is_none(), "{ev}");
        assert!(
            IdorendDatum::uj_idovel(ev, 12, 31, 23, 59, 59, 999_999).is_none(),
            "{ev}"
        );
    }
}

#[test]
fn a_tizezredik_ev_es_az_azutan_kodolaservenytelen() {
    assert!(IdorendDatum::uj(9_999, 12, 31).is_some());
    assert!(IdorendDatum::uj(10_000, 1, 1).is_none());
    assert!(IdorendDatum::uj(12_000, 1, 1).is_none());
}

#[test]
fn vetites_kozben_a_nyilak_a_vetitest_leptetik_es_a_huzas_nem_kartyat() -> Eredmeny {
    let elso_datum = Some(datum(2024, 1, 1)?);
    for (szunetel, lejatszik) in [(1, false), (2, true)] {
        let mut modell = nyit(vec![
            mappa("elso", elso_datum, 1),
            mappa("masodik", Some(datum(2024, 2, 1)?), 1),
            mappa("harmadik", Some(datum(2024, 3, 1)?), 1),
        ])?;
        modell.gomb(Gomb::Kovetkezo);
        for _ in 0..szunetel {
            modell.billentyu(Billentyu::Szokoz, false);
        }
        assert_eq!(
            modell.vetites(),
            if lejatszik {
                Vetites::Lejatszik
            } else {
                Vetites::Szunetel
            }
        );
        assert_eq!(modell.kijelolt_index(), Some(1));

        for (billentyu, irany) in [
            (Billentyu::Balra, VetitesIrany::Elozo),
            (Billentyu::Fel, VetitesIrany::Elozo),
            (Billentyu::Jobbra, VetitesIrany::Kovetkezo),
            (Billentyu::Le, VetitesIrany::Kovetkezo),
        ] {
            assert_eq!(
                modell.billentyu(billentyu, false),
                IdorendKimenet::VetitesLepes(irany),
                "{billentyu:?}, vetítés: {lejatszik}"
            );
            assert_eq!(modell.kijelolt_index(), Some(1), "{billentyu:?}, vetítés");
        }
        assert!(!modell.huzas(1.0));
        assert_eq!(
            modell.kijelolt_index(),
            Some(1),
            "húzás, vetítés: {lejatszik}"
        );
        modell.felengedes();
        assert_eq!(
            modell.kijelolt_index(),
            Some(1),
            "felengedés, vetítés: {lejatszik}"
        );
    }
    Ok(())
}

#[test]
fn felengedes_aktiv_huzas_nelkul_nem_allitja_at_a_kijelolest() -> Eredmeny {
    let mut modell = nyit(vec![
        mappa("elso", Some(datum(2024, 1, 5)?), 1),
        mappa("masodik", Some(datum(2024, 1, 20)?), 1),
    ])?;
    modell.gomb(Gomb::Kovetkezo);
    assert!(modell.pontok().is_empty());

    modell.felengedes();
    assert_eq!(modell.kijelolt_index(), Some(1));

    let mut huzott = nyit(vec![
        mappa("elso", Some(datum(2024, 1, 5)?), 1),
        mappa("masodik", Some(datum(2024, 1, 20)?), 1),
    ])?;
    huzott.gomb(Gomb::Kovetkezo);
    assert!(!huzott.huzas(0.5));
    huzott.felengedes();
    assert_eq!(huzott.kijelolt_index(), Some(0));
    Ok(())
}
