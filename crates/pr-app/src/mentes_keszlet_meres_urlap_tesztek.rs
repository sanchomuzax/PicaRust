//! A mért táblák visszajátszása: szövegek, mappák, megnyitás, az Új/Módosítás űrlap (#310).

use super::super::{
    alap_keszletnev, lemezkep_alaphely, megnyitas, python_szerint_ures, qml_szerint_ures, szovegek,
    KeszletTerv, KeszletUrlap, Megnyitas, MentesHiba, Nyelv, Szoveg, VisszaallitoParbeszed,
};
use super::{
    dekodol, jel, keszlet, keszletek, lista, nev_szerint, nevekbol, nyelv, sorok, tartalom, tipus,
    Keszlet, KEPEK, PICASAPY_FEHER, PICASAPY_FOGLALT, PICASAPY_FOGLALT_KESZLETEK,
    PICASAPY_JELENETEK, PICASAPY_LEPESEK, PICASAPY_LEVAGOTT_JELEK, PICASAPY_MAPPAK,
    PICASAPY_MEGNYITAS, PICASAPY_SZOVEGEK,
};

/// A mért kulcshoz tartozó modellbeli szöveg.
fn modell_szoveg(kulcs: &str) -> Result<Szoveg, String> {
    use szovegek as s;
    Ok(match kulcs {
        "alapnev" => s::ALAP_KESZLETNEV,
        "cel_felirat" => s::CEL_FELIRAT,
        "cel_gomb" | "vissza_cel_gomb" => s::KIVALASZTAS,
        "fajlok_felirat" => s::FAJLOK_FELIRAT,
        "hiba_modositas" => s::HIBA_MODOSITAS,
        "hiba_nev_foglalt" => s::HIBA_NEV_FOGLALT,
        "hiba_nincs_cel" => s::HIBA_NINCS_CEL,
        "hiba_nincs_nev" => s::HIBA_NINCS_NEV,
        "nev_felirat" => s::NEV_FELIRAT,
        "sav_cim_kivalasztva" => s::SAV_CIM_KIVALASZTVA,
        "sav_cim_ures" => s::SAV_CIM_URES,
        "sav_egyiket_sem" => s::SAV_EGYIKET_SEM,
        "sav_keszlet" => s::SAV_KESZLET,
        "sav_kimenet_cd" => s::SAV_KIMENET_CD,
        "sav_kimenet_dvd" => s::SAV_KIMENET_DVD,
        "sav_megse" | "urlap_megse" | "torles_megse" | "vissza_megse" => s::MEGSE,
        "sav_megszakitas" => s::SAV_MEGSZAKITAS,
        "sav_mehet_kivalasztva" => s::SAV_MEHET_KIVALASZTVA,
        "sav_mehet_ures" => s::SAV_MEHET_URES,
        "sav_mindet" => s::SAV_MINDET,
        "sav_szerkesztes" => s::SAV_SZERKESZTES,
        "sav_torles" => s::SAV_TORLES,
        "sav_uj" => s::SAV_UJ,
        "sav_visszaallitas" => s::SAV_VISSZAALLITAS,
        "szuro_fenykepezogep" => s::SZURO_FENYKEPEZOGEP,
        "szuro_kepek" => s::SZURO_KEPEK,
        "szuro_minden" => s::SZURO_MINDEN,
        "tipus_cddvd" => s::TIPUS_CDDVD,
        "tipus_felirat" => s::TIPUS_FELIRAT,
        "tipus_lemez" => s::TIPUS_LEMEZ,
        "torles_igen" => s::IGEN,
        "torles_jelolo" => s::NE_KERDEZZE,
        "torles_nem" => s::NEM,
        "torles_uzenet" => s::TORLES_UZENET,
        "urlap_cim_szerkesztes" => s::URLAP_CIM_SZERKESZTES,
        "urlap_cim_uj" => s::URLAP_CIM_UJ,
        "urlap_gomb_szerkesztes" => s::URLAP_GOMB_SZERKESZTES,
        "urlap_gomb_uj" => s::URLAP_GOMB_UJ,
        "valaszto_cel" => s::VALASZTO_CEL,
        "valaszto_forras" => s::VALASZTO_FORRAS,
        "valaszto_lemezkep" => s::VALASZTO_LEMEZKEP,
        "valaszto_szuro_iso" => s::VALASZTO_SZURO_ISO,
        "valaszto_szuro_minden" => s::VALASZTO_SZURO_MINDEN,
        "valaszto_vissza" => s::VALASZTO_VISSZA,
        "vissza_cel_felirat" => s::VISSZA_CEL_FELIRAT,
        "vissza_cim" => s::VISSZA_CIM,
        "vissza_forras_felirat" => s::VISSZA_FORRAS_FELIRAT,
        "vissza_gomb" => s::VISSZA_GOMB,
        "vissza_hianyzik" => s::VISSZA_HIANYZIK,
        "vissza_hiba" => s::VISSZA_HIBA,
        "vissza_lemezkep_gomb" => s::VISSZA_LEMEZKEP_GOMB,
        "vissza_mappa_gomb" => s::VISSZA_MAPPA_GOMB,
        "vissza_siker" => s::VISSZA_SIKER,
        _ => return Err(format!("a mért kulcsnak nincs modellbeli párja: {kulcs}")),
    })
}

/// A törlés kérdése: a spec 10.2 a magyar név körül »%s« idézőjelet ír elő, a PicasaPy egyenest ad.
fn spec_szerinti_magyar(kulcs: &str, mert: String) -> Result<String, String> {
    if kulcs != "torles_uzenet" {
        return Ok(mert);
    }
    if !mert.contains("\"%1\"") {
        return Err(format!(
            "a PicasaPy kérdése már nem egyenes idézőjeles: {mert}"
        ));
    }
    Ok(mert.replace("\"%1\"", "»%1«"))
}

#[test]
fn a_feliratok_a_picasapy_szerint_a_torles_szovegei_a_spec_szerint() -> Result<(), String> {
    let mut mert_kulcsok = 0;
    for sor in sorok(PICASAPY_SZOVEGEK)? {
        let [kulcs, angol, magyar] = sor.as_slice() else {
            return Err(format!("hibás sor: {sor:?}"));
        };
        let angol = dekodol(angol)?;
        let magyar = spec_szerinti_magyar(kulcs, dekodol(magyar)?)?;
        if *kulcs == "torles_cim" {
            // eltérés: a PicasaPy a gomb feliratát adja címnek, a spec 10.2 a készlet-címet
            assert_eq!(
                (angol.as_str(), magyar.as_str()),
                ("Delete Set", "Készlet törlése")
            );
            assert_eq!(szovegek::TORLES_CIM.angol, "Backup Set");
            assert_eq!(szovegek::TORLES_CIM.magyar, "Mentési készlet");
        } else {
            let modell = modell_szoveg(kulcs)?;
            assert_eq!(
                (modell.angol, modell.magyar),
                (angol.as_str(), magyar.as_str()),
                "{kulcs}"
            );
        }
        mert_kulcsok += 1;
    }
    assert_eq!(mert_kulcsok, 58);
    Ok(())
}

#[test]
fn a_lemezkep_alaphelye_es_az_alapnev_a_picasapy_szerint() -> Result<(), String> {
    for sor in sorok(PICASAPY_MAPPAK)? {
        let [kepek, nyelve, alaphely, alapnev] = sor.as_slice() else {
            return Err(format!("hibás sor: {sor:?}"));
        };
        let nyelve = nyelv(nyelve)?;
        assert_eq!(
            posix(&lemezkep_alaphely(&dekodol(kepek)?, nyelve)),
            dekodol(alaphely)?,
            "{kepek}"
        );
        assert_eq!(alap_keszletnev(nyelve), *alapnev);
    }
    Ok(())
}

fn keszlet_mezok(keszletek: &[Keszlet]) -> Vec<(i64, String, &'static str, String, &'static str)> {
    keszletek
        .iter()
        .map(|k| {
            (
                k.azonosito,
                k.nev.clone(),
                k.tipus.kulcs(),
                posix(&k.cel),
                k.tartalom.szuro_kulcs(),
            )
        })
        .collect()
}

/// A mentési terv végrehajtása a listán: új sor vagy a szerkesztett cseréje, név szerint rendezve.
fn alkalmazva(elotte: &[Keszlet], terv: &KeszletTerv) -> Vec<Keszlet> {
    let azonosito = terv
        .azonosito
        .unwrap_or_else(|| elotte.iter().map(|k| k.azonosito).max().unwrap_or(0) + 1);
    let mentett = Keszlet {
        azonosito,
        nev: terv.nev.clone(),
        cel: terv.cel.clone(),
        tartalom: terv.tartalom,
        tipus: terv.tipus,
    };
    nev_szerint(
        elotte
            .iter()
            .filter(|k| k.azonosito != azonosito)
            .cloned()
            .chain([mentett])
            .collect(),
    )
}

#[test]
fn a_panel_nyitasakor_valasztott_keszlet_a_picasapy_szerint() -> Result<(), String> {
    for sor in sorok(PICASAPY_MEGNYITAS)? {
        let [eset, nevek, jegyzet, valasztott, utana, mezok] = sor.as_slice() else {
            return Err(format!("hibás sor: {sor:?}"));
        };
        let nevek = lista(nevek)
            .into_iter()
            .map(dekodol)
            .collect::<Result<Vec<_>, _>>()?;
        let elotte = nevekbol(&nevek);
        let jegyzet = if *jegyzet == "-" {
            String::new()
        } else {
            dekodol(jegyzet)?
        };
        let (nev, lista_utana) = match megnyitas(&elotte, &jegyzet, Nyelv::Angol, KEPEK) {
            Megnyitas::Meglevo(azonosito) => {
                let talalt = elotte.iter().find(|k| k.azonosito == azonosito);
                let nev = talalt.ok_or("ismeretlen azonosító")?.nev.clone();
                (nev, nev_szerint(elotte.clone()))
            }
            Megnyitas::AlapKeszlet(terv) => (terv.nev.clone(), alkalmazva(&elotte, &terv)),
        };
        assert_eq!(nev, dekodol(valasztott)?, "{eset}");
        // a választás neve lesz a következő megnyitás jegyzete
        assert_eq!(nev, dekodol(utana)?, "{eset}");
        assert_eq!(
            keszlet_mezok(&lista_utana),
            keszlet_mezok(&keszletek(mezok)?),
            "{eset}"
        );
    }
    Ok(())
}

fn urlap_allapot(urlap: &KeszletUrlap, keszletek: &[Keszlet]) -> Vec<String> {
    vec![
        urlap.cim().angol.to_owned(),
        urlap.gomb_felirat().angol.to_owned(),
        urlap.nev().to_owned(),
        urlap.tipus().kulcs().to_owned(),
        jel(urlap.tipus_modosithato()),
        jel(urlap.tipus_modosithato()),
        posix(urlap.cel_mezo()),
        jel(urlap.hely_valaszthato()),
        jel(urlap.hely_valaszthato()),
        urlap.tartalom().kod().to_string(),
        jel(urlap.mentheto(keszletek)),
    ]
}

/// A mentés kimenete a mérő jelölésével: `ok`, `tiltott` vagy `hiba:kulcs`.
fn mentes_jele(eredmeny: &Result<KeszletTerv, MentesHiba>) -> &'static str {
    match eredmeny {
        Ok(_) => "ok",
        Err(MentesHiba::GombTiltott) => "tiltott",
        Err(MentesHiba::NincsNev) => "hiba:nincs_nev",
        Err(MentesHiba::NincsCel) => "hiba:nincs_cel",
        Err(MentesHiba::NevFoglalt) => "hiba:nev_foglalt",
    }
}

fn lep(urlap: &KeszletUrlap, lepes: &str) -> Result<KeszletUrlap, String> {
    let (fajta, adat) = lepes
        .split_once('=')
        .ok_or_else(|| format!("hibás lépés: {lepes}"))?;
    Ok(match fajta {
        "nev" => urlap.with_nev(&dekodol(adat)?),
        "cel" => urlap.with_cel(&dekodol(adat)?),
        "tipus" => urlap.with_tipus(tipus(adat)?),
        "szuro" => {
            let sorszam: usize = adat.parse().map_err(|_| format!("hibás szűrő: {adat}"))?;
            let valasztott = super::TartalomMod::MIND
                .get(sorszam)
                .ok_or("nincs ilyen szűrő")?;
            urlap.with_tartalom(*valasztott)
        }
        _ => return Err(format!("ismeretlen lépés: {lepes}")),
    })
}

fn jelenetet_jatssz(eset: &str, mezok: &str) -> Result<usize, String> {
    let mut lista_most = nev_szerint(keszletek(mezok)?);
    let mut urlap: Option<KeszletUrlap> = None;
    let mut lepesszam = 0;
    for sor in sorok(PICASAPY_LEPESEK)? {
        if sor.first() != Some(&eset) {
            continue;
        }
        lepesszam += 1;
        let lepes = *sor.get(1).ok_or("hiányzó lépés")?;
        if lepes == "ment" {
            let [_, _, eredmeny, utana] = sor.as_slice() else {
                return Err(format!("hibás mentés-sor: {sor:?}"));
            };
            let most = urlap.as_ref().ok_or("nincs nyitott űrlap")?;
            let kapott = most.mentes(&lista_most);
            assert_eq!(mentes_jele(&kapott), *eredmeny, "{eset}");
            assert_eq!(most.mentheto(&lista_most), *eredmeny != "tiltott", "{eset}");
            if let Ok(terv) = kapott {
                lista_most = alkalmazva(&lista_most, &terv);
                urlap = None;
            }
            assert_eq!(
                keszlet_mezok(&lista_most),
                keszlet_mezok(&keszletek(utana)?),
                "{eset}"
            );
            continue;
        }
        let uj = if lepes == "uj" {
            KeszletUrlap::uj(Nyelv::Angol, KEPEK)
        } else if let Some(nev) = lepes.strip_prefix("szerkeszt=") {
            let nev = dekodol(nev)?;
            let valasztott = lista_most.iter().find(|k| k.nev == nev);
            KeszletUrlap::szerkeszt(
                valasztott.ok_or("nincs ilyen készlet")?,
                Nyelv::Angol,
                KEPEK,
            )
        } else {
            lep(urlap.as_ref().ok_or("nincs nyitott űrlap")?, lepes)?
        };
        let vart = sor
            .iter()
            .skip(2)
            .map(|mezo| dekodol(mezo))
            .collect::<Result<Vec<_>, _>>()?;
        assert_eq!(urlap_allapot(&uj, &lista_most), vart, "{eset}: {lepes}");
        urlap = Some(uj);
    }
    Ok(lepesszam)
}

#[test]
fn az_urlap_jelenetei_a_picasapy_szerint() -> Result<(), String> {
    let mut osszes = 0;
    for sor in sorok(PICASAPY_JELENETEK)? {
        let [eset, mezok] = sor.as_slice() else {
            return Err(format!("hibás sor: {sor:?}"));
        };
        let lepesszam = jelenetet_jatssz(eset, mezok)?;
        assert!(lepesszam > 0, "{eset}: nincs lépés");
        osszes += lepesszam;
    }
    // minden mért lépés valamelyik jelenethez tartozik
    assert_eq!(osszes, sorok(PICASAPY_LEPESEK)?.len());
    Ok(())
}

#[test]
fn a_nev_foglaltsaga_a_picasapy_szerint() -> Result<(), String> {
    let mut meglevok = Vec::new();
    for sor in sorok(PICASAPY_FOGLALT_KESZLETEK)? {
        let [azonosito, nev] = sor.as_slice() else {
            return Err(format!("hibás sor: {sor:?}"));
        };
        meglevok.push(keszlet(&format!("{azonosito}~{nev}~lemez~/mnt/x~minden"))?);
    }
    for sor in sorok(PICASAPY_FOGLALT)? {
        let [szerkesztett, nev, foglalt] = sor.as_slice() else {
            return Err(format!("hibás sor: {sor:?}"));
        };
        let urlap = if *szerkesztett == "-1" {
            KeszletUrlap::uj(Nyelv::Angol, KEPEK)
        } else {
            let sajat = meglevok
                .iter()
                .find(|k| k.azonosito.to_string() == *szerkesztett);
            KeszletUrlap::szerkeszt(sajat.ok_or("nincs ilyen készlet")?, Nyelv::Angol, KEPEK)
        };
        let urlap = urlap.with_nev(&dekodol(nev)?);
        assert_eq!(
            jel(urlap.nev_foglalt(&meglevok)),
            *foglalt,
            "{szerkesztett}: {nev:?}"
        );
    }
    Ok(())
}

#[test]
fn a_ket_levagasi_szabaly_a_teljes_bmp_n_a_mert_jeleket_vagja() -> Result<(), String> {
    for sor in sorok(PICASAPY_LEVAGOTT_JELEK)? {
        let [motor, jelek] = sor.as_slice() else {
            return Err(format!("hibás sor: {sor:?}"));
        };
        let szabaly: fn(&str) -> bool = match *motor {
            "qml" => qml_szerint_ures,
            "python" => python_szerint_ures,
            _ => return Err(format!("ismeretlen motor: {motor}")),
        };
        let mert = lista(jelek)
            .into_iter()
            .map(|kod| u32::from_str_radix(kod, 16).map_err(|h| h.to_string()))
            .collect::<Result<Vec<_>, _>>()?;
        let kapott: Vec<u32> = (0..=0xFFFF_u32)
            .filter_map(char::from_u32)
            .filter(|c| szabaly(&c.to_string()))
            .map(u32::from)
            .collect();
        assert_eq!(kapott, mert, "{motor}");
    }
    Ok(())
}

/// Egy rövid űrlap-jelenet eredménye a mérő jelölésével; sikernél a mentett mezővel.
fn rovid_eset(urlap: &KeszletUrlap, keszletek: &[Keszlet], cel_a_mezo: bool) -> String {
    let eredmeny = urlap.mentes(keszletek);
    match &eredmeny {
        Ok(terv) if cel_a_mezo => format!("ok:{}", terv.cel),
        Ok(terv) => format!("ok:{}", terv.nev),
        Err(_) => mentes_jele(&eredmeny).to_owned(),
    }
}

#[test]
fn az_egyjeles_mezok_sorsa_a_valodi_feluleten_mert_szerint() -> Result<(), String> {
    let regi = nevekbol(&["a".to_owned()]);
    let elso = regi.first().ok_or("nincs készlet")?;
    for sor in sorok(PICASAPY_FEHER)? {
        let [kod, cel, nev, szerkesztett, vissza] = sor.as_slice() else {
            return Err(format!("hibás sor: {sor:?}"));
        };
        let pont = u32::from_str_radix(kod, 16).map_err(|h| h.to_string())?;
        let szoveg = char::from_u32(pont).ok_or("érvénytelen jel")?.to_string();
        let uj = KeszletUrlap::uj(Nyelv::Angol, KEPEK);
        let lemezes = uj
            .with_nev("L")
            .with_tipus(super::Mentestipus::Lemez)
            .with_cel(&szoveg);
        assert_eq!(rovid_eset(&lemezes, &[], true), dekodol(cel)?, "cél {kod}");
        assert_eq!(
            rovid_eset(&uj.with_nev(&szoveg), &[], false),
            dekodol(nev)?,
            "név {kod}"
        );
        let atnevezo = KeszletUrlap::szerkeszt(elso, Nyelv::Angol, KEPEK).with_nev(&szoveg);
        assert_eq!(
            rovid_eset(&atnevezo, &regi, false),
            dekodol(szerkesztett)?,
            "szerkesztett név {kod}"
        );
        let (_, keres) = VisszaallitoParbeszed::nyit()
            .with_forras(&szoveg)
            .with_cel("/vissza")
            .inditas(Nyelv::Angol);
        let jele = if keres.is_some() { "indul" } else { "ures" };
        assert_eq!(jele, *vissza, "visszaállítás {kod}");
    }
    Ok(())
}

#[test]
fn a_tartalom_mod_a_mert_szurosorrendet_koveti() -> Result<(), String> {
    // a PicasaPy szűrőkulcsa a lista sorrendjében, mellette a `type` mező mért értéke (spec 2.1)
    let mertek = [
        ("minden", "bkallfiles"),
        ("kepek", "bkonlypics"),
        ("fenykepezogep", "bkonlyexif"),
    ];
    for (sorszam, (kulcs, type_ertek)) in mertek.into_iter().enumerate() {
        let valasztott = tartalom(kulcs)?;
        assert_eq!(usize::from(valasztott.kod()), sorszam);
        assert_eq!(valasztott.type_ertek(), type_ertek, "{kulcs}");
    }
    Ok(())
}

/// A Linuxon mért utak `/` elválasztóval állnak; Windowson a modell a platform `\\` elválasztójával fűz.
fn posix(ut: &str) -> String {
    ut.replace('\\', "/")
}
