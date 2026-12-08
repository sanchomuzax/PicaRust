//! A mért táblák visszajátszása: a mentés sávja, a törlés megerősítése és a visszaállítás (#310).

use super::super::{
    szovegek, visszaallitas_hiba_uzenet, visszaallitas_siker_uzenet, Futtatas, Lemezfajta,
    MentesSav, Nyelv, Valasz, VisszaallitasKeres, VisszaallitoParbeszed,
};
use super::{
    dekodol, jel, lista, nev_szerint, nevekbol, sorok, tipus, Keszlet, PICASAPY_FUTAS,
    PICASAPY_SAV, PICASAPY_TORLES, PICASAPY_VISSZAALLITAS,
};

fn szam(mezo: &str) -> Result<usize, String> {
    mezo.parse().map_err(|_| format!("hibás szám: {mezo}"))
}

fn futtatas_jele(futtatas: Option<Futtatas>) -> &'static str {
    match futtatas {
        None => "-",
        Some(Futtatas::Mappa) => "mappa",
        Some(Futtatas::Lemezkep(Lemezfajta::Cd)) => "cd",
        Some(Futtatas::Lemezkep(Lemezfajta::Dvd)) => "dvd",
    }
}

fn sav_allapot(sav: &MentesSav<'_>) -> Vec<String> {
    vec![
        sav.fejlec().angol.to_owned(),
        sav.mehet_felirat().angol.to_owned(),
        jel(sav.mehet_engedelyezett()),
        jel(sav.szerkesztes_engedelyezett()),
        jel(sav.torles_latszik()),
        jel(sav.torles_engedelyezett()),
        jel(sav.keszletvalaszto_latszik()),
        jel(sav.kimenet_latszik()),
        jel(sav.visszaallitas_latszik()),
        jel(sav.megszakitas_latszik()),
        jel(sav.mindet_engedelyezett()),
        jel(sav.egyiket_sem_engedelyezett()),
        futtatas_jele(sav.futtatas()).to_owned(),
    ]
}

#[test]
fn a_mentes_savja_a_picasapy_szerint() -> Result<(), String> {
    for sor in sorok(PICASAPY_SAV)? {
        let [eset, tipusok, kivalasztott, mentetlen, pipalt, fut, fajta, vart @ ..] =
            sor.as_slice()
        else {
            return Err(format!("hibás sor: {sor:?}"));
        };
        let nevek: Vec<String> = (0..lista(tipusok).len()).map(|i| format!("k{i}")).collect();
        let meglevok = nevekbol(&nevek)
            .into_iter()
            .zip(lista(tipusok))
            .map(|(k, kulcs)| {
                Ok(Keszlet {
                    tipus: tipus(kulcs)?,
                    ..k
                })
            })
            .collect::<Result<Vec<_>, String>>()?;
        let azonosito = usize::try_from(kivalasztott.parse::<i64>().unwrap_or(-1))
            .ok()
            .and_then(|hely| meglevok.get(hely))
            .map(|k| k.azonosito);
        let sav = MentesSav {
            keszletek: &meglevok,
            kivalasztott: azonosito,
            mentetlen_mappak: szam(mentetlen)?,
            pipalt_mappak: szam(pipalt)?,
            fut: *fut == "1",
            lemezfajta: if *fajta == "0" {
                Lemezfajta::Cd
            } else {
                Lemezfajta::Dvd
            },
        };
        assert_eq!(sav_allapot(&sav), vart, "{eset}");
    }
    Ok(())
}

fn torles_sora(sor: &[&str]) -> Result<(), String> {
    let [eset, nevek, torlendo, maradek @ ..] = sor else {
        return Err(format!("hibás sor: {sor:?}"));
    };
    let nevek = lista(nevek)
        .into_iter()
        .map(dekodol)
        .collect::<Result<Vec<_>, _>>()?;
    let meglevok = nev_szerint(nevekbol(&nevek));
    let torlendo = dekodol(torlendo)?;
    let valasztott = meglevok.iter().find(|k| k.nev == torlendo);
    let valasztott = valasztott.ok_or("nincs ilyen készlet")?.azonosito;
    let sav = MentesSav {
        keszletek: &meglevok,
        kivalasztott: Some(valasztott),
        mentetlen_mappak: 0,
        pipalt_mappak: 0,
        fut: false,
        lemezfajta: Lemezfajta::Cd,
    };
    let megerosites = sav.torles_megerosites();
    if maradek == ["nem_elerheto"] {
        assert_eq!(megerosites, None, "{eset}");
        return Ok(());
    }
    let [cim, uzenet, gombok, jelolo, valasz, maradt, ujra] = maradek else {
        return Err(format!("hibás sor: {sor:?}"));
    };
    let megerosites = megerosites.ok_or("nincs megerősítés")?;
    // eltérés: a cím a spec 10.2 szerint a készlet-címe, a PicasaPy a gomb feliratát adja
    assert_eq!(*cim, szovegek::SAV_TORLES.angol, "{eset}");
    assert_eq!(megerosites.cim(), szovegek::TORLES_CIM, "{eset}");
    assert_eq!(megerosites.uzenet(Nyelv::Angol), dekodol(uzenet)?, "{eset}");
    let feliratok = megerosites.gombok().map(|gomb| gomb.angol);
    assert_eq!(lista(gombok), feliratok, "{eset}");
    assert_eq!(
        *jelolo,
        format!("1~{}~0", megerosites.jelolo().angol),
        "{eset}"
    );
    if *valasz == "-" {
        return Ok(());
    }
    let valaszt = match valasz.trim_start_matches("jelolt_") {
        "igen" => Valasz::Igen,
        "nem" => Valasz::Nem,
        "megse" => Valasz::Megse,
        _ => return Err(format!("ismeretlen válasz: {valasz}")),
    };
    let torolt = megerosites.valaszol(valaszt);
    let marad: Vec<String> = meglevok
        .iter()
        .filter(|k| Some(k.azonosito) != torolt)
        .map(|k| k.nev.clone())
        .collect();
    let vart = lista(maradt)
        .into_iter()
        .map(dekodol)
        .collect::<Result<Vec<_>, _>>()?;
    assert_eq!(marad, vart, "{eset}");
    // a „ne kérdezze újra" jelölőnek nincs hatása: a következő törlés is kérdez
    if *ujra == "1" {
        assert!(sav.torles_megerosites().is_some(), "{eset}");
    }
    Ok(())
}

#[test]
fn a_torles_megerositese_a_picasapy_szerint_a_cim_a_spec_szerint() -> Result<(), String> {
    for sor in sorok(PICASAPY_TORLES)? {
        torles_sora(&sor)?;
    }
    Ok(())
}

fn parbeszed_allapot(
    parbeszed: &VisszaallitoParbeszed,
    hivasok: &[VisszaallitasKeres],
    uzenet: &str,
) -> Vec<String> {
    let utolso = hivasok
        .last()
        .map_or_else(|| "-".to_owned(), |k| format!("{}~{}", k.forras, k.cel));
    vec![
        parbeszed.forras().to_owned(),
        parbeszed.cel().to_owned(),
        parbeszed.hibaszoveg().to_owned(),
        utolso,
        hivasok.len().to_string(),
        jel(parbeszed.nyitva()),
        jel(parbeszed.fut()),
        jel(parbeszed.gomb_engedelyezett()),
        jel(parbeszed.megse_engedelyezett()),
        uzenet.to_owned(),
    ]
}

#[test]
fn a_visszaallito_parbeszed_a_picasapy_szerint() -> Result<(), String> {
    let mut parbeszed = VisszaallitoParbeszed::nyit();
    let mut hivasok = Vec::new();
    let mut uzenet = String::new();
    for sor in sorok(PICASAPY_VISSZAALLITAS)? {
        let [eset, lepes, vart @ ..] = sor.as_slice() else {
            return Err(format!("hibás sor: {sor:?}"));
        };
        let (fajta, adat) = lepes.split_once('=').unwrap_or((lepes, ""));
        let adat = dekodol(adat)?;
        match fajta {
            "nyit" => {
                parbeszed = VisszaallitoParbeszed::nyit();
                hivasok.clear();
                uzenet.clear();
            }
            "forras" => parbeszed = parbeszed.with_forras(&adat),
            "cel" => parbeszed = parbeszed.with_cel(&adat),
            "indit" => {
                let (kovetkezo, keres) = parbeszed.inditas(Nyelv::Angol);
                parbeszed = kovetkezo;
                hivasok.extend(keres);
            }
            "megse" => parbeszed = parbeszed.megse(),
            "siker" => {
                let (darab, kihagyott) = adat.split_once(',').ok_or("hibás siker-lépés")?;
                let szamok = (szam(darab)?, szam(kihagyott)?);
                let (kovetkezo, szoveg) = parbeszed.siker(Nyelv::Angol, szamok.0, szamok.1);
                parbeszed = kovetkezo;
                uzenet = szoveg;
            }
            "hiba" => parbeszed = parbeszed.hiba(&adat),
            "ujranyit" => {
                assert!(!parbeszed.megse().nyitva(), "{eset}");
                parbeszed = VisszaallitoParbeszed::nyit();
            }
            _ => return Err(format!("ismeretlen lépés: {lepes}")),
        }
        let vart = vart
            .iter()
            .map(|m| dekodol(m))
            .collect::<Result<Vec<_>, _>>()?;
        if vart.first().map(String::as_str) == Some("zarva") {
            assert!(!parbeszed.nyitva(), "{eset}: {lepes}");
            assert_eq!(vart.get(1), Some(&uzenet), "{eset}: {lepes}");
        } else {
            assert_eq!(
                parbeszed_allapot(&parbeszed, &hivasok, &uzenet),
                vart,
                "{eset}: {lepes}"
            );
        }
    }
    Ok(())
}

#[test]
fn a_valodi_visszaallitas_zaro_uzenetei() -> Result<(), String> {
    let mut darab = 0;
    for sor in sorok(PICASAPY_FUTAS)? {
        let [eset, fajta, adat, vart] = sor.as_slice() else {
            return Err(format!("hibás sor: {sor:?}"));
        };
        let vart = dekodol(vart)?;
        if *fajta == "siker" {
            let (v, k) = adat.split_once('~').ok_or("hibás darabszám")?;
            let kapott = visszaallitas_siker_uzenet(Nyelv::Angol, szam(v)?, szam(k)?);
            assert_eq!(kapott, vart, "{eset}");
        } else {
            let kapott = visszaallitas_hiba_uzenet(Nyelv::Angol, &dekodol(adat)?);
            assert_eq!(kapott, vart, "{eset}");
        }
        darab += 1;
    }
    assert_eq!(darab, 3);
    Ok(())
}
