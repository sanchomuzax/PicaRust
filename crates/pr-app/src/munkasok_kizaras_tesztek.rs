//! A Mappakezelő scanlist-állapotai a beolvasásban (#360): a kizárt (`-`) mappa és a fája nem
//! kerül a képtárba, az album- és képadatba, sem az induláskor, sem a háttérfigyelőből; a
//! „mindig" (`+`) és az „egyszer" (előtag nélküli) állapot nem szűr, ahogy a PicasaPy bejárója
//! sem használja őket. A kizárás a képtáron kívüli figyelt gyökérre is érvényes.

use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};
use std::sync::mpsc::{self, Receiver};
use std::time::{Duration, Instant};

use super::super::mappafigyelo_lepes_gyorstarral;
use super::TesztMappa;
#[cfg(unix)]
use crate::munkasok::figyelt_gyokerek::mappafigyelo_lepes as figyelt_lepes;
use crate::munkasok::figyelt_gyokerek::{
    fa_beolvas_figyelt_gyokerekkel, indit_mappafigyelot_figyelt_gyokerekkel, mappafigyelo_lepes,
};
use crate::munkasok::{indit_indulo_beolvasas_nezetre, Eredmeny, Mappa};

/// Képtár és külső figyelt gyökér, bennük kizárt, „mindig" és „egyszer" mappával.
struct Elrendezes {
    gyoker: PathBuf,
    kulso: PathBuf,
    gyorstar: PathBuf,
}

fn iras(ut: &Path, tartalom: &[u8]) -> Result<(), String> {
    if let Some(szulo) = ut.parent() {
        std::fs::create_dir_all(szulo).map_err(|hiba| hiba.to_string())?;
    }
    std::fs::write(ut, tartalom).map_err(|hiba| hiba.to_string())
}

fn elrendezes(temp: &TesztMappa) -> Result<Elrendezes, String> {
    let alap = crate::munkasok::figyelt_gyokerek::feloldott_utvonal(temp);
    let elrendezes = Elrendezes {
        gyoker: alap.join("keptar"),
        kulso: alap.join("kulso"),
        gyorstar: alap.join("alkalmazas-adatok"),
    };
    for kep in [
        "keptar/marad/a.jpg",
        "keptar/kizart/b.jpg",
        "keptar/kizart/alatta/c.jpg",
        "keptar/mindig/d.jpg",
        "keptar/egyszer/e.jpg",
        "kulso/marad/f.jpg",
        "kulso/kizart/g.jpg",
    ] {
        iras(&alap.join(kep), b"kep")?;
    }
    std::fs::create_dir_all(&elrendezes.gyorstar).map_err(|hiba| hiba.to_string())?;
    Ok(elrendezes)
}

fn szoveg(ut: &Path) -> String {
    ut.to_string_lossy().into_owned()
}

/// A scanlist: a kizártak `-`, a `keptar/mindig` `+`, a `keptar/egyszer` előtag nélkül.
fn scanlistat_ir(e: &Elrendezes, kizart: &[PathBuf]) -> Result<(), String> {
    scanlista_allapot(
        e,
        &[e.gyoker.join("egyszer")],
        kizart,
        &[e.gyoker.join("mindig")],
    )
}

fn scanlista_allapot(
    e: &Elrendezes,
    egyszer: &[PathBuf],
    kizart: &[PathBuf],
    mindig: &[PathBuf],
) -> Result<(), String> {
    let szovegge = |utak: &[PathBuf]| utak.iter().map(|ut| szoveg(ut)).collect::<Vec<_>>();
    let bajtok = pr_scan::scanlist::write_scan_list(
        &szovegge(egyszer),
        &szovegge(kizart),
        &szovegge(mindig),
    );
    iras(&e.gyorstar.join("scanlist.txt"), &bajtok)
}

fn figyeltet_ir(e: &Elrendezes) -> Result<Vec<String>, String> {
    let figyelt = vec![szoveg(&e.kulso)];
    iras(
        &e.gyorstar.join("watchedfolders.txt"),
        &pr_scan::watched::write_watched_folders(&figyelt),
    )?;
    Ok(figyelt)
}

/// A mappák útja a teszt gyökeréhez mérve, rendezve (a beolvasás is útvonal szerint rendez).
fn nevek(e: &Elrendezes, mappak: &[Mappa]) -> Result<Vec<String>, String> {
    let alap = e.gyoker.parent().ok_or("nincs szülő")?;
    Ok(mappak
        .iter()
        .filter_map(|mappa| mappa.ut.strip_prefix(alap).ok())
        // Windowson is perjeles név, hogy a várt lista platformfüggetlen legyen
        .map(|ut| szoveg(ut).replace('\\', "/"))
        .collect())
}

#[test]
fn a_kizart_mappa_kepei_nem_kerulnek_be_a_kep_es_albumadatba() -> Result<(), String> {
    let temp = TesztMappa::uj()?;
    let e = elrendezes(&temp)?;
    let kizart = [e.gyoker.join("kizart"), e.kulso.join("kizart")];
    let figyelt = figyeltet_ir(&e)?;
    let kizart_szoveg = kizart.iter().map(|ut| szoveg(ut)).collect::<Vec<_>>();

    // a kizárás nélküli beolvasás tartalmazza őket: a teszt a szűrést méri, nem a hiányt
    let szuretlen = fa_beolvas_figyelt_gyokerekkel(&e.gyoker, &figyelt, &[]);
    let szuretlen = nevek(&e, &szuretlen)?;
    for var in ["keptar/kizart", "keptar/kizart/alatta", "kulso/kizart"] {
        assert!(szuretlen.contains(&var.to_owned()), "hiányzik: {var}");
    }

    let mappak = fa_beolvas_figyelt_gyokerekkel(&e.gyoker, &figyelt, &kizart_szoveg);
    assert_eq!(
        nevek(&e, &mappak)?,
        [
            "keptar/egyszer",
            "keptar/marad",
            "keptar/mindig",
            "kulso/marad"
        ],
        "a kizárt mappa, az alfái, vagy a mindig/egyszer állapotú mappa rossz helyen szerepel"
    );
    Ok(())
}

/// A scan once gyökerének almappái bekerülnek az induló képtárba, utána viszont nem követi őket
/// a háttérfigyelő.
#[test]
#[cfg(unix)]
fn az_egyszeri_mappa_almappai_bekerulnek_de_az_uj_kepeit_nem_figyeli_662() -> Result<(), String> {
    let temp = TesztMappa::uj()?;
    let e = elrendezes(&temp)?;
    let egyszer = e
        .gyoker
        .parent()
        .ok_or("nincs a képtár mellett egyszeri mappa")?
        .join("egyszer")
        .join("ev")
        .join("nyaralas");
    let elso_kep = egyszer.join("elso.jpg");
    iras(&elso_kep, b"elso")?;
    let egyszer_gyoker = egyszer
        .parent()
        .and_then(Path::parent)
        .ok_or("nincs egyszeri gyökér")?
        .to_path_buf();
    let figyelt = figyeltet_ir(&e)?;
    iras(
        &e.gyorstar.join("scanlist.txt"),
        &pr_scan::scanlist::write_scan_list(&[szoveg(&egyszer_gyoker)], &[], &[]),
    )?;

    let gyokerek = [figyelt[0].clone(), szoveg(&egyszer_gyoker)];
    let mut elozo = fa_beolvas_figyelt_gyokerekkel(&e.gyoker, &gyokerek, &[]);
    let kezdeti = elozo
        .iter()
        .find(|mappa| mappa.ut == egyszer)
        .ok_or("az egyszeri mappa almappája nem került a képtárba")?;
    assert_eq!(
        kezdeti
            .fotok
            .iter()
            .map(|foto| &foto.ut)
            .collect::<Vec<_>>(),
        [&elso_kep]
    );

    let (ki, be) = mpsc::channel();
    let mut ismert = HashMap::new();
    assert_eq!(
        figyelt_lepes(&e.gyoker, &e.gyorstar, &mut elozo, &mut ismert, &ki),
        Some(false)
    );

    let uj_kep = egyszer.join("kesobbi.jpg");
    iras(&uj_kep, b"kesobbi")?;
    assert_eq!(
        figyelt_lepes(&e.gyoker, &e.gyorstar, &mut elozo, &mut ismert, &ki),
        Some(false)
    );
    assert!(!elozo
        .iter()
        .any(|mappa| mappa.fotok.iter().any(|foto| foto.ut == uj_kep)));
    assert!(matches!(be.try_recv(), Err(mpsc::TryRecvError::Empty)));
    Ok(())
}

struct Indulo {
    mappak: Vec<Mappa>,
    kizart_gyokerek: Vec<String>,
    albumlista_jott: bool,
}

fn indulo_kimenet(be: &Receiver<Eredmeny>) -> Result<Indulo, String> {
    let hatarido = Instant::now() + Duration::from_secs(20);
    let (mut mappak, mut kizart_gyokerek, mut albumlista_jott) = (None, Vec::new(), false);
    while Instant::now() < hatarido && mappak.is_none() {
        match be.recv_timeout(Duration::from_millis(250)) {
            Ok(Eredmeny::InduloBeallitas(beallitas)) => {
                kizart_gyokerek = beallitas.kizart_gyokerek;
            }
            Ok(Eredmeny::AlbumAdat(..)) => albumlista_jott = true,
            Ok(Eredmeny::Indulo(Ok(adat))) => mappak = Some(adat.mappak),
            Ok(Eredmeny::Indulo(Err(hiba))) => return Err(hiba),
            Ok(_) | Err(mpsc::RecvTimeoutError::Timeout) => {}
            Err(hiba) => return Err(hiba.to_string()),
        }
    }
    Ok(Indulo {
        mappak: mappak.ok_or("az induló beolvasás nem készült el")?,
        kizart_gyokerek,
        albumlista_jott,
    })
}

#[test]
fn az_indulo_beolvasas_a_mentett_scanlistbol_szur() -> Result<(), String> {
    let temp = TesztMappa::uj()?;
    let e = elrendezes(&temp)?;
    scanlistat_ir(&e, &[e.gyoker.join("kizart")])?;
    figyeltet_ir(&e)?;
    let (ki, be) = mpsc::channel();

    indit_indulo_beolvasas_nezetre(
        e.gyoker.clone(),
        e.gyorstar.clone(),
        temp.join("arcnaplo.tsv"),
        ki,
    );
    let indulo = indulo_kimenet(&be)?;

    // a scanlist csak a képtár `kizart` mappáját zárja ki: a külső gyökér azonos nevű mappája
    // nem kizárt, a `mindig` és az `egyszer` pedig bekerül
    assert_eq!(
        nevek(&e, &indulo.mappak)?,
        [
            "keptar/egyszer",
            "keptar/marad",
            "keptar/mindig",
            "kulso/kizart",
            "kulso/marad"
        ],
        "a kizárt mappa bekerült az induló képtárba, vagy hiányzik egy nem kizárt"
    );
    assert_eq!(indulo.kizart_gyokerek, [szoveg(&e.gyoker.join("kizart"))]);
    assert!(indulo.albumlista_jott, "az albumlista nem jött meg");
    Ok(())
}

fn valtozasra_var(
    be: &Receiver<Eredmeny>,
    kell: impl Fn(&pr_scan::Valtozasok) -> bool,
    mit: &str,
) -> Result<pr_scan::Valtozasok, String> {
    let hatarido = Instant::now() + Duration::from_secs(20);
    while Instant::now() < hatarido {
        if let Ok(Eredmeny::Valtozasok { valtozasok, .. }) =
            be.recv_timeout(Duration::from_millis(250))
        {
            if kell(&valtozasok) {
                return Ok(valtozasok);
            }
        }
    }
    Err(format!("a háttérfigyelő nem jelezte: {mit}"))
}

#[test]
fn a_hatterfigyelo_a_mentes_utan_elengedi_a_kizart_mappat() -> Result<(), String> {
    let temp = TesztMappa::uj()?;
    let e = elrendezes(&temp)?;
    let figyelt = figyeltet_ir(&e)?;
    scanlistat_ir(&e, &[])?;
    let elozo = fa_beolvas_figyelt_gyokerekkel(&e.gyoker, &figyelt, &[]);
    let kizart = e.gyoker.join("kizart");
    assert!(elozo.iter().any(|mappa| mappa.ut == kizart));

    let (ki, be) = mpsc::channel();
    let _jelzo = indit_mappafigyelot_figyelt_gyokerekkel(
        e.gyoker.clone(),
        e.gyorstar.clone(),
        HashSet::new(),
        elozo,
        ki,
        None,
    );
    // a Mappakezelő mentése: a mappa kizárttá válik, a figyelő a következő körben látja
    scanlistat_ir(&e, std::slice::from_ref(&kizart))?;
    let valtozas = valtozasra_var(
        &be,
        |valtozas| valtozas.megszunt_mappak.contains(&kizart),
        "a kizárt mappa eltűnését",
    )?;
    assert!(
        valtozas.megszunt_kepek.contains(&kizart.join("b.jpg")),
        "a kizárt mappa képei nem tűntek el: {:?}",
        valtozas.megszunt_kepek
    );

    // a kizárt mappába később érkező kép sem kerül be, a nem kizárt mappáé igen
    let kizart_uj = kizart.join("uj.jpg");
    let marad_uj = e.gyoker.join("marad/uj.jpg");
    iras(&kizart_uj, b"uj")?;
    iras(&marad_uj, b"uj")?;
    let valtozas = valtozasra_var(
        &be,
        |valtozas| valtozas.uj_kepek.contains(&marad_uj),
        "a nem kizárt mappa új képét",
    )?;
    assert!(
        !valtozas.uj_kepek.contains(&kizart_uj),
        "a kizárt mappa új képe bekerült: {:?}",
        valtozas.uj_kepek
    );
    Ok(())
}

/// A parancssori gyökér figyelője (`csak_gyoker`) a mentett scanlist kizárásait is érvényesíti.
#[test]
fn a_parancssori_gyoker_figyeloje_nem_veszi_vissza_a_scanlist_kizart_agat() -> Result<(), String> {
    let temp = TesztMappa::uj()?;
    let e = elrendezes(&temp)?;
    let kizart = e.gyoker.join("kizart");
    // a kizárás mentése előtti állapot: a kizárt mappa a képtárban van
    let mut elozo = pr_scan::fa_beolvas_kizarasokkal(&e.gyoker, &[]);
    assert!(elozo.iter().any(|mappa| mappa.ut == kizart));
    scanlistat_ir(&e, std::slice::from_ref(&kizart))?;

    let (ki, be) = mpsc::channel();
    let mut ismert = HashSet::new();
    let valtozott =
        mappafigyelo_lepes_gyorstarral(&e.gyoker, &e.gyorstar, &mut elozo, &mut ismert, &ki);
    assert_eq!(valtozott, Some(true), "a kizárás nem hozott változást");
    let Eredmeny::Valtozasok { valtozasok, mappak } = be
        .try_recv()
        .map_err(|hiba| format!("nem érkezett változás: {hiba}"))?
    else {
        return Err("a figyelő nem mappaváltozást küldött".to_owned());
    };
    assert!(
        valtozasok.uj_mappak.is_empty() && valtozasok.uj_kepek.is_empty(),
        "a figyelő új mappaként visszahozta a kizárt ágat"
    );
    assert_eq!(
        valtozasok.megszunt_mappak.len(),
        2,
        "a kizárt mappa és az alfája"
    );
    let utak = nevek(&e, &mappak)?;
    assert!(
        utak.iter().all(|ut| !ut.starts_with("keptar/kizart")),
        "a kizárt ág a mappák között maradt: {utak:?}"
    );
    assert!(utak.contains(&"keptar/marad".to_owned()));

    // a következő kör már nem talál változást: a kizárt ág nem tér vissza
    assert_eq!(
        mappafigyelo_lepes_gyorstarral(&e.gyoker, &e.gyorstar, &mut elozo, &mut ismert, &ki),
        Some(false)
    );
    assert!(matches!(be.try_recv(), Err(mpsc::TryRecvError::Empty)));
    Ok(())
}

/// A PicasaPy az üres bejárás után megtartja a korábbi indexet (védelem a leválasztott meghajtó
/// ellen), ezért ha a kizárás után egyetlen kép sem marad, a figyelő nem üríti ki a képtárat.
#[test]
fn a_parancssori_figyelo_megtartja_a_kepeket_ha_a_kizaras_utan_nem_marad_kep() -> Result<(), String>
{
    let temp = TesztMappa::uj()?;
    let alap = crate::munkasok::figyelt_gyokerek::feloldott_utvonal(&temp);
    let e = Elrendezes {
        gyoker: alap.join("keptar"),
        kulso: alap.join("kulso"),
        gyorstar: alap.join("alkalmazas-adatok"),
    };
    iras(&e.gyoker.join("kizart/b.jpg"), b"kep")?;
    std::fs::create_dir_all(&e.gyorstar).map_err(|hiba| hiba.to_string())?;
    let kizart = e.gyoker.join("kizart");
    let mut elozo = pr_scan::fa_beolvas_kizarasokkal(&e.gyoker, &[]);
    scanlistat_ir(&e, std::slice::from_ref(&kizart))?;

    let (ki, be) = mpsc::channel();
    let mut ismert = HashSet::new();
    assert_eq!(
        mappafigyelo_lepes_gyorstarral(&e.gyoker, &e.gyorstar, &mut elozo, &mut ismert, &ki),
        Some(false),
        "az üres bejárás kiürítette a képtárat"
    );
    assert!(matches!(be.try_recv(), Err(mpsc::TryRecvError::Empty)));
    assert!(
        elozo
            .iter()
            .any(|mappa| mappa.ut == kizart && !mappa.fotok.is_empty()),
        "a korábbi állapot nem maradt meg"
    );
    Ok(())
}

/// A parancssori figyelő főgyökér-változása nem dobhatja el a korábbi egyszeri külső beolvasást.
#[test]
fn a_parancssori_figyelo_megtartja_a_kulso_egyszeri_kepeket_uj_valtozaskor_695(
) -> Result<(), String> {
    let temp = TesztMappa::uj()?;
    let e = elrendezes(&temp)?;
    let egyszer = e.gyoker.with_file_name("egyszer");
    let foto = egyszer.join("kep.jpg");
    iras(&foto, b"kep")?;
    scanlista_allapot(&e, std::slice::from_ref(&egyszer), &[], &[])?;
    let egyszer_ut = szoveg(&egyszer);
    let mut elozo = fa_beolvas_figyelt_gyokerekkel(&e.gyoker, &[egyszer_ut], &[]);
    assert!(elozo
        .iter()
        .any(|mappa| mappa.fotok.iter().any(|kep| kep.ut == foto)));

    let uj = e.gyoker.join("marad/uj.jpg");
    iras(&uj, b"uj")?;
    let (ki, be) = mpsc::channel();
    assert_eq!(
        mappafigyelo_lepes_gyorstarral(
            &e.gyoker,
            &e.gyorstar,
            &mut elozo,
            &mut HashSet::new(),
            &ki
        ),
        Some(true)
    );
    assert!(
        elozo
            .iter()
            .any(|mappa| mappa.fotok.iter().any(|kep| kep.ut == foto)),
        "a gyökér változása után elveszett az egyszer beolvasott külső kép"
    );
    let Eredmeny::Valtozasok { valtozasok, .. } = be.try_recv().map_err(|hiba| hiba.to_string())?
    else {
        return Err("a gyökér változása nem mappaváltozást küldött".to_owned());
    };
    assert!(valtozasok.uj_kepek.contains(&uj));
    Ok(())
}

/// Az egyszer már beolvasott, leválasztott külső mappa képei a csatolási pont visszatéréséig maradnak.
#[test]
fn a_levallt_kulso_egyszeri_mappa_kepei_visszateresig_megmaradnak_695() -> Result<(), String> {
    let temp = TesztMappa::uj()?;
    let e = elrendezes(&temp)?;
    let egyszer = e.gyoker.with_file_name("egyszer");
    let foto = egyszer.join("kep.jpg");
    iras(&foto, b"kep")?;
    scanlista_allapot(&e, std::slice::from_ref(&egyszer), &[], &[])?;
    let egyszer_ut = szoveg(&egyszer);
    let mut elozo = fa_beolvas_figyelt_gyokerekkel(&e.gyoker, &[egyszer_ut], &[]);
    let (ki, _be) = mpsc::channel();
    let mut ismert = HashMap::new();
    assert_eq!(
        crate::munkasok::figyelt_gyokerek::mappafigyelo_lepes(
            &e.gyoker,
            &e.gyorstar,
            &mut elozo,
            &mut ismert,
            &ki,
        ),
        Some(false)
    );
    ismert.insert(egyszer.clone(), Some(u64::MAX));
    let offline = egyszer.with_file_name("levallt-meghajto");
    std::fs::rename(&egyszer, &offline).map_err(|hiba| hiba.to_string())?;
    let uj = e.gyoker.join("marad/uj.jpg");
    iras(&uj, b"uj")?;

    assert_eq!(
        crate::munkasok::figyelt_gyokerek::mappafigyelo_lepes(
            &e.gyoker,
            &e.gyorstar,
            &mut elozo,
            &mut ismert,
            &ki,
        ),
        Some(true)
    );
    assert!(elozo
        .iter()
        .any(|mappa| mappa.fotok.iter().any(|kep| kep.ut == foto)));

    std::fs::rename(&offline, &egyszer).map_err(|hiba| hiba.to_string())?;
    assert_eq!(
        crate::munkasok::figyelt_gyokerek::mappafigyelo_lepes(
            &e.gyoker,
            &e.gyorstar,
            &mut elozo,
            &mut ismert,
            &ki,
        ),
        Some(false)
    );
    assert!(elozo
        .iter()
        .any(|mappa| mappa.fotok.iter().any(|kep| kep.ut == foto)));
    Ok(())
}

/// Az üres, egyszer beolvasott gyökér egyetlen próba után nem kerül újra bejárásra.
#[test]
fn az_ures_egyszeri_mappat_a_figyelo_csak_egyszer_jarja_be_695() -> Result<(), String> {
    let temp = TesztMappa::uj()?;
    let e = elrendezes(&temp)?;
    let egyszer = e.gyoker.with_file_name("ures-egyszer");
    std::fs::create_dir_all(&egyszer).map_err(|hiba| hiba.to_string())?;
    scanlista_allapot(&e, std::slice::from_ref(&egyszer), &[], &[])?;
    let egyszer_ut = szoveg(&egyszer);
    let mut elozo = fa_beolvas_figyelt_gyokerekkel(&e.gyoker, &[egyszer_ut], &[]);
    let (ki, be) = mpsc::channel();
    let mut ismert = HashMap::new();
    assert_eq!(
        crate::munkasok::figyelt_gyokerek::mappafigyelo_lepes(
            &e.gyoker,
            &e.gyorstar,
            &mut elozo,
            &mut ismert,
            &ki,
        ),
        Some(false)
    );

    let kesobbi = egyszer.join("kesobbi.jpg");
    iras(&kesobbi, b"kesobbi")?;
    assert_eq!(
        crate::munkasok::figyelt_gyokerek::mappafigyelo_lepes(
            &e.gyoker,
            &e.gyorstar,
            &mut elozo,
            &mut ismert,
            &ki,
        ),
        Some(false),
        "az üres egyszeri gyökér a következő körben ismét bejáródott"
    );
    assert!(!elozo
        .iter()
        .any(|mappa| mappa.fotok.iter().any(|foto| foto.ut == kesobbi)));
    assert!(matches!(be.try_recv(), Err(mpsc::TryRecvError::Empty)));
    Ok(())
}

/// A scanlist kizárása linkes úton is állhat (kézzel szerkesztett vagy régi fájl). Az induló
/// beállítás a háttérszálon oldja fel, így a felület szálán nincs mit feloldani.
#[cfg(unix)]
#[test]
fn az_indulo_beallitas_feloldja_a_linkes_scanlist_kizarast() -> Result<(), String> {
    let temp = TesztMappa::uj()?;
    let e = elrendezes(&temp)?;
    let link = e.gyoker.with_file_name("keptar-link");
    std::os::unix::fs::symlink(&e.gyoker, &link).map_err(|hiba| hiba.to_string())?;
    scanlistat_ir(&e, &[link.join("kizart")])?;

    let beallitas = crate::munkasok::figyelt_gyokerek::indulo_beallitas(&e.gyorstar, &link);
    assert_eq!(
        beallitas.kizart_gyokerek,
        [szoveg(&e.gyoker.join("kizart"))],
        "a linkes kizárás nem a feloldott úton jutott az oldalsávhoz"
    );
    Ok(())
}

/// A link nevén mentett figyelt gyökér feloldva a fő gyökér maga: a figyelő nem olvassa be még
/// egyszer, linkes útalakban (különben a rács és az oldalsáv két alakban kapná ugyanazt a fát, és
/// a feloldott úton mentett kizárás a linkes alakot nem fogná).
#[cfg(unix)]
#[test]
fn a_linkkent_mentett_gyoker_nem_olvasodik_be_masodszor_a_figyeloben() -> Result<(), String> {
    let temp = TesztMappa::uj()?;
    let e = elrendezes(&temp)?;
    let link = e.gyoker.with_file_name("keptar-link");
    std::os::unix::fs::symlink(&e.gyoker, &link).map_err(|hiba| hiba.to_string())?;
    let figyelt = vec![szoveg(&link)];
    iras(
        &e.gyorstar.join("watchedfolders.txt"),
        &pr_scan::watched::write_watched_folders(&figyelt),
    )?;

    let mut elozo = fa_beolvas_figyelt_gyokerekkel(&link, &figyelt, &[]);
    assert!(
        elozo.iter().all(|mappa| mappa.ut.starts_with(&e.gyoker)),
        "az induló beolvasás nem a feloldott úton járt"
    );
    let (ki, be) = mpsc::channel();
    let mut ismert = HashMap::new();
    assert_eq!(
        figyelt_lepes(&link, &e.gyorstar, &mut elozo, &mut ismert, &ki),
        Some(false),
        "a link nevén mentett gyökér másodszor is beolvasódott"
    );
    assert!(matches!(be.try_recv(), Err(mpsc::TryRecvError::Empty)));
    Ok(())
}

/// A relatív gyökér marad, ahogy megadták: a fa sorai és a mappák útvonalai nem változnak meg
/// attól, hogy a képtárat `..`-tal adták meg (a teljes fa képernyőképe is erre épül). Az abszolút
/// gyökér feloldott alakot kap, hogy a Mappakezelő feloldott kizárásaival összevethető legyen.
#[test]
fn a_relativ_gyoker_marad_az_abszolut_feloldodik() -> Result<(), String> {
    use crate::munkasok::figyelt_gyokerek::feloldott_gyoker;

    let relativ = Path::new("../../.tmp/nincs-ilyen-keptar");
    assert_eq!(feloldott_gyoker(relativ), relativ);

    let temp = TesztMappa::uj()?;
    let alap = crate::munkasok::figyelt_gyokerek::feloldott_utvonal(&temp);
    assert_eq!(feloldott_gyoker(&alap), alap);
    #[cfg(unix)]
    {
        let cel = alap.join("keptar");
        std::fs::create_dir_all(&cel).map_err(|hiba| hiba.to_string())?;
        let link = alap.join("keptar-link");
        std::os::unix::fs::symlink(&cel, &link).map_err(|hiba| hiba.to_string())?;
        assert_eq!(feloldott_gyoker(&link), cel);
    }
    Ok(())
}

/// A relatív gyökér a mentett figyelt utak közt nyers és feloldott alakban is szerepelhet, de a
/// fő gyökér ettől nem olvasódik be másodszor, abszolút útalakban (a fa sorai megkettőződnének).
#[cfg(unix)]
#[test]
fn a_relativ_gyoker_nem_olvasodik_be_masodszor_a_figyelt_utak_miatt() -> Result<(), String> {
    use std::path::Component;

    let temp = TesztMappa::uj()?;
    let alap = crate::munkasok::figyelt_gyokerek::feloldott_utvonal(&temp);
    iras(&alap.join("keptar/marad/a.jpg"), b"kep")?;
    // a gyökér a próba munkakönyvtárától számított relatív útja: annyi `..`, ahány szint van
    let szintek = std::env::current_dir()
        .map_err(|hiba| hiba.to_string())?
        .components()
        .filter(|resz| matches!(resz, Component::Normal(_)))
        .count();
    let mut relativ = PathBuf::new();
    relativ.extend(std::iter::repeat_n("..", szintek));
    relativ.extend(alap.join("keptar").components().skip(1));
    let feloldva = crate::munkasok::figyelt_gyokerek::feloldott_utvonal(&relativ);
    assert_eq!(feloldva, alap.join("keptar"));

    let figyelt = vec![szoveg(&relativ), szoveg(&alap.join("keptar"))];
    let mappak = fa_beolvas_figyelt_gyokerekkel(&relativ, &figyelt, &[]);
    assert_eq!(mappak.len(), 1, "a fő gyökér többször olvasódott be");
    assert!(
        mappak.iter().all(|mappa| mappa.ut.starts_with(&relativ)),
        "a relatív gyökér útalakja megváltozott"
    );
    Ok(())
}

/// A kizárt képtárgyökér alatt a figyelt és a "Keresés mindig" mappa a háttérfigyelő gyökere,
/// a "Keresés egyszer" pedig az induló képtárban marad. Változatlan tartalomnál nincs új esemény.
#[test]
fn a_kizart_gyoker_alatti_befoglalt_mappakat_az_indulas_es_a_figyelo_kore_is_hozza_662(
) -> Result<(), String> {
    use crate::munkasok::figyelt_gyokerek::{
        indulo_beallitas, kizart_a_sajat_adatmappaval, mappafigyelo_lepes,
    };

    let temp = TesztMappa::uj()?;
    let e = elrendezes(&temp)?;
    let figyelt = vec![szoveg(&e.gyoker.join("kizart").join("alatta"))];
    iras(
        &e.gyorstar.join("watchedfolders.txt"),
        &pr_scan::watched::write_watched_folders(&figyelt),
    )?;
    // a scanlist: `keptar/egyszer` előtag nélkül, `keptar/mindig` `+`, maga a képtár `-`
    scanlistat_ir(&e, std::slice::from_ref(&e.gyoker))?;
    let vart = ["keptar/egyszer", "keptar/kizart/alatta", "keptar/mindig"];

    let beallitas = indulo_beallitas(&e.gyorstar, &e.gyoker);
    let kizart = kizart_a_sajat_adatmappaval(&beallitas.kizart_gyokerek, &e.gyorstar);
    let indulo = fa_beolvas_figyelt_gyokerekkel(&e.gyoker, &beallitas.befoglalo_gyokerek, &kizart);
    assert_eq!(nevek(&e, &indulo)?, vart, "az induló beolvasás mást talált");

    let (ki, be) = mpsc::channel();
    let (mut elozo, mut ismert) = (indulo, HashMap::new());
    assert_eq!(
        mappafigyelo_lepes(&e.gyoker, &e.gyorstar, &mut elozo, &mut ismert, &ki),
        Some(false),
        "a változatlan egyszeri mappa nem okozott új beolvasási eseményt"
    );
    assert_eq!(nevek(&e, &elozo)?, vart, "a figyelő köre mást talált");
    assert!(matches!(be.try_recv(), Err(mpsc::TryRecvError::Empty)));

    let uj_kep = e.gyoker.join("mindig/uj.jpg");
    iras(&uj_kep, b"uj")?;
    assert_eq!(
        mappafigyelo_lepes(&e.gyoker, &e.gyorstar, &mut elozo, &mut ismert, &ki),
        Some(true),
        "a kizárt gyökér alatti befoglalt mappa új képe nem váltott ki frissítést"
    );
    let Eredmeny::Valtozasok { valtozasok, .. } = be
        .try_recv()
        .map_err(|hiba| format!("a befoglalt mappa változása hiányzik: {hiba}"))?
    else {
        return Err("a figyelő nem mappaváltozást küldött".to_owned());
    };
    assert!(
        valtozasok.uj_kepek.contains(&uj_kep),
        "a befoglalt mappa új képe nincs a változások között: {:?}",
        valtozasok.uj_kepek
    );
    Ok(())
}

#[path = "munkasok_kizaras_662_tesztek.rs"]
mod uj_662;
