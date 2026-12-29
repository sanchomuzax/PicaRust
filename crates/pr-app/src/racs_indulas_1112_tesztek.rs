//! A rács induláskor is a mappalista rendezését követi (#1112): a tárolt rendezés, a darabolt
//! betöltés, a Mappakezelőben felvett mappa és az alkalmazáson belüli törlés utáni sorrend.
//! Az elvárt sorrendek a futó PicasaPy mérése szerintiek: a rács mindig a `paneSort`-ot
//! követi.

use std::collections::HashSet;
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant, SystemTime};

use pr_index::mappa_rendezes::MappaRendezesiSor;

use super::*;
use crate::mappakezelo_felulet::Valtozas;

/// A hasáb dátumai: név szerint [alma, mokus, zebra], dátum szerint [mokus, zebra, alma].
fn felveteli_sorok(mappak: &[Mappa]) -> Vec<MappaRendezesiSor> {
    rendezesi_sorok_mappakbol(mappak)
        .into_iter()
        .map(|sor| {
            let datum = match sor.nev.as_str() {
                "mokus" => "2024-01-01T10:00:00",
                "zebra" => "2022-01-01T10:00:00",
                "alma" => "2020-01-01T10:00:00",
                _ => return sor,
            };
            MappaRendezesiSor {
                datum: Some(datum.to_owned()),
                ..sor
            }
        })
        .collect()
}

/// Az induló üzenetpár, ahogy a beolvasó szál küldi: előbb az index sorai, utána a mappák.
fn induloan_kuld(proba: &Proba, mappak: Vec<Mappa>) -> Result<(), String> {
    let rendezesi_sorok = felveteli_sorok(&mappak);
    proba
        .kezelo
        .eredmeny_ki
        .send(Eredmeny::NezetAdat { rendezesi_sorok })
        .map_err(|hiba| hiba.to_string())?;
    proba
        .kezelo
        .eredmeny_ki
        .send(Eredmeny::Indulo(Ok(InduloAdat {
            mappak,
            arc_kesz_kulcsok: HashSet::new(),
        })))
        .map_err(|hiba| hiba.to_string())
}

/// Ütemenként halad a betöltés végéig; minden ütem után lefut az `ellenor`.
fn betolt_utemenkent(
    proba: &mut Proba,
    ellenor: impl Fn(&Proba) -> Result<(), String>,
) -> Result<(), String> {
    let hatarido = Instant::now() + Duration::from_secs(20);
    proba.kezelo.eredmenyek(&proba.app);
    proba.kezelo.figyelot_indito_mappak = None;
    loop {
        proba.kezelo.utem(&proba.app);
        ellenor(proba)?;
        if proba.kezelo.kesz_az_indulas() {
            break;
        }
        if Instant::now() >= hatarido {
            return Err("a betöltés nem ért véget".to_string());
        }
    }
    proba.utem();
    Ok(())
}

fn kep_darabok(proba: &Proba) -> Vec<usize> {
    proba
        .kezelo
        .allapot
        .borrow()
        .mappak
        .iter()
        .map(|mappa| mappa.tartomany.db)
        .collect()
}

#[test]
fn a_racs_indulaskor_a_mappalista_rendezeset_koveti() -> Result<(), String> {
    let gyorstar = Ideiglenes::uj()?;
    let mut proba = Proba::ures(&gyorstar.0)?;
    induloan_kuld(&proba, mappak())?;
    betolt_utemenkent(&mut proba, |_| Ok(()))?;

    assert_eq!(proba.racs_sorrend(), ["mokus", "zebra", "alma"]);
    assert_eq!(proba.racs_sorrend(), proba.hasab_sorrend());
    Ok(())
}

#[test]
fn a_tarolt_nev_szerinti_rendezes_indulaskor_rendezi_a_racsot() -> Result<(), String> {
    let gyorstar = Ideiglenes::uj()?;
    std::fs::write(
        gyorstar.0.join("beallitasok.ini"),
        "[General]\nview/paneSort=name\n",
    )
    .map_err(|hiba| hiba.to_string())?;
    let mut proba = Proba::ures(&gyorstar.0)?;
    induloan_kuld(&proba, mappak())?;
    betolt_utemenkent(&mut proba, |_| Ok(()))?;

    assert_eq!(proba.racs_sorrend(), ["alma", "mokus", "zebra"]);
    assert_eq!(proba.racs_sorrend(), proba.hasab_sorrend());
    Ok(())
}

#[test]
fn a_darabolt_betoltes_minden_utemben_a_vegso_sorrend_eleje() -> Result<(), String> {
    let gyorstar = Ideiglenes::uj()?;
    let mut proba = Proba::ures(&gyorstar.0)?;
    // a középső mappa három ütemben töltődik be
    let kepek = [Y2024; 700];
    let mappak = vec![
        mappa("1", "elso", &[Y2020]),
        mappa("2", "nagy", &kepek),
        mappa("3", "utolso", &[Y2025]),
    ];
    induloan_kuld(&proba, mappak)?;
    let vegso = ["utolso", "nagy", "elso"];
    betolt_utemenkent(&mut proba, |proba| {
        let most = proba.racs_sorrend();
        if most
            .iter()
            .map(String::as_str)
            .eq(vegso.into_iter().take(most.len()))
        {
            Ok(())
        } else {
            Err(format!("az ütem nem a helyére került: {most:?}"))
        }
    })?;

    assert_eq!(proba.racs_sorrend(), vegso);
    assert_eq!(kep_darabok(&proba), [1, 700, 1]);
    Ok(())
}

#[test]
fn a_mappakezeloben_felvett_mappa_a_rendezes_szerinti_helyere_kerul() -> Result<(), String> {
    let gyorstar = Ideiglenes::uj()?;
    let mut proba = Proba::ures(&gyorstar.0)?;
    induloan_kuld(&proba, mappak())?;
    betolt_utemenkent(&mut proba, |_| Ok(()))?;

    // az új mappát az index még nem ismeri: a fájlideje (2023) szerint mókus és zebra közé való
    let uj = mappa("4", "dinnye", &[Y2023_JUN]);
    proba
        .kezelo
        .mappakezelo_valtozas(&proba.app, Valtozas::BeolvasottMappak(vec![uj]));
    proba.utem();

    assert_eq!(proba.racs_sorrend(), ["mokus", "dinnye", "zebra", "alma"]);
    assert_eq!(proba.racs_sorrend(), proba.hasab_sorrend());
    Ok(())
}

#[test]
fn a_betoltes_kozben_felvett_mappa_nem_vagja_ketto_a_tobbit() -> Result<(), String> {
    let gyorstar = Ideiglenes::uj()?;
    let mut proba = Proba::ures(&gyorstar.0)?;
    let kepek = [Y2024; 700];
    let mappak = vec![
        mappa("1", "elso", &[Y2020]),
        mappa("2", "nagy", &kepek),
        mappa("3", "utolso", &[Y2025]),
    ];
    induloan_kuld(&proba, mappak)?;
    proba.kezelo.eredmenyek(&proba.app);
    proba.kezelo.figyelot_indito_mappak = None;
    proba.kezelo.utem(&proba.app);
    assert!(!proba.kezelo.kesz_az_indulas(), "a betöltés még tart");
    assert_eq!(
        proba.racs_sorrend(),
        ["utolso", "nagy"],
        "a nagy mappa félig áll"
    );

    let uj = mappa("4", "friss", &[Y2026]);
    proba
        .kezelo
        .mappakezelo_valtozas(&proba.app, Valtozas::BeolvasottMappak(vec![uj]));
    betolt_utemenkent(&mut proba, |proba| {
        let most = proba.racs_sorrend();
        let egyedi: HashSet<&String> = most.iter().collect();
        if egyedi.len() == most.len() {
            Ok(())
        } else {
            Err(format!("egy mappa két blokkra szakadt: {most:?}"))
        }
    })?;

    assert_eq!(proba.racs_sorrend(), ["friss", "utolso", "nagy", "elso"]);
    assert_eq!(kep_darabok(&proba), [1, 1, 700, 1]);
    Ok(())
}

/// Valódi JPEG a megadott fájlidővel (Unix-másodperc).
fn jpeg(ut: &Path, masodperc: u64) -> Result<(), String> {
    let szulo = ut.parent().ok_or("nincs szülőmappa")?;
    std::fs::create_dir_all(szulo).map_err(|hiba| hiba.to_string())?;
    image::RgbImage::from_pixel(64, 48, image::Rgb([90, 120, 160]))
        .save(ut)
        .map_err(|hiba| hiba.to_string())?;
    std::fs::File::options()
        .write(true)
        .open(ut)
        .and_then(|fajl| fajl.set_modified(SystemTime::UNIX_EPOCH + Duration::from_secs(masodperc)))
        .map_err(|hiba| hiba.to_string())
}

const JUNIUS_2020: u64 = 1_591_012_800;
const JUNIUS_2021: u64 = 1_622_548_800;
const JUNIUS_2023: u64 = 1_685_620_800;
const JUNIUS_2025: u64 = 1_748_779_200;

fn utemben_varj(proba: &mut Proba, vart: &[&str]) -> Result<(), String> {
    let hatarido = Instant::now() + Duration::from_secs(20);
    loop {
        proba.kezelo.utem(&proba.app);
        if proba.racs_sorrend() == vart {
            proba.utem();
            return Ok(());
        }
        if Instant::now() >= hatarido {
            return Err(format!(
                "a rács sorrendje {:?}, a várt {vart:?}, a hasábé {:?}",
                proba.racs_sorrend(),
                proba.hasab_sorrend()
            ));
        }
        std::thread::sleep(Duration::from_millis(20));
    }
}

/// A PicasaPy mérése: induláskor [c, b, a]; a `b` legrégebbi képének törlése után az index a
/// mappa dátumát újraszámolja, és a `b` az élre kerül.
#[test]
fn a_torles_utan_az_uj_mappadatum_rendezi_a_racsot() -> Result<(), String> {
    let hely = Ideiglenes::uj()?;
    let gyoker = hely.0.join("keptar");
    let torlendo: PathBuf = gyoker.join("b_valt").join("b1.jpg");
    jpeg(&gyoker.join("a_regi").join("a1.jpg"), JUNIUS_2020)?;
    jpeg(&torlendo, JUNIUS_2021)?;
    jpeg(&gyoker.join("b_valt").join("b2.jpg"), JUNIUS_2025)?;
    jpeg(&gyoker.join("c_kozep").join("c1.jpg"), JUNIUS_2023)?;
    let gyorstar = hely.0.join("gyorstar");
    std::fs::create_dir_all(&gyorstar).map_err(|hiba| hiba.to_string())?;

    let mut proba = Proba::ures(&gyorstar)?;
    proba
        .kezelo
        .olvasd_be(&gyorstar, std::slice::from_ref(&gyoker), true);
    proba
        .kezelo
        .varj_indulora(&proba.app, Duration::from_secs(20))?;
    utemben_varj(&mut proba, &["c_kozep", "b_valt", "a_regi"])?;
    assert_eq!(proba.racs_sorrend(), proba.hasab_sorrend());

    std::fs::remove_file(&torlendo).map_err(|hiba| hiba.to_string())?;
    proba
        .kezelo
        .torles_kesz(&proba.app, std::slice::from_ref(&torlendo));
    utemben_varj(&mut proba, &["b_valt", "c_kozep", "a_regi"])?;
    assert_eq!(proba.racs_sorrend(), proba.hasab_sorrend());
    Ok(())
}

/// A rács görgetése, amelynél a mappa fejléce áll legfelül.
fn fejlec_gorgetese(proba: &Proba, ut: &Path) -> Result<f32, String> {
    let allapot = proba.kezelo.allapot.borrow();
    let mappa = allapot
        .mappa_index_ut(&ut.to_string_lossy())
        .ok_or("nincs a rácsban")?;
    let sor = crate::elrendezes::mappa_sora(&allapot.sorok, mappa).ok_or("nincs fejlécsora")?;
    Ok(crate::elrendezes::gorgetes_sorhoz(
        &allapot.sorok,
        sor,
        proba.app.get_racs_magassag(),
        allapot.sor_magassag(),
    ))
}

#[test]
fn a_friss_datumok_erkezesekor_a_latott_mappa_marad_felul() -> Result<(), String> {
    let gyorstar = Ideiglenes::uj()?;
    let mut proba = Proba::ures(&gyorstar.0)?;
    let kepek = [Y2024; 40];
    let mappak = vec![
        mappa("1", "alma", &kepek),
        mappa("2", "mokus", &kepek),
        mappa("3", "zebra", &kepek),
    ];
    induloan_kuld(&proba, mappak.clone())?;
    betolt_utemenkent(&mut proba, |_| Ok(()))?;
    assert_eq!(proba.racs_sorrend(), ["mokus", "zebra", "alma"]);
    let zebra = &mappak[2].ut;
    let cel = fejlec_gorgetese(&proba, zebra)?;
    assert!(cel < 0.0, "a zebra nem a lista tetején áll");
    proba.app.set_gorgetes(cel);
    proba.utem();

    let sorok = felveteli_sorok(&mappak)
        .into_iter()
        .map(|sor| match sor.nev.as_str() {
            "alma" => MappaRendezesiSor {
                datum: Some("2025-01-01T10:00:00".to_owned()),
                ..sor
            },
            _ => sor,
        })
        .collect();
    proba
        .kezelo
        .eredmeny_ki
        .send(Eredmeny::MappaDatumok(sorok))
        .map_err(|hiba| hiba.to_string())?;
    proba.utem();

    assert_eq!(proba.racs_sorrend(), ["alma", "mokus", "zebra"]);
    assert_eq!(proba.app.get_gorgetes(), fejlec_gorgetese(&proba, zebra)?);
    Ok(())
}

/// A kattintás arra a mappára és képre szól, amelyet a felhasználó látott: az ugyanabban az
/// ütemben érkező új mappadátumok csak utána rendezik át a listát (#1105).
#[test]
fn a_kattintas_az_egyszerre_erkezo_atrendezes_elotti_mappara_szol_1105() -> Result<(), String> {
    let gyorstar = Ideiglenes::uj()?;
    let mut proba = Proba::ures(&gyorstar.0)?;
    let mappak = vec![
        mappa("1", "alma", &[Y2024; 2]),
        mappa("2", "mokus", &[Y2024; 2]),
        mappa("3", "zebra", &[Y2024; 2]),
    ];
    induloan_kuld(&proba, mappak.clone())?;
    betolt_utemenkent(&mut proba, |_| Ok(()))?;
    let atrendez = |proba: &Proba, elore: &str, datum: &str| {
        let sorok = felveteli_sorok(&mappak)
            .into_iter()
            .map(|sor| match sor.nev == elore {
                true => MappaRendezesiSor {
                    datum: Some(datum.to_owned()),
                    ..sor
                },
                false => sor,
            })
            .collect();
        proba
            .kezelo
            .eredmeny_ki
            .send(Eredmeny::MappaDatumok(sorok))
            .map_err(|hiba| hiba.to_string())
    };
    let zebra = &mappak[2];
    assert_eq!(proba.racs_sorrend(), ["mokus", "zebra", "alma"]);
    let sor = proba
        .app
        .get_mappak()
        .iter()
        .position(|sor| sor.nev == "zebra")
        .and_then(|sor| i32::try_from(sor).ok())
        .ok_or("nincs zebra sor")?;
    proba.app.invoke_mappa_valasztva(sor);
    atrendez(&proba, "alma", "2025-01-01T10:00:00")?;
    proba.utem();
    assert_eq!(proba.racs_sorrend(), ["alma", "mokus", "zebra"]);
    let aktiv = |proba: &Proba| {
        proba
            .kezelo
            .oldalsav_kezelo
            .borrow()
            .modell
            .aktiv_ut()
            .map(PathBuf::from)
    };
    assert_eq!(aktiv(&proba).as_ref(), Some(&zebra.ut));

    let kep = &zebra.fotok[0].ut;
    let id = proba
        .kezelo
        .allapot
        .borrow()
        .fotok
        .iter()
        .position(|foto| foto.ut == *kep)
        .ok_or("nincs a rácsban a zebra képe")?;
    proba
        .kezelo
        .felulet_ki
        .send(FeluletiEsemeny::KepKattintas(id, false, false))
        .map_err(|hiba| hiba.to_string())?;
    atrendez(&proba, "zebra", "2026-01-01T10:00:00")?;
    proba.utem();
    assert_eq!(proba.racs_sorrend()[0], "zebra");
    assert_eq!(
        proba.kezelo.allapot.borrow().kijelolt_utak(),
        std::slice::from_ref(kep)
    );
    Ok(())
}
