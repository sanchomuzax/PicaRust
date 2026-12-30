//! A mentő szál kapujának próbái (#1135): az útvonal a mozgatás után, a beragadás elleni őrző,
//! a futó írás bevárása és a kilépés.

use super::*;
use crate::munkasok::{Eredmeny, Foto};
use crate::szerkeszto_munkas::SzerkesztoMunkas;
use std::fs;
use std::sync::mpsc;
use std::time::Duration;

type Proba = Result<(), Box<dyn std::error::Error>>;

/// Az írásjog útja külön szálon kérve, hogy a beragadt kapu ne akassza meg a próbát.
fn irasi_ut(
    kapu: &MentesKapu,
    ut: &Path,
    ettol: usize,
) -> Result<PathBuf, Box<dyn std::error::Error>> {
    let (ki, be) = mpsc::channel();
    let (kapu, ut) = (kapu.clone(), ut.to_path_buf());
    std::thread::spawn(move || {
        let jog = kapu.iras_kezd(&ut, ettol);
        let _ = ki.send(jog.ut().to_path_buf());
    });
    Ok(be.recv_timeout(Duration::from_secs(5))?)
}

fn mozgat(kapu: &MentesKapu, regi: &Path, uj: &Path) {
    let mut orzo = kapu.zar(regi);
    orzo.sikerult(uj);
}

fn utak() -> (PathBuf, PathBuf, PathBuf) {
    let regi = Path::new("a").join("nyar");
    let uj = Path::new("b").join("nyar");
    let kep = regi.join("egy.jpg");
    (regi, uj, kep)
}

#[test]
fn oda_es_vissza_mozgatas_utan_mindegyik_egyszer_hat() -> Proba {
    let kapu = MentesKapu::default();
    let (regi, uj, kep) = utak();
    mozgat(&kapu, &regi, &uj);
    // a felület még nem vette át: a régi úton kért mentés az új útra megy
    assert_eq!(irasi_ut(&kapu, &kep, kapu.atvett())?, uj.join("egy.jpg"));
    // átvétel után a régi út a helyén újra létrehozott mappáé, nem íródik át
    kapu.atveve();
    assert_eq!(irasi_ut(&kapu, &kep, kapu.atvett())?, kep);
    mozgat(&kapu, &uj, &regi);
    // mindkét mozgatás előtt kért mentés: oda, majd vissza, körbejárás nélkül
    assert_eq!(irasi_ut(&kapu, &kep, 0)?, kep);
    // a kettő között kért mentés visszafelé is követ
    assert_eq!(irasi_ut(&kapu, &uj.join("egy.jpg"), 1)?, kep);
    Ok(())
}

#[test]
fn a_meghiusult_mozgatas_utan_a_regi_ut_marad() -> Proba {
    let kapu = MentesKapu::default();
    let (regi, _, kep) = utak();
    drop(kapu.zar(&regi));
    assert_eq!(irasi_ut(&kapu, &kep, 0)?, kep);
    Ok(())
}

#[test]
fn a_panikolo_mozgato_szal_utan_a_kapu_nyitva() -> Proba {
    let kapu = MentesKapu::default();
    let (regi, _, kep) = utak();
    let (szalu_kapu, szalu_regi) = (kapu.clone(), regi.clone());
    let szal = std::thread::spawn(move || {
        let _orzo = szalu_kapu.zar(&szalu_regi);
        std::panic::resume_unwind(Box::new("próbához kért összeomlás"));
    });
    let vege: std::thread::Result<()> = szal.join();
    assert!(vege.is_err());
    assert_eq!(irasi_ut(&kapu, &kep, 0)?, kep);
    Ok(())
}

#[test]
fn a_mozgatas_megvarja_a_futo_irast() -> Proba {
    let kapu = MentesKapu::default();
    let (regi, _, kep) = utak();
    let jog = kapu.iras_kezd(&kep, 0);
    let (ki, be) = mpsc::channel();
    let szalu_kapu = kapu.clone();
    std::thread::spawn(move || {
        let _orzo = szalu_kapu.zar(&regi);
        let _ = ki.send(());
    });
    assert!(
        be.recv_timeout(Duration::from_millis(200)).is_err(),
        "futó írás mellett nem indul a mozgatás"
    );
    drop(jog);
    be.recv_timeout(Duration::from_secs(5))?;
    Ok(())
}

#[test]
fn a_mozgatas_mogott_varakozo_mentest_a_kilepes_is_megvarja() -> Proba {
    let alap = crate::kepernyokep::racs_tesztek::TesztMappa::uj("1135-kapu")?;
    let (regi, uj) = (alap.0.join("regi"), alap.0.join("uj"));
    fs::create_dir_all(&regi)?;
    let (ki, be) = mpsc::channel();
    let munkas = SzerkesztoMunkas::indit(ki);
    let mut orzo = munkas.kapu().zar(&regi);
    let foto = Foto {
        ut: regi.join("egy.jpg"),
        meret: 1,
        mtime_ns: 0,
    };
    assert!(munkas.mentes(0, &foto, 1, "sepia=1;".to_owned(), None));
    let (szalu_regi, szalu_uj) = (regi.clone(), uj.clone());
    let mozgato = std::thread::spawn(move || -> std::io::Result<()> {
        std::thread::sleep(Duration::from_millis(400));
        fs::rename(&szalu_regi, &szalu_uj)?;
        orzo.sikerult(&szalu_uj);
        Ok(())
    });
    // a rövid kilépési keretbe a mozgatás ideje nem számít bele
    assert_eq!(
        munkas.varj_kilepeskor(Duration::from_millis(100)),
        Some(true)
    );
    mozgato.join().map_err(|_| "a mozgató szál összeomlott")??;
    assert!(!regi.exists(), "a régi mappa nem jön létre újra");
    let ini = fs::read_to_string(uj.join(".picasa.ini"))?;
    assert!(ini.contains("filters=sepia=1;"), "{ini}");
    // az eredmény is az új utat adja
    let eredmeny = be.recv_timeout(Duration::from_secs(5))?;
    assert!(matches!(
        &eredmeny,
        Eredmeny::SzerkesztoMentes { foto, ini, eredmeny: Ok(()), .. }
            if *foto == uj.join("egy.jpg") && *ini == uj.join(".picasa.ini")
    ));
    Ok(())
}
