//! A dátummódosító modelljének olvasható szabálytesztjei (#304).
//!
//! A PicasaPy futtatott értékeit a `idobelyeg_meres_tesztek.rs` táblái adják; itt a szabályok
//! nevesítve, a határok, valamint a lemezmentesség igazolása áll.

use super::*;

fn ido(szoveg: &str) -> Result<Idopont, String> {
    Idopont::elemez(szoveg).ok_or_else(|| format!("nem értelmezhető idő: {szoveg}"))
}

fn kep(sor: usize, felvetel: &str) -> Result<KepIdo, String> {
    Ok(KepIdo {
        sor,
        felvetel: Some(felvetel.to_owned()),
        fajlido: ido("2015-05-05 05:05:05")?,
    })
}

fn idok(kapott: Result<Vec<UjIdo>, Hiba>) -> Result<Vec<(usize, String)>, String> {
    let idok = kapott.map_err(|hiba| hiba.to_string())?;
    Ok(idok.iter().map(|uj| (uj.sor, uj.ido.iso())).collect())
}

fn vart(sorok: &[(usize, &str)]) -> Vec<(usize, String)> {
    sorok
        .iter()
        .map(|(sor, szoveg)| (*sor, (*szoveg).to_owned()))
        .collect()
}

/// Három kép, a kijelölés a rácssorrenddel ellentétes sorrendben érkezik.
fn forditott_kijeloles() -> Result<Vec<KepIdo>, String> {
    Ok(vec![
        kep(7, "2021-06-30T18:00:00")?,
        kep(4, "2020-03-01T09:15:00")?,
        kep(2, "2020-02-28T12:00:00")?,
    ])
}

#[test]
fn az_eltolas_a_racsban_elso_kep_kulonbseget_adja_minden_kep_sajat_idejehez() -> Result<(), String>
{
    let parbeszed = IdoParbeszed::nyit(forditott_kijeloles()?)
        .map_err(|hiba| hiba.to_string())?
        .with_naptar_lepes(1)
        .with_ido_szoveg("13:00:00");
    // a 2. sor (2020-02-28 12:00) az első; a naptár márciusra lép, a nap még a régi
    assert_eq!(parbeszed.elonezeti_sor(), 2);
    assert_eq!(parbeszed.jelenlegi_datum(), "2020-02-28");
    assert_eq!(
        idok(parbeszed.elfogad())?,
        vart(&[
            (2, "2020-02-28T13:00:00"),
            (4, "2020-03-01T10:15:00"),
            (7, "2021-06-30T19:00:00"),
        ])
    );
    Ok(())
}

#[test]
fn azonos_modban_minden_kep_ugyanazt_az_idot_kapja() -> Result<(), String> {
    let parbeszed = IdoParbeszed::nyit(forditott_kijeloles()?)
        .map_err(|hiba| hiba.to_string())?
        .with_mod(Mod::Azonos)
        .with_ido_szoveg("13:00:00");
    assert_eq!(
        idok(parbeszed.elfogad())?,
        vart(&[
            (2, "2020-02-28T13:00:00"),
            (4, "2020-02-28T13:00:00"),
            (7, "2020-02-28T13:00:00"),
        ])
    );
    Ok(())
}

#[test]
fn a_megnyitas_eltolas_modban_az_elso_kep_idejevel_indul() -> Result<(), String> {
    let parbeszed = IdoParbeszed::nyit(forditott_kijeloles()?).map_err(|hiba| hiba.to_string())?;
    assert_eq!(parbeszed.modja(), Mod::Eltolas);
    assert_eq!(parbeszed.uj_datum(), "2020-02-28");
    assert_eq!(parbeszed.uj_ido(), "12:00:00");
    assert_eq!(parbeszed.naptar_honapja(), (2020, 2));
    Ok(())
}

#[test]
fn a_modositas_uj_peldanyt_ad_a_regi_valtozatlan() -> Result<(), String> {
    let alap = IdoParbeszed::nyit(forditott_kijeloles()?).map_err(|hiba| hiba.to_string())?;
    let masolat = alap.clone();
    let uj = alap
        .with_mod(Mod::Azonos)
        .with_ido_lepes(1)
        .with_naptar_lepes(1)
        .with_naptar_cella(10);
    assert_ne!(uj, alap);
    assert_eq!(alap, masolat);
    Ok(())
}

#[test]
fn a_tulcsordulas_az_egesz_kort_elutasitja_es_megnevezi_a_kepet() -> Result<(), String> {
    let kepek = [
        kep(0, "2020-01-01T00:00:00")?,
        kep(1, "9999-12-31T23:59:59")?,
    ];
    assert_eq!(
        uj_idok(
            &kepek,
            "2020-01-01 00:00:00",
            "2020-01-01 00:00:01",
            Mod::Eltolas
        ),
        Err(Hiba::Tulcsordulas { sor: 1 })
    );
    Ok(())
}

#[test]
fn a_hibak_fajtaja_megkulonboztetheto_es_magyar_szoveget_ad() -> Result<(), String> {
    let jo = [kep(3, "2020-01-01T00:00:00")?];
    let rossz = [kep(5, "nem datum")?];
    let ervenyes = "2020-01-01 00:00:00";
    for (kapott, hiba, szoveg) in [
        (
            uj_idok(&[], ervenyes, ervenyes, Mod::Azonos),
            Hiba::UresKijeloles,
            "nincs kijelölt kép",
        ),
        (
            uj_idok(&jo, "", ervenyes, Mod::Azonos),
            Hiba::ErvenytelenMegjelenitettIdo,
            "a megjelenített dátum érvénytelen",
        ),
        (
            uj_idok(&jo, ervenyes, "2021-02-29 00:00:00", Mod::Azonos),
            Hiba::ErvenytelenUjIdo,
            "az új dátum érvénytelen",
        ),
        (
            uj_idok(&rossz, ervenyes, ervenyes, Mod::Eltolas),
            Hiba::ErvenytelenKepido { sor: 5 },
            "a(z) 5. sorú kép ideje érvénytelen",
        ),
        (
            uj_idok(&jo, "9999-12-31", "0001-01-01", Mod::Eltolas),
            Hiba::Tulcsordulas { sor: 3 },
            "a(z) 3. sorú kép új ideje kívül esik a dátumtartományon",
        ),
    ] {
        assert_eq!(kapott, Err(hiba));
        assert_eq!(hiba.to_string(), szoveg);
    }
    Ok(())
}

#[test]
fn ures_kijelolesre_a_parbeszed_nem_nyilik() {
    assert_eq!(IdoParbeszed::nyit(Vec::new()), Err(Hiba::UresKijeloles));
}

#[test]
fn az_idopont_csak_letezo_napot_es_idot_fogad_el() -> Result<(), String> {
    let nap = |ev, honap, nap| NaptariNap::uj(ev, honap, nap);
    assert!(nap(2020, 2, 29).is_some());
    for (ev, honap, napja) in [(2021, 2, 29), (1900, 2, 29), (2020, 13, 1), (2020, 4, 31)] {
        assert_eq!(nap(ev, honap, napja), None, "{ev}-{honap}-{napja}");
    }
    assert_eq!(nap(2020, 1, 0), None);
    let jo = nap(2020, 2, 29).ok_or("létező nap")?;
    assert!(Idopont::uj(jo, 23, 59, 59, 999_999).is_some());
    for (ora, perc, masodperc, mikro) in [
        (24, 0, 0, 0),
        (0, 60, 0, 0),
        (0, 0, 60, 0),
        (0, 0, 0, 1_000_000),
    ] {
        assert_eq!(Idopont::uj(jo, ora, perc, masodperc, mikro), None);
    }
    // a naptár lapozhat a `datetime` tartományán túl, időpont ott nem készül
    for ev in [0, 10_000] {
        let kint = nap(ev, 1, 1).ok_or("a naptári nap létezik")?;
        assert_eq!(Idopont::uj(kint, 0, 0, 0, 0), None, "{ev}");
    }
    Ok(())
}

#[test]
fn az_idopont_reszei_es_alakjai() -> Result<(), String> {
    let pillanat = ido("0999-03-04T05:06:07.000008")?;
    assert_eq!(pillanat.nap().ev(), 999);
    assert_eq!(pillanat.nap().honap(), 3);
    assert_eq!(pillanat.nap().nap(), 4);
    assert_eq!(pillanat.napi_masodperc(), 5 * 3600 + 6 * 60 + 7);
    assert_eq!(pillanat.mikroszekundum(), 8);
    assert_eq!(pillanat.iso(), "0999-03-04T05:06:07.000008");
    assert_eq!(pillanat.elonezet(), "999-03-04 05:06:07");
    Ok(())
}

#[test]
fn a_naptar_minden_napja_a_sorrendben_kovetkezo_nap() -> Result<(), String> {
    // 1896 és 2104 között minden hónaplépés: a rács 42 egymást követő napja hétfőn indul
    let mut parbeszed = IdoParbeszed::nyit(vec![kep(0, "1896-01-15T00:00:00")?])
        .map_err(|hiba| hiba.to_string())?;
    for _ in 0..(209 * 12) {
        let cellak = parbeszed.naptar_cellai();
        for par in cellak.windows(2) {
            let [elozo, kovetkezo] = par else {
                return Err("a rács ablaka nem kételemű".to_owned());
            };
            let (elozo, kovetkezo) = (elozo.nap, kovetkezo.nap);
            let uj_nap = elozo.nap() + 1 == kovetkezo.nap() && elozo.honap() == kovetkezo.honap();
            let uj_honap = kovetkezo.nap() == 1 && elozo.nap() >= 28;
            assert!(
                uj_nap || uj_honap,
                "{} {}",
                elozo.szoveg(),
                kovetkezo.szoveg()
            );
        }
        let (ev, honap) = parbeszed.naptar_honapja();
        let napok = cellak.iter().filter(|cella| cella.engedelyezett).count();
        let ho_vege = [28_u8, 29, 30, 31]
            .into_iter()
            .rfind(|nap| NaptariNap::uj(ev, honap, *nap).is_some())
            .ok_or("a hónapnak van vége")?;
        assert_eq!(napok, usize::from(ho_vege), "{ev}-{honap}");
        parbeszed = parbeszed.with_naptar_lepes(1);
    }
    assert_eq!(parbeszed.naptar_honapja(), (2105, 1));
    Ok(())
}

#[test]
fn a_szelsoseges_lepesek_nem_csordulnak_tul() -> Result<(), String> {
    let alap = IdoParbeszed::nyit(vec![kep(0, "2020-02-28T12:00:00")?])
        .map_err(|hiba| hiba.to_string())?;
    assert_eq!(alap.with_ido_lepes(i32::MAX).uj_ido(), "23:59:59");
    assert_eq!(alap.with_ido_lepes(i32::MIN).uj_ido(), "00:00:00");
    assert_eq!(alap.with_naptar_cella(42), alap);
    let messze = alap
        .with_naptar_lepes(i32::MAX)
        .with_naptar_lepes(i32::MAX)
        .with_naptar_lepes(i32::MIN)
        .with_naptar_lepes(i32::MIN)
        .with_naptar_lepes(i32::MIN);
    assert_eq!(messze.naptar_cellai().len(), 42);
    Ok(())
}

/// A modell forrásfájljai; új almodul ide is felkerül (a teszt ellenőrzi).
const MODELL_FORRASOK: [(&str, &str); 3] = [
    ("idobelyeg.rs", include_str!("idobelyeg.rs")),
    ("idobelyeg_idopont.rs", include_str!("idobelyeg_idopont.rs")),
    (
        "idobelyeg_parbeszed.rs",
        include_str!("idobelyeg_parbeszed.rs"),
    ),
];

/// A modell a szabványkönyvtárból csak ezeket éri el, így lemezhez sem juthat.
const ENGEDETT_STD: [&str; 3] = ["array::", "error::", "fmt"];

#[test]
fn a_modell_nem_ir_lemezre_mert_nem_er_el_fajlkezelest() {
    for (nev, forras) in MODELL_FORRASOK {
        for (hely, _) in forras.match_indices("std::") {
            let folytatas = &forras[hely + "std::".len()..];
            assert!(
                ENGEDETT_STD
                    .iter()
                    .any(|modul| folytatas.starts_with(modul)),
                "{nev}: tiltott szabványkönyvtári elérés: {:?}",
                folytatas.lines().next()
            );
        }
        // sem más csomag, sem a program többi modulja nem kerülhet be mellékúton
        for tiltott in ["pr_", "crate::", "extern crate", "include!"] {
            assert!(!forras.contains(tiltott), "{nev}: {tiltott}");
        }
    }
}

#[test]
fn a_lemezmentesseg_vizsgalata_minden_almodult_lefed() {
    let almodulok: Vec<&str> = MODELL_FORRASOK
        .iter()
        .flat_map(|(_, forras)| forras.split("#[path = \"").skip(1))
        .filter_map(|resz| resz.split('"').next())
        .filter(|nev| !nev.ends_with("tesztek.rs"))
        .collect();
    assert!(!almodulok.is_empty());
    for almodul in almodulok {
        assert!(
            MODELL_FORRASOK.iter().any(|(nev, _)| *nev == almodul),
            "{almodul} kimaradt a lemezmentesség vizsgálatából"
        );
    }
}
