//! A #1261 záró próbái: indulási hibasáv, gyökértörlés utáni adatmegőrzés.

use std::collections::HashSet;
use std::path::Path;
use std::sync::mpsc;
use std::time::{Duration, Instant};

use pr_index::Index;
use slint::ComponentHandle;

use super::sor;
use crate::albumok_olvasas::AlbumForras;
use crate::felulet::mappalista_felulet_tesztek::TesztGyorstar;
use crate::felulet::Kezelo;
use crate::munkasok::figyelt_gyokerek::{
    fa_beolvas_figyelt_gyokerekkel, feloldott_utvonal, indit_mappafigyelot_figyelt_gyokerekkel,
};
use crate::munkasok::{Eredmeny, Mappa, INDEX_FAJL};
use crate::ures_allapot::tesztek::probaablak;
use crate::{AppWindow, HibasavAllapot};

fn hibaszoveg(hiba: impl std::fmt::Display) -> String {
    hiba.to_string()
}

fn indulas_bevarva(kezelo: &mut Kezelo, app: &AppWindow) -> Result<(), String> {
    let hatarido = Instant::now() + Duration::from_secs(30);
    while Instant::now() < hatarido {
        kezelo.utem(app);
        if kezelo.kesz_az_indulas() {
            return Ok(());
        }
        std::thread::sleep(Duration::from_millis(25));
    }
    Err("az induló beolvasás nem fejeződött be időben".to_owned())
}

fn figyeltet_ir(gyorstar: &Path, gyokerek: &[&Path]) -> Result<(), String> {
    let lista: Vec<String> = gyokerek
        .iter()
        .map(|ut| ut.to_string_lossy().into_owned())
        .collect();
    std::fs::write(
        gyorstar.join("watchedfolders.txt"),
        pr_scan::watched::write_watched_folders(&lista),
    )
    .map_err(hibaszoveg)
}

/// Az indulási ágon zárt program melletti átnevezéskor nincs hibasáv, testvér nélkül eltűnt
/// figyelt gyökérnél piros hibasáv jelenik meg (`munkasok.rs:385-389`, #1261).
#[test]
fn az_indulasi_ag_eltunt_gyokernel_hibasavot_ad_atnevezeskor_nem_1261() -> Result<(), String> {
    let gyorstar = TesztGyorstar::uj("indulasi-sav-1261")?;
    let alap = feloldott_utvonal(&gyorstar.0);
    let helyi = alap.join("helyi");
    let kulso = alap.join("kulso");
    let kulso_uj = alap.join("kulso-uj");
    std::fs::create_dir_all(&helyi).map_err(hibaszoveg)?;
    std::fs::create_dir_all(&kulso).map_err(hibaszoveg)?;
    std::fs::write(helyi.join("h.jpg"), b"ke").map_err(hibaszoveg)?;
    std::fs::write(kulso.join("csak-itt.jpg"), b"ke").map_err(hibaszoveg)?;

    let figyelt = [
        helyi.to_string_lossy().into_owned(),
        kulso.to_string_lossy().into_owned(),
    ];
    figyeltet_ir(&alap, &[&helyi, &kulso])?;
    AlbumForras::uj_gyokerrel(&alap, &helyi).olvas(&fa_beolvas_figyelt_gyokerekkel(
        &helyi,
        &figyelt,
        &[],
    ));

    // 1. zárt program melletti átnevezés: a követés rendezi, hibasáv nincs
    crate::lomtar::atnevez_kivarva(&kulso, &kulso_uj).map_err(hibaszoveg)?;
    let (_ablak, app) = probaablak()?;
    let mut kezelo = Kezelo::teszt_uj_indulo_nelkul(&app, helyi.clone(), alap.clone());
    kezelo.olvasd_be(&alap, std::slice::from_ref(&helyi), false);
    indulas_bevarva(&mut kezelo, &app)?;
    let sav = app.global::<HibasavAllapot>();
    assert!(
        sav.get_szoveg().is_empty(),
        "zárt program melletti átnevezés után hibasáv: {}",
        sav.get_szoveg()
    );
    assert!(sor(&kezelo, &kulso_uj.to_string_lossy()).is_ok());
    assert!(sor(&kezelo, &kulso.to_string_lossy()).is_err());
    drop(kezelo);

    // 2. zárt program melletti törlés testvér nélkül: induláskor piros hibasáv
    std::fs::remove_dir_all(&kulso_uj).map_err(hibaszoveg)?;
    let mut kezelo = Kezelo::teszt_uj_indulo_nelkul(&app, helyi.clone(), alap.clone());
    sav.set_szoveg(Default::default());
    sav.set_ertesites_szoveg(Default::default());
    kezelo.olvasd_be(&alap, &[helyi], false);
    indulas_bevarva(&mut kezelo, &app)?;
    let vart = format!(
        "{0}: A szkennelendő gyökér nem létezik: {0}",
        kulso_uj.display()
    );
    assert_eq!(sav.get_szoveg().as_str(), vart);
    assert!(
        sav.get_ertesites_szoveg().is_empty(),
        "az indulási eltűnt gyökér hibasávja tájékoztató színű lett"
    );
    Ok(())
}

fn index_adatok_megvannak(adatok: &Path, almappa: &Path, kep: &Path) -> Result<(), String> {
    let index = Index::megnyit(&adatok.join(INDEX_FAJL)).map_err(hibaszoveg)?;
    let sorok = index.mappak().map_err(hibaszoveg)?;
    let sor = sorok
        .iter()
        .find(|s| s.ut == almappa)
        .ok_or_else(|| format!("a törölt gyökér almappája eltűnt az indexből: {sorok:?}"))?;
    assert_eq!(sor.kep_db, 1, "az indexbeli képszám megváltozott");
    let csillagos = index.csillagos_kepek().map_err(hibaszoveg)?;
    assert!(
        csillagos.iter().any(|ut| ut == kep),
        "a csillag elveszett az indexből: {csillagos:?}"
    );
    let mappa = Mappa {
        nev: sor.nev.clone(),
        fotok: index
            .kepek(almappa)
            .map_err(hibaszoveg)?
            .into_iter()
            .map(|k| crate::munkasok::Foto {
                ut: k.ut,
                meret: k.meret,
                mtime_ns: k.mtime_ns,
            })
            .collect(),
        ut: almappa.to_path_buf(),
    };
    let album_adat = index.album_mappa_adatok(&[mappa]).map_err(hibaszoveg)?;
    let mappa_adat = album_adat
        .first()
        .ok_or_else(|| "hiányzó mappaadat az albumból".to_owned())?;
    assert!(
        mappa_adat
            .albumok
            .iter()
            .any(|a| a.token == "nyar" && a.nev.as_deref() == Some("Nyár")),
        "az albumdefiníció elveszett: {:?}",
        mappa_adat.albumok
    );
    let foto = mappa_adat
        .fotok
        .iter()
        .find(|f| f.ut == kep)
        .ok_or_else(|| "a kép nincs az albumadatban".to_owned())?;
    assert!(foto.csillagos, "a kép csillaga elveszett");
    assert_eq!(foto.album_tokenek, ["nyar"], "az albumtagság elveszett");
    Ok(())
}

/// A figyelt gyökér testvér nélküli törlése után futás közben (indexfrissítéssel is) és
/// újraindítás után is megmaradnak az index sorai, a csillag és az albumtagság (#1261).
#[test]
fn a_gyoker_torlese_utan_az_index_a_csillag_es_az_albumtagsag_megmarad_1261() -> Result<(), String>
{
    let gyorstar = TesztGyorstar::uj("torolt-gyoker-adatok-1261")?;
    let alap = feloldott_utvonal(&gyorstar.0);
    let adatok = alap.join("adatok");
    let helyi = alap.join("helyi");
    let kulso = alap.join("kulso");
    let almappa = kulso.join("almappa");
    std::fs::create_dir_all(&adatok).map_err(hibaszoveg)?;
    std::fs::create_dir_all(&helyi).map_err(hibaszoveg)?;
    std::fs::create_dir_all(&almappa).map_err(hibaszoveg)?;
    std::fs::write(helyi.join("h.jpg"), b"ke").map_err(hibaszoveg)?;
    let kep = almappa.join("kep-0.jpg");
    std::fs::write(&kep, b"ke").map_err(hibaszoveg)?;
    std::fs::write(
        almappa.join(".picasa.ini"),
        "[.album:nyar]\r\nname=Nyár\r\ntoken=nyar\r\n[kep-0.jpg]\r\nstar=yes\r\nalbums=nyar\r\n",
    )
    .map_err(hibaszoveg)?;

    let figyelt = [
        helyi.to_string_lossy().into_owned(),
        kulso.to_string_lossy().into_owned(),
    ];
    figyeltet_ir(&adatok, &[&helyi, &kulso])?;
    let elozo = fa_beolvas_figyelt_gyokerekkel(&helyi, &figyelt, &[]);
    let mut albumok = AlbumForras::uj_gyokerrel(&adatok, &helyi);
    albumok.olvas(&elozo);
    index_adatok_megvannak(&adatok, &almappa, &kep)?;

    // futás közben törlik a figyelt gyökeret, majd a helyi mappában változás történik (indexfrissítés)
    let (ki, be) = mpsc::channel();
    let _jelzo = indit_mappafigyelot_figyelt_gyokerekkel(
        helyi.clone(),
        adatok.clone(),
        HashSet::new(),
        elozo,
        ki,
        Some(albumok),
    );
    let hatarido = Instant::now() + Duration::from_secs(30);
    let mut indult = false;
    while Instant::now() < hatarido {
        if let Ok(Eredmeny::ElerhetetlenMappak(_)) = be.recv_timeout(Duration::from_millis(250)) {
            indult = true;
            break;
        }
    }
    assert!(indult, "a figyelő első mérése nem indult el");

    std::fs::remove_dir_all(&kulso).map_err(hibaszoveg)?;
    std::fs::write(helyi.join("uj.jpg"), b"uj").map_err(hibaszoveg)?;

    let hatarido = Instant::now() + Duration::from_secs(30);
    let (mut eltunt_jott, mut album_frissult) = (false, false);
    while !(eltunt_jott && album_frissult) && Instant::now() < hatarido {
        // a törlés utáni új kép az indexben: a törölt gyökér sorait is ez a frissítés vihetné el
        album_frissult = album_frissult
            || Index::megnyit(&adatok.join(INDEX_FAJL))
                .and_then(|index| index.kepek(&helyi))
                .is_ok_and(|kepek| kepek.iter().any(|k| k.ut == helyi.join("uj.jpg")));
        match be.recv_timeout(Duration::from_millis(250)) {
            Ok(Eredmeny::EltuntFigyeltGyokerek(lista)) if lista == vec![kulso.clone()] => {
                eltunt_jott = true;
            }
            Ok(_) | Err(mpsc::RecvTimeoutError::Timeout) => {}
            Err(mpsc::RecvTimeoutError::Disconnected) => break,
        }
    }
    assert!(
        eltunt_jott && album_frissult,
        "eltűnt gyökér={eltunt_jott}, indexfrissítés={album_frissult}"
    );
    drop(_jelzo);
    index_adatok_megvannak(&adatok, &almappa, &kep)?;

    // újraindítás után is megmaradnak az index adatai
    let (ki, be) = mpsc::channel();
    crate::munkasok::indit_indulo_beolvasas_nezetre(
        helyi,
        adatok.clone(),
        adatok.join("arcok.tsv"),
        ki,
    );
    let hatarido = Instant::now() + Duration::from_secs(20);
    let mut indulo_kesz = false;
    while Instant::now() < hatarido {
        if let Ok(Eredmeny::Indulo(Ok(adat))) = be.recv_timeout(Duration::from_millis(250)) {
            assert!(
                adat.mappak.iter().any(|m| m.ut == almappa),
                "az induló listából eltűnt a törölt gyökér almappája"
            );
            indulo_kesz = true;
            break;
        }
    }
    assert!(indulo_kesz, "az induló beolvasás nem fejeződött be");
    index_adatok_megvannak(&adatok, &almappa, &kep)
}
