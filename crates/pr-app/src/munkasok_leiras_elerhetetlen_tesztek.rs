//! A lecsatolt meghajtó mappáinak próbái a háttérszál oldalán (#1021).

use std::collections::HashSet;
use std::io::ErrorKind;
use std::path::{Path, PathBuf};
use std::sync::mpsc;
use std::time::{Duration, Instant};

use super::super::figyelt_gyokerek::{
    fa_beolvas_figyelt_gyokerekkel, feloldott_utvonal, indit_mappafigyelot_figyelt_gyokerekkel,
};
use super::*;

struct Probamappa(PathBuf);

impl Probamappa {
    fn uj(nev: &str) -> Result<Self, String> {
        let munkafa = Path::new(env!("CARGO_MANIFEST_DIR"))
            .ancestors()
            .nth(2)
            .ok_or_else(|| "nem található a munkafa gyökere".to_string())?;
        let ut = munkafa
            .join(".tmp")
            .join(format!("pr-1021-{nev}-{}", std::process::id()));
        if ut.exists() {
            std::fs::remove_dir_all(&ut).map_err(|hiba| hiba.to_string())?;
        }
        std::fs::create_dir_all(&ut).map_err(|hiba| hiba.to_string())?;
        Ok(Self(ut))
    }
}

impl Drop for Probamappa {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

fn kepes_mappa(ut: &Path) -> Result<(), String> {
    std::fs::create_dir_all(ut).map_err(|hiba| hiba.to_string())?;
    std::fs::write(ut.join("kep-0.jpg"), b"ke").map_err(|hiba| hiba.to_string())
}

/// Futás közben a nem fő figyelt gyökér üres csatolási pontként marad ott, a
/// mappái és a gyökér közvetlen képei mégis megmaradnak, jelöléssel (#1021).
#[test]
fn a_nem_fo_figyelt_gyoker_levalasakor_a_mappak_megmaradnak() -> Result<(), String> {
    let proba = Probamappa::uj("figyelo")?;
    let adatok = proba.0.join("adatok");
    let helyi = proba.0.join("helyi");
    let kulso = proba.0.join("kulso");
    let kulso_el = proba.0.join("kulso-el");
    let almappa = kulso.join("almappa");
    std::fs::create_dir_all(&adatok).map_err(|hiba| hiba.to_string())?;
    kepes_mappa(&helyi)?;
    kepes_mappa(&almappa)?;
    std::fs::write(kulso.join("kep-0.jpg"), b"ke").map_err(|hiba| hiba.to_string())?;
    let almappa_ut = feloldott_utvonal(&almappa);
    let kulso_ut = feloldott_utvonal(&kulso);
    let figyelt = vec![feloldott_utvonal(&kulso).to_string_lossy().into_owned()];
    let bajtok = pr_scan::watched::write_watched_folders(&figyelt);
    std::fs::write(adatok.join("watchedfolders.txt"), bajtok).map_err(|hiba| hiba.to_string())?;
    let elozo = fa_beolvas_figyelt_gyokerekkel(&helyi, &figyelt, &[]);
    assert!(
        elozo.iter().any(|mappa| mappa.ut == almappa_ut),
        "az induló bejárás nem találta a külső mappát"
    );

    std::fs::rename(&kulso, &kulso_el).map_err(|hiba| hiba.to_string())?;
    std::fs::create_dir(&kulso).map_err(|hiba| hiba.to_string())?;
    let (ki, be) = mpsc::channel();
    let _jelzo =
        indit_mappafigyelot_figyelt_gyokerekkel(helyi, adatok, HashSet::new(), elozo, ki, None);
    let hatarido = Instant::now() + Duration::from_secs(15);
    while Instant::now() < hatarido {
        let Ok(eredmeny) = be.recv_timeout(Duration::from_millis(250)) else {
            continue;
        };
        match eredmeny {
            Eredmeny::Valtozasok { valtozasok, .. } => {
                assert!(
                    !valtozasok.megszunt_mappak.contains(&almappa_ut),
                    "a levált gyökér mappája eltűnt a listáról"
                );
            }
            Eredmeny::ElerhetetlenMappak(lista)
                if lista.contains(&almappa_ut) && lista.contains(&kulso_ut) =>
            {
                return Ok(());
            }
            _ => {}
        }
    }
    Err("a figyelő nem küldött jelölést a levált gyökér mappájáról".to_owned())
}

fn mappa(ut: &Path, kep: bool) -> Mappa {
    Mappa {
        nev: ut
            .file_name()
            .map_or_else(String::new, |nev| nev.to_string_lossy().into_owned()),
        fotok: if kep {
            vec![Foto {
                ut: ut.join("kep-0.jpg"),
                meret: 2,
                mtime_ns: 0,
            }]
        } else {
            Vec::new()
        },
        ut: ut.to_path_buf(),
    }
}

#[test]
fn az_elerhetetlen_meres_a_hianyzo_es_nem_listazhato_mappat_jeloli() -> Result<(), String> {
    let proba = Probamappa::uj("meres")?;
    let helyi = proba.0.join("helyi");
    let ures = proba.0.join("ures");
    let nem_listazhato = proba.0.join("nem-listazhato");
    let felbeszakado = proba.0.join("felbeszakado");
    for ut in [&helyi, &ures, &nem_listazhato, &felbeszakado] {
        std::fs::create_dir_all(ut).map_err(|hiba| hiba.to_string())?;
    }
    for ut in [&helyi, &nem_listazhato, &felbeszakado] {
        std::fs::write(ut.join("kep-0.jpg"), b"ke").map_err(|hiba| hiba.to_string())?;
    }
    let hianyzo = proba.0.join("lecsatolt");
    let kep_nelkuli = proba.0.join("ures-kepek-nelkul");
    let mappak = vec![
        mappa(&helyi, true),
        mappa(&ures, true),
        mappa(&nem_listazhato, true),
        mappa(&felbeszakado, true),
        mappa(&hianyzo, true),
        mappa(&kep_nelkuli, false),
    ];
    // a jogosultság nem mindenhol korlátoz (root, Windows), ezért a nem listázható és az
    // olvasás közben elhaló mappa hibáját a cserélhető olvasó adja
    let olvaso = |ut: &Path| -> pr_scan::ElsoBejegyzes {
        if ut == nem_listazhato {
            Err(ErrorKind::PermissionDenied.into())
        } else if ut == felbeszakado {
            Ok(Some(Err(ErrorKind::Other.into())))
        } else {
            pr_scan::elso_bejegyzes(ut)
        }
    };
    let jelolt = elerhetetlen_mappak_olvasoval(&mappak, &olvaso);
    assert!(jelolt.contains(&hianyzo), "a hiányzó mappa nem jelölt");
    assert!(
        jelolt.contains(&ures),
        "az üres csatolási pont közvetlen képei nem jelöltek"
    );
    assert!(
        jelolt.contains(&nem_listazhato),
        "a nem listázható mappa nem jelölt"
    );
    assert!(
        jelolt.contains(&felbeszakado),
        "az olvasás közben elhaló mappa nem jelölt"
    );
    assert!(!jelolt.contains(&helyi), "az elérhető mappa jelölt lett");
    assert!(
        !jelolt.contains(&kep_nelkuli),
        "a kép nélküli mappa jelölt lett"
    );
    // a valódi olvasóval ez a két mappa elérhető: a jelölést a hibát adó olvasó okozta
    let valodi = elerhetetlen_mappak(&mappak);
    assert!(!valodi.contains(&nem_listazhato) && !valodi.contains(&felbeszakado));
    Ok(())
}

/// A figyelő üzeneteiből az első, a feltételnek megfelelő elérhetetlen listáig vár. A
/// megtartott mappa közben nem tűnhet el a listáról.
fn varj_a_jelolesre(
    be: &mpsc::Receiver<Eredmeny>,
    megtartando: &Path,
    feltetel: impl Fn(&HashSet<PathBuf>) -> bool,
    uzenet: &str,
) -> Result<(), String> {
    let hatarido = Instant::now() + Duration::from_secs(30);
    while Instant::now() < hatarido {
        match be.recv_timeout(Duration::from_millis(250)) {
            Ok(Eredmeny::Valtozasok { valtozasok, .. }) => assert!(
                !valtozasok
                    .megszunt_mappak
                    .iter()
                    .any(|ut| ut == megtartando),
                "a megtartandó mappa eltűnt a listáról"
            ),
            Ok(Eredmeny::ElerhetetlenMappak(lista)) if feltetel(&lista) => return Ok(()),
            Ok(_) | Err(mpsc::RecvTimeoutError::Timeout) => {}
            Err(mpsc::RecvTimeoutError::Disconnected) => break,
        }
    }
    Err(uzenet.to_owned())
}

/// A futó háttérfigyelő maga jelzi a meghajtó visszatérését: előbb a levált figyelt gyökér
/// mappáját jelöli, a visszacsatolás után pedig jelölés nélküli listát küld (#1021).
#[test]
fn a_futo_figyelo_jelzi_a_meghajto_visszatereset() -> Result<(), String> {
    let proba = Probamappa::uj("visszateres")?;
    let adatok = proba.0.join("adatok");
    let helyi = proba.0.join("helyi");
    let kulso = proba.0.join("media").join("meghajto");
    // a levált meghajtó a szülőn kívülre kerül, így nem látszik átnevezett testvérnek
    let tarolo = proba.0.join("tarolo");
    let kulso_el = tarolo.join("meghajto");
    let almappa = kulso.join("almappa");
    for ut in [&adatok, &tarolo] {
        std::fs::create_dir_all(ut).map_err(|hiba| hiba.to_string())?;
    }
    kepes_mappa(&helyi)?;
    kepes_mappa(&almappa)?;
    let almappa_ut = feloldott_utvonal(&almappa);
    let figyelt = vec![feloldott_utvonal(&kulso).to_string_lossy().into_owned()];
    std::fs::write(
        adatok.join("watchedfolders.txt"),
        pr_scan::watched::write_watched_folders(&figyelt),
    )
    .map_err(|hiba| hiba.to_string())?;
    let elozo = fa_beolvas_figyelt_gyokerekkel(&helyi, &figyelt, &[]);
    assert!(
        elozo.iter().any(|mappa| mappa.ut == almappa_ut),
        "az induló bejárás nem találta a külső mappát"
    );

    std::fs::rename(&kulso, &kulso_el).map_err(|hiba| hiba.to_string())?;
    let (ki, be) = mpsc::channel();
    let _jelzo =
        indit_mappafigyelot_figyelt_gyokerekkel(helyi, adatok, HashSet::new(), elozo, ki, None);
    varj_a_jelolesre(
        &be,
        &almappa_ut,
        |lista| lista.contains(&almappa_ut),
        "a figyelő nem jelölte a levált meghajtó mappáját",
    )?;

    std::fs::rename(&kulso_el, &kulso).map_err(|hiba| hiba.to_string())?;
    varj_a_jelolesre(
        &be,
        &almappa_ut,
        |lista| !lista.contains(&almappa_ut),
        "a futó figyelő nem jelezte a meghajtó visszatérését",
    )
}

/// Átnevezett figyelt mappa, amelyben csak almappákban vannak képek: a futó figyelő követi,
/// a régi név nem marad a figyelt mappák között (#1021).
#[test]
fn a_futo_figyelo_a_csak_almappas_atnevezett_figyelt_mappat_is_koveti() -> Result<(), String> {
    let proba = Probamappa::uj("atnevezett")?;
    let adatok = proba.0.join("adatok");
    let helyi = proba.0.join("helyi");
    let kulso = proba.0.join("kulso");
    let kulso_uj = proba.0.join("kulso-uj");
    std::fs::create_dir_all(&adatok).map_err(|hiba| hiba.to_string())?;
    kepes_mappa(&helyi)?;
    kepes_mappa(&kulso.join("almappa"))?;
    let figyelt = vec![feloldott_utvonal(&kulso).to_string_lossy().into_owned()];
    let bajtok = pr_scan::watched::write_watched_folders(&figyelt);
    std::fs::write(adatok.join("watchedfolders.txt"), bajtok).map_err(|hiba| hiba.to_string())?;
    let elozo = fa_beolvas_figyelt_gyokerekkel(&helyi, &figyelt, &[]);
    std::fs::rename(&kulso, &kulso_uj).map_err(|hiba| hiba.to_string())?;
    let varva = vec![feloldott_utvonal(&kulso_uj).to_string_lossy().into_owned()];
    let (ki, be) = mpsc::channel();
    let _jelzo = indit_mappafigyelot_figyelt_gyokerekkel(
        helyi,
        adatok.clone(),
        HashSet::new(),
        elozo,
        ki,
        None,
    );
    let hatarido = Instant::now() + Duration::from_secs(15);
    while Instant::now() < hatarido {
        drop(be.recv_timeout(Duration::from_millis(250)));
        let bajtok = std::fs::read(adatok.join("watchedfolders.txt"));
        let lista = bajtok.map_err(|hiba| hiba.to_string())?;
        if pr_scan::watched::read_watched_folders(&lista).map_err(|hiba| hiba.to_string())? == varva
        {
            return Ok(());
        }
    }
    Err("a figyelő nem követte a csak almappás figyelt mappát".to_owned())
}

/// A futó figyelő az átnevezett gyökérre nem szól, a testvér nélkül eltűntre igen (#1261).
#[test]
fn a_futo_figyelo_csak_a_testver_nelkul_eltunt_gyokerre_szol_1261() -> Result<(), String> {
    let proba = Probamappa::uj("eltunt-gyoker")?;
    let adatok = proba.0.join("adatok");
    let helyi = proba.0.join("helyi");
    let kulso = proba.0.join("kulso");
    let kulso_uj = proba.0.join("kulso-uj");
    std::fs::create_dir_all(&adatok).map_err(|hiba| hiba.to_string())?;
    kepes_mappa(&helyi)?;
    kepes_mappa(&kulso)?;
    // csak ebben a mappában lévő kép: az átnevezett testvér így egyértelmű
    std::fs::write(kulso.join("csak-itt.jpg"), b"ke").map_err(|hiba| hiba.to_string())?;
    let figyelt = vec![feloldott_utvonal(&kulso).to_string_lossy().into_owned()];
    let bajtok = pr_scan::watched::write_watched_folders(&figyelt);
    std::fs::write(adatok.join("watchedfolders.txt"), bajtok).map_err(|hiba| hiba.to_string())?;
    let elozo = fa_beolvas_figyelt_gyokerekkel(&helyi, &figyelt, &[]);
    let (ki, be) = mpsc::channel();
    let _jelzo = indit_mappafigyelot_figyelt_gyokerekkel(
        helyi,
        adatok.clone(),
        HashSet::new(),
        elozo,
        ki,
        None,
    );
    let var = |mp: u64, igaz: &dyn Fn(&Eredmeny) -> bool| {
        let hatarido = Instant::now() + Duration::from_secs(mp);
        while Instant::now() < hatarido {
            if let Ok(eredmeny) = be.recv_timeout(Duration::from_millis(250)) {
                if igaz(&eredmeny) {
                    return Some(eredmeny);
                }
            }
        }
        None
    };
    // az első elérhetetlen-mérés mindig üzen: az eltűnt gyökereké ugyanabban a lépésben fut
    var(30, &|e| matches!(e, Eredmeny::ElerhetetlenMappak(_))).ok_or("nem indult a figyelő")?;

    std::fs::rename(&kulso, &kulso_uj).map_err(|hiba| hiba.to_string())?;
    let teves = var(14, &|e| matches!(e, Eredmeny::EltuntFigyeltGyokerek(_)));
    assert!(teves.is_none(), "az átnevezett gyökérre hibasáv jött");
    let uj_ut = feloldott_utvonal(&kulso_uj);
    let bajtok =
        std::fs::read(adatok.join("watchedfolders.txt")).map_err(|hiba| hiba.to_string())?;
    assert_eq!(
        pr_scan::watched::read_watched_folders(&bajtok).map_err(|hiba| hiba.to_string())?,
        vec![uj_ut.to_string_lossy().into_owned()],
        "a figyelő nem követte az átnevezést"
    );

    std::fs::remove_dir_all(&kulso_uj).map_err(|hiba| hiba.to_string())?;
    match var(30, &|e| matches!(e, Eredmeny::EltuntFigyeltGyokerek(_))) {
        Some(Eredmeny::EltuntFigyeltGyokerek(lista)) => assert_eq!(lista, vec![uj_ut]),
        _ => return Err("a testvér nélkül eltűnt gyökérre nem szólt a figyelő".to_owned()),
    }
    Ok(())
}

/// A nem listázható ős nem jelöli a részfát: csak maga a mappa számít (#1021). A jogosultság
/// nem mindenhol korlátoz (root, Windows), ezért az ős hibáját a cserélhető olvasó adja.
#[test]
fn a_nem_listazhato_os_nem_jelol() -> Result<(), String> {
    let proba = Probamappa::uj("nem-listazhato-os")?;
    let os = proba.0.join("os");
    let elo = os.join("elo");
    kepes_mappa(&elo)?;
    let zart = |ut: &Path| -> pr_scan::ElsoBejegyzes {
        if ut == os {
            Err(ErrorKind::PermissionDenied.into())
        } else {
            pr_scan::elso_bejegyzes(ut)
        }
    };
    let jelolt = elerhetetlen_mappak_olvasoval(&[mappa(&elo, true)], &zart);
    assert!(
        !jelolt.contains(&elo),
        "a nem listázható ős jelölte a részfát"
    );
    Ok(())
}

/// Üres szülő mellett a hiányzó figyelt gyökér mappája az indexből visszatér:
/// az üres szülő eltűnt csatolási pont lehet, nem törlés (#1021).
#[test]
fn ures_szulo_mellett_a_hianyzo_gyoker_mappaja_visszater() -> Result<(), String> {
    let proba = Probamappa::uj("ures-szulo")?;
    let adatok = proba.0.join("adatok");
    let media = proba.0.join("media");
    let kulso = media.join("meghajto");
    let almappa = kulso.join("almappa");
    std::fs::create_dir_all(&adatok).map_err(|hiba| hiba.to_string())?;
    kepes_mappa(&almappa)?;
    let almappa_ut = feloldott_utvonal(&almappa);
    AlbumForras::uj(&adatok).olvas(&[mappa(&almappa_ut, true)]);
    std::fs::rename(&kulso, proba.0.join("meghajto-el")).map_err(|hiba| hiba.to_string())?;
    assert!(
        std::fs::read_dir(&media)
            .map_err(|hiba| hiba.to_string())?
            .next()
            .is_none(),
        "a szülő nem maradt üresen"
    );
    let jeloltek = vec![feloldott_utvonal(&kulso).to_string_lossy().into_owned()];
    let megtartott = indexbol_megtartott_mappak(&adatok, &jeloltek, &[], &[]);
    assert_eq!(
        megtartott.len(),
        1,
        "üres szülő mellett nem tért vissza a mappa"
    );
    assert_eq!(megtartott[0].ut, almappa_ut);
    Ok(())
}

/// Hiányzó figyelt gyökér nem üres szülő mellett is megmarad: két meghajtó
/// közül az egyik leválik, a másik ott marad a szülőben (#1021). A
/// figyelő első köre üres csatolási ponttal sem dobja ki a mappát.
#[test]
fn a_hianyzo_gyoker_nem_ures_szulo_mellett_is_megmarad() -> Result<(), String> {
    let proba = Probamappa::uj("hianyzo-gyoker")?;
    let adatok = proba.0.join("adatok");
    let media = proba.0.join("media");
    let kulso = media.join("meghajto");
    let almappa = kulso.join("almappa");
    std::fs::create_dir_all(&adatok).map_err(|hiba| hiba.to_string())?;
    kepes_mappa(&almappa)?;
    kepes_mappa(&media.join("masik"))?;
    let almappa_ut = feloldott_utvonal(&almappa);
    let kulso_ut = feloldott_utvonal(&kulso);
    AlbumForras::uj(&adatok).olvas(&[mappa(&almappa_ut, true)]);
    std::fs::rename(&kulso, proba.0.join("meghajto-el")).map_err(|hiba| hiba.to_string())?;
    assert!(
        pr_scan::szulo_elerheto(&kulso_ut),
        "a szülő nem maradt nem üresen"
    );
    let jeloltek = vec![kulso_ut.to_string_lossy().into_owned()];
    let megtartott = indexbol_megtartott_mappak(&adatok, &jeloltek, &[], &[]);
    assert_eq!(
        megtartott.len(),
        1,
        "a hiányzó gyökér mappája nem tért vissza"
    );
    assert_eq!(megtartott[0].ut, almappa_ut);
    // a figyelő első köre: a bejárás a gyökeret ismeretlen részfaként jelzi
    let egyesitett = super::super::mappak_egyesitese(
        &[mappa(&almappa_ut, true)],
        pr_scan::Bejaras {
            olvashatatlan_mappak: vec![kulso_ut.clone()],
            ..pr_scan::Bejaras::default()
        },
    );
    assert_eq!(egyesitett.len(), 1, "a figyelő első köre kidobta a mappát");
    // üresen maradt csatolási ponttal ugyanez, jelöléssel
    std::fs::create_dir(&kulso).map_err(|hiba| hiba.to_string())?;
    let egyesitett = super::super::mappak_egyesitese(
        &[mappa(&almappa_ut, true)],
        pr_scan::Bejaras {
            olvashatatlan_mappak: vec![kulso_ut],
            ..pr_scan::Bejaras::default()
        },
    );
    assert_eq!(egyesitett.len(), 1, "az üres gyökér mappája kiesett");
    assert!(
        elerhetetlen_mappak(&egyesitett).contains(&almappa_ut),
        "az üres gyökér mappája nem jelölt"
    );
    Ok(())
}

/// A valódi induló beolvasásban az indexből visszavétel fut: lecsatolás után a
/// mappa az induló listán és a jelölésben is ott van (#1021).
#[test]
fn az_indulo_beolvasas_az_indexbol_veszi_vissza_a_lecsatolt_mappat() -> Result<(), String> {
    let proba = Probamappa::uj("indulo-visszavetel")?;
    let adatok = proba.0.join("adatok");
    let helyi = proba.0.join("helyi");
    let kulso = proba.0.join("kulso");
    let almappa = kulso.join("almappa");
    std::fs::create_dir_all(&adatok).map_err(|hiba| hiba.to_string())?;
    kepes_mappa(&helyi)?;
    kepes_mappa(&almappa)?;
    let almappa_ut = feloldott_utvonal(&almappa);
    let figyelt = vec![feloldott_utvonal(&kulso).to_string_lossy().into_owned()];
    std::fs::write(
        adatok.join("watchedfolders.txt"),
        pr_scan::watched::write_watched_folders(&figyelt),
    )
    .map_err(|hiba| hiba.to_string())?;
    let indulas = |helyi: &Path, adatok: &Path| -> Result<(bool, bool), String> {
        let (ki, be) = mpsc::channel();
        super::super::indit_indulo_beolvasas_nezetre(
            helyi.to_path_buf(),
            adatok.to_path_buf(),
            adatok.join("arcok.tsv"),
            ki,
        );
        let hatarido = Instant::now() + Duration::from_secs(15);
        let (mut listan, mut jelolt) = (None, None);
        while (listan.is_none() || jelolt.is_none()) && Instant::now() < hatarido {
            let maradek = hatarido.saturating_duration_since(Instant::now());
            match be.recv_timeout(maradek) {
                Ok(Eredmeny::Indulo(Ok(adat))) => {
                    listan = Some(adat.mappak.iter().any(|m| m.ut == almappa_ut));
                }
                Ok(Eredmeny::ElerhetetlenMappak(lista)) => {
                    jelolt = Some(lista.contains(&almappa_ut));
                }
                Ok(_) => {}
                Err(hiba) => return Err(format!("induló üzenet nem érkezett: {hiba}")),
            }
        }
        match (listan, jelolt) {
            (Some(listan), Some(jelolt)) => Ok((listan, jelolt)),
            _ => Err("az induló lista vagy a jelölés nem érkezett meg".to_owned()),
        }
    };
    assert_eq!(indulas(&helyi, &adatok)?, (true, false), "első indulás");
    std::fs::rename(&kulso, proba.0.join("kulso-el")).map_err(|hiba| hiba.to_string())?;
    std::fs::create_dir(&kulso).map_err(|hiba| hiba.to_string())?;
    assert_eq!(indulas(&helyi, &adatok)?, (true, true), "lecsatolt indulás");
    Ok(())
}
