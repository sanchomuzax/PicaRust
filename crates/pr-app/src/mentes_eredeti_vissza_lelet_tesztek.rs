//! A második független átnézés leletei (#873): felirat, hosszú név, hibaágak.

use std::cell::Cell;
use std::fs;
use std::io;
use std::path::Path;

use super::super::super::{kep_mentese_pontokkal, Pont};
use super::super::{
    allapotfajl, eredeti_visszaallitasa, utolso_mentes_visszavonasa, vedett_kep_irasa,
    visszaallitas_pontokkal, visszavonas_pontokkal,
};
use super::{jo, Eredmeny, Proba, FELIRAT_SOROK};
use crate::mentes_masolat::eredeti::kep_mentese;

const ELTER: &str = "a korábbi fájlállapot teljes visszaállítása sem sikerült";

fn felirat_sorok(ini: &str) -> usize {
    ini.lines().filter(|sor| sor.starts_with("text=")).count()
}

fn eredeti_ini_szovege(proba: &Proba) -> Result<String, String> {
    Ok(String::from_utf8_lossy(&proba.eredeti_ini()?).into_owned())
}

#[test]
fn a_felirat_nelkuli_masodik_mentes_visszavonasa_nem_adja_vissza_a_raegetett_feliratot() -> Eredmeny
{
    let proba = Proba::uj("felirat-ketszer")?;
    proba.ini_modositas(FELIRAT_SOROK)?;
    jo(kep_mentese(&proba.kep))?;
    let elso = proba.bajtok()?;
    proba.ini_modositas("filters=bw=1;\r\n")?;
    jo(kep_mentese(&proba.kep))?;

    jo(utolso_mentes_visszavonasa(&proba.kep))?;

    assert_eq!(proba.bajtok()?, elso);
    let ini = proba.ini()?;
    assert!(
        !ini.contains("text="),
        "a ráégetett felirat visszajött: {ini}"
    );
    assert!(!ini.contains("textactive="), "{ini}");
    // az első mentés visszavonása viszont visszaadja: az a kép még felirat nélküli
    jo(utolso_mentes_visszavonasa(&proba.kep))?;
    assert_eq!(proba.bajtok()?, proba.bemenet);
    let ini = proba.ini()?;
    assert_eq!(felirat_sorok(&ini), 1, "{ini}");
    assert!(ini.contains("textactive=1"), "{ini}");
    Ok(())
}

#[test]
fn a_visszaallitas_a_meg_ki_nem_egetett_feliratot_szerkeszthetoen_adja_vissza() -> Eredmeny {
    let proba = Proba::uj("felirat-vissza")?;
    proba.ini_modositas(FELIRAT_SOROK)?;
    jo(kep_mentese(&proba.kep))?;
    proba.ini_modositas("filters=bw=1;\r\n")?;
    jo(kep_mentese(&proba.kep))?;

    jo(eredeti_visszaallitasa(&proba.kep))?;

    assert_eq!(proba.bajtok()?, proba.bemenet);
    let ini = proba.ini()?;
    assert_eq!(felirat_sorok(&ini), 1, "{ini}");
    assert!(!ini.contains("textactive="), "{ini}");
    assert!(!eredeti_ini_szovege(&proba)?.contains("text="));

    // új mentés és visszavonás: a felirat egyszer van meg, a kép az eredeti
    jo(kep_mentese(&proba.kep))?;
    assert!(!proba.ini()?.contains("text="));
    jo(utolso_mentes_visszavonasa(&proba.kep))?;
    assert_eq!(proba.bajtok()?, proba.bemenet);
    let ini = proba.ini()?;
    assert_eq!(felirat_sorok(&ini), 1, "{ini}");
    Ok(())
}

#[test]
fn a_visszaallitas_utan_torolt_felirat_nem_tamad_fel_a_visszavonassal() -> Eredmeny {
    let proba = Proba::uj("felirat-torolt")?;
    proba.ini_modositas(FELIRAT_SOROK)?;
    jo(kep_mentese(&proba.kep))?;
    jo(eredeti_visszaallitasa(&proba.kep))?;
    // a felhasználó a visszakapott feliratot törli, és mást szerkeszt
    let ini: String = proba
        .ini()?
        .split_inclusive('\n')
        .filter(|sor| !sor.starts_with("text="))
        .collect();
    jo(fs::write(proba.mappa.join(".picasa.ini"), ini))?;
    proba.ini_modositas("filters=bw=1;\r\n")?;
    jo(kep_mentese(&proba.kep))?;

    jo(utolso_mentes_visszavonasa(&proba.kep))?;

    let ini = proba.ini()?;
    assert!(!ini.contains("text="), "{ini}");
    Ok(())
}

#[test]
fn irhatatlan_allapotfajl_mellett_a_mentes_sikerul_es_a_regi_felirat_nem_jon_vissza() -> Eredmeny {
    let proba = Proba::uj("allapot-irhatatlan")?;
    proba.ini_modositas(FELIRAT_SOROK)?;
    jo(kep_mentese(&proba.kep))?;
    let elso = proba.bajtok()?;
    // a második mentés állapotfájlja helyén mappa áll: nem írható
    jo(fs::create_dir(proba.allapotfajl(2)))?;
    proba.ini_modositas("filters=bw=1;\r\n")?;

    assert_eq!(kep_mentese(&proba.kep), Ok(()));
    assert_ne!(proba.bajtok()?, elso);
    jo(utolso_mentes_visszavonasa(&proba.kep))?;
    assert_eq!(proba.bajtok()?, elso);
    let ini = proba.ini()?;
    assert!(!ini.contains("text="), "{ini}");
    Ok(())
}

#[test]
fn hosszu_ekezetes_nevu_kep_mentese_es_visszavonasa_sikerul() -> Eredmeny {
    let proba = Proba::uj("hosszu")?;
    // 224 bájt: a kép ideiglenes neve még belefér a 255 bájtba
    let nev = format!("{}.jpg", "á".repeat(110));
    let kep = proba.mappa.join(&nev);
    jo(fs::write(&kep, &proba.bemenet))?;
    let ini_ut = proba.mappa.join(".picasa.ini");
    let ini = format!("[{nev}]\r\nfilters=sepia=1;\r\nrotate=rotate(1)\r\n");
    jo(fs::write(&ini_ut, ini))?;

    assert_eq!(kep_mentese(&kep), Ok(()));
    jo(utolso_mentes_visszavonasa(&kep))?;

    assert_eq!(jo(fs::read(&kep))?, proba.bemenet);
    let ini = jo(fs::read_to_string(&ini_ut))?;
    assert!(ini.contains("rotate=rotate(1)"), "{ini}");
    Ok(())
}

#[test]
fn az_allapotfajl_neve_nagyon_hosszu_kepnevnel_is_belefer_a_255_bajtba() -> Eredmeny {
    let proba = Proba::uj("allapotnev")?;
    let nevek = [
        format!("{}a.1.jpg", "ő".repeat(120)),
        format!("{}b.1.jpg", "ő".repeat(120)),
    ];
    let mut allapotok = Vec::new();
    for nev in &nevek {
        let allapot = allapotfajl(&proba.mappa.join(nev));
        let fajlnev = allapot
            .file_name()
            .map(|n| n.to_string_lossy().into_owned());
        let fajlnev = fajlnev.ok_or("nincs fájlnév")?;
        assert!(fajlnev.len() <= 255, "{}", fajlnev.len());
        assert!(fajlnev.ends_with(".picarust-state"), "{fajlnev}");
        jo(fs::write(&allapot, b"x"))?;
        allapotok.push(allapot);
    }
    assert_ne!(allapotok[0], allapotok[1], "a két név nem eshet egybe");
    Ok(())
}

#[test]
fn az_allapotfajl_zarolt_atnevezeset_ujraprobalja() -> Eredmeny {
    let proba = Proba::uj("allapot-zarolt")?;
    let hivas = Cell::new(0);
    let pont = |pont: Pont| -> io::Result<()> {
        if pont == Pont::AllapotAtnevezes {
            hivas.set(hivas.get() + 1);
            if hivas.get() == 1 {
                return Err(io::Error::from(io::ErrorKind::PermissionDenied));
            }
        }
        Ok(())
    };

    assert_eq!(kep_mentese_pontokkal(&proba.kep, &pont), Ok(()));

    // az állapotfájl zárolt cseréje és az ismétlése
    assert_eq!(hivas.get(), 2);
    assert!(proba.allapotfajl(1).is_file());
    Ok(())
}

type Muvelet = fn(&Path, &dyn Fn(Pont) -> io::Result<()>) -> Result<(), super::super::Hiba>;

const MUVELETEK: [(&str, &str, Muvelet); 2] = [
    ("revert", "A visszaállítás meghiúsult", |ut, pont| {
        visszaallitas_pontokkal(ut, pont)
    }),
    ("undo", "A visszavonás meghiúsult", |ut, pont| {
        visszavonas_pontokkal(ut, pont)
    }),
];

#[test]
fn a_vissza_nem_irhato_ini_kulon_uzenetet_ad() -> Eredmeny {
    for (nev, kezdet, muvelet) in MUVELETEK {
        let proba = Proba::uj(&format!("gorgetes-ini-{nev}"))?;
        jo(kep_mentese(&proba.kep))?;
        // a mentés utáni szerkesztés: legyen a mappa ini-jében visszaírandó sor
        proba.ini_modositas("filters=bw=1;\r\n")?;
        let ini_ut = proba.mappa.join(".picasa.ini");
        let elrontja = |pont: Pont| -> io::Result<()> {
            if pont != Pont::Ini {
                return Ok(());
            }
            // az ini a régi nevén olvasható tovább, a helyén mappa: a visszaírása elbukik
            let mut irt = fs::read(&ini_ut)?;
            irt.extend_from_slice(b"[idegen]\r\nstar=yes\r\n");
            fs::write(ini_ut.with_file_name("Picasa.ini"), irt)?;
            fs::remove_file(&ini_ut)?;
            fs::create_dir(&ini_ut)?;
            Err(io::Error::other("szándékos hiba"))
        };

        let hiba = format!("{:?}", muvelet(&proba.kep, &elrontja));

        assert!(hiba.contains(kezdet), "{nev}: {hiba}");
        assert!(hiba.contains(ELTER), "{nev}: {hiba}");
    }
    Ok(())
}

#[test]
fn a_vissza_nem_irhato_kepnel_az_uzenet_megnevezi_az_eredetit() -> Eredmeny {
    for (nev, kezdet, muvelet) in MUVELETEK {
        let proba = Proba::uj(&format!("gorgetes-kep-{nev}"))?;
        jo(kep_mentese(&proba.kep))?;
        let csere = Cell::new(0);
        // az ini-írás elbukik, és a kép visszaírásának cseréje is
        let elrontja = |pont: Pont| -> io::Result<()> {
            if pont == Pont::Atnevezes {
                csere.set(csere.get() + 1);
            }
            if pont == Pont::Ini || (pont == Pont::Atnevezes && csere.get() > 1) {
                return Err(io::Error::other("szándékos hiba"));
            }
            Ok(())
        };

        let hiba = format!("{:?}", muvelet(&proba.kep, &elrontja));

        assert!(hiba.contains(kezdet), "{nev}: {hiba}");
        assert!(hiba.contains(ELTER), "{nev}: {hiba}");
        assert!(
            hiba.contains("az érintetlen eredeti itt található:"),
            "{nev}: {hiba}"
        );
        assert!(hiba.contains(".picasaoriginals"), "{nev}: {hiba}");
    }
    Ok(())
}

#[test]
fn a_kepcsere_hibaja_semmit_nem_valtoztat() -> Eredmeny {
    for (nev, _, muvelet) in MUVELETEK {
        let proba = Proba::uj(&format!("kepcsere-{nev}"))?;
        jo(kep_mentese(&proba.kep))?;
        let (kep, ini, eredetik) = (proba.bajtok()?, proba.ini()?, proba.eredeti_ini()?);
        let kepek = proba.eredetik_kepei();
        let elrontja = |pont: Pont| -> io::Result<()> {
            if pont == Pont::Atnevezes {
                return Err(io::Error::other("szándékos hiba"));
            }
            Ok(())
        };

        assert_eq!(
            muvelet(&proba.kep, &elrontja),
            Err(super::super::Hiba::Lemez(2)),
            "{nev}"
        );

        assert_eq!(proba.bajtok()?, kep, "{nev}");
        assert_eq!(proba.ini()?, ini, "{nev}");
        assert_eq!(proba.eredeti_ini()?, eredetik, "{nev}");
        assert_eq!(proba.eredetik_kepei(), kepek, "{nev}");
        let maradek = jo(fs::read_dir(&proba.mappa))?
            .filter_map(Result::ok)
            .any(|b| b.file_name().to_string_lossy().contains(".mentes-"));
        assert!(!maradek, "{nev}: ideiglenes fájl maradt");
    }
    Ok(())
}

#[test]
fn a_ketertelmu_regi_pillanatkep_kulon_uzenetet_ad() -> Eredmeny {
    let proba = Proba::uj("ketertelmu")?;
    jo(kep_mentese(&proba.kep))?;
    let eredetik = proba.mappa.join(".picasaoriginals");
    let regi = eredetik.join("kep.1.jpg");
    jo(fs::rename(
        eredetik.join(".picasapy-snapshots/kep.1.jpg"),
        &regi,
    ))?;
    // önálló kép ugyanazon a néven: nem dönthető el, kié a példány
    jo(fs::write(proba.mappa.join("kep.1.jpg"), b"masik kep"))?;
    let kep = proba.bajtok()?;

    let hiba = format!("{:?}", utolso_mentes_visszavonasa(&proba.kep));

    assert!(
        hiba.contains("A legutóbbi mentést nem tudjuk visszavonni ennél a képnél: kep.jpg."),
        "{hiba}"
    );
    assert!(hiba.contains("illő fájl (kep.1.jpg)"), "{hiba}");
    assert!(!hiba.contains('\u{2014}'), "nagykötőjel: {hiba}");
    assert_eq!(proba.bajtok()?, kep);
    assert!(regi.is_file());
    Ok(())
}

/// A sorvégekkel együtt vett sorok, a mentés saját, időfüggő sorai nélkül.
fn idegen_sorok(ini: &str) -> String {
    ini.split_inclusive('\n')
        .filter(|sor| {
            !["backuphash=", "moddate=", "filters="]
                .iter()
                .any(|kulcs| sor.starts_with(kulcs))
        })
        .collect()
}

#[test]
fn sikeres_muveletnel_az_idegen_sorok_bajtra_megmaradnak() -> Eredmeny {
    const INI: &str = "; megjegyzés elöl\r\n[kep.jpg]\r\nzz=utolsó  \r\nfilters=sepia=1;\r\n\
        star=yes\r\naa = szóközös érték\r\n\r\n[masik.jpg]\nLF=sor\n[Picasa]\r\nname=Nyár\r\n";
    for (nev, _, muvelet) in MUVELETEK {
        let proba = Proba::uj(&format!("bajtra-{nev}"))?;
        jo(fs::write(proba.mappa.join(".picasa.ini"), INI))?;
        jo(kep_mentese(&proba.kep))?;

        let elotte = proba.ini()?;

        jo(muvelet(&proba.kep, &|_| Ok(())))?;

        assert_eq!(idegen_sorok(&proba.ini()?), idegen_sorok(INI), "{nev}");
        let masolat = jo(fs::read_to_string(proba.mappa.join(".picasa.ini.bak")))?;
        assert_eq!(masolat, elotte, "{nev}: a művelet előtti ini másolata");
    }
    Ok(())
}

#[cfg(unix)]
#[test]
fn halozati_mappan_nincs_kulso_modositas_figyelmeztetes() -> Eredmeny {
    let proba = Proba::uj("halozat")?;
    jo(kep_mentese(&proba.kep))?;
    jo(fs::write(&proba.kep, b"masik program irta"))?;
    assert!(super::super::kulso_valtozas(&proba.kep));
    // a `//` előtag hálózati útvonalat jelöl, és ugyanarra a fájlra mutat
    let mut halozati = std::ffi::OsString::from("/");
    halozati.push(jo(fs::canonicalize(&proba.kep))?);

    assert!(!super::super::kulso_valtozas(Path::new(&halozati)));
    Ok(())
}

#[test]
fn irasvedett_kepnel_is_visszaall_a_fajlido() -> Eredmeny {
    let proba = Proba::uj("irasvedett-ido")?;
    let ido = |ut: &Path| jo(fs::metadata(ut).and_then(|adat| adat.modified()));
    let eredeti_ido = ido(&proba.kep)?;
    jo(kep_mentese(&proba.kep))?;
    let mut jogok = jo(fs::metadata(&proba.kep))?.permissions();
    jogok.set_readonly(true);
    jo(fs::set_permissions(&proba.kep, jogok))?;

    jo(utolso_mentes_visszavonasa(&proba.kep))?;

    assert_eq!(ido(&proba.kep)?, eredeti_ido);
    assert_eq!(proba.bajtok()?, proba.bemenet);
    Ok(())
}

/// A windowsos út Linuxon is futtatható része: a védelem csak a csere idejére kerül le.
#[test]
fn a_vedett_kep_csereje_utan_es_hibaja_utan_is_vedett_marad() -> Eredmeny {
    let proba = Proba::uj("vedett-csere")?;
    let mut jogok = jo(fs::metadata(&proba.kep))?.permissions();
    jogok.set_readonly(true);
    jo(fs::set_permissions(&proba.kep, jogok.clone()))?;
    let vedett = || jo(fs::metadata(&proba.kep)).map(|adat| adat.permissions().readonly());
    let mappa = proba.kep.parent().ok_or("nincs mappa")?;
    let fajlok = || jo(fs::read_dir(mappa)).map(Iterator::count);
    let elotte = fajlok()?;

    let hibas = |_pont: Pont| Err(io::Error::other("a csere elbukik"));
    assert!(vedett_kep_irasa(&proba.kep, b"uj", Some(jogok.clone()), None, &hibas).is_err());
    assert_eq!(proba.bajtok()?, proba.bemenet);
    assert!(vedett()?, "a hibaág után");
    assert_eq!(fajlok()?, elotte, "átmeneti fájl maradt");

    jo(vedett_kep_irasa(
        &proba.kep,
        b"uj",
        Some(jogok),
        None,
        &|_pont| Ok(()),
    ))?;
    assert_eq!(proba.bajtok()?, b"uj");
    assert!(vedett()?, "a csere után");
    assert_eq!(fajlok()?, elotte, "átmeneti fájl maradt");
    Ok(())
}
