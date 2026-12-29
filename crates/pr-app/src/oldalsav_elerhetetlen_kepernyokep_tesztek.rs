//! A lecsatolt mappa és szomszédai a mappalistán a PicasaPy képéhez mérve (#1021). A
//! referencia: referencia/picasapy-lecsatolt-mappa (merd.py).
//!
//! Név szerinti rendezéssel a három sor: alfa-mappa (kijelölt), beta-mappa (a leválasztott
//! külső gyökér alatt) és gamma-mappa. A dőlt, halvány jelölés a #1091 jegy dolga, ezért a
//! jelölt sor mérése itt csak kiírt adat, a két szomszéd soré követelmény.

use std::io::Write;
use std::path::{Path, PathBuf};

use pr_index::Index;

use super::oldalsav_olvasatlan_tesztek::elteres_ketiranyu;
use super::racs_tesztek::TesztMappa;
use super::KepernyokepCel;
use crate::albumok_olvasas::AlbumForras;
use crate::mappalista_nezet::{TaroltErtek, KULCS_RENDEZES};
use crate::munkasok::figyelt_gyokerek::{fa_beolvas_figyelt_gyokerekkel, feloldott_utvonal};
use crate::munkasok::INDEX_FAJL;

const SOR_SZELESSEG: u32 = 230;
const SOR_MAGASSAG: u32 = 22;
const KIJELOLES_SZINE: [u8; 3] = [34, 93, 129];
const BETA_SZIN: [u8; 3] = [170, 60, 50];
const CSATORNA_KUSZOB: u8 = 64;

fn hiba(ok: impl std::fmt::Display) -> String {
    ok.to_string()
}

/// A kijelölt sor tetejének magassága: az első olyan sor a hasábban, ahonnan egy teljes
/// sormagasságon át a kijelölés színe áll.
fn kijelolt_sor_teteje(ut: &Path) -> Result<u32, String> {
    let kep = image::open(ut).map_err(hiba)?.into_rgb8();
    let kijelolt = |y: u32| {
        kep.get_pixel(3, y)
            .0
            .iter()
            .zip(KIJELOLES_SZINE)
            .all(|(a, b)| a.abs_diff(b) <= 12)
    };
    (100..kep.height() - SOR_MAGASSAG)
        .find(|&y| (y..y + SOR_MAGASSAG).all(kijelolt))
        .ok_or_else(|| format!("nincs kijelölt sor a képen: {}", ut.display()))
}

fn sort_kivag(forras: &Path, cel: &Path, y: u32) -> Result<(), String> {
    let kep = image::open(forras).map_err(hiba)?.into_rgb8();
    image::imageops::crop_imm(&kep, 0, y, SOR_SZELESSEG, SOR_MAGASSAG)
        .to_image()
        .save(cel)
        .map_err(hiba)
}

/// Hány képpont mutatja a `beta-mappa` képének színét a rács területén.
fn beta_belyeg_kepontok(ut: &Path) -> Result<usize, String> {
    let kep = image::open(ut).map_err(hiba)?.into_rgb8();
    Ok(kep
        .enumerate_pixels()
        .filter(|(x, y, pixel)| {
            *x > 260
                && (130..560).contains(y)
                && pixel
                    .0
                    .iter()
                    .zip(BETA_SZIN)
                    .all(|(a, b)| a.abs_diff(b) <= 24)
        })
        .count())
}

/// Három mappa, közülük a középső egy második figyelt gyökér alatt, és az első indulás indexe.
fn keptarat_keszit(munka: &Path) -> Result<(PathBuf, PathBuf), String> {
    let keptar = munka.join("keptar");
    let kulso = munka.join("kulso");
    let gyorstar = munka.join("gyorstar");
    for (mappa, szin) in [
        (keptar.join("alfa-mappa"), [70, 110, 160]),
        (kulso.join("beta-mappa"), BETA_SZIN),
        (keptar.join("gamma-mappa"), [60, 140, 90]),
    ] {
        std::fs::create_dir_all(&mappa).map_err(hiba)?;
        image::RgbImage::from_pixel(320, 240, image::Rgb(szin))
            .save(mappa.join("kep-0.jpg"))
            .map_err(hiba)?;
    }
    std::fs::create_dir_all(&gyorstar).map_err(hiba)?;
    let keptar = feloldott_utvonal(&keptar);
    let jeloltek: Vec<String> = [&keptar, &feloldott_utvonal(&kulso)]
        .iter()
        .map(|ut| ut.to_string_lossy().into_owned())
        .collect();
    let figyelt = pr_scan::watched::write_watched_folders(&jeloltek);
    std::fs::write(gyorstar.join("watchedfolders.txt"), figyelt).map_err(hiba)?;
    let nev_szerint = TaroltErtek::Szoveg("name".to_owned());
    crate::beallitas_tar::kiir(&gyorstar, &[(KULCS_RENDEZES, nev_szerint)])?;

    let mappak = fa_beolvas_figyelt_gyokerekkel(&keptar, &jeloltek, &[]);
    AlbumForras::uj_gyokerrel(&gyorstar, &keptar).olvas(&mappak);
    let mut index = Index::megnyit(&gyorstar.join(INDEX_FAJL)).map_err(hiba)?;
    for mappa in &mappak {
        index.olvasottra_allit(&mappa.ut).map_err(hiba)?;
    }
    drop(index);
    Ok((keptar, gyorstar))
}

/// A második gyökér leválik: a helyén üres könyvtár marad.
fn levalaszt(munka: &Path) -> Result<(), String> {
    let kulso = munka.join("kulso");
    std::fs::rename(&kulso, munka.join("kulso-el")).map_err(hiba)?;
    std::fs::create_dir(&kulso).map_err(hiba)
}

fn kepet_keszit(cel: KepernyokepCel) -> Result<(), String> {
    std::thread::spawn(move || super::keszit(&cel))
        .join()
        .map_err(|_| "a képernyőkép-futtató pánikolt".to_owned())?
}

#[test]
fn a_lecsatolt_mappa_szomszed_sorai_a_picasapyhez_merhetok() -> Result<(), String> {
    let picasapy = super::picasapy_referencia_fajl("picasapy-lecsatolt-mappa/oldalsav.png")?;
    let munka = TesztMappa::uj("lecsatolt-mappa-kep")?;
    let (keptar, gyorstar) = keptarat_keszit(&munka.0)?;

    let rust = munka.0.join("picarust.png");
    let cel = KepernyokepCel {
        gyoker: keptar,
        gyorstar,
        kimenet: rust.clone(),
        szelesseg: 1000,
        magassag: 680,
        aktiv_mappa: Some(0),
        allapot: None,
        nezo_id: None,
        kereses: None,
        kijelolt: None,
        cella_meret: 128,
        felirat_mod: "none".to_owned(),
    };
    // lecsatolás előtt egyszer megjelenik a mappa, ettől kerül a bélyegképe a gyorstárba
    kepet_keszit(KepernyokepCel {
        kimenet: munka.0.join("picarust-elotte.png"),
        aktiv_mappa: Some(1),
        ..cel.clone()
    })?;
    levalaszt(&munka.0)?;
    kepet_keszit(cel.clone())?;
    // a lecsatolt mappa megnyitva: a tájékoztató sáv is látszik
    let megnyitott = munka.0.join("picarust-megnyitott.png");
    kepet_keszit(KepernyokepCel {
        kimenet: megnyitott.clone(),
        aktiv_mappa: Some(1),
        ..cel
    })?;
    let belyeg = beta_belyeg_kepontok(&megnyitott)?;
    assert!(
        belyeg > 2000,
        "a lecsatolt mappa bélyegképe nem a gyorstárból jött: {belyeg}"
    );

    let (rust_y, picasapy_y) = (kijelolt_sor_teteje(&rust)?, kijelolt_sor_teteje(&picasapy)?);
    let mut tul_nagy = Vec::new();
    for (sorszam, nev, szomszed) in [
        (0, "alfa-mappa-kijelolt", true),
        (1, "beta-mappa-lecsatolt", false),
        (2, "gamma-mappa", true),
    ] {
        let rust_sor = munka.0.join(format!("picarust-{nev}.png"));
        let picasapy_sor = munka.0.join(format!("picasapy-{nev}.png"));
        let y = rust_y + sorszam * SOR_MAGASSAG;
        sort_kivag(&rust, &rust_sor, y)?;
        sort_kivag(
            &picasapy,
            &picasapy_sor,
            picasapy_y + sorszam * SOR_MAGASSAG,
        )?;
        let elteres = super::png_osszevetese(&rust_sor, &picasapy_sor, CSATORNA_KUSZOB)?;
        let (eltero, osszes) = (elteres.eltero_pixel, elteres.osszes_pixel);
        let (ketiranyu, _) = elteres_ketiranyu(&rust_sor, &picasapy_sor)?;
        let fajta = if szomszed {
            "FELULETHUSEG"
        } else {
            "FELULETHUSEG-JELOLT-1091"
        };
        writeln!(
            std::io::stdout(),
            "{fajta}: {nev} terulet=0,{y},{SOR_SZELESSEG}x{SOR_MAGASSAG} \
             kuszob={CSATORNA_KUSZOB} eltero={eltero}/{osszes} ketiranyu-1px={ketiranyu}/{osszes}"
        )
        .map_err(hiba)?;
        if szomszed && eltero * 100 > osszes * 5 {
            tul_nagy.push(format!("{nev}: {eltero}/{osszes}"));
        }
    }
    assert!(tul_nagy.is_empty(), "5% fölötti szomszéd sor: {tul_nagy:?}");
    Ok(())
}
