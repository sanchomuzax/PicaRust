//! Az „Áthelyezés új mappába” ablak zene sorának `Tallózás…` gombja (#562): valódi kattintás,
//! cserélt fájlválasztó (valódi ablak nem nyílik), és az élő gomb összevetése a PicasaPy-képpel.

use std::sync::mpsc::{Receiver, RecvTimeoutError, Sender};
use std::sync::Mutex;
use std::thread::ThreadId;

use super::*;
use crate::fajlvalaszto::FajlSzuro;

// a zene jelölőnégyzete, a mezője, a gombja és a „Felvétel helye” mező közepe 1000x680-ban
const JELOLO: (f32, f32) = (439.0, 295.0);
const ZENE_MEZO: (f32, f32) = (569.0, 319.0);
const TALLOZAS: (f32, f32) = (737.0, 319.0);
const HELY_MEZO: (f32, f32) = (606.0, 351.0);

type Valasz = Result<Option<PathBuf>, String>;

/// A választó helyén álló próba: jelenti a kérést, és a próba válaszáig „nyitva marad”.
struct Valaszto {
    keresek: Receiver<(FajlSzuro, ThreadId)>,
    valasz: Sender<Valasz>,
}

impl Valaszto {
    fn bekot(k: &mut Kepernyo) -> Self {
        let (keres_ki, keresek) = mpsc::channel();
        let (valasz, valasz_be) = mpsc::channel::<Valasz>();
        let valasz_be = Mutex::new(valasz_be);
        k.proba.kezelo.athelyezes.zene.valaszto = Arc::new(move |szuro: &FajlSzuro| {
            keres_ki
                .send((*szuro, std::thread::current().id()))
                .map_err(|h| h.to_string())?;
            // időkorlát: ha a felület szála várna a választóra, a próba ne akadjon el örökre
            valasz_be
                .lock()
                .map_err(|h| h.to_string())?
                .recv_timeout(Duration::from_secs(30))
                .map_err(|h| h.to_string())?
        });
        Self { keresek, valasz }
    }

    fn keres(&self) -> Result<(FajlSzuro, ThreadId), String> {
        self.keresek
            .recv_timeout(Duration::from_secs(5))
            .map_err(|_| "a gomb nem nyitott fájlválasztót".to_owned())
    }

    fn nem_nyilt(&self) -> bool {
        matches!(
            self.keresek.recv_timeout(Duration::from_millis(500)),
            Err(RecvTimeoutError::Timeout)
        )
    }

    fn valaszol(&self, valasz: Valasz) -> Eredmeny {
        self.valasz.send(valasz).map_err(|h| h.to_string())
    }
}

fn nyitott_ablak(nev: &str) -> Result<Kepernyo, String> {
    let mut k = menus_kepernyo(nev)?;
    let pont = k.cella(&k.forras.join("b.jpg"))?;
    k.kattint(pont, &[]);
    k.menubol("menuFileMoveToNewFolder");
    assert_eq!(k.lap(), AthelyezesLap::UjMappa);
    k.rajzol();
    Ok(k)
}

#[test]
fn kikapcsolt_jelolonel_a_tallozas_nem_nyit_valasztot() -> Eredmeny {
    let mut k = nyitott_ablak("zene-kikapcsolt")?;
    let valaszto = Valaszto::bekot(&mut k);
    assert!(!k.mezok().get_zene_be());
    k.valaszol(TALLOZAS);
    assert!(valaszto.nem_nyilt(), "kikapcsolt zenénél is nyílt");

    // be-, majd kikapcsolva sem nyit
    k.valaszol(JELOLO);
    assert!(k.mezok().get_zene_be());
    k.valaszol(JELOLO);
    assert!(!k.mezok().get_zene_be());
    k.valaszol(TALLOZAS);
    assert!(valaszto.nem_nyilt(), "visszakapcsolt jelölőnél is nyílt");
    assert_eq!(k.mezok().get_zene(), "");
    assert_eq!(k.lap(), AthelyezesLap::UjMappa);
    Ok(())
}

#[test]
fn a_gomb_a_picasapy_szurojevel_nyit_es_a_valasztott_utvonal_a_mezobe_es_az_ini_be_kerul(
) -> Eredmeny {
    let mut k = nyitott_ablak("zene-valasztas")?;
    let valaszto = Valaszto::bekot(&mut k);
    k.valaszol(JELOLO);
    k.valaszol(TALLOZAS);
    let (szuro, szal) = valaszto.keres()?;
    assert_ne!(
        szal,
        std::thread::current().id(),
        "a választó a felület szálán futott"
    );
    let (nev, kiterjesztesek) = if cfg!(windows) {
        ("Zenei fájlok (*.mp3, *.wma)", ["mp3", "wma"])
    } else {
        ("Zenei fájlok (*.mp3, *.m4a)", ["mp3", "m4a"])
    };
    assert_eq!(
        (szuro.cim, szuro.nev, szuro.kiterjesztesek),
        ("Hangfájlok", nev, kiterjesztesek)
    );

    let zene = k.tar.mappa("Zene")?.join("Ünnepi dal.mp3");
    let vart = zene.to_string_lossy().into_owned();
    valaszto.valaszol(Ok(Some(zene)))?;
    k.var("az útvonal a mezőben", |k| {
        k.mezok().get_zene() == vart.as_str()
    })?;

    // az OK a választott fájlt menti az új mappa tulajdonságai közé
    let ini = k.forras.join("Névtelen").join(".picasa.ini");
    k.valaszol(UJ_OK_GOMB);
    k.var("a zene az ini-ben", |_| {
        fs::read_to_string(&ini).is_ok_and(|szoveg| {
            szoveg.contains("usemusic=1\r\n") && szoveg.contains(&format!("music={vart}\r\n"))
        })
    })
}

#[test]
fn a_megse_utan_a_mezo_valtozatlan_es_a_gomb_ujra_nyit() -> Eredmeny {
    let mut k = nyitott_ablak("zene-megse")?;
    let valaszto = Valaszto::bekot(&mut k);
    k.valaszol(JELOLO);
    k.valaszol(ZENE_MEZO);
    k.gepel("régi.mp3");
    assert_eq!(k.mezok().get_zene(), "régi.mp3");

    k.valaszol(TALLOZAS);
    valaszto.keres()?;
    valaszto.valaszol(Ok(None))?;
    k.var("a választó lezárult", |k| {
        k.proba.kezelo.athelyezes.zene.fut.is_none()
    })?;
    assert_eq!(k.mezok().get_zene(), "régi.mp3");
    assert_eq!(k.mezok().get_zene_hiba(), "");

    k.valaszol(TALLOZAS);
    valaszto.keres()?;
    valaszto.valaszol(Ok(None))
}

#[test]
fn a_nyitott_valaszto_alatt_a_felulet_valaszol_es_nem_nyilik_masodik() -> Eredmeny {
    let mut k = nyitott_ablak("zene-el")?;
    let valaszto = Valaszto::bekot(&mut k);
    k.valaszol(JELOLO);
    k.valaszol(TALLOZAS);
    valaszto.keres()?;

    // a választó még „nyitva” van: gépelni lehet, és a gomb nem nyit még egyet
    k.valaszol(HELY_MEZO);
    k.gepel("Tihany");
    assert_eq!(k.mezok().get_hely(), "Tihany");
    k.valaszol(TALLOZAS);
    assert!(valaszto.nem_nyilt(), "második választó is nyílt");

    valaszto.valaszol(Ok(Some(PathBuf::from("/zene/dal.mp3"))))?;
    k.var("az útvonal a mezőben", |k| {
        k.mezok().get_zene() == "/zene/dal.mp3"
    })?;
    assert_eq!(k.mezok().get_hely(), "Tihany");
    Ok(())
}

#[test]
fn a_bezart_ablak_valasztasa_nem_irodik_a_kovetkezo_ablakba() -> Eredmeny {
    let mut k = nyitott_ablak("zene-keso")?;
    let valaszto = Valaszto::bekot(&mut k);
    k.valaszol(JELOLO);
    k.valaszol(TALLOZAS);
    valaszto.keres()?;
    k.valaszol(UJ_MEGSE_GOMB);
    assert_eq!(k.lap(), AthelyezesLap::Nincs);

    k.menubol("menuFileMoveToNewFolder");
    assert_eq!(k.lap(), AthelyezesLap::UjMappa);
    valaszto.valaszol(Ok(Some(PathBuf::from("/zene/keso.mp3"))))?;
    std::thread::sleep(Duration::from_millis(200));
    k.utemek(5);
    assert_eq!(k.mezok().get_zene(), "");

    // a régi, még nyitott választó nem foglalja az új ablak gombját
    k.rajzol();
    k.valaszol(JELOLO);
    k.valaszol(TALLOZAS);
    valaszto.keres()?;
    valaszto.valaszol(Ok(None))
}

#[test]
fn a_valaszto_hibaja_latszik_a_mezo_valtozatlan_es_uj_probanal_eltunik() -> Eredmeny {
    let mut k = nyitott_ablak("zene-hiba")?;
    let valaszto = Valaszto::bekot(&mut k);
    k.valaszol(JELOLO);
    k.valaszol(TALLOZAS);
    valaszto.keres()?;
    valaszto.valaszol(Err("nincs zenity".to_owned()))?;
    k.var("hibaüzenet", |k| {
        k.mezok().get_zene_hiba() == "A fájlválasztó nem indult el: nincs zenity"
    })?;
    assert_eq!(k.lap(), AthelyezesLap::UjMappa);
    assert_eq!(k.mezok().get_zene(), "");

    k.rajzol();
    k.valaszol(TALLOZAS);
    valaszto.keres()?;
    assert_eq!(k.mezok().get_zene_hiba(), "");
    valaszto.valaszol(Ok(None))
}

#[test]
#[cfg(unix)]
fn a_zene_elo_gombja_a_picasapy_kepevel_egyezik() -> Eredmeny {
    let mut proba = Proba::uj(680)?;
    AthelyezesKezelo::default().uj_mappa_nyitas(
        &proba.app,
        vec![PathBuf::from("/kepek/forras/kep-0.jpg")],
        Some("2024-07-15T10:00:00"),
        "2026-01-01",
    );
    pillanatkep(&proba)?;
    slint::platform::update_timers_and_animations();
    proba.kattint(JELOLO.0, JELOLO.1, &[]);
    assert!(proba.app.global::<UjMappaAllapot>().get_zene_be());
    // az egér a képernyő sarkába: a PicasaPy-képen sincs rámutatás
    proba
        .app
        .window()
        .dispatch_event(WindowEvent::PointerMoved {
            position: LogicalPosition::new(5.0, 675.0),
        });
    slint::platform::update_timers_and_animations();
    let kep = pillanatkep(&proba)?;
    let mut hibak = String::new();
    for (allapot, x, y, szel, mag) in [
        ("uj-mappa-zene-elo-jelolo", 432, 288, 14, 14),
        ("uj-mappa-zene-elo-gomb", 695, 306, 85, 26),
        ("uj-mappa-zene-elo-mezo", 449, 306, 240, 26),
        ("uj-mappa-zene-elo-sor", 212, 286, 569, 46),
    ] {
        if let Err(hiba) = osszevet(allapot, &kep, (x, y), "uj-mappa-zene", (x, y, szel, mag)) {
            hibak.push_str(&hiba);
        }
    }
    // a 64-es küszöb a világos színek eltérését nem látja: a felirat nélküli bal szélen a gomb
    // és a mező kerete, kitöltése szorosan egyezzen (a sarok élsimítása pár képpont lehet)
    let minta =
        crate::kepernyokep::picasapy_referencia_fajl("picasapy-athelyezes/uj-mappa-zene.png")?;
    let minta = image::open(minta).map_err(|h| h.to_string())?.into_rgb8();
    for (nev, x) in [("gomb", 695), ("mező", 449)] {
        let elteres = crate::kepernyokep::kepek_osszevetese(
            &crop_imm(&kep, x, 306, 4, 26).to_image(),
            &crop_imm(&minta, x, 306, 4, 26).to_image(),
            8,
        )?;
        if elteres.eltero_pixel > 8 {
            hibak.push_str(&format!(
                "{nev} széle: {}/{} képpont tér el\n",
                elteres.eltero_pixel, elteres.osszes_pixel
            ));
        }
    }
    if hibak.is_empty() {
        Ok(())
    } else {
        Err(hibak)
    }
}
