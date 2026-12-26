//! A Poszter papírméretének megőrzése (#929): a késve érkező tárolt érték és a
//! korai OK nem írhatja felül sem a választást, sem a tárolt méretet.

use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, Instant};

use super::Kornyezet;
use crate::poszter_felulet::{Korlatok, Papir};

#[test]
fn a_masodik_papirmeret_elfogadas_es_ujranyitas_utan_megmarad() -> Result<(), String> {
    let mut k = Kornyezet::uj("papir")?;
    k.nyit_menubol()?;
    k.var_a_papirra()?;
    k.kattint(500.0, 324.0);
    k.kattint(500.0, 367.0);
    assert_eq!(k.allapot().get_papir_index(), 1);
    k.kattint(673.0, 402.0);
    let masodik = crate::poszter_papir::rendszer()[1];
    k.var_amig("a második méret mentése", |k| {
        k.tarolt_papir().as_deref() == Some(masodik)
    })?;
    k.nyit_ujra();
    k.var_a_papirra()?;
    assert!(k.allapot().get_nyitva());
    assert_eq!(k.allapot().get_papir_index(), 1, "a tárolt méret");
    Ok(())
}

static PAPIR_ELENGEDVE: AtomicBool = AtomicBool::new(false);

/// Addig nem válaszol, amíg a próba el nem engedi; a tárolt méret a második.
fn kesleltetett_papir(_: Option<PathBuf>) -> Papir {
    let hatarido = Instant::now() + Duration::from_secs(60);
    while !PAPIR_ELENGEDVE.load(Ordering::SeqCst) && Instant::now() < hatarido {
        std::thread::sleep(Duration::from_millis(5));
    }
    (["4x6", "8.5x11"], Some("8.5x11".to_owned()))
}

#[test]
fn a_kesve_erkezo_tarolt_meret_nem_irja_felul_a_valasztast() -> Result<(), String> {
    let korlatok = Korlatok {
        papir: kesleltetett_papir,
        ..Korlatok::default()
    };
    let mut k = Kornyezet::korlatokkal("keso-papir", korlatok)?;
    k.nyit_menubol()?;
    k.kattint(500.0, 324.0);
    k.kattint(500.0, 347.0);
    PAPIR_ELENGEDVE.store(true, Ordering::SeqCst);
    k.var_a_papirra()?;
    assert_eq!(
        k.allapot().get_papir_1().to_string(),
        "4x6",
        "a válasz megjött"
    );
    assert_eq!(k.allapot().get_papir_index(), 0, "a választás megmarad");
    Ok(())
}

static PAPIR_NEMA: AtomicBool = AtomicBool::new(false);

fn nema_papir(_: Option<PathBuf>) -> Papir {
    let hatarido = Instant::now() + Duration::from_secs(60);
    while !PAPIR_NEMA.load(Ordering::SeqCst) && Instant::now() < hatarido {
        std::thread::sleep(Duration::from_millis(5));
    }
    (["10x15", "20x25"], Some("20x25".to_owned()))
}

#[test]
fn az_ok_a_valasz_elott_nem_irja_felul_a_tarolt_meretet() -> Result<(), String> {
    let korlatok = Korlatok {
        papir: nema_papir,
        ..Korlatok::default()
    };
    let mut k = Kornyezet::korlatokkal("nema-papir", korlatok)?;
    k.beallitast_ir("paper", "20x25")?;
    k.var_amig("az előre tárolt méret", |k| {
        k.tarolt_papir().as_deref() == Some("20x25")
    })?;
    k.nyit_menubol()?;
    k.kattint(673.0, 402.0);
    assert!(!k.allapot().get_nyitva());
    // az író sorban dolgozik: ami ez előtt érkezett, már a lemezen van
    k.beallitast_ir("poszter-proba", "kesz")?;
    let gyorstar = k.gyoker.join("gyorstar");
    k.var_amig("az író utoléri a sort", |_| {
        crate::beallitas_tar::ertek(&gyorstar, "poszter-proba").as_deref() == Some("kesz")
    })?;
    PAPIR_NEMA.store(true, Ordering::SeqCst);
    assert_eq!(k.tarolt_papir().as_deref(), Some("20x25"));
    Ok(())
}
