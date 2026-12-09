//! A Mappakezelő scanlist-állapotai a beolvasásban (#360): a kizárt (`-`) mappa és a fája nem
//! kerül a képtárba, az album- és képadatba, sem az induláskor, sem a háttérfigyelőből; a
//! „mindig" (`+`) és az „egyszer" (előtag nélküli) állapot nem szűr, ahogy a PicasaPy bejárója
//! sem használja őket. A kizárás a képtáron kívüli figyelt gyökérre is érvényes.

use std::collections::HashSet;
use std::path::{Path, PathBuf};
use std::sync::mpsc::{self, Receiver};
use std::time::{Duration, Instant};

use super::TesztMappa;
use crate::munkasok::figyelt_gyokerek::{
    fa_beolvas_figyelt_gyokerekkel, indit_mappafigyelot_figyelt_gyokerekkel,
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
    let alap = std::fs::canonicalize(&**temp).map_err(|hiba| hiba.to_string())?;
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
    let kizart: Vec<String> = kizart.iter().map(|ut| szoveg(ut)).collect();
    let bajtok = pr_scan::scanlist::write_scan_list(
        &[szoveg(&e.gyoker.join("egyszer"))],
        &kizart,
        &[szoveg(&e.gyoker.join("mindig"))],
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
