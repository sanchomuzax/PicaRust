use std::collections::{HashMap, HashSet};
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{mpsc, Arc};
use std::time::{Duration, Instant};

use image::{ImageFormat, Rgb, RgbImage};
use slint::{ComponentHandle, Model};

use super::belso_tesztek::MunkaMappa;
use super::hatter::{keres_hatterszalon, vedett_belyegek, HatokorCel, KepAdat};
use super::{CsoportAllapot, DuplikatumKezelo, HatterUzenet, MuveletKerelem};
use crate::felulet_generalt::DuplikatumAllapot;
use crate::ures_allapot::tesztek::probaablak;

fn csoport(utak: Vec<PathBuf>) -> CsoportAllapot {
    CsoportAllapot {
        tavolsag: None,
        kivalasztott: 0,
        utak,
    }
}
fn varj(mut feltetel: impl FnMut() -> bool) -> Result<(), String> {
    let hatarido = Instant::now() + Duration::from_secs(10);
    while !feltetel() {
        if Instant::now() >= hatarido {
            return Err("időtúllépés".to_owned());
        }
        std::thread::sleep(Duration::from_millis(2));
    }
    Ok(())
}
fn kesz(generacio: u64, megszakitva: bool) -> HatterUzenet {
    HatterUzenet::KeresesKesz {
        generacio,
        pontos: Vec::new(),
        hasonlo: Vec::new(),
        megszakitva,
        hiba: None,
        belyegek: HashMap::new(),
    }
}

#[test]
fn a_talalat_elobb_jo_mint_a_belyegkepek() -> Result<(), String> {
    let munka = MunkaMappa::uj("talalat-elobb")?;
    let minta =
        Path::new(env!("CARGO_MANIFEST_DIR")).join("referencia/picasapy-dedup/minta/a1.jpg");
    let mut kepek = Vec::new();
    for nev in ["a1.jpg", "a2.jpg"] {
        let ut = munka.0.join(nev);
        fs::copy(&minta, &ut).map_err(|h| h.to_string())?;
        let adat = fs::metadata(&ut).map_err(|h| h.to_string())?;
        kepek.push(KepAdat {
            ut,
            mtime_ns: pr_scan::modositasi_ido_ns(&adat),
            meret: adat.len(),
        });
    }
    let (ki, be) = mpsc::channel();
    let stop = Arc::new(AtomicBool::new(false));
    keres_hatterszalon(1, HatokorCel::Kijeloles(kepek), false, None, stop, ki);
    let uzenetek: Vec<_> = be.try_iter().collect();
    let hely = |keres: bool| {
        uzenetek.iter().position(|u| {
            matches!(u, HatterUzenet::KeresesKesz { .. }) == keres
                && matches!(u, HatterUzenet::Belyegek { .. }) != keres
        })
    };
    assert!(
        hely(true) < hely(false),
        "a sorrend rossz: {}",
        uzenetek.len()
    );
    assert!(
        uzenetek.iter().any(|u| matches!(u,
            HatterUzenet::KeresesKesz { pontos, belyegek, .. }
            if pontos.len() == 1 && belyegek.is_empty())),
        "a találat nem bélyegkép nélkül érkezett"
    );
    Ok(())
}

#[test]
fn a_sorban_allo_keres_eltunt_megtartandoja_uzenetet_ad() -> Result<(), String> {
    let munka = MunkaMappa::uj("atfedo-keres")?;
    let (marad, masik) = (munka.0.join("marad.jpg"), munka.0.join("masik.jpg"));
    fs::write(&marad, b"kep").map_err(|h| h.to_string())?;
    fs::write(&masik, b"kep").map_err(|h| h.to_string())?;
    let (_ablak, app) = probaablak()?;
    let mut kezelo = DuplikatumKezelo::uj(&app);
    kezelo.muvelet_folyamatban = true;
    let kerelem = |megtartando: PathBuf, torlendok: Vec<PathBuf>| MuveletKerelem {
        megtartando,
        torlendok,
        kukaba: false,
        gyorstar: None,
    };
    let kozos = PathBuf::from("kozos.jpg");
    kezelo.varakozo_muveletek.extend([
        kerelem(marad.clone(), vec![kozos.clone(), masik.clone()]),
        kerelem(kozos.clone(), vec![munka.0.join("harmadik.jpg")]),
        kerelem(marad.clone(), vec![kozos.clone()]),
    ]);
    kezelo
        .hatter_ki
        .send(HatterUzenet::MuveletKesz {
            feloldott: HashSet::from([kozos.clone()]),
            hibak: Vec::new(),
            frissek: Vec::new(),
        })
        .map_err(|h| h.to_string())?;
    kezelo.utem(&app);
    assert!(kezelo.varakozo_muveletek.is_empty());
    assert!(!kezelo.mar_kert(&csoport(vec![marad, kozos.clone()])));
    assert_eq!(
        app.global::<DuplikatumAllapot>().get_hiba_szoveg().as_str(),
        format!(
            "A megtartandó fájl nem található, a csoport változatlan maradt: {}",
            kozos.display()
        )
    );
    varj(|| {
        kezelo.utem(&app);
        !kezelo.muvelet_folyamatban
    })?;
    assert!(!masik.exists(), "a másik törlendő nem került át");
    Ok(())
}

#[test]
fn a_megszakitott_kereses_utan_a_szerkesztett_belyegkep_potlodik() -> Result<(), String> {
    let munka = MunkaMappa::uj("megszakitott-belyeg")?;
    let ut = munka.0.join("kep.png");
    RgbImage::from_fn(160, 80, |x, _| Rgb([x as u8, 30, 30]))
        .save_with_format(&ut, ImageFormat::Png)
        .map_err(|h| h.to_string())?;
    fs::write(
        munka.0.join(".picasa.ini"),
        b"[kep.png]\r\nfilters=bw=1;\r\nrotate=rotate(1)\r\n",
    )
    .map_err(|h| h.to_string())?;
    let adat = fs::metadata(&ut).map_err(|h| h.to_string())?;
    let (_ablak, app) = probaablak()?;
    let mut kezelo = DuplikatumKezelo::uj(&app);
    kezelo.generacio = 5;
    kezelo.gyorstar = Some(munka.0.join("gyorstar"));
    kezelo.kulcsok = HashMap::from([(ut.clone(), (pr_scan::modositasi_ido_ns(&adat), adat.len()))]);
    kezelo.csoportok = vec![csoport(vec![ut.clone(), ut.clone()])];
    kezelo
        .hatter_ki
        .send(kesz(5, true))
        .map_err(|h| h.to_string())?;
    varj(|| {
        kezelo.utem(&app);
        kezelo.belyegek.contains_key(&ut)
    })?;
    let kep = &kezelo.belyegek[&ut];
    assert!(kep.size().height > kep.size().width);
    Ok(())
}

#[test]
fn a_megse_a_kesz_kereses_utan_nem_allitja_le_a_belyegkepeket() -> Result<(), String> {
    let (_ablak, app) = probaablak()?;
    let mut kezelo = DuplikatumKezelo::uj(&app);
    let stop = Arc::new(AtomicBool::new(false));
    kezelo.megszakit = Some(Arc::clone(&stop));
    kezelo.megse();
    assert!(!stop.load(Ordering::SeqCst));
    kezelo.keres_folyamatban = true;
    kezelo.megse();
    assert!(stop.load(Ordering::SeqCst));
    vedett_belyegek(|| std::panic::resume_unwind(Box::new("próba")));
    Ok(())
}

#[test]
fn a_kesobb_erkezo_belyegkep_a_meglevo_sorba_kerul() -> Result<(), String> {
    let (_ablak, app) = probaablak()?;
    let mut kezelo = DuplikatumKezelo::uj(&app);
    let ut = PathBuf::from("kep.jpg");
    kezelo.csoportok = vec![csoport(vec![ut.clone(), PathBuf::from("masik.jpg")])];
    kezelo.slint_csoportok_frissit(&app);
    let g = app.global::<DuplikatumAllapot>();
    let elotte = g.get_csoportok();
    kezelo
        .hatter_ki
        .send(HatterUzenet::Belyegek {
            generacio: kezelo.generacio,
            belyegek: HashMap::from([(
                ut,
                pr_thumbs::belyegkep::Pixelek {
                    szel: 8,
                    mag: 8,
                    rgb: [220, 30, 40].repeat(64),
                },
            )]),
        })
        .map_err(|h| h.to_string())?;
    kezelo.utem(&app);
    assert!(
        g.get_csoportok() == elotte,
        "a csoportok listája kicserélődött"
    );
    let sor = elotte.row_data(0).ok_or("nincs csoport")?;
    let meret = |i| sor.kepek.row_data(i).map(|kep| kep.belyegkep.size().width);
    assert_eq!((meret(0), meret(1)), (Some(8), Some(0)));
    Ok(())
}

#[test]
fn a_nyitott_parbeszed_felirata_koveti_a_kijelolest() -> Result<(), String> {
    for (darab, vart) in [
        (0, "Kijelölt képek (nincs)"),
        (1, "Kijelölt képek (nincs)"),
        (2, "Kijelölt képek (2)"),
        (3, "Kijelölt képek (3)"),
    ] {
        assert_eq!(super::kijeloles_felirata(darab), vart);
    }
    Ok(())
}

#[test]
fn a_felig_sikerult_athelyezes_utan_a_kep_kikerul_a_csoportbol() -> Result<(), String> {
    let munka = MunkaMappa::uj("felig-athelyezett")?;
    let (marad, mozgo) = (munka.0.join("marad.jpg"), munka.0.join("mozgo.jpg"));
    for ut in [&marad, &mozgo] {
        fs::write(ut, b"kep").map_err(|h| h.to_string())?;
    }
    fs::write(munka.0.join(".picasa.ini"), b"[mozgo.jpg]\r\nstar=yes\r\n")
        .map_err(|h| h.to_string())?;
    // a célmappa ini-je helyén mappa áll: a kép átkerül, az adatai nem írhatók ki
    let cel = munka.0.join(crate::duplikatum::DUPLIKATUMOK_ALMAPPA);
    fs::create_dir_all(cel.join(".picasa.ini").join("tele")).map_err(|h| h.to_string())?;
    let (_ablak, app) = probaablak()?;
    let mut kezelo = DuplikatumKezelo::uj(&app);
    kezelo.csoportok = vec![csoport(vec![marad, mozgo.clone()])];
    kezelo.duplikatumok_mappaba(&app, 0, None);
    varj(|| {
        kezelo.utem(&app);
        !kezelo.muvelet_folyamatban
    })?;
    assert!(!mozgo.exists() && cel.join("mozgo.jpg").is_file());
    assert!(
        kezelo.csoportok.is_empty(),
        "az elvitt kép a csoportban maradt"
    );
    let hiba = app.global::<DuplikatumAllapot>().get_hiba_szoveg();
    assert!(!hiba.is_empty(), "az adatok hibája nem látszik");
    Ok(())
}
