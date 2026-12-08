//! Az Időrend kártyalistájának tesztjei (#277): mely források lesznek kártyák, és milyen sorrendben.
//!
//! A mérce a `docs/specs/picasa-idorend-viselkedes.md` 20-22. sora és a
//! `picasa-idorend-bemutato-kutatas.md` 38.2.210 szakasza.

use crate::idorend::{IdorendForras, IdorendHiba, IdorendModell, KartyaTipus, Szupercsoportok};
use crate::idorend_tesztek::{
    album, azonositok, datum, kozel_mind, mappa, nyit, nyit_szupercsoportokkal, pillanat, Eredmeny,
};

/// A `repository.dat` kulcs-érték térképe.
fn repository(bejegyzesek: &[(&str, &str)]) -> Szupercsoportok {
    Szupercsoportok::repository_bol(bejegyzesek.iter().copied())
}

fn virtualis(azonosito: &str, nev: &str, foto_db: usize) -> Result<IdorendForras, String> {
    // 38.2.250 §4: a tulajdonosi katalógus `]updated` sorának létrehozási bélyege.
    let belyeg = pillanat(2025, 4, 25, (18, 31, 22, 0))?;
    Ok(IdorendForras::virtualis_album(
        azonosito,
        nev,
        Some(belyeg),
        foto_db,
    ))
}

#[test]
fn sok_azonos_datumu_kartya_kozott_is_a_hivo_sorrendje_marad() -> Eredmeny {
    // A rövid listát az instabil rendezés is helyben hagyja, ezért ez hosszú és három dátumot
    // kever. A nevek a bemeneti sorrenddel ellentétesen növekednek.
    let napok = [datum(2024, 3, 1)?, datum(2024, 1, 1)?, datum(2024, 2, 1)?];
    let nevek: Vec<String> = (0..90).map(|index| format!("{:03}", 999 - index)).collect();
    let modell = nyit(
        nevek
            .iter()
            .zip(napok.iter().cycle())
            .map(|(nev, nap)| mappa(nev, Some(*nap), 1))
            .collect(),
    )?;

    // Januári a 3k+1., februári a 3k+2., márciusi a 3k. forrás.
    let vart: Vec<&str> = [1, 2, 0]
        .into_iter()
        .flat_map(|eltolas| nevek.iter().skip(eltolas).step_by(3))
        .map(String::as_str)
        .collect();
    assert_eq!(azonositok(&modell), vart);
    Ok(())
}

#[test]
fn a_masodperc_es_a_mikroszekundum_kulonbseg_is_rendez() -> Eredmeny {
    let ido = |masodperc, mikro| pillanat(2025, 4, 2, (12, 30, masodperc, mikro));
    let modell = nyit(vec![
        mappa("alma", Some(ido(45, 0)?), 1),
        mappa("korte", Some(ido(44, 1)?), 1),
        mappa("zebra", Some(ido(44, 0)?), 1),
    ])?;

    assert_eq!(azonositok(&modell), ["zebra", "korte", "alma"]);
    Ok(())
}

#[test]
fn a_virtualis_album_kartya_es_a_sor_belyegen_all() -> Eredmeny {
    let modell = nyit(vec![
        mappa("2009_majus", Some(datum(2009, 5, 1)?), 3),
        mappa("2025_december", Some(datum(2025, 12, 1)?), 7),
        virtualis("]updated", "Recently Updated", 24)?,
    ])?;

    assert_eq!(
        azonositok(&modell),
        ["2009_majus", "]updated", "2025_december"]
    );
    let kartya = &modell.kartyak()[1];
    assert_eq!(kartya.tipus(), KartyaTipus::VirtualisAlbum);
    assert_eq!(kartya.nev(), "Recently Updated");
    assert_eq!(
        kartya.datum(),
        Some(pillanat(2025, 4, 25, (18, 31, 22, 0))?)
    );
    assert_eq!(kartya.honap(), Some(datum(2025, 4, 1)?));
    Ok(())
}

#[test]
fn az_ures_virtualis_album_nem_lesz_kartya() -> Eredmeny {
    let modell = nyit(vec![
        virtualis("]updated", "Recently Updated", 0)?,
        mappa("mappa", Some(datum(2025, 12, 1)?), 1),
    ])?;

    assert_eq!(azonositok(&modell), ["mappa"]);
    Ok(())
}

#[test]
fn a_lecsukott_szupercsoport_sorai_nem_kartyak() -> Eredmeny {
    let honap = |honap| datum(2024, honap, 1);
    let forrasok = vec![
        mappa("kibontott", Some(honap(1)?), 1).kategoriaban("golden-kit3~export"),
        mappa("nincs-kulcs", Some(honap(2)?), 1).kategoriaban("golden-kit~export"),
        mappa("ures-ertek", Some(honap(3)?), 1).kategoriaban("golden-kit-fix~export"),
        album("sima-kategoria", Some(honap(4)?), 1).kategoriaban("Labels"),
        mappa("kategoria-nelkul", Some(honap(5)?), 1),
        virtualis("]updated", "Recently Updated", 1)?.kategoriaban("merokit~export"),
    ];
    // A `golden-kit` kulcs `super:` előtag nélkül nem bont ki semmit.
    let szupercsoportok = repository(&[
        ("super:golden-kit3", "1"),
        ("super:golden-kit-fix", ""),
        ("golden-kit", "1"),
        ("DBID", "1"),
    ]);

    let modell = nyit_szupercsoportokkal(forrasok, &szupercsoportok)?;

    assert_eq!(
        azonositok(&modell),
        ["kibontott", "sima-kategoria", "kategoria-nelkul"]
    );
    Ok(())
}

#[test]
fn a_szupercsoport_a_kategorianev_elso_hullamjele_elotti_resze() -> Eredmeny {
    let forrasok = || -> Result<Vec<IdorendForras>, String> {
        Ok(vec![
            mappa("tobb-hullamjel", Some(datum(2024, 1, 1)?), 1).kategoriaban("a~b~c"),
            mappa("mindig-latszik", Some(datum(2024, 2, 1)?), 1),
        ])
    };

    let kibontva = nyit_szupercsoportokkal(forrasok()?, &repository(&[("super:a", "1")]))?;
    assert_eq!(azonositok(&kibontva), ["tobb-hullamjel", "mindig-latszik"]);

    let masik_kulcs = nyit_szupercsoportokkal(forrasok()?, &repository(&[("super:a~b", "1")]))?;
    assert_eq!(azonositok(&masik_kulcs), ["mindig-latszik"]);
    Ok(())
}

#[test]
fn keresesi_modban_a_szupercsoport_nem_rejt() -> Eredmeny {
    let modell = nyit_szupercsoportokkal(
        vec![
            mappa("elso", Some(datum(2024, 1, 1)?), 1).kategoriaban("golden-kit~export"),
            mappa("masodik", Some(datum(2024, 2, 1)?), 1),
        ],
        &Szupercsoportok::Kereses,
    )?;

    assert_eq!(azonositok(&modell), ["elso", "masodik"]);
    Ok(())
}

#[test]
fn a_rejtett_sor_a_datumsavban_sem_vesz_reszt() -> Eredmeny {
    let latszok = || -> Result<Vec<IdorendForras>, String> {
        Ok(vec![
            mappa("januar", Some(datum(2024, 1, 1)?), 1),
            mappa("februar", Some(datum(2024, 2, 1)?), 1),
            mappa("junius", Some(datum(2024, 6, 1)?), 1),
        ])
    };
    let mut rejtettel = latszok()?;
    // Dátum nélkül a rejtett sor látszóként az egész skálát megnyújtaná.
    rejtettel.push(mappa("rejtett", None, 1).kategoriaban("golden-kit~export"));

    let vart = nyit(latszok()?)?;
    let kapott = nyit(rejtettel)?;

    assert_eq!(azonositok(&kapott), azonositok(&vart));
    kozel_mind(vart.pontok(), kapott.pontok());
    Ok(())
}

#[test]
fn ha_a_szupercsoport_minden_kartyat_rejt_az_idorend_nem_nyilik_meg() -> Eredmeny {
    let forrasok = vec![mappa("rejtett", Some(datum(2024, 1, 1)?), 3).kategoriaban("a~b")];

    let hiba = IdorendModell::uj(1, forrasok, &repository(&[])).err();

    assert_eq!(hiba, Some(IdorendHiba::NincsKep));
    Ok(())
}
