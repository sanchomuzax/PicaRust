//! A #928-as kör próbái: feliratos Visszaállítás a PicasaPy teljes mentési útja szerint,
//! elavult, sérült és írhatatlan állapotfájl.

use std::cell::Cell;
use std::fs;
use std::io;
use std::path::PathBuf;
use std::time::{Duration, UNIX_EPOCH};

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

/// Az állapotfájl cserélő átnevezése mindig elbukik.
fn irhatatlan(pont: Pont) -> io::Result<()> {
    if pont == Pont::AllapotAtnevezes {
        Err(io::Error::other("állapot írási próbahiba"))
    } else {
        Ok(())
    }
}

fn pillanatkep(proba: &Proba, sorszam: u32) -> PathBuf {
    proba.mappa.join(format!(
        ".picasaoriginals/.picasapy-snapshots/kep.{sorszam}.jpg"
    ))
}

/// A mappa ini-jéből kivett `text` sor, ahogy a felhasználó törli a feliratot.
fn felirat_torlese(proba: &Proba) -> Eredmeny {
    let torolt: String = proba
        .ini()?
        .split_inclusive('\n')
        .filter(|sor| !sor.starts_with("text="))
        .collect();
    jo(fs::write(proba.mappa.join(".picasa.ini"), torolt))
}

fn kepek_egyeznek(egyik: &[u8], masik: &[u8]) -> Result<bool, String> {
    let kepek = jo(image::load_from_memory(egyik))?.to_rgb8();
    let masik = jo(image::load_from_memory(masik))?.to_rgb8();
    Ok(kepek == masik)
}

#[test]
fn irhatatlan_allapotfajl_mellett_a_megorzendo_nelkuli_mentes_sikerul() -> Eredmeny {
    let proba = Proba::uj("allapot-irhatatlan-semmi")?;
    proba.ini_modositas("filters=bw=1;\r\n")?;
    let elotte = proba.bajtok()?;

    jo(kep_mentese_pontokkal(&proba.kep, &irhatatlan))?;

    assert_ne!(proba.bajtok()?, elotte, "a képmentés nem történt meg");
    assert!(!proba.allapotfajl(1).exists());
    Ok(())
}

/// Megőrzendő forgatás vagy tükrözés mellett az írhatatlan állapotfájl megállítja a mentést.
#[test]
fn irhatatlan_allapotfajl_mellett_a_forgatas_nem_veszhet_el() -> Eredmeny {
    for (nev, sorok) in [
        ("forgatas", "filters=bw=1;\r\nrotate=rotate(1)\r\n"),
        ("tukrozes", "filters=bw=1;\r\nflipped=flipped(1)\r\n"),
    ] {
        let proba = Proba::uj(&format!("allapot-irhatatlan-{nev}"))?;
        proba.ini_modositas(sorok)?;
        let (kep, ini) = (proba.bajtok()?, proba.ini()?);

        assert!(
            kep_mentese_pontokkal(&proba.kep, &irhatatlan).is_err(),
            "{nev}: a mentés sikert jelzett"
        );
        assert_eq!(proba.bajtok()?, kep, "{nev}");
        assert_eq!(proba.ini()?, ini, "{nev}");
        assert!(proba.eredeti_ini()?.is_empty(), "{nev}");
        assert!(!proba.mappa.join(".picasaoriginals").exists(), "{nev}");
    }
    Ok(())
}

/// A korábbi mentés összesített forgatása sem veszhet el a következő mentéssel.
#[test]
fn irhatatlan_allapotfajl_mellett_a_korabbi_mentes_forgatasa_nem_veszhet_el() -> Eredmeny {
    let proba = Proba::uj("allapot-irhatatlan-korabbi")?;
    proba.ini_modositas("rotate=rotate(1)\r\n")?;
    jo(kep_mentese(&proba.kep))?;
    proba.ini_modositas("filters=bw=1;\r\n")?;
    let (kep, ini, eredetik) = (proba.bajtok()?, proba.ini()?, proba.eredeti_ini()?);

    assert!(kep_mentese_pontokkal(&proba.kep, &irhatatlan).is_err());

    assert_eq!(proba.bajtok()?, kep);
    assert_eq!(proba.ini()?, ini);
    assert_eq!(proba.eredeti_ini()?, eredetik);
    Ok(())
}

/// A rejtett felirat a mappa ini-jében maradt: a felhasználó törlése végleges.
#[test]
fn a_torolt_rejtett_felirat_nem_ter_vissza_a_visszaallitaskor() -> Eredmeny {
    let proba = Proba::uj("felirat-rejtett-torolt")?;
    proba.ini_modositas(&FELIRAT_SOROK.replace("textactive=1", "textactive=0"))?;
    proba.ini_modositas("filters=bw=1;\r\n")?;
    jo(kep_mentese(&proba.kep))?;
    assert_eq!(
        felirat_sorok(&proba.ini()?),
        1,
        "a rejtett felirat ott marad"
    );
    felirat_torlese(&proba)?;

    jo(eredeti_visszaallitasa(&proba.kep))?;

    let ini = proba.ini()?;
    assert_eq!(felirat_sorok(&ini), 0, "a törölt felirat visszajött: {ini}");
    Ok(())
}

/// A legutóbbi mentés dönt: a ráégetett felirat után írt, majd törölt rejtett felirat után a
/// régi sem jön vissza.
#[test]
fn a_raegetett_utan_irt_es_torolt_rejtett_felirat_utan_a_regi_sem_ter_vissza() -> Eredmeny {
    let proba = Proba::uj("felirat-rejtett-utana")?;
    proba.ini_modositas(FELIRAT_SOROK)?;
    jo(kep_mentese(&proba.kep))?;
    let rejtett = FELIRAT_SOROK
        .replace("textactive=1", "textactive=0")
        .replace("PicasaPy7327", "Rejtett");
    proba.ini_modositas(&rejtett)?;
    jo(kep_mentese(&proba.kep))?;
    felirat_torlese(&proba)?;

    jo(eredeti_visszaallitasa(&proba.kep))?;

    let ini = proba.ini()?;
    assert_eq!(felirat_sorok(&ini), 0, "{ini}");
    Ok(())
}

/// A Visszaállítás a `text` sort visszatette a mappa ini-jébe; a visszavonás olyan képet ad
/// vissza, amelyen a felirat már rajta van, ezért a sor kikerül, és a kész képen egyszer látszik.
#[test]
fn a_visszaallitas_utani_visszavonas_egyszer_adja_a_feliratot() -> Eredmeny {
    let proba = Proba::uj("felirat-vissza-undo")?;
    proba.ini_modositas(FELIRAT_SOROK)?;
    jo(kep_mentese(&proba.kep))?;
    let elso = proba.bajtok()?;
    proba.ini_modositas("filters=bw=1;\r\n")?;
    jo(kep_mentese(&proba.kep))?;
    let masodik = proba.bajtok()?;
    jo(eredeti_visszaallitasa(&proba.kep))?;

    jo(utolso_mentes_visszavonasa(&proba.kep))?;

    assert_eq!(proba.bajtok()?, elso);
    let ini = proba.ini()?;
    assert_eq!(felirat_sorok(&ini), 0, "a felirat kétszer lenne: {ini}");
    proba.ini_modositas("filters=bw=1;\r\n")?;
    jo(kep_mentese(&proba.kep))?;
    assert!(
        kepek_egyeznek(&proba.bajtok()?, &masodik)?,
        "az újramentett képen a felirat nem egyszer látszik"
    );
    Ok(())
}

/// Több mentés láncán végig egyszer látszik a felirat, az utolsó visszavonás pedig visszaadja.
#[test]
fn harom_mentes_visszaallitas_es_harom_visszavonas_egyszer_adja_a_feliratot() -> Eredmeny {
    let proba = Proba::uj("felirat-lanc")?;
    proba.ini_modositas(FELIRAT_SOROK)?;
    jo(kep_mentese(&proba.kep))?;
    let elso = proba.bajtok()?;
    proba.ini_modositas("filters=bw=1;\r\n")?;
    jo(kep_mentese(&proba.kep))?;
    let masodik = proba.bajtok()?;
    proba.ini_modositas("filters=sepia=1;\r\n")?;
    jo(kep_mentese(&proba.kep))?;
    jo(eredeti_visszaallitasa(&proba.kep))?;

    for (vart, sorok) in [(&masodik, 0), (&elso, 0), (&proba.bemenet, 1)] {
        jo(utolso_mentes_visszavonasa(&proba.kep))?;
        assert_eq!(&proba.bajtok()?, vart);
        let ini = proba.ini()?;
        assert_eq!(felirat_sorok(&ini), sorok, "{ini}");
    }
    Ok(())
}

/// A Visszaállítás után beírt új felirat a visszavonás után is megmarad.
#[test]
fn a_visszaallitas_utan_irt_uj_felirat_a_visszavonas_utan_is_megmarad() -> Eredmeny {
    let proba = Proba::uj("felirat-vissza-uj")?;
    proba.ini_modositas(FELIRAT_SOROK)?;
    jo(kep_mentese(&proba.kep))?;
    proba.ini_modositas("filters=bw=1;\r\n")?;
    jo(kep_mentese(&proba.kep))?;
    jo(eredeti_visszaallitasa(&proba.kep))?;
    let uj = proba.ini()?.replace("PicasaPy7327", "UjFelirat");
    jo(fs::write(proba.mappa.join(".picasa.ini"), uj))?;

    jo(utolso_mentes_visszavonasa(&proba.kep))?;

    let ini = proba.ini()?;
    assert_eq!(felirat_sorok(&ini), 1, "{ini}");
    assert!(ini.contains("UjFelirat"), "{ini}");
    Ok(())
}

/// Az állapot érvényessége nem a fájlidőn áll: jövőbeli képidőnél (rossz fényképezőgép-óra)
/// is visszajön a forgatás.
#[test]
fn jovobeli_kepido_mellett_is_ervenyes_a_mentes_allapota() -> Eredmeny {
    let proba = Proba::uj("jovobeli-ido")?;
    let fajl = jo(fs::File::options().write(true).open(&proba.kep))?;
    jo(fajl.set_modified(UNIX_EPOCH + Duration::from_secs(4_102_444_800)))?;
    proba.ini_modositas("rotate=rotate(1)\r\n")?;
    jo(kep_mentese(&proba.kep))?;

    jo(utolso_mentes_visszavonasa(&proba.kep))?;

    let ini = proba.ini()?;
    assert!(ini.contains("rotate=rotate(1)"), "{ini}");
    Ok(())
}

/// Más programmal átírt pillanatkép régi állapotát a Visszaállítás nem írja újra, mert az
/// elavult adat így újra érvényesnek látszana.
#[test]
fn a_visszaallitas_az_ervenytelen_allapotot_nem_irja_ujra() -> Eredmeny {
    let proba = Proba::uj("allapot-ervenytelen")?;
    proba.ini_modositas("rotate=rotate(1)\r\n")?;
    jo(kep_mentese(&proba.kep))?;
    jo(fs::write(pillanatkep(&proba, 1), b"masik kepallapot"))?;
    let allapot = jo(fs::read(proba.allapotfajl(1)))?;

    jo(eredeti_visszaallitasa(&proba.kep))?;

    assert_eq!(jo(fs::read(proba.allapotfajl(1)))?, allapot);
    Ok(())
}

/// Az első állapotfájl írási hibája után a többi mentés forgatása is elfelejtődik.
#[test]
fn az_elso_allapot_hiba_utan_a_tobbi_mentes_forgatasa_is_elfelejtodik() -> Eredmeny {
    let proba = Proba::uj("allapot-lanc-hiba")?;
    proba.ini_modositas("rotate=rotate(1)\r\n")?;
    jo(kep_mentese(&proba.kep))?;
    proba.ini_modositas("rotate=rotate(1)\r\n")?;
    jo(kep_mentese(&proba.kep))?;
    let hibazott = Cell::new(false);

    jo(visszaallitas_pontokkal(&proba.kep, &|pont| {
        if pont == Pont::AllapotAtnevezes && !hibazott.replace(true) {
            Err(io::Error::other("állapot átírási próbahiba"))
        } else {
            Ok(())
        }
    }))?;

    jo(utolso_mentes_visszavonasa(&proba.kep))?;
    let ini = proba.ini()?;
    assert!(!ini.contains("rotate="), "{ini}");
    Ok(())
}

#[test]
fn a_picasapy_undo_utan_ujrairt_pillanatkephez_nem_hasznalhato_regi_allapot() -> Eredmeny {
    let proba = Proba::uj("picasapy-undo-uj-mentes")?;
    proba.ini_modositas("filters=sepia=1;\r\nrotate=rotate(1)\r\n")?;
    jo(kep_mentese(&proba.kep))?;

    // A PicasaPy undo törli az 1-es pillanatképet, a képet közben más program átírja, az új
    // PicasaPy mentés pedig ugyanazon a sorszámon a mostani bájtokról készít pillanatképet.
    jo(fs::remove_file(pillanatkep(&proba, 1)))?;
    jo(fs::remove_file(
        proba.mappa.join(".picasaoriginals/kep.jpg"),
    ))?;
    jo(fs::write(pillanatkep(&proba, 1), b"mas program kepe"))?;
    jo(fs::write(&proba.kep, b"PicasaPy uj mentett kep"))?;

    jo(utolso_mentes_visszavonasa(&proba.kep))?;

    let fo_ini = proba.ini()?;
    let eredeti_ini = eredeti_ini_szovege(&proba)?;
    assert!(
        !fo_ini.contains("rotate="),
        "régi forgatás került vissza: {fo_ini}"
    );
    assert!(
        eredeti_ini.contains("rotate=rotate(1)"),
        "a PicasaPy az eredetik forgatását meghagyja: {eredeti_ini}"
    );
    Ok(())
}

/// Állapot nélkül a PicasaPy `undo_save` szerint csak a `filters`, `moddate`, `text` és
/// `textactive` sor kerül ki az eredetik ini-jéből: a forgatás és tükrözés marad, akár
/// PicaRust, akár más program írta, és akár több mentés láncából áll össze.
#[test]
fn hianyzo_vagy_serult_allapot_mellett_a_visszavonas_meghagyja_a_forgatast() -> Eredmeny {
    for (nev, serult, mentesek) in [
        ("hianyzo", false, 1),
        ("serult", true, 1),
        ("lanc", false, 2),
    ] {
        let proba = Proba::uj(&format!("allapot-{nev}-forgatas"))?;
        proba.ini_modositas("filters=sepia=1;\r\nrotate=rotate(1)\r\nflipped=flipped(1)\r\n")?;
        jo(kep_mentese(&proba.kep))?;
        if mentesek == 2 {
            proba.ini_modositas("filters=bw=1;\r\n")?;
            jo(kep_mentese(&proba.kep))?;
        }
        let allapot = proba.allapotfajl(mentesek);
        if serult {
            jo(fs::write(&allapot, b"serult allapot"))?;
        } else {
            jo(fs::remove_file(allapot))?;
        }

        jo(utolso_mentes_visszavonasa(&proba.kep))?;

        let eredeti_ini = eredeti_ini_szovege(&proba)?;
        assert!(eredeti_ini.contains("rotate="), "{nev}: {eredeti_ini}");
        assert!(eredeti_ini.contains("flipped="), "{nev}: {eredeti_ini}");
        for kulcs in ["filters=", "moddate="] {
            assert!(!eredeti_ini.contains(kulcs), "{nev}: {kulcs} {eredeti_ini}");
        }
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

/// A méret nélküli régi alak olvasható, és rá a pillanatkép fájlidejének szabálya él.
#[test]
fn a_regi_alaku_allapot_olvashato_es_a_fajlido_szabalya_el_ra() -> Eredmeny {
    for (nev, frissebb, visszajon) in [("regi-ido", false, true), ("regi-ujabb", true, false)] {
        let proba = Proba::uj(&format!("allapot-{nev}"))?;
        proba.ini_modositas("rotate=rotate(1)\r\n")?;
        jo(kep_mentese(&proba.kep))?;
        let allapot = proba.allapotfajl(1);
        let mut bajtok = jo(fs::read(&allapot))?;
        // a 4-es alak csak a verziót jelölő bájtban és a záró méretben tér el
        let verzio = b"PicaRust #873\0".len();
        assert_eq!(bajtok[verzio], 5);
        bajtok[verzio] = 4;
        bajtok.truncate(bajtok.len() - 8);
        jo(fs::write(&allapot, bajtok))?;
        if frissebb {
            let ido = jo(jo(fs::metadata(&allapot))?.modified())? + Duration::from_secs(2);
            let fajl = jo(fs::File::options().write(true).open(pillanatkep(&proba, 1)))?;
            jo(fajl.set_modified(ido))?;
        }

        jo(utolso_mentes_visszavonasa(&proba.kep))?;

        let ini = proba.ini()?;
        assert_eq!(ini.contains("rotate=rotate(1)"), visszajon, "{nev}: {ini}");
    }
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
