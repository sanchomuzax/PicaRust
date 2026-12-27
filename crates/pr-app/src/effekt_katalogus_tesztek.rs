//! A csempekatalógus egyezése a PicasaPy élő felületéről kiolvasott listával (#547).

use super::{ful_csempei, Valtozat, ELSO_FUL};
use crate::kepernyokep::picasapy_referencia_fajl;
use crate::szerkeszto::Szerkeszto;

const FULEK_SZAMA: i32 = 4;

/// A `katalogus.tsv` egy sora (a mezők sorrendjét a mérőszkript írja).
struct Sor {
    ful: i32,
    sorszam: usize,
    mezok: Vec<String>,
}

fn referencia_sorok() -> Result<Vec<Sor>, String> {
    let ut = picasapy_referencia_fajl("picasapy-effektfulek/katalogus.tsv")?;
    let szoveg = std::fs::read_to_string(ut).map_err(|hiba| hiba.to_string())?;
    szoveg
        .lines()
        .map(|sor| {
            let mezok: Vec<String> = sor.split('\t').map(str::to_owned).collect();
            if mezok.len() != 15 {
                return Err(format!("hibás referenciasor: {sor}"));
            }
            // A tábla a fülsáv 1-től számolt sorszámát írja, a felület 0-tól számol.
            let ful = mezok[0].parse::<i32>().map_err(|hiba| hiba.to_string())? - 1;
            let sorszam = mezok[1]
                .parse()
                .map_err(|_| format!("hibás sorszám: {sor}"))?;
            Ok(Sor {
                ful,
                sorszam,
                mezok,
            })
        })
        .collect()
}

fn leiras(valtozat: &Valtozat) -> [String; 5] {
    let sorok = valtozat
        .sorok
        .iter()
        .filter(|sor| !sor.is_empty())
        .copied()
        .collect::<Vec<_>>()
        .join("|");
    [
        valtozat.kulcs.to_owned(),
        sorok,
        valtozat.sugo.to_owned(),
        valtozat.bejegyzes.to_owned(),
        u8::from(valtozat.jelveny()).to_string(),
    ]
}

#[test]
fn effekt_katalogus_egyezik_a_picasapybol_kiolvasott_listaval() -> Result<(), String> {
    let referencia = referencia_sorok()?;
    let katalogus: usize = (ELSO_FUL..ELSO_FUL + FULEK_SZAMA)
        .map(|ful| ful_csempei(ful).len())
        .sum();
    assert_eq!(katalogus, referencia.len(), "a csempék száma eltér");

    for sor in referencia {
        let csempe = ful_csempei(sor.ful)
            .get(sor.sorszam)
            .ok_or_else(|| format!("hiányzó csempe: {}. fül, {}.", sor.ful, sor.sorszam))?;
        let m = &sor.mezok;
        let vart = [
            m[2].clone(),
            m[4].clone(),
            m[5].clone(),
            m[6].clone(),
            m[7].clone(),
        ];
        assert_eq!(leiras(&csempe.alap), vart, "alapváltozat: {}", m[2]);
        match &csempe.shift {
            Some(shift) => {
                let vart = [
                    m[9].clone(),
                    m[11].clone(),
                    m[12].clone(),
                    m[13].clone(),
                    m[14].clone(),
                ];
                assert_eq!(leiras(shift), vart, "Shift-változat: {}", m[2]);
            }
            None => assert_eq!(m[9], "", "hiányzó Shift-változat: {}", m[2]),
        }
        assert_eq!(m[8], "1", "a PicasaPy-ban letiltott csempe: {}", m[2]);
    }
    Ok(())
}

#[test]
fn effekt_minden_csempe_alaplanca_fut_a_pr_renderben() {
    let kep = image::RgbImage::from_fn(64, 48, |x, y| {
        image::Rgb([(x * 4) as u8, (y * 5) as u8, ((x + y) * 2) as u8])
    });
    let hibasak: Vec<String> = (ELSO_FUL..ELSO_FUL + FULEK_SZAMA)
        .flat_map(ful_csempei)
        .flat_map(|csempe| std::iter::once(&csempe.alap).chain(csempe.shift.as_ref()))
        .filter_map(|valtozat| {
            pr_render::alkalmaz_szigoruan(valtozat.bejegyzes, &kep)
                .err()
                .map(|hiba| format!("{}: {hiba}", valtozat.kulcs))
        })
        .collect();
    assert_eq!(hibasak, Vec::<String>::new());
}

/// A PicasaPy `edit_action_names.py` névtára, a mérőszkript által kiírva.
fn muveletnevek() -> Result<std::collections::BTreeMap<String, String>, String> {
    let ut = picasapy_referencia_fajl("picasapy-effektfulek/muveletnevek.tsv")?;
    std::fs::read_to_string(ut)
        .map_err(|hiba| hiba.to_string())?
        .lines()
        .map(|sor| {
            sor.split_once('\t')
                .map(|(kulcs, nev)| (kulcs.to_owned(), nev.to_owned()))
                .ok_or_else(|| format!("hibás névsor: {sor}"))
        })
        .collect()
}

#[test]
fn effekt_visszavonas_felirata_a_picasapy_neve_minden_csempen() -> Result<(), String> {
    let nevek = muveletnevek()?;
    for csempe in (ELSO_FUL..ELSO_FUL + FULEK_SZAMA).flat_map(ful_csempei) {
        for valtozat in std::iter::once(&csempe.alap).chain(csempe.shift.as_ref()) {
            let kulcs = valtozat.kulcs;
            let nev = nevek
                .get(kulcs)
                .ok_or_else(|| format!("nincs PicasaPy-név: {kulcs}"))?;
            let mut szerkeszto = Szerkeszto::default();
            szerkeszto.lancot_fuz(valtozat.bejegyzes, kulcs);
            assert_eq!(
                szerkeszto.visszavonas_felirat(),
                format!("Visszavonás: {nev}"),
                "kattintás után: {kulcs}"
            );
            assert!(szerkeszto.visszavonas());
            assert_eq!(szerkeszto.ujra_felirat(), format!("Újra: {nev}"));
            // újranyitáskor a név a `.picasa.ini` láncából jön
            let visszatoltott = Szerkeszto::betolt(0, valtozat.bejegyzes.to_owned());
            assert_eq!(
                visszatoltott.visszavonas_felirat(),
                format!("Visszavonás: {nev}"),
                "az ini láncából: {kulcs}"
            );
        }
    }
    // a PicasaPy névtárának csempe nélküli kulcsai is (pl. desat, crop64)
    for (kulcs, nev) in &nevek {
        assert_eq!(
            Szerkeszto::betolt(0, format!("{kulcs}=1;")).visszavonas_felirat(),
            format!("Visszavonás: {nev}"),
            "a névtár kulcsa: {kulcs}"
        );
    }
    // az ismeretlen szűrő neve a nyers kulcs marad, ahogy a PicasaPy-ban
    assert_eq!(
        Szerkeszto::betolt(0, "Plugin=1;".to_owned()).visszavonas_felirat(),
        "Visszavonás: Plugin"
    );
    Ok(())
}

/// A zöld pont (#1008) neveit a PicasaPy `ini/legacy_effects.py` `LEGACY_EFFECTS` listája adja.
#[test]
fn regi_effekt_csak_a_picasapy_listajanak_neveire_jelez() {
    for nev in [
        "radtint",
        "autobacklight",
        "fill",
        "linblur",
        "dir_sat",
        "dir_brite",
        "dir_sharp",
        "triple",
        "triple2",
        "triple3",
        "colorfix",
        "shadow",
        "whitept",
        "gamma",
        "contrast",
        "colortemp",
        "blur",
        "backlight",
        "rainbow",
        "autocontrast",
        "focalpixelate",
    ] {
        assert!(super::regi_effekt_a_lancban(&format!("{nev}=1;")), "{nev}");
        let vegyes = format!("sepia=1;{}=1,0.5;", nev.to_uppercase());
        assert!(super::regi_effekt_a_lancban(&vegyes), "{vegyes}");
    }
    for lanc in [
        "",
        ";",
        "sepia=1;",
        "bw=1;crop64=1,a0000000ffff;enhance=1;",
        "fill2=1;",
    ] {
        assert!(!super::regi_effekt_a_lancban(lanc), "{lanc}");
    }
}
