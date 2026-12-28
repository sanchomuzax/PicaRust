//! A #987 második leletének próbái: a vetítés forgatása és csillaga, a sérült kép ablaka.
use super::*;
use crate::{DiavetitesAllapot, FigyelmeztetoAllapot};
use std::sync::mpsc;
use std::thread::JoinHandle;
use std::time::{Duration, Instant};

/// A sérült kép ablakának gombjai az ablak közepéhez képest, egy fájlnévnél.
const ELREJT_GOMB: f32 = -49.0;
const NE_REJTSE_GOMB: f32 = 53.0;
const MEGSE_GOMB: f32 = 131.5;

/// A mappa `.picasa.ini`-jének zárja: az odaíró szál addig áll, míg el nem engedik.
fn zarol(ini: PathBuf) -> Result<(mpsc::Sender<()>, JoinHandle<()>), String> {
    let (kesz_ki, kesz_be) = mpsc::channel();
    let (elenged_ki, elenged_be) = mpsc::channel::<()>();
    let szal = std::thread::spawn(move || {
        let _ = pr_ini::iras::dokumentum_frissit(&ini, false, |regi| {
            let _ = kesz_ki.send(());
            let _ = elenged_be.recv_timeout(Duration::from_secs(20));
            Ok(regi.clone())
        });
    });
    kesz_be
        .recv_timeout(Duration::from_secs(5))
        .map_err(|hiba| hiba.to_string())?;
    Ok((elenged_ki, szal))
}

/// Ennyi ideig pumpálja a felületet: ami ezalatt megérkezhet, megérkezik.
fn pumpal(proba: &mut Proba, ido: Duration) {
    let veg = Instant::now() + ido;
    while Instant::now() < veg {
        std::thread::sleep(Duration::from_millis(20));
        utemek(proba, 1);
    }
}

fn vetites<'a>(proba: &'a Proba) -> DiavetitesAllapot<'a> {
    proba.app.global::<DiavetitesAllapot>()
}

fn allo_dia(proba: &Proba) -> bool {
    let meret = vetites(proba).get_kep().size();
    meret.height > meret.width
}

fn dia_keszen(proba: &mut Proba) -> Eredmeny {
    var(proba, "a dia képe", |p| {
        let dia = p.kezelo.diavetites.borrow();
        dia.aktualis_dia_keszen() && !dia.dekodolas_folyamatban()
    })
}

/// Szüneteltetett vetítés a mappa első képétől.
fn vetites_indul(k: &mut Kornyezet, mappa: &Path) -> Eredmeny {
    kijelol(&mut k.proba, mappa, A)?;
    vetites(&k.proba).invoke_indits();
    assert!(vetites(&k.proba).get_nyitva(), "a vetítés nem indult el");
    vetites(&k.proba).invoke_lejatszas_kapcsol();
    Ok(())
}

fn forgatott_ini(kep: &str, negyed: i32) -> String {
    format!("[{kep}]\r\nrotate=rotate({negyed})\r\nbackuphash=X\r\n")
}

#[test]
fn a_vetitesben_forgatott_dia_korbelepes_utan_sem_fordul_tovabb() -> Eredmeny {
    let mut k = kornyezet_felkeszitve("987-dia-korbe", &["forgatas_jobbra"], |lib| {
        let mappa = lib.join("forgatas_jobbra");
        for sorszam in 1..=16 {
            fs::copy(
                mappa.join("a.jpg"),
                mappa.join(format!("c{sorszam:02}.jpg")),
            )
            .map_err(|hiba| hiba.to_string())?;
        }
        Ok(())
    })?;
    let mappa = k.mappa("forgatas_jobbra");
    vetites_indul(&mut k, &mappa)?;
    assert_eq!(vetites(&k.proba).get_darab(), 18);
    dia_keszen(&mut k.proba)?;
    assert!(!allo_dia(&k.proba), "a kiinduló kép fekvő");

    vetites(&k.proba).invoke_forgatas(1);
    varj_inire(&mut k.proba, &mappa, Some(&forgatott_ini("a.jpg", 1)))?;
    assert!(allo_dia(&k.proba), "a forgatás után álló");
    for _ in 0..17 {
        vetites(&k.proba).invoke_kovetkezo();
        dia_keszen(&mut k.proba)?;
    }
    for _ in 0..17 {
        vetites(&k.proba).invoke_elozo();
        dia_keszen(&mut k.proba)?;
    }
    assert_eq!(vetites(&k.proba).get_aktualis_index(), 0);
    assert!(
        allo_dia(&k.proba),
        "az újradekódolt dia 90 helyett 180 fokban áll"
    );
    Ok(())
}

#[test]
fn a_dekodolas_elott_adott_forgatas_is_egyszer_latszik() -> Eredmeny {
    let mut k = kornyezet("987-dia-korai", &["forgatas_jobbra"])?;
    let mappa = k.mappa("forgatas_jobbra");
    let (elenged, zarolo) = zarol(mappa.join(".picasa.ini"))?;
    vetites_indul(&mut k, &mappa)?;
    vetites(&k.proba).invoke_forgatas(1);
    // a korai dekódolás megjön, az írás még áll
    pumpal(&mut k.proba, Duration::from_millis(600));
    elenged.send(()).map_err(|hiba| hiba.to_string())?;
    zarolo.join().map_err(|_| "a zároló szál elszállt")?;
    varj_inire(&mut k.proba, &mappa, Some(&forgatott_ini("a.jpg", 1)))?;
    dia_keszen(&mut k.proba)?;
    assert!(allo_dia(&k.proba), "a forgatás pontosan egyszer látszik");
    vetites(&k.proba).invoke_kovetkezo();
    dia_keszen(&mut k.proba)?;
    vetites(&k.proba).invoke_elozo();
    dia_keszen(&mut k.proba)?;
    assert!(allo_dia(&k.proba), "visszalépés után is egyszer");
    Ok(())
}

#[test]
fn a_sikertelen_forgatas_a_sajat_dian_all_vissza_tovabblepes_utan_is() -> Eredmeny {
    let mut k = kornyezet("987-dia-hiba", &["forgatas_jobbra"])?;
    let mappa = k.mappa("forgatas_jobbra");
    vetites_indul(&mut k, &mappa)?;
    dia_keszen(&mut k.proba)?;
    // a mappa a `.picasa.ini` helyén: az írás elbukik
    fs::create_dir(mappa.join(".picasa.ini")).map_err(|hiba| hiba.to_string())?;
    vetites(&k.proba).invoke_forgatas(1);
    vetites(&k.proba).invoke_kovetkezo();
    var(&mut k.proba, "az írási hiba", |p| {
        !p.app.global::<HibasavAllapot>().get_szoveg().is_empty()
    })?;
    dia_keszen(&mut k.proba)?;
    assert!(!allo_dia(&k.proba), "a második dia nem fordult el");
    vetites(&k.proba).invoke_elozo();
    dia_keszen(&mut k.proba)?;
    assert!(!allo_dia(&k.proba), "az elbukott forgatás diája visszaállt");
    Ok(())
}

#[test]
fn a_sikertelen_csillag_ujraolvasas_utan_is_a_lemez_allapotara_all_vissza() -> Eredmeny {
    let mut k = kornyezet("987-dia-csillaghiba", &["forgatas_jobbra"])?;
    let mappa = k.mappa("forgatas_jobbra");
    let ut = mappa.join("a.jpg");
    vetites_indul(&mut k, &mappa)?;
    fs::create_dir(mappa.join(".picasa.ini")).map_err(|hiba| hiba.to_string())?;
    vetites(&k.proba).invoke_csillag_kapcsol();
    assert!(
        k.proba.kezelo.allapot.borrow().csillag_e(&ut),
        "a csillag az írás előtt átvált"
    );
    // a mappa újraolvasása a válasz előtt a lemez állapotát tölti vissza
    k.proba.kezelo.allapot.borrow_mut().csillag_kapcsol(&ut);
    var(&mut k.proba, "az írási hiba", |p| {
        !p.app.global::<HibasavAllapot>().get_szoveg().is_empty()
    })?;
    assert!(!k.proba.kezelo.allapot.borrow().csillag_e(&ut));
    assert!(!vetites(&k.proba).get_csillagos());
    Ok(())
}

#[test]
fn a_vetitesben_adott_csillag_es_forgatas_a_racsban_is_latszik() -> Eredmeny {
    let mut k = kornyezet("987-dia-racs", &["forgatas_jobbra"])?;
    belyegkepekkel(&k.proba, &k.gyorstar);
    let mappa = k.mappa("forgatas_jobbra");
    let ids = idk(&k.proba, &mappa, AB)?;
    var(&mut k.proba, "a bélyegképek", |p| {
        let _ = ablakkep(p);
        ids.iter().all(|&id| cella(p, id).0)
    })?;
    let gomb_elotte = fejlec_csillaggombja(&k.proba)?;
    vetites_indul(&mut k, &mappa)?;
    dia_keszen(&mut k.proba)?;
    pumpal(&mut k.proba, Duration::from_millis(200));
    let kepsor = {
        let allapot = k.proba.kezelo.allapot.borrow();
        let hely = allapot.foto_helye(ids[0]).ok_or("a kép nem látszik")?;
        crate::elrendezes::foto_sora(&allapot.sorok, hely).ok_or("nincs képsor")?
    };

    // az írás áll: a rács frissülése nem várhat rá
    let (elenged, zarolo) = zarol(mappa.join(".picasa.ini"))?;
    k.proba.kezelo.modell.teszt_jelzesek_torol();
    vetites(&k.proba).invoke_csillag_kapcsol();
    utemek(&mut k.proba, 3);
    let (ujraepitesek, sorok) = k.proba.kezelo.modell.teszt_jelzesek();
    elenged.send(()).map_err(|hiba| hiba.to_string())?;
    zarolo.join().map_err(|_| "a zároló szál elszállt")?;
    assert!(
        ujraepitesek > 0 || (sorok.contains(&0) && sorok.contains(&kepsor)),
        "a fejléc (0) és a képsor ({kepsor}) frissül: {sorok:?}"
    );
    varj_inire(&mut k.proba, &mappa, Some("[a.jpg]\r\nstar=yes\r\n"))?;
    vetites(&k.proba).invoke_forgatas(1);
    varj_inire(
        &mut k.proba,
        &mappa,
        Some("[a.jpg]\r\nstar=yes\r\nrotate=rotate(1)\r\nbackuphash=X\r\n"),
    )?;
    // másik dián lépünk ki, a kijelölés nem rajzolja újra helyettünk a csillagozottat
    vetites(&k.proba).invoke_kovetkezo();
    vetites(&k.proba).invoke_kilepes();
    var(&mut k.proba, "az álló, csillagos cella", |p| {
        let _ = ablakkep(p);
        let (van, allo, csillag) = cella(p, ids[0]);
        van && allo && csillag
    })?;
    assert_ne!(
        fejlec_csillaggombja(&k.proba)?,
        gomb_elotte,
        "a fejléc ☆ gombja"
    );
    Ok(())
}

/// Az ablak szövegéből a fájlnevek sorai.
fn serult_nevek(proba: &Proba) -> Vec<String> {
    proba
        .app
        .global::<FigyelmeztetoAllapot>()
        .get_serult_nevek()
        .iter()
        .map(|sor| sor.to_string())
        .filter(|sor| sor.len() > 4 && sor.as_bytes()[sor.len() - 4] == b'.')
        .collect()
}

fn ablak(proba: &Proba) -> i32 {
    proba.app.global::<FigyelmeztetoAllapot>().get_ablak()
}

fn serult_ablakra_var(proba: &mut Proba, nevek: &[&str]) -> Eredmeny {
    let mit = format!("a sérült kép ablaka ezekkel: {nevek:?}");
    var(proba, &mit, |p| {
        let _ = ablakkep(p);
        ablak(p) == 5 && serult_nevek(p) == nevek
    })
    .map_err(|hiba| format!("{hiba}; ablak={}, {:?}", ablak(proba), serult_nevek(proba)))
}

/// Kattintás az ablak gombsorára; `nevek` a listázott fájlok száma (soronként 17 képpont).
fn gombra(proba: &mut Proba, dx: f32, nevek: u16) -> Eredmeny {
    let meret = proba.ablak.size();
    let y = meret.height as f32 / 2.0 + 60.5 + 8.5 * f32::from(nevek - 1);
    proba.kattint(meret.width as f32 / 2.0 + dx, y, &[]);
    var(proba, "az ablak bezárul", |p| ablak(p) == 0)
}

/// A „Ne kérdezze meg újra” jelölő közepe; `nevek` a listázott fájlok száma.
fn jelolo_kozepe(proba: &Proba, nevek: u16) -> (f32, f32) {
    let meret = proba.ablak.size();
    (
        meret.width as f32 / 2.0 - 147.0,
        meret.height as f32 / 2.0 + 20.0 + 8.5 * f32::from(nevek - 1),
    )
}

/// A jelölő pipája (`#83a7bd`) látszik-e.
fn pipa_latszik(proba: &Proba, nevek: u16) -> bool {
    let (x, y) = jelolo_kozepe(proba, nevek);
    let Ok(kep) = ablakkep(proba) else {
        return false;
    };
    kep.enumerate_pixels().any(|(px, py, szin)| {
        (px as f32 - x).abs() <= 8.0 && (py as f32 - y).abs() <= 8.0 && szin.0 == [0x83, 0xa7, 0xbd]
    })
}

/// Sérült képek környezete: a megadott neveken nem képfájlok.
fn serult_kornyezet(nev: &str, fajlok: &'static [&'static str]) -> Result<Kornyezet, String> {
    let k = kornyezet_felkeszitve(nev, &["forgatas_jobbra"], move |lib| {
        for fajl in fajlok {
            ir(&lib.join("forgatas_jobbra").join(fajl), b"ez nem kep")?;
        }
        Ok(())
    })?;
    belyegkepekkel(&k.proba, &k.gyorstar);
    Ok(k)
}

/// Új sérült fájl jelenik meg a mappában, és a program újraolvassa a képtárat.
fn uj_serult(k: &mut Kornyezet, fajl: &str) -> Eredmeny {
    ir(&k.mappa("forgatas_jobbra").join(fajl), b"ez nem kep")?;
    let (gyorstar, lib) = (k.gyorstar.clone(), k.lib.clone());
    k.proba.kezelo.olvasd_be(&gyorstar, &[lib], true);
    k.proba
        .kezelo
        .varj_indulora(&k.proba.app, Duration::from_secs(20))?;
    Ok(())
}

#[test]
fn ep_fajl_belyegkep_nelkul_nem_kerul_a_serult_listara() -> Eredmeny {
    // `j.tif`: ép JPEG más kiterjesztéssel, a bélyegképe elmarad
    const BELYEGKEP_NELKUL: [&str; 5] = ["j.tif", "p.psd", "r.nef", "t.tga", "v.mp4"];
    let mut k = kornyezet_felkeszitve("987-ep", &["forgatas_jobbra"], |lib| {
        let mappa = lib.join("forgatas_jobbra");
        fs::copy(mappa.join("a.jpg"), mappa.join("j.tif")).map_err(|hiba| hiba.to_string())?;
        for fajl in ["p.psd", "r.nef", "s.jpg", "t.tga", "v.mp4"] {
            ir(&mappa.join(fajl), b"ez nem kep")?;
        }
        Ok(())
    })?;
    belyegkepekkel(&k.proba, &k.gyorstar);
    let mappa = k.mappa("forgatas_jobbra");
    // a próba nem lehet üres: mind benne van a rácsban
    idk(&k.proba, &mappa, &BELYEGKEP_NELKUL)?;
    var(&mut k.proba, "a sérült kép ablaka", |p| {
        let _ = ablakkep(p);
        ablak(p) == 5
    })?;
    pumpal(&mut k.proba, Duration::from_secs(3));
    assert_eq!(serult_nevek(&k.proba), ["s.jpg"]);
    Ok(())
}

#[test]
fn a_serult_kep_elrejtese_kilepeskor_is_kiirodik() -> Eredmeny {
    let mut k = serult_kornyezet("987-kilepes", &["s.jpg"])?;
    let mappa = k.mappa("forgatas_jobbra");
    serult_ablakra_var(&mut k.proba, &["s.jpg"])?;
    let (elenged, zarolo) = zarol(mappa.join(".picasa.ini"))?;
    gombra(&mut k.proba, ELREJT_GOMB, 1)?;
    utemek(&mut k.proba, 2);
    let kesobb = std::thread::spawn(move || {
        std::thread::sleep(Duration::from_millis(400));
        let _ = elenged.send(());
    });
    let Kornyezet {
        proba, _orzo, _tar, ..
    } = k;
    drop(proba);
    let kiirt = ini(&mappa);
    drop(_orzo);
    kesobb.join().map_err(|_| "az elengedő szál elszállt")?;
    zarolo.join().map_err(|_| "a zároló szál elszállt")?;
    assert_eq!(kiirt.as_deref(), Some("[s.jpg]\r\nhidden=yes\r\n"));
    Ok(())
}

#[test]
fn megse_es_esc_utan_a_nevek_megmaradnak_ne_rejtse_el_utan_nem() -> Eredmeny {
    let mut k = serult_kornyezet("987-megse", &["s.jpg"])?;
    let mappa = k.mappa("forgatas_jobbra");
    serult_ablakra_var(&mut k.proba, &["s.jpg"])?;
    gombra(&mut k.proba, MEGSE_GOMB, 1)?;
    uj_serult(&mut k, "t.jpg")?;
    serult_ablakra_var(&mut k.proba, &["s.jpg", "t.jpg"])?;
    k.proba
        .app
        .window()
        .dispatch_event(WindowEvent::KeyPressed {
            text: Key::Escape.into(),
        });
    var(&mut k.proba, "az Esc bezárja", |p| ablak(p) == 0)?;
    uj_serult(&mut k, "u.jpg")?;
    serult_ablakra_var(&mut k.proba, &["s.jpg", "t.jpg", "u.jpg"])?;
    k.proba.kattint(10.0, 10.0, &[]);
    var(&mut k.proba, "a külső kattintás bezárja", |p| {
        ablak(p) == 0
    })?;
    uj_serult(&mut k, "w.jpg")?;
    serult_ablakra_var(&mut k.proba, &["s.jpg", "t.jpg", "u.jpg", "w.jpg"])?;
    gombra(&mut k.proba, NE_REJTSE_GOMB, 4)?;
    pumpal(&mut k.proba, Duration::from_secs(1));
    assert_eq!(ini(&mappa), None, "a Ne rejtse el semmit nem ír");
    uj_serult(&mut k, "x.jpg")?;
    serult_ablakra_var(&mut k.proba, &["x.jpg"])
}

#[test]
fn nyitott_ablaknal_erkezo_serult_kep_a_szoveget_frissiti() -> Eredmeny {
    let mut k = serult_kornyezet("987-nyitott", &["s.jpg"])?;
    serult_ablakra_var(&mut k.proba, &["s.jpg"])?;
    let (x, y) = jelolo_kozepe(&k.proba, 1);
    k.proba.kattint(x, y, &[]);
    var(&mut k.proba, "a pipa a jelölőben", |p| pipa_latszik(p, 1))?;
    uj_serult(&mut k, "t.jpg")?;
    serult_ablakra_var(&mut k.proba, &["s.jpg", "t.jpg"])?;
    var(&mut k.proba, "az új név a jelölőt visszaveszi", |p| {
        !pipa_latszik(p, 2)
    })?;
    // ellenpróba: a jelölő a nagyobb ablakban ott van, ahol a pipát kerestük
    let (x, y) = jelolo_kozepe(&k.proba, 2);
    k.proba.kattint(x, y, &[]);
    var(&mut k.proba, "a pipa a nagyobb ablakban", |p| {
        pipa_latszik(p, 2)
    })?;
    gombra(&mut k.proba, NE_REJTSE_GOMB, 2)?;
    pumpal(&mut k.proba, Duration::from_secs(1));
    assert_eq!(ablak(&k.proba), 0, "nem nyílik második ablak");
    Ok(())
}
