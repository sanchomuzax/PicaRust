//! A #928-as kör próbái: feliratos Visszaállítás a PicasaPy teljes mentési útja szerint,
//! elavult, sérült és írhatatlan állapotfájl.

use std::cell::Cell;
use std::fs;
use std::io;

use super::super::super::super::{kep_mentese_pontokkal, Pont};
use super::super::super::{
    eredeti_visszaallitasa, utolso_mentes_visszavonasa, visszaallitas_pontokkal,
};
use super::super::{jo, Eredmeny, Proba, FELIRAT_SOROK};
use super::{eredeti_ini_szovege, felirat_sorok};
use crate::mentes_masolat::eredeti::kep_mentese;

/// Két mentés után is visszajön a felirat: a futó PicasaPy-ben (`save_edited` kétszer, majd
/// `revert`) a `text` sor végig a mappa ini-jében marad, csak a `textactive` törlődik.
#[test]
fn ket_mentes_utan_is_visszajon_a_felirat_a_visszaallitaskor() -> Eredmeny {
    let proba = Proba::uj("felirat-vissza")?;
    proba.ini_modositas(FELIRAT_SOROK)?;
    jo(kep_mentese(&proba.kep))?;
    proba.ini_modositas("filters=bw=1;\r\n")?;
    jo(kep_mentese(&proba.kep))?;

    jo(eredeti_visszaallitasa(&proba.kep))?;

    assert_eq!(proba.bajtok()?, proba.bemenet);
    let ini = proba.ini()?;
    assert_eq!(felirat_sorok(&ini), 1, "a felirat nem jött vissza: {ini}");
    assert!(!ini.contains("textactive="), "{ini}");
    let eredeti_ini = eredeti_ini_szovege(&proba)?;
    assert_eq!(felirat_sorok(&eredeti_ini), 1, "{eredeti_ini}");
    assert!(eredeti_ini.contains("textactive=1"), "{eredeti_ini}");
    assert!(!eredeti_ini.contains("filters="), "{eredeti_ini}");

    // új mentés és visszavonás: a felirat a mentés előtti helyén marad
    proba.ini_modositas("filters=bw=1;\r\n")?;
    jo(kep_mentese(&proba.kep))?;
    jo(utolso_mentes_visszavonasa(&proba.kep))?;
    assert_eq!(proba.bajtok()?, proba.bemenet);
    assert_eq!(felirat_sorok(&proba.ini()?), 1);
    Ok(())
}

/// A PicasaPy teljes `save_edited` útján a fő ini `text` sora marad meg a mentésben; a `revert`
/// törli a `textactive` sort, amit a szerkesztő újranyitáskor aktívnak értelmez. A PicaRust
/// saját mentésállapotából ezért a korábban aktív feliratnak is vissza kell kerülnie a fő ini-be.
#[test]
fn picasapy_teljes_mentesi_ut_utan_a_visszaallitas_aktiv_feliratot_ad() -> Eredmeny {
    let proba = Proba::uj("felirat-teljes-ut")?;
    proba.ini_modositas(FELIRAT_SOROK)?;
    jo(kep_mentese(&proba.kep))?;

    jo(eredeti_visszaallitasa(&proba.kep))?;

    assert_eq!(proba.bajtok()?, proba.bemenet);
    let ini = proba.ini()?;
    assert_eq!(felirat_sorok(&ini), 1, "a PicasaPy teljes útja: {ini}");
    assert!(
        !ini.contains("textactive="),
        "a Revert törli ezt a sort: {ini}"
    );
    let szakasz = jo(pr_ini::iras::betolt_vagy_ures(
        &proba.mappa.join(".picasa.ini"),
    ))?;
    let szakasz = szakasz.section("kep.jpg").ok_or("hiányzó képszakasz")?;
    assert!(
        !crate::exportalas::bekapcsolt_feliratok(szakasz.get("text"), szakasz.get("textactive"))
            .is_empty(),
        "a hiányzó textactive a PicasaPy szerint aktív feliratot jelent: {ini}"
    );
    Ok(())
}

#[test]
fn irhatatlan_allapotfajl_nelkul_a_felirat_nelkuli_mentes_sikerul() -> Eredmeny {
    let proba = Proba::uj("allapot-irhatatlan-felirat-nelkul")?;
    proba.ini_modositas("filters=bw=1;\r\nrotate=rotate(1)\r\n")?;
    let elotte = proba.bajtok()?;

    let eredmeny = kep_mentese_pontokkal(&proba.kep, &|pont| {
        if pont == Pont::AllapotAtnevezes {
            Err(io::Error::from(io::ErrorKind::PermissionDenied))
        } else {
            Ok(())
        }
    });

    jo(eredmeny)?;
    assert_ne!(proba.bajtok()?, elotte, "a képmentés nem történt meg");
    assert!(!eredeti_ini_szovege(&proba)?.contains("text="));
    Ok(())
}

#[test]
fn a_picasapy_undo_utan_ujrairt_pillanatkephez_nem_hasznalhato_regi_allapot() -> Eredmeny {
    let proba = Proba::uj("picasapy-undo-uj-mentes")?;
    proba.ini_modositas("filters=sepia=1;\r\nrotate=rotate(1)\r\n")?;
    jo(kep_mentese(&proba.kep))?;

    let pillanatkep = proba
        .mappa
        .join(".picasaoriginals/.picasapy-snapshots/kep.1.jpg");
    let allapot = proba.allapotfajl(1);
    let allapot_ideje = jo(jo(fs::metadata(&allapot))?.modified())?;
    let mentett_elotti = jo(fs::read(&pillanatkep))?;
    // A PicasaPy undo törli az 1-es pillanatképet, az új save ugyanazon a sorszámon újat ír.
    jo(fs::write(&proba.kep, &mentett_elotti))?;
    jo(fs::remove_file(&pillanatkep))?;
    jo(fs::remove_file(
        proba.mappa.join(".picasaoriginals/kep.jpg"),
    ))?;
    jo(fs::write(&pillanatkep, &mentett_elotti))?;
    let fajl = jo(fs::File::options().write(true).open(&pillanatkep))?;
    jo(fajl.set_times(
        fs::FileTimes::new().set_modified(allapot_ideje + std::time::Duration::from_secs(2)),
    ))?;
    jo(fs::write(&proba.kep, b"PicasaPy uj mentett kep"))?;

    jo(utolso_mentes_visszavonasa(&proba.kep))?;

    let fo_ini = proba.ini()?;
    let eredeti_ini = eredeti_ini_szovege(&proba)?;
    assert!(
        !fo_ini.contains("rotate="),
        "régi forgatás került vissza: {fo_ini}"
    );
    assert!(
        !eredeti_ini.contains("rotate="),
        "a régi forgatás az eredeti ini-ben maradt: {eredeti_ini}"
    );
    Ok(())
}

#[test]
fn hianyzo_vagy_serult_allapot_mellett_a_visszavonas_torli_az_eredeti_forgatast() -> Eredmeny {
    for (nev, serult) in [("hianyzo", false), ("serult", true)] {
        let proba = Proba::uj(&format!("allapot-{nev}-forgatas"))?;
        proba.ini_modositas("filters=sepia=1;\r\nrotate=rotate(1)\r\nflipped=flipped(1)\r\n")?;
        jo(kep_mentese(&proba.kep))?;
        let allapot = proba.allapotfajl(1);
        if serult {
            jo(fs::write(&allapot, b"serult allapot"))?;
        } else {
            jo(fs::remove_file(allapot))?;
        }
        assert!(eredeti_ini_szovege(&proba)?.contains("rotate=rotate(1)"));

        jo(utolso_mentes_visszavonasa(&proba.kep))?;

        let eredeti_ini = eredeti_ini_szovege(&proba)?;
        assert!(!eredeti_ini.contains("rotate="), "{nev}: {eredeti_ini}");
        assert!(!eredeti_ini.contains("flipped="), "{nev}: {eredeti_ini}");
    }
    Ok(())
}

#[test]
fn allapot_atiras_hibaja_utan_a_visszavonas_sem_hozza_vissza_a_forgatast() -> Eredmeny {
    let proba = Proba::uj("allapot-atiras-hiba")?;
    proba.ini_modositas("filters=sepia=1;\r\nrotate=rotate(1)\r\n")?;
    jo(kep_mentese(&proba.kep))?;
    let allapot_hiba = Cell::new(false);

    jo(visszaallitas_pontokkal(&proba.kep, &|pont| {
        if pont == Pont::AllapotAtnevezes {
            allapot_hiba.set(true);
            Err(io::Error::other("állapot átírási próbahiba"))
        } else {
            Ok(())
        }
    }))?;

    assert!(
        allapot_hiba.get(),
        "a próbapont nem érte el az állapot átírását"
    );
    assert!(!eredeti_ini_szovege(&proba)?.contains("rotate="));
    jo(utolso_mentes_visszavonasa(&proba.kep))?;
    assert!(!proba.ini()?.contains("rotate="));
    assert!(!eredeti_ini_szovege(&proba)?.contains("rotate="));
    Ok(())
}

/// A Visszaállítás csak a hiányzó feliratsort teszi vissza: a mentés óta beírt, még nem
/// mentett felirat a PicasaPy szerint megmarad.
#[test]
fn a_visszaallitas_nem_irja_felul_a_mentes_ota_beirt_feliratot() -> Eredmeny {
    let proba = Proba::uj("felirat-ujabb")?;
    proba.ini_modositas(FELIRAT_SOROK)?;
    jo(kep_mentese(&proba.kep))?;
    proba.ini_modositas(&FELIRAT_SOROK.replace("PicasaPy7327", "UjFelirat"))?;

    jo(eredeti_visszaallitasa(&proba.kep))?;

    let ini = proba.ini()?;
    assert_eq!(felirat_sorok(&ini), 1, "{ini}");
    assert!(
        ini.contains("UjFelirat"),
        "a régi felirat írta felül: {ini}"
    );
    Ok(())
}

/// A Visszaállítás által visszatett, majd törölt feliratot egy későbbi Visszaállítás nem
/// hozza vissza a régi mentés állapotából.
#[test]
fn a_torolt_felirat_egy_kesobbi_visszaallitasnal_nem_ter_vissza() -> Eredmeny {
    let proba = Proba::uj("felirat-torolt")?;
    proba.ini_modositas(FELIRAT_SOROK)?;
    jo(kep_mentese(&proba.kep))?;
    jo(eredeti_visszaallitasa(&proba.kep))?;
    let torolt: String = proba
        .ini()?
        .split_inclusive('\n')
        .filter(|sor| !sor.starts_with("text="))
        .collect();
    jo(fs::write(proba.mappa.join(".picasa.ini"), torolt))?;
    proba.ini_modositas("filters=bw=1;\r\n")?;
    jo(kep_mentese(&proba.kep))?;

    jo(eredeti_visszaallitasa(&proba.kep))?;

    let ini = proba.ini()?;
    assert_eq!(felirat_sorok(&ini), 0, "a törölt felirat visszajött: {ini}");
    Ok(())
}
