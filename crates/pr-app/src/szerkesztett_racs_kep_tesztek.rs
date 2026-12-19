//! A szerkesztett képek rácsa a PicasaPy képe mellett (#549). A képtárat, az ini-t, a
//! referenciaképet és a bélyegképek helyét a `szerkesztett_racs_kep_picasapy.py` írja.

use std::io::Write;
use std::path::Path;
use std::time::{Duration, SystemTime};

use image::RgbImage;

use super::{kepernyokep_moddal, TesztMappa};
use crate::kepernyokep::{kepek_osszevetese, picasapy_referencia_fajl};

const KESZLET: &str = "picasapy-szerkesztett-racs";
/// A próbaképek módosítási ideje, mint a PicasaPy-szkriptben.
const IDO: u64 = 1_700_000_000;
const KUSZOB: u8 = 64;
const HATAR: f64 = 0.05;
/// A szerkesztés nélkül is a referenciával egyező képek.
const SZERKESZTETLEN: [&str; 2] = ["a-eredeti.jpg", "e-serult.jpg"];

struct Belyegkep {
    nev: String,
    teglalap: [u32; 4],
}

fn belyegkepek() -> Result<Vec<Belyegkep>, String> {
    let ut = picasapy_referencia_fajl(&format!("{KESZLET}/geometria.txt"))?;
    std::fs::read_to_string(ut)
        .map_err(|h| h.to_string())?
        .lines()
        .map(|sor| {
            let (nev, szamok) = sor.split_once('=').ok_or("hibás geometria-sor")?;
            let szamok = szamok
                .split(',')
                .map(|szam| szam.trim().parse::<u32>().map_err(|h| h.to_string()))
                .collect::<Result<Vec<_>, _>>()?;
            let teglalap = szamok.try_into().map_err(|_| "nem négy szám")?;
            Ok(Belyegkep {
                nev: nev.to_string(),
                teglalap,
            })
        })
        .collect()
}

fn kepet_nyit(ut: &Path) -> Result<RgbImage, String> {
    Ok(image::open(ut)
        .map_err(|h| format!("{} nem olvasható: {h}", ut.display()))?
        .into_rgb8())
}

fn keptarat_ir(keptar: &Path, kepek: &[Belyegkep]) -> Result<(), String> {
    std::fs::create_dir_all(keptar).map_err(|h| h.to_string())?;
    for kep in kepek {
        let forras = picasapy_referencia_fajl(&format!("{KESZLET}/keptar/{}", kep.nev))?;
        let cel = keptar.join(&kep.nev);
        std::fs::copy(forras, &cel).map_err(|h| h.to_string())?;
        std::fs::File::options()
            .write(true)
            .open(&cel)
            .and_then(|fajl| fajl.set_modified(SystemTime::UNIX_EPOCH + Duration::from_secs(IDO)))
            .map_err(|h| h.to_string())?;
    }
    Ok(())
}

/// A PicaRust rácsa lapos, név szerint rendezett oldalsávval, mint a referencián.
fn racskep(mappa: &Path, keptar: &Path, nev: &str) -> Result<RgbImage, String> {
    let gyorstar = mappa.join(format!("gyorstar-{nev}"));
    crate::beallitas_tar::kiir(
        &gyorstar,
        &[
            (
                crate::mappalista_nezet::KULCS_FA_NEZET,
                crate::mappalista_nezet::TaroltErtek::Logikai(false),
            ),
            (
                crate::mappalista_nezet::KULCS_RENDEZES,
                crate::mappalista_nezet::TaroltErtek::Szoveg("name".to_owned()),
            ),
        ],
    )?;
    let kimenet = mappa.join(format!("{nev}.png"));
    kepernyokep_moddal(keptar, &gyorstar, &kimenet, "none")?;
    kepet_nyit(&kimenet)
}

fn kivagas(kep: &RgbImage, [x, y, szel, mag]: [u32; 4]) -> RgbImage {
    image::imageops::crop_imm(kep, x, y, szel, mag).to_image()
}

#[test]
fn a_szerkesztett_kepek_belyegkepe_a_picasapyval_egyezik() -> Result<(), String> {
    let kepek = belyegkepek()?;
    assert_eq!(kepek.len(), 5);
    let referencia = kepet_nyit(&picasapy_referencia_fajl(&format!(
        "{KESZLET}/picasapy-racs.png"
    ))?)?;
    let mappa = TesztMappa::uj("szerkesztett")?;
    let keptar = mappa.0.join("keptar");
    keptarat_ir(&keptar, &kepek)?;

    // ellenpróba: ini nélkül a szerkesztett képek nem egyezhetnek a referenciával
    let nyers = racskep(&mappa.0, &keptar, "nyers")?;
    let ini = picasapy_referencia_fajl(&format!("{KESZLET}/ini.txt"))?;
    std::fs::copy(ini, keptar.join(".picasa.ini")).map_err(|h| h.to_string())?;
    let szerkesztett = racskep(&mappa.0, &keptar, "szerkesztett")?;

    let mut kimenet = std::io::stdout();
    for Belyegkep { nev, teglalap } in &kepek {
        let minta = kivagas(&referencia, *teglalap);
        let e = kepek_osszevetese(&kivagas(&szerkesztett, *teglalap), &minta, KUSZOB)?;
        let [x, y, szel, mag] = *teglalap;
        writeln!(
            kimenet,
            "FELULETHUSEG: racs-{} terulet={x},{y},{szel}x{mag} kuszob={KUSZOB} eltero={}/{}",
            nev.trim_end_matches(".jpg"),
            e.eltero_pixel,
            e.osszes_pixel
        )
        .map_err(|h| h.to_string())?;
        assert!(
            e.eltero_arany() <= HATAR,
            "{nev}: eltérés 5% felett: {}/{}",
            e.eltero_pixel,
            e.osszes_pixel
        );
        let nelkul = kepek_osszevetese(&kivagas(&nyers, *teglalap), &minta, KUSZOB)?;
        assert_eq!(
            nelkul.eltero_arany() <= HATAR,
            SZERKESZTETLEN.contains(&nev.as_str()),
            "{nev}: ini nélkül {}/{}",
            nelkul.eltero_pixel,
            nelkul.osszes_pixel
        );
    }
    Ok(())
}
