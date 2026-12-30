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

#[test]
fn a_tobb_kepet_iro_jog_egyszerre_kapja_meg_minden_utat() -> Proba {
    let kapu = MentesKapu::default();
    let (regi, uj, kep) = utak();
    let masik = Path::new("c").join("ket.jpg");
    let mut orzo = kapu.zar(&regi);
    let (ki, be) = mpsc::channel();
    let (szalu_kapu, utak) = (kapu.clone(), [masik.clone(), kep.clone()]);
    std::thread::spawn(move || {
        let jog = szalu_kapu.iras_kezd_tobb(&utak, 0);
        let _ = ki.send(jog.utak().to_vec());
    });
    assert!(kapu.teszt_varakozokra(1, Duration::from_secs(5)));
    // a várakozó a nem zárolt képét sem foglalja le: annak a mappája mozgatható
    let (zarva_ki, zarva) = mpsc::channel();
    let szalu_kapu = kapu.clone();
    std::thread::spawn(move || {
        drop(szalu_kapu.zar(Path::new("c")));
        let _ = zarva_ki.send(());
    });
    zarva.recv_timeout(Duration::from_secs(5))?;
    orzo.sikerult(&uj);
    drop(orzo);
    let kapott = be.recv_timeout(Duration::from_secs(5))?;
    assert_eq!(kapott, [masik, uj.join("egy.jpg")]);
    Ok(())
}

#[test]
fn a_mozgatas_alatt_kert_tetel_a_mozgatas_veget_varja_meg() -> Proba {
    let kapu = MentesKapu::default();
    let jel = kapu.mozgatas_indul();
    let n = kapu.indult_mozgatasok();
    let (ki, be) = mpsc::channel();
    let szalu_kapu = kapu.clone();
    std::thread::spawn(move || {
        szalu_kapu.varj_mozgatasra(n);
        let _ = ki.send(());
    });
    assert!(kapu.teszt_varakozokra(1, Duration::from_secs(5)));
    assert!(be.try_recv().is_err(), "a mozgatás még tart");
    drop(jel);
    be.recv_timeout(Duration::from_secs(5))?;
    Ok(())
}

#[test]
fn a_hatarido_vege_elott_nyilt_kapu_utan_ujra_indul_a_hatarido() -> Proba {
    let alap = crate::kepernyokep::racs_tesztek::TesztMappa::uj("1135-hatarido")?;
    let regi = alap.0.join("regi");
    fs::create_dir_all(&regi)?;
    let (ki, _be) = mpsc::channel();
    let munkas = SzerkesztoMunkas::indit(ki);
    let (enged, feloldas) = mpsc::channel();
    let (elert_ki, elert) = mpsc::channel();
    munkas.teszt_mentes_kaput_beallit(feloldas, elert_ki);
    let orzo = munkas.kapu().zar(&regi);
    let foto = Foto {
        ut: regi.join("egy.jpg"),
        meret: 1,
        mtime_ns: 0,
    };
    assert!(munkas.mentes(0, &foto, 1, "sepia=1;".to_owned(), None));
    // a kapu 700 ms-nál nyit, a mentés 1300 ms-nál fejeződik be: az 1000 ms-os határidő a
    // nyitástól újraindul
    let segito = std::thread::spawn(move || {
        std::thread::sleep(Duration::from_millis(700));
        drop(orzo);
        std::thread::sleep(Duration::from_millis(600));
        let elerte = elert.try_recv().is_ok();
        enged.send(()).is_ok() && elerte
    });
    assert_eq!(
        munkas.varj_kilepeskor(Duration::from_millis(1000)),
        Some(true)
    );
    assert!(segito.join().map_err(|_| "a segédszál összeomlott")?);
    Ok(())
}
