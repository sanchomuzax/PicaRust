//! A db3-átvétel összevetése a PicasaPy `db3_atvetel.mappa_atvetel` futtatott kimenetével.

use std::collections::HashSet;

use pr_ini::db3_atvetel::{mappa_atvetel, AtvetelJelentes, Db3Arc, Db3Foto};
use pr_ini::IniDocument;

struct Foto {
    nev: &'static str,
    kulcsszavak: &'static [&'static str],
    szelesseg: Option<f64>,
    hosszusag: Option<f64>,
    arcok: &'static [(&'static str, &'static str)],
    prioritas: Option<f64>,
    albumok: &'static [(&'static str, f64)],
}

struct Eset {
    nev: &'static str,
    bemenet: &'static str,
    fotok: &'static [Foto],
    jogosult: Option<&'static [&'static str]>,
    vart: &'static str,
    /// sorrend, kulcsszó, hely, arc, kihagyott
    jelentes: [u64; 5],
}

include!("data/db3_atvetel_expected.rs");

fn hexbol(hex: &str) -> Result<Vec<u8>, String> {
    (0..hex.len())
        .step_by(2)
        .map(|i| u8::from_str_radix(&hex[i..i + 2], 16).map_err(|hiba| hiba.to_string()))
        .collect()
}

fn foto(adat: &Foto) -> Db3Foto {
    Db3Foto {
        nev: adat.nev.to_owned(),
        kulcsszavak: adat.kulcsszavak.iter().map(|s| (*s).to_owned()).collect(),
        szelesseg: adat.szelesseg,
        hosszusag: adat.hosszusag,
        arcok: adat
            .arcok
            .iter()
            .map(|(rect, nev)| Db3Arc {
                rect: (*rect).to_owned(),
                nev: (*nev).to_owned(),
            })
            .collect(),
        kezi_prioritas: adat.prioritas,
        album_helyek: adat
            .albumok
            .iter()
            .map(|(token, hely)| ((*token).to_owned(), *hely))
            .collect(),
    }
}

#[test]
fn az_atvetel_egyezik_a_picasapy_kimenetevel() -> Result<(), String> {
    for eset in ESETEK {
        let bemenet = IniDocument::parse(&hexbol(eset.bemenet)?).map_err(|h| h.to_string())?;
        let fotok: Vec<Db3Foto> = eset.fotok.iter().map(foto).collect();
        let jogosult: Option<HashSet<String>> = eset
            .jogosult
            .map(|lista| lista.iter().map(|s| (*s).to_owned()).collect());
        let mut sorszam = 0_u32;
        let mut azonosito = || {
            sorszam += 1;
            format!("a{sorszam}")
        };
        let (kimenet, jelentes) =
            mappa_atvetel(&bemenet, &fotok, jogosult.as_ref(), &mut azonosito)
                .map_err(|hiba| hiba.to_string())?;
        let szoveg = String::from_utf8(kimenet.serialize().map_err(|h| h.to_string())?)
            .map_err(|h| h.to_string())?;
        let vart = String::from_utf8(hexbol(eset.vart)?).map_err(|h| h.to_string())?;
        assert_eq!(szoveg, vart, "{}: az ini tartalma", eset.nev);
        let [sorrend, kulcsszo, hely, arc, kihagyott] = eset.jelentes;
        assert_eq!(
            jelentes,
            AtvetelJelentes {
                mappak: 0,
                sorrend,
                kulcsszo,
                hely,
                arc,
                kihagyott,
            },
            "{}: a jelentés",
            eset.nev
        );
    }
    Ok(())
}
