//! A részleges képadat-hiba mintái a PicasaPy futtatott kimenete ellen (#316). A tábla a szülő
//! modulban van, a mintalista a `tests/valtozas_mintak.py` `_RESZLEGES_MINTAK` listájával azonos.
//!
//! A hiba valódi fájlrendszeres hiba, és a mappafigyelő lépése valódi bejárásból indul: a hibásnak
//! szánt kép a képtáron kívüli célra mutató fájllink, amelynek a célja megszűnik, illetve be nem
//! járható mappába kerül. A rendes fájlon injektált hibát a `pr-scan` `stat_hiba` tesztjei fedik.

use std::collections::HashSet;
use std::path::{Path, PathBuf};
use std::sync::mpsc;

use super::{
    fajlt_ir, jogokat_allit, jogtalanul, konyvtar, mappafigyelo_lepes, torol, EngedelyVisszaallito,
    TesztMappa, PICASAPY_RESZLEGES_MERES,
};

#[derive(Clone, Copy)]
struct Reszleges {
    nev: &'static str,
    /// A hibás képek.
    hibas: &'static [&'static str],
    elozo_beolvasas: bool,
    /// Az első beolvasás előtt létrehozott további képek.
    kepek: &'static [&'static str],
    /// Az első beolvasás után létrehozott, hosszabbra átírt, illetve törölt útvonalak.
    uj: &'static [&'static str],
    atirt: &'static [&'static str],
    torolt: &'static [&'static str],
}

const ALAPFA: [&str; 4] = ["album/a.jpg", "album/b.jpg", "album/c.jpg", "testver/t.jpg"];
const MINDEN_ALBUMKEP: &[&str] = &["album/a.jpg", "album/b.jpg", "album/c.jpg"];
const ALKEP: &str = "album/al/al.jpg";

const ALAPMINTA: Reszleges = Reszleges {
    nev: "",
    hibas: &["album/b.jpg"],
    elozo_beolvasas: true,
    kepek: &[],
    uj: &[],
    atirt: &[],
    torolt: &[],
};

const RESZLEGES_MINTAK: [Reszleges; 11] = [
    Reszleges {
        nev: "friss_index_reszleges_hiba",
        elozo_beolvasas: false,
        ..ALAPMINTA
    },
    Reszleges {
        nev: "reszleges_hiba",
        ..ALAPMINTA
    },
    Reszleges {
        nev: "reszleges_hiba_uj_testverkep",
        uj: &["album/d.jpg"],
        ..ALAPMINTA
    },
    Reszleges {
        nev: "reszleges_hiba_atirt_testverkep",
        atirt: &["album/a.jpg"],
        ..ALAPMINTA
    },
    Reszleges {
        nev: "reszleges_hiba_torolt_testverkep",
        torolt: &["album/c.jpg"],
        ..ALAPMINTA
    },
    Reszleges {
        nev: "reszleges_hiba_atirt_hibas_kep",
        atirt: &["album/b.jpg"],
        ..ALAPMINTA
    },
    Reszleges {
        nev: "reszleges_hiba_uj_hibas_kep",
        hibas: &["album/d.jpg"],
        uj: &["album/d.jpg"],
        ..ALAPMINTA
    },
    Reszleges {
        nev: "reszleges_hiba_uj_almappakep",
        uj: &[ALKEP],
        ..ALAPMINTA
    },
    Reszleges {
        nev: "reszleges_hiba_torolt_almappa",
        kepek: &[ALKEP],
        torolt: &["album/al"],
        ..ALAPMINTA
    },
    Reszleges {
        nev: "teljes_hiba",
        hibas: MINDEN_ALBUMKEP,
        ..ALAPMINTA
    },
    Reszleges {
        nev: "teljes_hiba_almappaval",
        hibas: MINDEN_ALBUMKEP,
        kepek: &[ALKEP],
        ..ALAPMINTA
    },
];

/// A hiba előállítása a linkes képek célján.
#[derive(Clone, Copy)]
enum Hiba {
    TorottLink,
    ZartCel,
}

/// A linkes képek céljainak képtáron kívüli mappája.
fn kulso_mappa(gyoker: &Path) -> PathBuf {
    gyoker.with_file_name("kulso")
}

fn cel_utja(gyoker: &Path, nev: &str) -> Result<PathBuf, String> {
    Path::new(nev)
        .file_name()
        .map(|fajlnev| kulso_mappa(gyoker).join(fajlnev))
        .ok_or_else(|| format!("nincs fájlneve: {nev}"))
}

/// A hibásnak szánt kép a képtáron kívüli célra mutató fájllink, a többi rendes fájl.
fn kepet_ir(gyoker: &Path, nev: &str, minta: &Reszleges) -> Result<(), String> {
    let ut = gyoker.join(nev);
    if !minta.hibas.contains(&nev) {
        return fajlt_ir(&ut, b"kep");
    }
    let cel = cel_utja(gyoker, nev)?;
    fajlt_ir(&cel, b"kep")?;
    if let Some(szulo) = ut.parent() {
        std::fs::create_dir_all(szulo).map_err(|hiba| hiba.to_string())?;
    }
    std::os::unix::fs::symlink(cel, ut).map_err(|hiba| hiba.to_string())
}

fn fat_modosit(gyoker: &Path, minta: &Reszleges) -> Result<(), String> {
    for nev in minta.uj {
        kepet_ir(gyoker, nev, minta)?;
    }
    for nev in minta.atirt {
        fajlt_ir(&gyoker.join(nev), b"hosszabb kep")?;
    }
    for nev in minta.torolt {
        torol(&gyoker.join(nev))?;
    }
    Ok(())
}

/// A minta hibás képeinek adatát olvashatatlanná teszi; a visszaadott őr a jogokat állítja vissza.
fn hibat_okoz(
    gyoker: &Path,
    minta: &Reszleges,
    hiba: Hiba,
) -> Result<Option<EngedelyVisszaallito>, String> {
    match hiba {
        Hiba::TorottLink => {
            for nev in minta.hibas {
                torol(&cel_utja(gyoker, nev)?)?;
            }
            Ok(None)
        }
        Hiba::ZartCel => {
            let ut = kulso_mappa(gyoker);
            jogokat_allit(&ut, 0o000)?;
            Ok(Some(EngedelyVisszaallito { ut, mod_: 0o755 }))
        }
    }
}

/// A képek `útvonal:méret` alakban, a gyökérhez képest, szövegként rendezve, mint a mérőben.
fn kepsorok(gyoker: &Path, mappak: &[pr_scan::Mappa]) -> Result<Vec<String>, String> {
    let mut sorok = mappak
        .iter()
        .flat_map(|mappa| mappa.fotok.iter())
        .map(|foto| {
            foto.ut
                .strip_prefix(gyoker)
                .map(|ut| format!("{}:{}", ut.display(), foto.meret))
                .map_err(|hiba| hiba.to_string())
        })
        .collect::<Result<Vec<_>, _>>()?;
    sorok.sort();
    Ok(sorok)
}

/// Lefuttat egy mintát az `alap` mappában, és a mérő sorával azonos alakú sort ad.
fn reszleges_sor(minta: &Reszleges, alap: &Path, hiba: Hiba) -> Result<String, String> {
    let gyoker = alap.join(minta.nev).join("keptar");
    for nev in ALAPFA.iter().chain(minta.kepek) {
        kepet_ir(&gyoker, nev, minta)?;
    }
    let mut elozo = if minta.elozo_beolvasas {
        konyvtar::fa_beolvas(&gyoker)
    } else {
        Vec::new()
    };
    let kezdo = kepsorok(&gyoker, &elozo)?;

    fat_modosit(&gyoker, minta)?;
    let _orzo = hibat_okoz(&gyoker, minta, hiba)?;
    let (ki, _be) = mpsc::channel();
    let lepes = |elozo: &mut Vec<pr_scan::Mappa>| {
        mappafigyelo_lepes(&gyoker, elozo, &mut HashSet::new(), &ki)
            .ok_or_else(|| "a mappafigyelő leállt".to_string())
    };
    let valtozott = lepes(&mut elozo)?;
    let sorok = kepsorok(&gyoker, &elozo)?;
    assert_eq!(valtozott, sorok != kezdo, "{}", minta.nev);
    // Tartós hibánál a megtartott rekord a következő lépésben is marad, új esemény nélkül.
    assert!(!lepes(&mut elozo)?, "{}", minta.nev);
    assert_eq!(kepsorok(&gyoker, &elozo)?, sorok, "{}", minta.nev);
    // Az induló beolvasásnak nincs korábbi állapota: azonos a friss indexes sorral.
    if !minta.elozo_beolvasas {
        let indulo = kepsorok(&gyoker, &konyvtar::fa_beolvas(&gyoker))?;
        assert_eq!(indulo, sorok, "{}", minta.nev);
    }
    Ok(format!(
        "{}|{}|{}|{}\n",
        minta.nev,
        kezdo.len(),
        sorok.len(),
        sorok.join(",")
    ))
}

fn reszleges_tabla(alap: &Path, hiba: Hiba) -> Result<String, String> {
    RESZLEGES_MINTAK
        .iter()
        .map(|minta| reszleges_sor(minta, alap, hiba))
        .collect()
}

#[test]
fn a_picasapy_reszleges_adathiba_kimenete_egyezik_torott_fajllinkkel() -> Result<(), String> {
    let alap = TesztMappa::uj()?;
    assert_eq!(
        reszleges_tabla(&alap, Hiba::TorottLink)?,
        PICASAPY_RESZLEGES_MERES
    );
    Ok(())
}

#[test]
fn a_picasapy_reszleges_adathiba_kimenete_egyezik_be_nem_jarhato_cellal() -> Result<(), String> {
    jogtalanul(
        "a_picasapy_reszleges_adathiba_kimenete_egyezik_be_nem_jarhato_cellal",
        |alap| {
            assert_eq!(
                reszleges_tabla(alap, Hiba::ZartCel)?,
                PICASAPY_RESZLEGES_MERES
            );
            Ok(())
        },
    )
}
