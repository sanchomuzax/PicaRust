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

// A #928 3. pontja szerint frissítve: a PicasaPy `revert` nem hozza vissza a ráégetett feliratot
// a mappa ini-jébe, és az eredetik ini-jéből is csak a `filters` (meg a PicaRust `rotate`/`flipped`)
// kerül ki; a `text` és `textactive` ott marad.
#[test]
fn a_visszaallitas_a_picasapy_szerint_nem_hozza_vissza_aktivnak_a_feliratot() -> Eredmeny {
    let proba = Proba::uj("felirat-vissza")?;
    proba.ini_modositas(FELIRAT_SOROK)?;
    jo(kep_mentese(&proba.kep))?;
    proba.ini_modositas("filters=bw=1;\r\n")?;
    jo(kep_mentese(&proba.kep))?;

    jo(eredeti_visszaallitasa(&proba.kep))?;

    assert_eq!(proba.bajtok()?, proba.bemenet);
    let ini = proba.ini()?;
    assert_eq!(felirat_sorok(&ini), 0, "aktív felirat maradt: {ini}");
    assert!(!ini.contains("textactive="), "{ini}");
    let eredeti_ini = eredeti_ini_szovege(&proba)?;
    assert_eq!(felirat_sorok(&eredeti_ini), 1, "{eredeti_ini}");
    assert!(eredeti_ini.contains("textactive=1"), "{eredeti_ini}");
    assert!(!eredeti_ini.contains("filters="), "{eredeti_ini}");

    // új mentés és visszavonás: a korábbi felirat nem támad fel a mappa ini-jében
    proba.ini_modositas("filters=bw=1;\r\n")?;
    jo(kep_mentese(&proba.kep))?;
    jo(utolso_mentes_visszavonasa(&proba.kep))?;
    assert_eq!(proba.bajtok()?, proba.bemenet);
    assert!(!proba.ini()?.contains("text="));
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
    assert!(!ini.contains("textactive="), "a Revert törli ezt a sort: {ini}");
    let szakasz = jo(pr_ini::iras::betolt_vagy_ures(
        &proba.mappa.join(".picasa.ini"),
    ))?;
    let szakasz = szakasz.section("kep.jpg").ok_or("hiányzó képszakasz")?;
    assert!(
        !crate::exportalas::bekapcsolt_feliratok(
            szakasz.get("text"),
            szakasz.get("textactive")
        )
        .is_empty(),
        "a hiányzó textactive a PicasaPy szerint aktív feliratot jelent: {ini}"
    );
    Ok(())
}

/// Ha a `text` sort a Picasa tette az eredetik ini-jébe (állapotfájl nélkül), a Visszaállítás
/// nem másolja vissza a mappa ini-jébe, és egy újabb mentés visszavonása sem teszi láthatóvá.
#[test]
fn a_picasa_altal_eredeti_inibe_tett_felirat_visszaallitaskor_nem_valik_lathatova() -> Eredmeny {
    let proba = Proba::uj("felirat-picasa")?;
    proba.ini_modositas(FELIRAT_SOROK)?;
    jo(kep_mentese(&proba.kep))?;
    jo(fs::remove_file(proba.allapotfajl(1)))?;
    jo(fs::remove_file(
        proba
            .mappa
            .join(".picasaoriginals/.picasapy-snapshots/kep.1.jpg"),
    ))?;

    jo(eredeti_visszaallitasa(&proba.kep))?;

    assert_eq!(proba.bajtok()?, proba.bemenet);
    assert!(!proba.ini()?.contains("text="));
    assert!(eredeti_ini_szovege(&proba)?.contains("text="));

    proba.ini_modositas("filters=bw=1;\r\n")?;
    jo(kep_mentese(&proba.kep))?;
    jo(utolso_mentes_visszavonasa(&proba.kep))?;

    assert!(!proba.ini()?.contains("text="));
    Ok(())
}

// A #928 2. pontja szerint frissítve: írásvédett/írhatatlan állapotfájlnál a mentés nem törli ki
// a korábbi feliratot az eredetik ini-jéből, hanem hibával leáll és minden fájl marad a régi.
#[test]
fn irhatatlan_allapotfajl_mellett_a_korabbi_felirat_nem_veszhet_el() -> Eredmeny {
    let proba = Proba::uj("allapot-irhatatlan")?;
    proba.ini_modositas(FELIRAT_SOROK)?;
    jo(kep_mentese(&proba.kep))?;
    let elso = proba.bajtok()?;
    let eredeti_ini_elotte = proba.eredeti_ini()?;
    // a második mentés állapotfájlja helyén mappa áll: nem írható
    jo(fs::create_dir(proba.allapotfajl(2)))?;
    proba.ini_modositas("filters=bw=1;\r\n")?;

    assert!(kep_mentese(&proba.kep).is_err());
    assert_eq!(proba.bajtok()?, elso);
    assert_eq!(proba.eredeti_ini()?, eredeti_ini_elotte);
    assert!(eredeti_ini_szovege(&proba)?.contains("text="));
    assert!(eredeti_ini_szovege(&proba)?.contains("textactive=1"));

    jo(fs::remove_dir(proba.allapotfajl(2)))?;
    jo(utolso_mentes_visszavonasa(&proba.kep))?;
    assert_eq!(proba.bajtok()?, proba.bemenet);
    let ini = proba.ini()?;
    assert_eq!(felirat_sorok(&ini), 1, "{ini}");
    assert!(ini.contains("textactive=1"), "{ini}");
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
    jo(fs::remove_file(proba.mappa.join(".picasaoriginals/kep.jpg")))?;
    jo(fs::write(&pillanatkep, &mentett_elotti))?;
    let fajl = jo(fs::File::options().write(true).open(&pillanatkep))?;
    jo(fajl.set_times(
        fs::FileTimes::new()
            .set_modified(allapot_ideje + std::time::Duration::from_secs(2)),
    ))?;
    jo(fs::write(&proba.kep, b"PicasaPy uj mentett kep"))?;

    jo(utolso_mentes_visszavonasa(&proba.kep))?;

    let fo_ini = proba.ini()?;
    let eredeti_ini = eredeti_ini_szovege(&proba)?;
    assert!(!fo_ini.contains("rotate="), "régi forgatás került vissza: {fo_ini}");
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
        proba.ini_modositas(
            "filters=sepia=1;\r\nrotate=rotate(1)\r\nflipped=flipped(1)\r\n",
        )?;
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

    assert!(allapot_hiba.get(), "a próbapont nem érte el az állapot átírását");
    assert!(!eredeti_ini_szovege(&proba)?.contains("rotate="));
    jo(utolso_mentes_visszavonasa(&proba.kep))?;
    assert!(!proba.ini()?.contains("rotate="));
    assert!(!eredeti_ini_szovege(&proba)?.contains("rotate="));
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

#[test]
fn kivulrol_atirt_kep_visszavonasa_visszaadja_a_forgatast_es_torli_az_eredeti_inibol() -> Eredmeny {
    let proba = Proba::uj("kulso-forgatas-1")?;
    proba.ini_modositas("rotate=rotate(1)\r\nflipped=flipped(1)\r\n")?;
    jo(kep_mentese(&proba.kep))?;
    jo(fs::write(&proba.kep, b"kivulrol irt kep"))?;

    jo(utolso_mentes_visszavonasa(&proba.kep))?;

    assert_eq!(proba.bajtok()?, proba.bemenet);
    let ini = proba.ini()?;
    assert!(ini.contains("rotate=rotate(1)"), "{ini}");
    assert!(ini.contains("flipped=flipped(1)"), "{ini}");
    let eredeti_ini = eredeti_ini_szovege(&proba)?;
    assert!(!eredeti_ini.contains("rotate="), "{eredeti_ini}");
    assert!(!eredeti_ini.contains("flipped="), "{eredeti_ini}");

    // második mentés újabb forgatással, majd külső átírás és visszavonás: csak az első marad
    let proba2 = Proba::uj("kulso-forgatas-2")?;
    proba2.ini_modositas("rotate=rotate(1)\r\n")?;
    jo(kep_mentese(&proba2.kep))?;
    let elso = proba2.bajtok()?;
    proba2.ini_modositas("rotate=rotate(1)\r\n")?;
    jo(kep_mentese(&proba2.kep))?;
    assert!(eredeti_ini_szovege(&proba2)?.contains("rotate=rotate(2)"));
    jo(fs::write(&proba2.kep, b"kivulrol irt kep"))?;

    jo(utolso_mentes_visszavonasa(&proba2.kep))?;

    assert_eq!(proba2.bajtok()?, elso);
    let ini2 = proba2.ini()?;
    assert!(ini2.contains("rotate=rotate(1)"), "{ini2}");
    let eredeti_ini2 = eredeti_ini_szovege(&proba2)?;
    assert!(eredeti_ini2.contains("rotate=rotate(1)"), "{eredeti_ini2}");
    assert!(!eredeti_ini2.contains("rotate=rotate(2)"), "{eredeti_ini2}");
    Ok(())
}

/// Visszaállítás után a Mentés visszavonása a PicasaPy-ban sem a láncot, sem a forgatást nem
/// hozza vissza (`save_operations.py`, `revert` és `undo_save`).
#[test]
fn visszaallitas_utani_visszavonas_nem_hozza_vissza_a_forgatast() -> Eredmeny {
    let proba = Proba::uj("visszaallitas-utan")?;
    proba.ini_modositas("filters=sepia=1;\r\nrotate=rotate(1)\r\nflipped=flipped(1)\r\n")?;
    jo(kep_mentese(&proba.kep))?;
    jo(eredeti_visszaallitasa(&proba.kep))?;
    // a Visszaállítás utáni külső átírás sem hozza vissza a forgatást
    jo(fs::write(&proba.kep, b"kivulrol irt kep"))?;

    jo(utolso_mentes_visszavonasa(&proba.kep))?;

    assert_eq!(proba.bajtok()?, proba.bemenet);
    let ini = proba.ini()?;
    let eredeti_ini = eredeti_ini_szovege(&proba)?;
    for kulcs in ["filters=", "rotate=", "flipped="] {
        assert!(!ini.contains(kulcs), "{kulcs} maradt: {ini}");
        assert!(
            !eredeti_ini.contains(kulcs),
            "{kulcs} maradt: {eredeti_ini}"
        );
    }
    Ok(())
}

/// Ha nem a Visszaállítás, hanem egy másik program tette vissza az eredeti képet, a mentés
/// forgatása a visszavonással visszajön.
#[test]
fn kivulrol_visszatett_eredeti_mellett_a_visszavonas_visszaadja_a_forgatast() -> Eredmeny {
    let proba = Proba::uj("kulso-eredeti")?;
    proba.ini_modositas("rotate=rotate(1)\r\n")?;
    jo(kep_mentese(&proba.kep))?;
    jo(fs::write(&proba.kep, &proba.bemenet))?;

    jo(utolso_mentes_visszavonasa(&proba.kep))?;

    assert_eq!(proba.bajtok()?, proba.bemenet);
    assert!(proba.ini()?.contains("rotate=rotate(1)"));
    assert!(!eredeti_ini_szovege(&proba)?.contains("rotate="));
    Ok(())
}

/// Egy régi, egész másodperces fájlidő: a felesleges írás új fájlidőt adna.
fn regi_fajlido(ut: &std::path::Path) -> Result<std::time::SystemTime, String> {
    let ido = std::time::UNIX_EPOCH + std::time::Duration::from_secs(1_000_000_000);
    let fajl = jo(fs::File::options().write(true).open(ut))?;
    jo(fajl.set_modified(ido))?;
    Ok(ido)
}

#[test]
fn valtozas_nelkuli_irasvedett_eredeti_ini_mellett_a_visszavonas_es_visszaallitas_sikerul(
) -> Eredmeny {
    // 1) régi redo= mentés, nincs eredetik ini: a visszavonás nem hoz létre üres ini-t
    let proba = Proba::uj("felesleges-ures")?;
    jo(fs::write(
        proba.mappa.join(".picasa.ini"),
        "[kep.jpg]\r\nredo=sepia=1;\r\n",
    ))?;
    let pillanatok = proba.mappa.join(".picasaoriginals/.picasapy-snapshots");
    jo(fs::create_dir_all(&pillanatok))?;
    jo(fs::write(pillanatok.join("kep.1.jpg"), &proba.bemenet))?;
    jo(fs::write(&proba.kep, b"mentett"))?;

    jo(utolso_mentes_visszavonasa(&proba.kep))?;

    assert_eq!(proba.bajtok()?, proba.bemenet);
    assert!(!proba.mappa.join(".picasaoriginals/.picasa.ini").exists());
    assert!(proba.ini()?.contains("filters=sepia=1;"));

    // 2) írásvédett eredetik ini változás nélkül: sem a visszavonás, sem a visszaállítás nem akad el
    let proba2 = Proba::uj("felesleges-vedett")?;
    jo(fs::write(
        proba2.mappa.join(".picasa.ini"),
        "[kep.jpg]\r\nredo=sepia=1;\r\n",
    ))?;
    let pillanatok2 = proba2.mappa.join(".picasaoriginals/.picasapy-snapshots");
    jo(fs::create_dir_all(&pillanatok2))?;
    jo(fs::write(pillanatok2.join("kep.1.jpg"), &proba2.bemenet))?;
    jo(fs::write(
        proba2.mappa.join(".picasaoriginals/kep.jpg"),
        &proba2.bemenet,
    ))?;
    jo(fs::write(&proba2.kep, b"mentett"))?;
    let eredeti_ini = proba2.mappa.join(".picasaoriginals/.picasa.ini");
    jo(fs::write(&eredeti_ini, "[masik.jpg]\r\nstar=yes\r\n"))?;
    let ido2 = regi_fajlido(&eredeti_ini)?;
    let irhato2 = jo(fs::metadata(&eredeti_ini))?.permissions();
    let mut vedett2 = irhato2.clone();
    vedett2.set_readonly(true);
    jo(fs::set_permissions(&eredeti_ini, vedett2))?;

    let vissza = utolso_mentes_visszavonasa(&proba2.kep);
    // az első mentés visszavonása törli az eredeti másolatot: a visszaállításhoz új próba kell
    let proba3 = Proba::uj("felesleges-vedett-revert")?;
    jo(fs::create_dir_all(proba3.mappa.join(".picasaoriginals")))?;
    jo(fs::write(
        proba3.mappa.join(".picasaoriginals/kep.jpg"),
        &proba3.bemenet,
    ))?;
    jo(fs::write(&proba3.kep, b"mentett"))?;
    let eredeti_ini3 = proba3.mappa.join(".picasaoriginals/.picasa.ini");
    jo(fs::write(&eredeti_ini3, "[masik.jpg]\r\nstar=yes\r\n"))?;
    let ido3 = regi_fajlido(&eredeti_ini3)?;
    let irhato3 = jo(fs::metadata(&eredeti_ini3))?.permissions();
    let mut vedett3 = irhato3.clone();
    vedett3.set_readonly(true);
    jo(fs::set_permissions(&eredeti_ini3, vedett3))?;
    let visszaall = eredeti_visszaallitasa(&proba3.kep);
    let utani_idok = [&eredeti_ini, &eredeti_ini3]
        .map(|ini| jo(fs::metadata(ini).and_then(|adat| adat.modified())));
    jo(fs::set_permissions(&eredeti_ini, irhato2))?;
    jo(fs::set_permissions(&eredeti_ini3, irhato3))?;

    jo(vissza)?;
    jo(visszaall)?;
    assert_eq!(proba2.bajtok()?, proba2.bemenet);
    assert_eq!(proba3.bajtok()?, proba3.bemenet);
    // az írásvédelem egyes rendszereken nem állítja meg a fájlcserét: a fájlidő árulja el
    assert_eq!(utani_idok, [Ok(ido2), Ok(ido3)], "felesleges ini-írás");
    Ok(())
}

#[test]
fn a_visszaallitas_a_regi_originals_mappabol_is_helyreallit() -> Eredmeny {
    let proba = Proba::uj("regi-originals")?;
    let originals = proba.mappa.join("Originals");
    jo(fs::create_dir_all(&originals))?;
    jo(fs::write(originals.join("kep.jpg"), &proba.bemenet))?;
    jo(fs::write(
        originals.join(".picasa.ini"),
        format!("[kep.jpg]\r\nfilters=sepia=1;\r\nmoddate=abc\r\n{FELIRAT_SOROK}"),
    ))?;
    jo(fs::write(&proba.kep, b"szerkesztett kep"))?;
    jo(fs::write(
        proba.mappa.join(".picasa.ini"),
        "[kep.jpg]\r\nfilters=bw=1;\r\nrotate=rotate(1)\r\nstar=yes\r\n",
    ))?;

    assert!(super::super::van_mentett_masolat(std::slice::from_ref(
        &proba.kep
    )));
    jo(eredeti_visszaallitasa(&proba.kep))?;

    assert_eq!(proba.bajtok()?, proba.bemenet);
    let ini = proba.ini()?;
    assert!(!ini.contains("filters="), "{ini}");
    assert!(!ini.contains("rotate="), "{ini}");
    assert!(!ini.contains("text="), "{ini}");
    assert!(ini.contains("star=yes"), "{ini}");
    let regi_ini = jo(fs::read_to_string(originals.join(".picasa.ini")))?;
    assert!(!regi_ini.contains("filters="), "{regi_ini}");
    assert!(regi_ini.contains("moddate=abc"), "{regi_ini}");
    assert!(regi_ini.contains("text="), "{regi_ini}");
    assert!(originals.join("kep.jpg").is_file());
    Ok(())
}

#[test]
fn a_visszavonas_uj_backuphash_erteket_ir() -> Eredmeny {
    let proba = Proba::uj("backuphash")?;
    jo(kep_mentese(&proba.kep))?;
    let ini_ut = proba.mappa.join(".picasa.ini");
    let alap = proba.ini()?;
    let regivel = alap
        .lines()
        .map(|sor| {
            if sor.starts_with("backuphash=") {
                "backuphash=7"
            } else {
                sor
            }
        })
        .collect::<Vec<_>>()
        .join("\r\n")
        + "\r\n";
    jo(fs::write(&ini_ut, regivel))?;

    let elotte = jo(crate::szerkeszto::aktualis_backuphash())?;
    jo(utolso_mentes_visszavonasa(&proba.kep))?;
    let utana = jo(crate::szerkeszto::aktualis_backuphash())?;

    let kapott = proba
        .ini()?
        .lines()
        .find_map(|sor| sor.strip_prefix("backuphash="))
        .map(str::trim)
        .map(str::to_owned)
        .ok_or("hiányzó backuphash")?;
    assert_ne!(kapott, "7");
    assert!(
        kapott == elotte || kapott == utana,
        "kapott={kapott}, várt={elotte} vagy {utana}"
    );
    Ok(())
}
