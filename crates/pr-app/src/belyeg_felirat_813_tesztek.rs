//! A mentett `text=` felirat és a rács bélyegképe (#813). A futó PicasaPy mérése szerint a rács a
//! feliratot nem rajzolja a bélyegképre (sem sima, sem forgatott, sem vágott képen), ezért a
//! PicaRust sem. A képtárat, az ini-t, a referenciaképet és a bélyegképek helyét a
//! `tests/felirat_belyegkep_picasapy.py` írja.

use super::{belyegkep_szerkesztve, gyorstar_ut, Szerkesztesek};
use crate::beallitas::Beallitas;
use crate::beallitas_tar;
use crate::feladat::Sorban;
use crate::kepernyokep::{futtat, kepek_osszevetese, picasapy_referencia_fajl};
use crate::mappalista_nezet::{TaroltErtek, KULCS_FA_NEZET, KULCS_RENDEZES};
use crate::munkasok::{indit_belyegkep_szalak, Eredmeny, Foto, Munka};
use image::RgbImage;
use pr_render::lanc::szoveg::{SzovegBlokk, SzovegErtek};
use pr_render::szoveg_rajz::felirat_rajzolas;
use pr_thumbs::belyegkep::Pixelek;
use std::io::Write;
use std::path::{Path, PathBuf};
use std::sync::mpsc::{self, Receiver};
use std::sync::Arc;
use std::time::{Duration, SystemTime};

const KESZLET: &str = "picasapy-felirat-belyegkep";
/// A próbaképek módosítási ideje, mint a PicasaPy-szkriptben.
const IDO: u64 = 1_700_000_000;
const KUSZOB: u8 = 64;
/// A szokásos 5% itt laza: a ráégetett felirat a sima képen csak 4,5% eltérést adott.
const HATAR: f64 = 0.01;
const NEVEK: [&str; 3] = ["a-sima.jpg", "b-forgatott.jpg", "c-vagott.jpg"];
const VARAKOZAS: Duration = Duration::from_secs(30);
/// A figyelő másodpercenként néz rá az ini-re; ennyi csend után biztosan nem jön új kép.
const CSEND: Duration = Duration::from_secs(3);

struct Mappa(PathBuf);

impl Mappa {
    fn uj(nev: &str) -> Result<Self, String> {
        let gyoker = Path::new(env!("CARGO_MANIFEST_DIR"))
            .ancestors()
            .nth(2)
            .ok_or("nincs meg a munkafa gyökere")?
            .join(".tmp")
            .join(format!("picarust-813-{nev}-{}", std::process::id()));
        if gyoker.exists() {
            std::fs::remove_dir_all(&gyoker).map_err(|h| h.to_string())?;
        }
        std::fs::create_dir_all(gyoker.join("keptar")).map_err(|h| h.to_string())?;
        for nev in NEVEK {
            let forras = picasapy_referencia_fajl(&format!("{KESZLET}/keptar/{nev}"))?;
            let cel = gyoker.join("keptar").join(nev);
            std::fs::copy(forras, &cel).map_err(|h| h.to_string())?;
            std::fs::File::options()
                .write(true)
                .open(&cel)
                .and_then(|f| f.set_modified(SystemTime::UNIX_EPOCH + Duration::from_secs(IDO)))
                .map_err(|h| h.to_string())?;
        }
        Ok(Self(gyoker))
    }

    fn keptar(&self) -> PathBuf {
        self.0.join("keptar")
    }

    fn ini(&self, tartalom: &str) -> Result<(), String> {
        std::fs::write(self.keptar().join(".picasa.ini"), tartalom).map_err(|h| h.to_string())
    }

    fn foto(&self, nev: &str) -> Result<Foto, String> {
        let ut = self.keptar().join(nev);
        let adat = std::fs::metadata(&ut).map_err(|h| h.to_string())?;
        Ok(Foto {
            ut,
            meret: adat.len(),
            mtime_ns: pr_scan::modositasi_ido_ns(&adat),
        })
    }
}

impl Drop for Mappa {
    fn drop(&mut self) {
        // a takarítás hibája nem buktatja a próbát
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

/// A PicasaPy-mérés ini-je: mindhárom képen felirat, kettőn forgatás, illetve vágás is.
fn feliratos_ini() -> Result<String, String> {
    let ut = picasapy_referencia_fajl(&format!("{KESZLET}/ini.txt"))?;
    std::fs::read_to_string(ut).map_err(|h| h.to_string())
}

/// Ugyanaz az ini a `textactive=` és a `text=` sorok nélkül.
fn felirat_nelkul(ini: &str) -> String {
    ini.lines()
        .filter(|sor| !sor.starts_with("text"))
        .map(|sor| format!("{sor}\r\n"))
        .collect()
}

fn blokkok(ini: &str) -> Result<Vec<SzovegBlokk>, String> {
    let ertek = ini
        .lines()
        .find_map(|sor| sor.strip_prefix("text="))
        .ok_or("nincs text= sor a mérés ini-jében")?;
    match SzovegErtek::ertelmez(ertek) {
        SzovegErtek::Blokkok(blokkok) if !blokkok.is_empty() => Ok(blokkok),
        _ => Err(format!("a mérés text= sora nem értelmezhető: {ertek}")),
    }
}

fn geometria() -> Result<Vec<(String, [u32; 4])>, String> {
    let ut = picasapy_referencia_fajl(&format!("{KESZLET}/geometria.txt"))?;
    std::fs::read_to_string(ut)
        .map_err(|h| h.to_string())?
        .lines()
        .map(|sor| {
            let (nev, szamok) = sor.split_once('=').ok_or("hibás geometria-sor")?;
            let teglalap = szamok
                .split(',')
                .map(|szam| szam.trim().parse::<u32>().map_err(|h| h.to_string()))
                .collect::<Result<Vec<_>, _>>()?
                .try_into()
                .map_err(|_| "a geometria-sorban nem négy szám van")?;
            Ok((nev.to_owned(), teglalap))
        })
        .collect()
}

fn kepet_nyit(ut: &Path) -> Result<RgbImage, String> {
    Ok(image::open(ut)
        .map_err(|h| format!("{} nem olvasható: {h}", ut.display()))?
        .into_rgb8())
}

/// A főablak képe lapos, név szerint rendezett oldalsávval, mint a PicasaPy-referencián.
fn racsot_fenykepez(mappa: &Mappa) -> Result<RgbImage, String> {
    let gyorstar = mappa.0.join("gyorstar");
    beallitas_tar::kiir(
        &gyorstar,
        &[
            (KULCS_FA_NEZET, TaroltErtek::Logikai(false)),
            (KULCS_RENDEZES, TaroltErtek::Szoveg("name".to_owned())),
        ],
    )?;
    let kimenet = mappa.0.join("racs.png");
    let keptar = mappa.keptar();
    let beallitas = Beallitas::ertelmez(
        [
            "--kepernyokep",
            kimenet.to_str().ok_or("érvénytelen kimeneti útvonal")?,
            "--meret",
            "1000x680",
            "--kepek",
            keptar.to_str().ok_or("érvénytelen képtárútvonal")?,
            "--gyorstar",
            gyorstar.to_str().ok_or("érvénytelen gyorstárútvonal")?,
            "--felirat-mod",
            "none",
        ]
        .into_iter()
        .map(str::to_string),
    )?;
    let cel = beallitas
        .kepernyokep
        .clone()
        .ok_or("hiányzik a képernyőkép-beállítás")?;
    std::thread::spawn(move || futtat(&beallitas, &cel))
        .join()
        .map_err(|_| "a képernyőkép-futtató szál pánikolt")??;
    kepet_nyit(&kimenet)
}

#[test]
fn a_feliratos_kepek_racsa_a_picasapyval_egyezik_813() -> Result<(), String> {
    let mappa = Mappa::uj("racs")?;
    let ini = feliratos_ini()?;
    mappa.ini(&ini)?;
    let racs = racsot_fenykepez(&mappa)?;
    let referencia = kepet_nyit(&picasapy_referencia_fajl(&format!(
        "{KESZLET}/picasapy-racs.png"
    ))?)?;
    let feliratok = blokkok(&ini)?;
    let teglalapok = geometria()?;
    assert_eq!(teglalapok.len(), NEVEK.len());

    let mut kimenet = std::io::stdout();
    for (nev, [x, y, szel, mag]) in teglalapok {
        let rust = image::imageops::crop_imm(&racs, x, y, szel, mag).to_image();
        let minta = image::imageops::crop_imm(&referencia, x, y, szel, mag).to_image();
        let e = kepek_osszevetese(&rust, &minta, KUSZOB)?;
        let rovid = nev.trim_end_matches(".jpg");
        writeln!(
            kimenet,
            "FELULETHUSEG: racs-felirat-{rovid} terulet={x},{y},{szel}x{mag} kuszob={KUSZOB} eltero={}/{}",
            e.eltero_pixel, e.osszes_pixel
        )
        .map_err(|h| h.to_string())?;
        assert!(
            e.eltero_arany() <= HATAR,
            "{nev}: eltérés 1% felett: {}/{}",
            e.eltero_pixel,
            e.osszes_pixel
        );
        // ellenpróba: a bélyegképre ráégetett feliratot ugyanez a küszöb megfogja
        let raegetve = kepek_osszevetese(&felirat_rajzolas(&rust, &feliratok), &minta, KUSZOB)?;
        writeln!(
            kimenet,
            "ELLENPROBA: racs-felirat-{rovid} raegetett-felirattal eltero={}/{}",
            raegetve.eltero_pixel, raegetve.osszes_pixel
        )
        .map_err(|h| h.to_string())?;
        assert!(
            raegetve.eltero_arany() > HATAR,
            "{nev}: a ráégetett felirat átcsúszna a küszöbön: {}/{}",
            raegetve.eltero_pixel,
            raegetve.osszes_pixel
        );
    }
    Ok(())
}

#[test]
fn a_felirat_nem_valtoztat_a_belyegkepen_es_a_gyorstaron_813() -> Result<(), String> {
    let mappa = Mappa::uj("gyorstar")?;
    let feliratos = feliratos_ini()?;
    for nev in NEVEK {
        let foto = mappa.foto(nev)?;
        // külön, üres gyorstár: mindkét kép frissen készül
        let keszit = |ini: &str, gyorstar: &str| -> Result<_, String> {
            mappa.ini(ini)?;
            let gyorstar = mappa.0.join(format!("{gyorstar}-{nev}"));
            let szerkesztes = Szerkesztesek::uj().olvas(&foto.ut);
            let kep = belyegkep_szerkesztve(&foto, &gyorstar, &szerkesztes, |_| {})?;
            let fajl = gyorstar_ut(&foto, Path::new("gy"), &szerkesztes);
            let allapot = (
                fajl,
                szerkesztes.kulcs().to_owned(),
                szerkesztes.van_szerkesztese(),
            );
            Ok((kep, allapot))
        };
        let (nelkule, regi_allapot) = keszit(&felirat_nelkul(&feliratos), "nelkul")?;
        let (vele, uj_allapot) = keszit(&feliratos, "vele")?;
        assert_eq!((vele.szel, vele.mag), (nelkule.szel, nelkule.mag), "{nev}");
        assert!(
            vele.rgb == nelkule.rgb,
            "{nev}: a feliratos kép bélyegképe eltér a felirat nélkülitől"
        );
        assert_eq!(
            uj_allapot, regi_allapot,
            "{nev}: a meglévő gyorstár érvényes marad"
        );
    }
    Ok(())
}

fn kovetkezo(be: &Receiver<Eredmeny>) -> Result<(usize, Pixelek), String> {
    match be.recv_timeout(VARAKOZAS) {
        Ok(Eredmeny::Belyegkep {
            id, kep: Some(kep), ..
        }) => Ok((id, kep)),
        Ok(_) => Err("nem bélyegkép jött".to_string()),
        Err(hiba) => Err(format!("nem jött bélyegkép: {hiba}")),
    }
}

#[test]
fn a_felirat_modositasa_es_torlese_utan_nem_keszul_uj_belyegkep_813() -> Result<(), String> {
    let mappa = Mappa::uj("munkas")?;
    let feliratos = feliratos_ini()?;
    let nelkul = felirat_nelkul(&feliratos);
    mappa.ini(&nelkul)?;
    let sor = Arc::new(Sorban::uj());
    let (ki, be) = mpsc::channel();
    let mut munkak = Vec::new();
    for (id, nev) in NEVEK.into_iter().enumerate() {
        munkak.push(Munka {
            id,
            foto: mappa.foto(nev)?,
            mutat: true,
        });
    }
    sor.hatter(munkak);
    indit_belyegkep_szalak(1, &sor, &ki, &mappa.0.join("gyorstar"));
    for _ in NEVEK {
        kovetkezo(&be)?;
    }

    // az Alkalmaz, majd a felirat átírása és törlése: az ini változik, a bélyegkép nem
    assert!(feliratos.contains("1;127;7;FELIRAT"), "{feliratos}");
    for (lepes, ini) in [
        ("alkalmaz", feliratos.clone()),
        (
            "módosítás",
            feliratos.replace("1;127;7;FELIRAT", "1;134;13;MASIK FELIRAT"),
        ),
        ("törlés", nelkul.clone()),
    ] {
        mappa.ini(&ini)?;
        assert!(
            be.recv_timeout(CSEND).is_err(),
            "{lepes}: a felirat változása új bélyegképet küldött"
        );
    }

    // ellenpróba: a figyelő él, a forgatás változására jön a kép
    mappa.ini(&nelkul.replace("rotate(1)", "rotate(2)"))?;
    let (id, kep) = kovetkezo(&be)?;
    assert_eq!(id, 1);
    assert_eq!((kep.szel, kep.mag), (144, 108));
    Ok(())
}
